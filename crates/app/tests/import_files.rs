//! AC-28 with the real bundled PDFium library. Pictures are read by AI since 18/12/2026
//! (owner decision): offline they are refused with a pointer to AI import.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use self_manager_app_lib::reading::PdfiumReader;
use self_manager_core::error::ErrorCode;
use self_manager_core::platform::{FakeWeb, Platform};
use self_manager_core::service::CoreService;

fn here(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(p)
}

async fn service_with(web: Arc<FakeWeb>) -> CoreService {
    let (mut plat, ..) = Platform::fake_windows();
    plat.pdf = Arc::new(PdfiumReader::new(&here("resources/reading")));
    plat.web = web;
    CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap()
}

async fn service() -> CoreService {
    service_with(Arc::new(FakeWeb::default())).await
}

const EXPECTED: [&str; 8] = [
    "2 13:00-14:45 Tiếng Anh B1.1 @G3.205",
    "3 07:00-08:45 Mạng máy tính @G8.104",
    "3 08:50-11:35 An ninh mạng @G8.104",
    "4 07:00-09:40 Phân tích thiết kế hệ thống thông tin @G8.104",
    "4 09:50-11:35 Mạng máy tính @G8.104",
    "4 13:00-14:45 Tiếng Anh B1.1 @G3.205",
    "5 07:00-09:40 Phát triển ứng dụng Web @G8.205",
    "6 07:00-09:40 Học máy @G3.103",
];

#[tokio::test]
async fn ac_28_import_school_layouts_offline() {
    let svc = service().await;
    let mut failures = Vec::new();
    for file in ["grid.pdf", "list.pdf"] {
        let path = here("../core/tests/fixtures").join(file);
        let r = match svc.timetable_import(path.to_str().unwrap()).await {
            Ok(r) => r,
            Err(e) => {
                failures.push(format!("{file}: {e:?}"));
                continue;
            }
        };
        assert!(!r.timetable.is_active);
        let cats = svc.category_list().await.unwrap();
        let got: Vec<String> = r
            .events
            .iter()
            .map(|e| {
                assert!(e.needs_review);
                let cat = cats.iter().find(|c| Some(&c.id) == e.category_id.as_ref()).unwrap();
                format!(
                    "{} {}-{} {} @{}",
                    e.weekday.unwrap(),
                    e.start.as_deref().unwrap(),
                    e.end.as_deref().unwrap(),
                    cat.name,
                    e.note.as_deref().unwrap_or("")
                )
            })
            .collect();
        if got != EXPECTED {
            failures.push(format!("{file}: {got:#?}\nskipped {:?}", r.skipped));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[tokio::test]
async fn ac_28_pictures_offline_point_to_ai_import() {
    let svc = service().await;
    for file in ["grid_1000.png", "list_1300.png"] {
        let path = here("../core/tests/fixtures").join(file);
        let err = svc.timetable_import(path.to_str().unwrap()).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::Unsupported);
        assert_eq!(err.details.reason, "image_needs_ai");
    }
    assert!(svc.timetable_list().await.unwrap().is_empty());
}

#[tokio::test]
async fn ac_29_no_table_creates_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("anh.png");
    image::GrayImage::from_pixel(600, 400, image::Luma([240])).save(&path).unwrap();
    let web = Arc::new(FakeWeb::default());
    let svc = service_with(web.clone()).await;
    svc.ai_save("groq", None, None, "gsk_test_key_1234", "123456").await.unwrap();
    web.reply(200, r#"{"choices":[{"message":{"content":"{\"rows\":[]}"}}]}"#);
    let err = svc.timetable_import_ai(path.to_str().unwrap(), "123456").await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);
    assert_eq!(err.message, "Không đọc được lịch trong file này");
    assert!(svc.timetable_list().await.unwrap().is_empty());
}
