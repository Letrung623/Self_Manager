#![allow(non_snake_case)]
use std::marker::PhantomData;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use tauri::{Manager, State};

use self_manager_core::errlog::{self, ErrorEvent, ErrorLog, ErrorSource};
use self_manager_core::error::{AppError, AppResult, ErrorCode};
use self_manager_core::goals::GoalLevel;
use self_manager_core::pomodoro::{SmallTaskPatch, TimerPart};
use self_manager_core::service::CoreService;
use self_manager_core::settings::{deserialize_double_option, SettingsPatch};
use self_manager_core::tasks::{Quadrant, TaskPatch};
use self_manager_core::theme::Device;
use self_manager_core::timetable::EventSaveInput;

pub struct AppCoreState {
    pub svc: Arc<CoreService>,
    pub errors: Arc<ErrorLog>,
    pub db_path: std::path::PathBuf,
}

// An AI that calls a tool wrongly can be told the names of the types below, so they are part of what it sees.

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoneCursor {
    #[serde(default)]
    pub done_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Title {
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
pub struct MoveTask {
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
pub struct Id {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreTask {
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
pub struct SetDone {
    pub id: String,
    pub done: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reorder {
    pub id: String,
    pub after_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectPart {
    pub part: TimerPart,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalName {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveEvent {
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
pub struct SaveCategory {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub color: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveRoadmap {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
    pub priority: i64,
    pub session_minutes: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveGoal {
    #[serde(default)]
    pub id: Option<String>,
    pub level: GoalLevel,
    pub parent_id: Option<String>,
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetAchieved {
    pub id: String,
    pub achieved: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteGoal {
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
pub struct NameInput {
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemOpenSettingsInput {
    pub kind: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageErrorSource {
    Command,
    Ui,
}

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
    crate::errors::write_text(&app, &input.destination, &text)
        .map_err(|()| AppError::io("Không lưu được báo cáo lỗi vào nơi đã chọn", "error_report_write_failed"))?;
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
    input: Id,
) -> Result<crate::note_images::Saved, AppError> {
    crate::note_images::save(&app, &state.svc, &input.id).await
}

#[tauri::command]
pub async fn note_imageCopy(
    app: tauri::AppHandle,
    state: State<'_, AppCoreState>,
    input: Id,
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
    input: Id,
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
    input: Id,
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
    fn io(e: impl std::fmt::Display) -> AppError {
        AppError::io(format!("Không lưu tạm được file: {e}"), "stash_failed")
    }
    let dir = app.path().app_cache_dir().map_err(io)?;
    std::fs::create_dir_all(&dir).map_err(io)?;
    let path = dir.join(format!("dropped.{}", extension.to_ascii_lowercase()));
    std::fs::write(&path, bytes).map_err(io)?;
    Ok(path.to_string_lossy().into_owned())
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
    input: NameInput,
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

/// An input that must read as `T`. Tauri refuses any other one with its own words, before the command runs.
pub struct Checked<T>(Value, PhantomData<T>);

impl<'de, T: DeserializeOwned> Deserialize<'de> for Checked<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(from)?;
        T::deserialize(&value).map_err(serde::de::Error::custom)?;
        Ok(Self(value, PhantomData))
    }
}

impl<T> From<Checked<T>> for Option<Value> {
    fn from(input: Checked<T>) -> Self {
        Some(input.0)
    }
}

/// `area_verb` is the Tauri command for the `area.verb` arm of `dispatch_json`.
macro_rules! dispatched {
    (as $($fn_name:ident: $input:ty,)*) => {$(
        #[tauri::command]
        pub async fn $fn_name(state: State<'_, AppCoreState>, input: $input) -> AppResult<Value> {
            let input = Option::<Value>::from(input).unwrap_or_else(|| json!({}));
            dispatch_json(&state.svc, &stringify!($fn_name).replacen('_', ".", 1), input).await
        }
    )*};
    ($($fn_name:ident($input:ty),)*) => { dispatched! { as $($fn_name: Checked<$input>,)* } };
    ($($fn_name:ident,)*) => { dispatched! { as $($fn_name: Option<Value>,)* } };
}

dispatched! {
    task_list(DoneCursor),
    task_create(Title),
    task_update(TaskUpdateInput),
    task_move(MoveTask),
    task_keepInBoard(TaskKeepInput),
    task_reorder(Reorder),
    task_complete(Id),
    task_restore(RestoreTask),
    penalty_serve(Id),
    task_delete(Id),
    task_openLink(Id),
    smallTask_create(Title),
    smallTask_update(SmallTaskUpdateInput),
    smallTask_setDone(SetDone),
    smallTask_reorder(Reorder),
    smallTask_delete(Id),
    timer_select(SelectPart),
    timetable_create(OptionalName),
    timetable_get(Id),
    timetable_rename(Rename),
    timetable_delete(Id),
    timetable_activate(Id),
    event_save(SaveEvent),
    event_delete(Id),
    aiUndo_restore(Id),
    category_save(SaveCategory),
    category_delete(Id),
    roadmap_save(SaveRoadmap),
    roadmap_delete(Id),
    roadmap_place(Id),
    goal_save(SaveGoal),
    goal_setAchieved(SetAchieved),
    goal_delete(DeleteGoal),
    goal_toTask(Id),
    settings_update(SettingsUpdateInput),
    device_rename(NameInput),
    system_openSettings(SystemOpenSettingsInput),
}

dispatched! {
    smallTask_list,
    smallTask_undoLastTick,
    timer_start,
    timer_pause,
    timer_resetPhase,
    timer_get,
    timetable_list,
    timetable_week,
    aiUndo_list,
    category_list,
    roadmap_list,
    goal_tree,
    settings_get,
    app_state,
    sync_status,
    timetable_import,
    diary_status,
    diary_setup,
    diary_unlock,
    diary_lock,
    diary_changePin,
    diary_newRecoveryCode,
    diary_recover,
    diary_erase,
    diary_list,
    diary_get,
    diary_save,
    diary_unify,
    note_list,
    note_get,
    note_create,
    note_save,
    note_setColor,
    note_delete,
    note_imageAdd,
    note_imageGet,
    sync_now,
    sync_log,
    pair_offer,
    pair_stopOffer,
    pair_accept,
    pair_resolveDiary,
    pair_cancel,
    pair_revoke,
    timetable_importAi,
    ai_status,
    ai_save,
    ai_update,
    ai_test,
    ai_forget,
    ai_agents,
    ai_chooseAgent,
    timetable_importAgent,
    theme_get,
    theme_presets,
    theme_check,
    theme_apply,
    theme_reset,
    theme_restore,
    theme_design,
    theme_import,
    theme_images,
    theme_imageData,
    theme_imageAdd,
    theme_imageDelete,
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

pub(crate) fn out<T: Serialize>(value: T) -> AppResult<Value> {
    serde_json::to_value(value).map_err(|_| AppError::io("Lỗi tuần tự hóa JSON", "serialize_error"))
}

/// What a command was sent, and how its sender is told that it cannot be read.
pub(crate) struct Input {
    pub value: Value,
    pub refused: fn(serde_json::Error, &str) -> AppError,
}

impl Input {
    fn read<T: DeserializeOwned>(self, default_field: &str) -> AppResult<T> {
        serde_json::from_value(self.value).map_err(|e| (self.refused)(e, default_field))
    }

    fn id(self) -> AppResult<String> {
        self.read::<Id>("id").map(|input| input.id)
    }

    fn none(self) -> AppResult<()> {
        self.read::<NoArgs>("input").map(drop)
    }
}

pub async fn dispatch_json(svc: &Arc<CoreService>, name: &str, input: Value) -> AppResult<Value> {
    let refused = |e, field: &str| {
        AppError::validation(format!("Dữ liệu đầu vào không hợp lệ: {e}"), "invalid_input").with_field(field)
    };
    dispatch(svc, name, Input { value: input, refused }).await
}

pub(crate) async fn dispatch(svc: &Arc<CoreService>, name: &str, input: Input) -> AppResult<Value> {
    match name {
        "task.list" => {
            let inp: DoneCursor = input.read("done_cursor")?;
            out(svc.task_list(inp.done_cursor.as_deref()).await?)
        }
        "task.create" => {
            let inp: Title = input.read("title")?;
            out(svc.task_create(&inp.title).await?)
        }
        "task.update" => {
            let inp: TaskUpdateInput = input.read("patch")?;
            out(svc.task_update(&inp.id, inp.patch).await?)
        }
        "task.move" => {
            let inp: MoveTask = input.read("quadrant")?;
            out(svc.task_move(&inp.id, inp.quadrant, inp.due_at, inp.after_id.as_deref()).await?)
        }
        "task.keepInBoard" => {
            let inp: TaskKeepInput = input.read("id")?;
            out(svc.task_keep_in_board(&inp.id, inp.after_id.as_ref().map(Option::as_deref)).await?)
        }
        "task.reorder" => {
            let inp: Reorder = input.read("id")?;
            out(svc.task_reorder(&inp.id, inp.after_id.as_deref()).await?)
        }
        "task.complete" => {
            let id = input.id()?;
            out(svc.task_complete(&id).await?)
        }
        "task.restore" => {
            let inp: RestoreTask = input.read("id")?;
            out(svc.task_restore(&inp.id, inp.quadrant, inp.due_at).await?)
        }
        "penalty.serve" => {
            let id = input.id()?;
            out(svc.penalty_serve(&id).await?)
        }
        "task.delete" => {
            let id = input.id()?;
            svc.task_delete(&id).await?;
            Ok(json!({}))
        }
        "task.openLink" => {
            let id = input.id()?;
            svc.task_open_link(&id).await?;
            Ok(json!({}))
        }
        "smallTask.list" => {
            input.none()?;
            out(svc.small_task_list().await?)
        }
        "smallTask.create" => {
            let inp: Title = input.read("title")?;
            out(svc.small_task_create(&inp.title).await?)
        }
        "smallTask.update" => {
            let inp: SmallTaskUpdateInput = input.read("patch")?;
            out(svc.small_task_update(&inp.id, inp.patch).await?)
        }
        "smallTask.setDone" => {
            let inp: SetDone = input.read("done")?;
            out(svc.small_task_set_done(&inp.id, inp.done).await?)
        }
        "smallTask.undoLastTick" => {
            input.none()?;
            out(svc.small_task_undo_last_tick().await?)
        }
        "smallTask.reorder" => {
            let inp: Reorder = input.read("id")?;
            out(svc.small_task_reorder(&inp.id, inp.after_id.as_deref()).await?)
        }
        "smallTask.delete" => {
            let id = input.id()?;
            out(svc.small_task_delete(&id).await?)
        }
        "timer.start" => {
            input.none()?;
            out(svc.timer_start().await?)
        }
        "timer.select" => {
            let inp: SelectPart = input.read("part")?;
            out(svc.timer_select(inp.part).await?)
        }
        "timer.pause" => {
            input.none()?;
            out(svc.timer_pause().await?)
        }
        "timer.resetPhase" => {
            input.none()?;
            out(svc.timer_reset_phase().await?)
        }
        "timer.get" => {
            input.none()?;
            out(svc.timer_get().await?)
        }
        "timetable.import" => {
            let inp: ImportInput = input.read("source")?;
            out(svc.timetable_import(&inp.source).await?)
        }
        "timetable.importAi" => {
            let inp: ImportAiInput = input.read("source")?;
            out(svc.timetable_import_ai(&inp.source, &inp.pin).await?)
        }
        "ai.status" => {
            input.none()?;
            out(svc.ai_status().await?)
        }
        "ai.save" => {
            let inp: AiSaveInput = input.read("api_key")?;
            let api_key = zeroize::Zeroizing::new(inp.api_key);
            out(svc.ai_save(&inp.provider, inp.region.as_deref(), inp.model.as_deref(), &api_key, &inp.pin).await?)
        }
        "ai.update" => {
            let inp: AiUpdateInput = input.read("model")?;
            out(svc.ai_update(&inp.model, inp.region.as_deref()).await?)
        }
        "ai.test" => {
            let inp: PinInput = input.read("pin")?;
            svc.ai_test(&inp.pin).await?;
            Ok(json!({}))
        }
        "ai.forget" => {
            input.none()?;
            out(svc.ai_forget().await?)
        }
        "ai.agents" => {
            input.none()?;
            out(svc.ai_agents().await?)
        }
        "ai.chooseAgent" => {
            let inp: AiChooseAgentInput = input.read("id")?;
            out(svc.ai_choose_agent(inp.id.as_deref()).await?)
        }
        "timetable.importAgent" => {
            let inp: ImportInput = input.read("source")?;
            out(svc.timetable_import_agent(&inp.source).await?)
        }
        "theme.get" => {
            let inp: ThemeDeviceInput = input.read("device")?;
            out(svc.theme_get(inp.device).await?)
        }
        "theme.presets" => {
            let inp: ThemeDeviceInput = input.read("device")?;
            Ok(json!({ "looks": svc.theme_presets(inp.device) }))
        }
        "theme.check" => {
            let inp: ThemeCheckInput = input.read("theme")?;
            out(svc.theme_check(inp.device, &inp.theme).await?)
        }
        "theme.apply" => {
            let inp: ThemeApplyInput = input.read("theme")?;
            svc.theme_apply(&inp.devices, &inp.theme).await?;
            Ok(json!({}))
        }
        "theme.reset" => {
            let inp: ThemeDeviceInput = input.read("device")?;
            out(svc.theme_reset(inp.device).await?)
        }
        "theme.restore" => {
            let id = input.id()?;
            svc.theme_restore(&id).await?;
            Ok(json!({}))
        }
        "theme.design" => {
            let inp: ThemeDesignInput = input.read("wish")?;
            out(svc.theme_design(inp.device, &inp.wish, &inp.images, inp.current.as_ref(), inp.pin.as_deref()).await?)
        }
        "theme.import" => {
            let inp: ThemeImportInput = input.read("file")?;
            out(svc.theme_import(inp.device, &inp.file).await?)
        }
        "theme.images" => {
            input.none()?;
            Ok(json!({ "images": svc.theme_images().await? }))
        }
        "theme.imageData" => {
            let id = input.id()?;
            Ok(json!({ "url": svc.theme_image_data(&id).await? }))
        }
        "theme.imageAdd" => {
            let inp: ThemeImageAddInput = input.read("data")?;
            out(svc.theme_image_add(&inp.name, &inp.data).await?)
        }
        "theme.imageDelete" => {
            let id = input.id()?;
            svc.theme_image_delete(&id).await?;
            Ok(json!({}))
        }
        "timetable.create" => {
            let inp: OptionalName = input.read("name")?;
            out(svc.timetable_create(inp.name.as_deref()).await?)
        }
        "timetable.list" => {
            input.none()?;
            Ok(json!({ "timetables": svc.timetable_list().await? }))
        }
        "timetable.get" => {
            let id = input.id()?;
            out(svc.timetable_get(&id).await?)
        }
        "timetable.rename" => {
            let inp: Rename = input.read("name")?;
            out(svc.timetable_rename(&inp.id, &inp.name).await?)
        }
        "timetable.delete" => {
            let id = input.id()?;
            svc.timetable_delete(&id).await?;
            Ok(json!({}))
        }
        "timetable.activate" => {
            let id = input.id()?;
            out(svc.timetable_activate(&id).await?)
        }
        "timetable.week" => {
            input.none()?;
            out(svc.timetable_week().await?)
        }
        "event.save" => {
            let inp: SaveEvent = input.read("event")?;
            out(svc.event_save(EventSaveInput {
                id: inp.id,
                timetable_id: inp.timetable_id,
                category_id: inp.category_id,
                weekday: inp.weekday,
                start: inp.start,
                end: inp.end,
                note: inp.note,
            })
            .await?)
        }
        "event.delete" => {
            let id = input.id()?;
            svc.event_delete(&id).await?;
            Ok(json!({}))
        }
        "aiUndo.list" => {
            input.none()?;
            Ok(json!({ "undos": svc.ai_undo_list().await? }))
        }
        "aiUndo.restore" => {
            let id = input.id()?;
            out(svc.ai_undo_restore(&id).await?)
        }
        "category.list" => {
            input.none()?;
            Ok(json!({ "categories": svc.category_list().await? }))
        }
        "category.save" => {
            let inp: SaveCategory = input.read("name")?;
            out(svc.category_save(inp.id.as_deref(), &inp.name, inp.color).await?)
        }
        "category.delete" => {
            let id = input.id()?;
            svc.category_delete(&id).await?;
            Ok(json!({}))
        }
        "roadmap.list" => {
            input.none()?;
            out(svc.roadmap_list().await?)
        }
        "roadmap.save" => {
            let inp: SaveRoadmap = input.read("title")?;
            out(svc.roadmap_save(inp.id.as_deref(), &inp.title, inp.priority, inp.session_minutes).await?)
        }
        "roadmap.delete" => {
            let id = input.id()?;
            svc.roadmap_delete(&id).await?;
            Ok(json!({}))
        }
        "roadmap.place" => {
            let id = input.id()?;
            out(svc.roadmap_place(&id).await?)
        }
        "goal.tree" => {
            input.none()?;
            Ok(json!({ "goals": svc.goal_tree().await? }))
        }
        "goal.save" => {
            let inp: SaveGoal = input.read("title")?;
            out(svc.goal_save(inp.id.as_deref(), inp.level, inp.parent_id.as_deref(), &inp.title).await?)
        }
        "goal.setAchieved" => {
            let inp: SetAchieved = input.read("achieved")?;
            out(svc.goal_set_achieved(&inp.id, inp.achieved).await?)
        }
        "goal.delete" => {
            let inp: DeleteGoal = input.read("confirmed_count")?;
            let deleted = svc.goal_delete(&inp.id, inp.confirmed_count).await?;
            Ok(json!({ "deleted": deleted }))
        }
        "goal.toTask" => {
            let id = input.id()?;
            out(svc.goal_to_task(&id).await?)
        }
        "settings.get" => {
            input.none()?;
            out(svc.settings_get().await?)
        }
        "settings.update" => {
            let inp: SettingsUpdateInput = input.read("patch")?;
            out(svc.settings_update(inp.patch).await?)
        }
        "app.state" => {
            input.none()?;
            out(svc.app_state())
        }
        "sync.status" => {
            input.none()?;
            out(svc.sync_status().await?)
        }
        "device.rename" => {
            let inp: NameInput = input.read("name")?;
            out(svc.device_rename(&inp.name).await?)
        }
        "system.openSettings" => {
            let inp: SystemOpenSettingsInput = input.read("kind")?;
            svc.system_open_settings(&inp.kind)?;
            Ok(json!({}))
        }
        "diary.status" => {
            input.none()?;
            out(svc.diary_status().await?)
        }
        "diary.setup" => {
            let inp: PinInput = input.read("pin")?;
            Ok(json!({ "recovery_code": svc.diary_setup(&inp.pin).await? }))
        }
        "diary.unlock" => {
            let inp: PinInput = input.read("pin")?;
            Ok(json!({ "today": svc.diary_unlock(&inp.pin).await? }))
        }
        "diary.lock" => {
            input.none()?;
            svc.diary_lock("user").await;
            Ok(json!({}))
        }
        "diary.changePin" => {
            let inp: ChangePinInput = input.read("new_pin")?;
            svc.diary_change_pin(&inp.current_pin, &inp.new_pin).await?;
            Ok(json!({}))
        }
        "diary.newRecoveryCode" => {
            let inp: PinInput = input.read("pin")?;
            Ok(json!({ "recovery_code": svc.diary_new_recovery_code(&inp.pin).await? }))
        }
        "diary.recover" => {
            let inp: RecoverInput = input.read("code")?;
            Ok(json!({ "today": svc.diary_recover(&inp.code, &inp.new_pin).await? }))
        }
        "diary.erase" => {
            let inp: EraseInput = input.read("phrase")?;
            Ok(json!({ "recovery_code": svc.diary_erase(&inp.phrase, &inp.new_pin).await? }))
        }
        "diary.list" => {
            let inp: DiaryListInput = input.read("cursor")?;
            out(svc.diary_list(inp.cursor.as_deref()).await?)
        }
        "diary.get" => {
            let inp: DateInput = input.read("date")?;
            out(svc.diary_get(&inp.date).await?)
        }
        "diary.save" => {
            let inp: DiarySaveInput = input.read("text")?;
            Ok(json!({ "saved_at": svc.diary_save(&inp.date, &inp.text).await? }))
        }
        "diary.unify" => {
            let inp: UnifyInput = input.read("own_pin")?;
            svc.diary_unify(&inp.own_pin, &inp.other_pin).await?;
            Ok(json!({}))
        }
        "note.list" => {
            input.none()?;
            Ok(json!({ "notes": svc.note_list().await? }))
        }
        "note.get" => {
            let id = input.id()?;
            out(svc.note_get(&id).await?)
        }
        "note.create" => {
            let inp: NoteCreateInput = input.read("body")?;
            out(svc.note_create(&inp.title, &inp.body).await?)
        }
        "note.save" => {
            let inp: NoteSaveInput = input.read("body")?;
            out(svc.note_save(&inp.id, &inp.title, &inp.body, &inp.version).await?)
        }
        "note.setColor" => {
            let inp: NoteColorInput = input.read("color")?;
            out(svc.note_set_color(&inp.id, inp.color.as_deref()).await?)
        }
        "note.delete" => {
            let id = input.id()?;
            svc.note_delete(&id).await?;
            Ok(json!({}))
        }
        "note.imageAdd" => {
            let inp: NoteImageInput = input.read("data")?;
            Ok(json!({ "name": svc.note_image_add(&inp.data).await? }))
        }
        "note.imageGet" => {
            let id = input.id()?;
            out(svc.note_image_get(&id).await?)
        }
        "sync.now" => {
            input.none()?;
            out(svc.sync_now().await?)
        }
        "sync.log" => {
            input.none()?;
            Ok(json!({ "entries": svc.sync_log().await? }))
        }
        "pair.offer" => {
            input.none()?;
            out(svc.pair_offer().await?)
        }
        "pair.stopOffer" => {
            input.none()?;
            svc.pair_stop_offer().await;
            Ok(json!({}))
        }
        "pair.accept" => {
            let inp: PairAcceptInput = input.read("qr")?;
            out(svc.pair_accept(&inp.qr).await?)
        }
        "pair.resolveDiary" => {
            let inp: PairResolveInput = input.read("own_pin")?;
            out(svc.pair_resolve_diary(&inp.pairing_id, &inp.own_pin, &inp.other_pin).await?)
        }
        "pair.cancel" => {
            let inp: PairCancelInput = input.read("pairing_id")?;
            svc.pair_cancel(&inp.pairing_id).await?;
            Ok(json!({}))
        }
        "pair.revoke" => {
            let inp: PairRevokeInput = input.read("device_id")?;
            svc.pair_revoke(&inp.device_id).await?;
            Ok(json!({}))
        }
        "backup.export" => {
            let inp: BackupExportInput = input.read("password")?;
            let has_code = svc.backup_export(&inp.password, &inp.destination).await?;
            Ok(json!({ "warning": if has_code { "none" } else { "no_recovery_code" } }))
        }
        "backup.inspect" => {
            let inp: BackupInspectInput = input.read("source")?;
            out(svc.backup_inspect(&inp.source, &inp.password).await?)
        }
        "backup.restore" => {
            let inp: BackupRestoreInput = input.read("source")?;
            out(svc.backup_restore(&inp.source, &inp.password, inp.recovery_code.as_deref()).await?)
        }
        _ => Err(AppError::unsupported(
            format!("Lệnh '{name}' chưa được hỗ trợ"),
            "unknown_command",
        )),
    }
}
