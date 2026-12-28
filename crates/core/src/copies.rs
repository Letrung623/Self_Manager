use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::Serialize;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection, SqliteConnection, SqlitePool};

use crate::db;
use crate::error::{AppError, AppResult};
use crate::service::CoreService;

const DAYS_KEPT: usize = 3;
const STAGED: &str = "selfmanager.restore";
/// Added to the change counter of a restored database. Paired devices remember how far they had
/// read, so changes made after a restore must be numbered past anything sent before it.
const COUNTER_GAP: i64 = 1_000_000;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DataCopy {
    pub name: String,
    pub saved_at: i64,
    pub tasks: i64,
    pub events: i64,
    pub diary_pages: i64,
    pub notes: i64,
}

#[derive(Debug, Clone, Copy)]
struct Content {
    /// Deleted rows count too: they stay as tombstones, so ordinary use never lowers this.
    rows: i64,
    tasks: i64,
    events: i64,
    diary_pages: i64,
    notes: i64,
}

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError::io(format!("Không lưu được bản sao dữ liệu: {e}"), "copy_failed")
}

fn restore_failed(e: impl std::fmt::Display) -> AppError {
    AppError::io(format!("Không khôi phục được bản sao này: {e}"), "copy_restore_failed")
}

fn copy_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("selfmanager-{name}.db"))
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            let name = file.strip_prefix("selfmanager-")?.strip_suffix(".db")?;
            Some(name.to_string())
        })
        .filter(|n| chrono::NaiveDate::parse_from_str(n, "%Y-%m-%d").is_ok())
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    names
}

async fn content(conn: &mut SqliteConnection) -> AppResult<Content> {
    let has_notes: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'note')")
        .fetch_one(&mut *conn)
        .await?;
    let (note_rows, notes): (i64, i64) = if has_notes {
        sqlx::query_as("SELECT COUNT(*), COUNT(*) - COUNT(deleted_at) FROM note").fetch_one(&mut *conn).await?
    } else {
        (0, 0)
    };
    let (rows, tasks, events, diary_pages): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM task) + (SELECT COUNT(*) FROM small_task) + (SELECT COUNT(*) FROM event)
                  + (SELECT COUNT(*) FROM goal) + (SELECT COUNT(*) FROM roadmap_item) + (SELECT COUNT(*) FROM diary_entry),
                (SELECT COUNT(*) FROM task WHERE deleted_at IS NULL),
                (SELECT COUNT(*) FROM event WHERE deleted_at IS NULL),
                (SELECT COUNT(DISTINCT date) FROM diary_entry WHERE deleted_at IS NULL)",
    )
    .fetch_one(conn)
    .await?;
    Ok(Content { rows: rows + note_rows, tasks, events, diary_pages, notes })
}

/// Reads a copy without leaving `-wal` or `-shm` files beside it.
async fn peek(path: &Path) -> AppResult<Content> {
    let mut conn = SqliteConnectOptions::new().filename(path).read_only(true).immutable(true).connect().await?;
    let found = content(&mut conn).await;
    let _ = conn.close().await;
    found
}

/// Nothing in the app removes this many rows at once, so the database was lost and started again.
fn looks_lost(before: Content, now: Content) -> bool {
    before.rows >= 10 && now.rows * 2 < before.rows
}

async fn write_copy(pool: &SqlitePool, target: &Path) -> AppResult<()> {
    // VACUUM INTO writes a consistent copy of a live database, but only to a new file.
    let part = target.with_extension("part");
    if part.exists() {
        std::fs::remove_file(&part).map_err(failed)?;
    }
    sqlx::query("VACUUM INTO ?").bind(part.to_string_lossy().into_owned()).execute(pool).await?;
    std::fs::rename(&part, target).map_err(failed)
}

/// Brings today's copy up to date and keeps the newest three days. A database that is empty or has
/// lost most of its rows never replaces today's fuller copy, and the newest fuller copy outlives
/// the three days. Returns whether a copy was written.
pub async fn save(pool: &SqlitePool, dir: &Path, today: &str) -> AppResult<bool> {
    let now = content(&mut *pool.acquire().await?).await?;
    if now.rows == 0 {
        return Ok(false);
    }
    std::fs::create_dir_all(dir).map_err(failed)?;
    let target = copy_path(dir, today);
    if target.exists() && peek(&target).await.is_ok_and(|before| looks_lost(before, now)) {
        return Ok(false);
    }
    write_copy(pool, &target).await?;

    let mut kept_fuller = false;
    for (i, name) in names(dir).iter().enumerate() {
        let path = copy_path(dir, name);
        let fuller = !kept_fuller && peek(&path).await.is_ok_and(|before| looks_lost(before, now));
        kept_fuller |= fuller;
        if i >= DAYS_KEPT && !fuller {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(true)
}

/// Saves a copy when this version is about to change the database's tables. A failure stops the
/// upgrade.
pub async fn save_before_upgrade(db_path: &Path, dir: &Path, today: &str) -> AppResult<()> {
    if !db_path.exists() {
        return Ok(());
    }
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(db_path)).await?;
    let saved = async {
        let has_tables: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = '_sqlx_migrations')")
                .fetch_one(&pool)
                .await?;
        if !has_tables {
            return Ok(());
        }
        let done: Option<i64> =
            sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations").fetch_one(&pool).await?;
        let newest = db::MIGRATOR.iter().map(|m| m.version).max();
        if done.is_some() && done < newest {
            save(&pool, dir, today).await?;
        }
        Ok(())
    }
    .await;
    pool.close().await;
    saved
}

/// Moves copies from the folder used up to 0.4.3.
pub fn adopt(old_dir: &Path, dir: &Path) {
    for name in names(old_dir) {
        let (from, to) = (copy_path(old_dir, &name), copy_path(dir, &name));
        if !to.exists() && std::fs::create_dir_all(dir).is_ok() {
            let _ = std::fs::rename(from, to);
        }
    }
    // Refused while anything is left inside.
    let _ = std::fs::remove_dir(old_dir);
}

/// Removes the `selfmanager.bak-*` files that versions up to 0.4.3 wrote beside the database.
pub async fn remove_old_format(pool: &SqlitePool, db_path: &Path) -> AppResult<()> {
    if content(&mut *pool.acquire().await?).await?.rows == 0 {
        return Ok(());
    }
    let Some(Ok(entries)) = db_path.parent().map(std::fs::read_dir) else { return Ok(()) };
    for e in entries.flatten() {
        if e.file_name().to_string_lossy().starts_with("selfmanager.bak-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(())
}

/// The copy to offer: the newest that opens and holds something, and only while the app is empty.
/// A new user has no copy, so there is nothing to offer.
pub async fn offer(pool: &SqlitePool, dir: &Path) -> AppResult<Option<DataCopy>> {
    let names = names(dir);
    if names.is_empty() || content(&mut *pool.acquire().await?).await?.rows > 0 {
        return Ok(None);
    }
    for name in names {
        let path = copy_path(dir, &name);
        let Ok(c) = peek(&path).await else { continue };
        if c.rows == 0 {
            continue;
        }
        let saved_at = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        return Ok(Some(DataCopy { name, saved_at, tasks: c.tasks, events: c.events, diary_pages: c.diary_pages, notes: c.notes }));
    }
    Ok(None)
}

/// Prepares the copy `name` to take the empty database's place at the next start
/// ([`finish_restore`]). Refused while the app holds data, which would be lost.
pub async fn stage_restore(svc: &CoreService, dir: &Path, db_path: &Path, name: &str) -> AppResult<()> {
    if !names(dir).iter().any(|n| n == name) {
        return Err(AppError::io("Không tìm thấy bản sao này", "copy_missing"));
    }
    let _guard = svc.write_lock.lock().await;
    if content(&mut *svc.pool.acquire().await?).await?.rows > 0 {
        return Err(AppError::conflict("App đang có dữ liệu nên không khôi phục đè lên", "app_not_empty"));
    }
    let part = db_path.with_file_name("selfmanager.restore-part");
    remove_database(&part).map_err(restore_failed)?;
    let prepared = async {
        std::fs::copy(copy_path(dir, name), &part).map_err(restore_failed)?;
        let copy = db::open_db(&part, "", svc.plat.clock.as_ref(), svc.plat.random.as_ref()).await?;
        let checked = check_and_renumber(&copy).await;
        copy.close().await;
        checked?;
        std::fs::rename(&part, db_path.with_file_name(STAGED)).map_err(restore_failed)
    }
    .await;
    if prepared.is_err() {
        let _ = remove_database(&part);
    }
    prepared
}

async fn check_and_renumber(copy: &SqlitePool) -> AppResult<()> {
    let check: String = sqlx::query_scalar("PRAGMA quick_check(1)").fetch_one(copy).await?;
    if check != "ok" {
        return Err(restore_failed("file đã bị hỏng"));
    }
    let mut tx = copy.begin().await?;
    let counter = db::change_counter(&mut tx).await? + COUNTER_GAP;
    db::set_meta(&mut tx, "change_counter", &counter.to_string()).await?;
    tx.commit().await?;
    Ok(())
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(suffix);
    p.into()
}

fn remove_if_there(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn remove_database(path: &Path) -> std::io::Result<()> {
    ["", "-wal", "-shm"].iter().try_for_each(|s| remove_if_there(&beside(path, s)))
}

/// Puts a prepared copy in place. Runs before the database is opened. If it cannot, the copy is
/// dropped and the app goes on with the data it had. Returns whether the data was replaced.
pub fn finish_restore(db_path: &Path) -> bool {
    let staged = db_path.with_file_name(STAGED);
    if !staged.exists() {
        return false;
    }
    // The process that asked for this may still be closing.
    for _ in 0..50 {
        if swap_in(&staged, db_path).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = remove_if_there(&staged);
    false
}

fn swap_in(staged: &Path, db_path: &Path) -> std::io::Result<()> {
    // SQLite would replay an old log into the new file, so the log moves away first, and comes
    // back if the swap fails.
    let (wal, aside) = (beside(db_path, "-wal"), beside(db_path, "-wal-old"));
    let moved = wal.exists();
    if moved {
        std::fs::rename(&wal, &aside)?;
    }
    if let Err(e) = remove_if_there(&beside(db_path, "-shm")).and_then(|()| std::fs::rename(staged, db_path)) {
        if moved {
            let _ = std::fs::rename(&aside, &wal);
        }
        return Err(e);
    }
    let _ = remove_if_there(&aside);
    Ok(())
}
