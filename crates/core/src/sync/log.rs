use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::engine::SyncEngine;
use crate::db;
use crate::error::AppResult;
use crate::service::CoreService;

const LOG_META: &str = "sync_log";
const KEEP: usize = 100;
const JOIN_LAST: usize = 6;
const JOIN_WITHIN_MS: i64 = 10 * 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SyncLogKind {
    Connected,
    Received,
    Disconnected,
    Problem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncLogEntry {
    #[ts(type = "number")]
    pub first_at: i64,
    #[ts(type = "number")]
    pub last_at: i64,
    pub count: u32,
    pub device_name: String,
    pub kind: SyncLogKind,
    pub reason: Option<String>,
}

fn add(log: &mut Vec<SyncLogEntry>, new: SyncLogEntry) {
    let same = log.iter_mut().rev().take(JOIN_LAST).find(|e| {
        e.kind == new.kind
            && e.reason == new.reason
            && e.device_name == new.device_name
            && (0..=JOIN_WITHIN_MS).contains(&(new.last_at - e.last_at))
    });
    match same {
        Some(e) => {
            e.last_at = new.last_at;
            e.count += 1;
        }
        None => log.push(new),
    }
    let extra = log.len().saturating_sub(KEEP);
    log.drain(..extra);
}

impl SyncEngine {
    pub(super) async fn note(&self, device_id: &str, kind: SyncLogKind, reason: Option<&str>) {
        if let Some(svc) = self.service() {
            let _ = svc.sync_log_add(device_id, kind, reason).await;
        }
    }
}

impl CoreService {
    async fn sync_log_add(&self, device_id: &str, kind: SyncLogKind, reason: Option<&str>) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let name: Option<String> = sqlx::query_scalar("SELECT name FROM paired_device WHERE device_id = ?")
            .bind(device_id)
            .fetch_optional(&mut *tx)
            .await?;
        let mut log = read(&mut tx).await?;
        let now = self.plat.clock.now_ms();
        add(
            &mut log,
            SyncLogEntry {
                first_at: now,
                last_at: now,
                count: 1,
                device_name: name.unwrap_or_default(),
                kind,
                reason: reason.map(str::to_string),
            },
        );
        db::set_meta(&mut tx, LOG_META, &serde_json::to_string(&log).unwrap_or_default()).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn sync_log(&self) -> AppResult<Vec<SyncLogEntry>> {
        let mut tx = self.pool.begin().await?;
        let mut log = read(&mut tx).await?;
        log.reverse();
        log.sort_by_key(|e| std::cmp::Reverse(e.last_at));
        Ok(log)
    }
}

async fn read(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>) -> AppResult<Vec<SyncLogEntry>> {
    let raw = db::get_meta(tx, LOG_META).await?;
    Ok(raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(at: i64, kind: SyncLogKind) -> SyncLogEntry {
        SyncLogEntry { first_at: at, last_at: at, count: 1, device_name: "A".into(), kind, reason: None }
    }

    #[test]
    fn repeats_are_joined_and_the_log_stays_short() {
        let mut log = Vec::new();
        for i in 0..5 {
            add(&mut log, entry(i * 1000, SyncLogKind::Connected));
            add(&mut log, entry(i * 1000 + 500, SyncLogKind::Disconnected));
        }
        assert_eq!(log.iter().map(|e| e.count).collect::<Vec<_>>(), [5, 5]);
        assert_eq!((log[0].first_at, log[0].last_at), (0, 4000));
        for i in 1..300 {
            add(&mut log, entry(i * 2 * JOIN_WITHIN_MS, SyncLogKind::Received));
        }
        assert_eq!(log.len(), KEEP);
    }
}
