//! AI programs already installed on the laptop, used to read timetable pictures.
//!
//! The list of programs comes from the Agent Client Protocol registry
//! (agentclientprotocol.com), fixed in code. Nothing is downloaded or installed: a program
//! is used only if it is already on this computer. Every program runs in a new empty
//! folder with no tools: Claude Code through its own headless mode with `--tools ""`, the
//! others through ACP where every permission request is refused and any tool call stops
//! the run, so instructions hidden in a picture cannot make it do anything.

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::Serialize;
use serde_json::{json, Value};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::platform::AgentPipe;

/// Time for a program to start and answer its handshake.
const START_MS: u64 = 30_000;
/// Time for a program to read one picture.
const READ_MS: u64 = 240_000;
/// Longest answer kept from a program.
const MAX_ANSWER: usize = 200_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Driver {
    /// Claude Code has no ACP mode of its own; its headless mode takes the picture directly.
    ClaudeCode,
    Acp,
}

pub(crate) struct Known {
    pub id: &'static str,
    pub name: &'static str,
    pub programs: &'static [&'static str],
    pub args: &'static [&'static str],
    pub driver: Driver,
}

pub(crate) const KNOWN: &[Known] = &[
    Known { id: "claude", name: "Claude Code", programs: &["claude"], args: &[], driver: Driver::ClaudeCode },
    Known { id: "gemini", name: "Gemini CLI", programs: &["gemini"], args: &["--acp"], driver: Driver::Acp },
    Known { id: "codex", name: "Codex", programs: &["codex-acp"], args: &[], driver: Driver::Acp },
    Known { id: "copilot", name: "GitHub Copilot CLI", programs: &["copilot"], args: &["--acp"], driver: Driver::Acp },
    Known { id: "qwen", name: "Qwen Code", programs: &["qwen"], args: &["--acp"], driver: Driver::Acp },
    Known { id: "kimi", name: "Kimi Code", programs: &["kimi"], args: &["acp"], driver: Driver::Acp },
    Known { id: "opencode", name: "OpenCode", programs: &["opencode"], args: &["acp"], driver: Driver::Acp },
    Known { id: "goose", name: "Goose", programs: &["goose"], args: &["acp"], driver: Driver::Acp },
    Known { id: "cursor", name: "Cursor Agent", programs: &["cursor-agent"], args: &["acp"], driver: Driver::Acp },
    Known { id: "mistral", name: "Mistral Vibe", programs: &["vibe-acp"], args: &[], driver: Driver::Acp },
];

pub(crate) fn known(id: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.id == id)
}

/// One AI program this app knows how to use.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct AiAgent {
    pub id: String,
    pub name: String,
    pub installed: bool,
    /// Installed and able to read pictures.
    pub usable: bool,
    /// Why an installed program cannot be used, in plain words.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct AiAgents {
    /// False on a phone.
    pub supported_here: bool,
    pub agents: Vec<AiAgent>,
    pub chosen: Option<String>,
}

pub(crate) fn args_for(k: &Known, system: &str) -> Vec<String> {
    match k.driver {
        Driver::Acp => k.args.iter().map(|a| a.to_string()).collect(),
        Driver::ClaudeCode => [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--tools",
            "",
            "--strict-mcp-config",
            "--restricted",
            "--permission-prompts",
            "none",
            "--no-session-persistence",
            "--system-prompt",
            system,
        ]
        .iter()
        .map(|a| a.to_string())
        .collect(),
    }
}

fn unsafe_run() -> AppError {
    AppError::conflict("AI trên máy định dùng công cụ nên đã bị dừng", "agent_used_tool")
}

fn bad_answer() -> AppError {
    AppError::network("AI trên máy trả lời không đúng chuẩn", "agent_bad_answer")
}

fn closed() -> AppError {
    AppError::network("AI trên máy đã tắt giữa chừng", "agent_closed")
}

/// What a program said, cut to a short line that is safe to show.
fn short(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one.chars().take(160).collect()
}

async fn next_json(pipe: &mut dyn AgentPipe, wait_ms: u64) -> AppResult<Value> {
    loop {
        let line = pipe.recv(wait_ms).await?.ok_or_else(closed)?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // Programs may print a banner before speaking JSON; only JSON objects count.
        if let Ok(v @ Value::Object(_)) = serde_json::from_str::<Value>(line) {
            return Ok(v);
        }
    }
}

/// Claude Code headless: one user message with the picture, one result back.
pub(crate) async fn claude_read(pipe: &mut dyn AgentPipe, text: &str, jpeg: &[u8]) -> AppResult<String> {
    let message = json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": [
                {"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": BASE64_STANDARD.encode(jpeg)}},
                {"type": "text", "text": text}
            ]
        }
    });
    pipe.send(message.to_string()).await?;
    let mut checked = false;
    loop {
        let v = next_json(pipe, if checked { READ_MS } else { START_MS }).await?;
        match v.get("type").and_then(Value::as_str) {
            Some("system") if v.get("subtype").and_then(Value::as_str) == Some("init") => {
                // Refuse to go on unless Claude Code really started without tools.
                let none = |k: &str| v.get(k).and_then(Value::as_array).is_some_and(|a| a.is_empty());
                if !none("tools") || !none("mcp_servers") {
                    return Err(unsafe_run());
                }
                checked = true;
            }
            Some("assistant") => {
                let uses_tool = v
                    .pointer("/message/content")
                    .and_then(Value::as_array)
                    .is_some_and(|c| c.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")));
                if uses_tool || !checked {
                    return Err(unsafe_run());
                }
            }
            Some("result") => {
                if !checked {
                    return Err(unsafe_run());
                }
                let answer = v.get("result").and_then(Value::as_str).unwrap_or_default();
                if v.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
                    return Err(AppError::network(
                        format!("Claude Code báo lỗi: {}. Mở Claude Code kiểm tra đăng nhập rồi thử lại.", short(answer)),
                        "agent_failed",
                    ));
                }
                if answer.len() > MAX_ANSWER {
                    return Err(bad_answer());
                }
                return Ok(answer.to_string());
            }
            _ => {}
        }
    }
}

/// A minimal ACP client: no file system, no terminal, every permission refused.
pub(crate) struct Acp<'p> {
    pipe: &'p mut dyn AgentPipe,
    next_id: i64,
    answer: String,
}

impl<'p> Acp<'p> {
    pub fn new(pipe: &'p mut dyn AgentPipe) -> Self {
        Self { pipe, next_id: 0, answer: String::new() }
    }

    async fn request(&mut self, method: &str, params: Value, wait_ms: u64) -> AppResult<Value> {
        self.next_id += 1;
        let id = self.next_id;
        self.pipe
            .send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string())
            .await?;
        loop {
            let v = next_json(self.pipe, wait_ms).await?;
            match (v.get("id"), v.get("method").and_then(Value::as_str)) {
                (Some(their), Some(m)) => {
                    let mut reply = refuse(m, v.get("params"));
                    reply["jsonrpc"] = json!("2.0");
                    reply["id"] = their.clone();
                    self.pipe.send(reply.to_string()).await?;
                }
                (None, Some("session/update")) => self.update(v.get("params"))?,
                (Some(their), None) if their.as_i64() == Some(id) => {
                    if let Some(err) = v.get("error") {
                        return Err(acp_error(err));
                    }
                    return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                }
                _ => {}
            }
        }
    }

    fn update(&mut self, params: Option<&Value>) -> AppResult<()> {
        let Some(update) = params.and_then(|p| p.get("update")) else { return Ok(()) };
        match update.get("sessionUpdate").and_then(Value::as_str) {
            Some("agent_message_chunk") => {
                if let Some(t) = update.pointer("/content/text").and_then(Value::as_str) {
                    self.answer.push_str(t);
                    if self.answer.len() > MAX_ANSWER {
                        return Err(bad_answer());
                    }
                }
                Ok(())
            }
            // Reading a picture needs no tools, so any tool use means something is wrong.
            Some("tool_call") | Some("tool_call_update") => Err(unsafe_run()),
            _ => Ok(()),
        }
    }

    /// Handshake; true when the program says it can read pictures.
    pub async fn reads_images(&mut self) -> AppResult<bool> {
        let init = self
            .request(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                    "clientInfo": {"name": "self-manager", "version": env!("CARGO_PKG_VERSION")}
                }),
                START_MS,
            )
            .await?;
        Ok(init.pointer("/agentCapabilities/promptCapabilities/image").and_then(Value::as_bool) == Some(true))
    }

    pub async fn read(mut self, system: &str, text: &str, jpeg: &[u8]) -> AppResult<String> {
        if !self.reads_images().await? {
            return Err(no_images());
        }
        let folder = self.pipe.folder().to_string();
        let session = self.request("session/new", json!({"cwd": folder, "mcpServers": []}), START_MS).await?;
        let session = session.get("sessionId").and_then(Value::as_str).ok_or_else(bad_answer)?.to_string();
        let done = self
            .request(
                "session/prompt",
                json!({
                    "sessionId": session,
                    "prompt": [
                        {"type": "image", "mimeType": "image/jpeg", "data": BASE64_STANDARD.encode(jpeg)},
                        {"type": "text", "text": format!("{system}\n\n{text}")}
                    ]
                }),
                READ_MS,
            )
            .await?;
        match done.get("stopReason").and_then(Value::as_str) {
            Some("end_turn") => Ok(self.answer),
            Some("refusal") => Err(AppError::network("AI trên máy từ chối đọc ảnh này", "ai_refused")),
            _ => Err(AppError::network("AI trên máy dừng giữa chừng, hãy thử lại", "agent_stopped")),
        }
    }
}

/// The answer to a request from the program. Permission is always refused.
fn refuse(method: &str, params: Option<&Value>) -> Value {
    if method != "session/request_permission" {
        return json!({"error": {"code": -32601, "message": "not supported"}});
    }
    let options = params.and_then(|p| p.get("options")).and_then(Value::as_array);
    let reject = options.and_then(|o| {
        o.iter()
            .find(|x| x.get("kind").and_then(Value::as_str) == Some("reject_once"))
            .or_else(|| o.iter().find(|x| x.get("kind").and_then(Value::as_str) == Some("reject_always")))
    });
    match reject.and_then(|r| r.get("optionId")) {
        Some(option) => json!({"result": {"outcome": {"outcome": "selected", "optionId": option}}}),
        None => json!({"result": {"outcome": {"outcome": "cancelled"}}}),
    }
}

pub(crate) fn no_images() -> AppError {
    AppError::unsupported("AI này không đọc được ảnh", "agent_no_images")
}

fn acp_error(err: &Value) -> AppError {
    let message = err.get("message").and_then(Value::as_str).unwrap_or_default();
    if err.get("code").and_then(Value::as_i64) == Some(-32000) || message.contains("auth") {
        return AppError::auth_failed(
            "AI trên máy chưa đăng nhập. Mở chương trình đó, đăng nhập rồi thử lại",
            "agent_login",
        );
    }
    AppError::network(format!("AI trên máy báo lỗi: {}", short(message)), "agent_failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_runs_without_tools_or_settings() {
        let args = args_for(known("claude").unwrap(), "SYS");
        let tools = args.iter().position(|a| a == "--tools").unwrap();
        assert_eq!(args[tools + 1], "");
        for flag in ["--restricted", "--strict-mcp-config", "--no-session-persistence", "-p"] {
            assert!(args.iter().any(|a| a == flag), "{flag}");
        }
        assert_eq!(args.last().unwrap(), "SYS");
    }

    #[test]
    fn ids_are_unique_and_nothing_is_fetched() {
        let mut ids: Vec<_> = KNOWN.iter().map(|k| k.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), KNOWN.len());
        for k in KNOWN {
            for p in k.programs.iter().chain(k.args.iter()) {
                assert!(!p.contains("npx") && !p.contains("uvx") && !p.contains('@'), "{p}");
            }
        }
    }
}
