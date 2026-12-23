use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::*;

#[derive(Default, Clone)]
struct FakeClaude {
    installed: bool,
    calls: Arc<Mutex<Vec<(Vec<String>, Option<PathBuf>)>>>,
}

impl ClaudeCli for FakeClaude {
    fn found(&self) -> bool {
        self.installed
    }

    fn run(&self, args: &[&str], config_dir: Option<&Path>) -> AppResult<()> {
        self.calls.lock().unwrap().push((args.iter().map(|a| a.to_string()).collect(), config_dir.map(Path::to_path_buf)));
        Ok(())
    }
}

fn setup(claude: FakeClaude) -> (tempfile::TempDir, Connector) {
    let dir = tempfile::tempdir().unwrap();
    let bridge = dir.path().join("self-manager-mcp.exe");
    std::fs::write(&bridge, b"exe").unwrap();
    let places = Places::under(dir.path());
    (dir, Connector { places, bridge, claude: Box::new(claude) })
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn cursor_gets_only_our_entry_and_keeps_the_rest() {
    let (_dir, c) = setup(FakeClaude::default());
    let file = c.places.cursor_config();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let before = json!({ "mcpServers": { "github": { "command": "gh-mcp" } }, "other": 1 });
    std::fs::write(&file, before.to_string()).unwrap();

    assert!(c.status().iter().any(|l| l.app == AiApp::Cursor && l.installed && !l.connected));
    let changed = c.connect(AiApp::Cursor).unwrap();
    let after = read(&file);
    assert_eq!(after["other"], 1);
    assert_eq!(after["mcpServers"]["github"]["command"], "gh-mcp");
    assert_eq!(after["mcpServers"]["self-manager"]["command"], c.bridge.to_string_lossy().as_ref());
    assert_eq!(after["mcpServers"]["self-manager"]["args"], json!([]));
    // The old file is kept as it was.
    let backup = changed.backup.unwrap();
    assert_eq!(read(Path::new(&backup)), before);
    assert!(c.status().iter().any(|l| l.app == AiApp::Cursor && l.connected));
}

#[test]
fn claude_desktop_config_is_created_when_missing() {
    let (_dir, c) = setup(FakeClaude::default());
    assert!(c.status().iter().any(|l| l.app == AiApp::ClaudeDesktop && !l.installed));
    std::fs::create_dir_all(c.places.app_data.join("Claude")).unwrap();
    let changed = c.connect(AiApp::ClaudeDesktop).unwrap();
    assert!(changed.backup.is_none());
    assert!(changed.restart);
    let file = c.places.claude_desktop_config();
    assert_eq!(read(&file)["mcpServers"]["self-manager"]["args"], json!([]));
}

#[test]
fn a_file_that_is_not_json_is_left_alone() {
    let (_dir, c) = setup(FakeClaude::default());
    let file = c.places.cursor_config();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "{ broken").unwrap();
    let err = c.connect(AiApp::Cursor).unwrap_err();
    assert_eq!(err.details.reason, "config_not_json");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
    std::fs::write(&file, r#"{ "mcpServers": [] }"#).unwrap();
    assert_eq!(c.connect(AiApp::Cursor).unwrap_err().details.reason, "config_not_json");
}

#[test]
fn claude_code_goes_through_its_cli() {
    let fake = FakeClaude { installed: true, ..Default::default() };
    let (_dir, c) = setup(fake.clone());
    c.connect(AiApp::ClaudeCode).unwrap();
    let calls = fake.calls.lock().unwrap().clone();
    assert_eq!(calls[0].0, ["mcp", "remove", "--scope", "user", "self-manager"]);
    assert_eq!(calls[1].0[..5], ["mcp", "add-json", "--scope", "user", "self-manager"]);
    let entry: Value = serde_json::from_str(&calls[1].0[5]).unwrap();
    assert_eq!(entry, json!({ "type": "stdio", "command": c.bridge.to_string_lossy(), "args": [] }));
    // A test run keeps Claude Code's real settings out of reach.
    assert_eq!(calls[1].1.as_deref(), c.places.claude_config_dir.as_deref());
}

#[test]
fn the_store_build_of_claude_desktop_is_found() {
    let (_dir, c) = setup(FakeClaude::default());
    // Left behind by an uninstall: no config file, so not an installed app.
    let old = c.places.local_app_data.join(r"Packages\Claude_x\LocalCache\Roaming\Claude");
    std::fs::create_dir_all(&old).unwrap();
    assert_eq!(c.places.claude_desktop_dir(), None);

    let store = c.places.local_app_data.join(r"Claude-Data\claude_x");
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(store.join("claude_desktop_config.json"), r#"{ "preferences": { "a": 1 } }"#).unwrap();
    // The empty folder of an older installer build does not win over the one in use.
    std::fs::create_dir_all(c.places.app_data.join("Claude")).unwrap();
    assert_eq!(c.places.claude_desktop_dir(), Some(store.clone()));

    c.connect(AiApp::ClaudeDesktop).unwrap();
    let after = read(&store.join("claude_desktop_config.json"));
    assert_eq!(after["preferences"]["a"], 1);
    assert!(after["mcpServers"]["self-manager"].is_object());
}

#[test]
fn installed_apps_connect_by_themselves_once() {
    let (_dir, c) = setup(FakeClaude::default());
    assert!(c.connect_new(&[]).is_empty());
    std::fs::create_dir_all(c.places.cursor_dir()).unwrap();
    std::fs::create_dir_all(c.places.app_data.join("Claude")).unwrap();

    // One that failed before is skipped.
    let done: Vec<AiApp> = c.connect_new(&[AiApp::ClaudeDesktop]).into_iter().map(|(a, r)| { r.unwrap(); a }).collect();
    assert_eq!(done, [AiApp::Cursor]);
    assert!(!c.places.claude_desktop_config().exists());
    assert!(c.connect_new(&[AiApp::ClaudeDesktop]).is_empty());

    // An entry pointing at a bridge that is gone is repaired; a working one of another install is kept.
    let gone = json!({ "mcpServers": { "self-manager": { "command": "Z:/old/self-manager-mcp.exe", "args": [] } } });
    std::fs::write(c.places.cursor_config(), gone.to_string()).unwrap();
    assert_eq!(c.connect_new(&[AiApp::ClaudeDesktop]).len(), 1);
    assert_eq!(read(&c.places.cursor_config())["mcpServers"]["self-manager"]["command"], c.bridge.to_string_lossy().as_ref());
}

#[test]
fn gemini_cli_and_antigravity_share_a_folder_but_not_a_file() {
    let (_dir, c) = setup(FakeClaude::default());
    let connect = |c: &Connector| -> Vec<AiApp> {
        c.connect_new(&[]).into_iter().map(|(a, r)| { r.unwrap(); a }).collect()
    };
    // Antigravity makes ~/.gemini and an empty config file; Gemini CLI is not here yet.
    std::fs::create_dir_all(c.places.gemini_dir().join("antigravity")).unwrap();
    std::fs::create_dir_all(c.places.antigravity_config().parent().unwrap()).unwrap();
    std::fs::write(c.places.antigravity_config(), "").unwrap();
    assert_eq!(connect(&c), [AiApp::Antigravity]);
    assert!(!c.places.gemini_cli_config().exists());
    assert_eq!(read(&c.places.antigravity_config())["mcpServers"]["self-manager"]["args"], json!([]));

    std::fs::write(c.places.gemini_cli_config(), r#"{ "theme": "GitHub" }"#).unwrap();
    assert_eq!(connect(&c), [AiApp::GeminiCli]);
    let after = read(&c.places.gemini_cli_config());
    assert_eq!(after["theme"], "GitHub");
    assert!(after["mcpServers"]["self-manager"].is_object());
    assert!(connect(&c).is_empty());
}

#[test]
fn connecting_by_itself_never_touches_a_broken_file() {
    let (_dir, c) = setup(FakeClaude::default());
    std::fs::create_dir_all(c.places.cursor_dir()).unwrap();
    std::fs::write(c.places.cursor_config(), "{ broken").unwrap();
    assert!(c.connect_new(&[])[0].1.is_err());
    assert_eq!(std::fs::read_to_string(c.places.cursor_config()).unwrap(), "{ broken");
}

#[test]
fn nothing_changes_without_the_bridge_or_the_app() {
    let (_dir, c) = setup(FakeClaude::default());
    assert_eq!(c.connect(AiApp::ClaudeCode).unwrap_err().details.reason, "claude_not_found");
    std::fs::remove_file(&c.bridge).unwrap();
    assert_eq!(c.connect(AiApp::Cursor).unwrap_err().details.reason, "bridge_missing");
    assert!(!c.places.cursor_config().exists());
}

#[test]
fn the_written_command_is_an_ordinary_path() {
    assert_eq!(server_entry(Path::new(r"\\?\C:\Apps\self-manager-mcp.exe"))["command"], r"C:\Apps\self-manager-mcp.exe");
    assert_eq!(plain_path(Path::new(r"\\?\UNC\pc\share\b.exe")), r"\\pc\share\b.exe");
    assert_eq!(plain_path(Path::new(r"D:\App\b.exe")), r"D:\App\b.exe");
}
