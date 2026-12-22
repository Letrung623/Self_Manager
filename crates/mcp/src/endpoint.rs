//! `mcp-endpoint.json`: where the running app listens and the token it expects.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const FILE_NAME: &str = "mcp-endpoint.json";

/// The app's data folder name under `%APPDATA%` (its Tauri identifier).
pub const APP_IDENTIFIER: &str = "app.selfmanager.desktop";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    /// [`crate::wire::WIRE_VERSION`] of the app that wrote the file.
    pub version: u32,
    /// Full pipe path, `\\.\pipe\self-manager-mcp-<hex>`.
    pub pipe: String,
    pub token: String,
    /// Process id of the app, to tell a file left by a crash from a live one.
    pub pid: u32,
}

pub fn pipe_path(suffix: &str) -> String {
    format!(r"\\.\pipe\self-manager-mcp-{suffix}")
}

pub fn file_in(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// `SELF_MANAGER_TEST_DIR` if set (the test copy of the app), else `%APPDATA%\app.selfmanager.desktop`.
pub fn default_data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("SELF_MANAGER_TEST_DIR") {
        return Some(dir.into());
    }
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(APP_IDENTIFIER))
}

pub fn read(data_dir: &Path) -> std::io::Result<Endpoint> {
    let raw = std::fs::read(file_in(data_dir))?;
    serde_json::from_slice(&raw).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}
