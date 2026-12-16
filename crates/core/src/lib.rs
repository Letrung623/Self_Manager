pub mod db;
pub mod error;
pub mod goals;
pub mod penalties;
pub mod platform;
pub mod pomodoro;
pub mod roadmap;
pub mod service;
pub mod settings;
pub mod tasks;
pub mod timetable;
pub mod util;

pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
