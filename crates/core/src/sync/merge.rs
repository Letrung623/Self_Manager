//! Row-level export, merge and repair, shared by device sync and backup restore.
//!
//! Every device that has merged the same rows, in any order, ends with the same data:
//! each field keeps the value with the larger stamp, and repairs depend only on the rows.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{Map, Value};
use sqlx::{AssertSqlSafe, Sqlite, Transaction};

use crate::crypto;
use crate::db::{self, device_id, make_stamp, next_local_seq, stamp_wall, update_stamp_map};
use crate::error::{AppError, AppResult};
use crate::notes;
use crate::penalties;
use crate::platform::Platform;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Int,
    Blob,
}

struct Table {
    name: &'static str,
    cols: &'static [(&'static str, Kind)],
    area: &'static str,
}

use Kind::{Blob, Int, Text};

/// Parents come before children.
const TABLES: &[Table] = &[
    Table { name: "setting", area: "settings", cols: &[("value", Text)] },
    Table { name: "category", area: "timetable", cols: &[("name", Text), ("color", Int)] },
    Table {
        name: "goal",
        area: "goals",
        cols: &[("level", Text), ("parent_id", Text), ("title", Text), ("achieved_at", Int), ("position", Text)],
    },
    Table {
        name: "roadmap_item",
        area: "roadmap",
        cols: &[("title", Text), ("priority", Int), ("session_minutes", Int), ("category_id", Text)],
    },
    Table { name: "timetable", area: "timetable", cols: &[("name", Text)] },
    Table {
        name: "event",
        area: "timetable",
        cols: &[
            ("timetable_id", Text), ("category_id", Text), ("weekday", Int), ("start_min", Int),
            ("end_min", Int), ("note", Text), ("source", Text), ("roadmap_item_id", Text),
            ("needs_review", Int),
        ],
    },
    Table {
        name: "task",
        area: "tasks",
        cols: &[
            ("title", Text), ("quadrant", Text), ("due_at", Int), ("link", Text), ("note", Text),
            ("reward", Text), ("penalty", Text), ("delegate_name", Text), ("auto_pushed_from", Text),
            ("position", Text), ("completed_at", Int), ("completed_from", Text), ("source_goal_id", Text),
        ],
    },
    Table {
        name: "small_task",
        area: "pomodoro",
        cols: &[
            ("title", Text), ("position", Text), ("repeats_daily", Int), ("reward", Text),
            ("penalty", Text), ("penalty_rev", Int), ("created_on", Text), ("deleted_on", Text),
        ],
    },
    Table {
        name: "daily_completion",
        area: "pomodoro",
        cols: &[("small_task_id", Text), ("date", Text), ("done_at", Int)],
    },
    Table {
        name: "focus_session",
        area: "pomodoro",
        cols: &[
            ("ended_at", Int), ("date", Text), ("minutes", Int), ("small_task_id", Text),
            ("small_task_title", Text),
        ],
    },
    Table {
        name: "penalty_event",
        area: "penalties",
        cols: &[
            ("kind", Text), ("task_id", Text), ("small_task_id", Text), ("source_title", Text),
            ("text", Text), ("due_at", Int), ("for_date", Text), ("state", Text), ("served_at", Int),
        ],
    },
    Table {
        name: "diary_key",
        area: "diary",
        cols: &[("status", Text), ("pin_wrap", Blob), ("recovery_wrap", Blob), ("kdf", Text)],
    },
    Table {
        name: "diary_entry",
        area: "diary",
        cols: &[
            ("date", Text), ("device_id", Text), ("key_id", Text), ("nonce", Blob),
            ("ciphertext", Blob), ("seen", Text),
        ],
    },
    Table { name: IMAGES, area: "notes", cols: &[("data", Text)] },
    Table { name: "note", area: "notes", cols: &[("title", Text), ("body", Text), ("seen", Text), ("color", Text)] },
    Table {
        name: "ai_key",
        area: "settings",
        cols: &[
            ("provider", Text), ("region", Text), ("model", Text), ("key_hint", Text),
            ("wrap", Blob), ("kdf", Text),
        ],
    },
];

pub const WRAPS_UNIT: &str = "pin_wrap";
pub const ENTRY_UNIT: &str = "entry";
/// An AI key row changes as a whole: the provider, the sealed key and its tombstone go together.
pub const AI_UNIT: &str = "ai";
pub const NOTE_UNIT: &str = "note";
pub const IMAGE_UNIT: &str = "data";
const IMAGES: &str = "note_image";

pub type Row = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TableRow {
    pub table: String,
    pub row: Row,
}

pub fn image_id(row: &TableRow) -> Option<&str> {
    (row.table == IMAGES).then(|| row.row.get("id").and_then(Value::as_str)).flatten()
}

fn table(name: &str) -> Option<&'static Table> {
    TABLES.iter().find(|t| t.name == name)
}

fn bad_row(reason: &str) -> AppError {
    AppError::validation("Dữ liệu nhận được không hợp lệ", reason)
}

fn select_sql(t: &Table, filter: &str) -> String {
    let mut parts = vec![
        "'id', id".to_string(),
        "'created_at', created_at".to_string(),
        "'updated_at', updated_at".to_string(),
        "'updated_by', updated_by".to_string(),
        "'deleted_at', deleted_at".to_string(),
        "'versions', json(versions)".to_string(),
    ];
    for (c, kind) in t.cols {
        parts.push(match kind {
            Blob => format!("'{c}', CASE WHEN {c} IS NULL THEN NULL ELSE hex({c}) END"),
            _ => format!("'{c}', {c}"),
        });
    }
    format!("SELECT json_object({}) FROM {} WHERE {filter}", parts.join(", "), t.name)
}

pub async fn export_rows(
    tx: &mut Transaction<'_, Sqlite>,
    after_seq: i64,
) -> AppResult<Vec<TableRow>> {
    export_tables(tx, after_seq, true).await
}

pub async fn export_changes(
    tx: &mut Transaction<'_, Sqlite>,
    after_seq: i64,
) -> AppResult<(Vec<TableRow>, Vec<String>)> {
    let rows = export_tables(tx, after_seq, false).await?;
    let images = sqlx::query_scalar("SELECT id FROM note_image WHERE local_seq > ? ORDER BY local_seq")
        .bind(after_seq)
        .fetch_all(&mut **tx)
        .await?;
    Ok((rows, images))
}

async fn export_tables(
    tx: &mut Transaction<'_, Sqlite>,
    after_seq: i64,
    with_images: bool,
) -> AppResult<Vec<TableRow>> {
    let mut out = Vec::new();
    for t in TABLES.iter().filter(|t| with_images || t.name != IMAGES) {
        let sql = select_sql(t, "local_seq > ? ORDER BY local_seq");
        let rows: Vec<(String,)> = sqlx::query_as(AssertSqlSafe(sql))
            .bind(after_seq)
            .fetch_all(&mut **tx)
            .await?;
        for (raw,) in rows {
            let mut row = serde_json::from_str(&raw).map_err(|_| bad_row("row_not_json"))?;
            // A note keeps the time of its last edit; its colour has a stamp too, which is no edit.
            if t.name != "note" {
                derive_updated(&mut row)?;
            }
            out.push(TableRow { table: t.name.to_string(), row });
        }
    }
    Ok(out)
}

/// `updated_at` follows from the newest stamp, so that equal data is equal on every device even
/// when a clock was corrected in between.
fn derive_updated(row: &mut Row) -> AppResult<()> {
    let versions = versions_of(row)?;
    if let Some(stamp) = versions.values().max()
        && let (Some(wall), Some(device)) = (stamp_wall(stamp), stamp.splitn(3, ':').nth(2))
    {
        row.insert("updated_at".into(), wall.into());
        row.insert("updated_by".into(), device.into());
    }
    Ok(())
}

fn versions_of(row: &Row) -> AppResult<BTreeMap<String, String>> {
    let v = row.get("versions").cloned().ok_or_else(|| bad_row("missing_versions"))?;
    let map: BTreeMap<String, String> =
        serde_json::from_value(v).map_err(|_| bad_row("invalid_versions"))?;
    if map.values().any(|s| stamp_wall(s).is_none()) {
        return Err(bad_row("invalid_stamp"));
    }
    Ok(map)
}

fn check_row(t: &Table, row: &Row) -> AppResult<()> {
    let ok_int = |c: &str, nullable: bool| match row.get(c) {
        Some(Value::Null) => nullable,
        Some(v) => v.is_i64(),
        None => false,
    };
    if !row.get("id").and_then(Value::as_str).is_some_and(|s| !s.is_empty() && s.len() <= 200) {
        return Err(bad_row("invalid_id"));
    }
    if !ok_int("created_at", false) || !ok_int("updated_at", false) || !ok_int("deleted_at", true) {
        return Err(bad_row("invalid_times"));
    }
    if !row.get("updated_by").is_some_and(Value::is_string) {
        return Err(bad_row("invalid_writer"));
    }
    for (c, kind) in t.cols {
        let ok = match (row.get(*c), kind) {
            (Some(Value::Null), _) => true,
            (Some(v), Int) => v.is_i64(),
            (Some(Value::String(_)), Text) => true,
            (Some(Value::String(s)), Blob) => crypto::unhex(s).is_some(),
            _ => false,
        };
        if !ok {
            return Err(bad_row("invalid_column"));
        }
    }
    Ok(())
}

fn rank(table: &str, state: &str) -> u8 {
    match (table, state) {
        ("penalty_event", "served") | ("diary_key", "erased") => 2,
        ("penalty_event", "voided") | ("diary_key", "retired") => 1,
        _ => 0,
    }
}

/// Columns that move together, the key under which their stamp is stored, and the column
/// whose rank decides before the stamp does.
struct Unit {
    cols: Vec<&'static str>,
    stamp_key: &'static str,
    ranked: Option<&'static str>,
}

fn units(t: &'static Table) -> Vec<Unit> {
    let single = |c: &'static str| Unit { cols: vec![c], stamp_key: c, ranked: None };
    let mut out = match t.name {
        "diary_entry" | "ai_key" | "note" => {
            let mut cols: Vec<&'static str> = t.cols.iter().map(|c| c.0).collect();
            cols.push("deleted_at");
            let stamp_key = match t.name {
                "ai_key" => AI_UNIT,
                "note" => NOTE_UNIT,
                _ => ENTRY_UNIT,
            };
            return vec![Unit { cols, stamp_key, ranked: None }];
        }
        "diary_key" => vec![
            Unit { cols: vec!["status"], stamp_key: "status", ranked: Some("status") },
            Unit { cols: vec!["pin_wrap", "recovery_wrap", "kdf"], stamp_key: WRAPS_UNIT, ranked: None },
        ],
        "penalty_event" => {
            let mut u: Vec<Unit> = t
                .cols
                .iter()
                .map(|c| c.0)
                .filter(|c| *c != "state" && *c != "served_at")
                .map(single)
                .collect();
            u.push(Unit { cols: vec!["state", "served_at"], stamp_key: "state", ranked: Some("state") });
            u
        }
        _ => t.cols.iter().map(|c| single(c.0)).collect(),
    };
    out.push(single("deleted_at"));
    out
}

fn remote_wins(t: &Table, u: &Unit, local: &Row, remote: &Row, ls: &str, rs: &str) -> bool {
    if let Some(col) = u.ranked {
        let r = |row: &Row| rank(t.name, row.get(col).and_then(Value::as_str).unwrap_or(""));
        let (lr, rr) = (r(local), r(remote));
        if lr != rr {
            return rr > lr;
        }
    }
    if ls != rs {
        return rs > ls;
    }
    // Same change on both sides. A backup strips the PIN wrap, so prefer the fuller copy.
    let filled = |row: &Row| u.cols.iter().filter(|c| !row.get(**c).unwrap_or(&Value::Null).is_null()).count();
    filled(remote) > filled(local)
}

async fn load_row(
    tx: &mut Transaction<'_, Sqlite>,
    t: &Table,
    id: &str,
) -> AppResult<Option<Row>> {
    let raw: Option<(String,)> = sqlx::query_as(AssertSqlSafe(select_sql(t, "id = ?")))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    raw.map(|(s,)| serde_json::from_str(&s).map_err(|_| bad_row("row_not_json")))
        .transpose()
}

pub async fn row_of(
    tx: &mut Transaction<'_, Sqlite>,
    name: &'static str,
    id: &str,
) -> AppResult<Option<TableRow>> {
    let t = table(name).ok_or_else(|| bad_row("unknown_table"))?;
    Ok(load_row(tx, t, id).await?.map(|row| TableRow { table: name.to_string(), row }))
}

pub async fn put_row(tx: &mut Transaction<'_, Sqlite>, name: &'static str, row: &Row) -> AppResult<()> {
    let t = table(name).ok_or_else(|| bad_row("unknown_table"))?;
    write_row(tx, t, row).await
}

async fn write_row(tx: &mut Transaction<'_, Sqlite>, t: &Table, row: &Row) -> AppResult<()> {
    let seq = next_local_seq(tx).await?;
    let base = ["id", "created_at", "updated_at", "updated_by", "deleted_at"];
    let mut cols: Vec<&str> = base.to_vec();
    cols.extend(["versions", "local_seq"]);
    cols.extend(t.cols.iter().map(|c| c.0));
    let marks = vec!["?"; cols.len()].join(", ");
    let updates: Vec<String> =
        cols.iter().skip(1).map(|c| format!("{c} = excluded.{c}")).collect();
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({marks}) ON CONFLICT(id) DO UPDATE SET {}",
        t.name,
        cols.join(", "),
        updates.join(", ")
    );
    let mut q = sqlx::query(AssertSqlSafe(sql));
    for c in base {
        q = match row.get(c) {
            Some(Value::String(s)) => q.bind(s.clone()),
            Some(v) if v.is_i64() => q.bind(v.as_i64()),
            _ => q.bind(None::<i64>),
        };
    }
    q = q.bind(row.get("versions").map(Value::to_string).unwrap_or_else(|| "{}".into()));
    q = q.bind(seq);
    for (c, kind) in t.cols {
        q = match (row.get(*c), kind) {
            (Some(Value::String(s)), Blob) => q.bind(crypto::unhex(s)),
            (Some(Value::String(s)), _) => q.bind(s.clone()),
            (Some(v), _) if v.is_i64() => q.bind(v.as_i64()),
            _ => q.bind(None::<i64>),
        };
    }
    q.execute(&mut **tx)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(_) => bad_row("row_rejected"),
            other => other.into(),
        })?;
    Ok(())
}

/// Merges rows from a peer or a backup. Returns the UI areas that changed.
/// The caller owns the transaction, so a bad row leaves nothing behind.
pub async fn merge_rows(
    tx: &mut Transaction<'_, Sqlite>,
    rows: &[TableRow],
    plat: &Platform,
) -> AppResult<BTreeSet<&'static str>> {
    // Rows may reference rows that arrive later in the same batch.
    sqlx::query("PRAGMA defer_foreign_keys = ON").execute(&mut **tx).await?;

    let mut areas = BTreeSet::new();
    let mut max_wall = 0;
    for item in rows {
        let t = table(&item.table).ok_or_else(|| bad_row("unknown_table"))?;
        let note = if t.name == "note" { Some(notes::accept(&item.row)?) } else { None };
        let remote = note.as_ref().unwrap_or(&item.row);
        check_row(t, remote)?;
        if t.name == IMAGES {
            notes::images::check(remote)?;
        }
        let rv = versions_of(remote)?;
        max_wall = rv.values().filter_map(|s| stamp_wall(s)).max().unwrap_or(0).max(max_wall);

        let id = remote["id"].as_str().unwrap_or_default();
        let Some(local) = load_row(tx, t, id).await? else {
            write_row(tx, t, remote).await?;
            areas.insert(t.area);
            continue;
        };

        if t.name == "note" {
            let (merged, copy) = notes::merge(&local, remote)?;
            if notes::deleted(remote) && !notes::deleted(&merged) {
                let body = merged["body"].as_str().unwrap_or_default();
                notes::images::send_new(tx, "", body).await?;
            }
            if merged != local {
                write_row(tx, t, &merged).await?;
                areas.insert(t.area);
            }
            if let Some(copy) = copy
                && load_row(tx, t, copy["id"].as_str().unwrap_or_default()).await?.is_none()
            {
                write_row(tx, t, &copy).await?;
                areas.insert(t.area);
            }
            continue;
        }

        let lv = versions_of(&local)?;
        let mut merged = local.clone();
        let mut versions = lv.clone();
        for u in units(t) {
            let ls = lv.get(u.stamp_key).map(String::as_str).unwrap_or("");
            let rs = rv.get(u.stamp_key).map(String::as_str).unwrap_or("");
            if remote_wins(t, &u, &local, remote, ls, rs) {
                for c in &u.cols {
                    merged.insert((*c).to_string(), remote.get(*c).cloned().unwrap_or(Value::Null));
                }
            }
            if rs > ls {
                versions.insert(u.stamp_key.to_string(), rs.to_string());
            }
        }
        // Keys outside the known units (older writers) still converge.
        for (k, s) in &rv {
            let e = versions.entry(k.clone()).or_default();
            if s > e {
                *e = s.clone();
            }
        }
        let created = local["created_at"].as_i64().min(remote["created_at"].as_i64());
        merged.insert("created_at".into(), created.into());
        if merged == local && versions == lv {
            continue;
        }
        if let Some(last) = versions.values().max() {
            let who = last.splitn(3, ':').nth(2).unwrap_or_default().to_string();
            merged.insert("updated_at".into(), stamp_wall(last).into());
            merged.insert("updated_by".into(), who.into());
        }
        merged.insert(
            "versions".into(),
            serde_json::to_value(&versions).map_err(|_| bad_row("invalid_versions"))?,
        );
        write_row(tx, t, &merged).await?;
        areas.insert(t.area);
    }

    if max_wall > 0 {
        db::observe_stamp_wall(tx, max_wall).await?;
    }
    if !areas.is_empty() {
        repair(tx, plat).await?;
    }
    if areas.contains("settings") {
        sqlx::query(
            "UPDATE timer_state SET mode = COALESCE(
               (SELECT json_extract(value, '$') FROM setting
                WHERE id = 'timer_mode' AND json_extract(value, '$') IN ('continuous', 'stepwise')), mode)
             WHERE id = 1 AND status = 'idle'",
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(areas)
}

pub async fn stamp_update(
    tx: &mut Transaction<'_, Sqlite>,
    table_name: &'static str,
    id: &str,
    sets: &[(&'static str, Value)],
    now_ms: i64,
) -> AppResult<()> {
    let t = table(table_name).ok_or_else(|| bad_row("unknown_table"))?;
    let Some(mut row) = load_row(tx, t, id).await? else {
        return Ok(());
    };
    let dev = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev).await?;
    let mut keys: Vec<&str> = Vec::new();
    for (c, v) in sets {
        row.insert((*c).to_string(), v.clone());
        let key = units(t)
            .iter()
            .find(|u| u.cols.contains(c))
            .map(|u| u.stamp_key)
            .unwrap_or(*c);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let old = row.get("versions").map(Value::to_string).unwrap_or_else(|| "{}".into());
    let versions: Value = serde_json::from_str(&update_stamp_map(&old, &keys, &stamp))
        .map_err(|_| bad_row("invalid_versions"))?;
    row.insert("versions".into(), versions);
    row.insert("updated_at".into(), now_ms.into());
    row.insert("updated_by".into(), dev.into());
    write_row(tx, t, &row).await
}

async fn soft_delete(
    tx: &mut Transaction<'_, Sqlite>,
    table_name: &'static str,
    id: &str,
    now_ms: i64,
) -> AppResult<()> {
    stamp_update(tx, table_name, id, &[("deleted_at", now_ms.into())], now_ms).await
}

async fn repair(tx: &mut Transaction<'_, Sqlite>, plat: &Platform) -> AppResult<()> {
    let now = plat.clock.now_ms();

    // 1. Same-named categories collapse into the oldest one.
    let cats: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, name FROM category WHERE deleted_at IS NULL ORDER BY created_at, id",
    )
    .fetch_all(&mut **tx)
    .await?;
    let mut keep: HashMap<String, String> = HashMap::new();
    for (id, name) in cats {
        let key = name.to_lowercase();
        let Some(kept) = keep.get(&key).cloned() else {
            keep.insert(key, id);
            continue;
        };
        repoint_category(tx, &id, &kept, now).await?;
        soft_delete(tx, "category", &id, now).await?;
    }
    // A category deleted on one device while another still used it comes back to life.
    let revived: Vec<(String,)> = sqlx::query_as(
        "SELECT c.id FROM category c WHERE c.deleted_at IS NOT NULL AND (
           EXISTS (SELECT 1 FROM event e JOIN timetable tt ON tt.id = e.timetable_id
                   WHERE e.category_id = c.id AND e.deleted_at IS NULL AND tt.deleted_at IS NULL)
           OR EXISTS (SELECT 1 FROM roadmap_item r WHERE r.category_id = c.id AND r.deleted_at IS NULL))
         ORDER BY c.created_at, c.id",
    )
    .fetch_all(&mut **tx)
    .await?;
    for (id,) in revived {
        let (name,): (String,) = sqlx::query_as("SELECT name FROM category WHERE id = ?")
            .bind(&id)
            .fetch_one(&mut **tx)
            .await?;
        match keep.get(&name.to_lowercase()).cloned() {
            Some(kept) => repoint_category(tx, &id, &kept, now).await?,
            None => {
                stamp_update(tx, "category", &id, &[("deleted_at", Value::Null)], now).await?;
                keep.insert(name.to_lowercase(), id);
            }
        }
    }

    // 3. Children of deleted parents go too. Runs before 2 and 4, which depend on it.
    for _ in 0..2 {
        let goals: Vec<(String,)> = sqlx::query_as(
            "SELECT c.id FROM goal c JOIN goal p ON p.id = c.parent_id
             WHERE c.deleted_at IS NULL AND p.deleted_at IS NOT NULL",
        )
        .fetch_all(&mut **tx)
        .await?;
        for (id,) in goals {
            soft_delete(tx, "goal", &id, now).await?;
        }
    }
    let events: Vec<(String,)> = sqlx::query_as(
        "SELECT e.id FROM event e
         LEFT JOIN timetable tt ON tt.id = e.timetable_id
         LEFT JOIN roadmap_item r ON r.id = e.roadmap_item_id
         WHERE e.deleted_at IS NULL AND (tt.deleted_at IS NOT NULL OR r.deleted_at IS NOT NULL)",
    )
    .fetch_all(&mut **tx)
    .await?;
    for (id,) in events {
        soft_delete(tx, "event", &id, now).await?;
    }

    // 2. Surplus auto-placed sessions: the oldest stay.
    let surplus: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM (
           SELECT e.id, r.priority,
                  ROW_NUMBER() OVER (PARTITION BY e.timetable_id, e.roadmap_item_id ORDER BY e.created_at, e.id) AS n
           FROM event e JOIN roadmap_item r ON r.id = e.roadmap_item_id
           WHERE e.deleted_at IS NULL AND e.source = 'roadmap')
         WHERE n > priority",
    )
    .fetch_all(&mut **tx)
    .await?;
    for (id,) in surplus {
        soft_delete(tx, "event", &id, now).await?;
    }

    // 4. The active timetable must exist.
    if let Some(active) = crate::settings::get_active_timetable_id(tx).await? {
        let alive: Option<(String,)> =
            sqlx::query_as("SELECT id FROM timetable WHERE id = ? AND deleted_at IS NULL")
                .bind(&active)
                .fetch_optional(&mut **tx)
                .await?;
        if alive.is_none() {
            let next: Option<(String,)> = sqlx::query_as(
                "SELECT id FROM timetable WHERE deleted_at IS NULL ORDER BY created_at DESC, id DESC LIMIT 1",
            )
            .fetch_optional(&mut **tx)
            .await?;
            crate::settings::set_active_timetable_id(tx, next.as_ref().map(|r| r.0.as_str()), now)
                .await?;
        }
    }

    // 6. Nothing readable stays behind an erased diary key. No stamp: every device does the same.
    sqlx::query(
        "UPDATE diary_key SET pin_wrap = NULL, recovery_wrap = NULL WHERE status = 'erased'",
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE diary_entry SET nonce = NULL, ciphertext = NULL
         WHERE ciphertext IS NOT NULL AND key_id IN (SELECT id FROM diary_key WHERE status = 'erased')",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn repoint_category(
    tx: &mut Transaction<'_, Sqlite>,
    from: &str,
    to: &str,
    now: i64,
) -> AppResult<()> {
    for t in ["event", "roadmap_item"] {
        let sql = format!("SELECT id FROM {t} WHERE category_id = ? AND deleted_at IS NULL");
        let ids: Vec<(String,)> = sqlx::query_as(AssertSqlSafe(sql))
            .bind(from)
            .fetch_all(&mut **tx)
            .await?;
        for (id,) in ids {
            stamp_update(tx, t, &id, &[("category_id", to.into())], now).await?;
        }
    }
    Ok(())
}

pub async fn void_unearned_penalties(
    tx: &mut Transaction<'_, Sqlite>,
    now_ms: i64,
) -> AppResult<usize> {
    let mut void: Vec<String> = sqlx::query_scalar(
        "SELECT p.id FROM penalty_event p JOIN task t ON t.id = p.task_id
         WHERE p.state = 'pending' AND t.completed_at IS NOT NULL AND p.due_at IS NOT NULL
           AND t.completed_at <= p.due_at",
    )
    .fetch_all(&mut **tx)
    .await?;

    let daily: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, small_task_id, for_date FROM penalty_event
         WHERE state = 'pending' AND for_date IS NOT NULL",
    )
    .fetch_all(&mut **tx)
    .await?;
    for (id, small_task, date) in daily {
        let open = crate::pomodoro::open_small_tasks_at_end_of(tx, &date).await?;
        let earned = match small_task {
            Some(st) => open.contains(&st),
            None => !open.is_empty(),
        };
        if !earned {
            void.push(id);
        }
    }

    let mut n = 0;
    for id in void {
        n += usize::from(penalties::void_penalty(tx, &id, now_ms).await?);
    }
    Ok(n)
}
