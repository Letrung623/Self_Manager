use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use self_manager_core::error::{AppError, AppResult};
use self_manager_core::platform::{
    Alarm, Discovery, EventSink, Files, LocalQr, PeerFound, Qr, Secrets,
};
use self_manager_core::reminders::Reminder;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

// The same entry API on both: Windows Credential Manager, or on Android app-private storage
// encrypted with an Android Keystore key (see `init_secret_store`).
#[cfg(target_os = "android")]
use keyring_core::{Entry, Error as KeyError};
#[cfg(windows)]
use keyring::{Entry, Error as KeyError};

#[cfg(windows)]
const KEYRING_SERVICE: &str = "app.selfmanager.desktop";
#[cfg(target_os = "android")]
const KEYRING_SERVICE: &str = "app.selfmanager.android";

/// Android needs its store chosen once, before the first entry; Windows has a default.
pub fn init_secret_store() -> Result<(), String> {
    #[cfg(target_os = "android")]
    keyring_core::set_default_store(
        android_native_keyring_store::Store::new().map_err(|e| e.to_string())?,
    );
    Ok(())
}

fn keyring_service() -> String {
    match crate::test_data_dir() {
        Some(dir) => format!("{KEYRING_SERVICE}.test.{}", dir.display()),
        None => KEYRING_SERVICE.to_string(),
    }
}

pub struct KeyringSecrets;

impl Secrets for KeyringSecrets {
    fn get_secret(&self, name: &str) -> AppResult<Option<Vec<u8>>> {
        let entry = Entry::new(&keyring_service(), name).map_err(|e| {
            AppError::io(
                format!("Không truy cập được kho khóa của máy: {e}"),
                "keyring_entry_error",
            )
        })?;
        match entry.get_secret() {
            Ok(bytes) => Ok(Some(bytes)),
            Err(KeyError::NoEntry) => Ok(None),
            Err(e) => Err(AppError::io(
                format!("Không đọc được khóa bảo mật của máy: {e}"),
                "keyring_read_error",
            )),
        }
    }

    fn set_secret(&self, name: &str, value: &[u8]) -> AppResult<()> {
        let entry = Entry::new(&keyring_service(), name).map_err(|e| {
            AppError::io(
                format!("Không truy cập được kho khóa của máy: {e}"),
                "keyring_entry_error",
            )
        })?;
        entry.set_secret(value).map_err(|e| {
            AppError::io(
                format!("Không lưu được khóa bảo mật vào máy: {e}"),
                "keyring_write_error",
            )
        })
    }

    fn delete_secret(&self, name: &str) -> AppResult<()> {
        let entry = Entry::new(&keyring_service(), name).map_err(|e| {
            AppError::io(
                format!("Không truy cập được kho khóa của máy: {e}"),
                "keyring_entry_error",
            )
        })?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyError::NoEntry) => Ok(()),
            Err(e) => Err(AppError::io(
                format!("Không xóa được khóa bảo mật trên máy: {e}"),
                "keyring_delete_error",
            )),
        }
    }
}

pub struct NotifyAlarm {
    app: AppHandle,
    scheduled: Mutex<Vec<i64>>,
}

impl NotifyAlarm {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            scheduled: Mutex::new(Vec::new()),
        }
    }

    pub fn next_end_ms(&self) -> Option<i64> {
        self.scheduled.lock().unwrap().first().copied()
    }
}

/// One notification id per phase end, derived from its time, so rescheduling the same end
/// replaces its alarm instead of stacking a second one.
#[cfg(target_os = "android")]
fn phase_end_id(end_ms: i64) -> i32 {
    700_000_000 + ((end_ms / 1000).rem_euclid(100_000_000)) as i32
}

#[cfg(target_os = "android")]
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

#[cfg(target_os = "android")]
impl NotifyAlarm {
    /// Cancels only ends still ahead: one that just rang stays on screen.
    fn cancel_pending(&self, ends: impl IntoIterator<Item = i64>) {
        let now = now_ms();
        let ids: Vec<i32> = ends.into_iter().filter(|e| *e > now).map(phase_end_id).collect();
        if !ids.is_empty() {
            let _ = self.app.notification().cancel(ids);
        }
    }
}

impl Alarm for NotifyAlarm {
    fn schedule_phase_ends(&self, ends_at_ms: &[i64]) {
        #[cfg_attr(windows, allow(unused_variables))]
        let old = std::mem::replace(&mut *self.scheduled.lock().unwrap(), ends_at_ms.to_vec());
        // Android may freeze the app when the screen is off, so the system posts these.
        #[cfg(target_os = "android")]
        {
            self.cancel_pending(old.into_iter().filter(|e| !ends_at_ms.contains(e)));
            let now = now_ms();
            for end_ms in ends_at_ms.iter().copied().filter(|e| *e > now) {
                let Ok(date) =
                    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(end_ms) * 1_000_000)
                else {
                    continue;
                };
                let _ = self
                    .app
                    .notification()
                    .builder()
                    .id(phase_end_id(end_ms))
                    .title("⏱ Hết giờ Pomodoro")
                    .body("Mở Self Manager để sang vòng tiếp theo.")
                    .schedule(tauri_plugin_notification::Schedule::At {
                        date,
                        repeating: false,
                        allow_while_idle: true,
                    })
                    .show();
            }
        }
    }

    fn cancel_all(&self) {
        #[cfg_attr(windows, allow(unused_variables))]
        let old = std::mem::take(&mut *self.scheduled.lock().unwrap());
        #[cfg(target_os = "android")]
        self.cancel_pending(old);
    }

    fn ring_and_notify(&self, title: &str, body: &str) {
        // On Android the scheduled notification for this end already rang.
        #[cfg(target_os = "android")]
        let _ = (title, body);
        #[cfg(windows)]
        {
            ring();
            self.notify(title, body);
        }
    }

    fn notify(&self, title: &str, body: &str) {
        // Lets the real app be checked on a computer whose owner turned notifications off.
        #[cfg(debug_assertions)]
        eprintln!("notify: {title} | {body}");
        let _ = self.app.notification().builder().title(title).body(body).show();
    }

    fn schedule_reminders(&self, reminders: &[Reminder]) {
        // On Windows the background loop asks for the due ones instead.
        #[cfg(windows)]
        let _ = reminders;
        #[cfg(target_os = "android")]
        crate::phone::android::schedule_reminders(&self.app, reminders);
    }

    fn is_ready(&self) -> bool {
        true
    }
}

#[cfg(windows)]
fn bell_wav() -> Vec<u8> {
    const RATE: u32 = 44_100;
    const STRIKES: [(f32, f32); 4] = [(0.0, 880.0), (0.45, 1174.7), (1.3, 880.0), (1.75, 1174.7)];
    let frames = RATE * 3;
    let mut wav = Vec::with_capacity(44 + frames as usize * 2);
    wav.extend(b"RIFF");
    wav.extend((36 + frames * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    for v in [1u16, 1] {
        wav.extend(v.to_le_bytes());
    }
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    for v in [2u16, 16] {
        wav.extend(v.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend((frames * 2).to_le_bytes());
    for i in 0..frames {
        let t = i as f32 / RATE as f32;
        let sample: f32 = STRIKES
            .iter()
            .filter(|(at, _)| t >= *at)
            .map(|(at, hz)| {
                let age = t - at;
                let wave = (std::f32::consts::TAU * hz * age).sin()
                    + 0.35 * (std::f32::consts::TAU * hz * 2.76 * age).sin();
                wave * (-4.0 * age).exp() * (age * 200.0).min(1.0)
            })
            .sum();
        let level = (sample * 0.35).clamp(-1.0, 1.0) * f32::from(i16::MAX);
        wav.extend((level as i16).to_le_bytes());
    }
    wav
}

/// Plays through Windows itself, so it also sounds while the window is hidden.
#[cfg(windows)]
fn ring() {
    use std::sync::OnceLock;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    static BELL: OnceLock<Vec<u8>> = OnceLock::new();
    let bell = BELL.get_or_init(bell_wav);
    // SAFETY: the buffer is a complete WAV file and lives as long as the process, which
    // SND_ASYNC with SND_MEMORY requires.
    unsafe {
        PlaySoundW(
            bell.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

pub struct OsFiles {
    #[cfg_attr(windows, allow(dead_code))]
    app: AppHandle,
}

impl OsFiles {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Files for OsFiles {
    fn open_external_url(&self, raw_url: &str) -> AppResult<()> {
        let parsed = url::Url::parse(raw_url).map_err(|_| {
            AppError::validation("Liên kết không hợp lệ", "invalid_url").with_field("link")
        })?;
        let scheme = parsed.scheme().to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(AppError::unsupported(
                "Chỉ mở được liên kết bắt đầu bằng http:// hoặc https://",
                "unsupported_link_scheme",
            ));
        }
        #[cfg(target_os = "android")]
        {
            use tauri_plugin_opener::OpenerExt;
            return self.app.opener().open_url(parsed.as_str(), None::<&str>).map_err(|e| {
                AppError::io(format!("Không mở được trình duyệt: {e}"), "open_url_failed")
            });
        }
        #[cfg(windows)]
        std::process::Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(parsed.as_str())
            .spawn()
            .map_err(|e| {
                AppError::io(
                    format!("Không mở được trình duyệt: {e}"),
                    "open_url_failed",
                )
            })?;
        Ok(())
    }

    #[cfg(target_os = "android")]
    fn open_system_settings(&self, kind: &str) -> AppResult<()> {
        Err(AppError::unsupported(
            format!("Điện thoại chưa hỗ trợ mở cài đặt '{kind}'"),
            "unsupported_system_settings",
        ))
    }

    #[cfg(windows)]
    fn open_system_settings(&self, kind: &str) -> AppResult<()> {
        let uri = match kind {
            "notifications" => "ms-settings:notifications",
            "camera" => "ms-settings:privacy-webcam",
            "battery" => "ms-settings:powersleep",
            _ => {
                return Err(AppError::unsupported(
                    format!("Windows không hỗ trợ mở cài đặt '{kind}'"),
                    "unsupported_system_settings",
                ));
            }
        };
        std::process::Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(uri)
            .spawn()
            .map_err(|e| {
                AppError::io(
                    format!("Không mở được Cài đặt Windows: {e}"),
                    "open_settings_failed",
                )
            })?;
        Ok(())
    }
}

const SERVICE_TYPE: &str = "_selfmanager._tcp.local.";

pub static LOCAL_NETWORK_BLOCKED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct MdnsDiscovery {
    daemon: Mutex<Option<ServiceDaemon>>,
}

fn mdns_error(e: mdns_sd::Error) -> AppError {
    AppError::network(format!("Không tìm được thiết bị trong mạng: {e}"), "mdns_failed")
}

impl Discovery for MdnsDiscovery {
    fn start(&self, id: &str, port: u16, found: PeerFound) -> AppResult<()> {
        let mut current = self.daemon.lock().unwrap();
        if let Some(Ok(done)) = current.take().map(|old| old.shutdown()) {
            let _ = done.recv_timeout(Duration::from_millis(500));
        }
        let daemon = ServiceDaemon::new().map_err(mdns_error)?;
        let props = [("v", "1"), ("id", id)];
        let info = ServiceInfo::new(SERVICE_TYPE, id, &format!("{id}.local."), "", port, &props[..])
            .map_err(mdns_error)?
            .enable_addr_auto();
        let events = daemon.browse(SERVICE_TYPE).map_err(mdns_error)?;
        daemon.register(info).map_err(mdns_error)?;
        let own = id.to_string();
        std::thread::spawn(move || {
            while let Ok(event) = events.recv() {
                let ServiceEvent::ServiceResolved(peer) = event else { continue };
                let Some(peer_id) = peer.get_property_val_str("id") else { continue };
                if peer_id == own {
                    continue;
                }
                let addrs: Vec<SocketAddr> = peer
                    .get_addresses_v4()
                    .into_iter()
                    .map(|ip| SocketAddr::new(ip.into(), peer.get_port()))
                    .collect();
                if !addrs.is_empty() {
                    found(peer_id.to_string(), addrs);
                }
            }
        });
        *current = Some(daemon);
        Ok(())
    }

    fn stop(&self) {
        if let Some(daemon) = self.daemon.lock().unwrap().take() {
            let _ = daemon.shutdown();
        }
    }

    fn local_addresses(&self) -> Vec<IpAddr> {
        if_addrs::get_if_addrs()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| !i.is_loopback() && !i.is_link_local())
            .map(|i| i.ip())
            .filter(|ip| matches!(ip, IpAddr::V4(v4) if v4.is_private()))
            .collect()
    }

    fn blocked(&self) -> bool {
        LOCAL_NETWORK_BLOCKED.load(Ordering::Relaxed)
    }
}

pub struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl EventSink for TauriEventSink {
    fn emit(&self, event_name: &str, payload: serde_json::Value) {
        let _ = self.app.emit(event_name, payload);
    }
}

pub fn make_local_qr() -> Box<dyn Qr> {
    Box::new(LocalQr)
}
