//! Reading timetable pictures with the AI provider the owner chose.
//!
//! The owner's API key is sealed with XChaCha20-Poly1305 under a key derived by Argon2id from a
//! separate 6-digit AI PIN plus a random device secret kept in the OS keystore. The sealed row
//! syncs to paired devices and the device secret travels over the paired TLS link, so every
//! device opens it with the same PIN. The key is opened only for one call and wiped after it,
//! never goes into a backup file, a log or an error message, and is never shown again.

pub mod agents;
pub mod picture;
pub mod providers;
pub mod rows;

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::crypto::{self, KdfParams};
use crate::db::{device_id, get_meta, make_stamp, next_local_seq, set_meta, stamp_map};
use crate::diary::{keys::check_pin, wait_secs};
use crate::error::{AppError, AppResult};
use crate::import::{self, sources::Kind, TimetableImportResponse};
use crate::platform::{Platform, Secrets};
use crate::service::CoreService;
use crate::sync::merge::{stamp_update, AI_UNIT};
pub use providers::{AiProvider, AiProviderInfo, AiRegion};

/// Wrong PINs, on any one device, after which the key is deleted on every device.
const WIPE_AFTER: i64 = 10;
/// Prefix of the AI entries in the device-secret exchange; older peers skip unknown ids.
pub const SECRET_PREFIX: &str = "ai:";
/// The installed AI program chosen on this device. Local only: programs differ per computer.
const AGENT_META: &str = "ai_agent";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AiStatus {
    pub configured: bool,
    pub provider: Option<AiProvider>,
    pub region: Option<String>,
    pub model: Option<String>,
    /// The last four characters of the key, never more.
    pub key_hint: Option<String>,
    /// False when the key came from a paired device whose secret has not arrived yet.
    pub usable_here: bool,
    pub retry_after_s: i64,
    pub tries_left: i64,
    pub providers: Vec<AiProviderInfo>,
    /// Whether this device can use AI programs installed on it (laptop only).
    pub agents_here: bool,
    /// The installed AI program chosen for reading pictures, if any.
    pub agent: Option<String>,
    pub agent_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kdf {
    #[serde(flatten)]
    params: KdfParams,
    salt: String,
    secret_id: String,
}

struct KeyRow {
    id: String,
    provider: AiProvider,
    region: Option<String>,
    model: String,
    key_hint: String,
    wrap: Vec<u8>,
    kdf: Kdf,
}

type DbRow = (String, Option<String>, Option<String>, Option<String>, Option<String>, Option<Vec<u8>>, Option<String>);

/// The key in use: the newest live one, so that every device picks the same.
async fn current(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Option<KeyRow>> {
    let rows: Vec<DbRow> = sqlx::query_as(
        "SELECT id, provider, region, model, key_hint, wrap, kdf FROM ai_key
         WHERE deleted_at IS NULL AND wrap IS NOT NULL ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().find_map(|r| {
        Some(KeyRow {
            id: r.0,
            provider: AiProvider::parse(&r.1?)?,
            region: r.2,
            model: r.3?,
            key_hint: r.4.unwrap_or_default(),
            wrap: r.5?,
            kdf: serde_json::from_str(&r.6?).ok()?,
        })
    }))
}

fn secret_name(id: &str) -> String {
    format!("ai_secret:{id}")
}

fn secret_id(secret: &[u8]) -> String {
    crypto::hex(&Sha256::digest(secret)[..8])
}

fn device_secret(secrets: &dyn Secrets, row: &KeyRow) -> AppResult<Option<Vec<u8>>> {
    Ok(secrets.get_secret(&secret_name(&row.id))?.filter(|s| secret_id(s) == row.kdf.secret_id))
}

/// Binds the sealed key to its row and provider, so a row edited elsewhere cannot reuse it.
fn aad(id: &str, provider: AiProvider) -> Vec<u8> {
    format!("ai|{id}|{}", provider.as_str()).into_bytes()
}

async fn attempts(tx: &mut Transaction<'_, Sqlite>) -> AppResult<(i64, Option<i64>)> {
    Ok(sqlx::query_as("SELECT failures, last_failure_at FROM ai_attempt WHERE id = 1")
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or((0, None)))
}

async fn set_attempts(tx: &mut Transaction<'_, Sqlite>, failures: i64, at: Option<i64>) -> AppResult<()> {
    sqlx::query("INSERT OR REPLACE INTO ai_attempt (id, failures, last_failure_at) VALUES (1, ?, ?)")
        .bind(failures)
        .bind(at)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Tombstones every live key. The tombstone syncs, so the key is gone on every device.
async fn delete_all(tx: &mut Transaction<'_, Sqlite>, plat: &Platform) -> AppResult<()> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM ai_key WHERE deleted_at IS NULL")
        .fetch_all(&mut **tx)
        .await?;
    let now = plat.clock.now_ms();
    for id in ids {
        let sets = [
            ("deleted_at", now.into()),
            ("wrap", Value::Null),
            ("kdf", Value::Null),
            ("key_hint", Value::Null),
        ];
        stamp_update(tx, "ai_key", &id, &sets, now).await?;
        plat.secrets.delete_secret(&secret_name(&id))?;
    }
    set_attempts(tx, 0, None).await
}

fn check_key(api_key: &str) -> AppResult<()> {
    let n = api_key.chars().count();
    if (8..=400).contains(&n) && api_key.chars().all(|c| c.is_ascii_graphic()) {
        return Ok(());
    }
    Err(AppError::validation("Khóa API không hợp lệ", "invalid_api_key").with_field("api_key"))
}

fn check_model(model: &str) -> AppResult<String> {
    let model = model.trim();
    let ok = (1..=100).contains(&model.len())
        && model.chars().all(|c| c.is_ascii_alphanumeric() || "-._/:@".contains(c));
    if ok {
        Ok(model.to_string())
    } else {
        Err(AppError::validation("Tên model không hợp lệ", "invalid_ai_model").with_field("model"))
    }
}

fn not_set_up() -> AppError {
    AppError::conflict("Chưa có khóa API cho AI. Hãy nhập trong Cài đặt → Đọc ảnh bằng AI.", "ai_not_set_up")
}

/// Device secrets of live AI keys, to send to paired devices.
pub(crate) async fn secrets_for_sync(
    tx: &mut Transaction<'_, Sqlite>,
    secrets: &dyn Secrets,
) -> AppResult<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    if let Some(row) = current(tx).await?
        && let Some(s) = device_secret(secrets, &row)?
    {
        out.push((format!("{SECRET_PREFIX}{}", row.id), s));
    }
    Ok(out)
}

/// Keeps a peer's secret only where it fits the key in use and this device lacks it.
pub(crate) async fn take_secret(
    tx: &mut Transaction<'_, Sqlite>,
    secrets: &dyn Secrets,
    id: &str,
    secret: &[u8],
) -> AppResult<bool> {
    let Some(row) = current(tx).await? else { return Ok(false) };
    if row.id != id || secret_id(secret) != row.kdf.secret_id || device_secret(secrets, &row)?.is_some() {
        return Ok(false);
    }
    secrets.set_secret(&secret_name(id), secret)?;
    Ok(true)
}

impl CoreService {
    pub async fn ai_status(&self) -> AppResult<AiStatus> {
        let mut tx = self.pool.begin().await?;
        let row = current(&mut tx).await?;
        let (failures, last) = attempts(&mut tx).await?;
        let agent = chosen_agent(&mut tx).await?;
        let now = self.plat.clock.now_ms();
        let usable_here = match &row {
            Some(r) => device_secret(self.plat.secrets.as_ref(), r)?.is_some(),
            None => false,
        };
        Ok(AiStatus {
            configured: row.is_some(),
            provider: row.as_ref().map(|r| r.provider),
            region: row.as_ref().and_then(|r| r.region.clone()),
            model: row.as_ref().map(|r| r.model.clone()),
            key_hint: row.as_ref().map(|r| r.key_hint.clone()),
            usable_here,
            retry_after_s: wait_secs(failures, last, now),
            tries_left: (WIPE_AFTER - failures).max(0),
            providers: providers::catalogue(),
            agents_here: self.plat.agents.available(),
            agent_name: agent.map(|k| k.name.to_string()),
            agent: agent.map(|k| k.id.to_string()),
        })
    }

    /// Replaces any key with a new one, sealed under `pin`.
    pub async fn ai_save(
        &self,
        provider: &str,
        region: Option<&str>,
        model: Option<&str>,
        api_key: &str,
        pin: &str,
    ) -> AppResult<AiStatus> {
        let provider = AiProvider::parse(provider).ok_or_else(|| {
            AppError::validation("Nhà cung cấp không hợp lệ", "invalid_ai_provider").with_field("provider")
        })?;
        let region = provider.check_region(region)?;
        let model = check_model(model.filter(|m| !m.trim().is_empty()).unwrap_or(provider.default_model()))?;
        check_key(api_key)?;
        check_pin(pin, "pin")?;

        let plat = &self.plat;
        let now = plat.clock.now_ms();
        let id = plat.random.new_uuid_v7(now);
        let secret = crypto::random_key(plat.random.as_ref());
        let salt = crypto::random_salt(plat.random.as_ref());
        let params = KdfParams::default();
        let kek = crypto::derive_key(pin, &salt, Some(secret.as_ref()), params).await?;
        let wrap = crypto::seal_blob(&kek, api_key.as_bytes(), &aad(&id, provider), plat.random.as_ref())?;
        let kdf = Kdf { params, salt: BASE64_STANDARD.encode(salt), secret_id: secret_id(secret.as_ref()) };
        let kdf = serde_json::to_string(&kdf).map_err(|_| AppError::io("Không lưu được khóa", "kdf_json"))?;
        let hint: String = {
            let chars: Vec<char> = api_key.chars().collect();
            chars[chars.len() - 4..].iter().collect()
        };

        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        delete_all(&mut tx, plat).await?;
        plat.secrets.set_secret(&secret_name(&id), secret.as_ref())?;
        let dev = device_id(&mut tx).await?;
        let seq = next_local_seq(&mut tx).await?;
        let stamp = make_stamp(&mut tx, now, seq, &dev).await?;
        sqlx::query(
            "INSERT INTO ai_key (id, created_at, updated_at, updated_by, deleted_at, versions, local_seq, provider, region, model, key_hint, wrap, kdf)
             VALUES (?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(now)
        .bind(now)
        .bind(&dev)
        .bind(stamp_map(&[AI_UNIT], &stamp))
        .bind(seq)
        .bind(provider.as_str())
        .bind(region)
        .bind(model)
        .bind(hint)
        .bind(wrap)
        .bind(kdf)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        drop(_guard);
        self.emit_data_changed(&["settings"]);
        self.ai_status().await
    }

    /// Changes the model or region of the key in use. No PIN: the key itself is not touched.
    pub async fn ai_update(&self, model: &str, region: Option<&str>) -> AppResult<AiStatus> {
        let model = check_model(model)?;
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            let row = current(&mut tx).await?.ok_or_else(not_set_up)?;
            let region = row.provider.check_region(region)?;
            let sets = [("model", model.into()), ("region", region.map_or(Value::Null, Value::from))];
            stamp_update(&mut tx, "ai_key", &row.id, &sets, self.plat.clock.now_ms()).await?;
            tx.commit().await?;
        }
        self.emit_data_changed(&["settings"]);
        self.ai_status().await
    }

    /// Deletes the key on every device: for a forgotten PIN or a key the owner no longer wants.
    pub async fn ai_forget(&self) -> AppResult<AiStatus> {
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            delete_all(&mut tx, &self.plat).await?;
            tx.commit().await?;
        }
        self.emit_data_changed(&["settings"]);
        self.ai_status().await
    }

    /// Opens the key with the PIN. Ten wrong PINs delete it everywhere.
    async fn ai_open(&self, pin: &str) -> AppResult<(AiProvider, Option<String>, String, Zeroizing<String>)> {
        check_pin(pin, "pin")?;
        let plat = &self.plat;
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let row = current(&mut tx).await?.ok_or_else(not_set_up)?;
        let (failures, last) = attempts(&mut tx).await?;
        match wait_secs(failures, last, plat.clock.now_ms()) {
            0 => {}
            s => return Err(AppError::rate_limited(s)),
        }
        let secret = device_secret(plat.secrets.as_ref(), &row)?.ok_or_else(|| {
            AppError::conflict(
                "Máy này chưa nhận được khóa từ máy đã ghép. Hãy đồng bộ lại, hoặc nhập lại khóa API.",
                "ai_secret_missing",
            )
        })?;
        let salt = BASE64_STANDARD
            .decode(&row.kdf.salt)
            .map_err(|_| AppError::io("Dữ liệu khóa AI bị hỏng", "invalid_ai_kdf"))?;
        let kek = crypto::derive_key(pin, &salt, Some(&secret), row.kdf.params).await?;
        let opened = crypto::open_blob(&kek, &row.wrap, &aad(&row.id, row.provider))
            .and_then(|k| String::from_utf8(k.to_vec()).ok())
            .map(Zeroizing::new);
        let Some(api_key) = opened else {
            let failures = failures + 1;
            if failures >= WIPE_AFTER {
                delete_all(&mut tx, plat).await?;
                tx.commit().await?;
                drop(_guard);
                self.emit_data_changed(&["settings"]);
                return Err(AppError::auth_failed(
                    "Sai mã PIN 10 lần nên khóa API đã bị xóa trên mọi máy. Hãy nhập lại khóa mới.",
                    "ai_key_wiped",
                ));
            }
            set_attempts(&mut tx, failures, Some(plat.clock.now_ms())).await?;
            tx.commit().await?;
            let left = WIPE_AFTER - failures;
            return Err(AppError::auth_failed(
                format!("Sai mã PIN AI. Còn {left} lần thử, hết lượt thì khóa API bị xóa."),
                "wrong_pin",
            )
            .with_field("pin")
            .with_count(left));
        };
        set_attempts(&mut tx, 0, None).await?;
        tx.commit().await?;
        Ok((row.provider, row.region, row.model, api_key))
    }

    async fn ai_call(&self, pin: &str, system: &str, text: &str, jpeg: Option<&[u8]>) -> AppResult<String> {
        let (provider, region, model, api_key) = self.ai_open(pin).await?;
        let req = providers::build(provider, region.as_deref(), &model, &api_key, system, text, jpeg);
        let res = self.plat.web.post_json(req.url, &req.headers, req.body).await?;
        providers::read_answer(provider, res.status, &res.body, &api_key)
        // `api_key` and the headers holding it are wiped here.
    }

    /// Checks the PIN, the key and the model with a tiny text-only request.
    pub async fn ai_test(&self, pin: &str) -> AppResult<()> {
        self.ai_call(pin, "Reply with the single word OK.", "OK?", None).await.map(|_| ())
    }

    /// Reads a timetable picture with the AI, then saves it like a file import, for review.
    pub async fn timetable_import_ai(&self, source: &str, pin: &str) -> AppResult<TimetableImportResponse> {
        let (bytes, kind) = import::read_source(source).await?;
        if kind != Kind::Image {
            return Err(AppError::unsupported("AI chỉ đọc ảnh .png hoặc .jpg", "unsupported_type")
                .with_field("source"));
        }
        let jpeg = tokio::task::spawn_blocking(move || picture::prepare(&bytes))
            .await
            .map_err(|_| AppError::io("Không đọc được ảnh", "image_failed"))??;
        let answer = self.ai_call(pin, rows::SYSTEM, rows::ASK, Some(&jpeg)).await?;
        self.save_import(rows::parse(&answer)?).await
    }
}

async fn chosen_agent(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Option<&'static agents::Known>> {
    Ok(get_meta(tx, AGENT_META).await?.as_deref().and_then(agents::known))
}

impl CoreService {
    /// Looks for every known AI program on this computer and asks each whether it reads pictures.
    pub async fn ai_agents(&self) -> AppResult<agents::AiAgents> {
        let chosen = {
            let mut tx = self.pool.begin().await?;
            chosen_agent(&mut tx).await?.map(|k| k.id.to_string())
        };
        let here = self.plat.agents.available();
        let mut list = Vec::new();
        for k in agents::KNOWN {
            let program = if here { self.plat.agents.locate(k.programs) } else { None };
            let (usable, note) = match &program {
                None => (false, None),
                Some(p) => match self.agent_reads_images(k, p).await {
                    Ok(true) => (true, None),
                    Ok(false) => (false, Some("Không đọc được ảnh".to_string())),
                    Err(e) => (false, Some(e.message)),
                },
            };
            list.push(agents::AiAgent {
                id: k.id.to_string(),
                name: k.name.to_string(),
                installed: program.is_some(),
                usable,
                note,
            });
        }
        Ok(agents::AiAgents { supported_here: here, agents: list, chosen })
    }

    async fn agent_reads_images(&self, k: &agents::Known, program: &str) -> AppResult<bool> {
        if k.driver == agents::Driver::ClaudeCode {
            return Ok(true);
        }
        let args = agents::args_for(k, "");
        let mut pipe = self.plat.agents.start(program, &args).await?;
        agents::Acp::new(pipe.as_mut()).reads_images().await
    }

    /// Chooses the installed AI program that reads pictures; None goes back to the API key.
    pub async fn ai_choose_agent(&self, id: Option<&str>) -> AppResult<AiStatus> {
        if let Some(id) = id {
            let k = agents::known(id)
                .ok_or_else(|| AppError::validation("Không biết AI này", "unknown_agent").with_field("id"))?;
            let program = self.agent_program(k)?;
            if !self.agent_reads_images(k, &program).await? {
                return Err(agents::no_images());
            }
        }
        let mut tx = self.pool.begin().await?;
        set_meta(&mut tx, AGENT_META, id.unwrap_or("")).await?;
        tx.commit().await?;
        self.ai_status().await
    }

    fn agent_program(&self, k: &agents::Known) -> AppResult<String> {
        if !self.plat.agents.available() {
            return Err(AppError::unsupported("Chỉ máy tính mới dùng được AI cài sẵn", "agents_unavailable"));
        }
        self.plat.agents.locate(k.programs).ok_or_else(|| {
            AppError::not_found(format!("Không thấy {} trên máy này nữa", k.name), "agent_missing")
        })
    }

    /// Reads a timetable picture with the chosen installed AI program. No PIN: nothing secret
    /// is stored by this app, the program signs in on its own.
    pub async fn timetable_import_agent(&self, source: &str) -> AppResult<TimetableImportResponse> {
        let k = {
            let mut tx = self.pool.begin().await?;
            chosen_agent(&mut tx).await?
        }
        .ok_or_else(|| AppError::conflict("Chưa chọn AI có sẵn trên máy trong Cài đặt", "agent_not_chosen"))?;
        let program = self.agent_program(k)?;
        let (bytes, kind) = import::read_source(source).await?;
        if kind != Kind::Image {
            return Err(AppError::unsupported("AI chỉ đọc ảnh .png hoặc .jpg", "unsupported_type")
                .with_field("source"));
        }
        let jpeg = tokio::task::spawn_blocking(move || picture::prepare(&bytes))
            .await
            .map_err(|_| AppError::io("Không đọc được ảnh", "image_failed"))??;
        let args = agents::args_for(k, rows::SYSTEM);
        let mut pipe = self.plat.agents.start(&program, &args).await?;
        let answer = match k.driver {
            agents::Driver::ClaudeCode => agents::claude_read(pipe.as_mut(), rows::ASK, &jpeg).await?,
            agents::Driver::Acp => agents::Acp::new(pipe.as_mut()).read(rows::SYSTEM, rows::ASK, &jpeg).await?,
        };
        drop(pipe);
        self.save_import(rows::parse(&answer)?).await
    }
}
