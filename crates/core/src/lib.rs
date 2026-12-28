pub mod ai;
pub mod ai_undo;
pub mod backup;
pub mod copies;
pub mod crypto;
pub mod db;
pub mod diary;
pub mod errlog;
pub mod error;
pub mod goals;
pub mod import;
pub mod notes;
pub mod penalties;
pub mod platform;
pub mod pomodoro;
pub mod reminders;
pub mod roadmap;
pub mod service;
pub mod settings;
pub mod sync;
pub mod tasks;
pub mod theme;
pub mod timetable;
pub mod util;

pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
