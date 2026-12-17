//! Password-encrypted backup file (UC-19, BR-22). Restoring is a merge, never a replacement.
//!
//! Layout: magic `SMBK`, format version (u16 LE), Argon2id m, t, p (u32 LE each), salt, nonce,
//! then one XChaCha20-Poly1305 block. Everything before the block is its associated data.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::crypto::{self, KdfParams, NONCE_LEN, SALT_LEN};
use crate::db;
use crate::diary::{self, keys, Attempt};
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::service::CoreService;
use crate::sync::merge::{self, TableRow};

const MAGIC: &[u8; 4] = b"SMBK";
const FORMAT: u16 = 1;
const HEADER_LEN: usize = 4 + 2 + 12 + SALT_LEN + NONCE_LEN;
const MAX_FILE: u64 = 512 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Content {
    created_at: i64,
    device_name: String,
    rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BackupSummary {
    pub created_at: i64,
    pub device_name: String,
    pub tasks: i64,
    pub timetables: i64,
    pub goals: i64,
    pub diary_pages: i64,
    pub needs_recovery_code: bool,
}

/// How the diary in the file relates to the one on this device.
enum DiaryPlan {
    /// No other diary is in use here: pages and key merge as they are.
    Merge,
    /// Another diary is in use here: the file's pages must be moved under it.
    Convert(Box<keys::KeyRow>),
    /// Another diary is in use here and the file's one has no recovery code.
    Unreadable,
}

fn cannot_write() -> AppError {
    AppError::io("Không ghi được file dự phòng ở chỗ này", "backup_write_failed")
}

fn col<'a>(r: &'a TableRow, name: &str) -> &'a str {
    r.row.get(name).and_then(Value::as_str).unwrap_or("")
}

fn is_live(r: &TableRow) -> bool {
    r.row.get("deleted_at").is_none_or(Value::is_null)
}

async fn encode(content: &Content, password: &str, plat: &Platform) -> AppResult<Vec<u8>> {
    let params = KdfParams::default();
    let salt = crypto::random_salt(plat.random.as_ref());
    let key = crypto::derive_key(password, &salt, None, params).await?;
    let mut nonce = [0u8; NONCE_LEN];
    plat.random.fill_bytes(&mut nonce);

    let mut out = Vec::with_capacity(HEADER_LEN);
    out.extend(MAGIC);
    out.extend(FORMAT.to_le_bytes());
    for n in [params.m, params.t, params.p] {
        out.extend(n.to_le_bytes());
    }
    out.extend(salt);
    out.extend(nonce);
    let json = serde_json::to_vec(content).map_err(|_| cannot_write())?;
    let block = crypto::seal_with_nonce(&key, &nonce, &json, &out)?;
    out.extend(block);
    Ok(out)
}

async fn decode(bytes: &[u8], password: &str) -> AppResult<Content> {
    let damaged =
        || AppError::validation("File này không phải bản dự phòng hoặc đã bị hỏng", "not_a_backup");
    if bytes.len() <= HEADER_LEN || &bytes[..4] != MAGIC {
        return Err(damaged());
    }
    let (header, block) = bytes.split_at(HEADER_LEN);
    if u16::from_le_bytes([header[4], header[5]]) > FORMAT {
        return Err(AppError::version(
            "Bản dự phòng này từ phiên bản mới hơn, hãy cập nhật app",
            "backup_too_new",
        ));
    }
    let word = |i: usize| {
        let at = 6 + i * 4;
        u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
    };
    let params = KdfParams { m: word(0), t: word(1), p: word(2) };
    let salt = &header[18..18 + SALT_LEN];
    let nonce = &header[18 + SALT_LEN..];
    let key = crypto::derive_key(password, salt, None, params).await.map_err(|_| damaged())?;
    let json = crypto::open(&key, nonce, block, header).ok_or_else(|| {
        AppError::auth_failed("Sai mật khẩu, hoặc file đã bị hỏng", "wrong_backup_password")
    })?;
    serde_json::from_slice(&json).map_err(|_| damaged())
}

async fn read_file(source: &str, password: &str) -> AppResult<Content> {
    let cannot_read = || AppError::io("Không đọc được file này", "backup_read_failed");
    let meta = tokio::fs::metadata(source).await.map_err(|_| cannot_read())?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(cannot_read());
    }
    let bytes = tokio::fs::read(source).await.map_err(|_| cannot_read())?;
    decode(&bytes, password).await
}

/// The file's diary in use, picked the same way as on a device.
fn backup_primary(rows: &[TableRow]) -> Option<&TableRow> {
    rows.iter()
        .filter(|r| r.table == "diary_key" && is_live(r) && col(r, "status") == "active")
        .min_by_key(|r| (r.row.get("created_at").and_then(Value::as_i64), col(r, "id").to_string()))
}

fn key_row(r: &TableRow) -> Option<keys::KeyRow> {
    Some(keys::KeyRow {
        id: col(r, "id").to_string(),
        pin_wrap: None,
        recovery_wrap: r.row.get("recovery_wrap")?.as_str().and_then(crypto::unhex),
        kdf: serde_json::from_str(col(r, "kdf")).ok()?,
    })
}

impl CoreService {
    pub async fn backup_export(&self, password: &str, destination: &str) -> AppResult<bool> {
        if !(8..=200).contains(&password.chars().count()) {
            return Err(AppError::validation(
                "Mật khẩu cần ít nhất 8 ký tự",
                "backup_password_length",
            )
            .with_field("password"));
        }
        let (content, has_code) = {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            let mut rows = merge::export_rows(&mut tx, 0).await?;
            for r in rows.iter_mut().filter(|r| r.table == "diary_key") {
                r.row.insert("pin_wrap".into(), Value::Null);
            }
            let has_code =
                keys::primary(&mut tx).await?.is_none_or(|k| k.recovery_wrap.is_some());
            let content = Content {
                created_at: self.plat.clock.now_ms(),
                device_name: db::device_name(&mut tx).await?,
                rows,
            };
            (content, has_code)
        };
        let bytes = encode(&content, password, &self.plat).await?;

        // Write beside the target first, so a failure never damages an older backup.
        let dest = Path::new(destination);
        let mut part = dest.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let result = async {
            tokio::fs::write(&part, &bytes).await?;
            tokio::fs::rename(&part, dest).await
        }
        .await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(cannot_write());
        }
        Ok(has_code)
    }

    async fn plan_diary(&self, content: &Content) -> AppResult<DiaryPlan> {
        let mut tx = self.pool.begin().await?;
        let local = keys::primary(&mut tx).await?;
        Ok(match (local, backup_primary(&content.rows)) {
            (Some(l), Some(b)) if l.id != col(b, "id") => match key_row(b) {
                Some(k) if k.recovery_wrap.is_some() => DiaryPlan::Convert(Box::new(k)),
                _ => DiaryPlan::Unreadable,
            },
            _ => DiaryPlan::Merge,
        })
    }

    fn summarize(&self, content: &Content, plan: &DiaryPlan) -> BackupSummary {
        let count =
            |t: &str| content.rows.iter().filter(|r| r.table == t && is_live(r)).count() as i64;
        let mut dates: Vec<&str> = content
            .rows
            .iter()
            .filter(|r| r.table == "diary_entry" && !col(r, "ciphertext").is_empty())
            .map(|r| col(r, "date"))
            .collect();
        dates.sort_unstable();
        dates.dedup();
        BackupSummary {
            created_at: content.created_at.max(0),
            device_name: content.device_name.clone(),
            tasks: count("task"),
            timetables: count("timetable"),
            goals: count("goal"),
            diary_pages: if matches!(plan, DiaryPlan::Unreadable) { 0 } else { dates.len() as i64 },
            needs_recovery_code: matches!(plan, DiaryPlan::Convert(_)),
        }
    }

    pub async fn backup_inspect(&self, source: &str, password: &str) -> AppResult<BackupSummary> {
        let content = read_file(source, password).await?;
        let _guard = self.write_lock.lock().await;
        let plan = self.plan_diary(&content).await?;
        Ok(self.summarize(&content, &plan))
    }

    pub async fn backup_restore(
        &self,
        source: &str,
        password: &str,
        recovery_code: Option<&str>,
    ) -> AppResult<BackupSummary> {
        let mut content = read_file(source, password).await?;
        let guard = self.write_lock.lock().await;
        let plan = self.plan_diary(&content).await?;
        let summary = self.summarize(&content, &plan);
        match &plan {
            DiaryPlan::Merge => {}
            DiaryPlan::Unreadable => {
                content.rows.retain(|r| !r.table.starts_with("diary_"));
            }
            DiaryPlan::Convert(key) => {
                self.take_foreign_diary(&mut content.rows, key, recovery_code).await?;
            }
        }
        let mut tx = self.pool.begin().await?;
        let areas = merge::merge_rows(&mut tx, &content.rows, &self.plat).await?;
        tx.commit().await?;
        drop(guard);
        self.after_merge(areas).await?;
        Ok(summary)
    }

    /// Opens the file's diary with its recovery code and leaves its key in the OS key store:
    /// the next unlock has the key of this device's diary and moves the pages over.
    async fn take_foreign_diary(
        &self,
        rows: &mut [TableRow],
        key: &keys::KeyRow,
        code: Option<&str>,
    ) -> AppResult<()> {
        let code = code.ok_or_else(|| {
            AppError::validation(
                "Hãy nhập mã khôi phục nhật ký của bản dự phòng",
                "recovery_code_required",
            )
            .with_field("recovery_code")
        })?;
        let now = self.plat.clock.now_ms();
        let mut tx = self.pool.begin().await?;
        diary::check_allowed(&mut tx, Attempt::Recovery, now).await?;
        let opened = keys::unwrap_with_code(key, code).await?;
        diary::record_attempt(&mut tx, Attempt::Recovery, opened.is_some(), now).await?;
        tx.commit().await?;
        let opened = opened.ok_or_else(|| {
            AppError::auth_failed("Mã khôi phục không đúng", "wrong_recovery_code")
        })?;
        self.plat.secrets.set_secret(&diary::pending_secret_name(&key.id), opened.as_ref())?;

        // Their own row ids, so that they never replace a page this device already has. The
        // ciphertext names its writer, hence the matching suffix is removed again when read.
        let tag = &key.id[key.id.len().saturating_sub(8)..];
        for r in rows.iter_mut() {
            if r.table == "diary_key" && col(r, "id") == key.id {
                r.row.insert("status".into(), "retired".into());
            }
            if r.table == "diary_entry" && col(r, "key_id") == key.id {
                let device = format!("{}~{tag}", col(r, "device_id"));
                r.row.insert("id".into(), format!("{}:{device}", col(r, "date")).into());
                r.row.insert("device_id".into(), device.into());
            }
        }
        Ok(())
    }
}
