use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ClientOptions;

use self_manager_core::platform::Platform;
use self_manager_core::service::CoreService;
use self_manager_mcp::client::{self, ConnectError, Connection};
use self_manager_mcp::endpoint::{self, Endpoint};
use self_manager_mcp::security;
use self_manager_mcp::wire;

use super::{create_pipe, McpHost, MAX_CONNECTIONS};
use crate::mcp::NoObserver;

async fn host() -> (McpHost, tempfile::TempDir) {
    let (plat, ..) = Platform::fake_windows();
    let svc = Arc::new(CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap());
    let dir = tempfile::tempdir().unwrap();
    (McpHost::new(dir.path(), svc, Arc::new(NoObserver)), dir)
}

async fn ask(conn: &mut Connection, msg: Value) -> Option<Value> {
    let mut line = msg.to_string();
    line.push('\n');
    conn.writer.write_all(line.as_bytes()).await.ok()?;
    let answer = tokio::time::timeout(Duration::from_secs(5), wire::read_line(&mut conn.reader, wire::MAX_LINE))
        .await
        .ok()?
        .ok()?
        .ok()??;
    serde_json::from_str(&answer).ok()
}

fn tools_list() -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })
}

#[tokio::test]
async fn a_bridge_with_the_token_can_use_the_tools() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let mut conn = client::connect(dir.path(), "test").await.unwrap();
    assert_eq!(conn.app_version, env!("CARGO_PKG_VERSION"));
    let answer = ask(&mut conn, tools_list()).await.unwrap();
    assert!(answer["result"]["tools"].as_array().unwrap().len() > 30);
    host.stop().await;
}

#[tokio::test]
async fn the_file_and_the_pipe_admit_only_this_user() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let sid = security::current_user_sid().unwrap();
    let file = endpoint::file_in(dir.path());
    assert_eq!(security::file_dacl(&file).unwrap(), format!("D:P(A;;FA;;;{sid})"));

    let ep = endpoint::read(dir.path()).unwrap();
    assert!(ep.pipe.starts_with(r"\\.\pipe\self-manager-mcp-") && ep.pipe.len() > 40, "{}", ep.pipe);
    assert_eq!(ep.token.len(), 64);
    assert_eq!(ep.pid, std::process::id());
    let pipe = ClientOptions::new().open(&ep.pipe).unwrap();
    assert_eq!(security::handle_dacl(pipe.as_raw_handle() as _).unwrap(), format!("D:P(A;;FA;;;{sid})"));
    drop(pipe);
    host.stop().await;
}

#[tokio::test]
async fn nobody_else_can_take_the_pipe_name() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let ep = endpoint::read(dir.path()).unwrap();
    let owner = security::OwnerOnly::new().unwrap();
    assert!(create_pipe(&ep.pipe, &owner, true).is_err(), "a second first instance must fail");
    host.stop().await;
}

#[tokio::test]
async fn a_wrong_token_gets_no_answer() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let real = endpoint::read(dir.path()).unwrap();
    let fake_dir = tempfile::tempdir().unwrap();
    let fake = Endpoint { token: wire::new_token().unwrap(), ..real };
    std::fs::write(endpoint::file_in(fake_dir.path()), serde_json::to_vec(&fake).unwrap()).unwrap();
    assert!(matches!(client::connect(fake_dir.path(), "test").await, Err(ConnectError::Refused)));
    // The real token still works afterwards.
    assert!(client::connect(dir.path(), "test").await.is_ok());
    host.stop().await;
}

#[tokio::test]
async fn another_wire_version_is_told_to_update() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let ep = endpoint::read(dir.path()).unwrap();
    let pipe = ClientOptions::new().open(&ep.pipe).unwrap();
    let (read, mut write) = tokio::io::split(pipe);
    let mut reader = BufReader::new(read);
    let hello = json!({ "hello": 99, "token": ep.token, "bridge_version": "9.9.9" });
    write.write_all(format!("{hello}\n").as_bytes()).await.unwrap();
    let line = wire::read_line(&mut reader, wire::MAX_HELLO).await.unwrap().unwrap().unwrap();
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"], "version");
    assert_eq!(wire::read_line(&mut reader, wire::MAX_HELLO).await.ok().and_then(|r| r.ok()).flatten(), None, "then closed");
    host.stop().await;
}

#[tokio::test]
async fn stopping_cuts_bridges_off_and_removes_the_file() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let mut conn = client::connect(dir.path(), "test").await.unwrap();
    host.stop().await;
    assert!(!endpoint::file_in(dir.path()).exists());
    assert!(ask(&mut conn, tools_list()).await.is_none(), "the old connection is closed");
    assert!(matches!(client::connect(dir.path(), "test").await, Err(ConnectError::NotRunning)));
}

#[tokio::test]
async fn a_new_key_cuts_off_the_old_one() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let old = endpoint::read(dir.path()).unwrap();
    let mut conn = client::connect(dir.path(), "test").await.unwrap();
    host.start().await.unwrap();
    let new = endpoint::read(dir.path()).unwrap();
    assert_ne!(old.token, new.token);
    assert_ne!(old.pipe, new.pipe);
    assert!(ask(&mut conn, tools_list()).await.is_none());
    let mut fresh = client::connect(dir.path(), "test").await.unwrap();
    assert!(ask(&mut fresh, tools_list()).await.is_some());
    host.stop().await;
}

#[tokio::test]
async fn at_most_four_bridges_at_once() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let mut open = Vec::new();
    for _ in 0..MAX_CONNECTIONS {
        open.push(client::connect(dir.path(), "test").await.unwrap());
    }
    assert!(matches!(client::connect(dir.path(), "test").await, Err(ConnectError::Busy)));
    drop(open.pop());
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(client::connect(dir.path(), "test").await.is_ok(), "a freed slot can be used again");
    host.stop().await;
}

#[tokio::test]
async fn an_over_long_line_closes_the_connection() {
    let (host, dir) = host().await;
    host.start().await.unwrap();
    let mut conn = client::connect(dir.path(), "test").await.unwrap();
    let huge = format!("{{\"x\":\"{}\"}}\n", "a".repeat(wire::MAX_LINE + 10));
    let _ = conn.writer.write_all(huge.as_bytes()).await;
    assert!(ask(&mut conn, tools_list()).await.is_none());
    host.stop().await;
}

#[tokio::test]
async fn the_switch_is_on_by_default_and_remembered() {
    let (host, dir) = host().await;
    assert!(host.enabled().await.unwrap());
    host.set_enabled(false).await.unwrap();
    assert!(!host.enabled().await.unwrap());
    host.start_if_enabled().await.unwrap();
    assert!(!host.is_running().await);
    assert!(!endpoint::file_in(dir.path()).exists());
    host.set_enabled(true).await.unwrap();
    assert!(host.is_running().await);
    assert!(endpoint::file_in(dir.path()).exists());
    host.remove_endpoint_now();
    assert!(!endpoint::file_in(dir.path()).exists());
    host.stop().await;
}
