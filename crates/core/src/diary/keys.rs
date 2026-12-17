//! Diary keys: one random key, wrapped by the PIN (plus a device secret) and by a recovery code.

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};

use crate::crypto::{self, KdfParams, Key};
use crate::db::{device_id, make_stamp, next_local_seq, stamp_map};
use crate::error::{AppError, AppResult};
use crate::platform::{Platform, RandomSource, Secrets};
use crate::sync::merge::{stamp_update, TableRow, WRAPS_UNIT};

const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kdf {
    #[serde(flatten)]
    pub params: KdfParams,
    pub pin_salt: String,
    pub recovery_salt: String,
    /// Fingerprint of the device secret used in `pin_wrap`, so a device can tell whether the
    /// secret it holds still matches after a merge.
    pub secret_id: String,
}

#[derive(Debug, Clone)]
pub struct KeyRow {
    pub id: String,
    pub pin_wrap: Option<Vec<u8>>,
    pub recovery_wrap: Option<Vec<u8>>,
    pub kdf: Kdf,
}

type KeyDbRow = (String, Option<Vec<u8>>, Option<Vec<u8>>, String);

fn to_row(r: KeyDbRow) -> AppResult<KeyRow> {
    let kdf = serde_json::from_str(&r.3)
        .map_err(|_| AppError::io("Dữ liệu khóa nhật ký bị hỏng", "invalid_diary_kdf"))?;
    Ok(KeyRow { id: r.0, pin_wrap: r.1, recovery_wrap: r.2, kdf })
}

/// The key in use: the oldest active one, so that every device picks the same.
pub async fn primary(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Option<KeyRow>> {
    let r: Option<KeyDbRow> = sqlx::query_as(
        "SELECT id, pin_wrap, recovery_wrap, kdf FROM diary_key
         WHERE status = 'active' AND deleted_at IS NULL ORDER BY created_at, id LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await?;
    r.map(to_row).transpose()
}

/// Every key that still opens something.
pub async fn live_ids(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT id FROM diary_key WHERE status != 'erased' ORDER BY id")
        .fetch_all(&mut **tx)
        .await?)
}

pub async fn get(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<Option<KeyRow>> {
    let r: Option<KeyDbRow> = sqlx::query_as(
        "SELECT id, pin_wrap, recovery_wrap, kdf FROM diary_key WHERE id = ? AND status != 'erased'",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    r.map(to_row).transpose()
}

/// Reads a key that came from a backup or a peer and is not in the database.
pub fn from_table_row(r: &TableRow) -> Option<KeyRow> {
    let text = |c: &str| r.row.get(c).and_then(Value::as_str);
    Some(KeyRow {
        id: text("id")?.to_string(),
        pin_wrap: text("pin_wrap").and_then(crypto::unhex),
        recovery_wrap: text("recovery_wrap").and_then(crypto::unhex),
        kdf: serde_json::from_str(text("kdf")?).ok()?,
    })
}

pub fn secret_name(key_id: &str) -> String {
    format!("diary_secret:{key_id}")
}

pub fn secret_id(secret: &[u8]) -> String {
    crypto::hex(&Sha256::digest(secret)[..8])
}

/// The device secret for this key, if the stored one is the one its PIN wrap was made with.
pub fn device_secret(secrets: &dyn Secrets, key: &KeyRow) -> AppResult<Option<Vec<u8>>> {
    Ok(secrets
        .get_secret(&secret_name(&key.id))?
        .filter(|s| secret_id(s) == key.kdf.secret_id))
}

fn aad(kind: &str, key_id: &str) -> Vec<u8> {
    format!("{kind}|{key_id}").into_bytes()
}

pub fn new_code(random: &dyn RandomSource) -> String {
    let mut bytes = [0u8; 16];
    random.fill_bytes(&mut bytes);
    let chars: Vec<char> =
        bytes.iter().map(|b| CODE_ALPHABET[(b % 32) as usize] as char).collect();
    chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

fn normalize_code(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase()
}

pub fn check_pin(pin: &str, field: &str) -> AppResult<()> {
    if pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(AppError::validation("Mã PIN phải gồm 6 chữ số", "invalid_pin").with_field(field))
}

fn unb64(s: &str) -> AppResult<Vec<u8>> {
    BASE64_STANDARD
        .decode(s)
        .map_err(|_| AppError::io("Dữ liệu khóa nhật ký bị hỏng", "invalid_diary_kdf"))
}

/// `None` means a wrong PIN.
pub async fn unwrap_with_pin(key: &KeyRow, secret: &[u8], pin: &str) -> AppResult<Option<Key>> {
    let Some(wrap) = &key.pin_wrap else { return Ok(None) };
    let salt = unb64(&key.kdf.pin_salt)?;
    let kek = crypto::derive_key(pin, &salt, Some(secret), key.kdf.params).await?;
    Ok(crypto::open_blob(&kek, wrap, &aad("pin", &key.id)).and_then(|k| crypto::to_key(&k)))
}

/// `None` means a wrong code.
pub async fn unwrap_with_code(key: &KeyRow, code: &str) -> AppResult<Option<Key>> {
    let Some(wrap) = &key.recovery_wrap else { return Ok(None) };
    let salt = unb64(&key.kdf.recovery_salt)?;
    let kek = crypto::derive_key(&normalize_code(code), &salt, None, key.kdf.params).await?;
    Ok(crypto::open_blob(&kek, wrap, &aad("recovery", &key.id)).and_then(|k| crypto::to_key(&k)))
}

async fn pin_wrap(
    id: &str,
    key: &Key,
    secret: &[u8],
    pin: &str,
    kdf: &mut Kdf,
    plat: &Platform,
) -> AppResult<Vec<u8>> {
    let salt = crypto::random_salt(plat.random.as_ref());
    let kek = crypto::derive_key(pin, &salt, Some(secret), kdf.params).await?;
    kdf.pin_salt = BASE64_STANDARD.encode(salt);
    kdf.secret_id = secret_id(secret);
    crypto::seal_blob(&kek, key.as_ref(), &aad("pin", id), plat.random.as_ref())
}

async fn recovery_wrap(
    id: &str,
    key: &Key,
    code: &str,
    kdf: &mut Kdf,
    plat: &Platform,
) -> AppResult<Vec<u8>> {
    let salt = crypto::random_salt(plat.random.as_ref());
    let kek = crypto::derive_key(&normalize_code(code), &salt, None, kdf.params).await?;
    kdf.recovery_salt = BASE64_STANDARD.encode(salt);
    crypto::seal_blob(&kek, key.as_ref(), &aad("recovery", id), plat.random.as_ref())
}

fn kdf_json(kdf: &Kdf) -> AppResult<String> {
    serde_json::to_string(kdf).map_err(|_| AppError::io("Không lưu được khóa nhật ký", "kdf_json"))
}

/// Creates a fresh active key. Returns its id, the key and the recovery code.
pub async fn create(
    tx: &mut Transaction<'_, Sqlite>,
    pin: &str,
    plat: &Platform,
) -> AppResult<(String, Key, String)> {
    let now = plat.clock.now_ms();
    let id = plat.random.new_uuid_v7(now);
    let key = crypto::random_key(plat.random.as_ref());
    let secret = crypto::random_key(plat.random.as_ref());
    let code = new_code(plat.random.as_ref());
    let mut kdf = Kdf {
        params: KdfParams::default(),
        pin_salt: String::new(),
        recovery_salt: String::new(),
        secret_id: String::new(),
    };
    let pw = pin_wrap(&id, &key, secret.as_ref(), pin, &mut kdf, plat).await?;
    let rw = recovery_wrap(&id, &key, &code, &mut kdf, plat).await?;
    plat.secrets.set_secret(&secret_name(&id), secret.as_ref())?;

    let dev = device_id(tx).await?;
    let seq = next_local_seq(tx).await?;
    let stamp = make_stamp(tx, now, seq, &dev).await?;
    sqlx::query(
        "INSERT INTO diary_key (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, status, pin_wrap, recovery_wrap, kdf)
         VALUES (?, ?, ?, ?, NULL, ?, ?, 'active', ?, ?, ?)",
    )
    .bind(&id)
    .bind(now)
    .bind(now)
    .bind(&dev)
    .bind(stamp_map(&["status", WRAPS_UNIT], &stamp))
    .bind(seq)
    .bind(pw)
    .bind(rw)
    .bind(kdf_json(&kdf)?)
    .execute(&mut **tx)
    .await?;
    Ok((id, key, code))
}

/// Re-wraps the key under a new PIN, creating the device secret if this device has none.
pub async fn set_pin(
    tx: &mut Transaction<'_, Sqlite>,
    row: &KeyRow,
    key: &Key,
    pin: &str,
    plat: &Platform,
) -> AppResult<()> {
    let secret = match device_secret(plat.secrets.as_ref(), row)? {
        Some(s) => s,
        None => {
            let s = crypto::random_key(plat.random.as_ref()).to_vec();
            plat.secrets.set_secret(&secret_name(&row.id), &s)?;
            s
        }
    };
    let mut kdf = row.kdf.clone();
    let wrap = pin_wrap(&row.id, key, &secret, pin, &mut kdf, plat).await?;
    let sets = [("pin_wrap", crypto::hex(&wrap).into()), ("kdf", kdf_json(&kdf)?.into())];
    stamp_update(tx, "diary_key", &row.id, &sets, plat.clock.now_ms()).await
}

pub async fn set_new_code(
    tx: &mut Transaction<'_, Sqlite>,
    row: &KeyRow,
    key: &Key,
    plat: &Platform,
) -> AppResult<String> {
    let code = new_code(plat.random.as_ref());
    let mut kdf = row.kdf.clone();
    let wrap = recovery_wrap(&row.id, key, &code, &mut kdf, plat).await?;
    let sets = [("recovery_wrap", crypto::hex(&wrap).into()), ("kdf", kdf_json(&kdf)?.into())];
    stamp_update(tx, "diary_key", &row.id, &sets, plat.clock.now_ms()).await?;
    Ok(code)
}

pub async fn set_status(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    status: &str,
    now_ms: i64,
) -> AppResult<()> {
    let mut sets: Vec<(&'static str, Value)> = vec![("status", status.into())];
    if status == "erased" {
        sets.push(("pin_wrap", Value::Null));
        sets.push(("recovery_wrap", Value::Null));
    }
    stamp_update(tx, "diary_key", id, &sets, now_ms).await
}
