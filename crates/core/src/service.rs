use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use sqlx::{Sqlite, SqlitePool, Transaction};
use tokio::sync::{watch, Mutex};

use crate::db;
use crate::diary::Unlocked;
use crate::error::AppResult;
use crate::goals::{self, Goal, GoalLevel};
use crate::notes::images::{self, ImageFile, NoteImage};
use crate::notes::{self, Note, NoteItem, NoteSaved};
use crate::penalties::{self, Penalty};
use crate::platform::Platform;
use crate::pomodoro::{self, SmallTaskList, SmallTaskPatch, Timer, TimerPart};
use crate::reminders::{self, Reminder};
use crate::roadmap::{self, Placement, RoadmapListResponse, RoadmapSaveResponse};
use crate::settings::{self, AppState, Settings, SettingsPatch, SyncStatus};
use crate::sync::merge;
use crate::sync::SyncEngine;
use crate::tasks::{self, Quadrant, Task, TaskListResponse, TaskPatch};
use crate::timetable::{
    self, Category, EventSaveInput, EventSaveResponse, Timetable, TimetableActivateResponse,
    TimetableGetResponse, WeekViewResponse,
};

pub struct CoreService {
    pub pool: SqlitePool,
    pub plat: Arc<Platform>,
    pub(crate) write_lock: Mutex<()>,
    pub(crate) diary: Mutex<Option<Unlocked>>,
    pub(crate) changes: watch::Sender<u64>,
    pub(crate) sync: OnceLock<Arc<SyncEngine>>,
}

impl CoreService {
    pub fn from_pool(pool: SqlitePool, plat: Arc<Platform>) -> Self {
        Self {
            pool,
            plat,
            write_lock: Mutex::new(()),
            diary: Mutex::new(None),
            changes: watch::Sender::new(0),
            sync: OnceLock::new(),
        }
    }

    async fn started(pool: SqlitePool, plat: Arc<Platform>) -> AppResult<Self> {
        let svc = Self::from_pool(pool, plat);
        svc.run_scheduler().await?;
        Ok(svc)
    }

    pub async fn open(db_path: &Path, device_name: &str, plat: Arc<Platform>) -> AppResult<Self> {
        let pool = db::open_db(db_path, device_name, plat.clock.as_ref(), plat.random.as_ref()).await?;
        Self::started(pool, plat).await
    }

    pub async fn open_in_memory(device_name: &str, plat: Arc<Platform>) -> AppResult<Self> {
        let pool = db::open_in_memory(device_name, plat.clock.as_ref(), plat.random.as_ref()).await?;
        Self::started(pool, plat).await
    }

    pub(crate) fn bump_changes(&self) {
        self.changes.send_modify(|n| *n += 1);
    }

    pub(crate) async fn after_merge(&self, areas: BTreeSet<&'static str>) -> AppResult<()> {
        if areas.is_empty() {
            return Ok(());
        }
        self.run_scheduler().await?;
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            merge::void_unearned_penalties(&mut tx, self.plat.clock.now_ms()).await?;
            let open = self.diary.lock().await.as_ref().map(|o| o.key_id.clone());
            let primary = crate::diary::keys::primary(&mut tx).await?.map(|k| k.id);
            tx.commit().await?;
            if open.is_some() && open != primary {
                self.diary_lock("keys_changed").await;
            }
        }
        let areas: Vec<&str> = areas.into_iter().collect();
        self.emit_data_changed(&areas);
        Ok(())
    }

    pub(crate) fn emit_data_changed(&self, areas: &[&str]) {
        self.bump_changes();
        self.plat.events.emit(
            "data_changed",
            serde_json::json!({ "areas": areas }),
        );
    }

    /// One transaction under the write lock. `after` runs once it is committed, before the next writer.
    async fn run<T>(
        &self,
        work: impl AsyncFnOnce(&mut Transaction<'_, Sqlite>) -> AppResult<T>,
        after: impl FnOnce(&T),
    ) -> AppResult<T> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = work(&mut tx).await?;
        tx.commit().await?;
        after(&res);
        Ok(res)
    }

    pub(crate) async fn locked<T>(
        &self,
        work: impl AsyncFnOnce(&mut Transaction<'_, Sqlite>) -> AppResult<T>,
    ) -> AppResult<T> {
        self.run(work, |_| ()).await
    }

    pub(crate) async fn write<T>(
        &self,
        areas: &[&str],
        work: impl AsyncFnOnce(&mut Transaction<'_, Sqlite>) -> AppResult<T>,
    ) -> AppResult<T> {
        self.run(work, |_| self.emit_data_changed(areas)).await
    }

    async fn write_task(
        &self,
        work: impl AsyncFnOnce(&mut Transaction<'_, Sqlite>) -> AppResult<(Task, Vec<Penalty>)>,
    ) -> AppResult<Task> {
        let (task, _) = self
            .run(work, |(_, penalties)| {
                self.emit_penalties(penalties);
                self.emit_data_changed(&["tasks"]);
            })
            .await?;
        Ok(task)
    }

    fn emit_day_changed(&self) {
        let today = self.plat.clock.today_str();
        self.plat.events.emit("day_changed", serde_json::json!({ "today": today }));
    }

    fn emit_penalties(&self, created: &[Penalty]) {
        if !created.is_empty() {
            self.plat.events.emit(
                "penalty_created",
                serde_json::json!({ "penalties": created }),
            );
        }
    }

    fn emit_timer(&self, res: &pomodoro::Reconciled) {
        for phase in &res.ended {
            self.plat.events.emit(
                "timer_phase_ended",
                serde_json::json!({ "phase": phase, "timer": res.timer }),
            );
        }
        if res.new_day {
            self.emit_data_changed(&["timer"]);
        }
    }

    pub async fn run_scheduler(&self) -> AppResult<Vec<Penalty>> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let before = db::change_counter(&mut tx).await?;
        let timer = pomodoro::reconcile_timer(&mut tx, &self.plat).await?;
        let task_penalties = tasks::evaluate_rules(&mut tx, &self.plat).await?;
        let (day_changed, pomo_penalties) = pomodoro::close_missed_days(&mut tx, &self.plat).await?;
        crate::ai_undo::purge_expired(&mut tx, self.plat.clock.now_ms()).await?;
        if day_changed {
            images::sweep(&mut tx, self.plat.clock.now_ms()).await?;
        }
        let changed = db::change_counter(&mut tx).await? != before;
        tx.commit().await?;
        if changed {
            self.emit_data_changed(&["tasks", "pomodoro"]);
        }

        self.emit_timer(&timer);
        if day_changed {
            self.emit_day_changed();
        }
        let mut all_new = task_penalties;
        all_new.extend(pomo_penalties);
        self.emit_penalties(&all_new);
        Ok(all_new)
    }

    pub async fn task_list(&self, done_cursor: Option<&str>) -> AppResult<TaskListResponse> {
        let (list, _) = self
            .run(async |tx| tasks::list(tx, done_cursor, &self.plat).await, |(_, penalties)| {
                self.emit_penalties(penalties);
            })
            .await?;
        Ok(list)
    }

    pub async fn task_create(&self, title: &str) -> AppResult<Task> {
        self.write(&["tasks"], async |tx| tasks::create(tx, title, None, &self.plat).await).await
    }

    pub async fn task_update(&self, id: &str, patch: TaskPatch) -> AppResult<Task> {
        self.write_task(async |tx| tasks::update(tx, id, patch, &self.plat).await).await
    }

    pub async fn task_move(
        &self,
        id: &str,
        quadrant: Quadrant,
        due_at: Option<i64>,
        after_id: Option<&str>,
    ) -> AppResult<Task> {
        self.write_task(async |tx| tasks::move_task(tx, id, quadrant, due_at, after_id, &self.plat).await).await
    }

    pub async fn task_keep_in_board(
        &self,
        id: &str,
        after_id: Option<Option<&str>>,
    ) -> AppResult<Task> {
        self.write_task(async |tx| tasks::keep_in_board(tx, id, after_id, &self.plat).await).await
    }

    pub async fn task_reorder(&self, id: &str, after_id: Option<&str>) -> AppResult<Task> {
        self.write(&["tasks"], async |tx| tasks::reorder(tx, id, after_id, &self.plat).await).await
    }

    pub async fn task_complete(&self, id: &str) -> AppResult<Task> {
        self.write(&["tasks"], async |tx| tasks::complete(tx, id, &self.plat).await).await
    }

    pub async fn task_restore(
        &self,
        id: &str,
        quadrant: Option<Quadrant>,
        due_at: Option<i64>,
    ) -> AppResult<Task> {
        self.write_task(async |tx| tasks::restore(tx, id, quadrant, due_at, &self.plat).await).await
    }

    pub async fn task_delete(&self, id: &str) -> AppResult<()> {
        self.write(&["tasks"], async |tx| tasks::delete_task(tx, id, &self.plat).await).await
    }

    pub async fn task_open_link(&self, id: &str) -> AppResult<()> {
        self.locked(async |tx| tasks::open_link(tx, id, &self.plat).await).await
    }

    pub async fn penalty_serve(&self, id: &str) -> AppResult<Penalty> {
        self.write(&["tasks", "penalties"], async |tx| penalties::serve(tx, id, self.plat.clock.now_ms()).await).await
    }

    pub async fn small_task_list(&self) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (day_changed, pomo_penalties) = pomodoro::close_missed_days(&mut tx, &self.plat).await?;
        crate::ai_undo::purge_expired(&mut tx, self.plat.clock.now_ms()).await?;
        let res = pomodoro::list_small_tasks(&mut tx, &self.plat).await?;
        tx.commit().await?;
        if day_changed {
            self.emit_day_changed();
        }
        self.emit_penalties(&pomo_penalties);
        Ok(res)
    }

    pub async fn small_task_create(&self, title: &str) -> AppResult<SmallTaskList> {
        self.write(&["pomodoro"], async |tx| pomodoro::create_small_task(tx, title, &self.plat).await).await
    }

    pub async fn small_task_update(&self, id: &str, patch: SmallTaskPatch) -> AppResult<SmallTaskList> {
        self.write(&["pomodoro"], async |tx| pomodoro::update_small_task(tx, id, patch, &self.plat).await).await
    }

    pub async fn small_task_set_done(&self, id: &str, done: bool) -> AppResult<SmallTaskList> {
        self.write(&["pomodoro"], async |tx| pomodoro::set_done(tx, id, done, &self.plat).await).await
    }

    pub async fn small_task_undo_last_tick(&self) -> AppResult<SmallTaskList> {
        self.write(&["pomodoro"], async |tx| pomodoro::undo_last_tick(tx, &self.plat).await).await
    }

    pub async fn small_task_reorder(&self, id: &str, after_id: Option<&str>) -> AppResult<SmallTaskList> {
        self.write(&["pomodoro"], async |tx| pomodoro::reorder_small_task(tx, id, after_id, &self.plat).await).await
    }

    pub async fn small_task_delete(&self, id: &str) -> AppResult<SmallTaskList> {
        self.write(&["pomodoro"], async |tx| pomodoro::delete_small_task(tx, id, &self.plat).await).await
    }

    pub async fn timer_get(&self) -> AppResult<Timer> {
        let res = self
            .run(async |tx| pomodoro::reconcile_timer(tx, &self.plat).await, |res| self.emit_timer(res))
            .await?;
        Ok(res.timer)
    }

    pub async fn timer_start(&self) -> AppResult<Timer> {
        self.write(&["timer"], async |tx| pomodoro::timer_start(tx, &self.plat).await).await
    }

    pub async fn timer_select(&self, part: TimerPart) -> AppResult<Timer> {
        self.write(&["timer"], async |tx| pomodoro::timer_select(tx, part, &self.plat).await).await
    }

    pub async fn timer_pause(&self) -> AppResult<Timer> {
        self.write(&["timer"], async |tx| pomodoro::timer_pause(tx, &self.plat).await).await
    }

    pub async fn timer_reset_phase(&self) -> AppResult<Timer> {
        self.write(&["timer"], async |tx| pomodoro::timer_reset_phase(tx, &self.plat).await).await
    }

    pub async fn timetable_create(&self, name: Option<&str>) -> AppResult<Timetable> {
        self.write(&["timetable"], async |tx| timetable::create_timetable(tx, name, &self.plat).await).await
    }

    pub async fn timetable_list(&self) -> AppResult<Vec<Timetable>> {
        self.locked(async |tx| timetable::list_timetables(tx).await).await
    }

    pub async fn timetable_get(&self, id: &str) -> AppResult<TimetableGetResponse> {
        self.locked(async |tx| timetable::get_timetable(tx, id).await).await
    }

    pub async fn timetable_rename(&self, id: &str, name: &str) -> AppResult<Timetable> {
        self.write(&["timetable"], async |tx| timetable::rename_timetable(tx, id, name, &self.plat).await).await
    }

    pub async fn timetable_delete(&self, id: &str) -> AppResult<()> {
        self.write(&["timetable"], async |tx| timetable::delete_timetable(tx, id, &self.plat).await).await
    }

    pub async fn timetable_activate(&self, id: &str) -> AppResult<TimetableActivateResponse> {
        self.write(&["timetable", "roadmap"], async |tx| timetable::activate_timetable(tx, id, &self.plat).await).await
    }

    pub async fn timetable_week(&self) -> AppResult<WeekViewResponse> {
        self.locked(async |tx| timetable::week_view(tx, &self.plat).await).await
    }

    pub async fn event_save(&self, input: EventSaveInput) -> AppResult<EventSaveResponse> {
        self.write(&["timetable", "roadmap"], async |tx| timetable::save_event(tx, input, &self.plat).await).await
    }

    pub async fn event_delete(&self, id: &str) -> AppResult<()> {
        self.write(&["timetable", "roadmap"], async |tx| timetable::delete_event(tx, id, &self.plat).await).await
    }

    pub async fn category_list(&self) -> AppResult<Vec<Category>> {
        self.locked(async |tx| timetable::list_categories(tx).await).await
    }

    pub async fn category_save(
        &self,
        id: Option<&str>,
        name: &str,
        color: i64,
    ) -> AppResult<Category> {
        self.write(&["timetable"], async |tx| timetable::save_category(tx, id, name, color, &self.plat).await).await
    }

    pub async fn category_delete(&self, id: &str) -> AppResult<()> {
        self.write(&["timetable"], async |tx| timetable::delete_category(tx, id, &self.plat).await).await
    }

    pub async fn roadmap_list(&self) -> AppResult<RoadmapListResponse> {
        self.locked(async |tx| roadmap::list_roadmap(tx).await).await
    }

    pub async fn roadmap_save(
        &self,
        id: Option<&str>,
        title: &str,
        priority: i64,
        session_minutes: i64,
    ) -> AppResult<RoadmapSaveResponse> {
        self.write(&["roadmap", "timetable"], async |tx| {
            roadmap::save_roadmap(tx, id, title, priority, session_minutes, &self.plat).await
        })
        .await
    }

    pub async fn roadmap_delete(&self, id: &str) -> AppResult<()> {
        self.write(&["roadmap", "timetable"], async |tx| roadmap::delete_roadmap(tx, id, &self.plat).await).await
    }

    pub async fn roadmap_place(&self, id: &str) -> AppResult<Placement> {
        self.write(&["roadmap", "timetable"], async |tx| roadmap::place_roadmap(tx, id, &self.plat).await).await
    }

    pub async fn note_list(&self) -> AppResult<Vec<NoteItem>> {
        let mut tx = self.pool.begin().await?;
        notes::list(&mut tx).await
    }

    pub async fn note_get(&self, id: &str) -> AppResult<Note> {
        let mut tx = self.pool.begin().await?;
        notes::get(&mut tx, id).await
    }

    pub async fn note_create(&self, title: &str, body: &str) -> AppResult<Note> {
        self.write(&["notes"], async |tx| notes::create(tx, title, body, &self.plat).await).await
    }

    pub async fn note_save(&self, id: &str, title: &str, body: &str, version: &str) -> AppResult<NoteSaved> {
        self.write(&["notes"], async |tx| notes::save(tx, id, title, body, version, &self.plat).await).await
    }

    pub async fn note_set_color(&self, id: &str, color: Option<&str>) -> AppResult<Note> {
        self.write(&["notes"], async |tx| notes::set_color(tx, id, color, &self.plat).await).await
    }

    pub async fn note_delete(&self, id: &str) -> AppResult<()> {
        self.write(&["notes"], async |tx| notes::delete(tx, id, &self.plat).await).await
    }

    pub async fn note_image_add(&self, data: &str) -> AppResult<String> {
        self.locked(async |tx| images::add(tx, data, &self.plat).await).await
    }

    pub async fn note_image_get(&self, id: &str) -> AppResult<NoteImage> {
        let mut tx = self.pool.begin().await?;
        images::get(&mut tx, id).await
    }

    pub async fn note_image_file(&self, id: &str) -> AppResult<ImageFile> {
        let mut tx = self.pool.begin().await?;
        images::file(&mut tx, id).await
    }

    pub async fn goal_tree(&self) -> AppResult<Vec<Goal>> {
        self.locked(async |tx| goals::tree(tx).await).await
    }

    pub async fn goal_save(
        &self,
        id: Option<&str>,
        level: GoalLevel,
        parent_id: Option<&str>,
        title: &str,
    ) -> AppResult<Goal> {
        self.write(&["goals"], async |tx| goals::save(tx, id, level, parent_id, title, &self.plat).await).await
    }

    pub async fn goal_set_achieved(&self, id: &str, achieved: bool) -> AppResult<Goal> {
        self.write(&["goals"], async |tx| goals::set_achieved(tx, id, achieved, &self.plat).await).await
    }

    pub async fn goal_delete(&self, id: &str, confirmed_count: i64) -> AppResult<i64> {
        self.write(&["goals"], async |tx| goals::delete_goal(tx, id, confirmed_count, &self.plat).await).await
    }

    pub async fn goal_to_task(&self, id: &str) -> AppResult<Task> {
        self.write(&["tasks", "goals"], async |tx| goals::to_task(tx, id, &self.plat).await).await
    }

    pub async fn settings_get(&self) -> AppResult<Settings> {
        self.locked(async |tx| settings::load_settings(tx).await).await
    }

    pub async fn settings_update(&self, patch: SettingsPatch) -> AppResult<Settings> {
        self.write(&["settings", "timer", "timetable", "roadmap", "pomodoro"], async |tx| {
            settings::update_settings(tx, patch, &self.plat).await
        })
        .await
    }

    pub async fn reminders_upcoming(&self, horizon_ms: i64) -> AppResult<Vec<Reminder>> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        reminders::upcoming(&mut tx, self.plat.clock.as_ref(), horizon_ms).await
    }

    pub async fn reminders_due(&self) -> AppResult<Vec<Reminder>> {
        self.locked(async |tx| reminders::due(tx, self.plat.clock.as_ref()).await).await
    }

    pub fn app_state(&self) -> AppState {
        settings::app_state(&self.plat)
    }

    pub async fn device_rename(&self, name: &str) -> AppResult<SyncStatus> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        settings::rename_device(&mut tx, name).await?;
        tx.commit().await?;
        self.emit_data_changed(&["sync"]);
        self.sync_status().await
    }

    pub fn system_open_settings(&self, kind: &str) -> AppResult<()> {
        self.plat.files.open_system_settings(kind)
    }
}
