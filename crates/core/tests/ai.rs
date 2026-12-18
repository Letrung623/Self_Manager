//! AI image reading: the key is sealed, opened only with its PIN, and read pictures land in
//! step 2 for review like any file import.

use std::sync::Arc;

use self_manager_core::error::ErrorCode;
use self_manager_core::platform::{FakeClock, FakeWeb, Platform};
use self_manager_core::service::CoreService;

const KEY: &str = "gsk_live_abcdefghijklmnop9876";

async fn service() -> (CoreService, Arc<FakeWeb>, Arc<FakeClock>) {
    let (mut plat, clock, ..) = Platform::fake_windows();
    let web = Arc::new(FakeWeb::default());
    plat.web = web.clone();
    (CoreService::open_in_memory("Test", Arc::new(plat)).await.unwrap(), web, clock)
}

fn png(dir: &std::path::Path) -> String {
    let path = dir.join("tkb.png");
    image::RgbImage::from_pixel(800, 500, image::Rgb([250, 250, 250])).save(&path).unwrap();
    path.to_string_lossy().into_owned()
}

#[tokio::test]
async fn picture_becomes_a_timetable_to_review() {
    let (svc, web, _) = service().await;
    let status = svc.ai_save("groq", None, None, KEY, "246810").await.unwrap();
    assert_eq!(status.key_hint.as_deref(), Some("9876"));
    assert_eq!(status.model.as_deref(), Some("qwen/qwen3.6-27b"));
    assert!(status.usable_here);

    let answer = serde_json::json!({ "rows": [
        { "weekday": "Thứ 2", "start": "07:00", "end": "08:45", "subject": "Mạng máy tính", "room": "G8.104" },
        { "weekday": "CN", "start": null, "end": null, "subject": "Bóng đá", "room": "Tiết 1-3" }
    ]})
    .to_string();
    web.reply(200, serde_json::json!({ "choices": [{ "message": { "content": answer } }] }).to_string());
    let dir = tempfile::tempdir().unwrap();
    let r = svc.timetable_import_ai(&png(dir.path()), "246810").await.unwrap();
    assert!(!r.timetable.is_active);
    assert_eq!(r.events.len(), 2);
    assert_eq!(r.events[0].start.as_deref(), Some("07:00"));
    assert!(!r.events[0].needs_review);
    assert!(r.events[1].needs_review);

    let reqs = web.requests.lock().unwrap();
    let (url, headers, body) = &reqs[0];
    assert_eq!(url, "https://api.groq.com/openai/v1/chat/completions");
    assert!(headers.iter().any(|(k, v)| k == "authorization" && v == &format!("Bearer {KEY}")));
    let body: serde_json::Value = serde_json::from_slice(body).unwrap();
    let image = body["messages"][1]["content"][1]["image_url"]["url"].as_str().unwrap();
    assert!(image.starts_with("data:image/jpeg;base64,"));
}

#[tokio::test]
async fn key_is_sealed_and_never_shown() {
    let (svc, _, _) = service().await;
    svc.ai_save("claude", None, None, KEY, "246810").await.unwrap();
    let stored: Vec<u8> = sqlx::query_scalar("SELECT wrap FROM ai_key").fetch_one(&svc.pool).await.unwrap();
    assert!(!stored.windows(KEY.len()).any(|w| w == KEY.as_bytes()));
    let status = serde_json::to_string(&svc.ai_status().await.unwrap()).unwrap();
    assert!(!status.contains(KEY));
}

#[tokio::test]
async fn five_free_tries_then_waits_then_ten_wipe_the_key() {
    let (svc, web, clock) = service().await;
    svc.ai_save("openai", None, None, KEY, "246810").await.unwrap();
    for i in 1..=9 {
        let e = svc.ai_test("000000").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::AuthFailed, "try {i}");
        assert_eq!(e.details.count, Some(10 - i));
        if i >= 5 {
            let wait = svc.ai_test("000000").await.unwrap_err();
            assert_eq!(wait.code, ErrorCode::RateLimited);
            clock.advance_ms(3_600_000);
        }
    }
    assert!(web.requests.lock().unwrap().is_empty());
    let e = svc.ai_test("000000").await.unwrap_err();
    assert_eq!(e.details.reason, "ai_key_wiped");
    assert!(!svc.ai_status().await.unwrap().configured);
    let deleted: Option<i64> =
        sqlx::query_scalar("SELECT deleted_at FROM ai_key").fetch_one(&svc.pool).await.unwrap();
    assert!(deleted.is_some());
}

#[tokio::test]
async fn right_pin_resets_the_count_and_errors_hide_the_key() {
    let (svc, web, _) = service().await;
    svc.ai_save("deepseek", None, Some("deepseek-flash"), KEY, "246810").await.unwrap();
    svc.ai_test("111111").await.unwrap_err();
    web.reply(401, format!(r#"{{"error":{{"message":"Invalid key {KEY}"}}}}"#));
    let e = svc.ai_test("246810").await.unwrap_err();
    assert_eq!(e.details.reason, "ai_key_rejected");
    assert!(!e.message.contains(KEY));
    assert_eq!(svc.ai_status().await.unwrap().tries_left, 10);
}

#[tokio::test]
async fn forget_and_backup_leave_no_key_behind() {
    let (svc, _, _) = service().await;
    svc.ai_save("qwen", Some("us"), None, KEY, "246810").await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sao-luu.smbak");
    svc.backup_export("matkhau123", file.to_str().unwrap()).await.unwrap();
    let (other, _, _) = service().await;
    other.backup_restore(file.to_str().unwrap(), "matkhau123", None).await.unwrap();
    assert!(!other.ai_status().await.unwrap().configured);

    let status = svc.ai_forget().await.unwrap();
    assert!(!status.configured);
    assert_eq!(svc.ai_test("246810").await.unwrap_err().details.reason, "ai_not_set_up");
}
