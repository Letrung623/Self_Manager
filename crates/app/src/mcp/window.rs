//! The app window as the MCP server's [`Ui`].

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use self_manager_core::error::{AppError, AppResult};

use super::tools::Tool;
use super::{Dialog, Ui};

/// Event the page listens to; it carries `{ dialog, client }` and nothing the AI chose.
pub const DIALOG_EVENT: &str = "ai_dialog_request";

pub struct WindowUi {
    app: AppHandle,
}

impl WindowUi {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Ui for WindowUi {
    fn tool_called(&self, _client: &str, _tool: &'static Tool, _ok: bool) {}

    fn open_dialog(&self, client: &str, dialog: Dialog) -> AppResult<()> {
        let window = self
            .app
            .get_webview_window("main")
            .ok_or_else(|| AppError::unsupported("Cửa sổ Self Manager chưa sẵn sàng", "no_window"))?;
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        window
            .emit(DIALOG_EVENT, json!({ "dialog": dialog, "client": client }))
            .map_err(|e| AppError::io(format!("Không mở được hộp thoại: {e}"), "dialog_failed"))
    }
}
