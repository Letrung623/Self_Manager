use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use self_manager_core::platform::Platform;
use self_manager_core::service::CoreService;

use super::tools::{Effect, Tool, TOOLS};
use self_manager_core::error::AppResult;

use super::{Dialog, Server, Session, Ui, PROTOCOL_VERSIONS};

#[derive(Default)]
struct Calls(Mutex<Vec<(String, &'static str, bool)>>, Mutex<Vec<(String, Dialog)>>);

impl Ui for Calls {
    fn tool_called(&self, client: &str, tool: &'static Tool, ok: bool) {
        self.0.lock().unwrap().push((client.to_string(), tool.name, ok));
    }

    fn open_dialog(&self, client: &str, dialog: Dialog) -> AppResult<()> {
        self.1.lock().unwrap().push((client.to_string(), dialog));
        Ok(())
    }
}

async fn server() -> (Server, Arc<CoreService>, Arc<Calls>) {
    let (plat, ..) = Platform::fake_windows();
    let svc = Arc::new(CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap());
    let calls = Arc::new(Calls::default());
    (Server::new(svc.clone(), calls.clone(), "9.9.9"), svc, calls)
}

async fn send(server: &Server, session: &mut Session, msg: Value) -> Value {
    let line = server.handle(session, &msg.to_string()).await.expect("expected an answer");
    serde_json::from_str(&line).unwrap()
}

async fn call(server: &Server, name: &str, arguments: Value) -> Value {
    let mut session = Session::new(Some("Claude".into()));
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": name, "arguments": arguments } });
    send(server, &mut session, msg).await
}

fn ok(answer: &Value) -> &Value {
    assert_eq!(answer["result"]["isError"], false, "tool failed: {answer}");
    &answer["result"]["structuredContent"]
}

fn failed_reason(answer: &Value) -> String {
    assert_eq!(answer["result"]["isError"], true, "tool should fail: {answer}");
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    text.rsplit("reason: ").next().unwrap().trim_end_matches(')').to_string()
}

const DAY_MS: i64 = 24 * 3600 * 1000;

async fn now_ms(server: &Server) -> i64 {
    ok(&call(server, "get_current_time", json!({})).await)["now_ms"].as_i64().unwrap()
}

#[test]
fn the_tool_list_is_exactly_the_approved_one() {
    let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
    assert_eq!(
        names,
        [
            "get_current_time",
            "list_tasks", "add_task", "update_task", "move_task", "complete_task", "restore_task",
            "delete_task", "serve_penalty",
            "get_pomodoro", "add_small_task", "update_small_task", "set_small_task_done",
            "undo_last_tick", "reorder_small_task", "delete_small_task", "start_timer",
            "select_timer_part", "pause_timer", "reset_timer_phase",
            "list_timetables", "get_timetable", "get_week", "create_timetable", "rename_timetable",
            "activate_timetable", "delete_timetable", "save_event", "delete_event", "list_categories",
            "save_category", "delete_category",
            "list_roadmap", "save_roadmap_item", "place_roadmap_item", "delete_roadmap_item",
            "list_goals", "save_goal", "set_goal_achieved", "goal_to_task", "delete_goal",
            "get_settings", "update_settings",
            "ask_user_to_save_backup", "ask_user_to_restore_backup", "ask_user_to_save_error_report",
            "ask_user_to_import_timetable_file",
        ]
    );
}

#[test]
fn no_tool_reaches_a_forbidden_area() {
    for tool in TOOLS {
        for word in ["diary", "pin", "ai_", "agent", "pair", "sync", "device", "mcp", "link"] {
            assert!(!tool.name.contains(word), "{} mentions {word}", tool.name);
        }
        let schema = tool.input_schema();
        if let Effect::Dialog(_) = tool.effect {
            // Backups, the error report and file import only open the app's dialog, with nothing to pass.
            assert!(tool.name.starts_with("ask_user_to_"), "{}", tool.name);
            assert_eq!(schema["properties"], json!({}), "{} takes arguments", tool.name);
            continue;
        }
        for word in ["backup", "import", "error", "export"] {
            assert!(!tool.name.contains(word), "{} mentions {word}", tool.name);
        }
        for key in schema["properties"].as_object().unwrap().keys() {
            for word in ["pin", "password", "recovery", "key", "path", "source", "destination", "first_launch"] {
                assert!(!key.contains(word), "{} takes {key}", tool.name);
            }
        }
    }
}

#[test]
fn every_schema_compiles_and_deletes_are_marked() {
    for tool in TOOLS {
        let schema = tool.input_schema();
        assert_eq!(schema["type"], "object", "{}", tool.name);
        assert_eq!(schema["additionalProperties"], false, "{}", tool.name);
        jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{}: {e}", tool.name));
        let listing = tool.listing();
        assert_eq!(listing["annotations"]["destructiveHint"], tool.name.starts_with("delete_"), "{}", tool.name);
        assert_eq!(listing["annotations"]["readOnlyHint"], tool.effect == Effect::Read, "{}", tool.name);
    }
}

#[tokio::test]
async fn every_listed_tool_has_a_handler() {
    let (server, ..) = server().await;
    for tool in TOOLS {
        let answer = call(&server, tool.name, json!({ "unexpected_field": 1 })).await;
        assert!(answer.get("error").is_none(), "{}: {answer}", tool.name);
        assert_eq!(failed_reason(&answer), "invalid_arguments", "{}", tool.name);
    }
}

#[tokio::test]
async fn initialize_agrees_on_a_version_and_remembers_the_client() {
    let (server, ..) = server().await;
    let mut session = Session::default();
    let answer = send(&server, &mut session, json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "Claude Desktop", "version": "1" } } })).await;
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(answer["result"]["serverInfo"]["name"], "self-manager");
    assert_eq!(answer["result"]["serverInfo"]["version"], "9.9.9");
    assert!(answer["result"]["capabilities"]["tools"].is_object());
    assert_eq!(session.client_name(), "Claude Desktop");

    let answer = send(&server, &mut session, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "1999-01-01" } })).await;
    assert_eq!(answer["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
}

#[tokio::test]
async fn json_rpc_edges() {
    let (server, ..) = server().await;
    let mut session = Session::default();
    let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
    assert!(server.handle(&mut session, &initialized).await.is_none());

    let answer: Value = serde_json::from_str(&server.handle(&mut session, "{not json").await.unwrap()).unwrap();
    assert_eq!(answer["error"]["code"], -32700);
    assert_eq!(answer["id"], Value::Null);

    let answer: Value = serde_json::from_str(&server.handle(&mut session, "[]").await.unwrap()).unwrap();
    assert_eq!(answer["error"]["code"], -32600);

    let answer = send(&server, &mut session, json!({ "jsonrpc": "2.0", "id": "a", "method": "resources/list" })).await;
    assert_eq!(answer["error"]["code"], -32601);
    assert_eq!(answer["id"], "a");

    let answer = send(&server, &mut session, json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" })).await;
    assert_eq!(answer["result"], json!({}));

    let answer = send(&server, &mut session, json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" })).await;
    assert_eq!(answer["result"]["tools"].as_array().unwrap().len(), TOOLS.len());
}

#[tokio::test]
async fn unknown_and_forbidden_tools_are_refused() {
    let (server, _, calls) = server().await;
    for name in ["diary_get", "diary.get", "backup_export", "ai_save", "pair_offer", "task_open_link", "settings.update", ""] {
        let answer = call(&server, name, json!({})).await;
        assert_eq!(answer["error"]["code"], -32602, "{name}: {answer}");
    }
    assert!(calls.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn add_task_places_it_or_adds_nothing() {
    let (server, _, calls) = server().await;
    let now = now_ms(&server).await;

    let task = ok(&call(&server, "add_task", json!({ "title": "Nộp báo cáo", "quadrant": "important", "due_at": now + 10 * DAY_MS })).await).clone();
    assert_eq!(task["quadrant"], "important");

    let soon = ok(&call(&server, "add_task", json!({ "title": "Gửi CV", "quadrant": "minor", "due_at": now + DAY_MS })).await).clone();
    assert_eq!(soon["quadrant"], "deadline", "3-day rule still applies");

    let answer = call(&server, "add_task", json!({ "title": "Không hạn", "quadrant": "important" })).await;
    failed_reason(&answer);
    assert_eq!(failed_reason(&call(&server, "add_task", json!({ "title": "Quá hạn", "quadrant": "important", "due_at": now - DAY_MS })).await), "due_in_past");
    let list = ok(&call(&server, "list_tasks", json!({})).await).clone();
    assert_eq!(list["inbox"].as_array().unwrap().len(), 0, "refused adds leave nothing behind");
    assert_eq!(list["important"][0]["title"], "Nộp báo cáo");

    let seen = calls.0.lock().unwrap();
    assert!(seen.iter().any(|(client, tool, ok)| client == "Claude" && *tool == "add_task" && !ok));
}

#[tokio::test]
async fn update_task_changes_only_given_fields() {
    let (server, ..) = server().await;
    let task = ok(&call(&server, "add_task", json!({ "title": "Đọc sách" })).await).clone();
    let id = task["id"].as_str().unwrap();

    let updated = ok(&call(&server, "update_task", json!({ "id": id, "note": "chương 3" })).await).clone();
    assert_eq!(updated["title"], "Đọc sách");
    assert_eq!(updated["note"], "chương 3");

    let cleared = ok(&call(&server, "update_task", json!({ "id": id, "note": null })).await).clone();
    assert_eq!(cleared["note"], Value::Null);

    assert_eq!(failed_reason(&call(&server, "update_task", json!({ "note": "x" })).await), "invalid_arguments");
    assert_eq!(failed_reason(&call(&server, "update_task", json!({ "id": id, "quadrant": "deadline" })).await), "invalid_arguments");
}

#[tokio::test]
async fn complete_restore_and_delete_a_task() {
    let (server, ..) = server().await;
    let now = now_ms(&server).await;
    let task = ok(&call(&server, "add_task", json!({ "title": "Gọi điện", "quadrant": "important", "due_at": now + 7 * DAY_MS })).await).clone();
    let id = task["id"].as_str().unwrap();

    assert!(ok(&call(&server, "complete_task", json!({ "id": id })).await)["completed_at"].is_i64());
    assert_eq!(ok(&call(&server, "restore_task", json!({ "id": id })).await)["quadrant"], "important");
    ok(&call(&server, "delete_task", json!({ "id": id })).await);
    let list = ok(&call(&server, "list_tasks", json!({})).await).clone();
    assert_eq!(list["important"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn pomodoro_tools() {
    let (server, ..) = server().await;
    let list = ok(&call(&server, "add_small_task", json!({ "title": "Uống nước" })).await).clone();
    let id = list["items"][0]["id"].as_str().unwrap();
    ok(&call(&server, "set_small_task_done", json!({ "id": id, "done": true })).await);
    let state = ok(&call(&server, "get_pomodoro", json!({})).await).clone();
    assert_eq!(state["small_tasks"]["done"], 1);
    assert!(state["timer"]["status"].is_string());
    let prep = ok(&call(&server, "select_timer_part", json!({ "part": "prep" })).await).clone();
    assert_eq!((&prep["status"], &prep["phase"]), (&json!("waiting"), &json!("prep")));
    ok(&call(&server, "start_timer", json!({})).await);
    ok(&call(&server, "pause_timer", json!({})).await);
    let after = ok(&call(&server, "delete_small_task", json!({ "id": id })).await).clone();
    assert_eq!(after["total"], 0);
}

#[tokio::test]
async fn timetable_tools() {
    let (server, ..) = server().await;
    let tt = ok(&call(&server, "create_timetable", json!({ "name": "HK2" })).await).clone();
    let tt_id = tt["id"].as_str().unwrap();
    let cat = ok(&call(&server, "save_category", json!({ "name": "Học", "color": 2 })).await).clone();
    let cat_id = cat["id"].as_str().unwrap();
    ok(&call(&server, "save_event", json!({ "timetable_id": tt_id, "category_id": cat_id, "weekday": 1, "start": "08:00", "end": "09:30" })).await);
    let got = ok(&call(&server, "get_timetable", json!({ "id": tt_id })).await).clone();
    assert_eq!(got["events"].as_array().unwrap().len(), 1, "{got}");
    assert_eq!(failed_reason(&call(&server, "save_event", json!({ "timetable_id": tt_id, "category_id": cat_id, "weekday": 8, "start": "08:00", "end": "09:30" })).await), "invalid_weekday");
    ok(&call(&server, "delete_timetable", json!({ "id": tt_id })).await);
}

#[tokio::test]
async fn timetable_changes_leave_an_undo_and_failures_do_not() {
    let (server, svc, _) = server().await;
    let tt = ok(&call(&server, "create_timetable", json!({ "name": "HK2" })).await).clone();
    let tt_id = tt["id"].as_str().unwrap();
    let cat = ok(&call(&server, "save_category", json!({ "name": "Học", "color": 2 })).await).clone();
    failed_reason(&call(&server, "save_event", json!({ "timetable_id": tt_id, "category_id": cat["id"], "weekday": 9, "start": "08:00", "end": "09:00" })).await);
    let undos = svc.ai_undo_list().await.unwrap();
    let actions: Vec<&str> = undos.iter().map(|u| u.action.as_str()).collect();
    assert_eq!(actions, ["save_category", "create_timetable"], "the failed save_event left none");
    assert!(undos.iter().all(|u| u.client == "Claude"));
    assert_eq!(undos[1].timetable_name.as_deref(), Some("HK2"));
    // Non-timetable tools leave none.
    ok(&call(&server, "add_task", json!({ "title": "Việc" })).await);
    assert_eq!(svc.ai_undo_list().await.unwrap().len(), 2);
    svc.ai_undo_restore(&undos[1].id).await.unwrap();
    assert!(svc.timetable_list().await.unwrap().is_empty());
}

#[tokio::test]
async fn goals_need_the_right_count_to_delete() {
    let (server, ..) = server().await;
    let year = ok(&call(&server, "save_goal", json!({ "level": "year", "parent_id": null, "title": "Ra trường" })).await).clone();
    let year_id = year["id"].as_str().unwrap();
    ok(&call(&server, "save_goal", json!({ "level": "quarter", "parent_id": year_id, "title": "Xong đồ án" })).await);

    assert_eq!(failed_reason(&call(&server, "delete_goal", json!({ "id": year_id, "confirmed_count": 1 })).await), "goal_subtree_count_mismatch");
    assert_eq!(ok(&call(&server, "delete_goal", json!({ "id": year_id, "confirmed_count": 2 })).await)["deleted"], 2);
}

#[tokio::test]
async fn settings_can_change_but_not_the_first_launch_flag() {
    let (server, ..) = server().await;
    let s = ok(&call(&server, "update_settings", json!({ "work_minutes": 50, "default_penalty_overdue": "Chạy 2 km" })).await).clone();
    assert_eq!(s["work_minutes"], 50);
    assert_eq!(s["default_penalty_overdue"], "Chạy 2 km");
    assert_eq!(failed_reason(&call(&server, "update_settings", json!({ "first_launch_done": true })).await), "invalid_arguments");
    assert_eq!(failed_reason(&call(&server, "update_settings", json!({ "work_minutes": 500 })).await), "invalid_work_minutes");
    let s = ok(&call(&server, "update_settings", json!({ "remind_events_minutes": 30, "remind_deadlines": false })).await).clone();
    assert_eq!((&s["remind_events"], &s["remind_events_minutes"], &s["remind_deadlines"]), (&json!(true), &json!(30), &json!(false)));
}

#[tokio::test]
async fn dialog_tools_only_open_the_app_dialog() {
    let (server, svc, calls) = server().await;
    let answer = call(&server, "ask_user_to_save_backup", json!({})).await;
    let result = ok(&answer);
    assert_eq!(result["opened"], true);
    // Nothing but the fixed note comes back: no file, password or outcome.
    assert_eq!(result.as_object().unwrap().keys().collect::<Vec<_>>(), ["note", "opened"]);
    assert_eq!(*calls.1.lock().unwrap(), [("Claude".to_string(), Dialog::BackupExport)]);

    // A second dialog right away would cover the first one.
    assert_eq!(failed_reason(&call(&server, "ask_user_to_restore_backup", json!({})).await), "dialog_busy");
    assert_eq!(calls.1.lock().unwrap().len(), 1);

    // Arguments such as a path are refused and open nothing.
    let (server, _, calls) = self::server().await;
    let answer = call(&server, "ask_user_to_import_timetable_file", json!({ "file": "C:/x.csv" })).await;
    assert_eq!(failed_reason(&answer), "invalid_arguments");
    assert!(calls.1.lock().unwrap().is_empty());
    ok(&call(&server, "ask_user_to_import_timetable_file", json!({})).await);
    assert_eq!(calls.1.lock().unwrap()[0].1, Dialog::TimetableImport);
    let (server, _, calls) = self::server().await;
    ok(&call(&server, "ask_user_to_save_error_report", json!({})).await);
    assert_eq!(calls.1.lock().unwrap()[0].1, Dialog::ErrorReport);

    // Without a window there is nothing to open, and the next try is not held back.
    let server = Server::new(svc, Arc::new(super::NoUi), "9.9.9");
    assert_eq!(failed_reason(&call(&server, "ask_user_to_restore_backup", json!({})).await), "no_window");
    assert_eq!(failed_reason(&call(&server, "ask_user_to_restore_backup", json!({})).await), "no_window");
}

#[tokio::test]
async fn writes_reach_the_ui_through_data_changed() {
    let (plat, _clock, _alarm, _secrets, _files, events) = Platform::fake_windows();
    let svc = Arc::new(CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap());
    let server = Server::new(svc, Arc::new(super::NoUi), "9.9.9");
    ok(&call(&server, "add_task", json!({ "title": "Mua sữa" })).await);
    let names: Vec<String> = events.events.lock().unwrap().iter().map(|(n, _)| n.clone()).collect();
    assert!(names.iter().any(|n| n == "data_changed"), "{names:?}");
}
