use std::sync::Arc;

use chrono::{FixedOffset, TimeZone};
use serde_json::{json, Value};
use self_manager_app_lib::commands::dispatch_json;
use self_manager_core::platform::{Clock, FakeClock, Platform};
use self_manager_core::service::CoreService;

fn local_ms(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> i64 {
    let offset = FixedOffset::east_opt(7 * 3600).unwrap();
    offset
        .with_ymd_and_hms(y, m, d, hh, mm, ss)
        .single()
        .unwrap()
        .timestamp_millis()
}

fn load_contract() -> Value {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../webNOcode_for_SM/WebNOcode_DesignSystem.commands.json"
    ))
    .expect("cannot read commands.json");
    serde_json::from_str(&raw).expect("invalid commands.json")
}

fn validate_against(contract: &Value, schema_node: &Value, instance: &Value, label: &str) {
    let mut full_schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$defs": contract["$defs"]
    });
    if let Some(obj) = schema_node.as_object() {
        let target = full_schema.as_object_mut().unwrap();
        for (k, v) in obj {
            target.insert(k.clone(), v.clone());
        }
    }
    let validator = jsonschema::validator_for(&full_schema)
        .unwrap_or_else(|e| panic!("failed to compile schema for {label}: {e}"));
    let errors: Vec<String> = validator
        .iter_errors(instance)
        .map(|e| format!("{e}"))
        .collect();
    assert!(
        errors.is_empty(),
        "Schema validation failed for {label}:\ninstance: {instance}\nerrors: {errors:?}"
    );
}

fn find_cmd<'a>(contract: &'a Value, name: &str) -> &'a Value {
    contract["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("command {name} not found in commands.json"))
}

/// Settings that came after the fixed contract, which allows no other keys.
const LATER_SETTINGS: [&str; 3] = ["remind_events", "remind_events_minutes", "remind_deadlines"];

const LATER_BACKUP_FIELDS: [&str; 1] = ["notes"];

async fn call_ok(svc: &Arc<CoreService>, contract: &Value, name: &str, input: Value) -> Value {
    let cmd = find_cmd(contract, name);
    validate_against(contract, &cmd["input"], &input, &format!("{name} input"));
    let out = dispatch_json(svc, name, input)
        .await
        .unwrap_or_else(|e| panic!("expected {name} to succeed, got {e:?}"));
    let mut fixed_part = out.clone();
    let later: &[&str] = match name {
        "backup.inspect" | "backup.restore" => &LATER_BACKUP_FIELDS,
        _ if name.starts_with("settings.") => &LATER_SETTINGS,
        _ => &[],
    };
    for key in later {
        fixed_part.as_object_mut().unwrap().remove(*key).unwrap_or_else(|| panic!("{name} output has no {key}"));
    }
    if name == "timetable.week" {
        // Dropped after the contract was fixed: the week is no longer split into parts of the day.
        let dropped = fixed_part.as_object_mut().unwrap().insert("day_parts".into(), json!([]));
        assert!(dropped.is_none(), "day_parts is back in the output");
    }
    validate_against(contract, &cmd["output"], &fixed_part, &format!("{name} output"));
    out
}

async fn call_err(
    svc: &Arc<CoreService>,
    contract: &Value,
    name: &str,
    input: Value,
    expected_code: &str,
) -> Value {
    let cmd = find_cmd(contract, name);
    let allowed: Vec<&str> = cmd["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(
        allowed.contains(&expected_code) || expected_code == "IO",
        "expected code {expected_code} not in {name} allowed errors {allowed:?}"
    );
    let err = dispatch_json(svc, name, input)
        .await
        .expect_err(&format!("expected {name} to fail with {expected_code}"));
    let err_val = serde_json::to_value(&err).unwrap();
    validate_against(
        contract,
        &contract["$defs"]["Error"],
        &err_val,
        &format!("{name} error"),
    );
    assert_eq!(err_val["code"].as_str(), Some(expected_code));
    err_val
}

async fn setup() -> (Arc<CoreService>, Arc<FakeClock>, Value) {
    let (plat, clock, _alarm, _secrets, _files, _events) = Platform::fake_windows();
    let svc = CoreService::open_in_memory("ContractWin", Arc::new(plat))
        .await
        .unwrap();
    (Arc::new(svc), clock, load_contract())
}

#[tokio::test]
async fn contract_tasks_and_penalties() {
    let (svc, clock, c) = setup().await;

    call_ok(
        &svc,
        &c,
        "settings.update",
        json!({ "patch": { "default_penalty_overdue": "Không xem YouTube 2 ngày" } }),
    )
    .await;

    call_err(&svc, &c, "task.create", json!({ "title": "   " }), "VALIDATION").await;
    let t = call_ok(&svc, &c, "task.create", json!({ "title": "Báo cáo" })).await;
    let tid = t["id"].as_str().unwrap().to_string();

    call_err(
        &svc,
        &c,
        "task.update",
        json!({ "id": "missing", "patch": { "title": "X" } }),
        "NOT_FOUND",
    )
    .await;
    call_err(
        &svc,
        &c,
        "task.update",
        json!({ "id": tid, "patch": { "title": "" } }),
        "VALIDATION",
    )
    .await;

    call_err(
        &svc,
        &c,
        "task.move",
        json!({ "id": "missing", "quadrant": "deadline" }),
        "NOT_FOUND",
    )
    .await;
    call_err(
        &svc,
        &c,
        "task.move",
        json!({ "id": tid, "quadrant": "important" }),
        "VALIDATION",
    )
    .await;

    let future_due = local_ms(2026, 12, 22, 21, 0, 0);
    call_ok(
        &svc,
        &c,
        "task.move",
        json!({ "id": tid, "quadrant": "important", "due_at": future_due }),
    )
    .await;
    // AC-11 clearing mandatory due fails
    call_err(
        &svc,
        &c,
        "task.update",
        json!({ "id": tid, "patch": { "due_at": null } }),
        "VALIDATION",
    )
    .await;

    call_err(&svc, &c, "task.openLink", json!({ "id": "missing" }), "NOT_FOUND").await;
    call_err(&svc, &c, "task.openLink", json!({ "id": tid }), "VALIDATION").await;
    call_ok(
        &svc,
        &c,
        "task.update",
        json!({ "id": tid, "patch": { "link": "ftp://bad.local" } }),
    )
    .await;
    call_err(&svc, &c, "task.openLink", json!({ "id": tid }), "UNSUPPORTED").await;

    call_err(&svc, &c, "task.complete", json!({ "id": "missing" }), "NOT_FOUND").await;
    call_ok(&svc, &c, "task.complete", json!({ "id": tid })).await;
    call_err(&svc, &c, "task.complete", json!({ "id": tid }), "CONFLICT").await;
    call_err(
        &svc,
        &c,
        "task.move",
        json!({ "id": tid, "quadrant": "deadline" }),
        "CONFLICT",
    )
    .await;
    call_err(
        &svc,
        &c,
        "task.restore",
        json!({ "id": "missing" }),
        "NOT_FOUND",
    )
    .await;
    call_err(
        &svc,
        &c,
        "task.restore",
        json!({ "id": tid, "quadrant": "important", "due_at": local_ms(2026, 12, 16, 10, 0, 0) }),
        "VALIDATION",
    )
    .await;
    call_ok(&svc, &c, "task.restore", json!({ "id": tid })).await;
    call_err(&svc, &c, "task.restore", json!({ "id": tid }), "CONFLICT").await;

    // C-00 task.list & C-06 penalty.serve (AC-09)
    clock.set_local(2026, 12, 23, 0, 0, 1);
    let list = call_ok(&svc, &c, "task.list", json!({})).await;
    assert_eq!(list["pending_penalties"].as_array().unwrap().len(), 1);
    let pid = list["pending_penalties"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    call_err(&svc, &c, "penalty.serve", json!({ "id": "missing" }), "NOT_FOUND").await;
    call_ok(&svc, &c, "penalty.serve", json!({ "id": pid })).await;
    call_err(&svc, &c, "penalty.serve", json!({ "id": pid }), "CONFLICT").await;
    call_err(
        &svc,
        &c,
        "task.list",
        json!({ "done_cursor": "not-a-number" }),
        "VALIDATION",
    )
    .await;

    call_err(&svc, &c, "task.delete", json!({ "id": "missing" }), "NOT_FOUND").await;
    call_ok(&svc, &c, "task.delete", json!({ "id": tid })).await;
}

#[tokio::test]
async fn contract_pomodoro_and_timer() {
    let (svc, _clock, c) = setup().await;

    call_ok(&svc, &c, "smallTask.list", json!({})).await;
    call_err(
        &svc,
        &c,
        "smallTask.create",
        json!({ "title": "" }),
        "VALIDATION",
    )
    .await;
    let l1 = call_ok(&svc, &c, "smallTask.create", json!({ "title": "A" })).await;
    let id_a = l1["items"][0]["id"].as_str().unwrap().to_string();
    let l2 = call_ok(&svc, &c, "smallTask.create", json!({ "title": "B" })).await;
    let id_b = l2["items"][1]["id"].as_str().unwrap().to_string();

    call_err(
        &svc,
        &c,
        "smallTask.update",
        json!({ "id": "missing", "patch": { "title": "X" } }),
        "NOT_FOUND",
    )
    .await;
    call_err(
        &svc,
        &c,
        "smallTask.update",
        json!({ "id": id_a, "patch": { "title": "  " } }),
        "VALIDATION",
    )
    .await;
    call_ok(
        &svc,
        &c,
        "smallTask.update",
        json!({ "id": id_a, "patch": { "repeats_daily": true } }),
    )
    .await;

    // AC-18: tick A then B, undo twice in reverse, then CONFLICT
    call_err(
        &svc,
        &c,
        "smallTask.setDone",
        json!({ "id": "missing", "done": true }),
        "NOT_FOUND",
    )
    .await;
    call_ok(
        &svc,
        &c,
        "smallTask.setDone",
        json!({ "id": id_a, "done": true }),
    )
    .await;
    call_ok(
        &svc,
        &c,
        "smallTask.setDone",
        json!({ "id": id_b, "done": true }),
    )
    .await;

    let u1 = call_ok(&svc, &c, "smallTask.undoLastTick", json!({})).await;
    assert_eq!(u1["items"][1]["done"], json!(false));
    assert_eq!(u1["items"][0]["done"], json!(true));

    let u2 = call_ok(&svc, &c, "smallTask.undoLastTick", json!({})).await;
    assert_eq!(u2["items"][0]["done"], json!(false));
    assert_eq!(u2["can_undo"], json!(false));

    call_err(&svc, &c, "smallTask.undoLastTick", json!({}), "CONFLICT").await;

    call_err(
        &svc,
        &c,
        "smallTask.reorder",
        json!({ "id": "missing", "after_id": null }),
        "NOT_FOUND",
    )
    .await;
    call_ok(
        &svc,
        &c,
        "smallTask.reorder",
        json!({ "id": id_b, "after_id": null }),
    )
    .await;

    call_err(
        &svc,
        &c,
        "smallTask.delete",
        json!({ "id": "missing" }),
        "NOT_FOUND",
    )
    .await;
    call_ok(&svc, &c, "smallTask.delete", json!({ "id": id_a })).await;

    call_ok(&svc, &c, "timer.get", json!({})).await;
    call_err(&svc, &c, "timer.pause", json!({}), "CONFLICT").await;
    call_err(&svc, &c, "timer.resetPhase", json!({}), "CONFLICT").await;
    call_ok(&svc, &c, "timer.start", json!({})).await;
    call_err(&svc, &c, "timer.start", json!({}), "CONFLICT").await;
    call_ok(&svc, &c, "timer.pause", json!({})).await;
    call_ok(&svc, &c, "timer.resetPhase", json!({})).await;

    // timer.select came after the fixed contract, but still answers with its Timer.
    let picked = dispatch_json(&svc, "timer.select", json!({ "part": "prep" })).await.unwrap();
    validate_against(&c, &find_cmd(&c, "timer.get")["output"], &picked, "timer.select output");
    assert_eq!((&picked["status"], &picked["phase"]), (&json!("waiting"), &json!("prep")));
    let err = dispatch_json(&svc, "timer.select", json!({ "part": "rest" })).await.unwrap_err();
    assert_eq!(serde_json::to_value(&err).unwrap()["code"], "VALIDATION");
}

#[tokio::test]
async fn contract_timetable_roadmap_goals_settings() {
    let (svc, _clock, c) = setup().await;

    call_err(&svc, &c, "timetable.week", json!({}), "NOT_FOUND").await;
    call_err(
        &svc,
        &c,
        "timetable.create",
        json!({ "name": "  " }),
        "VALIDATION",
    )
    .await;
    let tt = call_ok(&svc, &c, "timetable.create", json!({ "name": "HK1" })).await;
    let tid = tt["id"].as_str().unwrap().to_string();

    call_ok(&svc, &c, "timetable.list", json!({})).await;
    call_ok(&svc, &c, "timetable.get", json!({ "id": tid })).await;
    call_err(
        &svc,
        &c,
        "timetable.get",
        json!({ "id": "missing" }),
        "NOT_FOUND",
    )
    .await;
    call_err(
        &svc,
        &c,
        "timetable.rename",
        json!({ "id": "missing", "name": "X" }),
        "NOT_FOUND",
    )
    .await;
    call_err(
        &svc,
        &c,
        "timetable.rename",
        json!({ "id": tid, "name": "" }),
        "VALIDATION",
    )
    .await;
    call_ok(
        &svc,
        &c,
        "timetable.rename",
        json!({ "id": tid, "name": "HK1 Moi" }),
    )
    .await;

    // Categories C-19, C-20, AC-37
    call_err(
        &svc,
        &c,
        "category.save",
        json!({ "name": "", "color": 1 }),
        "VALIDATION",
    )
    .await;
    let cat = call_ok(
        &svc,
        &c,
        "category.save",
        json!({ "name": "Mạng máy tính", "color": 1 }),
    )
    .await;
    let cid = cat["id"].as_str().unwrap().to_string();
    call_err(
        &svc,
        &c,
        "category.save",
        json!({ "name": "mạng máy tính", "color": 2 }),
        "CONFLICT",
    )
    .await;
    call_ok(&svc, &c, "category.list", json!({})).await;

    // Events C-17, C-18, AC-25
    call_ok(
        &svc,
        &c,
        "event.save",
        json!({
            "timetable_id": tid,
            "category_id": cid,
            "weekday": 1,
            "start": "07:00",
            "end": "09:30",
            "note": "G3.201"
        }),
    )
    .await;
    let ev2 = call_ok(
        &svc,
        &c,
        "event.save",
        json!({
            "timetable_id": tid,
            "category_id": cid,
            "weekday": 1,
            "start": "09:30",
            "end": "11:00"
        }),
    )
    .await;
    let ev2_id = ev2["event"]["id"].as_str().unwrap().to_string();
    call_err(
        &svc,
        &c,
        "event.save",
        json!({
            "timetable_id": tid,
            "category_id": cid,
            "weekday": 1,
            "start": "09:29",
            "end": "11:00"
        }),
        "CONFLICT",
    )
    .await;
    call_err(
        &svc,
        &c,
        "event.save",
        json!({
            "timetable_id": tid,
            "category_id": cid,
            "weekday": 1,
            "start": "11:00",
            "end": "11:10"
        }),
        "VALIDATION",
    )
    .await;

    // Category in use refused (AC-37)
    call_err(&svc, &c, "category.delete", json!({ "id": cid }), "CONFLICT").await;

    call_ok(&svc, &c, "timetable.activate", json!({ "id": tid })).await;
    call_err(
        &svc,
        &c,
        "timetable.delete",
        json!({ "id": tid }),
        "CONFLICT",
    )
    .await;
    call_ok(&svc, &c, "timetable.week", json!({})).await;

    call_err(&svc, &c, "event.delete", json!({ "id": "missing" }), "NOT_FOUND").await;
    call_ok(&svc, &c, "event.delete", json!({ "id": ev2_id })).await;

    call_err(
        &svc,
        &c,
        "roadmap.save",
        json!({ "title": "Rust", "priority": 2, "session_minutes": 100 }),
        "VALIDATION",
    )
    .await;
    let rm = call_ok(
        &svc,
        &c,
        "roadmap.save",
        json!({ "title": "Học AWS", "priority": 2, "session_minutes": 120 }),
    )
    .await;
    let rmid = rm["item"]["id"].as_str().unwrap().to_string();
    call_ok(&svc, &c, "roadmap.list", json!({})).await;
    call_ok(&svc, &c, "roadmap.place", json!({ "id": rmid })).await;
    call_err(&svc, &c, "roadmap.place", json!({ "id": "missing" }), "NOT_FOUND").await;
    call_ok(&svc, &c, "roadmap.delete", json!({ "id": rmid })).await;
    call_err(&svc, &c, "roadmap.delete", json!({ "id": rmid }), "NOT_FOUND").await;

    let yg = call_ok(
        &svc,
        &c,
        "goal.save",
        json!({ "level": "year", "parent_id": null, "title": "Năm 2027" }),
    )
    .await;
    let yid = yg["id"].as_str().unwrap().to_string();
    call_ok(&svc, &c, "goal.tree", json!({})).await;
    call_ok(
        &svc,
        &c,
        "goal.setAchieved",
        json!({ "id": yid, "achieved": true }),
    )
    .await;
    let t = call_ok(&svc, &c, "goal.toTask", json!({ "id": yid })).await;
    assert_eq!(t["source_goal_id"], json!(yid));
    call_err(&svc, &c, "goal.toTask", json!({ "id": yid }), "CONFLICT").await;
    call_err(
        &svc,
        &c,
        "goal.delete",
        json!({ "id": yid, "confirmed_count": 99 }),
        "CONFLICT",
    )
    .await;
    call_ok(
        &svc,
        &c,
        "goal.delete",
        json!({ "id": yid, "confirmed_count": 1 }),
    )
    .await;

    call_ok(&svc, &c, "settings.get", json!({})).await;
    call_err(
        &svc,
        &c,
        "settings.update",
        json!({ "patch": { "work_minutes": 0 } }),
        "VALIDATION",
    )
    .await;
    call_ok(&svc, &c, "app.state", json!({})).await;
    call_ok(&svc, &c, "sync.status", json!({})).await;
    call_ok(
        &svc,
        &c,
        "device.rename",
        json!({ "name": "Laptop Moi" }),
    )
    .await;
    call_err(
        &svc,
        &c,
        "system.openSettings",
        json!({ "kind": "exact_alarm" }),
        "UNSUPPORTED",
    )
    .await;
}

#[tokio::test]
async fn contract_diary_and_backup() {
    let (svc, clock, c) = setup().await;
    let pin = "482913";

    call_ok(&svc, &c, "diary.status", json!({})).await;
    call_err(&svc, &c, "diary.list", json!({}), "LOCKED").await;
    call_err(&svc, &c, "diary.get", json!({ "date": "2026-12-16" }), "LOCKED").await;
    call_err(&svc, &c, "diary.save", json!({ "date": "2026-12-16", "text": "x" }), "LOCKED").await;
    call_err(&svc, &c, "diary.unlock", json!({ "pin": pin }), "CONFLICT").await;
    call_err(
        &svc, &c, "diary.unify", json!({ "own_pin": pin, "other_pin": pin }), "CONFLICT",
    )
    .await;

    call_err(&svc, &c, "diary.setup", json!({ "pin": "12ab56" }), "VALIDATION").await;
    let code = call_ok(&svc, &c, "diary.setup", json!({ "pin": pin })).await["recovery_code"]
        .as_str()
        .unwrap()
        .to_string();
    call_err(&svc, &c, "diary.setup", json!({ "pin": pin }), "CONFLICT").await;
    call_ok(&svc, &c, "diary.status", json!({})).await;

    call_ok(&svc, &c, "diary.save", json!({ "date": "2026-12-16", "text": "Một ngày" })).await;
    call_err(
        &svc, &c, "diary.save", json!({ "date": "2026-12-17", "text": "x" }), "VALIDATION",
    )
    .await;
    call_ok(&svc, &c, "diary.get", json!({ "date": "2026-12-16" })).await;
    call_ok(&svc, &c, "diary.get", json!({ "date": "2026-12-01" })).await;
    call_err(&svc, &c, "diary.get", json!({ "date": "2026-13-41" }), "VALIDATION").await;
    call_ok(&svc, &c, "diary.list", json!({})).await;
    call_err(&svc, &c, "diary.list", json!({ "cursor": "abc" }), "VALIDATION").await;

    call_err(
        &svc, &c, "diary.changePin", json!({ "current_pin": pin, "new_pin": "12" }), "VALIDATION",
    )
    .await;
    call_err(
        &svc,
        &c,
        "diary.changePin",
        json!({ "current_pin": "000000", "new_pin": "111222" }),
        "AUTH_FAILED",
    )
    .await;
    call_ok(
        &svc, &c, "diary.changePin", json!({ "current_pin": pin, "new_pin": "111222" }),
    )
    .await;
    call_err(&svc, &c, "diary.newRecoveryCode", json!({ "pin": pin }), "AUTH_FAILED").await;
    let new_code = call_ok(&svc, &c, "diary.newRecoveryCode", json!({ "pin": "111222" })).await;

    call_ok(&svc, &c, "diary.lock", json!({})).await;
    call_err(
        &svc, &c, "diary.recover", json!({ "code": code, "new_pin": pin }), "AUTH_FAILED",
    )
    .await;
    call_err(
        &svc,
        &c,
        "diary.recover",
        json!({ "code": new_code["recovery_code"], "new_pin": "1" }),
        "VALIDATION",
    )
    .await;
    call_ok(
        &svc,
        &c,
        "diary.recover",
        json!({ "code": new_code["recovery_code"], "new_pin": pin }),
    )
    .await;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("SelfManager-2026-12-16.smbackup");
    let file = file.to_str().unwrap();
    call_err(
        &svc, &c, "backup.export", json!({ "password": "ngan", "destination": file }), "VALIDATION",
    )
    .await;
    let out = call_ok(
        &svc, &c, "backup.export", json!({ "password": "matkhau123", "destination": file }),
    )
    .await;
    assert_eq!(out["warning"], "none");
    call_err(
        &svc, &c, "backup.inspect", json!({ "source": file, "password": "sai" }), "AUTH_FAILED",
    )
    .await;
    call_err(
        &svc,
        &c,
        "backup.inspect",
        json!({ "source": "Z:/khong/co.smbackup", "password": "x" }),
        "IO",
    )
    .await;
    let ok = json!({ "source": file, "password": "matkhau123" });
    call_ok(&svc, &c, "backup.inspect", ok.clone()).await;
    call_ok(&svc, &c, "backup.restore", ok.clone()).await;

    // Erase C-34 (AC-47), after which the file belongs to another diary.
    call_err(
        &svc, &c, "diary.erase", json!({ "phrase": "xoa nhat ky", "new_pin": pin }), "VALIDATION",
    )
    .await;
    call_ok(&svc, &c, "diary.erase", json!({ "phrase": "XOA NHAT KY", "new_pin": pin })).await;
    let out = call_ok(&svc, &c, "backup.inspect", ok.clone()).await;
    assert_eq!(out["needs_recovery_code"], json!(true));
    call_err(&svc, &c, "backup.restore", ok.clone(), "VALIDATION").await;
    let mut wrong = ok.clone();
    wrong["recovery_code"] = json!("AAAA-AAAA-AAAA-AAAA");
    for _ in 0..5 {
        call_err(&svc, &c, "backup.restore", wrong.clone(), "AUTH_FAILED").await;
    }
    call_err(&svc, &c, "backup.restore", wrong.clone(), "RATE_LIMITED").await;
    call_err(
        &svc,
        &c,
        "diary.recover",
        json!({ "code": new_code["recovery_code"], "new_pin": pin }),
        "RATE_LIMITED",
    )
    .await;
    clock.advance_ms(3_600_000);

    call_ok(&svc, &c, "diary.lock", json!({})).await;
    for _ in 0..5 {
        call_err(&svc, &c, "diary.unlock", json!({ "pin": "000000" }), "AUTH_FAILED").await;
    }
    for (name, input) in [
        ("diary.unlock", json!({ "pin": pin })),
        ("diary.changePin", json!({ "current_pin": pin, "new_pin": pin })),
        ("diary.newRecoveryCode", json!({ "pin": pin })),
    ] {
        call_err(&svc, &c, name, input, "RATE_LIMITED").await;
    }
    clock.advance_ms(30_000);
    call_ok(&svc, &c, "diary.unlock", json!({ "pin": pin })).await;
}

#[tokio::test]
async fn contract_timetable_import() {
    let (svc, _clock, c) = setup().await;
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/tests/fixtures");
    let out = call_ok(
        &svc, &c, "timetable.import", json!({ "source": format!("{dir}/list.xlsx") }),
    )
    .await;
    assert_eq!(out["timetable"]["is_active"], json!(false));
    call_err(
        &svc, &c, "timetable.import", json!({ "source": format!("{dir}/khong-co.csv") }), "IO",
    )
    .await;
    call_err(
        &svc, &c, "timetable.import", json!({ "source": format!("{dir}/grid.html") }), "UNSUPPORTED",
    )
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let blank = tmp.path().join("khac.csv");
    std::fs::write(&blank, "a,b\n1,2\n").unwrap();
    call_err(
        &svc, &c, "timetable.import", json!({ "source": blank.to_str().unwrap() }), "VALIDATION",
    )
    .await;
}

struct PlainQr;
impl self_manager_core::platform::Qr for PlainQr {
    fn render_svg(&self, payload: &str) -> self_manager_core::error::AppResult<String> {
        Ok(payload.to_string())
    }
}

struct NoNetwork;
impl self_manager_core::platform::Discovery for NoNetwork {
    fn start(
        &self,
        _id: &str,
        _port: u16,
        _found: self_manager_core::platform::PeerFound,
    ) -> self_manager_core::error::AppResult<()> {
        Ok(())
    }
    fn stop(&self) {}
    fn local_addresses(&self) -> Vec<std::net::IpAddr> {
        Vec::new()
    }
}

async fn device(name: &str, online: bool) -> Arc<CoreService> {
    let (mut plat, ..) = Platform::fake_windows();
    plat.random = Arc::new(self_manager_core::platform::OsRandom);
    plat.qr = Arc::new(PlainQr);
    if !online {
        plat.discovery = Arc::new(NoNetwork);
    }
    Arc::new(CoreService::open_in_memory(name, Arc::new(plat)).await.unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn contract_pairing() {
    let c = load_contract();
    let (a, b) = (device("Laptop", true).await, device("Máy bàn", true).await);
    let offline = device("Không mạng", false).await;
    call_err(&offline, &c, "pair.offer", json!({}), "NETWORK").await;

    let qr = call_ok(&a, &c, "pair.offer", json!({})).await["qr_svg"].as_str().unwrap().to_string();
    call_err(&b, &c, "pair.accept", json!({ "qr": "xin chào" }), "VALIDATION").await;
    let newer = qr.replacen("\"v\":1", "\"v\":2", 1);
    call_err(&b, &c, "pair.accept", json!({ "qr": newer }), "VERSION").await;
    let mut closed: Value = serde_json::from_str(&qr).unwrap();
    closed["fingerprint"] = json!("cd".repeat(32));
    call_err(&b, &c, "pair.accept", json!({ "qr": closed.to_string() }), "NETWORK").await;
    call_ok(&a, &c, "pair.stopOffer", json!({})).await;
    call_err(&b, &c, "pair.accept", json!({ "qr": qr }), "AUTH_FAILED").await;

    for (svc, pin) in [(&a, "111111"), (&b, "222222")] {
        call_ok(svc, &c, "diary.setup", json!({ "pin": pin })).await;
    }
    let offer = call_ok(&a, &c, "pair.offer", json!({})).await;
    let accepted = call_ok(&b, &c, "pair.accept", json!({ "qr": offer["qr_svg"] })).await;
    assert_eq!(accepted["state"], "diary_pins_required");
    let id = &accepted["pairing_id"];
    let pins = |id: &Value, other: &str| {
        json!({ "pairing_id": id, "own_pin": "222222", "other_pin": other })
    };
    call_err(&b, &c, "pair.resolveDiary", pins(&json!("khong-co"), "111111"), "NOT_FOUND").await;
    call_err(&b, &c, "pair.resolveDiary", pins(id, "999999"), "AUTH_FAILED").await;
    call_ok(&b, &c, "pair.resolveDiary", pins(id, "111111")).await;
    call_err(&b, &c, "pair.cancel", json!({ "pairing_id": id }), "NOT_FOUND").await;

    let status = call_ok(&b, &c, "sync.status", json!({})).await;
    let device_id = status["devices"][0]["id"].clone();
    call_ok(&b, &c, "pair.revoke", json!({ "device_id": device_id })).await;
    call_err(&b, &c, "pair.revoke", json!({ "device_id": device_id }), "NOT_FOUND").await;
}

#[tokio::test]
async fn every_contract_command_is_dispatched() {
    let (svc, _clock, c) = setup().await;
    for cmd in c["commands"].as_array().unwrap() {
        let name = cmd["name"].as_str().unwrap();
        let err = dispatch_json(&svc, name, json!({ "khong_co": 1 })).await.unwrap_err();
        let err = serde_json::to_value(&err).unwrap();
        assert_eq!(err["code"], "VALIDATION", "{name}: {err}");
    }
}

#[tokio::test]
async fn keep_in_board_tells_an_absent_after_id_from_null() {
    let (svc, clock, _c) = setup().await;
    let call = async |name: &str, input: Value| dispatch_json(&svc, name, input).await.unwrap();
    let mut ids = Vec::new();
    for (title, days) in [("A", 10), ("X", 1)] {
        let id = call("task.create", json!({ "title": title })).await["id"].clone();
        let due = clock.now_ms() + days * 86_400_000;
        call("task.move", json!({ "id": id, "quadrant": "important", "due_at": due })).await;
        ids.push(id);
    }
    let order = async || {
        let list = call("task.list", json!({})).await;
        list["important"].as_array().unwrap().iter().map(|t| t["id"].clone()).collect::<Vec<_>>()
    };
    call("task.keepInBoard", json!({ "id": ids[1] })).await;
    assert_eq!(order().await, [ids[0].clone(), ids[1].clone()]);
    call("task.move", json!({ "id": ids[1], "quadrant": "important" })).await;
    call("task.keepInBoard", json!({ "id": ids[1], "after_id": null })).await;
    assert_eq!(order().await, [ids[1].clone(), ids[0].clone()]);
}
