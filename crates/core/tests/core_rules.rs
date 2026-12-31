use std::sync::Arc;

use chrono::{FixedOffset, TimeZone};
use proptest::prelude::*;
use self_manager_core::error::ErrorCode;
use self_manager_core::goals::GoalLevel;
use self_manager_core::penalties::PenaltyState;
use self_manager_core::platform::{FakeAlarm, FakeClock, FakeFiles, Platform};
use self_manager_core::pomodoro::{SmallTaskPatch, TimerPart, TimerPhase, TimerStatus};
use self_manager_core::service::CoreService;
use self_manager_core::settings::{SettingsPatch, TimerMode};
use self_manager_core::tasks::{Quadrant, TaskPatch};
use self_manager_core::timetable::EventSaveInput;

fn local_ms(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> i64 {
    let offset = FixedOffset::east_opt(7 * 3600).unwrap();
    offset
        .with_ymd_and_hms(y, m, d, hh, mm, ss)
        .single()
        .unwrap()
        .timestamp_millis()
}

async fn setup() -> (
    CoreService,
    Arc<FakeClock>,
    Arc<FakeAlarm>,
    Arc<FakeFiles>,
) {
    let (plat, clock, alarm, _secrets, files, _events) = Platform::fake_windows();
    let svc = CoreService::open_in_memory("TestLaptop", Arc::new(plat))
        .await
        .unwrap();
    (svc, clock, alarm, files)
}

#[tokio::test]
async fn ac_01_move_to_important_sets_due() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Viết phương pháp").await.unwrap();
    let due = local_ms(2026, 12, 22, 21, 0, 0);
    let moved = svc
        .task_move(&t.id, Quadrant::Important, Some(due), None)
        .await
        .unwrap();
    assert_eq!(moved.quadrant, Quadrant::Important);
    assert_eq!(moved.due_at, Some(due));

    let list = svc.task_list(None).await.unwrap();
    assert_eq!(list.inbox.len(), 0);
    assert_eq!(list.important.len(), 1);
}

#[tokio::test]
async fn ac_02_cancel_or_past_due_keeps_inbox() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Task 1").await.unwrap();
    let past_due = local_ms(2026, 12, 16, 12, 59, 0);
    let err = svc
        .task_move(&t.id, Quadrant::Important, Some(past_due), None)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);
    let list = svc.task_list(None).await.unwrap();
    assert_eq!(list.inbox.len(), 1);
    assert_eq!(list.important.len(), 0);
}

#[tokio::test]
async fn ac_03_due_within_72h_lands_in_deadline() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let t = svc.task_create("IPv4").await.unwrap();
    let due = local_ms(2026, 12, 18, 7, 0, 0);
    let moved = svc
        .task_move(&t.id, Quadrant::Important, Some(due), None)
        .await
        .unwrap();
    assert_eq!(moved.quadrant, Quadrant::Deadline);
    assert_eq!(moved.auto_pushed_from, Some(Quadrant::Important));
}

#[tokio::test]
async fn ac_04_auto_push_at_exactly_72h() {
    let (svc, clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Boundary 72h").await.unwrap();
    let due = local_ms(2026, 12, 22, 21, 0, 0);
    svc.task_move(&t.id, Quadrant::Important, Some(due), None)
        .await
        .unwrap();

    clock.set_local(2026, 12, 19, 20, 59, 0);
    svc.run_scheduler().await.unwrap();
    let list1 = svc.task_list(None).await.unwrap();
    assert_eq!(list1.important.len(), 1);
    assert_eq!(list1.deadline.len(), 0);

    clock.set_local(2026, 12, 19, 21, 0, 0);
    svc.run_scheduler().await.unwrap();
    let list2 = svc.task_list(None).await.unwrap();
    assert_eq!(list2.important.len(), 0);
    assert_eq!(list2.deadline.len(), 1);
    assert_eq!(list2.deadline[0].auto_pushed_from, Some(Quadrant::Important));
}

#[tokio::test]
async fn ac_05_delegated_never_pushed_or_overdue() {
    let (svc, clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Nhờ Đức").await.unwrap();
    let due = local_ms(2026, 12, 17, 9, 0, 0);
    svc.task_move(&t.id, Quadrant::Delegated, Some(due), None)
        .await
        .unwrap();

    clock.set_local(2026, 12, 18, 12, 0, 0);
    let created = svc.run_scheduler().await.unwrap();
    assert!(created.is_empty());
    let list = svc.task_list(None).await.unwrap();
    assert_eq!(list.delegated.len(), 1);
    assert!(!list.delegated[0].overdue);
    assert!(list.pending_penalties.is_empty());
}

#[tokio::test]
async fn ac_06_overdue_one_second_after_due() {
    let (svc, clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Deadline check").await.unwrap();
    let due = local_ms(2026, 12, 16, 23, 59, 0);
    svc.task_move(&t.id, Quadrant::Deadline, Some(due), None)
        .await
        .unwrap();

    clock.set_local(2026, 12, 16, 23, 59, 0);
    let list_eq = svc.task_list(None).await.unwrap();
    assert!(!list_eq.deadline[0].overdue);

    clock.set_local(2026, 12, 16, 23, 59, 1);
    let list_after = svc.task_list(None).await.unwrap();
    assert!(list_after.deadline[0].overdue);
}

#[tokio::test]
async fn ac_07_default_and_own_penalty_fire() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        default_penalty_overdue: Some(Some("Không xem YouTube 2 ngày".into())),
        ..Default::default()
    })
    .await
    .unwrap();

    let t = svc.task_create("Nộp báo cáo").await.unwrap();
    let due = local_ms(2026, 12, 16, 20, 0, 0);
    svc.task_move(&t.id, Quadrant::Deadline, Some(due), None)
        .await
        .unwrap();
    svc.task_update(
        &t.id,
        TaskPatch {
            penalty: Some(Some("Rửa chén 3 ngày".into())),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    clock.set_local(2026, 12, 16, 20, 0, 1);
    let created = svc.run_scheduler().await.unwrap();
    assert_eq!(created.len(), 2);
    let list = svc.task_list(None).await.unwrap();
    assert_eq!(list.pending_penalties.len(), 2);
}

#[tokio::test]
async fn ac_08_penalty_fires_once_per_task() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        default_penalty_overdue: Some(Some("Không xem YouTube 2 ngày".into())),
        ..Default::default()
    })
    .await
    .unwrap();

    let t = svc.task_create("Once per task").await.unwrap();
    let due1 = local_ms(2026, 12, 16, 14, 0, 0);
    svc.task_move(&t.id, Quadrant::Deadline, Some(due1), None)
        .await
        .unwrap();
    svc.task_update(
        &t.id,
        TaskPatch {
            penalty: Some(Some("Chống đẩy".into())),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    clock.set_local(2026, 12, 16, 14, 1, 0);
    svc.run_scheduler().await.unwrap();
    assert_eq!(svc.task_list(None).await.unwrap().pending_penalties.len(), 2);

    let due2 = local_ms(2026, 12, 16, 18, 0, 0);
    svc.task_update(
        &t.id,
        TaskPatch {
            due_at: Some(Some(due2)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    clock.set_local(2026, 12, 16, 19, 0, 0);
    svc.run_scheduler().await.unwrap();
    assert_eq!(svc.task_list(None).await.unwrap().pending_penalties.len(), 2);

    svc.task_complete(&t.id).await.unwrap();
    svc.task_restore(&t.id, None, None).await.unwrap();
    assert_eq!(svc.task_list(None).await.unwrap().pending_penalties.len(), 2);
}

#[tokio::test]
async fn ac_10_overdue_found_at_next_start() {
    let (svc, clock, _alarm, _files) = setup().await;
    let t = svc.task_create("No penalty text").await.unwrap();
    let due = local_ms(2026, 12, 16, 14, 0, 0);
    svc.task_move(&t.id, Quadrant::Deadline, Some(due), None)
        .await
        .unwrap();

    clock.set_local(2026, 12, 16, 15, 0, 0);
    let created = svc.run_scheduler().await.unwrap();
    assert!(created.is_empty());
    let list = svc.task_list(None).await.unwrap();
    assert!(list.deadline[0].overdue);
    assert!(list.pending_penalties.is_empty());
}

#[tokio::test]
async fn ac_11_mandatory_due_and_details_persist() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Details").await.unwrap();
    let due = local_ms(2026, 12, 22, 21, 0, 0);
    svc.task_move(&t.id, Quadrant::Important, Some(due), None)
        .await
        .unwrap();

    let err = svc
        .task_update(
            &t.id,
            TaskPatch {
                due_at: Some(None),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);

    let updated = svc
        .task_update(
            &t.id,
            TaskPatch {
                link: Some(Some("https://example.com".into())),
                note: Some(Some("Ghi chú".into())),
                reward: Some(Some("Trà sữa".into())),
                penalty: Some(Some("Chạy bộ".into())),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.link.as_deref(), Some("https://example.com"));
    assert_eq!(updated.note.as_deref(), Some("Ghi chú"));
    assert_eq!(updated.reward.as_deref(), Some("Trà sữa"));
    assert_eq!(updated.penalty.as_deref(), Some("Chạy bộ"));
}

#[tokio::test]
async fn ac_12_delete_task_keeps_penalty() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        default_penalty_overdue: Some(Some("Phạt mặc định".into())),
        ..Default::default()
    })
    .await
    .unwrap();
    let t = svc.task_create("Delete me").await.unwrap();
    let due = local_ms(2026, 12, 16, 14, 0, 0);
    svc.task_move(&t.id, Quadrant::Deadline, Some(due), None)
        .await
        .unwrap();
    clock.set_local(2026, 12, 16, 14, 1, 0);
    svc.run_scheduler().await.unwrap();

    svc.task_delete(&t.id).await.unwrap();
    let list = svc.task_list(None).await.unwrap();
    assert!(list.deadline.is_empty());
    assert_eq!(list.pending_penalties.len(), 1);
}

#[tokio::test]
async fn ac_13_complete_and_restore() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Minor task").await.unwrap();
    let due = local_ms(2026, 12, 22, 21, 0, 0);
    svc.task_move(&t.id, Quadrant::Minor, Some(due), None)
        .await
        .unwrap();
    let done = svc.task_complete(&t.id).await.unwrap();
    assert_eq!(done.completed_from, Some(Quadrant::Minor));
    let restored = svc.task_restore(&t.id, None, None).await.unwrap();
    assert_eq!(restored.quadrant, Quadrant::Minor);
    assert!(restored.completed_at.is_none());
}

#[tokio::test]
async fn ac_14_restore_after_due_is_overdue() {
    let (svc, clock, _alarm, _files) = setup().await;
    let t = svc.task_create("Restore overdue").await.unwrap();
    let due = local_ms(2026, 12, 22, 21, 0, 0);
    svc.task_move(&t.id, Quadrant::Important, Some(due), None)
        .await
        .unwrap();
    svc.task_complete(&t.id).await.unwrap();

    clock.set_local(2026, 12, 23, 10, 0, 0);
    let restored = svc.task_restore(&t.id, None, None).await.unwrap();
    assert_eq!(restored.quadrant, Quadrant::Deadline);
    assert!(restored.overdue);
}

#[tokio::test]
async fn ac_15_rollover_list_state() {
    let (svc, clock, _alarm, _files) = setup().await;
    let a = svc.small_task_create("A done").await.unwrap().items[0].id.clone();
    let b = svc.small_task_create("B open").await.unwrap().items[1].id.clone();
    let c = svc.small_task_create("C done repeat").await.unwrap().items[2].id.clone();
    let d = svc.small_task_create("D open repeat").await.unwrap().items[3].id.clone();

    svc.small_task_update(&c, SmallTaskPatch { repeats_daily: Some(true), ..Default::default() })
        .await
        .unwrap();
    svc.small_task_update(&d, SmallTaskPatch { repeats_daily: Some(true), ..Default::default() })
        .await
        .unwrap();

    svc.small_task_set_done(&a, true).await.unwrap();
    svc.small_task_set_done(&c, true).await.unwrap();

    clock.set_local(2026, 12, 17, 0, 0, 1);
    svc.run_scheduler().await.unwrap();

    let list = svc.small_task_list().await.unwrap();
    let ids: Vec<&str> = list.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, vec![b.as_str(), c.as_str(), d.as_str()]);
    assert!(list.items.iter().all(|i| !i.done));
}

#[tokio::test]
async fn ac_16_daily_penalty_only_if_open() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        default_penalty_pomodoro: Some(Some("Chống đẩy 50 cái".into())),
        ..Default::default()
    })
    .await
    .unwrap();

    clock.set_local(2026, 12, 17, 0, 0, 1);
    let created_empty = svc.run_scheduler().await.unwrap();
    assert!(created_empty.is_empty());

    for i in 0..6 {
        let res = svc.small_task_create(&format!("ST {i}")).await.unwrap();
        if i < 5 {
            svc.small_task_set_done(&res.items[i].id, true).await.unwrap();
        }
    }
    clock.set_local(2026, 12, 18, 0, 0, 1);
    let created_one = svc.run_scheduler().await.unwrap();
    assert_eq!(created_one.len(), 1);
    assert_eq!(created_one[0].for_date.as_deref(), Some("2026-12-17"));

    let list = svc.small_task_list().await.unwrap();
    assert_eq!(list.items.len(), 1);
    svc.small_task_set_done(&list.items[0].id, true).await.unwrap();
    clock.set_local(2026, 12, 19, 0, 0, 1);
    let created_all_done = svc.run_scheduler().await.unwrap();
    assert!(created_all_done.is_empty());
}

#[tokio::test]
async fn ac_17_missed_midnights_each_closed_once() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        default_penalty_pomodoro: Some(Some("Chống đẩy".into())),
        ..Default::default()
    })
    .await
    .unwrap();
    let list = svc.small_task_create("Open repeat").await.unwrap();
    let st_id = list.items[0].id.clone();
    svc.small_task_update(
        &st_id,
        SmallTaskPatch {
            repeats_daily: Some(true),
            penalty: Some(Some("Own small task penalty".into())),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    clock.set_local(2026, 12, 19, 8, 0, 0);
    let created = svc.run_scheduler().await.unwrap();
    let defaults: Vec<_> = created
        .iter()
        .filter(|p| p.for_date.is_some() && p.id.starts_with("pomodoro_default:"))
        .collect();
    let owns: Vec<_> = created
        .iter()
        .filter(|p| p.id.starts_with("small_task_own:"))
        .collect();
    assert_eq!(defaults.len(), 3);
    assert_eq!(owns.len(), 1);

    let created2 = svc.run_scheduler().await.unwrap();
    assert!(created2.is_empty());
}

#[tokio::test]
async fn ac_19_continuous_run_120_minutes() {
    let (svc, clock, alarm, _files) = setup().await;
    svc.small_task_create("Do not tick me").await.unwrap();
    let t = svc.timer_start().await.unwrap();
    assert_eq!((t.phase, t.cycle, t.remaining_ms), (Some(TimerPhase::Work), 1, 25 * 60_000));

    clock.advance_ms(120 * 60_000);
    let timer = svc.timer_get().await.unwrap();
    assert_eq!(timer.status, TimerStatus::Idle);
    assert_eq!(timer.sessions_today, 4);
    assert_eq!(timer.focus_minutes_today, 100);
    assert_eq!(alarm.rings.lock().unwrap().len(), 8);
    let list = svc.small_task_list().await.unwrap();
    assert_eq!(list.done, 0);

    let t = svc.timer_start().await.unwrap();
    assert_eq!((t.phase, t.cycle), (Some(TimerPhase::Work), 1));
}

#[tokio::test]
async fn ac_20_stepwise_stops_after_each_round() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        timer_mode: Some(TimerMode::Stepwise),
        ..Default::default()
    })
    .await
    .unwrap();

    svc.timer_start().await.unwrap();
    clock.advance_ms((25 + 5) * 60_000);
    let t1 = svc.timer_get().await.unwrap();
    assert_eq!(t1.status, TimerStatus::Waiting);
    assert_eq!(t1.phase, Some(TimerPhase::Work));
    assert_eq!(t1.cycle, 2);

    let t2 = svc.timer_start().await.unwrap();
    assert_eq!(t2.status, TimerStatus::Running);
    assert_eq!(t2.phase, Some(TimerPhase::Work));
    assert_eq!(t2.cycle, 2);
}

#[tokio::test]
async fn a_new_day_starts_with_a_full_first_work_phase() {
    let (svc, clock, _alarm, _files) = setup().await;

    svc.timer_start().await.unwrap();
    clock.advance_ms(20 * 60_000);
    let t = svc.timer_pause().await.unwrap();
    assert_eq!(t.phase, Some(TimerPhase::Work));
    clock.set_local(2026, 12, 16, 23, 59, 59);
    assert_eq!(svc.timer_get().await.unwrap().status, TimerStatus::Paused);
    clock.set_local(2026, 12, 17, 0, 0, 0);
    assert_eq!(svc.timer_get().await.unwrap().status, TimerStatus::Idle);
    let t = svc.timer_start().await.unwrap();
    assert_eq!((t.phase, t.cycle), (Some(TimerPhase::Work), 1));
    assert_eq!(t.remaining_ms, 25 * 60_000);

    svc.settings_update(SettingsPatch { timer_mode: Some(TimerMode::Stepwise), ..Default::default() })
        .await
        .unwrap();
    clock.set_local(2026, 12, 17, 9, 0, 0);
    let t = svc.timer_get().await.unwrap();
    assert_eq!((t.status, t.cycle), (TimerStatus::Waiting, 2));
    clock.set_local(2026, 12, 18, 9, 0, 0);
    let t = svc.timer_start().await.unwrap();
    assert_eq!((t.phase, t.cycle), (Some(TimerPhase::Work), 1));

    svc.timer_select(TimerPart::Prep).await.unwrap();
    svc.timer_start().await.unwrap();
    clock.advance_ms(60_000);
    assert_eq!(svc.timer_pause().await.unwrap().phase, Some(TimerPhase::Prep));
    clock.set_local(2026, 12, 19, 9, 0, 0);
    let t = svc.timer_get().await.unwrap();
    assert_eq!((t.status, t.phase), (TimerStatus::Idle, None));
    let t = svc.timer_start().await.unwrap();
    assert_eq!(t.phase, Some(TimerPhase::Work));
}

#[tokio::test]
async fn a_preparation_rings_once_and_stops() {
    for mode in [TimerMode::Continuous, TimerMode::Stepwise] {
        let (svc, clock, alarm, _files) = setup().await;
        svc.settings_update(SettingsPatch { timer_mode: Some(mode), ..Default::default() })
            .await
            .unwrap();

        let t = svc.timer_select(TimerPart::Prep).await.unwrap();
        assert_eq!((t.status, t.phase, t.cycle), (TimerStatus::Waiting, Some(TimerPhase::Prep), 1));
        assert_eq!((t.phase_total_ms, t.remaining_ms), (10 * 60_000, 10 * 60_000));
        assert_eq!(t.phase_ends_at, None);

        let t = svc.timer_start().await.unwrap();
        assert_eq!((t.status, t.phase), (TimerStatus::Running, Some(TimerPhase::Prep)));
        assert_eq!(*alarm.scheduled.lock().unwrap(), [t.phase_ends_at.unwrap()]);

        clock.advance_ms(60 * 60_000);
        let t = svc.timer_get().await.unwrap();
        assert_eq!((t.status, t.phase, t.sessions_today), (TimerStatus::Idle, None, 0));
        let rings = alarm.rings.lock().unwrap().clone();
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].0, "Hết giờ chuẩn bị");

        let t = svc.timer_start().await.unwrap();
        assert_eq!((t.phase, t.cycle), (Some(TimerPhase::Work), 1));
    }
}

#[tokio::test]
async fn switching_parts_drops_the_run_and_keeps_finished_sessions() {
    let (svc, clock, alarm, _files) = setup().await;
    svc.timer_start().await.unwrap();
    clock.advance_ms((25 + 5 + 10) * 60_000);
    let running = svc.timer_get().await.unwrap();
    assert_eq!((running.phase, running.cycle), (Some(TimerPhase::Work), 2));

    let scheduled = alarm.scheduled.lock().unwrap().clone();
    assert_eq!(svc.timer_select(TimerPart::Focus).await.unwrap(), running);
    assert_eq!(*alarm.scheduled.lock().unwrap(), scheduled);

    let t = svc.timer_select(TimerPart::Prep).await.unwrap();
    assert_eq!((t.status, t.phase, t.cycle), (TimerStatus::Waiting, Some(TimerPhase::Prep), 1));
    assert_eq!((t.sessions_today, t.focus_minutes_today), (1, 25));
    assert!(alarm.scheduled.lock().unwrap().is_empty());

    let prep = svc.timer_start().await.unwrap();
    assert_eq!(svc.timer_select(TimerPart::Prep).await.unwrap(), prep);
    let t = svc.timer_select(TimerPart::Focus).await.unwrap();
    assert_eq!((t.status, t.phase), (TimerStatus::Idle, None));
    assert!(alarm.scheduled.lock().unwrap().is_empty());

    clock.advance_ms(60 * 60_000);
    assert_eq!(svc.timer_get().await.unwrap().sessions_today, 1);
}

#[tokio::test]
async fn a_preparation_of_zero_minutes_cannot_run() {
    let set_prep = |m| SettingsPatch { prep_minutes: Some(m), ..Default::default() };
    let (svc, _clock, _alarm, _files) = setup().await;

    svc.timer_select(TimerPart::Prep).await.unwrap();
    svc.settings_update(set_prep(0)).await.unwrap();
    assert_eq!(svc.timer_get().await.unwrap().status, TimerStatus::Idle);

    svc.settings_update(set_prep(3)).await.unwrap();
    svc.timer_select(TimerPart::Prep).await.unwrap();
    svc.timer_start().await.unwrap();
    svc.timer_reset_phase().await.unwrap();
    svc.settings_update(set_prep(0)).await.unwrap();
    assert_eq!(svc.timer_get().await.unwrap().status, TimerStatus::Idle);

    let err = svc.timer_select(TimerPart::Prep).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);
    assert_eq!(svc.timer_start().await.unwrap().phase, Some(TimerPhase::Work));
}

#[tokio::test]
async fn a_phase_running_over_midnight_goes_on() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.settings_update(SettingsPatch {
        timer_mode: Some(TimerMode::Stepwise),
        ..Default::default()
    })
    .await
    .unwrap();
    clock.set_local(2026, 12, 16, 23, 50, 0);
    svc.timer_start().await.unwrap();
    clock.set_local(2026, 12, 17, 0, 5, 0);
    let t = svc.timer_get().await.unwrap();
    assert_eq!((t.status, t.remaining_ms), (TimerStatus::Running, 10 * 60_000));
    clock.set_local(2026, 12, 17, 0, 30, 0);
    let t = svc.timer_get().await.unwrap();
    assert_eq!((t.status, t.cycle), (TimerStatus::Waiting, 2));
    assert_eq!(t.sessions_today, 1);
}

#[tokio::test]
async fn ac_21_reset_phase_records_nothing() {
    let (svc, clock, _alarm, _files) = setup().await;
    svc.timer_start().await.unwrap();
    clock.advance_ms(1000);
    let t = svc.timer_reset_phase().await.unwrap();
    assert_eq!(t.status, TimerStatus::Paused);
    assert_eq!(t.remaining_ms, 25 * 60_000);
    assert_eq!(t.sessions_today, 0);
}

#[tokio::test]
async fn ac_23_and_ac_24_current_task_and_5_of_4() {
    let (svc, clock, _alarm, _files) = setup().await;
    let l1 = svc.small_task_create("A").await.unwrap();
    let id_a = l1.items[0].id.clone();
    let l2 = svc.small_task_create("B").await.unwrap();
    let id_b = l2.items[1].id.clone();
    assert_eq!(l2.current_id.as_deref(), Some(id_a.as_str()));

    svc.settings_update(SettingsPatch {
        default_reward_pomodoro: Some(Some("Game 1h".into())),
        ..Default::default()
    })
    .await
    .unwrap();

    svc.timer_start().await.unwrap();
    clock.advance_ms(120 * 60_000);
    svc.timer_get().await.unwrap();
    svc.timer_start().await.unwrap();
    clock.advance_ms(25 * 60_000);
    let timer = svc.timer_get().await.unwrap();
    assert_eq!(timer.sessions_today, 5);

    let list_before = svc.small_task_list().await.unwrap();
    assert_eq!(list_before.current_id.as_deref(), Some(id_a.as_str()));

    let list_after_a = svc.small_task_set_done(&id_a, true).await.unwrap();
    assert_eq!(list_after_a.current_id.as_deref(), Some(id_b.as_str()));
    let list_after_b = svc.small_task_set_done(&id_b, true).await.unwrap();
    assert_eq!(list_after_b.done, 2);
    assert_eq!(list_after_b.total, 2);
    assert_eq!(list_after_b.reward_text.as_deref(), Some("Game 1h"));
}

#[tokio::test]
async fn an_event_may_take_any_hours() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let tt = svc.timetable_create(Some("Main")).await.unwrap();
    let cat = svc.category_save(None, "Làm thêm", 1).await.unwrap();
    let event = |weekday: i64, start: &str, end: &str| EventSaveInput {
        id: None,
        timetable_id: tt.id.clone(),
        category_id: cat.id.clone(),
        weekday,
        start: start.into(),
        end: end.into(),
        note: None,
    };

    svc.event_save(event(1, "05:00", "22:00")).await.unwrap();
    svc.event_save(event(7, "23:00", "02:00")).await.unwrap();

    let err = svc.event_save(event(1, "01:00", "03:00")).await.unwrap_err();
    assert_eq!(err.details.reason, "event_overlap");
    svc.event_save(event(1, "02:00", "05:00")).await.unwrap();
    let err = svc.event_save(event(3, "08:00", "08:10")).await.unwrap_err();
    assert_eq!(err.details.reason, "event_too_short");

    svc.timetable_activate(&tt.id).await.unwrap();
    let week = svc.timetable_week().await.unwrap();
    let shown: Vec<_> = week
        .events
        .iter()
        .map(|e| (e.weekday.unwrap(), e.start.clone().unwrap(), e.end.clone().unwrap()))
        .collect();
    let row = |wd: i64, s: &str, e: &str| (wd, s.to_string(), e.to_string());
    assert_eq!(shown, [row(1, "02:00", "05:00"), row(1, "05:00", "22:00"), row(7, "23:00", "02:00")]);

    let f = svc.roadmap_list().await.unwrap().figures;
    assert_eq!((f.total_min, f.fixed_min, f.free_min), (4865, 695, 4170));
}

#[tokio::test]
async fn an_event_is_not_saved_under_another_timetable() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let own = svc.timetable_create(Some("Own")).await.unwrap();
    let other = svc.timetable_create(Some("Other")).await.unwrap();
    let cat = svc.category_save(None, "Toán", 1).await.unwrap();
    let input = |id: Option<String>, timetable_id: &str, start: &str| EventSaveInput {
        id,
        timetable_id: timetable_id.into(),
        category_id: cat.id.clone(),
        weekday: 1,
        start: start.into(),
        end: "10:00".into(),
        note: None,
    };
    let event = svc.event_save(input(None, &own.id, "08:00")).await.unwrap().event;

    let err = svc.event_save(input(Some(event.id.clone()), &other.id, "09:00")).await.unwrap_err();
    assert_eq!((err.code, err.details.reason.as_str()), (ErrorCode::NotFound, "event_not_found"));

    let kept = svc.timetable_get(&own.id).await.unwrap().events;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].start.as_deref(), Some("08:00"));
    assert!(svc.timetable_get(&other.id).await.unwrap().events.is_empty());
}

#[test]
fn a_night_stored_by_an_older_version_moves_to_its_calendar_day() {
    use self_manager_core::timetable::on_calendar_day;
    assert_eq!(on_calendar_day((1, 1560, 1680)), (2, 120, 240));
    assert_eq!(on_calendar_day((7, 1560, 1680)), (1, 120, 240));
    assert_eq!(on_calendar_day((1, 1380, 1500)), (1, 1380, 1500));
}

#[tokio::test]
async fn ac_31_timetables_kept_and_reopened() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let a = svc.timetable_create(Some("A")).await.unwrap();
    svc.timetable_activate(&a.id).await.unwrap();

    let b = svc.timetable_create(Some("B")).await.unwrap();
    svc.timetable_activate(&b.id).await.unwrap();

    let err = svc.timetable_delete(&b.id).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::Conflict);

    svc.timetable_activate(&a.id).await.unwrap();
    let list = svc.timetable_list().await.unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().find(|t| t.id == a.id).unwrap().is_active);
}

#[tokio::test]
async fn ac_32_33_34_36_38_roadmap_and_figures() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let tt = svc.timetable_create(Some("TKB")).await.unwrap();
    svc.timetable_activate(&tt.id).await.unwrap();

    let r = svc.roadmap_save(None, "Học Rust", 3, 120).await.unwrap();
    assert_eq!(r.placement.placed.len(), 3);
    assert_eq!(r.placement.missing, 0);
    let days: std::collections::HashSet<i64> =
        r.placement.placed.iter().map(|s| s.weekday).collect();
    assert_eq!(days.len(), 3);

    svc.roadmap_delete(&r.item.id).await.unwrap();
    let cat = svc.category_save(None, "Fixed", 2).await.unwrap();
    for wd in 1..=4 {
        svc.event_save(EventSaveInput {
            id: None,
            timetable_id: tt.id.clone(),
            category_id: cat.id.clone(),
            weekday: wd,
            start: "07:00".into(),
            end: "11:20".into(),
            note: None,
        })
        .await
        .unwrap();
    }
    svc.event_save(EventSaveInput {
        id: None,
        timetable_id: tt.id.clone(),
        category_id: cat.id.clone(),
        weekday: 5,
        start: "18:30".into(),
        end: "21:00".into(),
        note: None,
    })
    .await
    .unwrap();
    svc.roadmap_save(None, "R1", 2, 120).await.unwrap();
    svc.roadmap_save(None, "R2", 2, 120).await.unwrap();
    svc.roadmap_save(None, "R3", 2, 120).await.unwrap();
    let rm_list = svc.roadmap_list().await.unwrap();
    assert_eq!(rm_list.figures.fixed_min, 1190);
    assert_eq!(rm_list.figures.roadmap_min, 720);
    assert_eq!(rm_list.figures.free_min, 2955);

    let target_slot = rm_list.items[0].slots[0].clone();
    let save_res = svc
        .event_save(EventSaveInput {
            id: None,
            timetable_id: tt.id.clone(),
            category_id: cat.id.clone(),
            weekday: target_slot.weekday,
            start: target_slot.start.clone(),
            end: target_slot.end.clone(),
            note: Some("Fixed override".into()),
        })
        .await
        .unwrap();
    assert_eq!(save_res.moved.len(), 1);
    assert_eq!(save_res.moved[0].placed.len(), 1);
}

#[tokio::test]
async fn ac_33_and_34_partial_and_full() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let tt = svc.timetable_create(Some("Full")).await.unwrap();
    let cat = svc.category_save(None, "Busy", 3).await.unwrap();

    for wd in 1..=7 {
        if wd != 1 {
            svc.event_save(EventSaveInput {
                id: None,
                timetable_id: tt.id.clone(),
                category_id: cat.id.clone(),
                weekday: wd,
                start: "07:00".into(),
                end: "11:35".into(),
                note: None,
            })
            .await
            .unwrap();
        }
        if wd != 2 {
            svc.event_save(EventSaveInput {
                id: None,
                timetable_id: tt.id.clone(),
                category_id: cat.id.clone(),
                weekday: wd,
                start: "13:00".into(),
                end: "17:30".into(),
                note: None,
            })
            .await
            .unwrap();
        }
        svc.event_save(EventSaveInput {
            id: None,
            timetable_id: tt.id.clone(),
            category_id: cat.id.clone(),
            weekday: wd,
            start: "18:30".into(),
            end: "21:00".into(),
            note: None,
        })
        .await
        .unwrap();
    }
    svc.event_save(EventSaveInput {
        id: None,
        timetable_id: tt.id.clone(),
        category_id: cat.id.clone(),
        weekday: 1,
        start: "09:00".into(),
        end: "11:35".into(),
        note: None,
    })
    .await
    .unwrap();
    svc.event_save(EventSaveInput {
        id: None,
        timetable_id: tt.id.clone(),
        category_id: cat.id.clone(),
        weekday: 2,
        start: "15:00".into(),
        end: "17:30".into(),
        note: None,
    })
    .await
    .unwrap();

    svc.timetable_activate(&tt.id).await.unwrap();

    let res = svc.roadmap_save(None, "Partial", 3, 120).await.unwrap();
    assert_eq!(res.placement.placed.len(), 2);
    assert_eq!(res.placement.missing, 1);

    let res2 = svc.roadmap_save(None, "FullItem", 2, 120).await.unwrap();
    assert_eq!(res2.placement.placed.len(), 0);
    assert_eq!(res2.placement.missing, 2);
    assert_eq!(svc.roadmap_list().await.unwrap().items.len(), 2);
}

#[tokio::test]
async fn ac_39_40_41_goals_and_p08() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let y = svc.goal_save(None, GoalLevel::Year, None, "Year 1").await.unwrap();
    let q = svc
        .goal_save(None, GoalLevel::Quarter, Some(&y.id), "Quarter 1")
        .await
        .unwrap();
    assert_eq!(q.progress_percent, None);

    let err = svc
        .goal_save(None, GoalLevel::Week, Some(&y.id), "Bad parent")
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);

    let w1 = svc
        .goal_save(None, GoalLevel::Week, Some(&q.id), "Week 1")
        .await
        .unwrap();
    let w2 = svc
        .goal_save(None, GoalLevel::Week, Some(&q.id), "Week 2")
        .await
        .unwrap();
    let w3 = svc
        .goal_save(None, GoalLevel::Week, Some(&q.id), "Week 3")
        .await
        .unwrap();

    svc.goal_set_achieved(&w1.id, true).await.unwrap();
    let tree = svc.goal_tree().await.unwrap();
    let q_now = tree.iter().find(|g| g.id == q.id).unwrap();
    assert_eq!(q_now.progress_percent, Some(33));

    svc.goal_set_achieved(&w2.id, true).await.unwrap();
    svc.goal_set_achieved(&w3.id, true).await.unwrap();
    let tree2 = svc.goal_tree().await.unwrap();
    let q_now2 = tree2.iter().find(|g| g.id == q.id).unwrap();
    assert_eq!(q_now2.progress_percent, Some(100));
    assert!(!q_now2.achieved);

    let w4 = svc
        .goal_save(None, GoalLevel::Week, Some(&q.id), "Week 4")
        .await
        .unwrap();
    let t = svc.goal_to_task(&w4.id).await.unwrap();
    let dup = svc.goal_to_task(&w4.id).await.unwrap_err();
    assert_eq!(dup.code, ErrorCode::Conflict);
    svc.task_move(&t.id, Quadrant::Deadline, None, None)
        .await
        .unwrap();
    svc.task_complete(&t.id).await.unwrap();
    let tree3 = svc.goal_tree().await.unwrap();
    let w4_after = tree3.iter().find(|g| g.id == w4.id).unwrap();
    assert!(!w4_after.achieved);
    assert_eq!(tree3.len(), 6);

    let wrong_cnt = svc.goal_delete(&y.id, 1).await.unwrap_err();
    assert_eq!(wrong_cnt.code, ErrorCode::Conflict);
    assert_eq!(wrong_cnt.details.count, Some(6));

    let deleted = svc.goal_delete(&y.id, 6).await.unwrap();
    assert_eq!(deleted, 6);
    assert!(svc.goal_tree().await.unwrap().is_empty());
}

#[tokio::test]
async fn p_01_p_02_p_03() {
    let (svc, clock, _alarm, files) = setup().await;

    let t = svc.task_create("No due").await.unwrap();
    let err = svc
        .task_move(&t.id, Quadrant::Important, None, None)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Validation);

    svc.task_update(
        &t.id,
        TaskPatch {
            link: Some(Some("javascript:alert(1)".into())),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let bad_link = svc.task_open_link(&t.id).await.unwrap_err();
    assert_eq!(bad_link.code, ErrorCode::Unsupported);
    assert!(files.opened_urls.lock().unwrap().is_empty());

    svc.task_update(
        &t.id,
        TaskPatch {
            link: Some(Some("https://rust-lang.org".into())),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    svc.task_open_link(&t.id).await.unwrap();
    assert_eq!(files.opened_urls.lock().unwrap().len(), 1);

    svc.settings_update(SettingsPatch {
        default_penalty_overdue: Some(Some("Phạt".into())),
        ..Default::default()
    })
    .await
    .unwrap();
    let due = local_ms(2026, 12, 16, 14, 0, 0);
    svc.task_move(&t.id, Quadrant::Deadline, Some(due), None)
        .await
        .unwrap();
    clock.set_local(2026, 12, 16, 14, 0, 1);
    svc.run_scheduler().await.unwrap();
    let list = svc.task_list(None).await.unwrap();
    let pid = list.pending_penalties[0].id.clone();
    let served = svc.penalty_serve(&pid).await.unwrap();
    assert_eq!(served.state, PenaltyState::Served);
    let err_again = svc.penalty_serve(&pid).await.unwrap_err();
    assert_eq!(err_again.code, ErrorCode::Conflict);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn p_07_placement_invariants(
        seed in 1u64..1000,
        priority in 1i64..=3,
        session_slots in 2i64..=8,
        night in any::<bool>(),
    ) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let (mut plat, _clock, _alarm, _secrets, _files, _events) = Platform::fake_windows();
            plat.random = Arc::new(self_manager_core::platform::FakeRandom::new(seed));
            let svc = CoreService::open_in_memory("PropWin", Arc::new(plat)).await.unwrap();
            svc.settings_update(SettingsPatch { night_enabled: Some(night), ..Default::default() }).await.unwrap();
            let tt = svc.timetable_create(Some("TT")).await.unwrap();
            let cat = svc.category_save(None, "Fixed", 1).await.unwrap();
            let fixed = svc.event_save(EventSaveInput {
                id: None,
                timetable_id: tt.id.clone(),
                category_id: cat.id,
                weekday: 1,
                start: "07:00".into(),
                end: "09:00".into(),
                note: None,
            }).await.unwrap();
            svc.timetable_activate(&tt.id).await.unwrap();

            let mins = session_slots * 15;
            let _res = svc.roadmap_save(None, "PropItem", priority, mins).await.unwrap();
            let week = svc.timetable_week().await.unwrap();

            prop_assert!(week.events.iter().any(|e| e.id == fixed.event.id && e.start.as_deref() == Some("07:00")));
            for ev in &week.events {
                prop_assert!(ev.issues.is_empty(), "event has issues: {:?}", ev.issues);
            }
            Ok(())
        })?;
    }
}

#[tokio::test]
async fn tasks_can_be_reordered_inside_their_board() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let titles = |l: &[self_manager_core::tasks::Task]| {
        l.iter().map(|t| t.title.clone()).collect::<Vec<_>>().join("")
    };
    let due = local_ms(2026, 12, 18, 21, 0, 0);
    let mut ids = Vec::new();
    for name in ["A", "B", "C"] {
        let t = svc.task_create(name).await.unwrap();
        svc.task_move(&t.id, Quadrant::Important, Some(due), None).await.unwrap();
        ids.push(t.id);
    }

    svc.task_reorder(&ids[2], None).await.unwrap();
    assert_eq!(titles(&svc.task_list(None).await.unwrap().deadline), "CAB");
    let moved = svc.task_reorder(&ids[2], Some(&ids[0])).await.unwrap();
    assert_eq!(titles(&svc.task_list(None).await.unwrap().deadline), "ACB");
    assert_eq!(moved.auto_pushed_from, Some(Quadrant::Important));
    assert_eq!(moved.due_at, Some(due));

    for _ in 0..20 {
        for id in &ids {
            svc.task_reorder(id, None).await.unwrap();
        }
        assert_eq!(titles(&svc.task_list(None).await.unwrap().deadline), "CBA");
    }

    let waiting = svc.task_create("D").await.unwrap();
    let e = svc.task_reorder(&waiting.id, Some(&ids[0])).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    svc.task_complete(&ids[0]).await.unwrap();
    let e = svc.task_reorder(&ids[0], None).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict);
}

#[tokio::test]
async fn small_tasks_keep_their_order_after_many_moves_to_the_top() {
    let (svc, _clock, _alarm, _files) = setup().await;
    for name in ["A", "B", "C"] {
        svc.small_task_create(name).await.unwrap();
    }
    for _ in 0..20 {
        let list = svc.small_task_list().await.unwrap();
        let last = list.items.last().unwrap().id.clone();
        let list = svc.small_task_reorder(&last, None).await.unwrap();
        assert_eq!(list.items[0].id, last);
    }
}

#[tokio::test]
async fn a_kept_task_stays_in_its_board_until_it_is_due() {
    let (svc, clock, _alarm, _files) = setup().await;
    let titles = |l: &[self_manager_core::tasks::Task]| {
        l.iter().map(|t| t.title.clone()).collect::<Vec<_>>().join("")
    };
    svc.settings_update(SettingsPatch {
        default_penalty_overdue: Some(Some("Phạt".into())),
        ..Default::default()
    })
    .await
    .unwrap();
    let far = local_ms(2026, 12, 30, 21, 0, 0);
    let due = local_ms(2026, 12, 18, 21, 0, 0);
    let mut ids = Vec::new();
    for name in ["A", "B"] {
        let t = svc.task_create(name).await.unwrap();
        svc.task_move(&t.id, Quadrant::Important, Some(far), None).await.unwrap();
        ids.push(t.id);
    }
    let x = svc.task_create("X").await.unwrap().id;
    let push = || svc.task_move(&x, Quadrant::Important, Some(due), None);

    for (after, order) in [(None, "ABX"), (Some(None), "XAB"), (Some(Some(ids[0].as_str())), "AXB")] {
        assert_eq!(push().await.unwrap().quadrant, Quadrant::Deadline);
        let kept = svc.task_keep_in_board(&x, after).await.unwrap();
        assert_eq!((kept.quadrant, kept.due_at), (Quadrant::Important, Some(due)));
        assert_eq!(kept.auto_pushed_from, None);
        svc.run_scheduler().await.unwrap();
        svc.task_update(&x, TaskPatch { note: Some(Some("n".into())), ..Default::default() }).await.unwrap();
        svc.task_reorder(&ids[0], None).await.unwrap();
        svc.task_reorder(&ids[1], Some(&ids[0])).await.unwrap();
        svc.task_keep_in_board(&x, None).await.unwrap_err();
        assert!(svc.task_list(None).await.unwrap().deadline.is_empty());
        push().await.unwrap();
        svc.task_keep_in_board(&x, after).await.unwrap();
        assert_eq!(titles(&svc.task_list(None).await.unwrap().important), order);
    }

    svc.task_complete(&x).await.unwrap();
    assert_eq!(svc.task_restore(&x, None, None).await.unwrap().quadrant, Quadrant::Important);

    clock.set_local(2026, 12, 18, 21, 0, 1);
    svc.run_scheduler().await.unwrap();
    let list = svc.task_list(None).await.unwrap();
    assert_eq!(titles(&list.deadline), "X");
    assert!(list.deadline[0].overdue);
    assert_eq!(list.deadline[0].auto_pushed_from, Some(Quadrant::Important));
    assert_eq!(list.pending_penalties.len(), 1);
    let late = svc.task_keep_in_board(&x, None).await.unwrap_err();
    assert_eq!(late.details.reason, "due_in_past");
}

#[tokio::test]
async fn a_new_due_date_ends_the_keep() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let t = svc.task_create("X").await.unwrap();
    let due = local_ms(2026, 12, 18, 21, 0, 0);
    svc.task_move(&t.id, Quadrant::Minor, Some(due), None).await.unwrap();
    svc.task_keep_in_board(&t.id, None).await.unwrap();
    let set_due = |d: i64| svc.task_update(&t.id, TaskPatch { due_at: Some(Some(d)), ..Default::default() });
    assert_eq!(set_due(due).await.unwrap().quadrant, Quadrant::Minor);
    let pushed = set_due(due + 60_000).await.unwrap();
    assert_eq!(pushed.quadrant, Quadrant::Deadline);
    assert_eq!(pushed.auto_pushed_from, Some(Quadrant::Minor));
}

#[tokio::test]
async fn only_an_open_pushed_task_can_be_kept() {
    let (svc, _clock, _alarm, _files) = setup().await;
    let due = local_ms(2026, 12, 18, 21, 0, 0);
    let t = svc.task_create("X").await.unwrap();
    let reason = async || svc.task_keep_in_board(&t.id, None).await.unwrap_err().details.reason;
    assert_eq!(reason().await, "task_not_pushed");
    svc.task_move(&t.id, Quadrant::Deadline, Some(due), None).await.unwrap();
    assert_eq!(reason().await, "task_not_pushed");
    svc.task_move(&t.id, Quadrant::Important, Some(due), None).await.unwrap();
    svc.task_complete(&t.id).await.unwrap();
    assert_eq!(reason().await, "task_already_completed");
}
