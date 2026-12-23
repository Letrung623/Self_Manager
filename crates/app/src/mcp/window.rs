//! The app window as the MCP server's [`Ui`]: it shows each AI change and opens the dialogs an
//! AI may ask for.

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use self_manager_core::error::{AppError, AppResult};

use super::tools::{Effect, Tool};
use super::{Dialog, Ui};

/// Event the page listens to; it carries `{ dialog, client }` and nothing the AI chose.
pub const DIALOG_EVENT: &str = "ai_dialog_request";

/// Event for each AI change; it carries one [`Activity`].
pub const ACTIVITY_EVENT: &str = "ai_activity";

/// One change an AI made: who, which tool and whether it worked. No arguments or data.
#[derive(Debug, Clone, Serialize)]
pub struct Activity {
    pub client: String,
    pub tool: &'static str,
    pub ok: bool,
}

pub struct WindowUi {
    app: AppHandle,
}

impl WindowUi {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

/// Reads stay quiet; writes, deletes and dialog requests are shown.
pub fn is_shown(tool: &Tool) -> bool {
    tool.effect != Effect::Read
}

impl Ui for WindowUi {
    fn tool_called(&self, client: &str, tool: &'static Tool, ok: bool) {
        if !is_shown(tool) {
            return;
        }
        let _ = self.app.emit(ACTIVITY_EVENT, Activity { client: client.to_string(), tool: tool.name, ok });
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::tools::find;

    #[test]
    fn only_changes_are_shown() {
        assert!(!is_shown(find("list_tasks").unwrap()));
        assert!(!is_shown(find("get_week").unwrap()));
        assert!(is_shown(find("add_task").unwrap()));
        assert!(is_shown(find("delete_goal").unwrap()));
        assert!(is_shown(find("ask_user_to_save_backup").unwrap()));
    }
}
