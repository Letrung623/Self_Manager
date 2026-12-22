//! What the Settings page shows and changes about MCP. Only the page reaches these, through
//! Tauri commands; no MCP tool does, so an AI cannot turn MCP on or off, rotate the key or
//! change another app's configuration.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use self_manager_core::error::{AppError, AppResult};

use super::connect::{AiApp, Connector, Places, SystemClaude};
use super::host::McpHost;
use super::window::WindowUi;

pub const BRIDGE_EXE: &str = "self-manager-mcp.exe";

fn host(app: &AppHandle) -> AppResult<Arc<McpHost>> {
    app.try_state::<Arc<McpHost>>()
        .map(|s| s.inner().clone())
        .ok_or_else(|| AppError::unsupported("MCP chưa sẵn sàng", "mcp_not_ready"))
}

/// The installed bridge: next to the app in an install, next to the debug exe in a dev build.
fn bridge(app: &AppHandle) -> PathBuf {
    let beside_exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(BRIDGE_EXE)));
    let in_resources = app.path().resource_dir().ok().map(|d| d.join(BRIDGE_EXE));
    [in_resources, beside_exe.clone()]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
        .or(beside_exe)
        .unwrap_or_else(|| PathBuf::from(BRIDGE_EXE))
}

fn connector(app: &AppHandle) -> AppResult<Connector> {
    // A test instance edits a pretend user's settings, never the real ones.
    let places = match crate::test_data_dir() {
        Some(dir) => Places::under(&dir),
        None => Places::of_user().ok_or_else(|| AppError::unsupported("Không tìm thấy thư mục người dùng", "no_home"))?,
    };
    let claude = Box::new(SystemClaude::new(&places.home));
    Ok(Connector { places, bridge: bridge(app), claude })
}

pub async fn status(app: &AppHandle) -> AppResult<Value> {
    let host = host(app)?;
    let activity = app.try_state::<Arc<WindowUi>>().map(|u| u.activity()).unwrap_or_default();
    let apps = connector(app)?.status();
    Ok(json!({
        "available": true,
        "enabled": host.enabled().await?,
        "running": host.is_running().await,
        "apps": apps,
        "activity": activity,
    }))
}

pub async fn set_enabled(app: &AppHandle, on: bool) -> AppResult<Value> {
    host(app)?.set_enabled(on).await?;
    status(app).await
}

/// Cuts off every connected AI app; each must connect again, which its bridge does by itself.
pub async fn new_key(app: &AppHandle) -> AppResult<Value> {
    let host = host(app)?;
    if host.is_running().await {
        host.start().await?;
    }
    status(app).await
}

pub async fn connect(app: &AppHandle, target: AiApp, on: bool) -> AppResult<Value> {
    let c = connector(app)?;
    let changed = tauri::async_runtime::spawn_blocking(move || if on { c.connect(target) } else { c.disconnect(target) })
        .await
        .map_err(|e| AppError::io(format!("Không đổi được kết nối: {e}"), "connect_failed"))??;
    Ok(json!({ "changed": changed, "status": status(app).await? }))
}
