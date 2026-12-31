use std::path::Path;
use std::sync::Arc;

use self_manager_core::error::ErrorCode;
use self_manager_core::import::{SkipReason, TimetableImportResponse};
use self_manager_core::platform::Platform;
use self_manager_core::service::CoreService;

async fn service() -> CoreService {
    let (plat, ..) = Platform::fake_windows();
    CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap()
}

async fn import(svc: &CoreService, file: &str) -> (Vec<String>, TimetableImportResponse) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(file);
    let r = svc.timetable_import(path.to_str().unwrap()).await.unwrap_or_else(|e| panic!("{file}: {e:?}"));
    let cats = svc.category_list().await.unwrap();
    let lines = r
        .events
        .iter()
        .map(|e| {
            let cat = cats.iter().find(|c| Some(&c.id) == e.category_id.as_ref()).unwrap();
            format!(
                "{} {}-{} {} @{} {}",
                e.weekday.unwrap(),
                e.start.as_deref().unwrap(),
                e.end.as_deref().unwrap(),
                cat.name,
                e.note.as_deref().unwrap_or(""),
                if e.needs_review { "?" } else { "ok" }
            )
        })
        .collect();
    (lines, r)
}

#[tokio::test]
async fn ac_30_import_ics_xlsx_csv() {
    let svc = service().await;
    let (lines, _) = import(&svc, "grid.xlsx").await;
    assert_eq!(
        lines,
        [
            "2 13:00-14:45 Tiếng Anh B1.1 @G3.205 ?",
            "3 07:00-08:45 Mạng máy tính @G8.104 ?",
            "3 08:50-11:35 An ninh mạng @G8.104 ?",
        ]
    );

    let (lines, r) = import(&svc, "list.xlsx").await;
    assert_eq!(lines, ["1 07:00-09:30 Gym @Phòng tập ok", "7 19:30-21:00 Đọc sách @ ok"]);
    let skipped: Vec<_> = r.skipped.iter().map(|s| (s.row, s.reason)).collect();
    assert_eq!(
        skipped,
        [(4, SkipReason::Unreadable), (5, SkipReason::NoTime), (0, SkipReason::Duplicate)]
    );

    let (lines, r) = import(&svc, "list.csv").await;
    assert_eq!(
        lines,
        ["3 07:00-08:45 Mạng máy tính @G8.104 ?", "4 09:50-11:35 Mạng máy tính @G8.104 ?"]
    );
    assert_eq!(r.skipped.len(), 1);

    let (lines, r) = import(&svc, "plain.csv").await;
    assert_eq!(lines, ["3 13:00-14:45 Họp nhóm @Quán A, tầng 2 ok"]);
    assert_eq!(r.skipped[0].reason, SkipReason::Unreadable);

    let (lines, r) = import(&svc, "week.ics").await;
    assert_eq!(
        lines,
        [
            "2 13:00-14:45 Tiếng Anh @ ok",
            "4 13:00-14:45 Tiếng Anh @ ok",
            "6 07:00-09:40 Học máy @G3.103, cơ sở 2 ok",
        ]
    );
    assert_eq!(r.skipped[0].reason, SkipReason::NoTime);

    let cats = svc.category_list().await.unwrap();
    assert_eq!(cats.iter().filter(|c| c.name == "Mạng máy tính").count(), 1);
    assert_eq!(svc.timetable_list().await.unwrap().len(), 5);
}

#[tokio::test]
async fn p_06_import_size_and_type() {
    let svc = service().await;
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| {
        let p = dir.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        p.to_str().unwrap().to_string()
    };
    let big = write("to.csv", &vec![b'a'; 20 * 1024 * 1024 + 1]);
    let fake_pdf = write("gia.pdf", b"khong phai pdf");
    let fake_png = write("gia.png", b"%PDF-1.7");
    let exe = write("a.exe", b"MZ");
    for p in [&big, &fake_pdf, &fake_png, &exe] {
        let e = svc.timetable_import(p).await.unwrap_err();
        assert_eq!(e.code, ErrorCode::Unsupported, "{p}");
    }
    let empty = write("khac.csv", "a,b\n1,2\n".as_bytes());
    let e = svc.timetable_import(&empty).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::Validation);
    let e = svc.timetable_import("Z:/khong/co.csv").await.unwrap_err();
    assert_eq!(e.code, ErrorCode::Io);
    assert!(svc.timetable_list().await.unwrap().is_empty());
}

async fn import_ics(events: &str) -> (Vec<String>, TimetableImportResponse) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("lich.ics");
    let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{events}END:VCALENDAR\r\n");
    std::fs::write(&file, text).unwrap();
    import(&service().await, file.to_str().unwrap()).await
}

#[tokio::test]
async fn ics_utc_repeat_days_follow_the_local_day() {
    let (lines, _) = import_ics(
        "BEGIN:VEVENT\r\nSUMMARY:Ca sang\r\nDTSTART:20261213T230000Z\r\nDTEND:20261214T010000Z\r\n\
         RRULE:FREQ=WEEKLY;BYDAY=SU,TU\r\nEND:VEVENT\r\n",
    )
    .await;
    assert_eq!(lines, ["1 06:00-08:00 Ca sang @ ok", "3 06:00-08:00 Ca sang @ ok"]);
}

#[tokio::test]
async fn ics_event_of_a_whole_day_is_skipped() {
    let (lines, r) = import_ics(
        "BEGIN:VEVENT\r\nSUMMARY:Gym\r\nDTSTART:20261214T070000\r\nDTEND:20261214T080000\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nSUMMARY:Ca ngay\r\nDTSTART:20261214T000000\r\nDTEND:20261215T000000\r\nEND:VEVENT\r\n",
    )
    .await;
    assert_eq!(lines, ["1 07:00-08:00 Gym @ ok"]);
    assert_eq!(r.skipped[0].reason, SkipReason::Unreadable);
}
