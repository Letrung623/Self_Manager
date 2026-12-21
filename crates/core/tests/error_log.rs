use chrono::FixedOffset;
use self_manager_core::error::ErrorCode;
use self_manager_core::errlog::{render_report, ErrorEvent, ErrorLog, ErrorSource, ReportHeader};

const SECRETS: &[&str] = &[
    "Hôm nay tôi buồn",
    "Nộp bài tập",
    "123456",
    "sk-ant-api03",
    "BEGIN CERTIFICATE",
    "192.168.1.20",
    "DESKTOP-ABC123",
    "Admin",
    "Không tìm thấy việc",
];

fn hostile_line(at_ms: i64) -> String {
    serde_json::json!({
        "at_ms": at_ms,
        "source": "ui",
        "command": "Hôm nay tôi buồn",
        "code": "Không tìm thấy việc",
        "reason": "Nộp bài tập 123456",
        "location": "C:\\Users\\Admin\\DESKTOP-ABC123\\sk-ant-api03.js:1:2",
        "message": "BEGIN CERTIFICATE 192.168.1.20",
    })
    .to_string()
}

fn hostile_event(at_ms: i64) -> ErrorEvent {
    serde_json::from_str(&hostile_line(at_ms)).unwrap()
}

fn header() -> ReportHeader {
    ReportHeader {
        app_version: "0.2.1".into(),
        platform: "windows".into(),
        os_version: "Windows 10.0.19045".into(),
        exported_at_ms: 1_766_300_000_000,
    }
}

fn vn() -> FixedOffset {
    FixedOffset::east_opt(7 * 3600).unwrap()
}

fn assert_no_secrets(text: &str) {
    for s in SECRETS {
        assert!(!text.contains(s), "leaked {s:?} in:\n{text}");
    }
}

#[test]
fn fields_failing_their_pattern_are_dropped_at_the_boundary() {
    let ev = hostile_event(5);
    assert_eq!(ev.source, ErrorSource::Ui);
    assert_eq!(ev.command, None);
    assert_eq!(ev.code, None);
    assert_eq!(ev.reason, None);
    assert_eq!(ev.location, None);

    let ok: ErrorEvent = serde_json::from_value(serde_json::json!({
        "at_ms": 5, "source": "command", "command": "small_task.set_done",
        "code": "NOT_FOUND", "reason": "task_not_found", "location": "index-B3x_k.js:12:345"
    }))
    .unwrap();
    assert_eq!(ok.command.as_deref(), Some("small_task.set_done"));
    assert_eq!(ok.code, Some(ErrorCode::NotFound));
    assert_eq!(ok.reason.as_deref(), Some("task_not_found"));
    assert_eq!(ok.location.as_deref(), Some("index-B3x_k.js:12:345"));
}

#[test]
fn the_log_file_never_holds_user_text() {
    let dir = tempfile::tempdir().unwrap();
    let log = ErrorLog::new(dir.path());
    log.record(&hostile_event(1));
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        assert_no_secrets(&std::fs::read_to_string(entry.unwrap().path()).unwrap());
    }
}

#[test]
fn the_report_never_holds_user_text_even_from_a_tampered_log() {
    let dir = tempfile::tempdir().unwrap();
    let log = ErrorLog::new(dir.path());
    log.record(&hostile_event(1));
    let path = dir.path().join("errors.jsonl");
    let mut raw = std::fs::read_to_string(&path).unwrap();
    raw.push_str(&hostile_line(2));
    raw.push_str("\nnot json Hôm nay tôi buồn\n");
    std::fs::write(&path, raw).unwrap();

    let report = render_report(&header(), &log.events(), vn());
    assert_no_secrets(&report);
    assert_eq!(log.events().len(), 2);
}

#[test]
fn the_log_rotates_and_keeps_one_older_file() {
    let dir = tempfile::tempdir().unwrap();
    let log = ErrorLog::with_cap(dir.path(), 2_000);
    for i in 0..200 {
        log.record(&ErrorEvent {
            at_ms: i,
            source: ErrorSource::Command,
            command: Some("task.update".into()),
            code: Some(ErrorCode::Io),
            reason: Some("sqlx_io".into()),
            location: None,
        });
    }
    let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap()).collect();
    assert_eq!(files.len(), 2);
    for f in &files {
        assert!(f.metadata().unwrap().len() <= 2_000);
    }
    let events = log.events();
    assert_eq!(events.last().unwrap().at_ms, 199);
    assert!(events.first().unwrap().at_ms > 0);
    assert!(events.windows(2).all(|w| w[0].at_ms < w[1].at_ms));
}

#[test]
fn the_report_lists_header_then_events_newest_last() {
    let dir = tempfile::tempdir().unwrap();
    let log = ErrorLog::new(dir.path());
    log.record(&ErrorEvent {
        at_ms: 1_766_299_990_000,
        source: ErrorSource::Ui,
        command: None,
        code: None,
        reason: Some("type_error".into()),
        location: Some("index-abc.js:10:20".into()),
    });
    log.record(&ErrorEvent {
        at_ms: 1_766_299_980_000,
        source: ErrorSource::Command,
        command: Some("task.update".into()),
        code: Some(ErrorCode::NotFound),
        reason: Some("task_not_found".into()),
        location: None,
    });
    let report = render_report(&header(), &log.events(), vn());
    assert_eq!(
        report,
        "Self Manager - Báo cáo lỗi\n\
         Phiên bản: 0.2.1\n\
         Nền tảng: windows\n\
         Hệ điều hành: Windows 10.0.19045\n\
         Xuất lúc: 2025-12-21 13:53:20 +07:00\n\
         Số lỗi: 2\n\
         \n\
         2025-12-21 13:53:00 +07:00 | command | command=task.update | code=NOT_FOUND | reason=task_not_found\n\
         2025-12-21 13:53:10 +07:00 | ui | reason=type_error | at=index-abc.js:10:20\n"
    );
}

#[test]
fn an_empty_log_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let report = render_report(&header(), &ErrorLog::new(dir.path()).events(), vn());
    assert!(report.ends_with("Số lỗi: 0\n\nKhông có lỗi nào\n"), "{report}");
}
