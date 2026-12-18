//! Runs AI programs the owner already installed (Claude Code, Gemini CLI, ...).
//! Nothing here downloads or installs a program: it only looks for one on this computer.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use self_manager_core::error::AppError;
use self_manager_core::platform::{AgentPipe, Agents, PipeFuture};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// Longest line read from a program, so a runaway program cannot fill memory.
const MAX_LINE: usize = 8 * 1024 * 1024;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const FOLDER_PREFIX: &str = "self-manager-ai-";

pub struct LocalAgents;

/// Removes empty folders left by earlier runs (for example when the app was closed mid-read).
/// `remove_dir` refuses a folder that holds anything, so nothing else can be deleted.
fn clear_old_folders(temp: &Path) {
    let Ok(entries) = std::fs::read_dir(temp) else { return };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(FOLDER_PREFIX) {
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}

/// Folders to look in: PATH, then where Claude Code and npm put programs when the
/// app was started before PATH was updated.
fn folders() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        out.push(Path::new(&home).join(".local").join("bin"));
    }
    if let Some(roaming) = std::env::var_os("APPDATA") {
        out.push(Path::new(&roaming).join("npm"));
    }
    out
}

fn find(name: &str) -> Option<PathBuf> {
    for dir in folders() {
        if !dir.is_absolute() {
            continue;
        }
        for ext in ["exe", "cmd"] {
            let file = dir.join(format!("{name}.{ext}"));
            if file.is_file() {
                return Some(file);
            }
        }
    }
    None
}

impl Agents for LocalAgents {
    fn available(&self) -> bool {
        true
    }

    fn locate(&self, names: &[&str]) -> Option<String> {
        names.iter().find_map(|n| find(n)).map(|p| p.to_string_lossy().into_owned())
    }

    fn start<'a>(&'a self, program: &'a str, args: &'a [String]) -> PipeFuture<'a, Box<dyn AgentPipe>> {
        Box::pin(async move {
            let temp = std::env::temp_dir();
            clear_old_folders(&temp);
            let folder = temp.join(format!("{FOLDER_PREFIX}{}", uuid::Uuid::now_v7()));
            std::fs::create_dir(&folder)
                .map_err(|_| AppError::io("Không tạo được thư mục tạm cho AI", "agent_folder"))?;
            let mut child = Command::new(program)
                .args(args)
                .current_dir(&folder)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|_| {
                    let _ = std::fs::remove_dir(&folder);
                    AppError::io("Không chạy được chương trình AI trên máy", "agent_start_failed")
                })?;
            let stdin = child.stdin.take();
            let stdout = child.stdout.take().map(|o| BufReader::with_capacity(64 * 1024, o));
            Ok(Box::new(LocalPipe {
                folder: folder.to_string_lossy().into_owned(),
                path: folder,
                child: Some(child),
                stdin,
                stdout,
            }) as Box<dyn AgentPipe>)
        })
    }
}

struct LocalPipe {
    folder: String,
    path: PathBuf,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
}

impl AgentPipe for LocalPipe {
    fn folder(&self) -> &str {
        &self.folder
    }

    fn send<'a>(&'a mut self, line: String) -> PipeFuture<'a, ()> {
        Box::pin(async move {
            let stdin = self
                .stdin
                .as_mut()
                .ok_or_else(|| AppError::io("Chương trình AI đã đóng", "agent_closed"))?;
            let mut bytes = line.into_bytes();
            bytes.push(b'\n');
            stdin
                .write_all(&bytes)
                .await
                .map_err(|_| AppError::io("Chương trình AI đã đóng", "agent_closed"))?;
            stdin.flush().await.map_err(|_| AppError::io("Chương trình AI đã đóng", "agent_closed"))
        })
    }

    fn recv<'a>(&'a mut self, wait_ms: u64) -> PipeFuture<'a, Option<String>> {
        Box::pin(async move {
            let Some(reader) = self.stdout.as_mut() else { return Ok(None) };
            match tokio::time::timeout(Duration::from_millis(wait_ms), read_line(reader)).await {
                Err(_) => Err(AppError::network("AI trên máy trả lời quá lâu", "agent_timeout")),
                Ok(line) => line,
            }
        })
    }
}

/// One line without its end, or None at the end of output. Stops at MAX_LINE.
async fn read_line(reader: &mut BufReader<ChildStdout>) -> Result<Option<String>, AppError> {
    let mut line = Vec::new();
    loop {
        let buf = match reader.fill_buf().await {
            Ok(b) => b,
            Err(_) => return Ok(None),
        };
        if buf.is_empty() {
            return Ok(if line.is_empty() { None } else { Some(String::from_utf8_lossy(&line).into_owned()) });
        }
        let end = buf.iter().position(|b| *b == b'\n');
        let (part, done) = match end {
            Some(i) => (&buf[..i], i + 1),
            None => (buf, buf.len()),
        };
        line.extend_from_slice(part);
        reader.consume(done);
        if line.len() > MAX_LINE {
            return Err(AppError::io("AI trên máy trả lời quá dài", "agent_too_long"));
        }
        if end.is_some() {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
        }
    }
}

impl Drop for LocalPipe {
    fn drop(&mut self) {
        self.stdin = None;
        self.stdout = None;
        let Some(mut child) = self.child.take() else { return };
        let _ = child.start_kill();
        let path = self.path.clone();
        // Windows keeps the folder busy until the program has exited. Only an empty
        // folder is removed: the program ran without file tools.
        std::thread::spawn(move || {
            for _ in 0..40 {
                if !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = std::fs::remove_dir(&path);
        });
    }
}
