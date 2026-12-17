//! Encrypted pages. Each device writes only its own row per date; readers combine the rows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};

use crate::crypto::{self, Key};
use crate::db::{device_id, device_name, make_stamp, next_local_seq, stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::sync::merge::ENTRY_UNIT;

/// Device id → stamp of the newest version of a page the writer had read.
pub type Seen = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
struct Plain {
    text: String,
    device_name: String,
}

struct Version {
    device: String,
    key_id: String,
    nonce: Vec<u8>,
    ciphertext: Vec<u8>,
    seen: Seen,
    stamp: String,
    updated_at: i64,
}

pub struct Opened {
    pub text: String,
    pub saved_at: Option<i64>,
    /// Every version this text takes into account.
    pub seen: Seen,
    /// True when the text exists only as a combination of several versions.
    combined: bool,
}

/// Pages restored from another diary carry `~<tag>` after the original writer's id.
fn aad(date: &str, device: &str, key_id: &str) -> Vec<u8> {
    let writer = device.split('~').next().unwrap_or(device);
    format!("{date}|{writer}|{key_id}").into_bytes()
}

fn note_seen(seen: &mut Seen, device: &str, stamp: &str) {
    let e = seen.entry(device.to_string()).or_default();
    if stamp > e.as_str() {
        *e = stamp.to_string();
    }
}

/// Versions of a date that no other version has already taken into account, oldest first.
async fn live_versions(tx: &mut Transaction<'_, Sqlite>, date: &str) -> AppResult<Vec<Version>> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, Vec<u8>, Vec<u8>, String, String, i64)> = sqlx::query_as(
        "SELECT device_id, key_id, nonce, ciphertext, seen, versions, updated_at FROM diary_entry
         WHERE date = ? AND deleted_at IS NULL AND ciphertext IS NOT NULL AND nonce IS NOT NULL",
    )
    .bind(date)
    .fetch_all(&mut **tx)
    .await?;
    let all: Vec<Version> = rows
        .into_iter()
        .map(|(device, key_id, nonce, ciphertext, seen, versions, updated_at)| {
            let versions: Seen = serde_json::from_str(&versions).unwrap_or_default();
            Version {
                device,
                key_id,
                nonce,
                ciphertext,
                seen: serde_json::from_str(&seen).unwrap_or_default(),
                stamp: versions.get(ENTRY_UNIT).cloned().unwrap_or_default(),
                updated_at,
            }
        })
        .collect();
    let covered: Vec<bool> = all
        .iter()
        .map(|v| {
            all.iter().any(|o| {
                o.device != v.device && o.seen.get(&v.device).is_some_and(|s| *s >= v.stamp)
            })
        })
        .collect();
    let mut live: Vec<Version> =
        all.into_iter().zip(covered).filter(|(_, c)| !c).map(|(v, _)| v).collect();
    live.sort_by(|a, b| a.stamp.cmp(&b.stamp));
    Ok(live)
}

/// Reads a date with the given keys. Versions under other keys are left alone.
pub async fn read(
    tx: &mut Transaction<'_, Sqlite>,
    date: &str,
    ring: &[(&str, &Key)],
) -> AppResult<Opened> {
    let mut seen = Seen::new();
    let mut saved_at = None;
    let mut kept: Vec<Plain> = Vec::new();
    for v in live_versions(tx, date).await? {
        let Some((_, key)) = ring.iter().find(|(id, _)| *id == v.key_id) else { continue };
        let plain = crypto::open(key, &v.nonce, &v.ciphertext, &aad(date, &v.device, &v.key_id))
            .and_then(|raw| serde_json::from_slice::<Plain>(&raw).ok())
            .ok_or_else(|| AppError::io("Trang nhật ký này bị hỏng", "diary_page_damaged"))?;
        for (d, s) in &v.seen {
            note_seen(&mut seen, d, s);
        }
        note_seen(&mut seen, &v.device, &v.stamp);
        saved_at = saved_at.max(Some(v.updated_at));
        // A text contained in another adds nothing.
        if kept.iter().any(|k| k.text.contains(&plain.text)) {
            continue;
        }
        kept.retain(|k| !plain.text.contains(&k.text));
        kept.push(plain);
    }

    let mut text = String::new();
    for (i, p) in kept.iter().enumerate() {
        if i > 0 {
            text.push_str(&format!("\n\n--- Bản từ {} ---\n\n", p.device_name));
        }
        text.push_str(&p.text);
    }
    Ok(Opened { text, saved_at, seen, combined: kept.len() > 1 })
}

/// Reads a date and, if several devices wrote it, stores the combined page.
pub async fn read_and_settle(
    tx: &mut Transaction<'_, Sqlite>,
    date: &str,
    key_id: &str,
    key: &Key,
    plat: &Platform,
) -> AppResult<Opened> {
    let mut page = read(tx, date, &[(key_id, key)]).await?;
    if page.combined {
        page.saved_at =
            Some(write(tx, date, key_id, key, &page.text, &mut page.seen, plat).await?);
    }
    Ok(page)
}

/// Writes this device's row and records the new version in `seen`.
async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    date: &str,
    key_id: &str,
    key: &Key,
    text: &str,
    seen: &mut Seen,
    plat: &Platform,
) -> AppResult<i64> {
    let me = device_id(tx).await?;
    let plain = Plain { text: text.to_string(), device_name: device_name(tx).await? };
    let plain = zeroize::Zeroizing::new(
        serde_json::to_vec(&plain)
            .map_err(|_| AppError::io("Không lưu được nhật ký", "diary_json"))?,
    );
    let (nonce, ct) = crypto::seal(key, &plain, &aad(date, &me, key_id), plat.random.as_ref())?;
    let now = plat.clock.now_ms();
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now, seq, &me).await?;
    let seen_json = serde_json::to_string(seen).unwrap_or_else(|_| "{}".into());
    sqlx::query(
        "INSERT INTO diary_entry (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, date, device_id, key_id, nonce, ciphertext, seen)
         VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET updated_at = excluded.updated_at, updated_by = excluded.updated_by,
           deleted_at = NULL, versions = excluded.versions, local_seq = excluded.local_seq,
           key_id = excluded.key_id, nonce = excluded.nonce, ciphertext = excluded.ciphertext, seen = excluded.seen",
    )
    .bind(format!("{date}:{me}"))
    .bind(now)
    .bind(now)
    .bind(&me)
    .bind(stamp_map(&[ENTRY_UNIT], &stamp))
    .bind(seq)
    .bind(date)
    .bind(&me)
    .bind(key_id)
    .bind(&nonce[..])
    .bind(ct)
    .bind(seen_json)
    .execute(&mut **tx)
    .await?;
    note_seen(seen, &me, &stamp);
    Ok(now)
}

/// Saves what the owner typed. `seen` holds the versions the owner had on screen: a version
/// that a sync brought in meanwhile is not among them, so it stays and is combined later.
pub async fn save(
    tx: &mut Transaction<'_, Sqlite>,
    date: &str,
    key_id: &str,
    key: &Key,
    text: &str,
    seen: &mut Seen,
    plat: &Platform,
) -> AppResult<i64> {
    let current = read(tx, date, &[(key_id, key)]).await?;
    match current.saved_at {
        None if text.trim().is_empty() => Ok(plat.clock.now_ms()), // empty pages are not stored
        Some(at) if text == current.text && !current.combined => Ok(at),
        _ => write(tx, date, key_id, key, text, seen, plat).await,
    }
}

/// Moves every page readable with `from` under `to`, combining with pages already there.
pub async fn rekey(
    tx: &mut Transaction<'_, Sqlite>,
    from: (&str, &Key),
    to: (&str, &Key),
    plat: &Platform,
) -> AppResult<()> {
    for date in dates_under(tx, from.0).await? {
        let mut page = read(tx, &date, &[from, to]).await?;
        if !page.text.trim().is_empty() {
            write(tx, &date, to.0, to.1, &page.text, &mut page.seen, plat).await?;
        }
    }
    Ok(())
}

/// Dates that still have an uncovered page under this key.
pub async fn dates_under(tx: &mut Transaction<'_, Sqlite>, key_id: &str) -> AppResult<Vec<String>> {
    let dates: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT date FROM diary_entry
         WHERE key_id = ? AND deleted_at IS NULL AND ciphertext IS NOT NULL ORDER BY date",
    )
    .bind(key_id)
    .fetch_all(&mut **tx)
    .await?;
    let mut out = Vec::new();
    for d in dates {
        if live_versions(tx, &d).await?.iter().any(|v| v.key_id == key_id) {
            out.push(d);
        }
    }
    Ok(out)
}

/// Written dates before `before` (exclusive), newest first.
pub async fn dates_before(
    tx: &mut Transaction<'_, Sqlite>,
    key_id: &str,
    before: &str,
    limit: i64,
) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT date FROM diary_entry
         WHERE key_id = ? AND date < ? AND deleted_at IS NULL AND ciphertext IS NOT NULL
         ORDER BY date DESC LIMIT ?",
    )
    .bind(key_id)
    .bind(before)
    .bind(limit)
    .fetch_all(&mut **tx)
    .await?)
}
