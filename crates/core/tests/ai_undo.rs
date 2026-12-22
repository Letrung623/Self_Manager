use std::sync::Arc;

use self_manager_core::ai_undo::{UndoTarget, KEEP_MS};
use self_manager_core::platform::{FakeClock, Platform};
use self_manager_core::service::CoreService;
use self_manager_core::timetable::EventSaveInput;

async fn svc() -> (CoreService, Arc<FakeClock>) {
    let (plat, clock, ..) = Platform::fake_windows();
    (CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap(), clock)
}

fn event(timetable_id: &str, category_id: &str, weekday: i64, start: &str, end: &str) -> EventSaveInput {
    EventSaveInput {
        id: None,
        timetable_id: timetable_id.into(),
        category_id: category_id.into(),
        weekday,
        start: start.into(),
        end: end.into(),
        note: None,
    }
}

/// (weekday, start, end, note) of every event, sorted.
async fn shape(svc: &CoreService, timetable_id: &str) -> Vec<(Option<i64>, Option<String>, Option<String>, Option<String>)> {
    let mut v: Vec<_> = svc
        .timetable_get(timetable_id)
        .await
        .unwrap()
        .events
        .into_iter()
        .map(|e| (e.weekday, e.start, e.end, e.note))
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn an_edited_event_comes_back() {
    let (svc, _) = svc().await;
    let tt = svc.timetable_create(Some("HK2")).await.unwrap();
    let cat = svc.category_save(None, "Học", 1).await.unwrap();
    let saved = svc.event_save(event(&tt.id, &cat.id, 1, "08:00", "09:30")).await.unwrap();
    let before = shape(&svc, &tt.id).await;

    let undo = svc.ai_undo_capture("Claude", "save_event", UndoTarget::Event(saved.event.id.clone())).await.unwrap();
    let mut changed = event(&tt.id, &cat.id, 3, "14:00", "15:00");
    changed.id = Some(saved.event.id.clone());
    changed.note = Some("AI sửa".into());
    svc.event_save(changed).await.unwrap();
    assert_ne!(shape(&svc, &tt.id).await, before);

    let list = svc.ai_undo_list().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].client, "Claude");
    assert_eq!(list[0].timetable_name.as_deref(), Some("HK2"));
    assert_eq!(list[0].expires_at, list[0].created_at + KEEP_MS);

    svc.ai_undo_restore(&undo).await.unwrap();
    assert_eq!(shape(&svc, &tt.id).await, before);
    assert!(svc.ai_undo_list().await.unwrap().is_empty(), "used once, then gone");
    assert!(svc.ai_undo_restore(&undo).await.is_err());
}

#[tokio::test]
async fn a_deleted_timetable_is_rebuilt() {
    let (svc, _) = svc().await;
    let main = svc.timetable_create(Some("Lịch chính")).await.unwrap();
    svc.timetable_activate(&main.id).await.unwrap();
    let tt = svc.timetable_create(Some("Lịch hè")).await.unwrap();
    let cat = svc.category_save(None, "Học", 2).await.unwrap();
    svc.event_save(event(&tt.id, &cat.id, 1, "08:00", "09:30")).await.unwrap();
    svc.event_save(event(&tt.id, &cat.id, 2, "13:00", "15:00")).await.unwrap();
    let before = shape(&svc, &tt.id).await;

    let undo = svc.ai_undo_capture("Claude", "delete_timetable", UndoTarget::Timetable(tt.id.clone())).await.unwrap();
    svc.timetable_delete(&tt.id).await.unwrap();
    assert_eq!(svc.timetable_list().await.unwrap().len(), 1);

    svc.ai_undo_restore(&undo).await.unwrap();
    let list = svc.timetable_list().await.unwrap();
    let rebuilt = list.iter().find(|t| t.name == "Lịch hè").expect("rebuilt");
    assert!(!rebuilt.is_active);
    assert!(list.iter().find(|t| t.name == "Lịch chính").unwrap().is_active, "the active one stays");
    assert_eq!(shape(&svc, &rebuilt.id).await, before);
}

#[tokio::test]
async fn an_activation_is_taken_back() {
    let (svc, _) = svc().await;
    let main = svc.timetable_create(Some("Lịch chính")).await.unwrap();
    svc.timetable_activate(&main.id).await.unwrap();
    let other = svc.timetable_create(Some("Lịch thi")).await.unwrap();

    let undo = svc.ai_undo_capture("Claude", "activate_timetable", UndoTarget::Timetable(other.id.clone())).await.unwrap();
    svc.timetable_activate(&other.id).await.unwrap();
    svc.ai_undo_restore(&undo).await.unwrap();
    let active: Vec<_> = svc.timetable_list().await.unwrap().into_iter().filter(|t| t.is_active).map(|t| t.name).collect();
    assert_eq!(active, ["Lịch chính"]);
}

#[tokio::test]
async fn a_created_and_activated_timetable_is_removed() {
    let (svc, _) = svc().await;
    let main = svc.timetable_create(Some("Lịch chính")).await.unwrap();
    svc.timetable_activate(&main.id).await.unwrap();

    let undo = svc.ai_undo_capture("Claude", "create_timetable", UndoTarget::NewTimetable).await.unwrap();
    let tt = svc.timetable_create(Some("Của AI")).await.unwrap();
    svc.ai_undo_set_timetable(&undo, &tt.id, &tt.name).await.unwrap();
    svc.timetable_activate(&tt.id).await.unwrap();

    svc.ai_undo_restore(&undo).await.unwrap();
    let list = svc.timetable_list().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Lịch chính");
    assert!(list[0].is_active);
}

#[tokio::test]
async fn a_timetable_the_ai_created_is_removed() {
    let (svc, _) = svc().await;
    let undo = svc.ai_undo_capture("Cursor", "create_timetable", UndoTarget::NewTimetable).await.unwrap();
    let tt = svc.timetable_create(Some("Của AI")).await.unwrap();
    svc.ai_undo_set_timetable(&undo, &tt.id, &tt.name).await.unwrap();
    assert_eq!(svc.ai_undo_list().await.unwrap()[0].timetable_name.as_deref(), Some("Của AI"));

    svc.ai_undo_restore(&undo).await.unwrap();
    assert!(svc.timetable_list().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_added_event_and_a_rename_are_taken_back() {
    let (svc, _) = svc().await;
    let tt = svc.timetable_create(Some("HK1")).await.unwrap();
    let cat = svc.category_save(None, "Học", 1).await.unwrap();
    svc.event_save(event(&tt.id, &cat.id, 1, "08:00", "09:30")).await.unwrap();
    let before = shape(&svc, &tt.id).await;

    let add = svc.ai_undo_capture("Claude", "save_event", UndoTarget::EventIn(tt.id.clone())).await.unwrap();
    svc.event_save(event(&tt.id, &cat.id, 5, "19:00", "20:00")).await.unwrap();
    let rename = svc.ai_undo_capture("Claude", "rename_timetable", UndoTarget::Timetable(tt.id.clone())).await.unwrap();
    svc.timetable_rename(&tt.id, "Đổi tên").await.unwrap();

    // The older undo takes the timetable back past both changes.
    svc.ai_undo_restore(&add).await.unwrap();
    assert_eq!(shape(&svc, &tt.id).await, before);
    assert_eq!(svc.timetable_get(&tt.id).await.unwrap().timetable.name, "HK1");
    // The newer one is still listed and harmless.
    assert_eq!(svc.ai_undo_list().await.unwrap().len(), 1);
    svc.ai_undo_restore(&rename).await.unwrap();
    assert_eq!(svc.timetable_get(&tt.id).await.unwrap().timetable.name, "HK1");
}

#[tokio::test]
async fn category_changes_are_taken_back() {
    let (svc, _) = svc().await;
    let kept = svc.category_save(None, "Học", 1).await.unwrap();
    let undo = svc.ai_undo_capture("Claude", "save_category", UndoTarget::Categories).await.unwrap();
    svc.category_save(Some(&kept.id), "Học tập", 4).await.unwrap();
    svc.category_save(None, "Của AI", 5).await.unwrap();

    let result = svc.ai_undo_restore(&undo).await.unwrap();
    assert_eq!(result.kept_categories, 0);
    let cats = svc.category_list().await.unwrap();
    let ours: Vec<_> = cats.iter().filter(|c| c.name == "Học" || c.name == "Học tập" || c.name == "Của AI").collect();
    assert_eq!(ours.len(), 1, "{cats:?}");
    assert_eq!((ours[0].name.as_str(), ours[0].color), ("Học", 1));
}

#[tokio::test]
async fn snapshots_expire_after_five_days() {
    let (svc, clock) = svc().await;
    let tt = svc.timetable_create(Some("HK2")).await.unwrap();
    let undo = svc.ai_undo_capture("Claude", "rename_timetable", UndoTarget::Timetable(tt.id.clone())).await.unwrap();
    clock.advance_ms(KEEP_MS - 1000);
    assert_eq!(svc.ai_undo_list().await.unwrap().len(), 1);
    clock.advance_ms(2000);
    assert!(svc.ai_undo_list().await.unwrap().is_empty());
    assert!(svc.ai_undo_restore(&undo).await.is_err(), "an expired one cannot be used");
    svc.run_scheduler().await.unwrap();
    let left: (i64,) = sqlx::query_as("SELECT count(*) FROM ai_undo").fetch_one(&svc.pool).await.unwrap();
    assert_eq!(left.0, 0, "the scheduler deletes it");
}

#[tokio::test]
async fn a_discarded_snapshot_is_not_listed() {
    let (svc, _) = svc().await;
    let undo = svc.ai_undo_capture("Claude", "delete_timetable", UndoTarget::Timetable("missing".into())).await.unwrap();
    svc.ai_undo_discard(&undo).await.unwrap();
    assert!(svc.ai_undo_list().await.unwrap().is_empty());
}
