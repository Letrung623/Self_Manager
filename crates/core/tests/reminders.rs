use std::sync::Arc;

use chrono::{FixedOffset, TimeZone};
use self_manager_core::platform::{FakeClock, Platform};
use self_manager_core::reminders::Reminder;
use self_manager_core::service::CoreService;
use self_manager_core::settings::SettingsPatch;
use self_manager_core::tasks::{Quadrant, Task, TaskPatch};
use self_manager_core::timetable::EventSaveInput;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEDNESDAY: i64 = 3;

/// A time in December 2026. The 16th is a Wednesday.
fn at(day: u32, hour: u32, min: u32) -> i64 {
    FixedOffset::east_opt(7 * 3600)
        .unwrap()
        .with_ymd_and_hms(2026, 12, day, hour, min, 0)
        .unwrap()
        .timestamp_millis()
}

/// The clock starts at 08:00 on the 16th and the first check has already run.
async fn setup() -> (CoreService, Arc<FakeClock>) {
    let (plat, clock, ..) = Platform::fake_windows();
    clock.set_ms(at(16, 8, 0));
    let svc = CoreService::open_in_memory("Laptop", Arc::new(plat)).await.unwrap();
    assert_eq!(svc.reminders_due().await.unwrap(), []);
    (svc, clock)
}

async fn task(svc: &CoreService, title: &str, quadrant: Quadrant, due_at: i64) -> Task {
    let t = svc.task_create(title).await.unwrap();
    if quadrant == Quadrant::Delegated {
        let patch = TaskPatch { delegate_name: Some(Some("Lan".into())), ..Default::default() };
        svc.task_update(&t.id, patch).await.unwrap();
    }
    svc.task_move(&t.id, quadrant, Some(due_at), None).await.unwrap()
}

async fn event(svc: &CoreService, timetable_id: &str, name: &str, weekday: i64, start: &str, end: &str, note: Option<&str>) {
    let category = svc.category_save(None, name, 1).await.unwrap();
    svc.event_save(EventSaveInput {
        id: None,
        timetable_id: timetable_id.into(),
        category_id: category.id,
        weekday,
        start: start.into(),
        end: end.into(),
        note: note.map(Into::into),
    })
    .await
    .unwrap();
}

/// An active timetable with "Toán" on Wednesday at 13:00.
async fn maths(svc: &CoreService) {
    let tt = svc.timetable_create(Some("HK1")).await.unwrap();
    event(svc, &tt.id, "Toán", WEDNESDAY, "13:00", "15:00", Some("Phòng B201")).await;
    svc.timetable_activate(&tt.id).await.unwrap();
}

async fn set(svc: &CoreService, patch: SettingsPatch) {
    svc.settings_update(patch).await.unwrap();
}

async fn due_at(svc: &CoreService, clock: &FakeClock, ms: i64) -> Vec<(String, String)> {
    clock.set_ms(ms);
    texts(svc.reminders_due().await.unwrap())
}

async fn upcoming(svc: &CoreService, horizon: i64) -> Vec<Reminder> {
    svc.reminders_upcoming(horizon).await.unwrap()
}

fn texts(reminders: Vec<Reminder>) -> Vec<(String, String)> {
    reminders.into_iter().map(|r| (r.title, r.body)).collect()
}

fn text(title: &str, body: &str) -> (String, String) {
    (title.into(), body.into())
}

#[tokio::test]
async fn an_event_is_announced_15_minutes_before_it_starts() {
    let (svc, clock) = setup().await;
    maths(&svc).await;
    assert_eq!(due_at(&svc, &clock, at(16, 12, 44)).await, []);
    assert_eq!(due_at(&svc, &clock, at(16, 12, 45)).await, [text("Sắp tới: Toán", "13:00–15:00 · Phòng B201")]);
    assert_eq!(due_at(&svc, &clock, at(16, 12, 46)).await, []);
}

#[tokio::test]
async fn an_event_repeats_every_week_and_shows_no_empty_note() {
    let (svc, _clock) = setup().await;
    let tt = svc.timetable_create(Some("HK1")).await.unwrap();
    event(&svc, &tt.id, "Lý", WEDNESDAY, "09:00", "10:00", None).await;
    svc.timetable_activate(&tt.id).await.unwrap();
    let plan = upcoming(&svc, 14 * DAY).await;
    assert_eq!(plan.iter().map(|r| r.at_ms).collect::<Vec<_>>(), [at(16, 8, 45), at(23, 8, 45)]);
    assert_eq!(plan[0].body, "09:00–10:00");
    assert_ne!(plan[0].key, plan[1].key);
    assert_eq!(plan, upcoming(&svc, 14 * DAY).await);
}

#[tokio::test]
async fn the_owner_picks_how_long_before_an_event() {
    let (svc, _clock) = setup().await;
    maths(&svc).await;
    set(&svc, SettingsPatch { remind_events_minutes: Some(180), ..Default::default() }).await;
    assert_eq!(upcoming(&svc, DAY).await[0].at_ms, at(16, 10, 0));

    for minutes in [0, 181] {
        let patch = SettingsPatch { remind_events_minutes: Some(minutes), ..Default::default() };
        let err = svc.settings_update(patch).await.unwrap_err();
        assert_eq!(err.details.reason, "invalid_remind_events_minutes");
    }
    assert_eq!(svc.settings_get().await.unwrap().remind_events_minutes, 180);
}

#[tokio::test]
async fn an_event_after_midnight_rings_on_the_next_calendar_day() {
    let (svc, clock) = setup().await;
    set(&svc, SettingsPatch { night_enabled: Some(true), ..Default::default() }).await;
    let tt = svc.timetable_create(Some("Đêm")).await.unwrap();
    event(&svc, &tt.id, "Trực", WEDNESDAY, "00:10", "02:00", None).await;
    event(&svc, &tt.id, "Gác", WEDNESDAY, "05:00", "06:00", None).await;
    svc.timetable_activate(&tt.id).await.unwrap();
    let plan = upcoming(&svc, DAY).await;
    assert_eq!(plan.iter().map(|r| r.at_ms).collect::<Vec<_>>(), [at(16, 23, 55), at(17, 4, 45)]);
    assert_eq!(plan[1].body, "05:00–06:00");

    // Asked again after midnight, the event of the evening before is still ahead.
    clock.set_ms(at(17, 1, 0));
    assert_eq!(upcoming(&svc, DAY).await[0].at_ms, at(17, 4, 45));
}

#[tokio::test]
async fn only_the_active_timetable_reminds() {
    let (svc, _clock) = setup().await;
    maths(&svc).await;
    let new = svc.timetable_create(Some("HK2")).await.unwrap();
    event(&svc, &new.id, "Hoá", WEDNESDAY, "14:00", "15:00", None).await;
    assert_eq!(texts(upcoming(&svc, DAY).await)[0].0, "Sắp tới: Toán");
    svc.timetable_activate(&new.id).await.unwrap();
    assert_eq!(texts(upcoming(&svc, DAY).await), [text("Sắp tới: Hoá", "14:00–15:00")]);
}

#[tokio::test]
async fn a_deadline_is_announced_one_day_and_one_hour_before() {
    let (svc, clock) = setup().await;
    task(&svc, "Nộp báo cáo", Quadrant::Important, at(21, 17, 0)).await;
    assert_eq!(due_at(&svc, &clock, at(20, 16, 59)).await, []);
    assert_eq!(due_at(&svc, &clock, at(20, 17, 0)).await, [text("Còn 1 ngày: Nộp báo cáo", "Hạn 17:00 ngày mai")]);
    // Up to a minute late still names the mark.
    assert_eq!(due_at(&svc, &clock, at(21, 16, 0) + MINUTE).await, [text("Còn 1 giờ: Nộp báo cáo", "Hạn 17:00 hôm nay")]);
    assert_eq!(due_at(&svc, &clock, at(21, 17, 0)).await, []);
}

#[tokio::test]
async fn scheduled_texts_are_written_for_the_time_they_ring() {
    let (svc, _clock) = setup().await;
    task(&svc, "Nộp báo cáo", Quadrant::Minor, at(21, 0, 30)).await;
    let plan = upcoming(&svc, 14 * DAY).await;
    assert_eq!(plan.iter().map(|r| r.at_ms).collect::<Vec<_>>(), [at(20, 0, 30), at(20, 23, 30)]);
    assert_eq!(
        texts(plan),
        [text("Còn 1 ngày: Nộp báo cáo", "Hạn 00:30 ngày mai"), text("Còn 1 giờ: Nộp báo cáo", "Hạn 00:30 ngày mai")]
    );
}

#[tokio::test]
async fn a_task_due_in_three_hours_only_gets_the_hour_mark() {
    let (svc, clock) = setup().await;
    task(&svc, "Gọi điện", Quadrant::Deadline, at(16, 11, 0)).await;
    assert_eq!(upcoming(&svc, DAY).await.len(), 1);
    assert_eq!(due_at(&svc, &clock, at(16, 8, 1)).await, []);
    assert_eq!(due_at(&svc, &clock, at(16, 10, 0)).await, [text("Còn 1 giờ: Gọi điện", "Hạn 11:00 hôm nay")]);
}

#[tokio::test]
async fn finished_and_deleted_tasks_stop_and_a_moved_deadline_is_followed() {
    let (svc, _clock) = setup().await;
    let done = task(&svc, "Xong", Quadrant::Deadline, at(18, 9, 0)).await;
    let gone = task(&svc, "Bỏ", Quadrant::Deadline, at(18, 9, 0)).await;
    let moved = task(&svc, "Dời", Quadrant::Deadline, at(18, 9, 0)).await;
    assert_eq!(upcoming(&svc, 14 * DAY).await.len(), 6);
    svc.task_complete(&done.id).await.unwrap();
    svc.task_delete(&gone.id).await.unwrap();
    let patch = TaskPatch { due_at: Some(Some(at(19, 20, 0))), ..Default::default() };
    svc.task_update(&moved.id, patch).await.unwrap();
    let plan = upcoming(&svc, 14 * DAY).await;
    assert_eq!(plan.iter().map(|r| r.at_ms).collect::<Vec<_>>(), [at(18, 20, 0), at(19, 19, 0)]);
}

#[tokio::test]
async fn unsorted_and_delegated_tasks_never_remind() {
    let (svc, _clock) = setup().await;
    task(&svc, "Nhờ Lan", Quadrant::Delegated, at(18, 9, 0)).await;
    let inbox = svc.task_create("Chưa xếp").await.unwrap();
    let patch = TaskPatch { due_at: Some(Some(at(18, 9, 0))), ..Default::default() };
    svc.task_update(&inbox.id, patch).await.unwrap();
    assert_eq!(upcoming(&svc, 14 * DAY).await, []);
}

#[tokio::test]
async fn each_kind_has_its_own_switch_and_turning_it_on_replays_nothing() {
    let (svc, clock) = setup().await;
    let defaults = svc.settings_get().await.unwrap();
    assert!(defaults.remind_events && defaults.remind_deadlines);
    maths(&svc).await;
    task(&svc, "Gọi điện", Quadrant::Deadline, at(16, 13, 30)).await;

    set(&svc, SettingsPatch { remind_events: Some(false), ..Default::default() }).await;
    assert_eq!(texts(upcoming(&svc, DAY).await), [text("Còn 1 giờ: Gọi điện", "Hạn 13:30 hôm nay")]);
    set(&svc, SettingsPatch { remind_events: Some(true), remind_deadlines: Some(false), ..Default::default() }).await;
    assert_eq!(texts(upcoming(&svc, DAY).await), [text("Sắp tới: Toán", "13:00–15:00 · Phòng B201")]);

    assert_eq!(due_at(&svc, &clock, at(16, 12, 31)).await, []);
    set(&svc, SettingsPatch { remind_deadlines: Some(true), ..Default::default() }).await;
    assert_eq!(due_at(&svc, &clock, at(16, 12, 32)).await, []);
}

#[tokio::test]
async fn after_a_sleep_only_the_last_mark_shows_with_the_time_really_left() {
    let (svc, clock) = setup().await;
    maths(&svc).await;
    task(&svc, "Nộp báo cáo", Quadrant::Important, at(21, 17, 0)).await;
    task(&svc, "Đọc sách", Quadrant::Important, at(21, 20, 0)).await;
    // The event is over; "Nộp báo cáo" passed both marks and "Đọc sách" one.
    assert_eq!(
        due_at(&svc, &clock, at(21, 16, 20)).await,
        [
            text("Còn 3 giờ 40 phút: Đọc sách", "Hạn 20:00 hôm nay"),
            text("Còn 40 phút: Nộp báo cáo", "Hạn 17:00 hôm nay"),
        ]
    );
    assert_eq!(due_at(&svc, &clock, at(21, 16, 21)).await, []);
}

#[tokio::test]
async fn a_restart_or_a_clock_set_back_does_not_repeat_a_reminder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("selfmanager.db");
    let open = || async {
        let (plat, clock, ..) = Platform::fake_windows();
        (CoreService::open(&path, "Laptop", Arc::new(plat)).await.unwrap(), clock)
    };
    let (svc, clock) = open().await;
    assert_eq!(due_at(&svc, &clock, at(16, 8, 0)).await, []);
    task(&svc, "Gọi điện", Quadrant::Deadline, at(16, 11, 0)).await;
    assert_eq!(due_at(&svc, &clock, at(16, 10, 0)).await.len(), 1);
    drop(svc);

    let (svc, clock) = open().await;
    assert_eq!(due_at(&svc, &clock, at(16, 10, 1)).await, []);
    assert_eq!(due_at(&svc, &clock, at(16, 9, 0)).await, []);
    assert_eq!(due_at(&svc, &clock, at(16, 9, 30)).await, []);
}
