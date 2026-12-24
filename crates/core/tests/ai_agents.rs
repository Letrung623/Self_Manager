use std::sync::Arc;

use self_manager_core::error::ErrorCode;
use self_manager_core::platform::{FakeAgents, Platform};
use self_manager_core::service::CoreService;
use serde_json::{json, Value};

async fn service() -> (CoreService, Arc<FakeAgents>) {
    let (mut plat, ..) = Platform::fake_windows();
    let agents = Arc::new(FakeAgents::default());
    plat.agents = agents.clone();
    (CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap(), agents)
}

fn png(dir: &std::path::Path) -> String {
    let path = dir.join("tkb.png");
    image::RgbImage::from_pixel(800, 500, image::Rgb([250, 250, 250])).save(&path).unwrap();
    path.to_string_lossy().into_owned()
}

fn rows() -> String {
    json!({ "rows": [
        { "weekday": "Thứ 3", "start": "09:00", "end": "10:30", "subject": "Giải tích", "room": "A2" }
    ]})
    .to_string()
}

fn claude_init(tools: Value) -> String {
    json!({"type": "system", "subtype": "init", "tools": tools, "mcp_servers": []}).to_string()
}

fn acp_init(image: bool) -> String {
    json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": image}}}})
    .to_string()
}

fn sent(agents: &FakeAgents, run: usize) -> Vec<Value> {
    agents.runs.lock().unwrap()[run].2.iter().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[tokio::test]
async fn scan_lists_only_programs_already_installed() {
    let (svc, agents) = service().await;
    agents.install("claude", "C:\\Users\\me\\.local\\bin\\claude.exe");
    agents.install("gemini", "C:\\npm\\gemini.cmd");
    agents.script(&["Loaded cached credentials.", &acp_init(true)]);

    let found = svc.ai_agents().await.unwrap();
    assert!(found.supported_here);
    let usable: Vec<_> = found.agents.iter().filter(|a| a.usable).map(|a| a.id.as_str()).collect();
    assert_eq!(usable, ["claude", "gemini"]);
    assert!(found.agents.iter().filter(|a| !a.installed).all(|a| !a.usable));

    let runs = agents.runs.lock().unwrap().clone();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].0, "C:\\npm\\gemini.cmd");
    assert_eq!(runs[0].1, ["--acp"]);
    let init: Value = serde_json::from_str(&runs[0].2[0]).unwrap();
    assert_eq!(init["method"], "initialize");
    assert_eq!(init["params"]["clientCapabilities"]["terminal"], false);
    assert_eq!(init["params"]["clientCapabilities"]["fs"]["readTextFile"], false);
}

#[tokio::test]
async fn choosing_an_agent_tells_open_pages() {
    let (mut plat, .., events) = Platform::fake_windows();
    let agents = Arc::new(FakeAgents::default());
    plat.agents = agents.clone();
    let svc = CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap();
    agents.install("claude", "C:\\claude.exe");
    let changes = || events.events.lock().unwrap().iter().filter(|e| e.0 == "data_changed").count();

    let before = changes();
    svc.ai_choose_agent(Some("claude")).await.unwrap();
    assert_eq!(changes(), before + 1);
    svc.ai_choose_agent(None).await.unwrap();
    assert_eq!(changes(), before + 2);
}

#[tokio::test]
async fn claude_code_reads_the_picture_without_tools() {
    let (svc, agents) = service().await;
    agents.install("claude", "C:\\claude.exe");
    let status = svc.ai_choose_agent(Some("claude")).await.unwrap();
    assert_eq!(status.agent.as_deref(), Some("claude"));
    assert_eq!(status.agent_name.as_deref(), Some("Claude Code"));

    agents.script(&[
        &claude_init(json!([])),
        &json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "..."}]}}).to_string(),
        &json!({"type": "result", "is_error": false, "result": format!("Here it is:\n{}", rows())}).to_string(),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let r = svc.timetable_import_agent(&png(dir.path())).await.unwrap();
    assert!(!r.timetable.is_active);
    assert_eq!(r.events.len(), 1);
    assert_eq!(r.events[0].start.as_deref(), Some("09:00"));

    let runs = agents.runs.lock().unwrap().clone();
    let args = &runs[0].1;
    let tools = args.iter().position(|a| a == "--tools").unwrap();
    assert_eq!(args[tools + 1], "");
    assert!(args.iter().any(|a| a == "--restricted"));
    let msg: Value = serde_json::from_str(&runs[0].2[0]).unwrap();
    assert_eq!(msg["message"]["content"][0]["source"]["media_type"], "image/jpeg");
}

#[tokio::test]
async fn claude_code_with_tools_is_stopped() {
    let (svc, agents) = service().await;
    agents.install("claude", "C:\\claude.exe");
    svc.ai_choose_agent(Some("claude")).await.unwrap();
    agents.script(&[
        &claude_init(json!(["Bash", "WebFetch"])),
        &json!({"type": "result", "is_error": false, "result": rows()}).to_string(),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let e = svc.timetable_import_agent(&png(dir.path())).await.unwrap_err();
    assert_eq!(e.details.reason, "agent_used_tool");
    assert!(svc.timetable_list().await.unwrap().is_empty());
}

#[tokio::test]
async fn acp_permission_is_refused_and_the_answer_is_checked() {
    let (svc, agents) = service().await;
    agents.install("gemini", "C:\\gemini.cmd");
    agents.script(&[&acp_init(true)]);
    svc.ai_choose_agent(Some("gemini")).await.unwrap();

    let chunk = |t: &str| {
        json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1",
            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": t}}}})
        .to_string()
    };
    let answer = rows();
    let (a, b) = answer.split_at(20);
    agents.script(&[
        &acp_init(true),
        &json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}).to_string(),
        &json!({"jsonrpc": "2.0", "id": "p1", "method": "session/request_permission", "params": {
            "sessionId": "s1", "toolCall": {"toolCallId": "t1"},
            "options": [
                {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
                {"optionId": "no", "name": "Reject", "kind": "reject_once"}
            ]}})
        .to_string(),
        &json!({"jsonrpc": "2.0", "id": "f1", "method": "fs/read_text_file", "params": {"path": "C:\\secret.txt"}})
            .to_string(),
        &chunk(a),
        &chunk(b),
        &json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}).to_string(),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let r = svc.timetable_import_agent(&png(dir.path())).await.unwrap();
    assert_eq!(r.events.len(), 1);

    let lines = sent(&agents, 1);
    assert_eq!(lines[1]["method"], "session/new");
    assert_eq!(lines[1]["params"]["mcpServers"], json!([]));
    assert_eq!(lines[2]["params"]["prompt"][0]["type"], "image");
    let permission = lines.iter().find(|l| l["id"] == "p1").unwrap();
    assert_eq!(permission["result"]["outcome"]["optionId"], "no");
    let file = lines.iter().find(|l| l["id"] == "f1").unwrap();
    assert!(file.get("error").is_some());
}

#[tokio::test]
async fn acp_tool_call_stops_the_run() {
    let (svc, agents) = service().await;
    agents.install("opencode", "C:\\opencode.exe");
    agents.script(&[&acp_init(true)]);
    svc.ai_choose_agent(Some("opencode")).await.unwrap();
    agents.script(&[
        &acp_init(true),
        &json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}).to_string(),
        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1",
            "update": {"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "fetch"}}})
        .to_string(),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let e = svc.timetable_import_agent(&png(dir.path())).await.unwrap_err();
    assert_eq!(e.details.reason, "agent_used_tool");
}

#[tokio::test]
async fn programs_that_cannot_read_pictures_or_are_gone_are_refused() {
    let (svc, agents) = service().await;
    agents.install("goose", "C:\\goose.exe");
    agents.script(&[&acp_init(false)]);
    let e = svc.ai_choose_agent(Some("goose")).await.unwrap_err();
    assert_eq!(e.details.reason, "agent_no_images");
    assert_eq!(svc.ai_status().await.unwrap().agent, None);

    let e = svc.ai_choose_agent(Some("claude")).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    let e = svc.ai_choose_agent(Some("npx")).await.unwrap_err();
    assert_eq!(e.details.reason, "unknown_agent");

    let dir = tempfile::tempdir().unwrap();
    let e = svc.timetable_import_agent(&png(dir.path())).await.unwrap_err();
    assert_eq!(e.details.reason, "agent_not_chosen");
}

#[tokio::test]
async fn a_phone_has_no_installed_programs() {
    let (plat, ..) = Platform::fake_windows();
    let svc = CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap();
    let found = svc.ai_agents().await.unwrap();
    assert!(!found.supported_here);
    assert!(found.agents.iter().all(|a| !a.installed));
    assert!(!svc.ai_status().await.unwrap().agents_here);
}
