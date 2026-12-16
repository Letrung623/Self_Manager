use std::process::Command;
use std::sync::Mutex;

use self_manager_core::error::{AppError, AppResult};
use self_manager_core::platform::{
    Alarm, Discovery, EventSink, Files, Ocr, OcrCell, Qr, LocalQr, Secrets,
};
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

const KEYRING_SERVICE: &str = "app.selfmanager.desktop";

pub struct WindowsSecrets;

impl Secrets for WindowsSecrets {
    fn get_secret(&self, name: &str) -> AppResult<Option<Vec<u8>>> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, name).map_err(|e| {
            AppError::io(
                format!("Không truy cập được Windows Credential Manager: {e}"),
                "keyring_entry_error",
            )
        })?;
        match entry.get_secret() {
            Ok(bytes) => Ok(Some(bytes)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::io(
                format!("Không đọc được khóa bảo mật từ Windows: {e}"),
                "keyring_read_error",
            )),
        }
    }

    fn set_secret(&self, name: &str, value: &[u8]) -> AppResult<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, name).map_err(|e| {
            AppError::io(
                format!("Không truy cập được Windows Credential Manager: {e}"),
                "keyring_entry_error",
            )
        })?;
        entry.set_secret(value).map_err(|e| {
            AppError::io(
                format!("Không lưu được khóa bảo mật vào Windows: {e}"),
                "keyring_write_error",
            )
        })
    }

    fn delete_secret(&self, name: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, name).map_err(|e| {
            AppError::io(
                format!("Không truy cập được Windows Credential Manager: {e}"),
                "keyring_entry_error",
            )
        })?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::io(
                format!("Không xóa được khóa bảo mật trên Windows: {e}"),
                "keyring_delete_error",
            )),
        }
    }
}

pub struct WindowsAlarm {
    app: AppHandle,
    scheduled: Mutex<Vec<i64>>,
}

impl WindowsAlarm {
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

impl Alarm for WindowsAlarm {
    fn schedule_phase_ends(&self, ends_at_ms: &[i64]) {
        *self.scheduled.lock().unwrap() = ends_at_ms.to_vec();
    }

    fn cancel_all(&self) {
        self.scheduled.lock().unwrap().clear();
    }

    fn ring_and_notify(&self, title: &str, body: &str) {
        let _ = self
            .app
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
    }

    fn is_ready(&self) -> bool {
        true
    }
}

pub struct WindowsFiles;

impl Files for WindowsFiles {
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
        Command::new("rundll32.exe")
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
        Command::new("rundll32.exe")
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

pub struct WindowsOcr;

impl Ocr for WindowsOcr {
    fn extract_text_cells(&self, _image_bytes: &[u8]) -> AppResult<Vec<OcrCell>> {
        Err(AppError::unsupported(
            "Chưa cài Tesseract trên máy này. Hãy xuất lịch ra PDF hoặc .xlsx/.csv/.ics rồi tải lên để đọc chính xác hơn.",
            "ocr_not_installed",
        ))
    }
}

pub struct WindowsDiscovery;
impl Discovery for WindowsDiscovery {}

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
