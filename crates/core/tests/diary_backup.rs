use std::sync::Arc;

use self_manager_core::diary::DiaryState;
use self_manager_core::error::ErrorCode;
use self_manager_core::platform::{FakeClock, FakeSecrets, Platform, RecordingEventSink};
use self_manager_core::service::CoreService;
use self_manager_core::settings::SettingsPatch;

const PIN: &str = "482913";
const SECRET_TEXT: &str = "Hôm nay mình lo về buổi bảo vệ";

struct Env {
    svc: CoreService,
    clock: Arc<FakeClock>,
    events: Arc<RecordingEventSink>,
}

async fn open_at(path: &std::path::Path, name: &str) -> (Env, Arc<FakeSecrets>) {
    let (plat, clock, _a, secrets, _f, events) = Platform::fake_windows();
    let svc = CoreService::open(path, name, Arc::new(plat)).await.unwrap();
    (Env { svc, clock, events }, secrets)
}

async fn mem(name: &str, seed: u64) -> Env {
    let (mut plat, clock, _a, _s, _f, events) = Platform::fake_windows();
    plat.random = Arc::new(self_manager_core::platform::FakeRandom::new(seed));
    let svc = CoreService::open_in_memory(name, Arc::new(plat)).await.unwrap();
    Env { svc, clock, events }
}

fn files_contain(dir: &std::path::Path, needle: &[u8]) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|f| {
        std::fs::read(f.path())
            .map(|b| b.windows(needle.len()).any(|w| w == needle))
            .unwrap_or(false)
    })
}

#[tokio::test]
async fn ac_42_no_plaintext_and_auto_lock() {
    let dir = tempfile::tempdir().unwrap();
    let (e, _s) = open_at(&dir.path().join("a.db"), "Laptop").await;
    assert_eq!(e.svc.diary_status().await.unwrap().state, DiaryState::None);
    e.svc.diary_setup(PIN).await.unwrap();
    e.svc.diary_save("2026-12-16", SECRET_TEXT).await.unwrap();
    assert_eq!(e.svc.diary_get("2026-12-16").await.unwrap().text, SECRET_TEXT);
    e.svc.diary_lock("background").await;
    assert!(e.events.events.lock().unwrap().iter().any(|(n, p)| n == "diary_locked"
        && p["reason"] == "background"));
    assert_eq!(e.svc.diary_status().await.unwrap().state, DiaryState::Locked);
    for err in [
        e.svc.diary_get("2026-12-16").await.unwrap_err(),
        e.svc.diary_list(None).await.unwrap_err(),
        e.svc.diary_save("2026-12-16", "x").await.unwrap_err(),
    ] {
        assert_eq!(err.code, ErrorCode::Locked);
    }
    assert!(!files_contain(dir.path(), SECRET_TEXT.as_bytes()));
    assert!(!files_contain(dir.path(), PIN.as_bytes()));
    e.svc.diary_unlock(PIN).await.unwrap();
    assert_eq!(e.svc.diary_get("2026-12-16").await.unwrap().text, SECRET_TEXT);
}

#[tokio::test]
async fn ac_43_pin_delay_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let (plat, clock, ..) = Platform::fake_windows();
    let plat = Arc::new(plat);
    let svc = CoreService::open(&path, "Laptop", plat.clone()).await.unwrap();
    svc.diary_setup(PIN).await.unwrap();
    svc.diary_lock("user").await;
    for _ in 0..5 {
        let err = svc.diary_unlock("000000").await.unwrap_err();
        assert_eq!(err.code, ErrorCode::AuthFailed);
    }
    svc.pool.close().await;
    let svc = CoreService::open(&path, "Laptop", plat).await.unwrap();
    let err = svc.diary_unlock(PIN).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::RateLimited);
    assert_eq!(err.details.retry_after_s, Some(30));
    clock.advance_ms(-3_600_000);
    assert_eq!(svc.diary_unlock(PIN).await.unwrap_err().details.retry_after_s, Some(30));
    clock.advance_ms(3_600_000 + 30_000);
    let err = svc.diary_unlock("111111").await.unwrap_err();
    assert_eq!(err.code, ErrorCode::AuthFailed);
    assert_eq!(svc.diary_status().await.unwrap().retry_after_s, 60);
    clock.advance_ms(60_000);
    svc.diary_unlock(PIN).await.unwrap();
    assert_eq!(svc.diary_status().await.unwrap().retry_after_s, 0);
}

#[tokio::test]
async fn ac_44_diary_keeps_opened_date() {
    let e = mem("Laptop", 1).await;
    e.svc.diary_setup(PIN).await.unwrap();
    e.clock.set_local(2026, 12, 16, 23, 58, 0);
    e.svc.diary_save("2026-12-16", "Trước nửa đêm").await.unwrap();
    e.clock.set_local(2026, 12, 17, 0, 1, 0);
    e.svc.diary_save("2026-12-16", "Trước nửa đêm, viết tiếp").await.unwrap();
    assert_eq!(
        e.svc.diary_get("2026-12-16").await.unwrap().text,
        "Trước nửa đêm, viết tiếp"
    );
    assert_eq!(e.svc.diary_get("2026-12-17").await.unwrap().text, "");
    assert_eq!(e.svc.diary_list(None).await.unwrap().lines.len(), 1);
}

#[tokio::test]
async fn p_10_diary_future_date_and_paging() {
    let e = mem("Laptop", 1).await;
    e.svc.diary_setup(PIN).await.unwrap();
    let err = e.svc.diary_save("2026-12-17", "x").await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);
    e.svc.diary_save("2026-12-15", "   ").await.unwrap();
    for i in 0..55 {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap() + chrono::Duration::days(i);
        e.svc.diary_save(&d.to_string(), &format!("\n  Trang {i}\nhai")).await.unwrap();
    }
    e.svc.diary_save("2026-10-01", "").await.unwrap();
    let p1 = e.svc.diary_list(None).await.unwrap();
    assert_eq!(p1.lines.len(), 50);
    assert_eq!(p1.lines[0].date, "2026-11-24");
    assert_eq!(p1.lines[0].first_line, "Trang 54");
    let p2 = e.svc.diary_list(p1.next.as_deref()).await.unwrap();
    assert_eq!(p2.lines.len(), 4);
    assert_eq!(p2.next, None);
}

#[tokio::test]
async fn ac_46_recovery_code_flow() {
    let e = mem("Laptop", 1).await;
    let code = e.svc.diary_setup(PIN).await.unwrap();
    e.svc.diary_save("2026-12-16", SECRET_TEXT).await.unwrap();
    let code2 = e.svc.diary_new_recovery_code(PIN).await.unwrap();
    assert_ne!(code, code2);
    e.svc.diary_lock("user").await;
    assert_eq!(
        e.svc.diary_recover(&code, "111222").await.unwrap_err().code,
        ErrorCode::AuthFailed
    );
    let typed = code2.to_lowercase().replace('-', " ");
    e.svc.diary_recover(&typed, "111222").await.unwrap();
    assert_eq!(e.svc.diary_get("2026-12-16").await.unwrap().text, SECRET_TEXT);
    e.svc.diary_lock("user").await;
    assert_eq!(e.svc.diary_unlock(PIN).await.unwrap_err().code, ErrorCode::AuthFailed);
    e.svc.diary_unlock("111222").await.unwrap();
    e.svc.diary_change_pin("111222", PIN).await.unwrap();
    e.svc.diary_lock("user").await;
    e.svc.diary_unlock(PIN).await.unwrap();
    assert_eq!(e.svc.diary_get("2026-12-16").await.unwrap().text, SECRET_TEXT);
}

#[tokio::test]
async fn ac_47_erase_needs_exact_phrase() {
    let e = mem("Laptop", 1).await;
    e.svc.diary_setup(PIN).await.unwrap();
    e.svc.diary_save("2026-12-16", SECRET_TEXT).await.unwrap();
    e.svc.diary_lock("user").await;
    for bad in ["xoa nhat ky", "XOA NHAT KY ", "XOA"] {
        assert_eq!(
            e.svc.diary_erase(bad, "111222").await.unwrap_err().code,
            ErrorCode::Validation
        );
    }
    e.svc.diary_erase("XOA NHAT KY", "111222").await.unwrap();
    assert!(e.svc.diary_list(None).await.unwrap().lines.is_empty());
    let left: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM diary_entry WHERE ciphertext IS NOT NULL")
            .fetch_one(&e.svc.pool)
            .await
            .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn ac_48_copied_files_stay_locked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let (e, _s) = open_at(&path, "Laptop").await;
    e.svc.diary_setup(PIN).await.unwrap();
    e.svc.diary_save("2026-12-16", SECRET_TEXT).await.unwrap();
    e.svc.pool.close().await;
    let (other, _s) = open_at(&path, "Laptop").await;
    let st = other.svc.diary_status().await.unwrap();
    assert_eq!(st.state, DiaryState::NeedsRecovery);
    assert_eq!(other.svc.diary_unlock(PIN).await.unwrap_err().code, ErrorCode::Conflict);
}

async fn fill(e: &Env) {
    e.svc.task_create("Báo cáo mạng").await.unwrap();
    e.svc.goal_save(None, self_manager_core::goals::GoalLevel::Year, None, "Ra trường").await.unwrap();
    e.svc.timetable_create(Some("HK1")).await.unwrap();
    e.svc
        .settings_update(SettingsPatch { owner_name: Some(Some("An".into())), ..Default::default() })
        .await
        .unwrap();
}

#[tokio::test]
async fn ac_57_restore_on_fresh_install() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("b.smbackup");
    let file = file.to_str().unwrap();
    let a = mem("Laptop cũ", 1).await;
    fill(&a).await;
    let code = a.svc.diary_setup(PIN).await.unwrap();
    a.svc.diary_save("2026-12-16", SECRET_TEXT).await.unwrap();
    let gif = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    let image = a.svc.note_image_add(gif).await.unwrap();
    let note = a.svc.note_create("Mua sắm", &format!("- [ ] sữa\n![](images/{image})")).await.unwrap();
    let note = a.svc.note_set_color(&note.id, Some("grid")).await.unwrap();
    assert!(a.svc.backup_export("matkhau123", file).await.unwrap());

    let b = mem("Laptop mới", 900_000).await;
    let s = b.svc.backup_inspect(file, "matkhau123").await.unwrap();
    assert_eq!((s.tasks, s.goals, s.timetables, s.notes, s.diary_pages), (1, 1, 1, 1, 1));
    assert!(!s.needs_recovery_code);
    assert_eq!(s.device_name, "Laptop cũ");
    assert_eq!(b.svc.task_list(None).await.unwrap().inbox.len(), 0);

    b.svc.backup_restore(file, "matkhau123", None).await.unwrap();
    b.svc.backup_restore(file, "matkhau123", None).await.unwrap();
    assert_eq!(b.svc.task_list(None).await.unwrap().inbox.len(), 1);
    assert_eq!(b.svc.note_list().await.unwrap().len(), 1);
    assert_eq!(b.svc.note_get(&note.id).await.unwrap(), note);
    assert_eq!(b.svc.note_image_get(image.trim_end_matches(".gif")).await.unwrap().data, gif);
    assert_eq!(b.svc.settings_get().await.unwrap().owner_name.as_deref(), Some("An"));
    assert_eq!(b.svc.diary_status().await.unwrap().state, DiaryState::NeedsRecovery);
    b.svc.diary_recover(&code, "111222").await.unwrap();
    assert_eq!(b.svc.diary_get("2026-12-16").await.unwrap().text, SECRET_TEXT);
}

#[tokio::test]
async fn restore_moves_pages_of_another_diary() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("b.smbackup");
    let file = file.to_str().unwrap();
    let a = mem("Máy A", 1).await;
    let code = a.svc.diary_setup(PIN).await.unwrap();
    a.svc.diary_save("2026-12-16", "Trang của A").await.unwrap();
    a.svc.backup_export("matkhau123", file).await.unwrap();

    let b = mem("Máy B", 900_000).await;
    b.svc.diary_setup("111222").await.unwrap();
    b.svc.diary_save("2026-12-16", "Trang của B").await.unwrap();
    b.svc.diary_lock("user").await;
    assert!(b.svc.backup_inspect(file, "matkhau123").await.unwrap().needs_recovery_code);
    assert_eq!(
        b.svc.backup_restore(file, "matkhau123", None).await.unwrap_err().code,
        ErrorCode::Validation
    );
    assert_eq!(
        b.svc
            .backup_restore(file, "matkhau123", Some("AAAA-AAAA-AAAA-AAAA"))
            .await
            .unwrap_err()
            .code,
        ErrorCode::AuthFailed
    );
    b.svc.backup_restore(file, "matkhau123", Some(&code)).await.unwrap();
    b.svc.diary_unlock("111222").await.unwrap();
    let text = b.svc.diary_get("2026-12-16").await.unwrap().text;
    assert!(text.contains("Trang của A") && text.contains("Trang của B"), "{text}");
    assert_eq!(b.svc.diary_list(None).await.unwrap().lines.len(), 1);
}

#[tokio::test]
async fn ac_58_bad_backup_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("b.smbackup");
    let a = mem("Laptop", 1).await;
    fill(&a).await;
    let path = file.to_str().unwrap();
    assert_eq!(a.svc.backup_export("ngan", path).await.unwrap_err().code, ErrorCode::Validation);
    let too_long = a.svc.backup_export(&"m".repeat(201), path).await.unwrap_err();
    assert_eq!(too_long.message, "Mật khẩu tối đa 200 ký tự");
    let nowhere = dir.path().join("khong/co/b.smbackup");
    assert_eq!(
        a.svc.backup_export("matkhau123", nowhere.to_str().unwrap()).await.unwrap_err().code,
        ErrorCode::Io
    );
    a.svc.backup_export("matkhau123", path).await.unwrap();
    let good = std::fs::read(&file).unwrap();

    let b = mem("Mới", 900_000).await;
    let mut flipped = good.clone();
    *flipped.last_mut().unwrap() ^= 1;
    let mut newer = good.clone();
    newer[4] = 9;
    let cases: [(&[u8], &str, ErrorCode); 5] = [
        (&good, "saimatkhau", ErrorCode::AuthFailed),
        (&flipped, "matkhau123", ErrorCode::AuthFailed),
        (&good[..good.len() / 2], "matkhau123", ErrorCode::AuthFailed),
        (b"khong phai file du phong", "matkhau123", ErrorCode::Validation),
        (&newer, "matkhau123", ErrorCode::Version),
    ];
    for (bytes, pw, code) in cases {
        std::fs::write(&file, bytes).unwrap();
        assert_eq!(b.svc.backup_restore(path, pw, None).await.unwrap_err().code, code);
    }
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        b.svc.backup_restore(path, "matkhau123", None).await.unwrap_err().code,
        ErrorCode::Io
    );
    assert_eq!(b.svc.task_list(None).await.unwrap().inbox.len(), 0);
}

#[tokio::test]
async fn p_13_backup_excludes_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("b.smbackup");
    let a = mem("Laptop", 1).await;
    a.svc.diary_setup(PIN).await.unwrap();
    a.svc.diary_save("2026-12-16", SECRET_TEXT).await.unwrap();
    a.svc.backup_export("matkhau123", file.to_str().unwrap()).await.unwrap();
    let b = mem("Mới", 900_000).await;
    b.svc.backup_restore(file.to_str().unwrap(), "matkhau123", None).await.unwrap();
    let wraps: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM diary_key WHERE pin_wrap IS NOT NULL")
            .fetch_one(&b.svc.pool)
            .await
            .unwrap();
    assert_eq!(wraps, 0);
    let paired: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM paired_device")
        .fetch_one(&b.svc.pool)
        .await
        .unwrap();
    assert_eq!(paired, 0);
}
