#![allow(non_snake_case)]
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{Manager, State};

use self_manager_core::errlog::{self, ErrorEvent, ErrorLog, ErrorSource};
use self_manager_core::error::{AppError, AppResult, ErrorCode};
use self_manager_core::goals::{Goal, GoalLevel};
use self_manager_core::penalties::Penalty;
use self_manager_core::pomodoro::{SmallTaskList, SmallTaskPatch, Timer, TimerPart};
use self_manager_core::roadmap::{Placement, RoadmapListResponse, RoadmapSaveResponse};
use self_manager_core::service::CoreService;
use self_manager_core::settings::{deserialize_double_option, AppState, Settings, SettingsPatch, SyncStatus};
use self_manager_core::theme::Device;
use self_manager_core::tasks::{Quadrant, Task, TaskListResponse, TaskPatch};
use self_manager_core::timetable::{
    Category, EventSaveInput, EventSaveResponse, Timetable, TimetableActivateResponse,
    TimetableGetResponse, WeekViewResponse,
};

pub struct AppCoreState {
    pub svc: Arc<CoreService>,
    pub errors: Arc<ErrorLog>,
    pub db_path: std::path::PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskListInput {
    #[serde(default)]
    pub done_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskCreateInput {
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskUpdateInput {
    pub id: String,
    pub patch: TaskPatch,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskMoveInput {
    pub id: String,
    pub quadrant: Quadrant,
    #[serde(default)]
    pub due_at: Option<i64>,
    #[serde(default)]
    pub after_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskKeepInput {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub after_id: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairAcceptInput {
    pub qr: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairResolveInput {
    pub pairing_id: String,
    pub own_pin: String,
    pub other_pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairCancelInput {
    pub pairing_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairRevokeInput {
    pub device_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdInput {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskRestoreInput {
    pub id: String,
    #[serde(default)]
    pub quadrant: Option<Quadrant>,
    #[serde(default)]
    pub due_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmallTaskUpdateInput {
    pub id: String,
    pub patch: SmallTaskPatch,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmallTaskSetDoneInput {
    pub id: String,
    pub done: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReorderInput {
    pub id: String,
    pub after_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimerSelectInput {
    pub part: TimerPart,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimetableCreateInput {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimetableRenameInput {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSaveCmdInput {
    #[serde(default)]
    pub id: Option<String>,
    pub timetable_id: String,
    pub category_id: String,
    pub weekday: i64,
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategorySaveInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub color: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadmapSaveInput {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
    pub priority: i64,
    pub session_minutes: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalSaveInput {
    #[serde(default)]
    pub id: Option<String>,
    pub level: GoalLevel,
    pub parent_id: Option<String>,
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalSetAchievedInput {
    pub id: String,
    pub achieved: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalDeleteInput {
    pub id: String,
    pub confirmed_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsUpdateInput {
    pub patch: SettingsPatch,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceRenameInput {
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemOpenSettingsInput {
    pub kind: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyInput {}

#[tauri::command]
pub async fn task_list(
    state: State<'_, AppCoreState>,
    input: TaskListInput,
) -> Result<TaskListResponse, AppError> {
    state.svc.task_list(input.done_cursor.as_deref()).await
}

#[tauri::command]
pub async fn task_create(
    state: State<'_, AppCoreState>,
    input: TaskCreateInput,
) -> Result<Task, AppError> {
    state.svc.task_create(&input.title).await
}

#[tauri::command]
pub async fn task_update(
    state: State<'_, AppCoreState>,
    input: TaskUpdateInput,
) -> Result<Task, AppError> {
    state.svc.task_update(&input.id, input.patch).await
}

#[tauri::command]
pub async fn task_move(
    state: State<'_, AppCoreState>,
    input: TaskMoveInput,
) -> Result<Task, AppError> {
    state
        .svc
        .task_move(&input.id, input.quadrant, input.due_at, input.after_id.as_deref())
        .await
}

#[tauri::command]
pub async fn task_keepInBoard(
    state: State<'_, AppCoreState>,
    input: TaskKeepInput,
) -> Result<Task, AppError> {
    let after = input.after_id.as_ref().map(Option::as_deref);
    state.svc.task_keep_in_board(&input.id, after).await
}

#[tauri::command]
pub async fn task_reorder(
    state: State<'_, AppCoreState>,
    input: ReorderInput,
) -> Result<Task, AppError> {
    state.svc.task_reorder(&input.id, input.after_id.as_deref()).await
}

#[tauri::command]
pub async fn task_complete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Task, AppError> {
    state.svc.task_complete(&input.id).await
}

#[tauri::command]
pub async fn task_restore(
    state: State<'_, AppCoreState>,
    input: TaskRestoreInput,
) -> Result<Task, AppError> {
    state
        .svc
        .task_restore(&input.id, input.quadrant, input.due_at)
        .await
}

#[tauri::command]
pub async fn penalty_serve(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Penalty, AppError> {
    state.svc.penalty_serve(&input.id).await
}

#[tauri::command]
pub async fn task_delete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Value, AppError> {
    state.svc.task_delete(&input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn task_openLink(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Value, AppError> {
    state.svc.task_open_link(&input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn smallTask_list(state: State<'_, AppCoreState>) -> Result<SmallTaskList, AppError> {
    state.svc.small_task_list().await
}

#[tauri::command]
pub async fn smallTask_create(
    state: State<'_, AppCoreState>,
    input: TaskCreateInput,
) -> Result<SmallTaskList, AppError> {
    state.svc.small_task_create(&input.title).await
}

#[tauri::command]
pub async fn smallTask_update(
    state: State<'_, AppCoreState>,
    input: SmallTaskUpdateInput,
) -> Result<SmallTaskList, AppError> {
    state.svc.small_task_update(&input.id, input.patch).await
}

#[tauri::command]
pub async fn smallTask_setDone(
    state: State<'_, AppCoreState>,
    input: SmallTaskSetDoneInput,
) -> Result<SmallTaskList, AppError> {
    state.svc.small_task_set_done(&input.id, input.done).await
}

#[tauri::command]
pub async fn smallTask_undoLastTick(
    state: State<'_, AppCoreState>,
) -> Result<SmallTaskList, AppError> {
    state.svc.small_task_undo_last_tick().await
}

#[tauri::command]
pub async fn smallTask_reorder(
    state: State<'_, AppCoreState>,
    input: ReorderInput,
) -> Result<SmallTaskList, AppError> {
    state
        .svc
        .small_task_reorder(&input.id, input.after_id.as_deref())
        .await
}

#[tauri::command]
pub async fn smallTask_delete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<SmallTaskList, AppError> {
    state.svc.small_task_delete(&input.id).await
}

#[tauri::command]
pub async fn timer_start(state: State<'_, AppCoreState>) -> Result<Timer, AppError> {
    state.svc.timer_start().await
}

#[tauri::command]
pub async fn timer_select(
    state: State<'_, AppCoreState>,
    input: TimerSelectInput,
) -> Result<Timer, AppError> {
    state.svc.timer_select(input.part).await
}

#[tauri::command]
pub async fn timer_pause(state: State<'_, AppCoreState>) -> Result<Timer, AppError> {
    state.svc.timer_pause().await
}

#[tauri::command]
pub async fn timer_resetPhase(state: State<'_, AppCoreState>) -> Result<Timer, AppError> {
    state.svc.timer_reset_phase().await
}

#[tauri::command]
pub async fn timer_get(state: State<'_, AppCoreState>) -> Result<Timer, AppError> {
    state.svc.timer_get().await
}

#[tauri::command]
pub async fn timetable_create(
    state: State<'_, AppCoreState>,
    input: TimetableCreateInput,
) -> Result<Timetable, AppError> {
    state.svc.timetable_create(input.name.as_deref()).await
}

#[tauri::command]
pub async fn timetable_list(state: State<'_, AppCoreState>) -> Result<Value, AppError> {
    let timetables = state.svc.timetable_list().await?;
    Ok(json!({ "timetables": timetables }))
}

#[tauri::command]
pub async fn timetable_get(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<TimetableGetResponse, AppError> {
    state.svc.timetable_get(&input.id).await
}

#[tauri::command]
pub async fn timetable_rename(
    state: State<'_, AppCoreState>,
    input: TimetableRenameInput,
) -> Result<Timetable, AppError> {
    state.svc.timetable_rename(&input.id, &input.name).await
}

#[tauri::command]
pub async fn timetable_delete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Value, AppError> {
    state.svc.timetable_delete(&input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn timetable_activate(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<TimetableActivateResponse, AppError> {
    state.svc.timetable_activate(&input.id).await
}

#[tauri::command]
pub async fn timetable_week(
    state: State<'_, AppCoreState>,
) -> Result<WeekViewResponse, AppError> {
    state.svc.timetable_week().await
}

#[tauri::command]
pub async fn event_save(
    state: State<'_, AppCoreState>,
    input: EventSaveCmdInput,
) -> Result<EventSaveResponse, AppError> {
    state
        .svc
        .event_save(EventSaveInput {
            id: input.id,
            timetable_id: input.timetable_id,
            category_id: input.category_id,
            weekday: input.weekday,
            start: input.start,
            end: input.end,
            note: input.note,
        })
        .await
}

#[tauri::command]
pub async fn event_delete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Value, AppError> {
    state.svc.event_delete(&input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn aiUndo_list(state: State<'_, AppCoreState>) -> Result<Value, AppError> {
    let undos = state.svc.ai_undo_list().await?;
    Ok(json!({ "undos": undos }))
}

#[tauri::command]
pub async fn aiUndo_restore(state: State<'_, AppCoreState>, input: IdInput) -> Result<Value, AppError> {
    let result = state.svc.ai_undo_restore(&input.id).await?;
    serde_json::to_value(result).map_err(|_| AppError::io("Lỗi tuần tự hóa JSON", "serialize_error"))
}

#[tauri::command]
pub async fn category_list(state: State<'_, AppCoreState>) -> Result<Value, AppError> {
    let categories = state.svc.category_list().await?;
    Ok(json!({ "categories": categories }))
}

#[tauri::command]
pub async fn category_save(
    state: State<'_, AppCoreState>,
    input: CategorySaveInput,
) -> Result<Category, AppError> {
    state
        .svc
        .category_save(input.id.as_deref(), &input.name, input.color)
        .await
}

#[tauri::command]
pub async fn category_delete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Value, AppError> {
    state.svc.category_delete(&input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn roadmap_list(
    state: State<'_, AppCoreState>,
) -> Result<RoadmapListResponse, AppError> {
    state.svc.roadmap_list().await
}

#[tauri::command]
pub async fn roadmap_save(
    state: State<'_, AppCoreState>,
    input: RoadmapSaveInput,
) -> Result<RoadmapSaveResponse, AppError> {
    state
        .svc
        .roadmap_save(
            input.id.as_deref(),
            &input.title,
            input.priority,
            input.session_minutes,
        )
        .await
}

#[tauri::command]
pub async fn roadmap_delete(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Value, AppError> {
    state.svc.roadmap_delete(&input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn roadmap_place(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Placement, AppError> {
    state.svc.roadmap_place(&input.id).await
}

#[tauri::command]
pub async fn goal_tree(state: State<'_, AppCoreState>) -> Result<Value, AppError> {
    let goals: Vec<Goal> = state.svc.goal_tree().await?;
    Ok(json!({ "goals": goals }))
}

#[tauri::command]
pub async fn goal_save(
    state: State<'_, AppCoreState>,
    input: GoalSaveInput,
) -> Result<Goal, AppError> {
    state
        .svc
        .goal_save(
            input.id.as_deref(),
            input.level,
            input.parent_id.as_deref(),
            &input.title,
        )
        .await
}

#[tauri::command]
pub async fn goal_setAchieved(
    state: State<'_, AppCoreState>,
    input: GoalSetAchievedInput,
) -> Result<Goal, AppError> {
    state.svc.goal_set_achieved(&input.id, input.achieved).await
}

#[tauri::command]
pub async fn goal_delete(
    state: State<'_, AppCoreState>,
    input: GoalDeleteInput,
) -> Result<Value, AppError> {
    let deleted = state.svc.goal_delete(&input.id, input.confirmed_count).await?;
    Ok(json!({ "deleted": deleted }))
}

#[tauri::command]
pub async fn goal_toTask(
    state: State<'_, AppCoreState>,
    input: IdInput,
) -> Result<Task, AppError> {
    state.svc.goal_to_task(&input.id).await
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppCoreState>) -> Result<Settings, AppError> {
    state.svc.settings_get().await
}

#[tauri::command]
pub async fn settings_update(
    state: State<'_, AppCoreState>,
    input: SettingsUpdateInput,
) -> Result<Settings, AppError> {
    state.svc.settings_update(input.patch).await
}

#[tauri::command]
pub async fn app_state(state: State<'_, AppCoreState>) -> Result<AppState, AppError> {
    Ok(state.svc.app_state())
}

#[tauri::command]
pub async fn sync_status(state: State<'_, AppCoreState>) -> Result<SyncStatus, AppError> {
    state.svc.sync_status().await
}

#[tauri::command]
pub async fn device_rename(
    state: State<'_, AppCoreState>,
    input: DeviceRenameInput,
) -> Result<SyncStatus, AppError> {
    state.svc.device_rename(&input.name).await
}

#[tauri::command]
pub async fn system_openSettings(
    state: State<'_, AppCoreState>,
    input: SystemOpenSettingsInput,
) -> Result<Value, AppError> {
    state.svc.system_open_settings(&input.kind)?;
    Ok(json!({}))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageErrorSource {
    Command,
    Ui,
}

/// What the page may report about a failure. Unknown fields (a message, say) reject
/// the whole record; a field that fails its pattern is dropped.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorsRecordInput {
    pub source: PageErrorSource,
    #[serde(default, deserialize_with = "errlog::de_command")]
    pub command: Option<String>,
    #[serde(default, deserialize_with = "errlog::de_code")]
    pub code: Option<ErrorCode>,
    #[serde(default, deserialize_with = "errlog::de_reason")]
    pub reason: Option<String>,
    #[serde(default, deserialize_with = "errlog::de_location")]
    pub location: Option<String>,
}

impl ErrorsRecordInput {
    pub fn into_event(self, at_ms: i64) -> ErrorEvent {
        ErrorEvent {
            at_ms,
            source: match self.source {
                PageErrorSource::Command => ErrorSource::Command,
                PageErrorSource::Ui => ErrorSource::Ui,
            },
            command: self.command,
            code: self.code,
            reason: self.reason,
            location: self.location,
        }
    }
}

#[tauri::command]
pub async fn errors_record(
    state: State<'_, AppCoreState>,
    input: ErrorsRecordInput,
) -> Result<Value, AppError> {
    state.errors.record(&input.into_event(chrono::Utc::now().timestamp_millis()));
    Ok(json!({}))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorsExportInput {
    pub destination: String,
}

#[tauri::command]
pub async fn errors_export(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: ErrorsExportInput,
) -> Result<Value, AppError> {
    let text = crate::errors::report(&state.errors, app.package_info().version.to_string());
    crate::errors::write_report(&app, &input.destination, &text)?;
    Ok(json!({}))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeExportInput {
    pub device: Device,
    pub destination: String,
}

#[tauri::command]
pub async fn theme_export(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: ThemeExportInput,
) -> Result<Value, AppError> {
    let text = state.svc.theme_export(input.device).await?;
    crate::errors::write_text(&app, &input.destination, &text)
        .map_err(|()| AppError::io("Không lưu được file giao diện vào nơi đã chọn", "theme_write_failed"))?;
    Ok(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupSaveInput {
    pub password: String,
}

#[tauri::command]
pub async fn backup_export(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: BackupSaveInput,
) -> Result<crate::backup_files::Saved, AppError> {
    crate::backup_files::export(&app, &state.svc, &input.password).await
}

#[tauri::command]
pub async fn backup_inspect(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: BackupInspectInput,
) -> Result<self_manager_core::backup::BackupSummary, AppError> {
    crate::backup_files::inspect(&app, &state.svc, &input.source, &input.password).await
}

#[tauri::command]
pub async fn backup_restore(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: BackupRestoreInput,
) -> Result<self_manager_core::backup::BackupSummary, AppError> {
    let code = input.recovery_code.as_deref();
    crate::backup_files::restore(&app, &state.svc, &input.source, &input.password, code).await
}

#[tauri::command]
pub async fn note_imageSave(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: NoteIdInput,
) -> Result<crate::note_images::Saved, AppError> {
    crate::note_images::save(&app, &state.svc, &input.id).await
}

#[tauri::command]
pub async fn note_imageCopy(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: NoteIdInput,
) -> Result<Value, AppError> {
    crate::note_images::copy(&app, &state.svc, &input.id).await?;
    Ok(json!({}))
}

#[tauri::command]
pub async fn note_imagePasted(app: tauri::AppHandle) -> Result<Value, AppError> {
    Ok(json!({ "data": crate::note_images::pasted(&app).await? }))
}

#[tauri::command]
pub async fn note_pin(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: NoteIdInput,
) -> Result<Value, AppError> {
    #[cfg(windows)]
    let added = crate::note_windows::pin(&app, &state.svc, &input.id).await.map(|()| true)?;
    #[cfg(target_os = "android")]
    let added = crate::phone::android::pin_note(&app, &state.svc, &input.id).await?;
    Ok(json!({ "added": added }))
}

#[cfg(target_os = "android")]
fn no_note_window() -> AppError {
    AppError::unsupported("Chỉ máy tính có cửa sổ ghi chú", "no_note_window")
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unused_variables))]
pub async fn note_unpin(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: NoteIdInput,
) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    return Err(no_note_window());
    #[cfg(windows)]
    crate::note_windows::unpin(&app, &state.svc, &input.id).await.map(|()| json!({}))
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unused_variables))]
pub async fn note_setOnTop(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: NoteOnTopInput,
) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    return Err(no_note_window());
    #[cfg(windows)]
    crate::note_windows::set_on_top(&app, &state.svc, &input.id, input.on_top).await.map(|()| json!({}))
}

#[tauri::command]
#[cfg_attr(windows, allow(unused_variables))]
pub async fn note_widgetTarget(app: tauri::AppHandle) -> Result<Value, AppError> {
    #[cfg(windows)]
    return Ok(json!({ "target": null }));
    #[cfg(target_os = "android")]
    Ok(json!({ "target": crate::phone::android::note_target(&app).await }))
}

#[tauri::command]
#[cfg_attr(windows, allow(unused_variables))]
pub async fn note_showKeyboard(app: tauri::AppHandle) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    crate::phone::android::show_keyboard(&app).await;
    Ok(json!({}))
}

#[derive(Debug, Deserialize)]
pub struct NoteFolderInput {
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct NoteFolderSetInput {
    pub path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NoteFolderMissingInput {
    pub ids: Vec<String>,
    pub delete: bool,
}

#[cfg(target_os = "android")]
fn no_note_folder() -> AppError {
    AppError::unsupported("Chỉ máy tính lưu ghi chú ra thư mục", "no_note_folder")
}

#[cfg(windows)]
fn folder_of(app: &tauri::AppHandle) -> std::sync::Arc<self_manager_core::notes::folder::NoteFolder> {
    use tauri::Manager;
    app.state::<std::sync::Arc<self_manager_core::notes::folder::NoteFolder>>().inner().clone()
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unused_variables))]
pub async fn note_folder(app: tauri::AppHandle) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    return Err(no_note_folder());
    #[cfg(windows)]
    Ok(json!(folder_of(&app).status().await?))
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unused_variables))]
pub async fn note_folderCheck(app: tauri::AppHandle, input: NoteFolderInput) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    return Err(no_note_folder());
    #[cfg(windows)]
    Ok(json!({ "files": folder_of(&app).count(&input.path).await? }))
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unused_variables))]
pub async fn note_folderSet(app: tauri::AppHandle, input: NoteFolderSetInput) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    return Err(no_note_folder());
    #[cfg(windows)]
    Ok(json!(folder_of(&app).choose(input.path.as_deref()).await?))
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unused_variables))]
pub async fn note_folderMissing(app: tauri::AppHandle, input: NoteFolderMissingInput) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    return Err(no_note_folder());
    #[cfg(windows)]
    Ok(json!(folder_of(&app).settle_missing(&input.ids, input.delete).await?))
}

macro_rules! dispatched {
    ($($fn_name:ident => $wire:literal,)*) => {$(
        #[tauri::command]
        pub async fn $fn_name(
            state: State<'_, AppCoreState>,
            input: Option<Value>,
        ) -> Result<Value, AppError> {
            dispatch_json(&state.svc, $wire, input.unwrap_or_else(|| json!({}))).await
        }
    )*};
}

const MAX_DROPPED_FILE: usize = 20 * 1024 * 1024;

#[tauri::command]
pub async fn stash_dropped_file(
    app: tauri::AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<String, AppError> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::validation("Không nhận được file", "no_bytes"));
    };
    if bytes.len() > MAX_DROPPED_FILE {
        return Err(AppError::unsupported("File lớn hơn 20 MB, app không đọc được", "file_too_large"));
    }
    let name = request.headers().get("file-name").and_then(|v| v.to_str().ok()).unwrap_or("");
    let extension: String = name
        .rsplit_once('.')
        .map(|(_, e)| e.chars().filter(char::is_ascii_alphanumeric).take(8).collect())
        .unwrap_or_default();
    let io = |e: std::io::Error| AppError::io(format!("Không lưu tạm được file: {e}"), "stash_failed");
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::io(format!("Không lưu tạm được file: {e}"), "stash_failed"))?;
    std::fs::create_dir_all(&dir).map_err(io)?;
    let path = dir.join(format!("dropped.{}", extension.to_ascii_lowercase()));
    std::fs::write(&path, bytes).map_err(io)?;
    Ok(path.to_string_lossy().into_owned())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyInput {
    pub name: String,
}

#[tauri::command]
pub async fn copies_offer(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
) -> Result<Option<self_manager_core::copies::DataCopy>, AppError> {
    crate::copies::offer(&app, &state.svc).await
}

#[tauri::command]
pub async fn copies_restore(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: CopyInput,
) -> Result<(), AppError> {
    crate::copies::restore(&app, &state.svc, &state.db_path, &input.name).await
}

#[tauri::command]
pub async fn update_status(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
) -> Result<crate::update::UpdateStatus, AppError> {
    #[cfg(target_os = "android")]
    return Ok(crate::update::android::status(&app, &state.svc).await);
    #[cfg(windows)]
    crate::update::windows::status(&app, &state.svc).await
}

#[tauri::command]
pub async fn update_check(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
) -> Result<crate::update::UpdateStatus, AppError> {
    #[cfg(windows)]
    crate::update::windows::check(&app).await?;
    update_status(app, state).await
}

#[tauri::command]
pub async fn update_install(app: tauri::AppHandle, state: State<'_, AppCoreState>) -> Result<(), AppError> {
    #[cfg(windows)]
    return crate::update::windows::install(&app, &state.svc).await;
    #[cfg(not(windows))]
    {
        let _ = (app, state);
        Err(AppError::unsupported("Máy này không cài bản mới từ đây", "update_install_unsupported"))
    }
}

#[derive(serde::Deserialize)]
pub struct SwitchInput {
    pub enabled: bool,
}

#[tauri::command]
pub async fn update_set(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: SwitchInput,
) -> Result<crate::update::UpdateStatus, AppError> {
    #[cfg(target_os = "android")]
    return Ok(crate::update::android::set_enabled(&app, &state.svc, input.enabled).await);
    #[cfg(windows)]
    crate::update::windows::set_enabled(&app, &state.svc, input.enabled).await
}

#[tauri::command]
pub async fn backgroundSync_status(
    state: State<'_, AppCoreState>,
) -> Result<crate::phone::BackgroundSyncStatus, AppError> {
    #[cfg(target_os = "android")]
    return Ok(crate::phone::android::status(&state.svc).await);
    #[cfg(not(target_os = "android"))]
    {
        let _ = &state;
        Ok(crate::phone::BackgroundSyncStatus { available: false, enabled: false })
    }
}

#[tauri::command]
pub async fn backgroundSync_set(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: SwitchInput,
) -> Result<crate::phone::BackgroundSyncStatus, AppError> {
    #[cfg(target_os = "android")]
    return Ok(crate::phone::android::set_background_sync(&app, &state.svc, input.enabled).await);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, input.enabled);
        backgroundSync_status(state).await
    }
}

#[tauri::command]
pub async fn sync_allowNetwork(app: tauri::AppHandle, state: State<'_, AppCoreState>) -> Result<Value, AppError> {
    #[cfg(target_os = "android")]
    let allowed = crate::phone::android::local_network(&app, &state.svc, true).await;
    #[cfg(not(target_os = "android"))]
    let allowed = {
        let _ = (app, state);
        true
    };
    Ok(json!({ "allowed": allowed }))
}

#[tauri::command]
pub async fn background_status(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
) -> Result<crate::background::BackgroundStatus, AppError> {
    #[cfg(windows)]
    return crate::background::windows::status(&state.svc, &app.config().identifier).await;
    #[cfg(not(windows))]
    {
        use tauri_plugin_notification::{NotificationExt, PermissionState};
        let _ = state;
        let allowed = tauri::async_runtime::spawn_blocking(move || app.notification().permission_state()).await;
        let notifications_blocked = matches!(allowed, Ok(Ok(p)) if p != PermissionState::Granted);
        Ok(crate::background::BackgroundStatus { available: false, enabled: false, notifications_blocked })
    }
}

#[tauri::command]
pub async fn background_set(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: SwitchInput,
) -> Result<crate::background::BackgroundStatus, AppError> {
    #[cfg(windows)]
    crate::background::windows::set(&state.svc, input.enabled).await?;
    #[cfg(not(windows))]
    let _ = input.enabled;
    background_status(app, state).await
}

dispatched! {
    timetable_import => "timetable.import",
    diary_status => "diary.status",
    diary_setup => "diary.setup",
    diary_unlock => "diary.unlock",
    diary_lock => "diary.lock",
    diary_changePin => "diary.changePin",
    diary_newRecoveryCode => "diary.newRecoveryCode",
    diary_recover => "diary.recover",
    diary_erase => "diary.erase",
    diary_list => "diary.list",
    diary_get => "diary.get",
    diary_save => "diary.save",
    diary_unify => "diary.unify",
    note_list => "note.list",
    note_get => "note.get",
    note_create => "note.create",
    note_save => "note.save",
    note_setColor => "note.setColor",
    note_delete => "note.delete",
    note_imageAdd => "note.imageAdd",
    note_imageGet => "note.imageGet",
    sync_now => "sync.now",
    sync_log => "sync.log",
    pair_offer => "pair.offer",
    pair_stopOffer => "pair.stopOffer",
    pair_accept => "pair.accept",
    pair_resolveDiary => "pair.resolveDiary",
    pair_cancel => "pair.cancel",
    pair_revoke => "pair.revoke",
    timetable_importAi => "timetable.importAi",
    ai_status => "ai.status",
    ai_save => "ai.save",
    ai_update => "ai.update",
    ai_test => "ai.test",
    ai_forget => "ai.forget",
    ai_agents => "ai.agents",
    ai_chooseAgent => "ai.chooseAgent",
    timetable_importAgent => "timetable.importAgent",
    theme_get => "theme.get",
    theme_presets => "theme.presets",
    theme_check => "theme.check",
    theme_apply => "theme.apply",
    theme_reset => "theme.reset",
    theme_restore => "theme.restore",
    theme_design => "theme.design",
    theme_import => "theme.import",
    theme_images => "theme.images",
    theme_imageData => "theme.imageData",
    theme_imageAdd => "theme.imageAdd",
    theme_imageDelete => "theme.imageDelete",
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeDeviceInput {
    device: Device,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeCheckInput {
    device: Device,
    theme: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeApplyInput {
    devices: Vec<Device>,
    theme: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeDesignInput {
    device: Device,
    wish: String,
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    current: Option<Value>,
    #[serde(default)]
    pin: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeImportInput {
    device: Device,
    file: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeImageAddInput {
    name: String,
    data: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PinInput {
    pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportInput {
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportAiInput {
    source: String,
    pin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AiSaveInput {
    provider: String,
    region: Option<String>,
    model: Option<String>,
    api_key: String,
    pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AiChooseAgentInput {
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AiUpdateInput {
    model: String,
    region: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangePinInput {
    current_pin: String,
    new_pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoverInput {
    code: String,
    new_pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EraseInput {
    phrase: String,
    new_pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnifyInput {
    own_pin: String,
    other_pin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteIdInput {
    id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(target_os = "android", allow(dead_code))]
pub struct NoteOnTopInput {
    id: String,
    on_top: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteImageInput {
    data: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteCreateInput {
    title: String,
    body: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteColorInput {
    id: String,
    color: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteSaveInput {
    id: String,
    title: String,
    body: String,
    version: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DiaryListInput {
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DateInput {
    date: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DiarySaveInput {
    date: String,
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BackupExportInput {
    password: String,
    destination: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupInspectInput {
    source: String,
    password: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupRestoreInput {
    source: String,
    password: String,
    #[serde(default)]
    recovery_code: Option<String>,
}

fn parse_input<T: for<'de> Deserialize<'de>>(val: Value, default_field: &str) -> AppResult<T> {
    serde_json::from_value::<T>(val).map_err(|e| {
        AppError::validation(
            format!("Dữ liệu đầu vào không hợp lệ: {e}"),
            "invalid_input",
        )
        .with_field(default_field)
    })
}

pub async fn dispatch_json(svc: &Arc<CoreService>, name: &str, input: Value) -> AppResult<Value> {
    let to_val = |r: serde_json::Result<Value>| {
        r.map_err(|_| AppError::io("Lỗi tuần tự hóa JSON", "serialize_error"))
    };

    match name {
        "task.list" => {
            let inp: TaskListInput = parse_input(input, "done_cursor")?;
            to_val(serde_json::to_value(
                svc.task_list(inp.done_cursor.as_deref()).await?,
            ))
        }
        "task.create" => {
            let inp: TaskCreateInput = parse_input(input, "title")?;
            to_val(serde_json::to_value(svc.task_create(&inp.title).await?))
        }
        "task.update" => {
            let inp: TaskUpdateInput = parse_input(input, "patch")?;
            to_val(serde_json::to_value(
                svc.task_update(&inp.id, inp.patch).await?,
            ))
        }
        "task.move" => {
            let inp: TaskMoveInput = parse_input(input, "quadrant")?;
            to_val(serde_json::to_value(
                svc.task_move(&inp.id, inp.quadrant, inp.due_at, inp.after_id.as_deref())
                    .await?,
            ))
        }
        "task.keepInBoard" => {
            let inp: TaskKeepInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(
                svc.task_keep_in_board(&inp.id, inp.after_id.as_ref().map(Option::as_deref))
                    .await?,
            ))
        }
        "task.reorder" => {
            let inp: ReorderInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(
                svc.task_reorder(&inp.id, inp.after_id.as_deref()).await?,
            ))
        }
        "task.complete" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.task_complete(&inp.id).await?))
        }
        "task.restore" => {
            let inp: TaskRestoreInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(
                svc.task_restore(&inp.id, inp.quadrant, inp.due_at).await?,
            ))
        }
        "penalty.serve" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.penalty_serve(&inp.id).await?))
        }
        "task.delete" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.task_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "task.openLink" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.task_open_link(&inp.id).await?;
            Ok(json!({}))
        }
        "smallTask.list" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.small_task_list().await?))
        }
        "smallTask.create" => {
            let inp: TaskCreateInput = parse_input(input, "title")?;
            to_val(serde_json::to_value(
                svc.small_task_create(&inp.title).await?,
            ))
        }
        "smallTask.update" => {
            let inp: SmallTaskUpdateInput = parse_input(input, "patch")?;
            to_val(serde_json::to_value(
                svc.small_task_update(&inp.id, inp.patch).await?,
            ))
        }
        "smallTask.setDone" => {
            let inp: SmallTaskSetDoneInput = parse_input(input, "done")?;
            to_val(serde_json::to_value(
                svc.small_task_set_done(&inp.id, inp.done).await?,
            ))
        }
        "smallTask.undoLastTick" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.small_task_undo_last_tick().await?))
        }
        "smallTask.reorder" => {
            let inp: ReorderInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(
                svc.small_task_reorder(&inp.id, inp.after_id.as_deref())
                    .await?,
            ))
        }
        "smallTask.delete" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.small_task_delete(&inp.id).await?))
        }
        "timer.start" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.timer_start().await?))
        }
        "timer.select" => {
            let inp: TimerSelectInput = parse_input(input, "part")?;
            to_val(serde_json::to_value(svc.timer_select(inp.part).await?))
        }
        "timer.pause" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.timer_pause().await?))
        }
        "timer.resetPhase" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.timer_reset_phase().await?))
        }
        "timer.get" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.timer_get().await?))
        }
        "timetable.import" => {
            let inp: ImportInput = parse_input(input, "source")?;
            to_val(serde_json::to_value(svc.timetable_import(&inp.source).await?))
        }
        "timetable.importAi" => {
            let inp: ImportAiInput = parse_input(input, "source")?;
            to_val(serde_json::to_value(svc.timetable_import_ai(&inp.source, &inp.pin).await?))
        }
        "ai.status" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.ai_status().await?))
        }
        "ai.save" => {
            let inp: AiSaveInput = parse_input(input, "api_key")?;
            let api_key = zeroize::Zeroizing::new(inp.api_key);
            to_val(serde_json::to_value(
                svc.ai_save(&inp.provider, inp.region.as_deref(), inp.model.as_deref(), &api_key, &inp.pin)
                    .await?,
            ))
        }
        "ai.update" => {
            let inp: AiUpdateInput = parse_input(input, "model")?;
            to_val(serde_json::to_value(svc.ai_update(&inp.model, inp.region.as_deref()).await?))
        }
        "ai.test" => {
            let inp: PinInput = parse_input(input, "pin")?;
            svc.ai_test(&inp.pin).await?;
            Ok(json!({}))
        }
        "ai.forget" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.ai_forget().await?))
        }
        "ai.agents" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.ai_agents().await?))
        }
        "ai.chooseAgent" => {
            let inp: AiChooseAgentInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.ai_choose_agent(inp.id.as_deref()).await?))
        }
        "timetable.importAgent" => {
            let inp: ImportInput = parse_input(input, "source")?;
            to_val(serde_json::to_value(svc.timetable_import_agent(&inp.source).await?))
        }
        "theme.get" => {
            let inp: ThemeDeviceInput = parse_input(input, "device")?;
            to_val(serde_json::to_value(svc.theme_get(inp.device).await?))
        }
        "theme.presets" => {
            let inp: ThemeDeviceInput = parse_input(input, "device")?;
            Ok(json!({ "looks": svc.theme_presets(inp.device) }))
        }
        "theme.check" => {
            let inp: ThemeCheckInput = parse_input(input, "theme")?;
            to_val(serde_json::to_value(svc.theme_check(inp.device, &inp.theme).await?))
        }
        "theme.apply" => {
            let inp: ThemeApplyInput = parse_input(input, "theme")?;
            svc.theme_apply(&inp.devices, &inp.theme).await?;
            Ok(json!({}))
        }
        "theme.reset" => {
            let inp: ThemeDeviceInput = parse_input(input, "device")?;
            to_val(serde_json::to_value(svc.theme_reset(inp.device).await?))
        }
        "theme.restore" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.theme_restore(&inp.id).await?;
            Ok(json!({}))
        }
        "theme.design" => {
            let inp: ThemeDesignInput = parse_input(input, "wish")?;
            to_val(serde_json::to_value(
                svc.theme_design(inp.device, &inp.wish, &inp.images, inp.current.as_ref(), inp.pin.as_deref()).await?,
            ))
        }
        "theme.import" => {
            let inp: ThemeImportInput = parse_input(input, "file")?;
            to_val(serde_json::to_value(svc.theme_import(inp.device, &inp.file).await?))
        }
        "theme.images" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "images": svc.theme_images().await? }))
        }
        "theme.imageData" => {
            let inp: IdInput = parse_input(input, "id")?;
            Ok(json!({ "url": svc.theme_image_data(&inp.id).await? }))
        }
        "theme.imageAdd" => {
            let inp: ThemeImageAddInput = parse_input(input, "data")?;
            to_val(serde_json::to_value(svc.theme_image_add(&inp.name, &inp.data).await?))
        }
        "theme.imageDelete" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.theme_image_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "timetable.create" => {
            let inp: TimetableCreateInput = parse_input(input, "name")?;
            to_val(serde_json::to_value(
                svc.timetable_create(inp.name.as_deref()).await?,
            ))
        }
        "timetable.list" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "timetables": svc.timetable_list().await? }))
        }
        "timetable.get" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.timetable_get(&inp.id).await?))
        }
        "timetable.rename" => {
            let inp: TimetableRenameInput = parse_input(input, "name")?;
            to_val(serde_json::to_value(
                svc.timetable_rename(&inp.id, &inp.name).await?,
            ))
        }
        "timetable.delete" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.timetable_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "timetable.activate" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.timetable_activate(&inp.id).await?))
        }
        "timetable.week" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.timetable_week().await?))
        }
        "event.save" => {
            let inp: EventSaveCmdInput = parse_input(input, "event")?;
            to_val(serde_json::to_value(
                svc.event_save(EventSaveInput {
                    id: inp.id,
                    timetable_id: inp.timetable_id,
                    category_id: inp.category_id,
                    weekday: inp.weekday,
                    start: inp.start,
                    end: inp.end,
                    note: inp.note,
                })
                .await?,
            ))
        }
        "event.delete" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.event_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "aiUndo.list" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "undos": svc.ai_undo_list().await? }))
        }
        "aiUndo.restore" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.ai_undo_restore(&inp.id).await?))
        }
        "category.list" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "categories": svc.category_list().await? }))
        }
        "category.save" => {
            let inp: CategorySaveInput = parse_input(input, "name")?;
            to_val(serde_json::to_value(
                svc.category_save(inp.id.as_deref(), &inp.name, inp.color)
                    .await?,
            ))
        }
        "category.delete" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.category_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "roadmap.list" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.roadmap_list().await?))
        }
        "roadmap.save" => {
            let inp: RoadmapSaveInput = parse_input(input, "title")?;
            to_val(serde_json::to_value(
                svc.roadmap_save(
                    inp.id.as_deref(),
                    &inp.title,
                    inp.priority,
                    inp.session_minutes,
                )
                .await?,
            ))
        }
        "roadmap.delete" => {
            let inp: IdInput = parse_input(input, "id")?;
            svc.roadmap_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "roadmap.place" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.roadmap_place(&inp.id).await?))
        }
        "goal.tree" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "goals": svc.goal_tree().await? }))
        }
        "goal.save" => {
            let inp: GoalSaveInput = parse_input(input, "title")?;
            to_val(serde_json::to_value(
                svc.goal_save(
                    inp.id.as_deref(),
                    inp.level,
                    inp.parent_id.as_deref(),
                    &inp.title,
                )
                .await?,
            ))
        }
        "goal.setAchieved" => {
            let inp: GoalSetAchievedInput = parse_input(input, "achieved")?;
            to_val(serde_json::to_value(
                svc.goal_set_achieved(&inp.id, inp.achieved).await?,
            ))
        }
        "goal.delete" => {
            let inp: GoalDeleteInput = parse_input(input, "confirmed_count")?;
            let deleted = svc.goal_delete(&inp.id, inp.confirmed_count).await?;
            Ok(json!({ "deleted": deleted }))
        }
        "goal.toTask" => {
            let inp: IdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.goal_to_task(&inp.id).await?))
        }
        "settings.get" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.settings_get().await?))
        }
        "settings.update" => {
            let inp: SettingsUpdateInput = parse_input(input, "patch")?;
            to_val(serde_json::to_value(svc.settings_update(inp.patch).await?))
        }
        "app.state" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.app_state()))
        }
        "sync.status" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.sync_status().await?))
        }
        "device.rename" => {
            let inp: DeviceRenameInput = parse_input(input, "name")?;
            to_val(serde_json::to_value(svc.device_rename(&inp.name).await?))
        }
        "system.openSettings" => {
            let inp: SystemOpenSettingsInput = parse_input(input, "kind")?;
            svc.system_open_settings(&inp.kind)?;
            Ok(json!({}))
        }
        "diary.status" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.diary_status().await?))
        }
        "diary.setup" => {
            let inp: PinInput = parse_input(input, "pin")?;
            Ok(json!({ "recovery_code": svc.diary_setup(&inp.pin).await? }))
        }
        "diary.unlock" => {
            let inp: PinInput = parse_input(input, "pin")?;
            Ok(json!({ "today": svc.diary_unlock(&inp.pin).await? }))
        }
        "diary.lock" => {
            let _: EmptyInput = parse_input(input, "input")?;
            svc.diary_lock("user").await;
            Ok(json!({}))
        }
        "diary.changePin" => {
            let inp: ChangePinInput = parse_input(input, "new_pin")?;
            svc.diary_change_pin(&inp.current_pin, &inp.new_pin).await?;
            Ok(json!({}))
        }
        "diary.newRecoveryCode" => {
            let inp: PinInput = parse_input(input, "pin")?;
            Ok(json!({ "recovery_code": svc.diary_new_recovery_code(&inp.pin).await? }))
        }
        "diary.recover" => {
            let inp: RecoverInput = parse_input(input, "code")?;
            Ok(json!({ "today": svc.diary_recover(&inp.code, &inp.new_pin).await? }))
        }
        "diary.erase" => {
            let inp: EraseInput = parse_input(input, "phrase")?;
            Ok(json!({ "recovery_code": svc.diary_erase(&inp.phrase, &inp.new_pin).await? }))
        }
        "diary.list" => {
            let inp: DiaryListInput = parse_input(input, "cursor")?;
            to_val(serde_json::to_value(svc.diary_list(inp.cursor.as_deref()).await?))
        }
        "diary.get" => {
            let inp: DateInput = parse_input(input, "date")?;
            to_val(serde_json::to_value(svc.diary_get(&inp.date).await?))
        }
        "diary.save" => {
            let inp: DiarySaveInput = parse_input(input, "text")?;
            Ok(json!({ "saved_at": svc.diary_save(&inp.date, &inp.text).await? }))
        }
        "diary.unify" => {
            let inp: UnifyInput = parse_input(input, "own_pin")?;
            svc.diary_unify(&inp.own_pin, &inp.other_pin).await?;
            Ok(json!({}))
        }
        "note.list" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "notes": svc.note_list().await? }))
        }
        "note.get" => {
            let inp: NoteIdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.note_get(&inp.id).await?))
        }
        "note.create" => {
            let inp: NoteCreateInput = parse_input(input, "body")?;
            to_val(serde_json::to_value(svc.note_create(&inp.title, &inp.body).await?))
        }
        "note.save" => {
            let inp: NoteSaveInput = parse_input(input, "body")?;
            to_val(serde_json::to_value(
                svc.note_save(&inp.id, &inp.title, &inp.body, &inp.version).await?,
            ))
        }
        "note.setColor" => {
            let inp: NoteColorInput = parse_input(input, "color")?;
            to_val(serde_json::to_value(svc.note_set_color(&inp.id, inp.color.as_deref()).await?))
        }
        "note.delete" => {
            let inp: NoteIdInput = parse_input(input, "id")?;
            svc.note_delete(&inp.id).await?;
            Ok(json!({}))
        }
        "note.imageAdd" => {
            let inp: NoteImageInput = parse_input(input, "data")?;
            Ok(json!({ "name": svc.note_image_add(&inp.data).await? }))
        }
        "note.imageGet" => {
            let inp: NoteIdInput = parse_input(input, "id")?;
            to_val(serde_json::to_value(svc.note_image_get(&inp.id).await?))
        }
        "sync.now" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.sync_now().await?))
        }
        "sync.log" => {
            let _: EmptyInput = parse_input(input, "input")?;
            Ok(json!({ "entries": svc.sync_log().await? }))
        }
        "pair.offer" => {
            let _: EmptyInput = parse_input(input, "input")?;
            to_val(serde_json::to_value(svc.pair_offer().await?))
        }
        "pair.stopOffer" => {
            let _: EmptyInput = parse_input(input, "input")?;
            svc.pair_stop_offer().await;
            Ok(json!({}))
        }
        "pair.accept" => {
            let inp: PairAcceptInput = parse_input(input, "qr")?;
            to_val(serde_json::to_value(svc.pair_accept(&inp.qr).await?))
        }
        "pair.resolveDiary" => {
            let inp: PairResolveInput = parse_input(input, "own_pin")?;
            to_val(serde_json::to_value(
                svc.pair_resolve_diary(&inp.pairing_id, &inp.own_pin, &inp.other_pin).await?,
            ))
        }
        "pair.cancel" => {
            let inp: PairCancelInput = parse_input(input, "pairing_id")?;
            svc.pair_cancel(&inp.pairing_id).await?;
            Ok(json!({}))
        }
        "pair.revoke" => {
            let inp: PairRevokeInput = parse_input(input, "device_id")?;
            svc.pair_revoke(&inp.device_id).await?;
            Ok(json!({}))
        }
        "backup.export" => {
            let inp: BackupExportInput = parse_input(input, "password")?;
            let has_code = svc.backup_export(&inp.password, &inp.destination).await?;
            Ok(json!({ "warning": if has_code { "none" } else { "no_recovery_code" } }))
        }
        "backup.inspect" => {
            let inp: BackupInspectInput = parse_input(input, "source")?;
            to_val(serde_json::to_value(svc.backup_inspect(&inp.source, &inp.password).await?))
        }
        "backup.restore" => {
            let inp: BackupRestoreInput = parse_input(input, "source")?;
            to_val(serde_json::to_value(
                svc.backup_restore(&inp.source, &inp.password, inp.recovery_code.as_deref())
                    .await?,
            ))
        }
        _ => Err(AppError::unsupported(
            format!("Lệnh '{name}' chưa được hỗ trợ"),
            "unknown_command",
        )),
    }
}
