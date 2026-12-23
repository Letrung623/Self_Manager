use std::panic::Location;
use std::sync::Arc;

use chrono::{FixedOffset, Utc};
use self_manager_core::errlog::{render_report, ErrorEvent, ErrorLog, ErrorSource, ReportHeader};
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::platform::{Clock, SystemClock};

/// The panic payload is never read: it can carry any text the failing code held.
pub fn panic_event(at_ms: i64, location: Option<&Location<'_>>) -> ErrorEvent {
    ErrorEvent {
        at_ms,
        source: ErrorSource::Panic,
        command: None,
        code: None,
        reason: None,
        // Only the file name: the full path can hold the builder's user name.
        location: location.map(|l| {
            let file = l.file().rsplit(['/', '\\']).next().unwrap_or_default();
            format!("{file}:{}", l.line())
        }),
    }
}

pub fn install_panic_hook(log: Arc<ErrorLog>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log.record(&panic_event(Utc::now().timestamp_millis(), info.location()));
        previous(info);
    }));
}

pub fn report(log: &ErrorLog, app_version: String) -> String {
    let clock = SystemClock;
    let header = ReportHeader {
        app_version,
        platform: std::env::consts::OS.to_string(),
        os_version: os_version(),
        exported_at_ms: clock.now_ms(),
    };
    let offset = FixedOffset::east_opt(clock.local_offset_secs())
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    render_report(&header, &log.events(), offset)
}

#[cfg(windows)]
pub fn os_version() -> String {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    // SAFETY: an all-zero OSVERSIONINFOW is valid; RtlGetVersion only writes into it.
    let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
    if unsafe { RtlGetVersion(&mut info) } != 0 {
        return "Windows".into();
    }
    format!("Windows {}.{}.{}", info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber)
}

#[cfg(target_os = "android")]
pub fn os_version() -> String {
    fn prop(name: &std::ffi::CStr) -> String {
        let mut buf = [0u8; 92];
        // SAFETY: the buffer is PROP_VALUE_MAX bytes, the size the call may write.
        let n = unsafe { libc::__system_property_get(name.as_ptr(), buf.as_mut_ptr().cast()) };
        String::from_utf8_lossy(&buf[..n.clamp(0, 91) as usize]).into_owned()
    }
    format!("Android {} (API {})", prop(c"ro.build.version.release"), prop(c"ro.build.version.sdk"))
}

#[cfg(not(any(windows, target_os = "android")))]
pub fn os_version() -> String {
    std::env::consts::OS.to_string()
}

pub fn write_report(app: &tauri::AppHandle, destination: &str, text: &str) -> AppResult<()> {
    write_text(app, destination, text)
        .map_err(|()| AppError::io("Không lưu được báo cáo lỗi vào nơi đã chọn", "error_report_write_failed"))
}

/// Writes to what the save dialog returned: a path, or a `content://` URI on Android.
pub fn write_text(app: &tauri::AppHandle, destination: &str, text: &str) -> Result<(), ()> {
    #[cfg(target_os = "android")]
    if destination.starts_with("content://") {
        use std::io::Write;
        use tauri_plugin_fs::{FsExt, OpenOptions};
        let url = url::Url::parse(destination).map_err(drop)?;
        let mut opts = OpenOptions::new();
        opts.read(false).write(true).truncate(true).create(true);
        let mut file = app.fs().open(url, opts).map_err(drop)?;
        return file.write_all(text.as_bytes()).map_err(drop);
    }
    let _ = app;
    std::fs::write(destination, text).map_err(drop)
}
