use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BackgroundStatus {
    pub available: bool,
    pub enabled: bool,
    pub notifications_blocked: bool,
}

#[cfg(windows)]
pub mod windows {
    use std::path::Path;

    use self_manager_core::db::{get_meta, set_meta};
    use self_manager_core::error::{AppError, AppResult};
    use self_manager_core::service::CoreService;
    use tokio::sync::Mutex;
    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD};

    use super::BackgroundStatus;

    const META_ENABLED: &str = "run_in_background";
    const META_NOTICE_SHOWN: &str = "background_notice_shown";
    const META_LAST_VERSION: &str = "last_run_version";
    /// Marks a start made by Windows at sign-in. The name is older than what it does now: installed
    /// copies have it in their Run value.
    const HIDDEN_ARG: &str = "--hidden";
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// The product name: Tauri's uninstaller deletes the Run value of that name.
    const RUN_VALUE: &str = "Self Manager";

    static SYNCING: Mutex<()> = Mutex::const_new(());

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MainWindow {
        Maximized,
        Normal,
        Tray,
    }

    pub fn started_by_windows(mut args: impl Iterator<Item = String>) -> bool {
        args.any(|a| a == HIDDEN_ARG)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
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

    /// Windows drops such notifications without telling the app. A missing value means allowed.
    fn notifications_blocked(app_id: &str) -> bool {
        const ALL_APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
        const ONE_APP: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
        is_zero(ALL_APPS, "ToastEnabled") || is_zero(&format!(r"{ONE_APP}\{app_id}"), "Enabled")
    }

    fn is_zero(key: &str, name: &str) -> bool {
        let (key, name) = (wide(key), wide(name));
        let (mut value, mut size) = (0u32, std::mem::size_of::<u32>() as u32);
        // SAFETY: the names end in zero, and `size` is the size of `value`; all outlive the call.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut value).cast(),
                &mut size,
            )
        };
        code == 0 && value == 0
    }

    pub async fn enabled(svc: &CoreService) -> AppResult<bool> {
        let mut tx = svc.pool.begin().await?;
        Ok(get_meta(&mut tx, META_ENABLED).await?.as_deref() != Some("off"))
    }

    async fn swap_meta(svc: &CoreService, key: &str, value: &str) -> AppResult<Option<String>> {
        let mut tx = svc.pool.begin().await?;
        let old = get_meta(&mut tx, key).await?;
        set_meta(&mut tx, key, value).await?;
        tx.commit().await?;
        Ok(old)
    }

    pub async fn status(svc: &CoreService, app_id: &str) -> AppResult<BackgroundStatus> {
        Ok(BackgroundStatus {
            available: true,
            enabled: enabled(svc).await?,
            notifications_blocked: notifications_blocked(app_id),
        })
    }

    /// A pinned note must be on the screen after a restart even when the switch is off.
    pub async fn wants_autostart(svc: &CoreService) -> AppResult<bool> {
        Ok(enabled(svc).await? || crate::note_windows::any_on_top(svc).await?)
    }

    pub async fn sync_autostart(svc: &CoreService) -> AppResult<()> {
        let _guard = SYNCING.lock().await;
        set_autostart(wants_autostart(svc).await?)
    }

    /// For callers that must go on when it fails; the next start tries again.
    pub async fn try_sync_autostart(svc: &CoreService) {
        if let Err(e) = sync_autostart(svc).await {
            eprintln!("autostart: {}", e.message);
        }
    }

    pub async fn set(svc: &CoreService, on: bool) -> AppResult<()> {
        let word = |on| if on { "on" } else { "off" };
        let was = enabled(svc).await?;
        swap_meta(svc, META_ENABLED, word(on)).await?;
        if let Err(e) = sync_autostart(svc).await {
            swap_meta(svc, META_ENABLED, word(was)).await?;
            return Err(e);
        }
        Ok(())
    }

    /// How the main window opens. With the switch off, Windows starts the app only for its pinned
    /// notes, so the window stays away. The first start of another version shows it even then: the
    /// updater reopens the app with the arguments it had, `--hidden` included.
    pub async fn on_start(svc: &CoreService, version: &str, by_windows: bool) -> AppResult<MainWindow> {
        try_sync_autostart(svc).await;
        let last = swap_meta(svc, META_LAST_VERSION, version).await?;
        Ok(if !by_windows {
            MainWindow::Normal
        } else if enabled(svc).await? {
            MainWindow::Maximized
        } else if last.as_deref() == Some(version) {
            MainWindow::Tray
        } else {
            MainWindow::Normal
        })
    }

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
        fn windows_starts_the_quoted_program_with_its_mark() {
            let command = run_command(Path::new(r"C:\Users\Lan Anh\AppData\Local\Self Manager\self_manager_app.exe"));
            assert_eq!(command, r#""C:\Users\Lan Anh\AppData\Local\Self Manager\self_manager_app.exe" --hidden"#);
            assert!(started_by_windows(["app.exe".to_string(), "--hidden".to_string()].into_iter()));
            assert!(!started_by_windows(["app.exe".to_string()].into_iter()));
        }

        #[tokio::test]
        async fn a_start_with_windows_opens_maximized_unless_the_switch_is_off() {
            let (plat, _clock, alarm, ..) = Platform::fake_windows();
            let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
            assert_eq!(on_start(&svc, "0.5.0", false).await.unwrap(), MainWindow::Normal);
            assert_eq!(on_start(&svc, "0.5.0", true).await.unwrap(), MainWindow::Maximized);
            assert_eq!(on_start(&svc, "0.5.1", true).await.unwrap(), MainWindow::Maximized);

            set(&svc, false).await.unwrap();
            assert_eq!(on_start(&svc, "0.5.1", true).await.unwrap(), MainWindow::Tray);
            assert_eq!(on_start(&svc, "0.5.2", true).await.unwrap(), MainWindow::Normal);
            assert_eq!(on_start(&svc, "0.5.2", true).await.unwrap(), MainWindow::Tray);
        }

        #[tokio::test]
        async fn the_tray_notice_shows_once() {
            let (plat, _clock, alarm, ..) = Platform::fake_windows();
            let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
            explain_once(&svc).await.unwrap();
            explain_once(&svc).await.unwrap();
            assert_eq!(alarm.notices.lock().unwrap().len(), 1);
        }

        #[tokio::test]
        async fn it_is_on_until_the_owner_turns_it_off() {
            let (plat, ..) = Platform::fake_windows();
            let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
            assert!(enabled(&svc).await.unwrap());
            set(&svc, false).await.unwrap();
            assert!(!enabled(&svc).await.unwrap());
            set(&svc, true).await.unwrap();
            assert!(enabled(&svc).await.unwrap());
        }
    }
}
