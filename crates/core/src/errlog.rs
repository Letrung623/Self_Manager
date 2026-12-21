//! On-device error log. It keeps only machine tokens (command names, error codes,
//! reason codes, code locations): never messages, user text or anything that names
//! the person, the device or the network. Nothing here leaves the device except
//! through a report the owner saves.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::ErrorCode;

const DEFAULT_CAP: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorSource {
    Command,
    Panic,
    Ui,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEvent {
    pub at_ms: i64,
    pub source: ErrorSource,
    #[serde(default, deserialize_with = "de_command", skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, deserialize_with = "de_code", skip_serializing_if = "Option::is_none")]
    pub code: Option<ErrorCode>,
    #[serde(default, deserialize_with = "de_reason", skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, deserialize_with = "de_location", skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

impl ErrorEvent {
    pub fn sanitized(&self) -> Self {
        let keep = |v: &Option<String>, ok: fn(&str) -> bool| v.clone().filter(|s| ok(s));
        Self {
            at_ms: self.at_ms,
            source: self.source,
            command: keep(&self.command, is_command),
            code: self.code,
            reason: keep(&self.reason, is_reason),
            location: keep(&self.location, is_location),
        }
    }
}

/// `task.update`, `small_task.set_done`
pub fn is_command(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'.')
}

/// `task_not_found`, `sqlx_io`, `type_error`
pub fn is_reason(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A file name with a line and an optional column: `lib.rs:42`, `index-B3x.js:1:2045`.
pub fn is_location(s: &str) -> bool {
    let mut parts = s.split(':');
    let Some(file) = parts.next() else { return false };
    let numbers: Vec<&str> = parts.collect();
    (1..=64).contains(&file.len())
        && file.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        && (1..=2).contains(&numbers.len())
        && numbers.iter().all(|n| (1..=9).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

fn token<'de, D: Deserializer<'de>>(d: D, ok: fn(&str) -> bool) -> Result<Option<String>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_str().filter(|s| ok(s)).map(str::to_owned))
}

pub fn de_command<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    token(d, is_command)
}

pub fn de_reason<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    token(d, is_reason)
}

pub fn de_location<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    token(d, is_location)
}

pub fn de_code<'de, D: Deserializer<'de>>(d: D) -> Result<Option<ErrorCode>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

/// JSON lines in `errors.jsonl`; when it would pass the cap it becomes `errors.old.jsonl`.
pub struct ErrorLog {
    current: PathBuf,
    older: PathBuf,
    cap: u64,
    lock: Mutex<()>,
}

impl ErrorLog {
    pub fn new(dir: &Path) -> Self {
        Self::with_cap(dir, DEFAULT_CAP)
    }

    pub fn with_cap(dir: &Path, cap: u64) -> Self {
        Self {
            current: dir.join("errors.jsonl"),
            older: dir.join("errors.old.jsonl"),
            cap,
            lock: Mutex::new(()),
        }
    }

    /// Best effort: a log that cannot be written must not become a second error.
    pub fn record(&self, event: &ErrorEvent) {
        let Ok(mut line) = serde_json::to_string(&event.sanitized()) else { return };
        line.push('\n');
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let size = fs::metadata(&self.current).map(|m| m.len()).unwrap_or(0);
        if size > 0 && size + line.len() as u64 > self.cap {
            let _ = fs::rename(&self.current, &self.older);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.current) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    /// Oldest first. Lines that fail to parse are skipped.
    pub fn events(&self) -> Vec<ErrorEvent> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut events: Vec<ErrorEvent> = [&self.older, &self.current]
            .iter()
            .filter_map(|p| fs::read_to_string(p).ok())
            .flat_map(|text| {
                text.lines()
                    .filter_map(|l| serde_json::from_str::<ErrorEvent>(l).ok())
                    .collect::<Vec<_>>()
            })
            .collect();
        events.sort_by_key(|e| e.at_ms);
        events
    }
}

pub struct ReportHeader {
    pub app_version: String,
    pub platform: String,
    pub os_version: String,
    pub exported_at_ms: i64,
}

pub fn render_report(header: &ReportHeader, events: &[ErrorEvent], offset: FixedOffset) -> String {
    let time = |ms: i64| {
        DateTime::from_timestamp_millis(ms)
            .map(|t| t.with_timezone(&offset).format("%Y-%m-%d %H:%M:%S %:z").to_string())
            .unwrap_or_else(|| ms.to_string())
    };
    let mut out = String::new();
    let _ = writeln!(out, "Self Manager - Báo cáo lỗi");
    let _ = writeln!(out, "Phiên bản: {}", header.app_version);
    let _ = writeln!(out, "Nền tảng: {}", header.platform);
    let _ = writeln!(out, "Hệ điều hành: {}", header.os_version);
    let _ = writeln!(out, "Xuất lúc: {}", time(header.exported_at_ms));
    let _ = writeln!(out, "Số lỗi: {}", events.len());
    out.push('\n');
    if events.is_empty() {
        out.push_str("Không có lỗi nào\n");
    }
    for e in events.iter().map(ErrorEvent::sanitized) {
        let source = serde_json::to_value(e.source).ok();
        let mut line = format!("{} | {}", time(e.at_ms), source.as_ref().and_then(|v| v.as_str()).unwrap_or(""));
        if let Some(c) = &e.command {
            let _ = write!(line, " | command={c}");
        }
        if let Some(code) = e.code.and_then(|c| serde_json::to_value(c).ok()) {
            let _ = write!(line, " | code={}", code.as_str().unwrap_or(""));
        }
        if let Some(r) = &e.reason {
            let _ = write!(line, " | reason={r}");
        }
        if let Some(l) = &e.location {
            let _ = write!(line, " | at={l}");
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}
