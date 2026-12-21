use std::sync::Arc;

use self_manager_app_lib::commands::ErrorsRecordInput;
use self_manager_app_lib::errors::{install_panic_hook, report};
use self_manager_core::errlog::{ErrorLog, ErrorSource};
use self_manager_core::error::ErrorCode;

const DIARY: &str = "Hôm nay tôi buồn vì PIN 123456";

fn record(json: serde_json::Value) -> Result<ErrorsRecordInput, serde_json::Error> {
    serde_json::from_value(json)
}

#[test]
fn a_page_record_carrying_a_message_is_refused() {
    let input = record(serde_json::json!({
        "source": "command", "command": "diary.save", "code": "IO",
        "reason": "sqlx_io", "message": DIARY,
    }));
    assert!(input.is_err());
}

#[test]
fn a_page_cannot_record_a_panic() {
    assert!(record(serde_json::json!({ "source": "panic" })).is_err());
}

#[test]
fn page_text_in_any_field_is_dropped() {
    let ev = record(serde_json::json!({
        "source": "ui", "command": DIARY, "code": DIARY, "reason": DIARY, "location": DIARY,
    }))
    .unwrap()
    .into_event(1);
    assert_eq!((ev.command, ev.code, ev.reason, ev.location), (None, None, None, None));

    let ev = record(serde_json::json!({
        "source": "command", "command": "task.update", "code": "NOT_FOUND", "reason": "task_not_found",
    }))
    .unwrap()
    .into_event(1);
    assert_eq!(ev.source, ErrorSource::Command);
    assert_eq!(ev.command.as_deref(), Some("task.update"));
    assert_eq!(ev.code, Some(ErrorCode::NotFound));
}

#[test]
fn a_panic_keeps_its_file_and_line_but_never_its_payload_and_the_report_names_no_machine() {
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(ErrorLog::new(dir.path()));
    install_panic_hook(log.clone());
    let line = line!() + 1;
    let caught = std::panic::catch_unwind(|| panic!("{DIARY}"));
    assert!(caught.is_err());
    let _ = std::panic::take_hook();

    let events = log.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].source, ErrorSource::Panic);
    assert_eq!(events[0].location.as_deref(), Some(format!("error_log.rs:{line}").as_str()));

    let text = report(&log, "9.9.9".into());
    let raw = std::fs::read_to_string(dir.path().join("errors.jsonl")).unwrap();
    let mut private = vec!["buồn".to_string(), "123456".to_string()];
    for var in ["COMPUTERNAME", "USERNAME", "USERPROFILE"] {
        private.extend(std::env::var(var).ok().filter(|v| v.len() > 2));
    }
    for p in &private {
        assert!(!text.contains(p.as_str()), "report leaked {p:?}:\n{text}");
        assert!(!raw.contains(p.as_str()), "log leaked {p:?}:\n{raw}");
    }
    assert!(text.contains("Phiên bản: 9.9.9"));
    assert!(text.contains(&format!("Nền tảng: {}", std::env::consts::OS)));
    assert!(text.contains(&format!("| panic | at=error_log.rs:{line}")));
}
