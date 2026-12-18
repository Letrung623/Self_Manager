//! PIN-locked encrypted diary (UC-14 to UC-16). The diary key is in memory only while unlocked.

pub mod keys;
pub mod pages;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::crypto::Key;
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::service::CoreService;
use crate::util::is_valid_date_str;
use keys::KeyRow;
use pages::Seen;

const ERASE_PHRASE: &str = "XOA NHAT KY";
const PAGE_SIZE: usize = 50;
const MAX_TEXT_CHARS: usize = 200_000;

pub struct Unlocked {
    pub key_id: String,
    pub key: Key,
    /// Versions the owner has had on screen, per date.
    read: HashMap<String, Seen>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DiaryState {
    None,
    Locked,
    Unlocked,
    /// The pages came from a backup: only the recovery code opens them.
    NeedsRecovery,
    /// Some pages are still under another PIN and wait for `diary.unify`.
    NeedsUnify,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiaryStatus {
    pub state: DiaryState,
    pub has_recovery_code: bool,
    pub retry_after_s: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiaryLine {
    pub date: String,
    pub first_line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiaryListResponse {
    pub lines: Vec<DiaryLine>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiaryPage {
    pub date: String,
    pub text: String,
    pub saved_at: Option<i64>,
}

// ---- Attempt delay (BR-18) ----

#[derive(Clone, Copy)]
pub enum Attempt {
    Pin,
    Recovery,
}

impl Attempt {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pin => "pin",
            Self::Recovery => "recovery",
        }
    }
}

/// Seconds to wait before the next try: 30 s from the fifth failure, doubling up to an hour.
pub async fn retry_after(
    tx: &mut Transaction<'_, Sqlite>,
    kind: Attempt,
    now_ms: i64,
) -> AppResult<i64> {
    let row: Option<(i64, Option<i64>)> =
        sqlx::query_as("SELECT failures, last_failure_at FROM pin_attempt WHERE kind = ?")
            .bind(kind.as_str())
            .fetch_optional(&mut **tx)
            .await?;
    let Some((failures, last)) = row else { return Ok(0) };
    Ok(wait_secs(failures, last, now_ms))
}

/// Five free tries, then 30 s doubling up to an hour. Shared by the diary and the AI key PINs.
pub fn wait_secs(failures: i64, last_failure_at: Option<i64>, now_ms: i64) -> i64 {
    let Some(last) = last_failure_at else { return 0 };
    if failures < 5 {
        return 0;
    }
    let wait_ms = (30_i64 << (failures - 5).min(7)).min(3600) * 1000;
    // A clock set back must not shorten the wait.
    let elapsed = (now_ms - last).max(0);
    ((wait_ms - elapsed).max(0) + 999) / 1000
}

pub async fn check_allowed(
    tx: &mut Transaction<'_, Sqlite>,
    kind: Attempt,
    now_ms: i64,
) -> AppResult<()> {
    match retry_after(tx, kind, now_ms).await? {
        0 => Ok(()),
        s => Err(AppError::rate_limited(s)),
    }
}

pub async fn record_attempt(
    tx: &mut Transaction<'_, Sqlite>,
    kind: Attempt,
    success: bool,
    now_ms: i64,
) -> AppResult<()> {
    let q = if success {
        sqlx::query("UPDATE pin_attempt SET failures = 0, last_failure_at = NULL WHERE kind = ?")
    } else {
        sqlx::query("UPDATE pin_attempt SET failures = failures + 1, last_failure_at = ? WHERE kind = ?")
            .bind(now_ms)
    };
    q.bind(kind.as_str()).execute(&mut **tx).await?;
    Ok(())
}

fn wrong_pin() -> AppError {
    AppError::auth_failed("Sai mã PIN", "wrong_pin")
}

fn no_diary() -> AppError {
    AppError::conflict("Nhật ký chưa có mã PIN", "diary_not_set_up")
}

/// Commands that need the PIN but have no CONFLICT in their contract.
fn as_auth_error(e: AppError) -> AppError {
    match e.details.reason.as_str() {
        "diary_not_set_up" | "diary_needs_recovery" => {
            AppError::auth_failed(e.message, e.details.reason)
        }
        _ => e,
    }
}

fn check_date(date: &str) -> AppResult<()> {
    if is_valid_date_str(date) && date.len() == 10 {
        return Ok(());
    }
    Err(AppError::validation("Ngày không hợp lệ", "invalid_date").with_field("date"))
}

/// Holds the key of a restored backup until the next unlock can move its pages over.
pub fn pending_secret_name(key_id: &str) -> String {
    format!("diary_pending:{key_id}")
}

/// A key other than the primary whose pages this device could move over, given its PIN.
async fn stray_key(
    tx: &mut Transaction<'_, Sqlite>,
    primary_id: &str,
    plat: &Platform,
) -> AppResult<Option<KeyRow>> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM diary_key WHERE id != ? AND status != 'erased' AND pin_wrap IS NOT NULL
         ORDER BY created_at, id",
    )
    .bind(primary_id)
    .fetch_all(&mut **tx)
    .await?;
    for id in ids {
        let Some(key) = keys::get(tx, &id).await? else { continue };
        if keys::device_secret(plat.secrets.as_ref(), &key)?.is_some()
            && !pages::dates_under(tx, &id).await?.is_empty()
        {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

/// Moves pages restored from a backup with another key under the key now in use.
async fn absorb_restored(
    tx: &mut Transaction<'_, Sqlite>,
    key_id: &str,
    key: &Key,
    plat: &Platform,
) -> AppResult<Vec<String>> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM diary_key WHERE id != ?")
        .bind(key_id)
        .fetch_all(&mut **tx)
        .await?;
    let mut done = Vec::new();
    for id in ids {
        let name = pending_secret_name(&id);
        let Some(raw) = plat.secrets.get_secret(&name)? else { continue };
        if let Some(old) = crate::crypto::to_key(&raw) {
            pages::rekey(tx, (&id, &old), (key_id, key), plat).await?;
        }
        done.push(name);
    }
    Ok(done)
}

impl CoreService {
    /// Verifies the PIN of the diary in use, counting failures. Commits its own transaction so
    /// that a failure is remembered even though the command is refused.
    async fn verify_pin(&self, pin: &str) -> AppResult<(KeyRow, Key)> {
        let now = self.plat.clock.now_ms();
        let mut tx = self.pool.begin().await?;
        let row = keys::primary(&mut tx).await?.ok_or_else(no_diary)?;
        let Some(secret) = keys::device_secret(self.plat.secrets.as_ref(), &row)? else {
            return Err(AppError::conflict(
                "Máy này chưa mở được nhật ký bằng PIN, hãy dùng mã khôi phục",
                "diary_needs_recovery",
            ));
        };
        check_allowed(&mut tx, Attempt::Pin, now).await?;
        let key = keys::unwrap_with_pin(&row, &secret, pin).await?;
        record_attempt(&mut tx, Attempt::Pin, key.is_some(), now).await?;
        tx.commit().await?;
        Ok((row, key.ok_or_else(wrong_pin)?))
    }

    async fn open_with(&self, key_id: String, key: Key) -> AppResult<()> {
        let mut tx = self.pool.begin().await?;
        let absorbed = absorb_restored(&mut tx, &key_id, &key, &self.plat).await?;
        tx.commit().await?;
        for name in absorbed {
            self.plat.secrets.delete_secret(&name)?;
        }
        *self.diary.lock().await = Some(Unlocked { key_id, key, read: HashMap::new() });
        Ok(())
    }

    pub async fn diary_status(&self) -> AppResult<DiaryStatus> {
        let _guard = self.write_lock.lock().await;
        let now = self.plat.clock.now_ms();
        let mut tx = self.pool.begin().await?;
        let primary = keys::primary(&mut tx).await?;
        let unlocked = self.diary.lock().await.is_some();
        let has_recovery_code = primary.as_ref().is_some_and(|k| k.recovery_wrap.is_some());
        let state = match &primary {
            None => DiaryState::None,
            Some(_) if unlocked => DiaryState::Unlocked,
            Some(k)
                if k.pin_wrap.is_none()
                    || keys::device_secret(self.plat.secrets.as_ref(), k)?.is_none() =>
            {
                DiaryState::NeedsRecovery
            }
            Some(k) if stray_key(&mut tx, &k.id, &self.plat).await?.is_some() => {
                DiaryState::NeedsUnify
            }
            Some(_) => DiaryState::Locked,
        };
        let retry_after_s = retry_after(&mut tx, Attempt::Pin, now).await?;
        Ok(DiaryStatus { state, has_recovery_code, retry_after_s })
    }

    pub async fn diary_setup(&self, pin: &str) -> AppResult<String> {
        keys::check_pin(pin, "pin")?;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        if keys::primary(&mut tx).await?.is_some() {
            return Err(AppError::conflict("Nhật ký đã có mã PIN rồi", "diary_exists"));
        }
        let (id, key, code) = keys::create(&mut tx, pin, &self.plat).await?;
        tx.commit().await?;
        self.open_with(id, key).await?;
        self.emit_data_changed(&["diary"]);
        Ok(code)
    }

    pub async fn diary_unlock(&self, pin: &str) -> AppResult<String> {
        let _guard = self.write_lock.lock().await;
        let (row, key) = self.verify_pin(pin).await?;
        self.open_with(row.id, key).await?;
        self.bump_changes();
        Ok(self.plat.clock.today_str())
    }

    /// Forgets the key. `reason` follows the `diary_locked` event of the contract.
    pub async fn diary_lock(&self, reason: &str) {
        if self.diary.lock().await.take().is_some() {
            self.plat.events.emit("diary_locked", json!({ "reason": reason }));
        }
    }

    pub async fn diary_change_pin(&self, current: &str, new: &str) -> AppResult<()> {
        keys::check_pin(new, "new_pin")?;
        let _guard = self.write_lock.lock().await;
        let (row, key) = self.verify_pin(current).await.map_err(as_auth_error)?;
        let mut tx = self.pool.begin().await?;
        keys::set_pin(&mut tx, &row, &key, new, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["diary"]);
        Ok(())
    }

    pub async fn diary_new_recovery_code(&self, pin: &str) -> AppResult<String> {
        let _guard = self.write_lock.lock().await;
        let (row, key) = self.verify_pin(pin).await.map_err(as_auth_error)?;
        let mut tx = self.pool.begin().await?;
        let code = keys::set_new_code(&mut tx, &row, &key, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["diary"]);
        Ok(code)
    }

    pub async fn diary_recover(&self, code: &str, new_pin: &str) -> AppResult<String> {
        keys::check_pin(new_pin, "new_pin")?;
        let _guard = self.write_lock.lock().await;
        let now = self.plat.clock.now_ms();
        let wrong = || AppError::auth_failed("Mã khôi phục không đúng", "wrong_recovery_code");
        let mut tx = self.pool.begin().await?;
        check_allowed(&mut tx, Attempt::Recovery, now).await?;
        let row = keys::primary(&mut tx).await?.ok_or_else(wrong)?;
        let key = keys::unwrap_with_code(&row, code).await?;
        record_attempt(&mut tx, Attempt::Recovery, key.is_some(), now).await?;
        if let Some(key) = &key {
            keys::set_pin(&mut tx, &row, key, new_pin, &self.plat).await?;
            record_attempt(&mut tx, Attempt::Pin, true, now).await?;
        }
        tx.commit().await?;
        self.open_with(row.id.clone(), key.ok_or_else(wrong)?).await?;
        self.emit_data_changed(&["diary"]);
        Ok(self.plat.clock.today_str())
    }

    pub async fn diary_erase(&self, phrase: &str, new_pin: &str) -> AppResult<String> {
        if phrase != ERASE_PHRASE {
            return Err(AppError::validation(
                format!("Hãy gõ đúng “{ERASE_PHRASE}” để xác nhận"),
                "wrong_phrase",
            )
            .with_field("phrase"));
        }
        keys::check_pin(new_pin, "new_pin")?;
        let _guard = self.write_lock.lock().await;
        let now = self.plat.clock.now_ms();
        let mut tx = self.pool.begin().await?;
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM diary_key WHERE status != 'erased'")
            .fetch_all(&mut *tx)
            .await?;
        for id in &ids {
            keys::set_status(&mut tx, id, "erased", now).await?;
            sqlx::query("UPDATE diary_entry SET nonce = NULL, ciphertext = NULL WHERE key_id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        let (id, key, code) = keys::create(&mut tx, new_pin, &self.plat).await?;
        for kind in [Attempt::Pin, Attempt::Recovery] {
            record_attempt(&mut tx, kind, true, now).await?;
        }
        tx.commit().await?;
        for old in &ids {
            self.plat.secrets.delete_secret(&keys::secret_name(old))?;
            self.plat.secrets.delete_secret(&pending_secret_name(old))?;
        }
        // Leave no old ciphertext in free pages or the write-ahead log.
        sqlx::query("VACUUM").execute(&self.pool).await?;
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(&self.pool).await?;
        self.open_with(id, key).await?;
        self.emit_data_changed(&["diary"]);
        Ok(code)
    }

    pub async fn diary_list(&self, cursor: Option<&str>) -> AppResult<DiaryListResponse> {
        let _guard = self.write_lock.lock().await;
        let open = self.diary.lock().await;
        let open = open.as_ref().ok_or_else(AppError::locked)?;
        if cursor.is_some_and(|c| check_date(c).is_err()) {
            return Err(AppError::validation("Vị trí trang không hợp lệ", "invalid_cursor")
                .with_field("cursor"));
        }
        let mut before = cursor.unwrap_or("9999-12-31").to_string();
        let mut lines = Vec::new();
        let mut tx = self.pool.begin().await?;
        // One line more than a page tells whether another page exists.
        while lines.len() <= PAGE_SIZE {
            let want = PAGE_SIZE + 1 - lines.len();
            let dates = pages::dates_before(&mut tx, &open.key_id, &before, want as i64).await?;
            let last_batch = dates.len() < want;
            for date in dates {
                let page = pages::read(&mut tx, &date, &[(&open.key_id, &open.key)]).await?;
                before = date.clone();
                if let Some(line) = page.text.lines().map(str::trim).find(|l| !l.is_empty()) {
                    lines.push(DiaryLine { date, first_line: line.chars().take(120).collect() });
                }
            }
            if last_batch {
                break;
            }
        }
        let next = (lines.len() > PAGE_SIZE).then(|| {
            lines.truncate(PAGE_SIZE);
            lines[PAGE_SIZE - 1].date.clone()
        });
        Ok(DiaryListResponse { lines, next })
    }

    pub async fn diary_get(&self, date: &str) -> AppResult<DiaryPage> {
        let _guard = self.write_lock.lock().await;
        let mut open = self.diary.lock().await;
        let open = open.as_mut().ok_or_else(AppError::locked)?;
        check_date(date)?;
        let mut tx = self.pool.begin().await?;
        let page =
            pages::read_and_settle(&mut tx, date, &open.key_id, &open.key, &self.plat).await?;
        tx.commit().await?;
        open.read.insert(date.to_string(), page.seen);
        Ok(DiaryPage { date: date.to_string(), text: page.text, saved_at: page.saved_at })
    }

    pub async fn diary_save(&self, date: &str, text: &str) -> AppResult<i64> {
        let _guard = self.write_lock.lock().await;
        let mut open = self.diary.lock().await;
        let open = open.as_mut().ok_or_else(AppError::locked)?;
        check_date(date)?;
        if date > self.plat.clock.today_str().as_str() {
            return Err(AppError::validation(
                "Không viết trước cho ngày chưa tới được",
                "future_date",
            )
            .with_field("date"));
        }
        if text.chars().count() > MAX_TEXT_CHARS {
            return Err(
                AppError::validation("Trang này quá dài", "text_too_long").with_field("text")
            );
        }
        let seen = open.read.entry(date.to_string()).or_default();
        let mut tx = self.pool.begin().await?;
        let at =
            pages::save(&mut tx, date, &open.key_id, &open.key, text, seen, &self.plat).await?;
        tx.commit().await?;
        self.bump_changes();
        Ok(at)
    }

    /// Brings pages written under another PIN into the shared diary.
    pub async fn diary_unify(&self, own_pin: &str, other_pin: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let now = self.plat.clock.now_ms();
        let mut tx = self.pool.begin().await?;
        let primary = keys::primary(&mut tx).await?.ok_or_else(no_diary)?;
        let stray = stray_key(&mut tx, &primary.id, &self.plat).await?.ok_or_else(|| {
            AppError::conflict("Không có trang nhật ký nào cần gộp", "nothing_to_unify")
        })?;
        drop(tx);
        let secret = |k: &KeyRow| keys::device_secret(self.plat.secrets.as_ref(), k);
        let (own, other) = (secret(&stray)?, secret(&primary)?);
        let (old, new) =
            self.open_both((&stray, own, own_pin), (&primary, other, other_pin)).await?;
        let mut tx = self.pool.begin().await?;
        pages::rekey(&mut tx, (&stray.id, &old), (&primary.id, &new), &self.plat).await?;
        keys::set_status(&mut tx, &stray.id, "retired", now).await?;
        tx.commit().await?;
        self.open_with(primary.id, new).await?;
        self.emit_data_changed(&["diary"]);
        Ok(())
    }

    /// Checks two PINs as one attempt, so that neither can be guessed separately. They may come
    /// in either order: after a sync both devices hold both diaries.
    pub(crate) async fn open_both(
        &self,
        own: (&KeyRow, Option<Vec<u8>>, &str),
        other: (&KeyRow, Option<Vec<u8>>, &str),
    ) -> AppResult<(Key, Key)> {
        let now = self.plat.clock.now_ms();
        let mut tx = self.pool.begin().await?;
        check_allowed(&mut tx, Attempt::Pin, now).await?;
        let mut opened = None;
        if let (Some(own_secret), Some(other_secret)) = (&own.1, &other.1) {
            for (own_pin, other_pin) in [(own.2, other.2), (other.2, own.2)] {
                let first = keys::unwrap_with_pin(own.0, own_secret, own_pin).await?;
                let second = keys::unwrap_with_pin(other.0, other_secret, other_pin).await?;
                opened = first.zip(second);
                if opened.is_some() {
                    break;
                }
            }
        }
        record_attempt(&mut tx, Attempt::Pin, opened.is_some(), now).await?;
        tx.commit().await?;
        opened.ok_or_else(|| AppError::auth_failed("Một trong hai mã PIN không đúng", "wrong_pin"))
    }
}
