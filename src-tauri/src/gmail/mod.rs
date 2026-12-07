//! Gmail REST API client (read side). Errors carry a status code only, never
//! response bodies, which may contain mail content.

pub mod model;

use std::time::Duration;

use reqwest::{StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::error::AppError;
use crate::secrets::Secret;
use model::{Label, LabelList, Thread, ThreadList};

const BASE_URL: &str = "https://gmail.googleapis.com/gmail/v1/users/me/";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadFormat {
    /// Headers needed for a list row only.
    Metadata,
    Full,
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
                    for header in ["From", "To", "Subject", "Date"] {
                        q.append_pair("metadataHeaders", header);
                    }
                }
            }
        }
        self.get(url, token).await
    }

    /// GET with bounded retry for rate limits and transient server errors.
    async fn get<T: DeserializeOwned>(&self, url: Url, token: &Secret) -> Result<T, AppError> {
        let mut attempt = 1;
        loop {
            let response = self
                .http
                .get(url.clone())
                .bearer_auth(token.expose())
                .send()
                .await
                .map_err(|_| AppError::Network)?;
            let status = response.status();
            if status.is_success() {
                // The parse error is dropped: it can quote mail content.
                return response
                    .json()
                    .await
                    .map_err(|_| AppError::Google("unexpected Gmail response".into()));
            }
            let transient = status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
            if transient && attempt < MAX_ATTEMPTS {
                // Exponential backoff with a little jitter.
                let jitter = u64::from(std::process::id() % 50) + u64::from(attempt) * 7;
                tokio::time::sleep(self.backoff * 2_u32.pow(attempt - 1)).await;
                tokio::time::sleep(Duration::from_millis(jitter)).await;
                attempt += 1;
                continue;
            }
            return Err(match status {
                StatusCode::UNAUTHORIZED => AppError::AuthRequired,
                _ => AppError::Google(format!("Gmail HTTP {}", status.as_u16())),
            });
        }
    }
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
    async fn retries_rate_limits_then_succeeds() {
        let server = TestServer::start(vec![(429, "{}"), (503, "{}"), (200, "{}")]).await;
        let labels = client(&server).labels(&Secret::new("t")).await.unwrap();
        assert!(labels.is_empty());
        assert_eq!(server.requests().len(), 3);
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
