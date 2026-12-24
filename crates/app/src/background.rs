//! Keeps the Windows app running so it can remind: closing the window hides it to the tray, and
//! the app starts with Windows. One switch turns both off. Android needs neither, its system rings.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BackgroundStatus {
    pub available: bool,
    pub enabled: bool,
}

#[cfg(windows)]
pub mod windows {
    use std::path::Path;

    use self_manager_core::db::{get_meta, set_meta};
    use self_manager_core::error::{AppError, AppResult};
    use self_manager_core::service::CoreService;
    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    use super::BackgroundStatus;

    const META_ENABLED: &str = "run_in_background";
    const META_NOTICE_SHOWN: &str = "background_notice_shown";
    const META_LAST_VERSION: &str = "last_run_version";
    const HIDDEN_ARG: &str = "--hidden";
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// The product name: Tauri's uninstaller deletes the Run value of that name.
    const RUN_VALUE: &str = "Self Manager";

    pub fn asks_hidden(mut args: impl Iterator<Item = String>) -> bool {
        args.any(|a| a == HIDDEN_ARG)
    }

    fn run_command(exe: &Path) -> String {
        format!("\"{}\" {HIDDEN_ARG}", exe.display())
    }

    /// Makes Windows start the app at sign-in, or not. Never from a debug build or a test, which
    /// must leave this computer's own installation alone.
    fn set_autostart(on: bool) -> AppResult<()> {
        if cfg!(any(debug_assertions, test)) {
            return Ok(());
        }
        let failed = |code: String| {
            AppError::io(format!("Không đổi được mục tự mở cùng Windows: {code}"), "autostart_failed")
        };
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
        // SAFETY: every pointer is to a zero-ended buffer that outlives the call, and the size
        // passed is the size of `command` in bytes.
        let code = if on {
            let command = wide(&run_command(&std::env::current_exe().map_err(|e| failed(e.to_string()))?));
            let bytes = std::mem::size_of_val(command.as_slice()) as u32;
            unsafe {
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), bytes)
            }
        } else {
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) } {
                ERROR_FILE_NOT_FOUND => 0,
                code => code,
            }
        };
        if code == 0 { Ok(()) } else { Err(failed(code.to_string())) }
    }

    pub async fn enabled(svc: &CoreService) -> AppResult<bool> {
        let mut tx = svc.pool.begin().await?;
        Ok(get_meta(&mut tx, META_ENABLED).await?.as_deref() != Some("off"))
    }

    /// Stores `value` and returns what was there.
    async fn swap_meta(svc: &CoreService, key: &str, value: &str) -> AppResult<Option<String>> {
        let mut tx = svc.pool.begin().await?;
        let old = get_meta(&mut tx, key).await?;
        set_meta(&mut tx, key, value).await?;
        tx.commit().await?;
        Ok(old)
    }

    pub async fn status(svc: &CoreService) -> AppResult<BackgroundStatus> {
        Ok(BackgroundStatus { available: true, enabled: enabled(svc).await? })
    }

    pub async fn set(svc: &CoreService, on: bool) -> AppResult<BackgroundStatus> {
        set_autostart(on)?;
        swap_meta(svc, META_ENABLED, if on { "on" } else { "off" }).await?;
        status(svc).await
    }

    /// Whether this start stays in the tray. The first start of another version shows the window:
    /// the updater reopens the app with the arguments it had, `--hidden` included.
    pub async fn on_start(svc: &CoreService, version: &str, asked_hidden: bool) -> AppResult<bool> {
        if let Err(e) = set_autostart(enabled(svc).await?) {
            eprintln!("autostart: {}", e.message);
        }
        let last = swap_meta(svc, META_LAST_VERSION, version).await?;
        Ok(asked_hidden && last.as_deref() == Some(version))
    }

    /// Says once why the app is still there after its window was closed.
    pub async fn explain_once(svc: &CoreService) -> AppResult<()> {
        if swap_meta(svc, META_NOTICE_SHOWN, "1").await?.is_none() {
            svc.plat.alarm.notify("Self Manager vẫn chạy ở khay", "Để nhắc lịch cho bạn. Tắt trong Cài đặt nếu không cần.");
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use std::sync::Arc;

        use self_manager_core::platform::Platform;

        use super::*;

        #[test]
        fn windows_starts_the_quoted_program_hidden() {
            let command = run_command(Path::new(r"C:\Users\Lan Anh\AppData\Local\Self Manager\self_manager_app.exe"));
            assert_eq!(command, r#""C:\Users\Lan Anh\AppData\Local\Self Manager\self_manager_app.exe" --hidden"#);
            assert!(asks_hidden(["app.exe".to_string(), "--hidden".to_string()].into_iter()));
            assert!(!asks_hidden(["app.exe".to_string()].into_iter()));
        }

        #[tokio::test]
        async fn the_window_shows_after_an_update_and_the_notice_shows_once() {
            let (plat, _clock, alarm, ..) = Platform::fake_windows();
            let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
            assert!(!on_start(&svc, "0.5.0", false).await.unwrap());
            assert!(on_start(&svc, "0.5.0", true).await.unwrap());
            assert!(!on_start(&svc, "0.5.1", true).await.unwrap());
            assert!(on_start(&svc, "0.5.1", true).await.unwrap());

            explain_once(&svc).await.unwrap();
            explain_once(&svc).await.unwrap();
            assert_eq!(alarm.notices.lock().unwrap().len(), 1);
        }

        #[tokio::test]
        async fn it_is_on_until_the_owner_turns_it_off() {
            let (plat, ..) = Platform::fake_windows();
            let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
            assert!(status(&svc).await.unwrap().enabled);
            assert!(!set(&svc, false).await.unwrap().enabled);
            assert!(!enabled(&svc).await.unwrap());
            assert!(set(&svc, true).await.unwrap().enabled);
        }
    }
}
