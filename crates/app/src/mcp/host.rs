//! Opens and closes the pipe AI bridges connect to, and serves each connection.
//!
//! On start: a fresh pipe name and token, a pipe only the signed-in user may open (protected
//! DACL, remote clients refused, first instance or fail) and `mcp-endpoint.json` with the same
//! DACL. On stop: every connection is dropped and the file is removed.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinHandle;

use self_manager_core::db;
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::service::CoreService;
use self_manager_mcp::endpoint::{self, Endpoint};
use self_manager_mcp::security::{self, OwnerOnly};
use self_manager_mcp::wire::{self, Hello, HelloReply, WIRE_VERSION};

use super::{Observer, Server, Session};

/// `app_meta` key; missing means on.
const ENABLED_META: &str = "mcp_enabled";
pub const MAX_CONNECTIONS: usize = 4;
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// Requests per second one connection may send; more are slowed down, not refused.
const RATE_PER_SECOND: u32 = 20;

struct Running {
    endpoint: Endpoint,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

pub struct McpHost {
    data_dir: PathBuf,
    server: Arc<Server>,
    svc: Arc<CoreService>,
    running: tokio::sync::Mutex<Option<Running>>,
    /// Token of the file this process wrote, so exit can remove it without async.
    written: Mutex<Option<String>>,
}

fn io_error(e: std::io::Error) -> AppError {
    AppError::io(format!("Không mở được kết nối cho AI: {e}"), "mcp_io")
}

fn create_pipe(pipe: &str, owner: &OwnerOnly, first: bool) -> std::io::Result<NamedPipeServer> {
    let mut attrs = owner.attributes();
    let mut options = ServerOptions::new();
    options.first_pipe_instance(first).reject_remote_clients(true);
    // SAFETY: `attrs` points into `owner`, which outlives this call.
    unsafe { options.create_with_security_attributes_raw(pipe, &mut attrs as *mut _ as *mut _) }
}

impl McpHost {
    pub fn new(data_dir: &Path, svc: Arc<CoreService>, observer: Arc<dyn Observer>, version: &str) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
            server: Arc::new(Server::new(svc.clone(), observer, version)),
            svc,
            running: tokio::sync::Mutex::new(None),
            written: Mutex::new(None),
        }
    }

    pub async fn enabled(&self) -> AppResult<bool> {
        let mut tx = self.svc.pool.begin().await?;
        let value = db::get_meta(&mut tx, ENABLED_META).await?;
        tx.commit().await?;
        Ok(value.as_deref() != Some("0"))
    }

    pub async fn is_running(&self) -> bool {
        self.running.lock().await.is_some()
    }

    /// Saves the switch and opens or closes the pipe to match.
    pub async fn set_enabled(&self, on: bool) -> AppResult<()> {
        let mut tx = self.svc.pool.begin().await?;
        db::set_meta(&mut tx, ENABLED_META, if on { "1" } else { "0" }).await?;
        tx.commit().await?;
        if on { self.start().await } else { self.stop().await; Ok(()) }
    }

    pub async fn start_if_enabled(&self) -> AppResult<()> {
        if self.enabled().await? { self.start().await } else { Ok(()) }
    }

    /// Opens a new pipe with a new token. A running one is closed first, which also serves as
    /// "new key": every bridge holding the old token is cut off.
    pub async fn start(&self) -> AppResult<()> {
        let mut running = self.running.lock().await;
        if let Some(old) = running.take() {
            self.shut(old).await;
        }
        let owner = Arc::new(OwnerOnly::new().map_err(io_error)?);
        let pipe = endpoint::pipe_path(&wire::random_hex(16).map_err(io_error)?);
        let token = wire::new_token().map_err(io_error)?;
        let first = create_pipe(&pipe, &owner, true).map_err(io_error)?;
        let ep = Endpoint { version: WIRE_VERSION, pipe: pipe.clone(), token: token.clone(), pid: std::process::id() };
        let bytes = serde_json::to_vec_pretty(&ep).map_err(|e| io_error(e.into()))?;
        std::fs::create_dir_all(&self.data_dir).map_err(io_error)?;
        security::write_owner_only(&endpoint::file_in(&self.data_dir), &bytes).map_err(io_error)?;
        *self.written.lock().unwrap() = Some(token.clone());

        let (stop, stop_rx) = watch::channel(false);
        let task = tokio::spawn(accept_loop(first, pipe, owner, Arc::new(token), self.server.clone(), stop_rx));
        *running = Some(Running { endpoint: ep, stop, task });
        Ok(())
    }

    pub async fn stop(&self) {
        if let Some(old) = self.running.lock().await.take() {
            self.shut(old).await;
        }
    }

    async fn shut(&self, old: Running) {
        let _ = old.stop.send(true);
        let _ = old.task.await;
        self.remove_file_if_ours(&old.endpoint.token);
    }

    fn remove_file_if_ours(&self, token: &str) {
        let path = endpoint::file_in(&self.data_dir);
        if endpoint::read(&self.data_dir).is_ok_and(|ep| wire::same_token(&ep.token, token)) {
            let _ = std::fs::remove_file(path);
        }
        let mut written = self.written.lock().unwrap();
        if written.as_deref() == Some(token) {
            *written = None;
        }
    }

    /// For app exit, where nothing async runs any more: removes the endpoint file.
    pub fn remove_endpoint_now(&self) {
        let token = self.written.lock().unwrap().clone();
        if let Some(token) = token {
            self.remove_file_if_ours(&token);
        }
    }
}

async fn stopped(stop: &mut watch::Receiver<bool>) {
    // A dropped sender also means stop.
    let _ = stop.wait_for(|s| *s).await;
}

async fn accept_loop(
    first: NamedPipeServer,
    pipe: String,
    owner: Arc<OwnerOnly>,
    token: Arc<String>,
    server: Arc<Server>,
    mut stop: watch::Receiver<bool>,
) {
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut sessions = tokio::task::JoinSet::new();
    let mut ready = Some(first);
    loop {
        let permit = tokio::select! {
            p = slots.clone().acquire_owned() => p.expect("semaphore is never closed"),
            _ = stopped(&mut stop) => break,
        };
        // A listening instance exists only while a slot is free: with every slot taken, the
        // connected instances make the next client see "busy" instead of hanging.
        let listening = match ready.take() {
            Some(p) => p,
            None => match create_pipe(&pipe, &owner, false) {
                Ok(p) => p,
                Err(_) => break,
            },
        };
        let connected = tokio::select! {
            r = listening.connect() => r,
            _ = stopped(&mut stop) => break,
        };
        if connected.is_ok() {
            sessions.spawn(serve(listening, token.clone(), server.clone(), stop.clone(), permit));
        }
    }
    // Sessions see the same stop signal; wait so the pipe is really closed when stop returns.
    while sessions.join_next().await.is_some() {}
}

fn error_line(id: Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

async fn serve(
    pipe: NamedPipeServer,
    token: Arc<String>,
    server: Arc<Server>,
    mut stop: watch::Receiver<bool>,
    _permit: OwnedSemaphorePermit,
) {
    let (read, mut write) = tokio::io::split(pipe);
    let mut reader = BufReader::new(read);

    let hello = tokio::select! {
        h = tokio::time::timeout(HELLO_TIMEOUT, wire::read_line(&mut reader, wire::MAX_HELLO)) => h,
        _ = stopped(&mut stop) => return,
    };
    let Ok(Ok(Ok(Some(line)))) = hello else { return };
    let Ok(hello) = serde_json::from_str::<Hello>(&line) else { return };
    // A wrong token gets no answer at all.
    if !wire::same_token(&hello.token, &token) {
        return;
    }
    let app_version = server.version().to_string();
    let reply = if hello.hello == WIRE_VERSION {
        HelloReply { ok: true, app_version, error: None }
    } else {
        HelloReply { ok: false, app_version, error: Some("version".into()) }
    };
    let ok = reply.ok;
    let mut out = serde_json::to_string(&reply).unwrap_or_default();
    out.push('\n');
    if write.write_all(out.as_bytes()).await.is_err() || !ok {
        return;
    }

    let mut session = Session::default();
    let mut window = tokio::time::Instant::now();
    let mut count = 0u32;
    loop {
        let line = tokio::select! {
            l = wire::read_line(&mut reader, wire::MAX_LINE) => l,
            _ = stopped(&mut stop) => return,
        };
        let line = match line {
            Ok(Ok(Some(line))) => line,
            _ => return, // closed, too long, not UTF-8 or broken
        };

        count += 1;
        if count > RATE_PER_SECOND {
            tokio::time::sleep_until(window + Duration::from_secs(1)).await;
        }
        if window.elapsed() >= Duration::from_secs(1) {
            window = tokio::time::Instant::now();
            count = 1;
        }

        let answer = match tokio::time::timeout(CALL_TIMEOUT, server.handle(&mut session, &line)).await {
            Ok(answer) => answer,
            Err(_) => {
                let id = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("id").cloned());
                id.map(|id| error_line(id, -32001, "Self Manager took too long to answer"))
            }
        };
        if let Some(mut answer) = answer {
            answer.push('\n');
            if write.write_all(answer.as_bytes()).await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
