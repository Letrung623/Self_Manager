//! The bridge loop: MCP over stdio on one side, the app's pipe on the other.
//!
//! The AI app starts the bridge once and keeps it. Self Manager may be closed then, or closed
//! and opened again later, so the bridge connects lazily and reconnects when the pipe breaks.
//! While the app cannot be reached it still answers `initialize` (so the AI app does not give
//! up on it), lists no tools and explains why on every other request; once it reaches the app
//! it tells the AI app that the tool list changed.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt};

use crate::wire::{self, LineError, MAX_LINE};

#[cfg(windows)]
use crate::client::{self, Connection};

type Pending<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What the bridge needs from a connection to the app; a trait so tests can fake the app.
pub trait Link: Send {
    /// Sends one line and, when `wait` is set, returns the answer line.
    fn exchange<'a>(&'a mut self, line: &'a str, wait: bool) -> Pending<'a, std::io::Result<Option<String>>>;
}

pub trait Connector: Send {
    type L: Link;
    fn connect(&mut self) -> Pending<'_, Result<Self::L, String>>;
}

const NOT_OPEN_INSTRUCTIONS: &str = "Self Manager (the user's planner app) is not open right now, \
or its \"Cho app AI dùng Self Manager\" (let AI apps use Self Manager) switch in Settings is off, so no tools are available. Ask the user \
to open Self Manager; the tools appear on their own once it is open.";

struct State<C: Connector> {
    connector: C,
    link: Option<C::L>,
    init: Option<Value>,
    /// The AI app was told there are no tools; tell it when that changes.
    hid_tools: bool,
}

impl<C: Connector> State<C> {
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
                        let params = msg.get("params").unwrap_or(&Value::Null);
                        wire::initialized(id, params, env!("CARGO_PKG_VERSION"), NOT_OPEN_INSTRUCTIONS)
                    }
                    "ping" => wire::reply(id, json!({})),
                    "tools/list" => {
                        state.hid_tools = true;
                        wire::reply(id, json!({ "tools": [] }))
                    }
                    _ => wire::error(id, -32000, &why),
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

#[cfg(windows)]
pub struct PipeLink(Connection);

#[cfg(windows)]
impl Link for PipeLink {
    fn exchange<'a>(&'a mut self, line: &'a str, wait: bool) -> Pending<'a, std::io::Result<Option<String>>> {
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
    fn connect(&mut self) -> Pending<'_, Result<PipeLink, String>> {
        Box::pin(async move {
            client::connect(&self.data_dir, env!("CARGO_PKG_VERSION"))
                .await
                .map(PipeLink)
                .map_err(|e| e.to_string())
        })
    }
}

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
