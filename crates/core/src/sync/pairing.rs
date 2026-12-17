//! Pairing through a QR code (UC-17, BR-19). Neither side keeps anything until both agree.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use base64::prelude::{Engine, BASE64_STANDARD, BASE64_URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;
use ts_rs::TS;

use super::engine::{address_meta, is_local, Stream, SyncEngine, REPLY_LIMIT};
use super::merge;
use super::wire::{self, DiaryOffer, Message, Who, SYNC_VERSION};
use crate::db;
use crate::diary::{keys, pages};
use crate::error::{AppError, AppResult};
use crate::service::CoreService;
use crate::settings::{Device, DeviceType};

const QR_VERSION: i64 = 1;
const TOKEN_LIFE_MS: i64 = 5 * 60 * 1000;
/// How long the showing device waits while the owner types both PINs.
const DECISION_LIMIT: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// What the QR code holds. Short names keep it small enough for a laptop webcam.
#[derive(Debug, Serialize, Deserialize)]
struct QrPayload {
    v: i64,
    device_id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    fingerprint: String,
    addresses: Vec<IpAddr>,
    port: u16,
    token: String,
    expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PairOffer {
    pub qr_svg: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PairState {
    Paired,
    DiaryPinsRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PairResult {
    pub pairing_id: String,
    pub state: PairState,
    pub device: Device,
}

/// A pairing that waits for both PINs. Dropping it closes the connection.
pub struct PendingPair {
    stream: Box<dyn Stream>,
    who: Who,
    fingerprint: String,
    address: SocketAddr,
    diary: DiaryOffer,
    pub expires_at: i64,
}

fn not_reachable() -> AppError {
    AppError::network("Hai máy phải chung Wi-Fi và cùng mở app", "peer_unreachable")
}

fn bad_qr(message: &str, reason: &str) -> AppError {
    AppError::validation(message, reason).with_field("qr")
}

fn refusal(code: &str) -> AppError {
    match code {
        "version" => AppError::version("Hãy cập nhật app trên máy kia", "sync_version_mismatch"),
        "token" => AppError::auth_failed(
            "Mã QR đã dùng hoặc hết hạn, hãy quét mã mới",
            "pairing_token_refused",
        ),
        _ => not_reachable(),
    }
}

fn same_bytes(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn device_of(who: &Who, last_synced_at: Option<i64>) -> Device {
    Device {
        id: who.device_id.clone(),
        name: who.name.chars().take(60).collect(),
        device_type: if who.kind == "phone" { DeviceType::Phone } else { DeviceType::Computer },
        connected: false,
        last_synced_at,
    }
}

impl SyncEngine {
    /// Tokens work once, also when the pairing is not finished.
    fn use_token(&self, token: &str, now: i64) -> bool {
        self.offers(|offers| {
            let found =
                offers.iter().find(|(t, e)| same_bytes(t, token) && **e > now).map(|o| o.0.clone());
            found.is_some_and(|t| offers.remove(&t).is_some())
        })
    }

    /// The side that shows the QR code.
    pub(super) async fn answer_pairing<S: Stream>(
        &self,
        mut stream: S,
        address: SocketAddr,
        fingerprint: &str,
        who: Who,
        token: &str,
    ) {
        let Some(svc) = self.service() else { return };
        let error = |code: &str| Message::Error { code: code.into() };
        if who.sync_version != SYNC_VERSION {
            let _ = wire::send(&mut stream, &error("version")).await;
            return;
        }
        if !self.use_token(token, svc.plat.clock.now_ms()) {
            let _ = wire::send(&mut stream, &error("token")).await;
            return;
        }
        let (Some(me), Ok(diary)) = (self.who().await, svc.diary_offer().await) else { return };
        if who.device_id == me.device_id || who.device_id.is_empty() || who.device_id.len() > 120 {
            return;
        }
        let offer = Message::PairOffer { who: me, diary: diary.map(Box::new) };
        if wire::send(&mut stream, &offer).await.is_err() {
            return;
        }
        let Ok(Ok(Message::PairCommit)) = timeout(DECISION_LIMIT, wire::receive(&mut stream)).await
        else {
            return;
        };
        let back = SocketAddr::new(address.ip(), who.port);
        let stored = async {
            let _guard = svc.write_lock.lock().await;
            let mut tx = svc.pool.begin().await?;
            store_pair(&mut tx, &who, fingerprint, back, svc.plat.clock.now_ms()).await?;
            tx.commit().await?;
            Ok::<_, AppError>(())
        }
        .await;
        if stored.is_err() {
            return;
        }
        let _ = wire::send(&mut stream, &Message::PairDone).await;
        self.publish_status().await;
        self.dial_soon();
    }
}

async fn store_pair(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    who: &Who,
    fingerprint: &str,
    address: SocketAddr,
    now: i64,
) -> AppResult<()> {
    sqlx::query("DELETE FROM paired_device WHERE fingerprint = ? OR device_id = ?")
        .bind(fingerprint)
        .bind(&who.device_id)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO paired_device (device_id, name, type, fingerprint, paired_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&who.device_id)
    .bind(crate::util::clean_required_text(&who.name, 60, "name")?)
    .bind(if who.kind == "phone" { "phone" } else { "computer" })
    .bind(fingerprint)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    db::set_meta(tx, &address_meta(&who.device_id), &address.to_string()).await
}

impl CoreService {
    /// The diary in use with everything needed to check its PIN on the other device.
    async fn diary_offer(&self) -> AppResult<Option<DiaryOffer>> {
        let mut tx = self.pool.begin().await?;
        let Some(key) = keys::primary(&mut tx).await? else { return Ok(None) };
        let Some(secret) = keys::device_secret(self.plat.secrets.as_ref(), &key)? else {
            return Ok(None);
        };
        let row = merge::row_of(&mut tx, "diary_key", &key.id).await?;
        Ok(row.map(|key| DiaryOffer { key, secret: BASE64_STANDARD.encode(secret) }))
    }

    pub async fn pair_offer(self: &Arc<Self>) -> AppResult<PairOffer> {
        let engine = self.engine().await?;
        let mut addresses = self.plat.discovery.local_addresses();
        addresses.retain(|a| is_local(*a));
        // A QR code a webcam can read has room for a few addresses only.
        addresses.truncate(4);
        if addresses.is_empty() {
            return Err(AppError::network(
                "Máy này chưa vào mạng Wi-Fi hay mạng nội bộ nào",
                "no_network",
            ));
        }
        let mut raw = [0u8; 32];
        self.plat.random.fill_bytes(&mut raw);
        let token = BASE64_URL_SAFE_NO_PAD.encode(raw);
        let expires_at = self.plat.clock.now_ms() + TOKEN_LIFE_MS;
        let who = engine.who().await.ok_or_else(not_reachable)?;
        let payload = QrPayload {
            v: QR_VERSION,
            device_id: who.device_id,
            name: who.name,
            kind: who.kind,
            fingerprint: engine.identity.fingerprint.clone(),
            addresses,
            port: engine.port(),
            token: token.clone(),
            expires_at,
        };
        let text = serde_json::to_string(&payload)
            .map_err(|_| AppError::network("Không tạo được mã QR", "qr_failed"))?;
        let qr_svg = self
            .plat
            .qr
            .render_svg(&text)
            .map_err(|_| AppError::network("Không tạo được mã QR", "qr_failed"))?;
        engine.offers(|o| o.insert(token, expires_at));
        Ok(PairOffer { qr_svg, expires_at })
    }

    pub async fn pair_stop_offer(&self) {
        if let Some(engine) = self.sync.get() {
            engine.offers(|o| o.clear());
        }
    }

    pub async fn pair_accept(self: &Arc<Self>, qr: &str) -> AppResult<PairResult> {
        let payload: QrPayload = serde_json::from_str(qr)
            .map_err(|_| bad_qr("Đây không phải mã QR của Self Manager", "foreign_qr"))?;
        if payload.v != QR_VERSION {
            return Err(refusal("version"));
        }
        let now = self.plat.clock.now_ms();
        if payload.expires_at <= now {
            return Err(bad_qr("Mã QR đã hết hạn, hãy quét mã mới", "expired_qr"));
        }
        let engine = self.engine().await?;
        let me = engine.who().await.ok_or_else(not_reachable)?;
        if payload.device_id == me.device_id || payload.fingerprint == engine.identity.fingerprint {
            return Err(bad_qr("Đây là mã QR của chính máy này", "own_qr"));
        }
        let addresses: Vec<SocketAddr> = payload
            .addresses
            .iter()
            .filter(|a| is_local(**a))
            .map(|a| SocketAddr::new(*a, payload.port))
            .collect();
        if addresses.is_empty() {
            return Err(bad_qr("Mã QR này không thuộc mạng nội bộ", "foreign_address"));
        }
        let (mut stream, address) = engine
            .connect(&addresses, &payload.fingerprint)
            .await
            .ok_or_else(not_reachable)?;
        let request = Message::PairRequest { who: me, token: payload.token };
        wire::send(&mut stream, &request).await?;
        let reply =
            timeout(REPLY_LIMIT, wire::receive(&mut stream)).await.map_err(|_| not_reachable())??;
        let (who, diary) = match reply {
            Message::PairOffer { who, diary } if who.device_id == payload.device_id => (who, diary),
            Message::Error { code } => return Err(refusal(&code)),
            _ => return Err(not_reachable()),
        };

        let mine = {
            let mut tx = self.pool.begin().await?;
            keys::primary(&mut tx).await?
        };
        let theirs = diary.as_ref().and_then(|d| keys::from_table_row(&d.key));
        let pairing_id = self.plat.random.new_uuid_v7(now);
        let device = device_of(&who, None);
        if let (Some(mine), Some(theirs), Some(diary)) = (&mine, &theirs, diary) {
            if mine.id != theirs.id {
                let waiting = PendingPair {
                    stream: Box::new(stream),
                    who,
                    fingerprint: payload.fingerprint,
                    address,
                    diary: *diary,
                    expires_at: now + TOKEN_LIFE_MS,
                };
                engine.pending(|p| p.insert(pairing_id.clone(), waiting));
                return Ok(PairResult { pairing_id, state: PairState::DiaryPinsRequired, device });
            }
        }

        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        store_pair(&mut tx, &who, &payload.fingerprint, address, now).await?;
        finish(&mut stream).await?;
        tx.commit().await?;
        drop(_guard);
        engine.publish_status().await;
        engine.dial_soon();
        Ok(PairResult { pairing_id, state: PairState::Paired, device })
    }

    /// BR-19: this device's pages move under the diary of the device that showed the QR code.
    pub async fn pair_resolve_diary(
        self: &Arc<Self>,
        pairing_id: &str,
        own_pin: &str,
        other_pin: &str,
    ) -> AppResult<Device> {
        let engine = self.engine().await?;
        let missing = || {
            AppError::not_found("Lần ghép này đã hết hạn, hãy quét lại mã QR", "pairing_not_found")
        };
        let now = self.plat.clock.now_ms();
        let mut pair = engine
            .pending(|p| p.remove(pairing_id))
            .filter(|p| p.expires_at > now)
            .ok_or_else(missing)?;

        let guard = self.write_lock.lock().await;
        let opened = async {
            let mut tx = self.pool.begin().await?;
            let mine = keys::primary(&mut tx).await?.ok_or_else(missing)?;
            drop(tx);
            let theirs = keys::from_table_row(&pair.diary.key).ok_or_else(missing)?;
            let secret = BASE64_STANDARD.decode(&pair.diary.secret).map_err(|_| missing())?;
            let my_secret = keys::device_secret(self.plat.secrets.as_ref(), &mine)?;
            let opened = self
                .open_both((&mine, my_secret, own_pin), (&theirs, Some(secret.clone()), other_pin))
                .await?;
            Ok::<_, AppError>((mine, theirs, secret, opened))
        }
        .await;
        let (mine, theirs, secret, (old, new)) = match opened {
            Ok(o) => o,
            Err(e) => {
                // A wrong PIN may be tried again on the same connection.
                if e.details.reason != "pairing_not_found" {
                    engine.pending(|p| p.insert(pairing_id.to_string(), pair));
                }
                return Err(e);
            }
        };

        let mut tx = self.pool.begin().await?;
        merge::merge_rows(&mut tx, std::slice::from_ref(&pair.diary.key), &self.plat).await?;
        pages::rekey(&mut tx, (&mine.id, &old), (&theirs.id, &new), &self.plat).await?;
        keys::set_status(&mut tx, &mine.id, "retired", now).await?;
        store_pair(&mut tx, &pair.who, &pair.fingerprint, pair.address, now).await?;
        finish(&mut pair.stream).await?;
        self.plat.secrets.set_secret(&keys::secret_name(&theirs.id), &secret)?;
        tx.commit().await?;
        drop(guard);

        self.diary_lock("keys_changed").await;
        self.emit_data_changed(&["diary"]);
        engine.publish_status().await;
        engine.dial_soon();
        Ok(device_of(&pair.who, None))
    }

    pub async fn pair_cancel(&self, pairing_id: &str) -> AppResult<()> {
        self.sync
            .get()
            .and_then(|e| e.pending(|p| p.remove(pairing_id)))
            .map(drop)
            .ok_or_else(|| AppError::not_found("Không có lần ghép nào đang chờ", "pairing_not_found"))
    }

    pub async fn pair_revoke(&self, device_id: &str) -> AppResult<()> {
        let changed = {
            let _guard = self.write_lock.lock().await;
            sqlx::query(
                "UPDATE paired_device SET revoked_at = ? WHERE device_id = ? AND revoked_at IS NULL",
            )
            .bind(self.plat.clock.now_ms())
            .bind(device_id)
            .execute(&self.pool)
            .await?
            .rows_affected()
        };
        if changed == 0 {
            return Err(AppError::not_found("Không tìm thấy thiết bị này", "device_not_found"));
        }
        if let Some(engine) = self.sync.get() {
            engine.disconnect(device_id);
            engine.publish_status().await;
        }
        Ok(())
    }
}

/// The last two messages: after them both sides keep the pairing.
async fn finish<S: Stream + ?Sized>(mut stream: &mut S) -> AppResult<()> {
    wire::send(&mut stream, &Message::PairCommit).await?;
    match timeout(REPLY_LIMIT, wire::receive(&mut stream)).await {
        Ok(Ok(Message::PairDone)) => Ok(()),
        _ => Err(not_reachable()),
    }
}
