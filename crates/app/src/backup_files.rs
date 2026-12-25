//! Where a backup file goes: the Downloads folder, so nobody has to choose a place.
//! The work is in [`self_manager_core::backup`].

use std::path::PathBuf;

use self_manager_core::backup::BackupSummary;
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::service::CoreService;
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct Saved {
    warning: &'static str,
    file_name: String,
}

fn cannot_write() -> AppError {
    AppError::io("Không lưu được file dự phòng vào thư mục Downloads", "backup_write_failed")
}

pub async fn export(app: &AppHandle, svc: &CoreService, password: &str) -> AppResult<Saved> {
    // The time keeps an earlier backup of the same day.
    let file_name = format!("SelfManager-{}.smbackup", chrono::Local::now().format("%Y-%m-%d-%H%M%S"));
    let dir = match crate::test_data_dir() {
        Some(dir) => dir.join("Downloads"),
        #[cfg(target_os = "android")]
        None => app.path().app_cache_dir().map_err(|_| cannot_write())?,
        #[cfg(not(target_os = "android"))]
        None => app.path().download_dir().map_err(|_| cannot_write())?,
    };
    std::fs::create_dir_all(&dir).map_err(|_| cannot_write())?;
    let path = dir.join(&file_name);
    let has_code = svc.backup_export(password, &path.to_string_lossy()).await?;
    #[cfg(target_os = "android")]
    {
        let moved = crate::phone::android::save_to_downloads(app, &path, &file_name).await;
        let _ = std::fs::remove_file(&path);
        moved.map_err(|_| cannot_write())?;
    }
    Ok(Saved { warning: if has_code { "none" } else { "no_recovery_code" }, file_name })
}

/// The picked file as a path the core can read. Android gives a `content://` address instead of a
/// path, so there the file is copied into the cache and the copy is removed on drop.
struct Picked {
    path: PathBuf,
    is_copy: bool,
}

impl Drop for Picked {
    fn drop(&mut self) {
        if self.is_copy {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn picked(app: &AppHandle, source: &str) -> AppResult<Picked> {
    #[cfg(target_os = "android")]
    if source.starts_with("content://") {
        use tauri_plugin_fs::{FsExt, OpenOptions};
        let cannot_read = || AppError::io("Không đọc được file này", "backup_read_failed");
        let url = url::Url::parse(source).map_err(|_| cannot_read())?;
        let mut options = OpenOptions::new();
        options.read(true);
        let mut from = app.fs().open(url, options).map_err(|_| cannot_read())?;
        let dir = app.path().app_cache_dir().map_err(|_| cannot_read())?;
        std::fs::create_dir_all(&dir).map_err(|_| cannot_read())?;
        let copy = Picked { path: dir.join("picked.smbackup"), is_copy: true };
        let mut to = std::fs::File::create(&copy.path).map_err(|_| cannot_read())?;
        std::io::copy(&mut from, &mut to).map_err(|_| cannot_read())?;
        return Ok(copy);
    }
    let _ = app;
    Ok(Picked { path: source.into(), is_copy: false })
}

pub async fn inspect(app: &AppHandle, svc: &CoreService, source: &str, password: &str) -> AppResult<BackupSummary> {
    let file = picked(app, source)?;
    svc.backup_inspect(&file.path.to_string_lossy(), password).await
}

pub async fn restore(
    app: &AppHandle,
    svc: &CoreService,
    source: &str,
    password: &str,
    recovery_code: Option<&str>,
) -> AppResult<BackupSummary> {
    let file = picked(app, source)?;
    svc.backup_restore(&file.path.to_string_lossy(), password, recovery_code).await
}
