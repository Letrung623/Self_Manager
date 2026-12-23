//! Self-update of the Windows app from this repository's GitHub Releases.
//!
//! An update is installed only if it is signed with the owner's update key, whose public half is
//! built into the app, and the signature names the version offered. GitHub itself is not trusted.
//! The installer runs with `/UPDATE`, which never uninstalls the old version or touches its data.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use self_manager_core::db::{self, get_meta, set_meta};
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::pomodoro::TimerStatus;
use self_manager_core::service::CoreService;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

use super::{UpdateStatus, CHECK_EVERY_MS, META_ENABLED};

/// Told to the page when an update is downloaded; carries `{ version }`.
pub const READY_EVENT: &str = "update_ready";
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(60 * 60);
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(600);

struct Ready {
    update: Update,
    installer: PathBuf,
}

/// Holding the lock is what keeps two checks, or a check and an install, apart.
#[derive(Default)]
pub struct Updates(Mutex<()>, std::sync::Mutex<Option<Ready>>);

impl Updates {
    fn ready_version(&self) -> Option<String> {
        self.1.lock().unwrap().as_ref().map(|r| r.update.version.clone())
    }
}

/// A debug build must never put a real release over itself: it updates only from this computer.
fn supported(app: &AppHandle) -> bool {
    let from_here = || {
        app.config().plugins.0.get("updater").and_then(|u| u["endpoints"][0].as_str())
            .is_some_and(|e| e.starts_with("http://127.0.0.1:"))
    };
    !cfg!(debug_assertions) || from_here()
}

async fn enabled(svc: &CoreService) -> AppResult<bool> {
    let mut tx = svc.pool.begin().await?;
    Ok(get_meta(&mut tx, META_ENABLED).await?.as_deref() != Some("off"))
}

pub async fn status(app: &AppHandle, svc: &CoreService) -> AppResult<UpdateStatus> {
    Ok(UpdateStatus {
        available: supported(app),
        enabled: enabled(svc).await?,
        version: app.package_info().version.to_string(),
        can_check: true,
        ready_version: app.state::<Updates>().ready_version(),
    })
}

pub async fn set_enabled(app: &AppHandle, svc: &Arc<CoreService>, on: bool) -> AppResult<UpdateStatus> {
    let mut tx = svc.pool.begin().await?;
    set_meta(&mut tx, META_ENABLED, if on { "on" } else { "off" }).await?;
    tx.commit().await?;
    if on {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { check(&app).await });
    }
    status(app, svc).await
}

/// Checks at every start and once a day while the app stays open.
pub async fn keep_checking(app: AppHandle, svc: Arc<CoreService>) {
    if !supported(&app) {
        return;
    }
    loop {
        let failed = enabled(&svc).await.unwrap_or(false) && check(&app).await.is_err();
        let wait = if failed { RETRY_AFTER_FAILURE } else { Duration::from_millis(CHECK_EVERY_MS as u64) };
        tokio::time::sleep(wait).await;
    }
}

/// Looks for a newer release and downloads it, so that installing needs no waiting.
pub async fn check(app: &AppHandle) -> AppResult<()> {
    if !supported(app) {
        return Ok(());
    }
    let updates = app.state::<Updates>();
    let _one_at_a_time = updates.0.lock().await;
    let offline = |e: tauri_plugin_updater::Error| {
        eprintln!("update check: {e}");
        AppError::io("Không kiểm tra được bản mới. Bạn xem lại mạng rồi thử lại nhé.", "update_check_failed")
    };
    let on_exit = app.clone();
    let found = app
        .updater_builder()
        .timeout(DOWNLOAD_LIMIT)
        // The process ends without Tauri's own exit event.
        .on_before_exit(move || crate::before_exit(&on_exit))
        .build()
        .map_err(offline)?
        .check()
        .await
        .map_err(offline)?;

    let dir = download_dir(app)?;
    let Some(update) = found else {
        *updates.1.lock().unwrap() = None;
        remove_other_installers(&dir, None);
        return Ok(());
    };
    let installer = dir.join(format!("update-{}.exe", update.version));
    let have_it = std::fs::read(&installer).is_ok_and(|bytes| update.verify(&bytes).is_ok());
    if !have_it {
        let bytes = update.download(|_, _| {}, || {}).await.map_err(offline)?;
        let part = installer.with_extension("part");
        std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&part, bytes))
            .and_then(|()| std::fs::rename(&part, &installer))
            .map_err(|e| AppError::io(format!("Không lưu được bản cập nhật: {e}"), "update_save_failed"))?;
    }
    remove_other_installers(&dir, Some(&installer));
    let version = update.version.clone();
    *updates.1.lock().unwrap() = Some(Ready { update, installer });
    let _ = app.emit(READY_EVENT, serde_json::json!({ "version": version }));
    Ok(())
}

/// Copies the data, starts the installer and ends the app. The installer opens the new version.
pub async fn install(app: &AppHandle, svc: &CoreService) -> AppResult<()> {
    let updates = app.state::<Updates>();
    let _one_at_a_time = updates.0.lock().await;
    if svc.timer_get().await?.status == TimerStatus::Running {
        return Err(AppError::conflict(
            "Pomodoro đang chạy. Bạn đợi hết giờ hoặc tạm dừng rồi cập nhật nhé.",
            "timer_running",
        ));
    }
    let (update, installer) = match updates.1.lock().unwrap().as_ref() {
        Some(r) => (r.update.clone(), r.installer.clone()),
        None => return Err(AppError::conflict("Chưa có bản mới để cài", "no_update_ready")),
    };
    let bytes = std::fs::read(&installer)
        .map_err(|e| AppError::io(format!("Không mở được bản cập nhật đã tải: {e}"), "update_read_failed"))?;
    save_daily_copy(app, svc, true).await?;
    update.install(bytes).map_err(|e| {
        eprintln!("update install: {e}");
        AppError::io("Không cài được bản mới. Bạn thử lại sau nhé.", "update_install_failed")
    })
}

/// Beside the app's own data folder, never inside it: uninstalling can delete that one.
fn copies_dir(app: &AppHandle) -> AppResult<PathBuf> {
    if let Some(dir) = crate::test_data_dir() {
        return Ok(dir.join("backups"));
    }
    let local = app
        .path()
        .local_data_dir()
        .map_err(|e| AppError::io(format!("Không tìm thấy thư mục dữ liệu: {e}"), "no_local_data_dir"))?;
    Ok(local.join("Self Manager Backups"))
}

/// `again` replaces today's copy with a fresh one.
pub async fn save_daily_copy(app: &AppHandle, svc: &CoreService, again: bool) -> AppResult<()> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    db::daily_copy(&svc.pool, &copies_dir(app)?, &today, again).await?;
    Ok(())
}

pub async fn keep_copying(app: AppHandle, svc: Arc<CoreService>) {
    loop {
        if let Err(e) = save_daily_copy(&app, &svc, false).await {
            eprintln!("daily copy: {}", e.message);
        }
        tokio::time::sleep(Duration::from_secs(60 * 60)).await;
    }
}

fn download_dir(app: &AppHandle) -> AppResult<PathBuf> {
    if let Some(dir) = crate::test_data_dir() {
        return Ok(dir.join("updates"));
    }
    app.path()
        .app_cache_dir()
        .map(|d| d.join("updates"))
        .map_err(|e| AppError::io(format!("Không tìm thấy thư mục tạm: {e}"), "no_cache_dir"))
}

fn remove_other_installers(dir: &Path, keep: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let ours = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("update-"));
        if ours && Some(path.as_path()) != keep {
            let _ = std::fs::remove_file(path);
        }
    }
}
