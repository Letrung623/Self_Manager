use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use serde_json::Value;
use sha2::{Digest, Sha384};
use sqlx::query::Query;
use sqlx::sqlite::{
    SqliteArguments, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{AssertSqlSafe, Sqlite, SqlitePool, Transaction};

use crate::error::{AppError, AppResult};
use crate::platform::{Clock, RandomSource};
use crate::util::positions_for_insert;

const HLC_META: &str = "hlc_wall";

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn open_db(db_path: &Path, device_name: &str, clock: &dyn Clock, random: &dyn RandomSource) -> AppResult<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::io(
                format!("Không tạo được thư mục dữ liệu: {e}"),
                "db_dir_create",
            )
        })?;
    }

    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.to_string_lossy()))?
        .create_if_missing(true);
    connect(opts, 4, device_name, clock, random).await
}

pub async fn open_in_memory(device_name: &str, clock: &dyn Clock, random: &dyn RandomSource) -> AppResult<SqlitePool> {
    connect(SqliteConnectOptions::from_str("sqlite::memory:")?, 1, device_name, clock, random).await
}

async fn connect(
    opts: SqliteConnectOptions,
    max_connections: u32,
    device_name: &str,
    clock: &dyn Clock,
    random: &dyn RandomSource,
) -> AppResult<SqlitePool> {
    let opts = opts
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new().max_connections(max_connections).connect_with(opts).await?;

    run_migrations_and_init(&pool, device_name, clock, random).await?;
    Ok(pool)
}

/// Git may check a migration out with LF or CRLF, and sqlx hashes the raw bytes. A database made
/// by a build with the other line endings would be refused as "modified", so its recorded checksum
/// is updated. A migration whose text really changed is still refused.
async fn accept_other_line_endings(pool: &SqlitePool) -> AppResult<()> {
    let known: Option<(String,)> =
        sqlx::query_as("SELECT name FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'")
            .fetch_optional(pool)
            .await?;
    if known.is_none() {
        return Ok(());
    }
    for m in MIGRATOR.iter() {
        let lf = m.sql.as_str().replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        for text in [lf, crlf] {
            let other = Sha384::digest(text.as_bytes()).to_vec();
            if other != m.checksum.as_ref() {
                sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = ? AND checksum = ?")
                    .bind(m.checksum.as_ref())
                    .bind(m.version)
                    .bind(other)
                    .execute(pool)
                    .await?;
            }
        }
    }
    Ok(())
}

async fn run_migrations_and_init(
    pool: &SqlitePool,
    device_name: &str,
    clock: &dyn Clock,
    random: &dyn RandomSource,
) -> AppResult<()> {
    accept_other_line_endings(pool).await?;
    MIGRATOR.run(pool).await.map_err(|e| {
        AppError::io(
            format!("Lỗi nâng cấp cơ sở dữ liệu: {e}"),
            "migration_failed",
        )
    })?;

    let mut tx = pool.begin().await?;
    ensure_meta(&mut tx, "device_id", &random.new_uuid_v7(clock.now_ms())).await?;
    ensure_meta(&mut tx, "device_name", device_name).await?;
    let yesterday = (clock.today() - chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    ensure_meta(&mut tx, "last_closed_date", &yesterday).await?;
    ensure_meta(&mut tx, "change_counter", "0").await?;

    sqlx::query(
        "INSERT OR IGNORE INTO timer_state (id, run_id, status, phase, cycle, mode, phase_total_ms, phase_ends_at, remaining_ms)
         VALUES (1, NULL, 'idle', NULL, 1, 'continuous', 0, NULL, 0)",
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query("INSERT OR IGNORE INTO pin_attempt (kind, failures) VALUES ('pin', 0), ('recovery', 0)")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(())
}

async fn ensure_meta(tx: &mut Transaction<'_, Sqlite>, key: &str, default_val: &str) -> AppResult<()> {
    sqlx::query("INSERT OR IGNORE INTO app_meta (key, value) VALUES (?, ?)")
        .bind(key)
        .bind(default_val)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn get_meta(tx: &mut Transaction<'_, Sqlite>, key: &str) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT value FROM app_meta WHERE key = ?")
        .bind(key)
        .fetch_optional(&mut **tx)
        .await?)
}

pub async fn get_meta_number(tx: &mut Transaction<'_, Sqlite>, key: &str) -> AppResult<Option<i64>> {
    Ok(get_meta(tx, key).await?.and_then(|s| s.parse().ok()))
}

pub async fn set_meta(tx: &mut Transaction<'_, Sqlite>, key: &str, value: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO app_meta (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn device_id(tx: &mut Transaction<'_, Sqlite>) -> AppResult<String> {
    Ok(get_meta(tx, "device_id")
        .await?
        .unwrap_or_else(|| "local-device".to_string()))
}

pub async fn device_name(tx: &mut Transaction<'_, Sqlite>) -> AppResult<String> {
    Ok(get_meta(tx, "device_name")
        .await?
        .unwrap_or_else(|| "Windows".to_string()))
}

pub async fn next_local_seq(tx: &mut Transaction<'_, Sqlite>) -> AppResult<i64> {
    let next = change_counter(tx).await? + 1;
    set_meta(tx, "change_counter", &next.to_string()).await?;
    Ok(next)
}

pub async fn make_stamp(
    tx: &mut Transaction<'_, Sqlite>,
    now_ms: i64,
    seq: i64,
    dev_id: &str,
) -> AppResult<String> {
    let seen = get_meta_number(tx, HLC_META).await?.unwrap_or(0);
    let wall = now_ms.max(seen).max(0);
    if wall > seen {
        set_meta(tx, HLC_META, &wall.to_string()).await?;
    }
    Ok(format!("{wall:016}:{seq:010}:{dev_id}"))
}

pub async fn observe_stamp_wall(tx: &mut Transaction<'_, Sqlite>, wall: i64) -> AppResult<()> {
    let seen = get_meta_number(tx, HLC_META).await?.unwrap_or(0);
    if wall >= seen {
        set_meta(tx, HLC_META, &(wall + 1).to_string()).await?;
    }
    Ok(())
}

pub fn stamp_wall(stamp: &str) -> Option<i64> {
    let (wall, rest) = stamp.split_once(':')?;
    if wall.len() != 16 || !rest.contains(':') {
        return None;
    }
    wall.parse().ok()
}

pub async fn change_counter(tx: &mut Transaction<'_, Sqlite>) -> AppResult<i64> {
    Ok(get_meta_number(tx, "change_counter").await?.unwrap_or(0))
}

pub fn stamp_map(fields: &[&str], stamp: &str) -> String {
    update_stamp_map("{}", fields, stamp)
}

pub fn update_stamp_map(existing_json: &str, fields: &[&str], stamp: &str) -> String {
    let mut map: BTreeMap<String, String> =
        serde_json::from_str(existing_json).unwrap_or_default();
    for &f in fields {
        map.insert(f.to_string(), stamp.to_string());
    }
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}

/// Columns of a synced row by name. A write stamps exactly the columns it names.
pub type Cells<'a> = &'a [(&'a str, Value)];

type SqliteQuery<'q> = Query<'q, Sqlite, SqliteArguments>;

fn bind_cells<'q>(query: SqliteQuery<'q>, cells: Cells) -> SqliteQuery<'q> {
    cells.iter().fold(query, |q, (_, value)| match value {
        Value::String(s) => q.bind(s.clone()),
        Value::Bool(b) => q.bind(*b),
        number => q.bind(number.as_i64()),
    })
}

pub async fn insert_row(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    id: &str,
    now_ms: i64,
    cells: Cells<'_>,
) -> AppResult<()> {
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let names: Vec<&str> = cells.iter().map(|c| c.0).collect();
    let sql = format!(
        "INSERT INTO {table} (id, created_at, updated_at, updated_by, versions, local_seq, {}) VALUES (?, ?, ?, ?, ?, ?{})",
        names.join(", "),
        ", ?".repeat(names.len()),
    );
    let query = sqlx::query(AssertSqlSafe(sql))
        .bind(id)
        .bind(now_ms)
        .bind(now_ms)
        .bind(dev_id)
        .bind(stamp_map(&names, &stamp))
        .bind(seq);
    bind_cells(query, cells).execute(&mut **tx).await?;
    Ok(())
}

pub async fn update_row(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    id: &str,
    now_ms: i64,
    cells: Cells<'_>,
) -> AppResult<()> {
    let versions: String =
        sqlx::query_scalar(AssertSqlSafe(format!("SELECT versions FROM {table} WHERE id = ?")))
            .bind(id)
            .fetch_one(&mut **tx)
            .await?;
    let dev_id = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now_ms, seq, &dev_id).await?;
    let names: Vec<&str> = cells.iter().map(|c| c.0).collect();
    let sets: String = names.iter().map(|name| format!("{name} = ?, ")).collect();
    let sql = format!(
        "UPDATE {table} SET {sets}updated_at = ?, updated_by = ?, versions = ?, local_seq = ? WHERE id = ?"
    );
    bind_cells(sqlx::query(AssertSqlSafe(sql)), cells)
        .bind(now_ms)
        .bind(dev_id)
        .bind(update_stamp_map(&versions, &names, &stamp))
        .bind(seq)
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn delete_row(tx: &mut Transaction<'_, Sqlite>, table: &str, id: &str, now_ms: i64) -> AppResult<()> {
    update_row(tx, table, id, now_ms, &[("deleted_at", now_ms.into())]).await
}

pub async fn is_live(tx: &mut Transaction<'_, Sqlite>, table: &str, id: &str) -> AppResult<bool> {
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ? AND deleted_at IS NULL)");
    Ok(sqlx::query_scalar(AssertSqlSafe(sql)).bind(id).fetch_one(&mut **tx).await?)
}

/// Puts a row right after `after_id` (first when `None`). `others` are the rest of the list, in order, as (id, position).
pub async fn reorder_row(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    id: &str,
    after_id: Option<&str>,
    others: &[(String, String)],
    now_ms: i64,
) -> AppResult<()> {
    let at = match after_id {
        None => 0,
        Some(after) => {
            others.iter().position(|(other, _)| other == after).ok_or_else(|| {
                AppError::not_found("Không tìm thấy vị trí đích", format!("after_{table}_not_found"))
            })? + 1
        }
    };
    let positions: Vec<&str> = others.iter().map(|(_, pos)| pos.as_str()).collect();
    let mut ids: Vec<&str> = others.iter().map(|(other, _)| other.as_str()).collect();
    ids.insert(at, id);
    for (i, pos) in positions_for_insert(&positions, at) {
        update_row(tx, table, ids[i], now_ms, &[("position", pos.into())]).await?;
    }
    Ok(())
}
