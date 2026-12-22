//! The bridge loop: MCP over stdio on one side, the app's pipe on the other.
//!
//! The AI app starts the bridge once and keeps it. Self Manager may be closed then, or closed
//! and opened again later, so the bridge connects lazily and reconnects when the pipe breaks.
//! While the app cannot be reached it still answers `initialize` (so the AI app does not give
//! up on it), lists no tools and explains why on every other request; once it reaches the app
//! it tells the AI app that the tool list changed.

use std::path::PathBuf;

use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt};

use crate::wire::{self, LineError, MAX_LINE, PROTOCOL_VERSIONS};

#[cfg(windows)]
use crate::client::{self, ConnectError, Connection};

/// What the bridge needs from a connection to the app; a trait so tests can fake the app.
pub trait Link: Send {
    /// Sends one line and, when `wait` is set, returns the answer line.
    fn exchange<'a>(
        &'a mut self,
        line: &'a str,
        wait: bool,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = std::io::Result<Option<String>>> + Send + 'a>>;
}

pub trait Connector: Send {
    type L: Link;
    fn connect<'a>(
        &'a mut self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Self::L, String>> + Send + 'a>>;
}

const NOT_OPEN_INSTRUCTIONS: &str = "Self Manager (the user's planner app) is not open right now, \
or its \"Cho app AI dùng Self Manager\" (let AI apps use Self Manager) switch in Settings is off, so no tools are available. Ask the user \
to open Self Manager; the tools appear on their own once it is open.";

fn reply(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error(id: Value, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": message } }).to_string()
}

fn local_initialize(id: Value, params: &Value) -> String {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked.filter(|v| PROTOCOL_VERSIONS.contains(v)).unwrap_or(PROTOCOL_VERSIONS[0]);
    reply(
        id,
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": true } },
            "serverInfo": { "name": "self-manager", "title": "Self Manager", "version": env!("CARGO_PKG_VERSION") },
            "instructions": NOT_OPEN_INSTRUCTIONS,
        }),
    )
}

struct State<C: Connector> {
    connector: C,
    link: Option<C::L>,
    /// The client's `initialize` request, replayed to the app on every new connection.
    init: Option<Value>,
    /// The AI app was told there are no tools; tell it when that changes.
    hid_tools: bool,
}

impl<C: Connector> State<C> {
    /// Connects if needed. A fresh connection gets the client's `initialize` first.
    async fn link(&mut self) -> Result<&mut C::L, String> {
        if self.link.is_none() {
            let mut link = self.connector.connect().await?;
            if let Some(init) = &self.init {
                let mut init = init.clone();
                init["id"] = json!("bridge-init");
                link.exchange(&init.to_string(), true).await.map_err(|e| e.to_string())?;
            }
            self.link = Some(link);
        }
        Ok(self.link.as_mut().expect("just set"))
    }

    /// Sends a line to the app, reconnecting once if the old connection broke.
    async fn forward(&mut self, line: &str, wait: bool) -> Result<Option<String>, String> {
        for attempt in 0..2 {
            let link = self.link().await?;
            match link.exchange(line, wait).await {
                Ok(answer) if answer.is_some() || !wait => return Ok(answer),
                _ => {
                    self.link = None;
                    if attempt == 1 {
                        return Err("Mất kết nối tới Self Manager.".into());
                    }
                }
            }
        }
        unreachable!()
    }
}

/// Runs until stdin ends.
pub async fn run<R, W, C>(mut input: R, mut output: W, connector: C) -> std::io::Result<()>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
    C: Connector,
{
    let mut state = State { connector, link: None, init: None, hid_tools: false };
    loop {
        let line = match wire::read_line(&mut input, MAX_LINE).await? {
            Ok(Some(line)) => line,
            Ok(None) => return Ok(()),
            Err(LineError::TooLong) => return Err(std::io::Error::other("message longer than 1 MB")),
            Err(LineError::NotUtf8) => continue,
        };
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        let forwarded = state.forward(&line, id.is_some()).await;
        // Kept for replay on later connections; the first one already got it just now.
        if method == "initialize" {
            state.init = Some(msg.clone());
        }

        let answer = match forwarded {
            Ok(answer) => {
                let mut lines = Vec::new();
                if state.hid_tools {
                    state.hid_tools = false;
                    lines.push(json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" }).to_string());
                }
                lines.extend(answer);
                lines
            }
            Err(why) => match id {
                None => Vec::new(),
                Some(id) => vec![match method.as_str() {
                    "initialize" => {
                        state.hid_tools = true;
                        local_initialize(id, msg.get("params").unwrap_or(&Value::Null))
                    }
                    "ping" => reply(id, json!({})),
                    "tools/list" => {
                        state.hid_tools = true;
                        reply(id, json!({ "tools": [] }))
                    }
                    _ => error(id, &why),
                }],
            },
        };
        for mut out in answer {
            out.push('\n');
            output.write_all(out.as_bytes()).await?;
        }
        output.flush().await?;
    }
}

// ---------- the real pipe ----------

#[cfg(windows)]
pub struct PipeLink(Connection);

#[cfg(windows)]
impl Link for PipeLink {
    fn exchange<'a>(
        &'a mut self,
        line: &'a str,
        wait: bool,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = std::io::Result<Option<String>>> + Send + 'a>> {
        Box::pin(async move {
            self.0.writer.write_all(line.as_bytes()).await?;
            self.0.writer.write_all(b"\n").await?;
            self.0.writer.flush().await?;
            if !wait {
                return Ok(None);
            }
            match wire::read_line(&mut self.0.reader, MAX_LINE).await? {
                Ok(answer) => Ok(answer),
                Err(_) => Err(std::io::Error::other("bad answer from the app")),
            }
        })
    }
}

#[cfg(windows)]
pub struct PipeConnector {
    pub data_dir: PathBuf,
}

#[cfg(windows)]
impl Connector for PipeConnector {
    type L = PipeLink;
    fn connect<'a>(
        &'a mut self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<PipeLink, String>> + Send + 'a>> {
        Box::pin(async move {
            client::connect(&self.data_dir, env!("CARGO_PKG_VERSION"))
                .await
                .map(PipeLink)
                .map_err(|e: ConnectError| e.to_string())
        })
    }
}

/// `--data-dir <path>` if given, else [`crate::endpoint::default_data_dir`].
pub fn data_dir_from_args(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        if a == "--data-dir" {
            return args.next().map(PathBuf::from);
        }
        if let Some(v) = a.strip_prefix("--data-dir=") {
            return Some(PathBuf::from(v));
        }
    }
    crate::endpoint::default_data_dir()
}
