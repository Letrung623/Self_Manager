use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum ErrorCode {
    Validation,
    NotFound,
    Conflict,
    Locked,
    AuthFailed,
    RateLimited,
    Unsupported,
    Io,
    Network,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErrorDetails {
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflict_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_s: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[error("{code:?}: {message}")]
#[ts(export)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub details: ErrorDetails,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: ErrorDetails {
                reason: reason.into(),
                field: None,
                conflict_ids: None,
                retry_after_s: None,
                count: None,
            },
        }
    }

    pub fn validation(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::Validation, message, reason)
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.details.field = Some(field.into());
        self
    }

    pub fn with_conflicts(mut self, ids: Vec<String>) -> Self {
        self.details.conflict_ids = Some(ids);
        self
    }

    pub fn with_retry_after(mut self, secs: i64) -> Self {
        self.details.retry_after_s = Some(secs.max(0));
        self
    }

    pub fn with_count(mut self, count: i64) -> Self {
        self.details.count = Some(count);
        self
    }

    pub fn not_found(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message, reason)
    }

    pub fn conflict(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message, reason)
    }

    pub fn locked() -> Self {
        Self::new(
            ErrorCode::Locked,
            "Nhật ký đang khóa, hãy nhập mã PIN",
            "diary_locked",
        )
    }

    pub fn auth_failed(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::AuthFailed, message, reason)
    }

    pub fn rate_limited(retry_after_s: i64) -> Self {
        Self::new(
            ErrorCode::RateLimited,
            format!("Thử sai quá nhiều lần, vui lòng đợi {retry_after_s} giây"),
            "rate_limited",
        )
        .with_retry_after(retry_after_s)
    }

    pub fn unsupported(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unsupported, message, reason)
    }

    pub fn io(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::Io, message, reason)
    }

    pub fn network(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::Network, message, reason)
    }

    pub fn version(message: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::new(ErrorCode::Version, message, reason)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        Self::io(
            "Không thể truy cập dữ liệu cục bộ",
            format!("sqlx_{}", err_kind_label(&err)),
        )
    }
}

fn err_kind_label(err: &sqlx::Error) -> &'static str {
    match err {
        sqlx::Error::RowNotFound => "not_found",
        sqlx::Error::Database(_) => "database",
        sqlx::Error::Io(_) => "io",
        _ => "other",
    }
}

pub type AppResult<T> = Result<T, AppError>;
