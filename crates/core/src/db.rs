use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use sha2::{Digest, Sha384};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Sqlite, SqlitePool, Transaction};

use crate::error::AppResult;
use crate::platform::{Clock, RandomSource};

const HLC_META: &str = "hlc_wall";

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn open_db(db_path: &Path, device_name: &str, clock: &dyn Clock, random: &dyn RandomSource) -> AppResult<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            crate::error::AppError::io(
                format!("Không tạo được thư mục dữ liệu: {e}"),
                "db_dir_create",
            )
        })?;
    }

    backup_before_migration(db_path)?;

    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.to_string_lossy()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await?;

    run_migrations_and_init(&pool, device_name, clock, random).await?;
    Ok(pool)
}

pub async fn open_in_memory(device_name: &str, clock: &dyn Clock, random: &dyn RandomSource) -> AppResult<SqlitePool> {
    let opts = SqliteConnectOptions::from_str("sqlite::memory:")?
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?;

    run_migrations_and_init(&pool, device_name, clock, random).await?;
    Ok(pool)
}

fn backup_before_migration(db_path: &Path) -> AppResult<()> {
    if !db_path.exists() {
        return Ok(());
    }
    let version = MIGRATOR
        .iter()
        .map(|m| m.version)
        .max()
        .unwrap_or(1);
    let file_name = format!("selfmanager.bak-{version}");
    if let Some(parent) = db_path.parent() {
        let bak_path = parent.join(file_name);
        std::fs::copy(db_path, &bak_path).map_err(|e| {
            crate::error::AppError::io(
                format!("Không thể sao lưu cơ sở dữ liệu trước khi nâng cấp: {e}"),
                "pre_migration_backup_failed",
            )
        })?;
    }
    Ok(())
}

const DAILY_COPIES_KEPT: usize = 7;

/// Keeps a copy of the database per day in `dir`, the newest seven. An empty database is not
/// copied, so after a loss it cannot push the good copies out. Returns whether a copy was made.
pub async fn daily_copy(pool: &SqlitePool, dir: &Path, today: &str, again: bool) -> AppResult<bool> {
    let failed = |e: std::io::Error| {
        crate::error::AppError::io(format!("Không lưu được bản sao hằng ngày: {e}"), "daily_copy_failed")
    };
    let copy = dir.join(format!("selfmanager-{today}.db"));
    if copy.exists() && !again {
        return Ok(false);
    }
    let (has_data,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM task) OR EXISTS (SELECT 1 FROM small_task) OR EXISTS (SELECT 1 FROM event)
             OR EXISTS (SELECT 1 FROM goal) OR EXISTS (SELECT 1 FROM roadmap_item) OR EXISTS (SELECT 1 FROM diary_entry)",
    )
    .fetch_one(pool)
    .await?;
    if !has_data {
        return Ok(false);
    }
    std::fs::create_dir_all(dir).map_err(failed)?;
    // VACUUM INTO writes a consistent copy of a live database, but only to a new file.
    let part = copy.with_extension("part");
    if part.exists() {
        std::fs::remove_file(&part).map_err(failed)?;
    }
    sqlx::query("VACUUM INTO ?").bind(part.to_string_lossy().into_owned()).execute(pool).await?;
    std::fs::rename(&part, &copy).map_err(failed)?;

    let mut copies: Vec<_> = std::fs::read_dir(dir)
        .map_err(failed)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("selfmanager-") && name.ends_with(".db")
        })
        .collect();
    copies.sort();
    for old in copies.iter().rev().skip(DAILY_COPIES_KEPT) {
        let _ = std::fs::remove_file(old);
    }
    Ok(true)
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
        crate::error::AppError::io(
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

    sqlx::query("INSERT OR IGNORE INTO pin_attempt (kind, failures, last_failure_at) VALUES ('pin', 0, NULL)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT OR IGNORE INTO pin_attempt (kind, failures, last_failure_at) VALUES ('recovery', 0, NULL)")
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
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM app_meta WHERE key = ?")
        .bind(key)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(row.map(|r| r.0))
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
    let cur = get_meta(tx, "change_counter")
        .await?
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let next = cur + 1;
    set_meta(tx, "change_counter", &next.to_string()).await?;
    Ok(next)
}

/// Hybrid logical clock stamp `<wall ms>:<change counter>:<device id>`, ordered as text.
/// The wall part never runs behind a stamp this device has already produced or merged, so an
/// edit made after reading a peer's value always wins over it, even if the clocks differ.
pub async fn make_stamp(
    tx: &mut Transaction<'_, Sqlite>,
    now_ms: i64,
    seq: i64,
    dev_id: &str,
) -> AppResult<String> {
    let seen = get_meta(tx, HLC_META)
        .await?
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let wall = now_ms.max(seen).max(0);
    if wall > seen {
        set_meta(tx, HLC_META, &wall.to_string()).await?;
    }
    Ok(format!("{wall:016}:{seq:010}:{dev_id}"))
}

/// Records the wall part of a merged stamp so that later local stamps sort after it.
pub async fn observe_stamp_wall(tx: &mut Transaction<'_, Sqlite>, wall: i64) -> AppResult<()> {
    let seen = get_meta(tx, HLC_META)
        .await?
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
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
    Ok(get_meta(tx, "change_counter")
        .await?
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0))
}

pub fn stamp_map(fields: &[&str], stamp: &str) -> String {
    let mut map = BTreeMap::new();
    for &f in fields {
        map.insert(f, stamp);
    }
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}

pub fn update_stamp_map(existing_json: &str, fields: &[&str], stamp: &str) -> String {
    let mut map: BTreeMap<String, String> =
        serde_json::from_str(existing_json).unwrap_or_default();
    for &f in fields {
        map.insert(f.to_string(), stamp.to_string());
    }
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}
