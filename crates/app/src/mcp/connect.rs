//! Connects AI apps: adds a `self-manager` entry that starts the installed bridge to an AI
//! app's MCP configuration, for every app found on this computer ([`Connector::connect_new`]).
//!
//! - Claude Desktop: `claude_desktop_config.json`, key `mcpServers`, in `%APPDATA%\Claude` or,
//!   for the Microsoft Store build, `%LOCALAPPDATA%\Claude-Data\claude_*`.
//! - Cursor: `~/.cursor/mcp.json`, key `mcpServers`.
//! - Gemini CLI: `~/.gemini/settings.json`, key `mcpServers`.
//! - Antigravity: `~/.gemini/config/mcp_config.json`, key `mcpServers`.
//! - The Gemini desktop app takes remote (HTTPS) servers only, so it cannot be connected.
//! - Claude Code: its own CLI (`claude mcp add-json --scope user`), because Claude Code rewrites
//!   `~/.claude.json` while it runs and a second writer could lose its changes.
//!
//! Before any change the current file is copied to `<file>.self-manager-backup`. Only the
//! `self-manager` entry is ever added; a file that is not a JSON object is left alone.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use self_manager_core::error::{AppError, AppResult};

/// The entry name in every app's configuration.
pub const ENTRY: &str = "self-manager";
pub const BACKUP_SUFFIX: &str = ".self-manager-backup";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiApp {
    ClaudeDesktop,
    ClaudeCode,
    Cursor,
    GeminiCli,
    Antigravity,
}

pub const APPS: [AiApp; 5] =
    [AiApp::ClaudeDesktop, AiApp::ClaudeCode, AiApp::Cursor, AiApp::GeminiCli, AiApp::Antigravity];

impl AiApp {
    pub fn label(self) -> &'static str {
        match self {
            AiApp::ClaudeDesktop => "Claude Desktop",
            AiApp::ClaudeCode => "Claude Code",
            AiApp::Cursor => "Cursor",
            AiApp::GeminiCli => "Gemini CLI",
            AiApp::Antigravity => "Antigravity",
        }
    }

    /// It reads its servers only when it starts, so an open one has to be restarted.
    fn needs_restart(self) -> bool {
        matches!(self, AiApp::ClaudeDesktop | AiApp::Antigravity)
    }
}

const CLAUDE_DESKTOP_FILE: &str = "claude_desktop_config.json";

fn folders_named(parent: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(parent) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with(prefix))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    found.sort();
    found
}

/// Where the AI apps keep their settings. Tests point these at a temporary folder.
#[derive(Debug, Clone)]
pub struct Places {
    pub home: PathBuf,
    pub app_data: PathBuf,
    pub local_app_data: PathBuf,
    /// Passed to the `claude` CLI as `CLAUDE_CONFIG_DIR` when set (test runs only).
    pub claude_config_dir: Option<PathBuf>,
}

impl Places {
    /// The real folders of the signed-in Windows user.
    pub fn of_user() -> Option<Self> {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from)?;
        let app_data = std::env::var_os("APPDATA").map(PathBuf::from)?;
        let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
        Some(Self { home, app_data, local_app_data, claude_config_dir: None })
    }

    /// A pretend user under a test data folder, so verification never edits real settings.
    pub fn under(dir: &Path) -> Self {
        let home = dir.join("home");
        Self {
            app_data: home.join("AppData").join("Roaming"),
            local_app_data: home.join("AppData").join("Local"),
            claude_config_dir: Some(home.join(".claude")),
            home,
        }
    }

    /// Claude Desktop's settings folder, if it is installed. The installer build and the
    /// Microsoft Store builds keep it in different places; with several, the one used last wins.
    pub fn claude_desktop_dir(&self) -> Option<PathBuf> {
        let mut dirs = vec![self.app_data.join("Claude")];
        dirs.extend(folders_named(&self.local_app_data.join("Claude-Data"), "claude_"));
        dirs.retain(|d| d.is_dir());
        // An uninstalled Store build leaves this folder behind, so only a config file counts.
        dirs.extend(
            folders_named(&self.local_app_data.join("Packages"), "claude_")
                .into_iter()
                .map(|d| d.join("LocalCache").join("Roaming").join("Claude"))
                .filter(|d| d.join(CLAUDE_DESKTOP_FILE).is_file()),
        );
        let used = |d: &PathBuf| std::fs::metadata(d.join(CLAUDE_DESKTOP_FILE)).and_then(|m| m.modified()).ok();
        // `max_by_key` keeps the last of equals; reversed, that is the first candidate.
        dirs.into_iter().rev().max_by_key(used)
    }

    pub fn claude_desktop_config(&self) -> PathBuf {
        self.claude_desktop_dir().unwrap_or_else(|| self.app_data.join("Claude")).join(CLAUDE_DESKTOP_FILE)
    }

    pub fn cursor_dir(&self) -> PathBuf {
        self.home.join(".cursor")
    }

    pub fn cursor_config(&self) -> PathBuf {
        self.cursor_dir().join("mcp.json")
    }

    pub fn gemini_dir(&self) -> PathBuf {
        self.home.join(".gemini")
    }

    pub fn gemini_cli_config(&self) -> PathBuf {
        self.gemini_dir().join("settings.json")
    }

    /// Antigravity shares `~/.gemini`, so that folder alone does not mean Gemini CLI is here.
    pub fn has_gemini_cli(&self) -> bool {
        self.gemini_cli_config().is_file() || self.app_data.join("npm").join("gemini.cmd").is_file()
    }

    pub fn antigravity_config(&self) -> PathBuf {
        self.gemini_dir().join("config").join("mcp_config.json")
    }

    pub fn has_antigravity(&self) -> bool {
        self.gemini_dir().join("antigravity").is_dir() || self.antigravity_config().is_file()
    }

    pub fn claude_code_config(&self) -> PathBuf {
        match &self.claude_config_dir {
            Some(dir) => dir.join(".claude.json"),
            None => self.home.join(".claude.json"),
        }
    }

    /// The file a connect changes.
    pub fn config_file(&self, app: AiApp) -> PathBuf {
        match app {
            AiApp::ClaudeDesktop => self.claude_desktop_config(),
            AiApp::ClaudeCode => self.claude_code_config(),
            AiApp::Cursor => self.cursor_config(),
            AiApp::GeminiCli => self.gemini_cli_config(),
            AiApp::Antigravity => self.antigravity_config(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppLink {
    pub app: AiApp,
    /// The app looks installed for this user.
    pub installed: bool,
    pub connected: bool,
    pub config_file: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Changed {
    /// Where the previous file was copied, if there was one.
    pub backup: Option<String>,
    /// The AI app has to be restarted to see the change.
    pub restart: bool,
}

fn io(e: std::io::Error) -> AppError {
    AppError::io(format!("Không ghi được cài đặt của app AI: {e}"), "connect_io")
}

/// The command an AI app runs. Args are empty: the bridge finds the app by itself.
pub fn server_entry(bridge: &Path) -> Value {
    json!({ "command": plain_path(bridge), "args": [] })
}

/// Tauri hands out `\\?\C:\...` paths. Some AI apps start their servers through tools that do
/// not understand that form, so the written command is the ordinary `C:\...` path.
pub fn plain_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text.into_owned()
    }
}

/// Reads a JSON settings file. A missing file is an empty object; anything that is not an
/// object is refused, so a file we do not understand is never rewritten.
fn read_object(path: &Path) -> AppResult<Map<String, Value>> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(io(e)),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(AppError::validation(
            format!("File {} không đúng dạng JSON nên app không sửa. Hãy kiểm tra file rồi thử lại.", path.display()),
            "config_not_json",
        )),
    }
}

fn has_entry(map: &Map<String, Value>) -> bool {
    map.get("mcpServers").and_then(Value::as_object).is_some_and(|s| s.contains_key(ENTRY))
}

/// The entry starts a program that is gone, for example after the app moved to another folder.
fn entry_is_stale(map: &Map<String, Value>) -> bool {
    map.get("mcpServers")
        .and_then(|s| s.get(ENTRY))
        .and_then(|e| e.get("command"))
        .and_then(Value::as_str)
        .is_some_and(|c| !Path::new(c).is_file())
}

/// Copies `path` next to itself, if it exists.
fn back_up(path: &Path) -> AppResult<Option<String>> {
    if !path.exists() {
        return Ok(None);
    }
    let mut name = path.as_os_str().to_owned();
    name.push(BACKUP_SUFFIX);
    let backup = PathBuf::from(name);
    std::fs::copy(path, &backup).map_err(io)?;
    Ok(Some(backup.to_string_lossy().into_owned()))
}

/// Writes through a temporary file and a rename, so a crash leaves the old or the new file.
fn write_object(path: &Path, map: &Map<String, Value>) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".self-manager-tmp");
    let tmp = PathBuf::from(tmp);
    let text = serde_json::to_string_pretty(map).map_err(|e| io(e.into()))?;
    std::fs::write(&tmp, text + "\n").map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}

/// Adds or replaces only the `self-manager` entry under `mcpServers`.
fn set_entry(path: &Path, entry: Value) -> AppResult<Option<String>> {
    let mut map = read_object(path)?;
    let backup = back_up(path)?;
    let servers = map.entry("mcpServers").or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(servers) = servers else {
        return Err(AppError::validation(
            format!("Mục mcpServers trong {} không đúng dạng nên app không sửa.", path.display()),
            "config_not_json",
        ));
    };
    servers.insert(ENTRY.to_string(), entry);
    write_object(path, &map)?;
    Ok(backup)
}

/// Runs the `claude` CLI, found on PATH or in its usual install folder.
pub trait ClaudeCli: Send + Sync {
    fn found(&self) -> bool;
    fn run(&self, args: &[&str], config_dir: Option<&Path>) -> AppResult<()>;
}

pub struct SystemClaude {
    home: PathBuf,
}

impl SystemClaude {
    pub fn new(home: &Path) -> Self {
        Self { home: home.to_path_buf() }
    }

    fn program(&self) -> Option<PathBuf> {
        let local = self.home.join(".local").join("bin").join("claude.exe");
        if local.is_file() {
            return Some(local);
        }
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .flat_map(|dir| ["claude.exe", "claude.cmd"].map(|n| dir.join(n)))
            .find(|p| p.is_file())
    }
}

impl ClaudeCli for SystemClaude {
    fn found(&self) -> bool {
        self.program().is_some()
    }

    fn run(&self, args: &[&str], config_dir: Option<&Path>) -> AppResult<()> {
        let program = self
            .program()
            .ok_or_else(|| AppError::unsupported("Không tìm thấy Claude Code trên máy này", "claude_not_found"))?;
        let mut cmd = if program.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd")) {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(&program);
            c
        } else {
            Command::new(&program)
        };
        cmd.args(args);
        if let Some(dir) = config_dir {
            cmd.env("CLAUDE_CONFIG_DIR", dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd.output().map_err(io)?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        let said: String = said.trim().chars().take(200).collect();
        Err(AppError::io(format!("Claude Code báo lỗi: {said}"), "claude_failed"))
    }
}

pub struct Connector {
    pub places: Places,
    pub bridge: PathBuf,
    pub claude: Box<dyn ClaudeCli>,
}

impl Connector {
    pub fn status(&self) -> Vec<AppLink> {
        APPS.iter()
            .map(|&app| {
                let file = self.places.config_file(app);
                let installed = match app {
                    AiApp::ClaudeDesktop => self.places.claude_desktop_dir().is_some(),
                    AiApp::ClaudeCode => self.claude.found(),
                    AiApp::Cursor => self.places.cursor_dir().is_dir(),
                    AiApp::GeminiCli => self.places.has_gemini_cli(),
                    AiApp::Antigravity => self.places.has_antigravity(),
                };
                let connected = read_object(&file).is_ok_and(|m| has_entry(&m));
                AppLink { app, installed, connected, config_file: file }
            })
            .collect()
    }

    fn need_bridge(&self) -> AppResult<()> {
        if self.bridge.is_file() {
            Ok(())
        } else {
            Err(AppError::unsupported(
                "Không thấy self-manager-mcp.exe cạnh app. Hãy cài lại Self Manager.",
                "bridge_missing",
            ))
        }
    }

    /// Connects every installed app that has no working entry yet, except those `skip` names.
    pub fn connect_new(&self, skip: &[AiApp]) -> Vec<(AiApp, AppResult<Changed>)> {
        if self.need_bridge().is_err() {
            return Vec::new();
        }
        self.status()
            .into_iter()
            .filter(|l| l.installed && !skip.contains(&l.app))
            .filter(|l| !l.connected || read_object(&l.config_file).is_ok_and(|m| entry_is_stale(&m)))
            .map(|l| (l.app, self.connect(l.app)))
            .collect()
    }

    pub fn connect(&self, app: AiApp) -> AppResult<Changed> {
        self.need_bridge()?;
        match app {
            AiApp::ClaudeDesktop | AiApp::Cursor | AiApp::GeminiCli | AiApp::Antigravity => {
                let backup = set_entry(&self.places.config_file(app), server_entry(&self.bridge))?;
                Ok(Changed { backup, restart: app.needs_restart() })
            }
            AiApp::ClaudeCode => {
                if !self.claude.found() {
                    return Err(AppError::unsupported("Không tìm thấy Claude Code trên máy này", "claude_not_found"));
                }
                let backup = back_up(&self.places.claude_code_config())?;
                let dir = self.places.claude_config_dir.as_deref();
                let mut entry = server_entry(&self.bridge);
                entry["type"] = json!("stdio");
                // add-json refuses a name that exists; a stale entry from an old install is replaced.
                let _ = self.claude.run(&["mcp", "remove", "--scope", "user", ENTRY], dir);
                self.claude.run(&["mcp", "add-json", "--scope", "user", ENTRY, &entry.to_string()], dir)?;
                Ok(Changed { backup, restart: app.needs_restart() })
            }
        }
    }
}

#[cfg(test)]
mod tests;
