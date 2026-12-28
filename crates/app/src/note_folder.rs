use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use self_manager_core::notes::folder::NoteFolder;
use self_manager_core::service::CoreService;
use tauri::{AppHandle, Listener};
use tokio::sync::Notify;
use windows_sys::Win32::UI::Shell::{
    SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW,
};

const LOOK_EVERY: Duration = Duration::from_secs(2);
const GATHER_EDITS: Duration = Duration::from_millis(300);

fn to_recycle_bin(path: &Path) -> io::Result<()> {
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut job = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    let code = unsafe { SHFileOperationW(&mut job) };
    if code != 0 || job.fAnyOperationsAborted != 0 {
        return Err(io::Error::other(format!("SHFileOperationW {code}")));
    }
    Ok(())
}

pub fn start(app: &AppHandle, svc: Arc<CoreService>) -> Arc<NoteFolder> {
    let folder = Arc::new(NoteFolder::new(svc, to_recycle_bin));
    let edited = Arc::new(Notify::new());
    let on_edit = edited.clone();
    app.listen_any("data_changed", move |event| {
        if event.payload().contains("\"notes\"") {
            on_edit.notify_one();
        }
    });
    let keeper = folder.clone();
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(async move {
            let mut notes_changed = true;
            loop {
                if let Err(e) = keeper.run(notes_changed).await {
                    eprintln!("note folder: {}", e.message);
                }
                notes_changed = tokio::time::timeout(LOOK_EVERY, edited.notified()).await.is_ok();
                if notes_changed {
                    tokio::time::sleep(GATHER_EDITS).await;
                }
            }
        })
    });
    folder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_binned_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        assert!(to_recycle_bin(&dir.path().join("không có.md")).is_err());
    }
}
