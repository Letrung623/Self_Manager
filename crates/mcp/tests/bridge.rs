use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use self_manager_mcp::bridge::{self, Connector, Link};

/// A pretend app: answers every request with the method it got.
#[derive(Default)]
struct FakeApp {
    open: bool,
    /// Breaks the current connection after this many more exchanges.
    break_after: Option<usize>,
    seen: Vec<Value>,
    connects: usize,
}

struct FakeLink(Arc<Mutex<FakeApp>>);

impl Link for FakeLink {
    fn exchange<'a>(
        &'a mut self,
        line: &'a str,
        wait: bool,
    ) -> Pin<Box<dyn Future<Output = std::io::Result<Option<String>>> + Send + 'a>> {
        Box::pin(async move {
            let mut app = self.0.lock().unwrap();
            if !app.open {
                return Ok(None);
            }
            if let Some(n) = app.break_after {
                if n == 0 {
                    app.break_after = None;
                    return Ok(None);
                }
                app.break_after = Some(n - 1);
            }
            let msg: Value = serde_json::from_str(line).unwrap();
            app.seen.push(msg.clone());
            if !wait {
                return Ok(None);
            }
            Ok(Some(json!({ "jsonrpc": "2.0", "id": msg["id"], "result": { "method": msg["method"] } }).to_string()))
        })
    }
}

struct FakeConnector(Arc<Mutex<FakeApp>>);

impl Connector for FakeConnector {
    type L = FakeLink;
    fn connect<'a>(&'a mut self) -> Pin<Box<dyn Future<Output = Result<FakeLink, String>> + Send + 'a>> {
        Box::pin(async move {
            let mut app = self.0.lock().unwrap();
            if !app.open {
                return Err("Self Manager chưa mở".into());
            }
            app.connects += 1;
            Ok(FakeLink(self.0.clone()))
        })
    }
}

/// Feeds `lines` to the bridge and returns what it printed, one JSON value per line.
async fn run(app: &Arc<Mutex<FakeApp>>, lines: &[Value]) -> Vec<Value> {
    let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let mut output = Vec::new();
    bridge::run(input.as_bytes(), &mut output, FakeConnector(app.clone())).await.unwrap();
    String::from_utf8(output).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn initialize() -> Value {
    json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "Claude Desktop", "version": "1" } } })
}

#[tokio::test]
async fn with_the_app_closed_it_still_answers_and_explains() {
    let app = Arc::new(Mutex::new(FakeApp::default()));
    let out = run(&app, &[
        initialize(),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "list_tasks" } }),
    ]).await;
    assert_eq!(out.len(), 4, "{out:?}");
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(out[0]["result"]["capabilities"]["tools"]["listChanged"], true);
    assert!(out[0]["result"]["instructions"].as_str().unwrap().contains("not open"));
    assert_eq!(out[1]["result"]["tools"], json!([]));
    assert_eq!(out[2]["result"], json!({}));
    assert_eq!(out[3]["id"], 3);
    assert!(out[3]["error"]["message"].as_str().unwrap().contains("chưa mở"));
}

#[tokio::test]
async fn a_late_app_gets_the_replayed_initialize_and_a_list_changed_notice() {
    let app = Arc::new(Mutex::new(FakeApp::default()));
    let lines = [initialize(), json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })];
    let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
    // The app opens after the bridge has read the first line.
    let input = tokio::io::BufReader::new(SlowInput::new(input, app.clone()));
    let mut output = Vec::new();
    bridge::run(input, &mut output, FakeConnector(app.clone())).await.unwrap();
    let out: Vec<Value> = String::from_utf8(output).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(out.len(), 3, "{out:?}");
    assert!(out[0]["result"]["instructions"].as_str().unwrap().contains("not open"));
    assert_eq!(out[1]["method"], "notifications/tools/list_changed");
    assert_eq!(out[2]["result"]["method"], "tools/list");
    let seen = &app.lock().unwrap().seen;
    assert_eq!(seen[0]["method"], "initialize");
    assert_eq!(seen[0]["id"], "bridge-init");
    assert_eq!(seen[0]["params"]["clientInfo"]["name"], "Claude Desktop");
}

#[tokio::test]
async fn a_broken_connection_is_replaced_once() {
    let app = Arc::new(Mutex::new(FakeApp { open: true, ..Default::default() }));
    let out = run(&app, &[initialize(), json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })]).await;
    assert_eq!(out[1]["result"]["method"], "tools/list");
    assert_eq!(app.lock().unwrap().connects, 1);

    app.lock().unwrap().break_after = Some(1);
    let out = run(&app, &[initialize(), json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })]).await;
    assert_eq!(out[1]["result"]["method"], "tools/list", "{out:?}");
    assert_eq!(app.lock().unwrap().connects, 3, "one fresh run plus one reconnect");
}

/// Input that opens the fake app after the first line has been read.
struct SlowInput {
    data: Vec<u8>,
    pos: usize,
    app: Arc<Mutex<FakeApp>>,
}

impl SlowInput {
    fn new(data: String, app: Arc<Mutex<FakeApp>>) -> Self {
        Self { data: data.into_bytes(), pos: 0, app }
    }
}

impl tokio::io::AsyncRead for SlowInput {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        if self.pos > 0 {
            self.app.lock().unwrap().open = true;
        }
        let rest = &self.data[self.pos..];
        let end = rest.iter().position(|b| *b == b'\n').map_or(rest.len(), |i| i + 1);
        let n = end.min(buf.remaining());
        buf.put_slice(&rest[..n]);
        self.pos += n;
        std::task::Poll::Ready(Ok(()))
    }
}

#[cfg(windows)]
mod real_pipe {
    use std::process::Stdio;

    use serde_json::{json, Value};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::windows::named_pipe::ServerOptions;

    use self_manager_mcp::endpoint::{self, Endpoint};
    use self_manager_mcp::security::{self, OwnerOnly};
    use self_manager_mcp::wire::{self, Hello, HelloReply, WIRE_VERSION};

    /// Runs the real `self-manager-mcp.exe` against a pretend app on a real owner-only pipe.
    #[tokio::test]
    async fn the_bridge_program_relays_over_the_pipe() {
        let dir = tempfile::tempdir().unwrap();
        let owner = OwnerOnly::new().unwrap();
        let pipe = endpoint::pipe_path(&wire::random_hex(16).unwrap());
        let token = wire::new_token().unwrap();
        let mut attrs = owner.attributes();
        let server = unsafe {
            ServerOptions::new()
                .first_pipe_instance(true)
                .create_with_security_attributes_raw(&pipe, &mut attrs as *mut _ as *mut _)
                .unwrap()
        };
        let ep = Endpoint { version: WIRE_VERSION, pipe: pipe.clone(), token: token.clone(), pid: std::process::id() };
        security::write_owner_only(&endpoint::file_in(dir.path()), &serde_json::to_vec(&ep).unwrap()).unwrap();

        let app = tokio::spawn(async move {
            server.connect().await.unwrap();
            let (r, mut w) = tokio::io::split(server);
            let mut r = BufReader::new(r);
            let hello: Hello = serde_json::from_str(&wire::read_line(&mut r, 4096).await.unwrap().unwrap().unwrap()).unwrap();
            assert!(wire::same_token(&hello.token, &token));
            let ok = HelloReply { ok: true, app_version: "test".into(), error: None };
            w.write_all(format!("{}\n", serde_json::to_string(&ok).unwrap()).as_bytes()).await.unwrap();
            let mut methods = Vec::new();
            while let Ok(Ok(Some(line))) = wire::read_line(&mut r, wire::MAX_LINE).await {
                let msg: Value = serde_json::from_str(&line).unwrap();
                methods.push(msg["method"].as_str().unwrap().to_string());
                if let Some(id) = msg.get("id") {
                    let answer = json!({ "jsonrpc": "2.0", "id": id, "result": { "echo": msg["method"] } });
                    w.write_all(format!("{answer}\n").as_bytes()).await.unwrap();
                }
            }
            methods
        });

        let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_self-manager-mcp"))
            .arg("--data-dir")
            .arg(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
        for msg in [
            json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        ] {
            stdin.write_all(format!("{msg}\n").as_bytes()).await.unwrap();
        }
        let first: Value = serde_json::from_str(&stdout.next_line().await.unwrap().unwrap()).unwrap();
        let second: Value = serde_json::from_str(&stdout.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(first["result"]["echo"], "initialize");
        assert_eq!(second["id"], 1);
        assert_eq!(second["result"]["echo"], "tools/list");
        drop(stdin);
        assert!(child.wait().await.unwrap().success(), "exits when stdin closes");
        assert_eq!(app.await.unwrap(), ["initialize", "notifications/initialized", "tools/list"]);
    }
}
