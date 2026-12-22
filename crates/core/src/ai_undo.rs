//! Undo for timetable changes made by an outside AI app (MCP).
//!
//! Before each such change a snapshot is stored in `ai_undo` (device-local: not synced, not
//! backed up): the timetable it touches with its events, every category, and which timetable
//! is active. "Hoàn lại" brings those back through the normal service methods, so the
//! restore is stamped and synced like any edit. A snapshot is removed once used, or after
//! [`KEEP_MS`].

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::service::CoreService;
use crate::settings;
use crate::timetable::{self, EventSaveInput, EventSource};

/// Snapshots older than this are dropped: 5 days.
pub const KEEP_MS: i64 = 5 * 24 * 3600 * 1000;

/// What the AI is about to change.
#[derive(Debug, Clone)]
pub enum UndoTarget {
    /// An existing timetable (rename, activate, delete).
    Timetable(String),
    /// The timetable that holds this event (edit or delete the event).
    Event(String),
    /// A timetable that does not exist yet; its id is set with [`CoreService::ai_undo_set_timetable`].
    NewTimetable,
    /// An event added to this timetable.
    EventIn(String),
    /// Categories only.
    Categories,
}

/// One undo the user can still use, for the timetable page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AiUndo {
    pub id: String,
    pub created_at: i64,
    pub expires_at: i64,
    /// Name of the AI app, as it introduced itself.
    pub client: String,
    /// The MCP tool it called, like `save_event`.
    pub action: String,
    pub timetable_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SnapEvent {
    id: String,
    category_id: Option<String>,
    weekday: Option<i64>,
    start: Option<String>,
    end: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SnapTimetable {
    name: String,
    events: Vec<SnapEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SnapCategory {
    id: String,
    name: String,
    color: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Snapshot {
    timetable_id: Option<String>,
    /// `None` with a `timetable_id`: the timetable did not exist before (the AI created it).
    before: Option<SnapTimetable>,
    categories: Vec<SnapCategory>,
    active_id: Option<String>,
}

/// What a restore could not bring back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AiUndoResult {
    /// Events that were incomplete (waiting for review) and could not be recreated.
    pub skipped_events: i64,
    /// Categories the AI added that are now in use, so they stay.
    pub kept_categories: i64,
}

fn snap_events(events: Vec<timetable::Event>) -> Vec<SnapEvent> {
    events
        .into_iter()
        // Roadmap sessions belong to the roadmap and are placed again by it.
        .filter(|e| e.source != EventSource::Roadmap)
        .map(|e| SnapEvent {
            id: e.id,
            category_id: e.category_id,
            weekday: e.weekday,
            start: e.start,
            end: e.end,
            note: e.note,
        })
        .collect()
}

fn not_found() -> AppError {
    AppError::not_found("Bản hoàn lại này không còn nữa", "undo_not_found")
}

impl CoreService {
    /// Stores a snapshot before an AI change and returns its id.
    pub async fn ai_undo_capture(&self, client: &str, action: &str, target: UndoTarget) -> AppResult<String> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let timetable_id = match target {
            UndoTarget::Timetable(id) | UndoTarget::EventIn(id) => Some(id),
            UndoTarget::Event(event_id) => {
                let row: Option<(String,)> =
                    sqlx::query_as("SELECT timetable_id FROM event WHERE id = ? AND deleted_at IS NULL")
                        .bind(&event_id)
                        .fetch_optional(&mut *tx)
                        .await?;
                row.map(|r| r.0)
            }
            UndoTarget::NewTimetable | UndoTarget::Categories => None,
        };
        let before = match &timetable_id {
            Some(id) => match timetable::get_timetable(&mut tx, id).await {
                Ok(t) => Some(SnapTimetable { name: t.timetable.name, events: snap_events(t.events) }),
                // The tool will fail on a missing timetable; nothing to keep.
                Err(_) => None,
            },
            None => None,
        };
        let categories = timetable::list_categories(&mut tx)
            .await?
            .into_iter()
            .map(|c| SnapCategory { id: c.id, name: c.name, color: c.color })
            .collect();
        let active_id = settings::get_active_timetable_id(&mut tx).await?;
        let timetable_name = before.as_ref().map(|b| b.name.clone());
        let snapshot = Snapshot {
            timetable_id: if before.is_some() { timetable_id } else { None },
            before,
            categories,
            active_id,
        };
        let now = self.plat.clock.now_ms();
        let id = self.plat.random.new_uuid_v7(now);
        let json = serde_json::to_string(&snapshot).map_err(|_| AppError::io("Lỗi tuần tự hóa JSON", "serialize_error"))?;
        sqlx::query(
            "INSERT INTO ai_undo (id, created_at, client, action, timetable_id, timetable_name, snapshot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(now)
        .bind(client.chars().take(64).collect::<String>())
        .bind(action)
        .bind(&snapshot.timetable_id)
        .bind(&timetable_name)
        .bind(json)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Records the timetable an AI just created, so undo deletes it.
    pub async fn ai_undo_set_timetable(&self, id: &str, timetable_id: &str, name: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let row: Option<(String,)> = sqlx::query_as("SELECT snapshot FROM ai_undo WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        let mut snap: Snapshot = row
            .and_then(|r| serde_json::from_str(&r.0).ok())
            .ok_or_else(not_found)?;
        snap.timetable_id = Some(timetable_id.to_string());
        snap.before = None;
        let json = serde_json::to_string(&snap).map_err(|_| AppError::io("Lỗi tuần tự hóa JSON", "serialize_error"))?;
        sqlx::query("UPDATE ai_undo SET snapshot = ?, timetable_id = ?, timetable_name = ? WHERE id = ?")
            .bind(json)
            .bind(timetable_id)
            .bind(name)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Drops a snapshot whose change did not happen.
    pub async fn ai_undo_discard(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        sqlx::query("DELETE FROM ai_undo WHERE id = ?").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    /// Undos still available, newest first.
    pub async fn ai_undo_list(&self) -> AppResult<Vec<AiUndo>> {
        let _guard = self.write_lock.lock().await;
        let since = self.plat.clock.now_ms() - KEEP_MS;
        let rows: Vec<(String, i64, String, String, Option<String>)> = sqlx::query_as(
            "SELECT id, created_at, client, action, timetable_name FROM ai_undo
             WHERE created_at > ? ORDER BY created_at DESC, id DESC",
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, created_at, client, action, timetable_name)| AiUndo {
                id,
                created_at,
                expires_at: created_at + KEEP_MS,
                client,
                action,
                timetable_name,
            })
            .collect())
    }

    /// Brings timetables back to how they were before this AI change. Changes made after it
    /// to the same timetable are undone too.
    pub async fn ai_undo_restore(&self, id: &str) -> AppResult<AiUndoResult> {
        let snap: Snapshot = {
            let _guard = self.write_lock.lock().await;
            let since = self.plat.clock.now_ms() - KEEP_MS;
            let row: Option<(String,)> = sqlx::query_as("SELECT snapshot FROM ai_undo WHERE id = ? AND created_at > ?")
                .bind(id)
                .bind(since)
                .fetch_optional(&self.pool)
                .await?;
            row.and_then(|r| serde_json::from_str(&r.0).ok()).ok_or_else(not_found)?
        };
        let mut result = AiUndoResult::default();

        // Categories first: events point at them.
        let now_cats = self.category_list().await?;
        let mut cat_ids: HashMap<String, String> = HashMap::new();
        for c in &snap.categories {
            match now_cats.iter().find(|n| n.id == c.id) {
                Some(n) => {
                    if n.name != c.name || n.color != c.color {
                        self.category_save(Some(&c.id), &c.name, c.color).await?;
                    }
                    cat_ids.insert(c.id.clone(), c.id.clone());
                }
                None => {
                    let made = self.category_save(None, &c.name, c.color).await?;
                    cat_ids.insert(c.id.clone(), made.id);
                }
            }
        }
        let added_cats: Vec<String> =
            now_cats.iter().filter(|n| !snap.categories.iter().any(|c| c.id == n.id)).map(|n| n.id.clone()).collect();

        let mut active_target = snap.active_id.clone();
        match (&snap.timetable_id, &snap.before) {
            (Some(tid), None) => {
                if self.timetable_get(tid).await.is_ok() {
                    // An active timetable cannot be deleted: put the old active one back first.
                    let active = self.timetable_list().await?.into_iter().find(|t| t.is_active).map(|t| t.id);
                    if active.as_ref() == Some(tid) {
                        self.set_active(snap.active_id.as_deref()).await?;
                    }
                    self.timetable_delete(tid).await?;
                }
            }
            (Some(tid), Some(before)) => {
                let (live_id, now_events) = match self.timetable_get(tid).await {
                    Ok(t) => {
                        if t.timetable.name != before.name {
                            self.timetable_rename(tid, &before.name).await?;
                        }
                        (tid.clone(), snap_events(t.events))
                    }
                    Err(_) => {
                        let made = self.timetable_create(Some(&before.name)).await?;
                        if snap.active_id.as_deref() == Some(tid) {
                            active_target = Some(made.id.clone());
                        }
                        (made.id, Vec::new())
                    }
                };
                for e in &now_events {
                    if !before.events.iter().any(|b| b.id == e.id) {
                        self.event_delete(&e.id).await?;
                    }
                }
                for b in &before.events {
                    let current = now_events.iter().find(|e| e.id == b.id);
                    let category = b.category_id.as_ref().and_then(|c| cat_ids.get(c)).cloned();
                    let same = current.is_some_and(|e| {
                        e.category_id == category
                            && e.weekday == b.weekday
                            && e.start == b.start
                            && e.end == b.end
                            && e.note == b.note
                    });
                    if same {
                        continue;
                    }
                    let (Some(category), Some(weekday), Some(start), Some(end)) =
                        (category, b.weekday, b.start.clone(), b.end.clone())
                    else {
                        result.skipped_events += 1;
                        continue;
                    };
                    self.event_save(EventSaveInput {
                        id: current.map(|e| e.id.clone()),
                        timetable_id: live_id.clone(),
                        category_id: category,
                        weekday,
                        start,
                        end,
                        note: b.note.clone(),
                    })
                    .await?;
                }
            }
            _ => {}
        }

        // Categories the AI added go last, once no event of ours uses them.
        for c in added_cats {
            if self.category_delete(&c).await.is_err() {
                result.kept_categories += 1;
            }
        }

        // Only put the active timetable back when this change was about that timetable.
        let current_active = self.timetable_list().await?.into_iter().find(|t| t.is_active).map(|t| t.id);
        let touched = snap.timetable_id.as_ref();
        let concerns_it = touched.is_some()
            && (current_active.as_ref() == touched || snap.active_id.as_ref() == touched);
        if concerns_it && current_active != active_target {
            self.set_active(active_target.as_deref()).await?;
        }

        {
            let _guard = self.write_lock.lock().await;
            sqlx::query("DELETE FROM ai_undo WHERE id = ?").bind(id).execute(&self.pool).await?;
        }
        self.emit_data_changed(&["timetable", "roadmap", "ai_undo"]);
        Ok(result)
    }
}

impl CoreService {
    async fn set_active(&self, id: Option<&str>) -> AppResult<()> {
        match id {
            // Activation can be refused (events waiting for review); the restore goes on.
            Some(a) => {
                let _ = self.timetable_activate(a).await;
            }
            None => {
                let _guard = self.write_lock.lock().await;
                let mut tx = self.pool.begin().await?;
                settings::set_active_timetable_id(&mut tx, None, self.plat.clock.now_ms()).await?;
                tx.commit().await?;
            }
        }
        Ok(())
    }
}

/// Run by the scheduler: drops snapshots past their time.
pub(crate) async fn purge_expired(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, now_ms: i64) -> AppResult<u64> {
    let done = sqlx::query("DELETE FROM ai_undo WHERE created_at <= ?")
        .bind(now_ms - KEEP_MS)
        .execute(&mut **tx)
        .await?;
    Ok(done.rows_affected())
}
