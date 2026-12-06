//! Structured application error model (ARCHITECTURE.md §12).
//!
//! Internal errors carry detail for developers; only a stable `code` and a
//! fixed, safe `message` ever cross the Tauri boundary. Never put tokens,
//! message bodies, or recipient lists in either.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
// Full taxonomy from ARCHITECTURE.md §12; variants are used as features land.
#[allow(dead_code)]
pub enum ErrorCode {
    AuthRequired,
    NetworkUnavailable,
    GmailApi,
    SyncCursorInvalid,
    Storage,
    SendFailed,
    DraftSaveFailed,
    AttachmentTransfer,
    NotificationUnavailable,
    InvalidInput,
    Internal,
}

/// Error type returned by Tauri commands.
#[derive(Debug)]
#[allow(dead_code)] // InvalidInput is used once commands take free-form input.
pub enum AppError {
    /// Local storage (SQLite) failure. The detail is for developers only.
    Storage(String),
    /// A command argument failed validation in Rust.
    InvalidInput(&'static str),
    /// Anything unexpected (e.g. a background task panicked).
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> ErrorCode {
        match self {
            AppError::Storage(_) => ErrorCode::Storage,
            AppError::InvalidInput(_) => ErrorCode::InvalidInput,
            AppError::Internal(_) => ErrorCode::Internal,
        }
    }

    /// Fixed, user-presentable text. Contains no internal detail.
    pub fn safe_message(&self) -> &'static str {
        match self {
            AppError::Storage(_) => "Could not read or write local data.",
            AppError::InvalidInput(reason) => reason,
            AppError::Internal(_) => "Something went wrong.",
        }
    }

    /// Developer-facing detail; keep it out of UI payloads.
    pub fn detail(&self) -> &str {
        match self {
            AppError::Storage(d) | AppError::Internal(d) => d,
            AppError::InvalidInput(r) => r,
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code(), self.detail())
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Storage(e.to_string())
    }
}

/// The payload the frontend receives.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AppErrorPayload {
    pub code: ErrorCode,
    pub message: String,
}

impl From<&AppError> for AppErrorPayload {
    fn from(e: &AppError) -> Self {
        Self {
            code: e.code(),
            message: e.safe_message().to_string(),
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        AppErrorPayload::from(self).serialize(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialized_error_hides_internal_detail() {
        let err = AppError::Storage("UNIQUE constraint failed: secret@example.com".into());
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("\"code\":\"storage\""));
        assert!(!json.contains("secret@example.com"));
        assert!(!json.contains("UNIQUE"));
    }

    #[test]
    fn invalid_input_exposes_only_its_static_reason() {
        let json = serde_json::to_string(&AppError::InvalidInput("Unknown theme.")).unwrap();
        assert_eq!(
            json,
            r#"{"code":"invalid_input","message":"Unknown theme."}"#
        );
    }

    #[test]
    fn sqlite_errors_map_to_storage() {
        let e: AppError = rusqlite::Error::InvalidQuery.into();
        assert_eq!(e.code(), ErrorCode::Storage);
    }
}
