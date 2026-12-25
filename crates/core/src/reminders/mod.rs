//! When to remind the owner of timetable events and task deadlines, and with which words.

use serde::Serialize;
use sqlx::{Sqlite, Transaction};

use crate::db::{get_meta, set_meta};
use crate::error::AppResult;
use crate::platform::Clock;
use crate::settings::{get_active_timetable_id, load_settings, Settings};
use crate::util::format_hhmm;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const DEADLINE_LEADS_MS: [i64; 2] = [DAY_MS, HOUR_MS];

/// Up to when the due reminders were already handed out. Each device has its own.
const META_CHECKED_AT: &str = "reminders_checked_at";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reminder {
    /// `kind:id:target_ms:lead in minutes`, the same every time it is planned.
    pub key: String,
    pub at_ms: i64,
    pub target_ms: i64,
    pub title: String,
    pub body: String,
}

/// A weekly event. Minutes count from midnight of `weekday` and pass 1440 after midnight.
#[derive(Debug, sqlx::FromRow)]
struct EventRow {
    id: String,
    name: String,
    note: Option<String>,
    weekday: i64,
    start_min: i64,
    end_min: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct TaskRow {
    id: String,
    title: String,
    due_at: i64,
}

/// What reminders are made of. A kind the owner turned off is left empty.
struct Source {
    events: Vec<EventRow>,
    event_lead_ms: i64,
    tasks: Vec<TaskRow>,
}

enum Subject<'a> {
    Event(&'a EventRow),
    Deadline(&'a TaskRow),
}

struct Mark<'a> {
    subject: Subject<'a>,
    at_ms: i64,
    target_ms: i64,
}

impl Mark<'_> {
    fn same_target(&self, other: &Mark) -> bool {
        self.target_ms == other.target_ms && self.subject_key() == other.subject_key()
    }

    fn subject_key(&self) -> (&str, &str) {
        match self.subject {
            Subject::Event(e) => ("event", &e.id),
            Subject::Deadline(t) => ("deadline", &t.id),
        }
    }

    /// The text is true at `shown_ms`, which is later than the mark after a sleep.
    fn reminder(&self, shown_ms: i64, clock: &dyn Clock) -> Reminder {
        let (title, body) = match self.subject {
            Subject::Event(e) => {
                let hours = format!("{}–{}", format_hhmm(e.start_min), format_hhmm(e.end_min));
                let body = match e.note.as_deref() {
                    Some(note) if !note.is_empty() => format!("{hours} · {note}"),
                    _ => hours,
                };
                (format!("Sắp tới: {}", e.name), body)
            }
            Subject::Deadline(t) => (
                format!("Còn {}: {}", time_left(self.target_ms - shown_ms), t.title),
                format!("Hạn {}", due_label(self.target_ms, shown_ms, clock)),
            ),
        };
        let (kind, id) = self.subject_key();
        let lead_min = (self.target_ms - self.at_ms) / MINUTE_MS;
        Reminder {
            key: format!("{kind}:{id}:{}:{lead_min}", self.target_ms),
            at_ms: self.at_ms,
            target_ms: self.target_ms,
            title,
            body,
        }
    }
}

fn time_left(left_ms: i64) -> String {
    // A notification shown some seconds late still names its mark.
    let on_mark = DEADLINE_LEADS_MS.into_iter().find(|m| (m - MINUTE_MS..=*m).contains(&left_ms));
    let minutes = (on_mark.unwrap_or(left_ms) + MINUTE_MS - 1) / MINUTE_MS;
    match (minutes / 60, minutes % 60) {
        (24, 0) => "1 ngày".into(),
        (0, m) => format!("{m} phút"),
        (h, 0) => format!("{h} giờ"),
        (h, m) => format!("{h} giờ {m} phút"),
    }
}

fn due_label(due_ms: i64, shown_ms: i64, clock: &dyn Clock) -> String {
    let date = clock.date_of_ms(due_ms);
    let time = format_hhmm((due_ms - clock.midnight_ms(date)) / MINUTE_MS);
    match (date - clock.date_of_ms(shown_ms)).num_days() {
        0 => format!("{time} hôm nay"),
        1 => format!("{time} ngày mai"),
        _ => format!("{time} {}", date.format("%d/%m")),
    }
}

/// Every mark in `(from_ms, to_ms]`, soonest first.
fn marks<'a>(source: &'a Source, clock: &dyn Clock, from_ms: i64, to_ms: i64) -> Vec<Mark<'a>> {
    use chrono::Datelike;
    let mut out = Vec::new();

    // An event after midnight belongs to the day before.
    let mut date = clock.date_of_ms(from_ms) - chrono::Duration::days(1);
    let last = clock.date_of_ms(to_ms + source.event_lead_ms);
    while date <= last {
        let weekday = i64::from(date.weekday().number_from_monday());
        for e in source.events.iter().filter(|e| e.weekday == weekday) {
            let target_ms = clock.midnight_ms(date) + e.start_min * MINUTE_MS;
            out.push(Mark { subject: Subject::Event(e), at_ms: target_ms - source.event_lead_ms, target_ms });
        }
        date += chrono::Duration::days(1);
    }

    for t in &source.tasks {
        for lead in DEADLINE_LEADS_MS {
            out.push(Mark { subject: Subject::Deadline(t), at_ms: t.due_at - lead, target_ms: t.due_at });
        }
    }

    out.retain(|m| from_ms < m.at_ms && m.at_ms <= to_ms);
    out.sort_by_key(|m| m.at_ms);
    out
}

async fn load(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Source> {
    let Settings { remind_events, remind_events_minutes, remind_deadlines, .. } = load_settings(tx).await?;
    let timetable_id = if remind_events { get_active_timetable_id(tx).await? } else { None };
    let events = sqlx::query_as(
        "SELECT e.id, c.name, e.note, e.weekday, e.start_min, e.end_min
         FROM event e
         JOIN timetable t ON t.id = e.timetable_id AND t.deleted_at IS NULL
         JOIN category c ON c.id = e.category_id AND c.deleted_at IS NULL
         WHERE e.timetable_id = ? AND e.deleted_at IS NULL
           AND e.weekday IS NOT NULL AND e.start_min IS NOT NULL AND e.end_min IS NOT NULL
         ORDER BY e.id",
    )
    .bind(timetable_id)
    .fetch_all(&mut **tx)
    .await?;
    let tasks = if remind_deadlines {
        sqlx::query_as(
            "SELECT id, title, due_at FROM task
             WHERE deleted_at IS NULL AND completed_at IS NULL AND due_at IS NOT NULL
               AND quadrant IN ('deadline', 'important', 'minor')
             ORDER BY id",
        )
        .fetch_all(&mut **tx)
        .await?
    } else {
        Vec::new()
    };
    Ok(Source { events, event_lead_ms: remind_events_minutes * MINUTE_MS, tasks })
}

pub(crate) async fn upcoming(
    tx: &mut Transaction<'_, Sqlite>,
    clock: &dyn Clock,
    horizon_ms: i64,
) -> AppResult<Vec<Reminder>> {
    let now = clock.now_ms();
    let source = load(tx).await?;
    Ok(marks(&source, clock, now, now + horizon_ms).iter().map(|m| m.reminder(m.at_ms, clock)).collect())
}

/// Moves the checked-until time on every call, also when nothing is due: a task made today must
/// not ring its marks of yesterday, and a kind turned back on must not replay what it missed.
pub(crate) async fn due(tx: &mut Transaction<'_, Sqlite>, clock: &dyn Clock) -> AppResult<Vec<Reminder>> {
    let now = clock.now_ms();
    let checked = get_meta(tx, META_CHECKED_AT).await?.and_then(|v| v.parse::<i64>().ok());
    set_meta(tx, META_CHECKED_AT, &now.to_string()).await?;
    let Some(checked) = checked.filter(|c| *c < now) else {
        return Ok(Vec::new());
    };

    let source = load(tx).await?;
    let mut missed = marks(&source, clock, checked, now);
    missed.retain(|m| m.target_ms > now);
    let latest = missed.iter().enumerate().filter(|(i, m)| !missed[i + 1..].iter().any(|n| n.same_target(m)));
    Ok(latest.map(|(_, m)| m.reminder(now, clock)).collect())
}
