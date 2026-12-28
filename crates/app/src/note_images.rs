use self_manager_core::error::{AppError, AppResult};
use self_manager_core::service::CoreService;
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct Saved {
    file_name: String,
    place: &'static str,
}

fn cannot_save() -> AppError {
    AppError::io("Không lưu được ảnh", "note_image_save_failed")
}

pub async fn save(app: &AppHandle, svc: &CoreService, id: &str) -> AppResult<Saved> {
    let image = svc.note_image_file(id).await?;
    let time = chrono::Local::now().format("%Y-%m-%d-%H%M%S%3f");
    let file_name = format!("SelfManager-{time}.{}", image.extension);
    let dir = match crate::test_data_dir() {
        Some(dir) => dir.join("Downloads"),
        #[cfg(target_os = "android")]
        None => app.path().app_cache_dir().map_err(|_| cannot_save())?,
        #[cfg(not(target_os = "android"))]
        None => app.path().download_dir().map_err(|_| cannot_save())?,
    };
    std::fs::create_dir_all(&dir).map_err(|_| cannot_save())?;
    let path = dir.join(&file_name);
    std::fs::write(&path, &image.bytes).map_err(|_| cannot_save())?;
    #[cfg(target_os = "android")]
    {
        let moved = crate::phone::android::save_to_pictures(app, &path, &file_name, image.mime).await;
        let _ = std::fs::remove_file(&path);
        moved.map_err(|_| cannot_save())?;
    }
    let place = if cfg!(target_os = "android") { "Thư viện ảnh" } else { "thư mục Downloads" };
    Ok(Saved { file_name, place })
}

#[cfg(target_os = "android")]
pub async fn copy(app: &AppHandle, svc: &CoreService, id: &str) -> AppResult<()> {
    let cannot_copy = || AppError::io("Không copy được ảnh", "note_image_copy_failed");
    let image = svc.note_image_file(id).await?;
    let dir = app.path().app_cache_dir().map_err(|_| cannot_copy())?.join("copied");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|_| cannot_copy())?;
    let path = dir.join(format!("{id}.{}", image.extension));
    std::fs::write(&path, &image.bytes).map_err(|_| cannot_copy())?;
    crate::phone::android::copy_image(app, &path).await.map_err(|_| cannot_copy())
}

#[cfg(not(target_os = "android"))]
pub async fn copy(_app: &AppHandle, _svc: &CoreService, _id: &str) -> AppResult<()> {
    Err(AppError::unsupported("Không copy được ảnh", "note_image_copy_failed"))
}

#[cfg(target_os = "android")]
pub async fn pasted(app: &AppHandle) -> AppResult<Option<String>> {
    use base64::prelude::{Engine, BASE64_STANDARD};
    let cannot_read = || AppError::io("Không đọc được ảnh vừa copy", "note_image_paste_failed");
    let dir = app.path().app_cache_dir().map_err(|_| cannot_read())?;
    std::fs::create_dir_all(&dir).map_err(|_| cannot_read())?;
    let path = dir.join("pasted-image");
    let found = crate::phone::android::clipboard_image(app, &path).await;
    let bytes = std::fs::read(&path);
    let _ = std::fs::remove_file(&path);
    if !found.map_err(|_| cannot_read())? {
        return Ok(None);
    }
    Ok(Some(BASE64_STANDARD.encode(bytes.map_err(|_| cannot_read())?)))
}

#[cfg(not(target_os = "android"))]
pub async fn pasted(_app: &AppHandle) -> AppResult<Option<String>> {
    Ok(None)
}
