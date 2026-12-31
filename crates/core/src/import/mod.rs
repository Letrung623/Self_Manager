mod cells;
pub(crate) mod layout;
pub(crate) mod sources;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use ts_rs::TS;

use crate::db::insert_row;
use crate::error::{AppError, AppResult};
use crate::platform::Platform;
use crate::service::CoreService;
use crate::timetable::{self, Event, EventSource, Timetable};

const MAX_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SkipReason {
    Unreadable,
    NoTime,
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkippedRow {
    pub row: i64,
    pub text: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TimetableImportResponse {
    pub timetable: Timetable,
    pub events: Vec<Event>,
    pub skipped: Vec<SkippedRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Draft {
    pub subject: String,
    pub weekday: Option<i64>,
    pub start_min: Option<i64>,
    pub end_min: Option<i64>,
    pub room: Option<String>,
    pub needs_review: bool,
}

#[derive(Debug, Default)]
pub struct Parsed {
    pub drafts: Vec<Draft>,
    pub skipped: Vec<SkippedRow>,
}

impl Parsed {
    fn tidy(mut self) -> Self {
        let mut seen = HashSet::new();
        let mut kept = Vec::new();
        for d in self.drafts {
            let key = (d.subject.to_lowercase(), d.weekday, d.start_min, d.end_min);
            if seen.insert(key) {
                kept.push(d);
            } else {
                self.skipped.push(SkippedRow {
                    row: 0,
                    text: d.subject,
                    reason: SkipReason::Duplicate,
                });
            }
        }
        kept.sort_by_key(|d| (d.weekday, d.start_min));
        Self { drafts: kept, skipped: self.skipped }
    }
}

pub(crate) fn nothing_found() -> AppError {
    AppError::validation("Không đọc được lịch trong file này", "no_timetable_found")
        .with_field("source")
}

async fn insert_event(
    tx: &mut Transaction<'_, Sqlite>,
    timetable_id: &str,
    category_id: &str,
    d: &Draft,
    plat: &Platform,
) -> AppResult<()> {
    let now = plat.clock.now_ms();
    let note = d.room.as_ref().map(|r| r.chars().take(200).collect::<String>());
    let cells = [
        ("timetable_id", json!(timetable_id)),
        ("category_id", json!(category_id)),
        ("weekday", json!(d.weekday)),
        ("start_min", json!(d.start_min)),
        ("end_min", json!(d.end_min)),
        ("note", json!(note)),
        ("source", json!(EventSource::Import)),
        ("roadmap_item_id", json!(null)),
        ("needs_review", json!(d.needs_review)),
    ];
    insert_row(tx, "event", &plat.random.new_uuid_v7(now), now, &cells).await
}

pub(crate) async fn read_source(source: &str) -> AppResult<(Vec<u8>, sources::Kind)> {
    let cannot_read = || AppError::io("Không đọc được file này", "import_read_failed");
    let meta = tokio::fs::metadata(source).await.map_err(|_| cannot_read())?;
    if !meta.is_file() {
        return Err(cannot_read());
    }
    if meta.len() > MAX_BYTES {
        return Err(AppError::unsupported("File lớn hơn 20 MB", "file_too_large").with_field("source"));
    }
    let bytes = tokio::fs::read(source).await.map_err(|_| cannot_read())?;
    let kind = sources::detect(source, &bytes)?;
    Ok((bytes, kind))
}

impl CoreService {
    pub async fn timetable_import(&self, source: &str) -> AppResult<TimetableImportResponse> {
        let (bytes, kind) = read_source(source).await?;
        let pdf = self.plat.pdf.clone();
        let offset = self.plat.clock.local_offset_secs();
        let parsed = tokio::task::spawn_blocking(move || {
            sources::parse(kind, &bytes, pdf.as_ref(), offset)
        })
        .await
        .map_err(|_| nothing_found())??;
        self.save_import(parsed).await
    }

    pub(crate) async fn save_import(&self, parsed: Parsed) -> AppResult<TimetableImportResponse> {
        let parsed = parsed.tidy();
        if parsed.drafts.is_empty() {
            return Err(nothing_found());
        }

        let full = self
            .write(&["timetable"], async |tx| {
                let created = timetable::create_timetable(tx, None, &self.plat).await?;
                for d in &parsed.drafts {
                    let name: String = d.subject.chars().take(100).collect();
                    let category =
                        crate::roadmap::find_or_create_category_for_item(tx, name.trim(), &self.plat).await?;
                    insert_event(tx, &created.id, &category, d, &self.plat).await?;
                }
                timetable::get_timetable(tx, &created.id).await
            })
            .await?;
        Ok(TimetableImportResponse {
            timetable: full.timetable,
            events: full.events,
            skipped: parsed.skipped,
        })
    }
}
