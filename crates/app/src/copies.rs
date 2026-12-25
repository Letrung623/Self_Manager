//! Where the automatic copies live, and when they are made. The work is in
//! [`self_manager_core::copies`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use self_manager_core::copies::{self, DataCopy};
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::service::CoreService;
use tauri::{AppHandle, Manager};

use crate::commands::AppCoreState;

const SAVE_EVERY: Duration = Duration::from_secs(60 * 60);

/// `~/.self-manager/data`: outside every folder the uninstaller can delete. Android has no such
/// place, so there the copy made before an upgrade stays in the app's own storage.
fn dir(app: &AppHandle) -> AppResult<PathBuf> {
    let base = match crate::test_data_dir() {
        Some(dir) => Ok(dir),
        #[cfg(windows)]
        None => app.path().home_dir(),
        #[cfg(not(windows))]
        None => app.path().app_data_dir(),
    };
    base.map(|b| b.join(".self-manager").join("data"))
        .map_err(|e| AppError::io(format!("Không tìm thấy thư mục lưu bản sao: {e}"), "no_copies_dir"))
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Returns whether a restore just replaced the data.
pub async fn before_open(app: &AppHandle, db_path: &Path) -> AppResult<bool> {
    let dir = dir(app)?;
    #[cfg(windows)]
    if crate::test_data_dir().is_none() {
        if let Ok(local) = app.path().local_data_dir() {
            copies::adopt(&local.join("Self Manager Backups"), &dir);
        }
    }
    let restored = copies::finish_restore(db_path);
    copies::save_before_upgrade(db_path, &dir, &today()).await?;
    Ok(restored)
}

pub async fn save_now(app: &AppHandle, svc: &CoreService) -> AppResult<()> {
    copies::save(&svc.pool, &dir(app)?, &today()).await?;
    Ok(())
}

pub async fn keep_copying(app: AppHandle, svc: Arc<CoreService>) {
    let db_path = app.state::<AppCoreState>().db_path.clone();
    let _ = copies::remove_old_format(&svc.pool, &db_path).await;
    while cfg!(windows) {
        if let Err(e) = save_now(&app, &svc).await {
            eprintln!("data copy: {}", e.message);
        }
        tokio::time::sleep(SAVE_EVERY).await;
    }
}

pub async fn offer(app: &AppHandle, svc: &CoreService) -> AppResult<Option<DataCopy>> {
    if !cfg!(windows) {
        return Ok(None);
    }
    copies::offer(&svc.pool, &dir(app)?).await
}

pub async fn restore(app: &AppHandle, svc: &CoreService, db_path: &Path, name: &str) -> AppResult<()> {
    if !cfg!(windows) {
        return Err(AppError::unsupported("Máy này không có bản sao tự động", "copies_unsupported"));
    }
    copies::stage_restore(svc, &dir(app)?, db_path, name).await?;
    crate::before_exit(app);
    svc.pool.close().await;
    app.restart()
}
