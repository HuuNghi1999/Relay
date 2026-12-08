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
    RateLimited,
    SyncCursorInvalid,
    Storage,
    SendFailed,
    DraftSaveFailed,
    AttachmentTransfer,
    NotificationUnavailable,
    InvalidInput,
    Internal,
    Cancelled,
    ConnectInProgress,
    SignInNotConfigured,
    SignInTimeout,
    AccessDenied,
    MissingScope,
    WrongAccount,
}

/// Error type returned by Tauri commands.
#[derive(Debug)]
pub enum AppError {
    /// Local storage (SQLite) failure. The detail is for developers only.
    Storage(String),
    /// A command argument failed validation in Rust.
    InvalidInput(&'static str),
    /// Anything unexpected (e.g. a background task panicked).
    Internal(String),
    /// The account's consent expired or was revoked.
    AuthRequired,
    Network,
    /// Google answered with an error. Detail holds status/error code only.
    Google(String),
    /// Gmail is still refusing requests for being too frequent.
    RateLimited,
    /// Gmail answered that it did not take the message.
    SendRejected,
    /// The draft was sent or deleted somewhere else.
    DraftGone,
    Cancelled,
    ConnectInProgress,
    SignInNotConfigured,
    SignInTimeout,
    AccessDenied,
    MissingScope,
    WrongAccount,
}

impl AppError {
    pub fn code(&self) -> ErrorCode {
        match self {
            AppError::Storage(_) => ErrorCode::Storage,
            AppError::InvalidInput(_) => ErrorCode::InvalidInput,
            AppError::Internal(_) => ErrorCode::Internal,
            AppError::AuthRequired => ErrorCode::AuthRequired,
            AppError::Network => ErrorCode::NetworkUnavailable,
            AppError::Google(_) => ErrorCode::GmailApi,
            AppError::RateLimited => ErrorCode::RateLimited,
            AppError::SendRejected => ErrorCode::SendFailed,
            AppError::DraftGone => ErrorCode::DraftSaveFailed,
            AppError::Cancelled => ErrorCode::Cancelled,
            AppError::ConnectInProgress => ErrorCode::ConnectInProgress,
            AppError::SignInNotConfigured => ErrorCode::SignInNotConfigured,
            AppError::SignInTimeout => ErrorCode::SignInTimeout,
            AppError::AccessDenied => ErrorCode::AccessDenied,
            AppError::MissingScope => ErrorCode::MissingScope,
            AppError::WrongAccount => ErrorCode::WrongAccount,
        }
    }

    /// Fixed, user-presentable text. Contains no internal detail.
    pub fn safe_message(&self) -> &'static str {
        match self {
            AppError::Storage(_) => "Could not read or write local data.",
            AppError::InvalidInput(reason) => reason,
            AppError::Internal(_) => "Something went wrong.",
            AppError::AuthRequired => "Sign in again to resume this account.",
            AppError::Network => "Could not reach Google. Check your connection.",
            AppError::Google(_) => "Google returned an error. Try again.",
            AppError::RateLimited => "Gmail is limiting requests. Wait a moment, then try again.",
            AppError::SendRejected => {
                "Gmail did not accept this message. Check the recipients, then try again."
            }
            AppError::DraftGone => {
                "This draft is no longer in Gmail. Check Sent before sending again."
            }
            AppError::Cancelled => "Sign-in was cancelled.",
            AppError::ConnectInProgress => "Another sign-in is already in progress.",
            AppError::SignInNotConfigured => "Google sign-in is not configured in this build.",
            AppError::SignInTimeout => "Sign-in timed out. Try again.",
            AppError::AccessDenied => "Access was not granted at Google.",
            AppError::MissingScope => {
                "Relay needs the Gmail permission. Sign in again and leave it ticked."
            }
            AppError::WrongAccount => {
                "That is a different Google account. Sign in with the same one."
            }
        }
    }

    /// Developer-facing detail; keep it out of UI payloads.
    pub fn detail(&self) -> &str {
        match self {
            AppError::Storage(d) | AppError::Internal(d) | AppError::Google(d) => d,
            AppError::InvalidInput(r) => r,
            other => other.safe_message(),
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

impl From<crate::secrets::SecretError> for AppError {
    fn from(e: crate::secrets::SecretError) -> Self {
        AppError::Storage(e.to_string())
    }
}

impl From<crate::oauth::OAuthError> for AppError {
    fn from(e: crate::oauth::OAuthError) -> Self {
        use crate::oauth::OAuthError as O;
        match e {
            O::Denied => AppError::AccessDenied,
            O::Timeout => AppError::SignInTimeout,
            O::InvalidGrant => AppError::AuthRequired,
            O::MissingScope => AppError::MissingScope,
            O::Network => AppError::Network,
            O::Server { .. } | O::BadResponse => AppError::Google(e.to_string()),
            O::Local(detail) => AppError::Internal(detail),
        }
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
