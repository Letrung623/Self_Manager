//! What the Settings page shows and changes about MCP. Only the page reaches these, through
//! Tauri commands; no MCP tool does, so an AI cannot turn MCP on or off, rotate the key or
//! change another app's configuration.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use self_manager_core::db;
use self_manager_core::error::{AppError, AppResult};

use super::connect::{AiApp, Connector, Places, SystemClaude, APPS};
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

/// Told to the page when an app was connected by itself; carries `{ label, restart }`.
pub const LINKED_EVENT: &str = "ai_app_linked";
/// Long enough for the page to be listening after a start.
const FIRST_SCAN: Duration = Duration::from_secs(8);
const SCAN_EVERY: Duration = Duration::from_secs(300);

/// `app_meta` key: `1` was connected before, `0` the user disconnected it. Missing: never seen.
fn link_key(target: AiApp) -> String {
    format!("mcp_link:{}", serde_json::to_value(target).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default())
}

async fn link_state(app: &AppHandle, target: AiApp) -> AppResult<Option<String>> {
    let svc = app.state::<crate::commands::AppCoreState>().svc.clone();
    let mut tx = svc.pool.begin().await?;
    let value = db::get_meta(&mut tx, &link_key(target)).await?;
    tx.commit().await?;
    Ok(value)
}

async fn set_link_state(app: &AppHandle, target: AiApp, linked: bool) -> AppResult<()> {
    let svc = app.state::<crate::commands::AppCoreState>().svc.clone();
    let mut tx = svc.pool.begin().await?;
    db::set_meta(&mut tx, &link_key(target), if linked { "1" } else { "0" }).await?;
    tx.commit().await?;
    Ok(())
}

/// Looks for AI apps on this computer for as long as the app runs and connects new ones.
pub async fn keep_connecting(app: AppHandle) {
    // A dev build would point the real AI apps at its own bridge in `target`.
    if cfg!(debug_assertions) && crate::test_data_dir().is_none() {
        return;
    }
    // An app that failed is not tried again until the next start.
    let mut failed: Vec<AiApp> = Vec::new();
    tokio::time::sleep(FIRST_SCAN).await;
    loop {
        if let Err(e) = connect_new(&app, &mut failed).await {
            eprintln!("MCP: {}", e.message);
        }
        tokio::time::sleep(SCAN_EVERY).await;
    }
}

async fn connect_new(app: &AppHandle, failed: &mut Vec<AiApp>) -> AppResult<()> {
    if !host(app)?.enabled().await? {
        return Ok(());
    }
    let mut skip = failed.clone();
    let mut known = Vec::new();
    for target in APPS {
        match link_state(app, target).await?.as_deref() {
            Some("0") => skip.push(target),
            Some(_) => known.push(target),
            None => {}
        }
    }
    let c = connector(app)?;
    let labelled = tauri::async_runtime::spawn_blocking(move || c.connect_new(&skip))
        .await
        .map_err(|e| AppError::io(format!("Không quét được app AI: {e}"), "connect_failed"))?;
    for (target, result) in labelled {
        match result {
            Ok(changed) => {
                set_link_state(app, target, true).await?;
                // Put back after the AI app rewrote its own settings: nothing new to tell.
                if !known.contains(&target) {
                    let _ = app.emit(LINKED_EVENT, json!({ "label": target.label(), "restart": changed.restart }));
                }
            }
            Err(e) => {
                eprintln!("MCP: {}: {}", target.label(), e.message);
                failed.push(target);
            }
        }
    }
    Ok(())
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
    set_link_state(app, target, on).await?;
    Ok(json!({ "changed": changed, "status": status(app).await? }))
}
