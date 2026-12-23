//! Gmail REST API client. Errors carry a status code only, never
//! response bodies, which may contain mail content.

pub mod model;

use std::time::Duration;

use reqwest::header::CONTENT_LENGTH;
use reqwest::{Method, StatusCode, Url};
use serde::de::{DeserializeOwned, IgnoredAny};

use crate::error::AppError;
use crate::secrets::Secret;
use model::{
    AttachmentData, Draft, DraftList, DraftRef, HistoryPage, Label, LabelList, MessageList,
    Profile, Thread, ThreadList,
};

const BASE_URL: &str = "https://gmail.googleapis.com/gmail/v1/users/me/";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ATTEMPTS: u32 = 3;
/// Gmail's per-user allowance is counted per minute, so a rate limit gets more
/// attempts and longer waits (2, 4 and 8 seconds) than a server error.
const MAX_LIMITED_ATTEMPTS: u32 = 4;
const LIMITED_BACKOFF_FACTOR: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadFormat {
    /// Headers needed for a list row only.
    Metadata,
    Full,
}

/// What a label change applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Thread,
    Message,
}

/// Why a message was not confirmed as sent.
#[derive(Debug)]
pub enum SendFailure {
    /// Gmail certainly does not have it.
    NotSent(AppError),
    /// The request went out and no clear answer came back.
    Unknown,
}

#[derive(Debug, Default, Clone)]
pub struct ListQuery {
    pub label_id: Option<String>,
    pub search: Option<String>,
    pub include_spam_trash: bool,
    pub page_token: Option<String>,
    pub max_results: u32,
}

#[derive(Clone)]
pub struct GmailClient {
    http: reqwest::Client,
    base: Url,
    backoff: Duration,
}

impl GmailClient {
    pub fn new() -> Result<Self, AppError> {
        Self::with_base(BASE_URL, Duration::from_millis(500))
    }

    pub fn with_base(base: &str, backoff: Duration) -> Result<Self, AppError> {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .https_only(!cfg!(test))
            .build()
            .map_err(|e| AppError::Internal(format!("http client: {e}")))?;
        let base = Url::parse(base).map_err(|e| AppError::Internal(format!("base url: {e}")))?;
        Ok(Self {
            http,
            base,
            backoff,
        })
    }

    /// Builds `base/segments...`, percent-encoding each segment so an id can
    /// never change the path.
    fn url(&self, segments: &[&str]) -> Result<Url, AppError> {
        if segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == "..")
        {
            return Err(AppError::InvalidInput("Invalid mail identifier."));
        }
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| AppError::Internal("base url cannot have segments".into()))?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    /// Where the mailbox's change history stands now.
    pub async fn profile(&self, token: &Secret) -> Result<Profile, AppError> {
        self.get(self.url(&["profile"])?, token).await
    }

    /// What changed since `start`. `None` means Gmail no longer has history
    /// that old (it keeps about a week), so the caller must start over.
    pub async fn history(
        &self,
        token: &Secret,
        start: &str,
        page_token: Option<&str>,
    ) -> Result<Option<HistoryPage>, AppError> {
        let mut url = self.url(&["history"])?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("startHistoryId", start);
            q.append_pair("maxResults", "100");
            for kind in [
                "messageAdded",
                "messageDeleted",
                "labelAdded",
                "labelRemoved",
            ] {
                q.append_pair("historyTypes", kind);
            }
            if let Some(page) = page_token {
                q.append_pair("pageToken", page);
            }
        }
        match self.get(url, token).await {
            Ok(page) => Ok(Some(page)),
            Err(AppError::Google(detail)) if detail.contains("HTTP 404") => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub async fn labels(&self, token: &Secret) -> Result<Vec<Label>, AppError> {
        let list: LabelList = self.get(self.url(&["labels"])?, token).await?;
        Ok(list.labels)
    }

    /// A single label includes unread counts; the list does not.
    pub async fn label(&self, token: &Secret, id: &str) -> Result<Label, AppError> {
        self.get(self.url(&["labels", id])?, token).await
    }

    pub async fn list_threads(
        &self,
        token: &Secret,
        query: &ListQuery,
    ) -> Result<ThreadList, AppError> {
        let mut url = self.url(&["threads"])?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("maxResults", &query.max_results.to_string());
            if let Some(label) = &query.label_id {
                q.append_pair("labelIds", label);
            }
            if let Some(search) = &query.search {
                q.append_pair("q", search);
            }
            if query.include_spam_trash {
                q.append_pair("includeSpamTrash", "true");
            }
            if let Some(page) = &query.page_token {
                q.append_pair("pageToken", page);
            }
        }
        self.get(url, token).await
    }

    pub async fn thread(
        &self,
        token: &Secret,
        id: &str,
        format: ThreadFormat,
    ) -> Result<Thread, AppError> {
        let mut url = self.url(&["threads", id])?;
        {
            let mut q = url.query_pairs_mut();
            match format {
                ThreadFormat::Full => {
                    q.append_pair("format", "full");
                }
                ThreadFormat::Metadata => {
                    q.append_pair("format", "metadata");
                    for header in ["From", "To", "Cc", "Bcc", "Subject", "Date"] {
                        q.append_pair("metadataHeaders", header);
                    }
                }
            }
        }
        self.get(url, token).await
    }

    pub async fn modify_labels(
        &self,
        token: &Secret,
        target: Target,
        id: &str,
        add: &[&str],
        remove: &[&str],
    ) -> Result<(), AppError> {
        let kind = match target {
            Target::Thread => "threads",
            Target::Message => "messages",
        };
        let url = self.url(&[kind, id, "modify"])?;
        let body = serde_json::json!({ "addLabelIds": add, "removeLabelIds": remove });
        self.send::<IgnoredAny>(url, token, Some(Some(&body)))
            .await?;
        Ok(())
    }

    /// Moves a conversation to Trash, or back out of it.
    pub async fn set_trashed(
        &self,
        token: &Secret,
        id: &str,
        trashed: bool,
    ) -> Result<(), AppError> {
        let action = if trashed { "trash" } else { "untrash" };
        let url = self.url(&["threads", id, action])?;
        self.send::<IgnoredAny>(url, token, Some(None)).await?;
        Ok(())
    }

    /// Sends a message, **once**. Like the draft writes below it is never
    /// retried here: repeating it could deliver the mail twice.
    pub async fn send_message(
        &self,
        token: &Secret,
        raw: &str,
        thread_id: Option<&str>,
    ) -> Result<(), SendFailure> {
        let url = self
            .url(&["messages", "send"])
            .map_err(SendFailure::NotSent)?;
        let body = raw_message(raw, thread_id);
        self.submit(Method::POST, url, token, &body)
            .await
            // Without a draft, "not found" is an ordinary refusal.
            .map_err(|failure| match failure {
                SendFailure::NotSent(AppError::DraftGone) => {
                    SendFailure::NotSent(AppError::SendRejected)
                }
                other => other,
            })?;
        Ok(())
    }

    /// Creates a draft and returns its id.
    pub async fn create_draft(
        &self,
        token: &Secret,
        raw: &str,
        thread_id: Option<&str>,
    ) -> Result<String, SendFailure> {
        let url = self.url(&["drafts"]).map_err(SendFailure::NotSent)?;
        let body = serde_json::json!({ "message": raw_message(raw, thread_id) });
        let response = self.submit(Method::POST, url, token, &body).await?;
        serde_json::from_slice::<DraftRef>(&response)
            .ok()
            .map(|d| d.id)
            .filter(|id| !id.is_empty())
            .ok_or(SendFailure::Unknown)
    }

    pub async fn update_draft(
        &self,
        token: &Secret,
        id: &str,
        raw: &str,
        thread_id: Option<&str>,
    ) -> Result<(), SendFailure> {
        let url = self.url(&["drafts", id]).map_err(SendFailure::NotSent)?;
        let body = serde_json::json!({ "message": raw_message(raw, thread_id) });
        self.submit(Method::PUT, url, token, &body).await?;
        Ok(())
    }

    /// Sends a draft with its latest content; Gmail removes the draft.
    pub async fn send_draft(
        &self,
        token: &Secret,
        id: &str,
        raw: &str,
        thread_id: Option<&str>,
    ) -> Result<(), SendFailure> {
        let url = self
            .url(&["drafts", "send"])
            .map_err(SendFailure::NotSent)?;
        let body = serde_json::json!({ "id": id, "message": raw_message(raw, thread_id) });
        self.submit(Method::POST, url, token, &body).await?;
        Ok(())
    }

    /// Deletes a draft for good. One already gone counts as deleted.
    pub async fn delete_draft(&self, token: &Secret, id: &str) -> Result<(), AppError> {
        let url = self.url(&["drafts", id])?;
        let response = self
            .http
            .delete(url)
            .bearer_auth(token.expose())
            .send()
            .await
            .map_err(|_| AppError::Network)?;
        match response.status() {
            s if s.is_success() || s == StatusCode::NOT_FOUND => Ok(()),
            StatusCode::UNAUTHORIZED => Err(AppError::AuthRequired),
            StatusCode::TOO_MANY_REQUESTS => Err(AppError::RateLimited),
            s => Err(AppError::Google(format!("Gmail HTTP {}", s.as_u16()))),
        }
    }

    pub async fn list_drafts(
        &self,
        token: &Secret,
        search: Option<&str>,
        page_token: Option<&str>,
    ) -> Result<DraftList, AppError> {
        let mut url = self.url(&["drafts"])?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("maxResults", "500");
            if let Some(search) = search {
                query.append_pair("q", search);
            }
            if let Some(page) = page_token {
                query.append_pair("pageToken", page);
            }
        }
        self.get(url, token).await
    }

    pub async fn draft(&self, token: &Secret, id: &str) -> Result<Draft, AppError> {
        let mut url = self.url(&["drafts", id])?;
        url.query_pairs_mut().append_pair("format", "full");
        self.get(url, token).await
    }

    /// The content of an attachment, as URL-safe base64.
    pub async fn attachment(
        &self,
        token: &Secret,
        message_id: &str,
        attachment_id: &str,
    ) -> Result<String, AppError> {
        let url = self.url(&["messages", message_id, "attachments", attachment_id])?;
        let found: AttachmentData = self.get(url, token).await?;
        Ok(found.data)
    }

    /// Whether any message matches a Gmail search.
    pub async fn has_message(&self, token: &Secret, search: &str) -> Result<bool, AppError> {
        let mut url = self.url(&["messages"])?;
        url.query_pairs_mut()
            .append_pair("q", search)
            .append_pair("maxResults", "1");
        let found: MessageList = self.get(url, token).await?;
        Ok(!found.messages.is_empty())
    }

    /// One attempt at a write that must not be repeated blindly.
    async fn submit(
        &self,
        method: Method,
        url: Url,
        token: &Secret,
        body: &serde_json::Value,
    ) -> Result<Vec<u8>, SendFailure> {
        let response = self
            .http
            .request(method, url)
            .bearer_auth(token.expose())
            .json(body)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    // No connection, so nothing was delivered to Google.
                    SendFailure::NotSent(AppError::Network)
                } else {
                    SendFailure::Unknown
                }
            })?;
        let status = response.status();
        if status.is_success() {
            return match response.bytes().await {
                Ok(bytes) => Ok(bytes.to_vec()),
                // Accepted; only the answer was cut off.
                Err(_) => Ok(Vec::new()),
            };
        }
        let reason = error_reason(&response.bytes().await.unwrap_or_default());
        #[cfg(debug_assertions)]
        eprintln!("gmail send failed: HTTP {} {reason}", status.as_u16());
        let limited = status == StatusCode::TOO_MANY_REQUESTS
            || matches!(
                reason.as_str(),
                "rateLimitExceeded" | "userRateLimitExceeded"
            );
        Err(match status {
            StatusCode::UNAUTHORIZED => SendFailure::NotSent(AppError::AuthRequired),
            StatusCode::NOT_FOUND => SendFailure::NotSent(AppError::DraftGone),
            _ if limited => SendFailure::NotSent(AppError::RateLimited),
            s if s.is_client_error() => SendFailure::NotSent(AppError::SendRejected),
            _ => SendFailure::Unknown,
        })
    }

    async fn get<T: DeserializeOwned>(&self, url: Url, token: &Secret) -> Result<T, AppError> {
        self.send(url, token, None).await
    }

    /// One request with bounded retry for rate limits and transient server
    /// errors. `post` is `None` for GET, and otherwise the optional JSON body.
    /// Every change Relay makes is safe to repeat.
    async fn send<T: DeserializeOwned>(
        &self,
        url: Url,
        token: &Secret,
        post: Option<Option<&serde_json::Value>>,
    ) -> Result<T, AppError> {
        let mut attempt = 1;
        loop {
            let request = match post {
                None => self.http.get(url.clone()),
                Some(Some(body)) => self.http.post(url.clone()).json(body),
                // Google rejects a POST that does not say how long it is.
                Some(None) => self.http.post(url.clone()).header(CONTENT_LENGTH, 0),
            };
            let response = request
                .bearer_auth(token.expose())
                .send()
                .await
                .map_err(|e| {
                    // The kind only: the error itself can include the request URL.
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "gmail request not sent: timeout={} connect={}",
                        e.is_timeout(),
                        e.is_connect()
                    );
                    let _ = e;
                    AppError::Network
                })?;
            let status = response.status();
            if status.is_success() {
                let body = response.bytes().await.map_err(|e| {
                    #[cfg(debug_assertions)]
                    eprintln!("gmail response cut off: timeout={}", e.is_timeout());
                    let _ = e;
                    AppError::Network
                })?;
                return serde_json::from_slice(&body).map_err(|e| {
                    // The message is dropped: it can quote mail content.
                    #[cfg(debug_assertions)]
                    eprintln!(
                        "gmail response not understood: {:?} at column {}",
                        e.classify(),
                        e.column()
                    );
                    let _ = e;
                    AppError::Google("unexpected Gmail response".into())
                });
            }
            // Only the reason code is kept; the rest of the body is dropped.
            let reason = error_reason(&response.bytes().await.unwrap_or_default());
            // Gmail reports rate limits as 429, or as 403 with a reason.
            let limited = status == StatusCode::TOO_MANY_REQUESTS
                || (status == StatusCode::FORBIDDEN
                    && matches!(
                        reason.as_str(),
                        "rateLimitExceeded" | "userRateLimitExceeded"
                    ));
            let (attempts, wait) = if limited {
                (MAX_LIMITED_ATTEMPTS, self.backoff * LIMITED_BACKOFF_FACTOR)
            } else {
                (MAX_ATTEMPTS, self.backoff)
            };
            if (limited || status.is_server_error()) && attempt < attempts {
                // Exponential backoff with a little jitter.
                let jitter = u64::from(std::process::id() % 50) + u64::from(attempt) * 7;
                tokio::time::sleep(wait * 2_u32.pow(attempt - 1)).await;
                tokio::time::sleep(Duration::from_millis(jitter)).await;
                attempt += 1;
                continue;
            }
            // Development builds only: a status and a reason code, no mail data.
            #[cfg(debug_assertions)]
            eprintln!("gmail request failed: HTTP {} {reason}", status.as_u16());
            return Err(match status {
                StatusCode::UNAUTHORIZED => AppError::AuthRequired,
                _ if limited => AppError::RateLimited,
                _ => AppError::Google(format!("Gmail HTTP {} {reason}", status.as_u16())),
            });
        }
    }
}

fn raw_message(raw: &str, thread_id: Option<&str>) -> serde_json::Value {
    let mut message = serde_json::json!({ "raw": raw });
    if let Some(thread) = thread_id {
        message["threadId"] = thread.into();
    }
    message
}

/// The short machine code in a Google error body, such as "rateLimitExceeded".
/// Anything that does not look like a code is ignored, so text that might quote
/// mail can never be returned.
fn error_reason(body: &[u8]) -> String {
    let value: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let error = &value["error"];
    error["errors"][0]["reason"]
        .as_str()
        .or_else(|| error["status"].as_str())
        .filter(|r| r.len() <= 40 && r.chars().all(|c| c.is_ascii_alphabetic() || c == '_'))
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::test_server::TestServer;

    fn client(server: &TestServer) -> GmailClient {
        GmailClient::with_base(&format!("{}/gmail/", server.base), Duration::from_millis(1))
            .unwrap()
    }

    #[tokio::test]
    async fn lists_threads_with_the_requested_filters() {
        let server = TestServer::start(vec![(
            200,
            r#"{"threads":[{"id":"t1"}],"nextPageToken":"n"}"#,
        )])
        .await;
        let query = ListQuery {
            label_id: Some("INBOX".into()),
            include_spam_trash: true,
            max_results: 25,
            ..ListQuery::default()
        };
        let list = client(&server)
            .list_threads(&Secret::new("tok"), &query)
            .await
            .unwrap();
        assert_eq!(list.threads[0].id, "t1");
        assert_eq!(list.next_page_token.as_deref(), Some("n"));
        let request = &server.requests()[0];
        assert!(request.starts_with("GET /gmail/threads?"));
        assert!(request.contains("labelIds=INBOX"));
        assert!(request.contains("includeSpamTrash=true"));
    }

    #[tokio::test]
    async fn changes_labels_and_trash_with_post_requests() {
        let server = TestServer::start(vec![(200, "{}"), (200, "{}"), (200, "{}")]).await;
        let gmail = client(&server);
        let token = Secret::new("t");
        gmail
            .modify_labels(&token, Target::Thread, "t1", &["INBOX"], &["SPAM"])
            .await
            .unwrap();
        gmail
            .modify_labels(&token, Target::Message, "m1", &["STARRED"], &[])
            .await
            .unwrap();
        gmail.set_trashed(&token, "t1", true).await.unwrap();
        let requests = server.requests();
        assert!(requests[0].starts_with("POST /gmail/threads/t1/modify "));
        assert!(requests[0].contains(r#""addLabelIds":["INBOX"]"#));
        assert!(requests[0].contains(r#""removeLabelIds":["SPAM"]"#));
        assert!(requests[1].starts_with("POST /gmail/messages/m1/modify "));
        assert!(requests[2].starts_with("POST /gmail/threads/t1/trash "));
        assert!(
            requests[2]
                .to_ascii_lowercase()
                .contains("content-length: 0")
        );
    }

    #[tokio::test]
    async fn retries_rate_limits_then_succeeds() {
        let server = TestServer::start(vec![(429, "{}"), (503, "{}"), (200, "{}")]).await;
        let labels = client(&server).labels(&Secret::new("t")).await.unwrap();
        assert!(labels.is_empty());
        assert_eq!(server.requests().len(), 3);
    }

    #[tokio::test]
    async fn a_403_rate_limit_is_retried_and_then_named() {
        let limit = r#"{"error":{"errors":[{"reason":"userRateLimitExceeded"}]}}"#;
        let server = TestServer::start(vec![(403, limit), (200, "{}")]).await;
        assert!(client(&server).labels(&Secret::new("t")).await.is_ok());
        assert_eq!(server.requests().len(), 2);

        let server = TestServer::start(vec![(403, limit); 4]).await;
        let error = client(&server).labels(&Secret::new("t")).await.unwrap_err();
        assert!(matches!(error, AppError::RateLimited));
    }

    #[tokio::test]
    async fn another_403_is_not_retried() {
        let body = r#"{"error":{"errors":[{"reason":"insufficientPermissions"}]}}"#;
        let server = TestServer::start(vec![(403, body)]).await;
        let error = client(&server).labels(&Secret::new("t")).await.unwrap_err();
        assert!(error.to_string().contains("insufficientPermissions"));
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn only_a_short_code_is_taken_from_an_error_body() {
        let text = br#"{"error":{"errors":[{"reason":"private subject line"}]}}"#;
        assert_eq!(error_reason(text), "");
        assert_eq!(error_reason(b"not json"), "");
        assert_eq!(
            error_reason(br#"{"error":{"status":"PERMISSION_DENIED"}}"#),
            "PERMISSION_DENIED"
        );
    }

    #[tokio::test]
    async fn gives_up_after_the_retry_budget_and_hides_the_body() {
        let body = r#"{"error":{"message":"private subject line"}}"#;
        let server = TestServer::start(vec![(500, body), (500, body), (500, body)]).await;
        let error = client(&server).labels(&Secret::new("t")).await.unwrap_err();
        assert_eq!(server.requests().len(), 3);
        assert!(!error.to_string().contains("private"));
    }

    #[tokio::test]
    async fn an_expired_token_is_auth_required_without_retry() {
        let server = TestServer::start(vec![(401, "{}")]).await;
        let error = client(&server).labels(&Secret::new("t")).await.unwrap_err();
        assert!(matches!(error, AppError::AuthRequired));
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn identifiers_cannot_escape_the_path() {
        let c = GmailClient::new().unwrap();
        let url = c.url(&["threads", "a/../../b?x=1"]).unwrap();
        assert!(url.path().starts_with("/gmail/v1/users/me/threads/a%2F"));
        assert_eq!(url.query(), None);
        assert!(c.url(&["threads", ".."]).is_err());
        assert!(c.url(&["threads", ""]).is_err());
    }
}

#[cfg(test)]
mod send_tests {
    use super::*;
    use crate::oauth::test_server::TestServer;

    #[tokio::test]
    async fn sending_is_attempted_once_and_failures_say_whether_it_may_have_gone() {
        for (status, body, certainly_not_sent) in [
            (400, "{}", true),
            (429, "{}", true),
            (
                403,
                r#"{"error":{"errors":[{"reason":"rateLimitExceeded"}]}}"#,
                true,
            ),
            (500, "{}", false),
            (503, "{}", false),
        ] {
            let server = TestServer::start(vec![(status, body)]).await;
            let gmail = GmailClient::with_base(
                &format!("{}/gmail/", server.base),
                Duration::from_millis(1),
            )
            .unwrap();
            let failure = gmail
                .send_message(&Secret::new("t"), "cmF3", None)
                .await
                .unwrap_err();
            assert_eq!(
                matches!(failure, SendFailure::NotSent(_)),
                certainly_not_sent,
                "{status}"
            );
            assert_eq!(server.requests().len(), 1, "{status}");
        }
    }
}
