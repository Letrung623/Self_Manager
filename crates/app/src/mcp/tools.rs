//! The fixed list of tools an outside AI may call over MCP.
//!
//! Every tool calls one `CoreService` method, so the app's own rules apply exactly as in the
//! UI. There is no generic path: the diary, AI keys and agents, pairing and sync, the MCP
//! switch and opening links have no tool here, and a name not in [`TOOLS`] is refused.
//! Backups, the error report and importing a timetable file have only a tool that opens the
//! app's own dialog ([`Effect::Dialog`]): it takes no arguments and returns no outcome.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use self_manager_core::ai_undo::UndoTarget;

use super::Dialog;
use self_manager_core::error::{AppError, AppResult};
use self_manager_core::goals::GoalLevel;
use self_manager_core::pomodoro::{SmallTaskPatch, TimerPart};
use self_manager_core::service::CoreService;
use self_manager_core::settings::{SettingsPatch, TimerMode};
use self_manager_core::tasks::{Quadrant, TaskPatch};
use self_manager_core::timetable::EventSaveInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Read,
    Write,
    Delete,
    /// Opens a dialog for the user to finish; the tool itself reads and changes nothing.
    Dialog(Dialog),
}

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub effect: Effect,
    schema: fn() -> Value,
}

impl Tool {
    pub fn input_schema(&self) -> Value {
        (self.schema)()
    }

    /// The entry `tools/list` sends for this tool.
    pub fn listing(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.input_schema(),
            "annotations": {
                "title": self.title,
                "readOnlyHint": self.effect == Effect::Read,
                "destructiveHint": self.effect == Effect::Delete,
                "openWorldHint": false,
            },
        })
    }
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

// ---------- schema helpers ----------

fn object(props: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": props,
        "required": required,
        "additionalProperties": false,
    })
}

fn no_args() -> Value {
    object(json!({}), &[])
}

fn id_only() -> Value {
    object(json!({ "id": { "type": "string" } }), &["id"])
}

fn nullable(kind: &str, description: &str) -> Value {
    json!({ "type": [kind, "null"], "description": description })
}

const QUADRANTS: [&str; 5] = ["inbox", "deadline", "important", "minor", "delegated"];
const DUE_AT: &str = "Deadline as Unix time in milliseconds (local time from get_current_time). \
Required and in the future for 'important' and 'minor'.";

// ---------- the list ----------

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "get_current_time",
        title: "Current time",
        description: "Current time on the user's computer: Unix milliseconds, UTC offset and local date. \
Use it before computing any deadline or date.",
        effect: Effect::Read,
        schema: no_args,
    },
    // --- Actually Output ---
    Tool {
        name: "list_tasks",
        title: "List tasks",
        description: "Tasks of the Actually Output board: 'inbox' (not yet sorted), 'deadline', 'important', \
'minor' (not very important), 'delegated', the latest finished tasks ('done', 50 per page) and penalties \
waiting to be served. Times are Unix milliseconds.",
        effect: Effect::Read,
        schema: || {
            object(
                json!({ "done_cursor": { "type": "string", "description": "done_next of the previous page, for older finished tasks." } }),
                &[],
            )
        },
    },
    Tool {
        name: "add_task",
        title: "Add a task",
        description: "Add a task with a checkable output (\"Send the CV to FPT\", not \"Study English\"). \
Without a quadrant it goes to the inbox. 'important' and 'minor' need a future due_at; with 3 days or \
less left the app puts it in 'deadline' instead.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "title": { "type": "string", "maxLength": 200 },
                    "quadrant": { "enum": QUADRANTS },
                    "due_at": { "type": "integer", "description": DUE_AT },
                }),
                &["title"],
            )
        },
    },
    Tool {
        name: "update_task",
        title: "Edit a task",
        description: "Change a task's fields. Only the fields given change; null clears an optional field. \
To change its quadrant use move_task.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "title": { "type": "string", "maxLength": 200 },
                    "due_at": nullable("integer", DUE_AT),
                    "link": nullable("string", "Address or link."),
                    "note": nullable("string", "Free note."),
                    "reward": nullable("string", "Reward when the task is done."),
                    "penalty": nullable("string", "Penalty if the task is late."),
                    "delegate_name": nullable("string", "Who the task is delegated to (quadrant 'delegated')."),
                }),
                &["id"],
            )
        },
    },
    Tool {
        name: "move_task",
        title: "Move a task",
        description: "Move a task to another quadrant. 'important' and 'minor' need a future due_at (the \
task's current one is used if omitted). The answer has the quadrant the task really landed in.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "quadrant": { "enum": QUADRANTS },
                    "due_at": { "type": "integer", "description": DUE_AT },
                    "after_id": { "type": "string", "description": "Place it after this task; omitted puts it last." },
                }),
                &["id", "quadrant"],
            )
        },
    },
    Tool {
        name: "complete_task",
        title: "Finish a task",
        description: "Mark a task as done. The answer shows the task's reward, if any.",
        effect: Effect::Write,
        schema: id_only,
    },
    Tool {
        name: "restore_task",
        title: "Bring a task back",
        description: "Undo 'done' for a finished task. Without a quadrant it returns where it was finished from.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "quadrant": { "enum": QUADRANTS },
                    "due_at": { "type": "integer", "description": DUE_AT },
                }),
                &["id"],
            )
        },
    },
    Tool {
        name: "delete_task",
        title: "Delete a task",
        description: "Delete a task for good. Penalties it already triggered stay.",
        effect: Effect::Delete,
        schema: id_only,
    },
    Tool {
        name: "serve_penalty",
        title: "Serve a penalty",
        description: "Mark a pending penalty (from list_tasks 'pending_penalties') as served.",
        effect: Effect::Write,
        schema: id_only,
    },
    // --- Pomodoro ---
    Tool {
        name: "get_pomodoro",
        title: "Pomodoro status",
        description: "The Pomodoro timer (status, phase, remaining milliseconds, sessions and focus minutes \
today) and today's small tasks. Phase 'prep' means the preparation timer is selected, any other phase or \
status 'idle' the work and rest timer.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "add_small_task",
        title: "Add a small task",
        description: "Add a small task to today's Pomodoro list.",
        effect: Effect::Write,
        schema: || object(json!({ "title": { "type": "string", "maxLength": 200 } }), &["title"]),
    },
    Tool {
        name: "update_small_task",
        title: "Edit a small task",
        description: "Change a small task. Only the fields given change; null clears reward or penalty.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "title": { "type": "string", "maxLength": 200 },
                    "repeats_daily": { "type": "boolean" },
                    "reward": nullable("string", "Own reward for this small task."),
                    "penalty": nullable("string", "Own penalty for this small task."),
                }),
                &["id"],
            )
        },
    },
    Tool {
        name: "set_small_task_done",
        title: "Tick a small task",
        description: "Tick (done = true) or untick a small task of today.",
        effect: Effect::Write,
        schema: || object(json!({ "id": { "type": "string" }, "done": { "type": "boolean" } }), &["id", "done"]),
    },
    Tool {
        name: "undo_last_tick",
        title: "Undo the last tick",
        description: "Untick the small task ticked last.",
        effect: Effect::Write,
        schema: no_args,
    },
    Tool {
        name: "reorder_small_task",
        title: "Reorder a small task",
        description: "Move a small task after another one; after_id null puts it first.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({ "id": { "type": "string" }, "after_id": nullable("string", "The small task to place it after.") }),
                &["id", "after_id"],
            )
        },
    },
    Tool {
        name: "delete_small_task",
        title: "Delete a small task",
        description: "Delete a small task.",
        effect: Effect::Delete,
        schema: id_only,
    },
    Tool {
        name: "start_timer",
        title: "Start the timer",
        description: "Start or resume the selected Pomodoro timer. From idle it starts the first work phase; \
preparation runs only after select_timer_part.",
        effect: Effect::Write,
        schema: no_args,
    },
    Tool {
        name: "select_timer_part",
        title: "Choose the timer",
        description: "Choose which timer start_timer runs: 'prep' is preparation only, it rings and stops; \
'focus' is the work and rest rounds. Switching drops an unfinished phase without counting it; finished \
sessions stay. Selecting the current one changes nothing.",
        effect: Effect::Write,
        schema: || object(json!({ "part": { "enum": ["prep", "focus"] } }), &["part"]),
    },
    Tool {
        name: "pause_timer",
        title: "Pause the timer",
        description: "Pause the Pomodoro timer.",
        effect: Effect::Write,
        schema: no_args,
    },
    Tool {
        name: "reset_timer_phase",
        title: "Restart the phase",
        description: "Restart the current Pomodoro phase from its full length.",
        effect: Effect::Write,
        schema: no_args,
    },
    // --- Timetable ---
    Tool {
        name: "list_timetables",
        title: "List timetables",
        description: "All timetables; one of them may be active.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "get_timetable",
        title: "Read a timetable",
        description: "One timetable with its events.",
        effect: Effect::Read,
        schema: id_only,
    },
    Tool {
        name: "get_week",
        title: "This week's schedule",
        description: "The week grid of the active timetable, with roadmap sessions and free time.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "create_timetable",
        title: "Create a timetable",
        description: "Create an empty timetable.",
        effect: Effect::Write,
        schema: || object(json!({ "name": { "type": "string" } }), &[]),
    },
    Tool {
        name: "rename_timetable",
        title: "Rename a timetable",
        description: "Rename a timetable.",
        effect: Effect::Write,
        schema: || object(json!({ "id": { "type": "string" }, "name": { "type": "string" } }), &["id", "name"]),
    },
    Tool {
        name: "activate_timetable",
        title: "Activate a timetable",
        description: "Make a timetable the active one.",
        effect: Effect::Write,
        schema: id_only,
    },
    Tool {
        name: "delete_timetable",
        title: "Delete a timetable",
        description: "Delete a timetable and all its events.",
        effect: Effect::Delete,
        schema: id_only,
    },
    Tool {
        name: "save_event",
        title: "Add or edit an event",
        description: "Add an event to a timetable, or edit one when id is given. weekday: 1 = Monday … \
7 = Sunday. start and end are \"HH:MM\"; times before 07:00 count as the night after. At least 15 \
minutes, inside an enabled part of the day (the night part only if night_enabled in settings).",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string", "description": "Omit to add a new event." },
                    "timetable_id": { "type": "string" },
                    "category_id": { "type": "string", "description": "From list_categories." },
                    "weekday": { "type": "integer", "minimum": 1, "maximum": 7 },
                    "start": { "type": "string", "pattern": "^\\d{1,2}:\\d{2}$" },
                    "end": { "type": "string", "pattern": "^\\d{1,2}:\\d{2}$" },
                    "note": { "type": "string" },
                }),
                &["timetable_id", "category_id", "weekday", "start", "end"],
            )
        },
    },
    Tool {
        name: "delete_event",
        title: "Delete an event",
        description: "Delete one event of a timetable.",
        effect: Effect::Delete,
        schema: id_only,
    },
    Tool {
        name: "list_categories",
        title: "List categories",
        description: "Event categories (name and colour 1–9), shared by all timetables.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "save_category",
        title: "Add or edit a category",
        description: "Add a category, or rename / recolour one when id is given. color is 1–9.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "color": { "type": "integer", "minimum": 1, "maximum": 9 },
                }),
                &["name", "color"],
            )
        },
    },
    Tool {
        name: "delete_category",
        title: "Delete a category",
        description: "Delete a category.",
        effect: Effect::Delete,
        schema: id_only,
    },
    // --- Roadmap ---
    Tool {
        name: "list_roadmap",
        title: "List the roadmap",
        description: "Long-term roadmap items, where their weekly sessions are placed, and the weekly time budget.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "save_roadmap_item",
        title: "Add or edit a roadmap item",
        description: "Add a long-term item, or edit one when id is given. priority 1–3 (sessions per week); \
session_minutes 30–240 in steps of 15. The app places its sessions into free time of the active timetable.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "title": { "type": "string" },
                    "priority": { "type": "integer", "minimum": 1, "maximum": 3 },
                    "session_minutes": { "type": "integer", "minimum": 30, "maximum": 240, "multipleOf": 15 },
                }),
                &["title", "priority", "session_minutes"],
            )
        },
    },
    Tool {
        name: "place_roadmap_item",
        title: "Re-place a roadmap item",
        description: "Place a roadmap item's sessions again into the current free time.",
        effect: Effect::Write,
        schema: id_only,
    },
    Tool {
        name: "delete_roadmap_item",
        title: "Delete a roadmap item",
        description: "Delete a roadmap item and its placed sessions.",
        effect: Effect::Delete,
        schema: id_only,
    },
    // --- Goals ---
    Tool {
        name: "list_goals",
        title: "List goals",
        description: "The goal tree: 1-year goals, their 3-month goals and those goals' weekly goals.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "save_goal",
        title: "Add or edit a goal",
        description: "Add a goal, or edit one when id is given. A 'year' goal has no parent; a 'quarter' \
goal's parent is a 'year' goal; a 'week' goal's parent is a 'quarter' goal.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "id": { "type": "string" },
                    "level": { "enum": ["year", "quarter", "week"] },
                    "parent_id": nullable("string", "Parent goal id; null for a year goal."),
                    "title": { "type": "string", "maxLength": 300 },
                }),
                &["level", "parent_id", "title"],
            )
        },
    },
    Tool {
        name: "set_goal_achieved",
        title: "Mark a goal achieved",
        description: "Mark a goal achieved or not achieved.",
        effect: Effect::Write,
        schema: || object(json!({ "id": { "type": "string" }, "achieved": { "type": "boolean" } }), &["id", "achieved"]),
    },
    Tool {
        name: "goal_to_task",
        title: "Turn a goal into a task",
        description: "Add a task to the Actually Output inbox from a goal.",
        effect: Effect::Write,
        schema: id_only,
    },
    Tool {
        name: "delete_goal",
        title: "Delete a goal",
        description: "Delete a goal with all its sub-goals. confirmed_count must equal how many goals will be \
deleted (the goal and all its sub-goals, from list_goals); if it does not, nothing is deleted and the \
error says the right number. Tell the user that number before deleting.",
        effect: Effect::Delete,
        schema: || {
            object(
                json!({ "id": { "type": "string" }, "confirmed_count": { "type": "integer", "minimum": 1 } }),
                &["id", "confirmed_count"],
            )
        },
    },
    // --- Settings ---
    Tool {
        name: "get_settings",
        title: "Read settings",
        description: "General settings: display name, default rewards and penalties, night part of the day, \
Pomodoro lengths and timer mode, reminders.",
        effect: Effect::Read,
        schema: no_args,
    },
    Tool {
        name: "update_settings",
        title: "Change settings",
        description: "Change general settings. Only the fields given change; null clears a text. \
prep_minutes 0–60, work_minutes 1–180, rest_minutes 1–60. timer_mode is for the work and rest timer: \
'continuous' runs all four rounds one after another, 'stepwise' waits for the user after each round. \
prep_minutes 0 makes preparation impossible to select. remind_events notifies remind_events_minutes \
(1–180) before each event of the active timetable; remind_deadlines notifies 1 day and 1 hour before a task is due.",
        effect: Effect::Write,
        schema: || {
            object(
                json!({
                    "owner_name": nullable("string", "Name the app greets the user with."),
                    "default_reward_pomodoro": nullable("string", "Reward when all small tasks of a day are done."),
                    "default_penalty_overdue": nullable("string", "Penalty when a task becomes overdue."),
                    "default_penalty_pomodoro": nullable("string", "Penalty when a day's small tasks are not all done."),
                    "night_enabled": { "type": "boolean" },
                    "prep_minutes": { "type": "integer", "minimum": 0, "maximum": 60 },
                    "work_minutes": { "type": "integer", "minimum": 1, "maximum": 180 },
                    "rest_minutes": { "type": "integer", "minimum": 1, "maximum": 60 },
                    "timer_mode": { "enum": ["continuous", "stepwise"] },
                    "remind_events": { "type": "boolean" },
                    "remind_events_minutes": { "type": "integer", "minimum": 1, "maximum": 180 },
                    "remind_deadlines": { "type": "boolean" },
                }),
                &[],
            )
        },
    },
    // --- Dialogs the user finishes in the app ---
    Tool {
        name: "ask_user_to_save_backup",
        title: "Ask the user to save a backup",
        description: "Open Self Manager's 'save a backup' window on the user's screen. The user sets the \
backup password and picks where to save; you get no file, password or result. Use it when the user asks \
for a backup.",
        effect: Effect::Dialog(Dialog::BackupExport),
        schema: no_args,
    },
    Tool {
        name: "ask_user_to_restore_backup",
        title: "Ask the user to restore a backup",
        description: "Open Self Manager's 'restore from a backup' window. The user picks the backup file, \
types its password and confirms; the backup is merged into the current data. You get no result.",
        effect: Effect::Dialog(Dialog::BackupRestore),
        schema: no_args,
    },
    Tool {
        name: "ask_user_to_save_error_report",
        title: "Ask the user to save the error report",
        description: "Open Self Manager's window to save its error report (error codes only, no user data) \
to a file the user picks, for sending to the developer. You do not get the report.",
        effect: Effect::Dialog(Dialog::ErrorReport),
        schema: no_args,
    },
    Tool {
        name: "ask_user_to_import_timetable_file",
        title: "Ask the user to import a timetable file",
        description: "Open Self Manager's timetable import and let the user pick a schedule file (.xlsx, .csv, \
.ics or .pdf). The app reads it into a new timetable for the user to review; call list_timetables \
later to see it.",
        effect: Effect::Dialog(Dialog::TimetableImport),
        schema: no_args,
    },
];

// ---------- arguments ----------

fn args<T: DeserializeOwned>(value: Value) -> AppResult<T> {
    let value = if value.is_null() { Value::Object(Map::new()) } else { value };
    serde_json::from_value(value)
        .map_err(|e| AppError::validation(format!("Tham số không hợp lệ: {e}"), "invalid_arguments"))
}

/// Splits `{id, ...fields}` into the id and an object of the remaining fields.
fn split_id(value: Value) -> AppResult<(String, Value)> {
    let Value::Object(mut map) = value else {
        return Err(AppError::validation("Tham số không hợp lệ: cần một object", "invalid_arguments"));
    };
    match map.remove("id") {
        Some(Value::String(id)) => Ok((id, Value::Object(map))),
        _ => Err(AppError::validation("Tham số không hợp lệ: thiếu id", "invalid_arguments").with_field("id")),
    }
}

fn out<T: Serialize>(value: T) -> AppResult<Value> {
    serde_json::to_value(value).map_err(|_| AppError::io("Lỗi tuần tự hóa JSON", "serialize_error"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoneCursor {
    #[serde(default)]
    done_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Title {
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddTask {
    title: String,
    #[serde(default)]
    quadrant: Option<Quadrant>,
    #[serde(default)]
    due_at: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveTask {
    id: String,
    quadrant: Quadrant,
    #[serde(default)]
    due_at: Option<i64>,
    #[serde(default)]
    after_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreTask {
    id: String,
    #[serde(default)]
    quadrant: Option<Quadrant>,
    #[serde(default)]
    due_at: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectPart {
    part: TimerPart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetDone {
    id: String,
    done: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reorder {
    id: String,
    after_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionalName {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rename {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveEvent {
    #[serde(default)]
    id: Option<String>,
    timetable_id: String,
    category_id: String,
    weekday: i64,
    start: String,
    end: String,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveCategory {
    #[serde(default)]
    id: Option<String>,
    name: String,
    color: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveRoadmap {
    #[serde(default)]
    id: Option<String>,
    title: String,
    priority: i64,
    session_minutes: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveGoal {
    #[serde(default)]
    id: Option<String>,
    level: GoalLevel,
    parent_id: Option<String>,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetAchieved {
    id: String,
    achieved: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteGoal {
    id: String,
    confirmed_count: i64,
}

/// `SettingsPatch` without `first_launch_done`, which belongs to the app, not the user.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateSettings {
    #[serde(default, deserialize_with = "self_manager_core::settings::deserialize_double_option")]
    owner_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "self_manager_core::settings::deserialize_double_option")]
    default_reward_pomodoro: Option<Option<String>>,
    #[serde(default, deserialize_with = "self_manager_core::settings::deserialize_double_option")]
    default_penalty_overdue: Option<Option<String>>,
    #[serde(default, deserialize_with = "self_manager_core::settings::deserialize_double_option")]
    default_penalty_pomodoro: Option<Option<String>>,
    #[serde(default)]
    night_enabled: Option<bool>,
    #[serde(default)]
    prep_minutes: Option<i64>,
    #[serde(default)]
    work_minutes: Option<i64>,
    #[serde(default)]
    rest_minutes: Option<i64>,
    #[serde(default)]
    timer_mode: Option<TimerMode>,
    #[serde(default)]
    remind_events: Option<bool>,
    #[serde(default)]
    remind_events_minutes: Option<i64>,
    #[serde(default)]
    remind_deadlines: Option<bool>,
}

// ---------- calls ----------

/// Which timetable state to snapshot before a tool changes it, for the undo button.
fn undo_target(name: &str, input: &Value) -> Option<UndoTarget> {
    let text = |key: &str| input.get(key).and_then(Value::as_str).map(String::from);
    match name {
        "create_timetable" => Some(UndoTarget::NewTimetable),
        "rename_timetable" | "activate_timetable" | "delete_timetable" => text("id").map(UndoTarget::Timetable),
        "save_event" => match text("id") {
            Some(id) => Some(UndoTarget::Event(id)),
            None => text("timetable_id").map(UndoTarget::EventIn),
        },
        "delete_event" => text("id").map(UndoTarget::Event),
        "save_category" | "delete_category" => Some(UndoTarget::Categories),
        _ => None,
    }
}

/// Checks that a tool that takes nothing was given nothing.
pub fn no_arguments(input: Value) -> AppResult<()> {
    let _: NoArgs = args(input)?;
    Ok(())
}

/// Runs a tool from [`TOOLS`] for the AI app named `client`. `name` must come from [`find`].
/// Timetable changes are snapshotted first so the user can undo them.
pub async fn call(svc: &CoreService, client: &str, name: &str, input: Value) -> AppResult<Value> {
    let Some(target) = undo_target(name, &input) else {
        return run(svc, name, input).await;
    };
    let undo = svc.ai_undo_capture(client, name, target).await?;
    let result = run(svc, name, input).await;
    match &result {
        Ok(made) if name == "create_timetable" => {
            if let (Some(id), Some(title)) = (made["id"].as_str(), made["name"].as_str()) {
                svc.ai_undo_set_timetable(&undo, id, title).await?;
            }
        }
        Ok(_) => {}
        Err(_) => {
            // Nothing changed, so there is nothing to undo.
            let _ = svc.ai_undo_discard(&undo).await;
        }
    }
    result
}

async fn run(svc: &CoreService, name: &str, input: Value) -> AppResult<Value> {
    match name {
        "get_current_time" => {
            let _: NoArgs = args(input)?;
            let clock = svc.plat.clock.as_ref();
            let local = clock.local_datetime();
            Ok(json!({
                "now_ms": clock.now_ms(),
                "utc_offset_minutes": clock.local_offset_secs() / 60,
                "local": local.to_rfc3339(),
                "weekday": local.format("%A").to_string(),
            }))
        }

        "list_tasks" => {
            let a: DoneCursor = args(input)?;
            out(svc.task_list(a.done_cursor.as_deref()).await?)
        }
        "add_task" => {
            let a: AddTask = args(input)?;
            // Checked before creating, so a refused add leaves no deleted row to sync.
            if matches!(a.quadrant, Some(Quadrant::Important | Quadrant::Minor)) && a.due_at.is_none() {
                return Err(AppError::validation("Ô này bắt buộc có hạn chót", "due_required").with_field("due_at"));
            }
            let task = svc.task_create(&a.title).await?;
            match a.quadrant {
                None | Some(Quadrant::Inbox) => out(task),
                Some(quadrant) => match svc.task_move(&task.id, quadrant, a.due_at, None).await {
                    Ok(moved) => out(moved),
                    Err(err) => {
                        // Keep "add" all-or-nothing: a task the AI could not place is taken back.
                        let _ = svc.task_delete(&task.id).await;
                        Err(err)
                    }
                },
            }
        }
        "update_task" => {
            let (id, rest) = split_id(input)?;
            let patch: TaskPatch = args(rest)?;
            out(svc.task_update(&id, patch).await?)
        }
        "move_task" => {
            let a: MoveTask = args(input)?;
            out(svc.task_move(&a.id, a.quadrant, a.due_at, a.after_id.as_deref()).await?)
        }
        "complete_task" => {
            let a: Id = args(input)?;
            out(svc.task_complete(&a.id).await?)
        }
        "restore_task" => {
            let a: RestoreTask = args(input)?;
            out(svc.task_restore(&a.id, a.quadrant, a.due_at).await?)
        }
        "delete_task" => {
            let a: Id = args(input)?;
            svc.task_delete(&a.id).await?;
            Ok(json!({ "deleted": true }))
        }
        "serve_penalty" => {
            let a: Id = args(input)?;
            out(svc.penalty_serve(&a.id).await?)
        }

        "get_pomodoro" => {
            let _: NoArgs = args(input)?;
            Ok(json!({
                "timer": out(svc.timer_get().await?)?,
                "small_tasks": out(svc.small_task_list().await?)?,
            }))
        }
        "add_small_task" => {
            let a: Title = args(input)?;
            out(svc.small_task_create(&a.title).await?)
        }
        "update_small_task" => {
            let (id, rest) = split_id(input)?;
            let patch: SmallTaskPatch = args(rest)?;
            out(svc.small_task_update(&id, patch).await?)
        }
        "set_small_task_done" => {
            let a: SetDone = args(input)?;
            out(svc.small_task_set_done(&a.id, a.done).await?)
        }
        "undo_last_tick" => {
            let _: NoArgs = args(input)?;
            out(svc.small_task_undo_last_tick().await?)
        }
        "reorder_small_task" => {
            let a: Reorder = args(input)?;
            out(svc.small_task_reorder(&a.id, a.after_id.as_deref()).await?)
        }
        "delete_small_task" => {
            let a: Id = args(input)?;
            out(svc.small_task_delete(&a.id).await?)
        }
        "start_timer" => {
            let _: NoArgs = args(input)?;
            out(svc.timer_start().await?)
        }
        "select_timer_part" => {
            let a: SelectPart = args(input)?;
            out(svc.timer_select(a.part).await?)
        }
        "pause_timer" => {
            let _: NoArgs = args(input)?;
            out(svc.timer_pause().await?)
        }
        "reset_timer_phase" => {
            let _: NoArgs = args(input)?;
            out(svc.timer_reset_phase().await?)
        }

        "list_timetables" => {
            let _: NoArgs = args(input)?;
            Ok(json!({ "timetables": out(svc.timetable_list().await?)? }))
        }
        "get_timetable" => {
            let a: Id = args(input)?;
            out(svc.timetable_get(&a.id).await?)
        }
        "get_week" => {
            let _: NoArgs = args(input)?;
            out(svc.timetable_week().await?)
        }
        "create_timetable" => {
            let a: OptionalName = args(input)?;
            out(svc.timetable_create(a.name.as_deref()).await?)
        }
        "rename_timetable" => {
            let a: Rename = args(input)?;
            out(svc.timetable_rename(&a.id, &a.name).await?)
        }
        "activate_timetable" => {
            let a: Id = args(input)?;
            out(svc.timetable_activate(&a.id).await?)
        }
        "delete_timetable" => {
            let a: Id = args(input)?;
            svc.timetable_delete(&a.id).await?;
            Ok(json!({ "deleted": true }))
        }
        "save_event" => {
            let a: SaveEvent = args(input)?;
            out(svc
                .event_save(EventSaveInput {
                    id: a.id,
                    timetable_id: a.timetable_id,
                    category_id: a.category_id,
                    weekday: a.weekday,
                    start: a.start,
                    end: a.end,
                    note: a.note,
                })
                .await?)
        }
        "delete_event" => {
            let a: Id = args(input)?;
            svc.event_delete(&a.id).await?;
            Ok(json!({ "deleted": true }))
        }
        "list_categories" => {
            let _: NoArgs = args(input)?;
            Ok(json!({ "categories": out(svc.category_list().await?)? }))
        }
        "save_category" => {
            let a: SaveCategory = args(input)?;
            out(svc.category_save(a.id.as_deref(), &a.name, a.color).await?)
        }
        "delete_category" => {
            let a: Id = args(input)?;
            svc.category_delete(&a.id).await?;
            Ok(json!({ "deleted": true }))
        }

        "list_roadmap" => {
            let _: NoArgs = args(input)?;
            out(svc.roadmap_list().await?)
        }
        "save_roadmap_item" => {
            let a: SaveRoadmap = args(input)?;
            out(svc.roadmap_save(a.id.as_deref(), &a.title, a.priority, a.session_minutes).await?)
        }
        "place_roadmap_item" => {
            let a: Id = args(input)?;
            out(svc.roadmap_place(&a.id).await?)
        }
        "delete_roadmap_item" => {
            let a: Id = args(input)?;
            svc.roadmap_delete(&a.id).await?;
            Ok(json!({ "deleted": true }))
        }

        "list_goals" => {
            let _: NoArgs = args(input)?;
            Ok(json!({ "goals": out(svc.goal_tree().await?)? }))
        }
        "save_goal" => {
            let a: SaveGoal = args(input)?;
            out(svc.goal_save(a.id.as_deref(), a.level, a.parent_id.as_deref(), &a.title).await?)
        }
        "set_goal_achieved" => {
            let a: SetAchieved = args(input)?;
            out(svc.goal_set_achieved(&a.id, a.achieved).await?)
        }
        "goal_to_task" => {
            let a: Id = args(input)?;
            out(svc.goal_to_task(&a.id).await?)
        }
        "delete_goal" => {
            let a: DeleteGoal = args(input)?;
            Ok(json!({ "deleted": svc.goal_delete(&a.id, a.confirmed_count).await? }))
        }

        "get_settings" => {
            let _: NoArgs = args(input)?;
            out(svc.settings_get().await?)
        }
        "update_settings" => {
            let a: UpdateSettings = args(input)?;
            out(svc
                .settings_update(SettingsPatch {
                    owner_name: a.owner_name,
                    default_reward_pomodoro: a.default_reward_pomodoro,
                    default_penalty_overdue: a.default_penalty_overdue,
                    default_penalty_pomodoro: a.default_penalty_pomodoro,
                    night_enabled: a.night_enabled,
                    prep_minutes: a.prep_minutes,
                    work_minutes: a.work_minutes,
                    rest_minutes: a.rest_minutes,
                    timer_mode: a.timer_mode,
                    first_launch_done: None,
                    remind_events: a.remind_events,
                    remind_events_minutes: a.remind_events_minutes,
                    remind_deadlines: a.remind_deadlines,
                })
                .await?)
        }

        _ => Err(AppError::unsupported(format!("Công cụ '{name}' không tồn tại"), "unknown_tool")),
    }
}
