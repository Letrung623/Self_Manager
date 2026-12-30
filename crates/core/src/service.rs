use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use sqlx::SqlitePool;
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
    /// Taken after `write_lock` when both are needed.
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

    pub async fn open(db_path: &Path, device_name: &str, plat: Arc<Platform>) -> AppResult<Self> {
        let pool = db::open_db(db_path, device_name, plat.clock.as_ref(), plat.random.as_ref()).await?;
        let svc = Self::from_pool(pool, plat);
        svc.run_scheduler().await?;
        Ok(svc)
    }

    pub async fn open_in_memory(device_name: &str, plat: Arc<Platform>) -> AppResult<Self> {
        let pool = db::open_in_memory(device_name, plat.clock.as_ref(), plat.random.as_ref()).await?;
        let svc = Self::from_pool(pool, plat);
        svc.run_scheduler().await?;
        Ok(svc)
    }

    pub(crate) fn bump_changes(&self) {
        self.changes.send_modify(|n| *n += 1);
    }

    /// Runs after rows were merged and committed: rules first, then voiding (BR-05).
    pub(crate) async fn after_merge(&self, areas: BTreeSet<&'static str>) -> AppResult<()> {
        if areas.is_empty() {
            return Ok(());
        }
        self.run_scheduler().await?;
        {
            let _guard = self.write_lock.lock().await;
            let mut tx = self.pool.begin().await?;
            merge::void_unearned_penalties(&mut tx, self.plat.clock.now_ms()).await?;
            // A diary opened with a key that the merge retired or erased must close.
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
            self.plat.events.emit(
                "day_changed",
                serde_json::json!({ "today": self.plat.clock.today_str() }),
            );
        }
        let mut all_new = task_penalties;
        all_new.extend(pomo_penalties);
        self.emit_penalties(&all_new);
        Ok(all_new)
    }

    pub async fn task_list(&self, done_cursor: Option<&str>) -> AppResult<TaskListResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (res, new_penalties) = tasks::list(&mut tx, done_cursor, &self.plat).await?;
        tx.commit().await?;
        self.emit_penalties(&new_penalties);
        Ok(res)
    }

    pub async fn task_create(&self, title: &str) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = tasks::create(&mut tx, title, None, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_update(&self, id: &str, patch: TaskPatch) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (res, new_penalties) = tasks::update(&mut tx, id, patch, &self.plat).await?;
        tx.commit().await?;
        self.emit_penalties(&new_penalties);
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_move(
        &self,
        id: &str,
        quadrant: Quadrant,
        due_at: Option<i64>,
        after_id: Option<&str>,
    ) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (res, new_penalties) =
            tasks::move_task(&mut tx, id, quadrant, due_at, after_id, &self.plat).await?;
        tx.commit().await?;
        self.emit_penalties(&new_penalties);
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_keep_in_board(
        &self,
        id: &str,
        after_id: Option<Option<&str>>,
    ) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (res, new_penalties) = tasks::keep_in_board(&mut tx, id, after_id, &self.plat).await?;
        tx.commit().await?;
        self.emit_penalties(&new_penalties);
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_reorder(&self, id: &str, after_id: Option<&str>) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = tasks::reorder(&mut tx, id, after_id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_complete(&self, id: &str) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = tasks::complete(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_restore(
        &self,
        id: &str,
        quadrant: Option<Quadrant>,
        due_at: Option<i64>,
    ) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (res, new_penalties) =
            tasks::restore(&mut tx, id, quadrant, due_at, &self.plat).await?;
        tx.commit().await?;
        self.emit_penalties(&new_penalties);
        self.emit_data_changed(&["tasks"]);
        Ok(res)
    }

    pub async fn task_delete(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        tasks::delete_task(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["tasks"]);
        Ok(())
    }

    pub async fn task_open_link(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        tasks::open_link(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn penalty_serve(&self, id: &str) -> AppResult<Penalty> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = penalties::serve(&mut tx, id, self.plat.clock.now_ms()).await?;
        tx.commit().await?;
        self.emit_data_changed(&["tasks", "penalties"]);
        Ok(res)
    }

    pub async fn small_task_list(&self) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (day_changed, pomo_penalties) = pomodoro::close_missed_days(&mut tx, &self.plat).await?;
        crate::ai_undo::purge_expired(&mut tx, self.plat.clock.now_ms()).await?;
        let res = pomodoro::list_small_tasks(&mut tx, &self.plat).await?;
        tx.commit().await?;
        if day_changed {
            self.plat.events.emit(
                "day_changed",
                serde_json::json!({ "today": self.plat.clock.today_str() }),
            );
        }
        self.emit_penalties(&pomo_penalties);
        Ok(res)
    }

    pub async fn small_task_create(&self, title: &str) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::create_small_task(&mut tx, title, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["pomodoro"]);
        Ok(res)
    }

    pub async fn small_task_update(&self, id: &str, patch: SmallTaskPatch) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::update_small_task(&mut tx, id, patch, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["pomodoro"]);
        Ok(res)
    }

    pub async fn small_task_set_done(&self, id: &str, done: bool) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::set_done(&mut tx, id, done, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["pomodoro"]);
        Ok(res)
    }

    pub async fn small_task_undo_last_tick(&self) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::undo_last_tick(&mut tx, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["pomodoro"]);
        Ok(res)
    }

    pub async fn small_task_reorder(&self, id: &str, after_id: Option<&str>) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::reorder_small_task(&mut tx, id, after_id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["pomodoro"]);
        Ok(res)
    }

    pub async fn small_task_delete(&self, id: &str) -> AppResult<SmallTaskList> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::delete_small_task(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["pomodoro"]);
        Ok(res)
    }

    pub async fn timer_get(&self) -> AppResult<Timer> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::timer_get(&mut tx, &self.plat).await?;
        tx.commit().await?;
        self.emit_timer(&res);
        Ok(res.timer)
    }

    pub async fn timer_start(&self) -> AppResult<Timer> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::timer_start(&mut tx, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timer"]);
        Ok(res)
    }

    pub async fn timer_select(&self, part: TimerPart) -> AppResult<Timer> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::timer_select(&mut tx, part, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timer"]);
        Ok(res)
    }

    pub async fn timer_pause(&self) -> AppResult<Timer> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::timer_pause(&mut tx, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timer"]);
        Ok(res)
    }

    pub async fn timer_reset_phase(&self) -> AppResult<Timer> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = pomodoro::timer_reset_phase(&mut tx, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timer"]);
        Ok(res)
    }

    pub async fn timetable_create(&self, name: Option<&str>) -> AppResult<Timetable> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::create_timetable(&mut tx, name, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable"]);
        Ok(res)
    }

    pub async fn timetable_list(&self) -> AppResult<Vec<Timetable>> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::list_timetables(&mut tx).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn timetable_get(&self, id: &str) -> AppResult<TimetableGetResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::get_timetable(&mut tx, id).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn timetable_rename(&self, id: &str, name: &str) -> AppResult<Timetable> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::rename_timetable(&mut tx, id, name, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable"]);
        Ok(res)
    }

    pub async fn timetable_delete(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        timetable::delete_timetable(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable"]);
        Ok(())
    }

    pub async fn timetable_activate(&self, id: &str) -> AppResult<TimetableActivateResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::activate_timetable(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable", "roadmap"]);
        Ok(res)
    }

    pub async fn timetable_week(&self) -> AppResult<WeekViewResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::week_view(&mut tx, &self.plat).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn event_save(&self, input: EventSaveInput) -> AppResult<EventSaveResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::save_event(&mut tx, input, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable", "roadmap"]);
        Ok(res)
    }

    pub async fn event_delete(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        timetable::delete_event(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable", "roadmap"]);
        Ok(())
    }

    pub async fn category_list(&self) -> AppResult<Vec<Category>> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::list_categories(&mut tx).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn category_save(
        &self,
        id: Option<&str>,
        name: &str,
        color: i64,
    ) -> AppResult<Category> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = timetable::save_category(&mut tx, id, name, color, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable"]);
        Ok(res)
    }

    pub async fn category_delete(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        timetable::delete_category(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["timetable"]);
        Ok(())
    }

    pub async fn roadmap_list(&self) -> AppResult<RoadmapListResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = roadmap::list_roadmap(&mut tx).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn roadmap_save(
        &self,
        id: Option<&str>,
        title: &str,
        priority: i64,
        session_minutes: i64,
    ) -> AppResult<RoadmapSaveResponse> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res =
            roadmap::save_roadmap(&mut tx, id, title, priority, session_minutes, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["roadmap", "timetable"]);
        Ok(res)
    }

    pub async fn roadmap_delete(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        roadmap::delete_roadmap(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["roadmap", "timetable"]);
        Ok(())
    }

    pub async fn roadmap_place(&self, id: &str) -> AppResult<Placement> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = roadmap::place_roadmap(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["roadmap", "timetable"]);
        Ok(res)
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
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let note = notes::create(&mut tx, title, body, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["notes"]);
        Ok(note)
    }

    pub async fn note_save(&self, id: &str, title: &str, body: &str, version: &str) -> AppResult<NoteSaved> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let saved = notes::save(&mut tx, id, title, body, version, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["notes"]);
        Ok(saved)
    }

    pub async fn note_set_color(&self, id: &str, color: Option<&str>) -> AppResult<Note> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let note = notes::set_color(&mut tx, id, color, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["notes"]);
        Ok(note)
    }

    pub async fn note_delete(&self, id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        notes::delete(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["notes"]);
        Ok(())
    }

    pub async fn note_image_add(&self, data: &str) -> AppResult<String> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let name = images::add(&mut tx, data, &self.plat).await?;
        tx.commit().await?;
        Ok(name)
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
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = goals::tree(&mut tx).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn goal_save(
        &self,
        id: Option<&str>,
        level: GoalLevel,
        parent_id: Option<&str>,
        title: &str,
    ) -> AppResult<Goal> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = goals::save(&mut tx, id, level, parent_id, title, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["goals"]);
        Ok(res)
    }

    pub async fn goal_set_achieved(&self, id: &str, achieved: bool) -> AppResult<Goal> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = goals::set_achieved(&mut tx, id, achieved, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["goals"]);
        Ok(res)
    }

    pub async fn goal_delete(&self, id: &str, confirmed_count: i64) -> AppResult<i64> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = goals::delete_goal(&mut tx, id, confirmed_count, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["goals"]);
        Ok(res)
    }

    pub async fn goal_to_task(&self, id: &str) -> AppResult<Task> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = goals::to_task(&mut tx, id, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["tasks", "goals"]);
        Ok(res)
    }

    pub async fn settings_get(&self) -> AppResult<Settings> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = settings::load_settings(&mut tx).await?;
        tx.commit().await?;
        Ok(res)
    }

    pub async fn settings_update(&self, patch: SettingsPatch) -> AppResult<Settings> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = settings::update_settings(&mut tx, patch, &self.plat).await?;
        tx.commit().await?;
        self.emit_data_changed(&["settings", "timer", "timetable", "roadmap", "pomodoro"]);
        Ok(res)
    }

    pub async fn reminders_upcoming(&self, horizon_ms: i64) -> AppResult<Vec<Reminder>> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        reminders::upcoming(&mut tx, self.plat.clock.as_ref(), horizon_ms).await
    }

    pub async fn reminders_due(&self) -> AppResult<Vec<Reminder>> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let res = reminders::due(&mut tx, self.plat.clock.as_ref()).await?;
        tx.commit().await?;
        Ok(res)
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
