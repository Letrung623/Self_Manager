use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use self_manager_core::db;
use self_manager_core::error::{AppError, AppResult};

use super::connect::{AiApp, Connector, Places, SystemClaude};

pub const BRIDGE_EXE: &str = "self-manager-mcp.exe";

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
    let places = match crate::test_data_dir() {
        Some(dir) => Places::under(&dir),
        None => Places::of_user().ok_or_else(|| AppError::unsupported("Không tìm thấy thư mục người dùng", "no_home"))?,
    };
    let claude = Box::new(SystemClaude::new(&places.home));
    Ok(Connector { places, bridge: bridge(app), claude })
}

pub const LINKED_EVENT: &str = "ai_app_linked";
const FIRST_SCAN: Duration = Duration::from_secs(8);
const SCAN_EVERY: Duration = Duration::from_secs(300);

fn link_key(target: AiApp) -> String {
    format!("mcp_link:{}", serde_json::to_value(target).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default())
}

async fn was_linked(app: &AppHandle, target: AiApp) -> AppResult<bool> {
    let svc = app.state::<crate::commands::AppCoreState>().svc.clone();
    let mut tx = svc.pool.begin().await?;
    let value = db::get_meta(&mut tx, &link_key(target)).await?;
    tx.commit().await?;
    Ok(value.as_deref() == Some("1"))
}

async fn remember_link(app: &AppHandle, target: AiApp) -> AppResult<()> {
    let svc = app.state::<crate::commands::AppCoreState>().svc.clone();
    let mut tx = svc.pool.begin().await?;
    db::set_meta(&mut tx, &link_key(target), "1").await?;
    tx.commit().await?;
    Ok(())
}

pub async fn keep_connecting(app: AppHandle) {
    // A dev build would point the real AI apps at its own bridge in `target`.
    if cfg!(debug_assertions) && crate::test_data_dir().is_none() {
        return;
    }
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
    let c = connector(app)?;
    let skip = failed.clone();
    let results = tauri::async_runtime::spawn_blocking(move || c.connect_new(&skip))
        .await
        .map_err(|e| AppError::io(format!("Không quét được app AI: {e}"), "connect_failed"))?;
    let mut linked = Vec::new();
    let mut restart = Vec::new();
    for (target, result) in results {
        match result {
            Ok(changed) => {
                // Put back after the AI app rewrote its own settings: nothing new to tell.
                if !was_linked(app, target).await? {
                    remember_link(app, target).await?;
                    linked.push(target.label());
                    if changed.restart {
                        restart.push(target.label());
                    }
                }
            }
            Err(e) => {
                eprintln!("MCP: {}: {}", target.label(), e.message);
                failed.push(target);
            }
        }
    }
    if !linked.is_empty() {
        let _ = app.emit(LINKED_EVENT, json!({ "linked": linked, "restart": restart }));
    }
    Ok(())
}
