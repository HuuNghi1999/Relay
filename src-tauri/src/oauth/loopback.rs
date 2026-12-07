//! One-shot loopback server that receives Google's redirect.
//!
//! Binds 127.0.0.1 only, accepts a single path, and acts only on requests that
//! carry the expected `state`. Anything else (a stray favicon request, another
//! local process guessing the port) is rejected without ending the flow.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use super::OAuthError;
use crate::secrets::Secret;

const CALLBACK_PATH: &str = "/oauth/callback";
const MAX_REQUEST_BYTES: usize = 8 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Loopback {
    listener: TcpListener,
    port: u16,
}

impl Loopback {
    pub async fn bind() -> Result<Self, OAuthError> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| OAuthError::Local(format!("bind: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| OAuthError::Local(format!("address: {e}")))?
            .port();
        Ok(Self { listener, port })
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}{CALLBACK_PATH}", self.port)
    }

    /// Waits for the authorization code. Dropping the future cancels the flow
    /// and closes the port.
    pub async fn wait_for_code(
        self,
        expected_state: &str,
        timeout: Duration,
    ) -> Result<Secret, OAuthError> {
        let (tx, mut rx) = mpsc::channel(1);
        let accept = async {
            loop {
                let (stream, _) = self
                    .listener
                    .accept()
                    .await
                    .map_err(|e| OAuthError::Local(format!("accept: {e}")))?;
                // Handled concurrently so an idle preconnect cannot block the
                // real redirect.
                let tx = tx.clone();
                let state = expected_state.to_owned();
                tokio::spawn(async move { handle(stream, &state, tx).await });
            }
        };
        tokio::select! {
            result = rx.recv() => result.unwrap_or(Err(OAuthError::Local("callback channel closed".into()))),
            result = accept => result,
            () = tokio::time::sleep(timeout) => Err(OAuthError::Timeout),
        }
    }
}

type Outcome = Result<Secret, OAuthError>;

async fn handle(mut stream: TcpStream, expected_state: &str, tx: mpsc::Sender<Outcome>) {
    let Some(target) = read_get_target(&mut stream).await else {
        return;
    };
    let (status, body, outcome) = classify(&target, expected_state);
    respond(&mut stream, status, body).await;
    if let Some(outcome) = outcome {
        // A full channel means another request already decided the flow.
        let _ = tx.try_send(outcome);
    }
}

fn classify(target: &str, expected_state: &str) -> (&'static str, &'static str, Option<Outcome>) {
    let Ok(url) = url::Url::parse(&format!("http://127.0.0.1{target}")) else {
        return ("400 Bad Request", "Invalid request.", None);
    };
    if url.path() != CALLBACK_PATH {
        return ("404 Not Found", "Not found.", None);
    }
    let param = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    if param("state").as_deref() != Some(expected_state) {
        return ("400 Bad Request", "This sign-in link is not valid.", None);
    }
    if param("error").is_some() {
        return (
            "200 OK",
            "Sign-in was not completed. You can close this window and return to Relay.",
            Some(Err(OAuthError::Denied)),
        );
    }
    match param("code") {
        Some(code) if !code.is_empty() => (
            "200 OK",
            "You can close this window and return to Relay.",
            Some(Ok(Secret::new(code))),
        ),
        _ => ("400 Bad Request", "Missing code.", None),
    }
}

/// Reads just enough of the request to get the target of a GET.
async fn read_get_target(stream: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let read = async {
        let mut chunk = [0_u8; 1024];
        while !buf.windows(2).any(|w| w == b"\r\n") && buf.len() < MAX_REQUEST_BYTES {
            let n = stream.read(&mut chunk).await.ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        Some(())
    };
    tokio::time::timeout(READ_TIMEOUT, read).await.ok()??;
    let text = String::from_utf8_lossy(&buf);
    let mut parts = text.lines().next()?.split_whitespace();
    (parts.next()? == "GET").then(|| parts.next().map(str::to_owned))?
}

async fn respond(stream: &mut TcpStream, status: &str, message: &str) {
    let body =
        format!("<!doctype html><meta charset=\"utf-8\"><title>Relay</title><p>{message}</p>");
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    // Best effort: the code has already been received if the browser left early.
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn get(uri: &str) -> String {
        let url = url::Url::parse(uri).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", url.port().unwrap()))
            .await
            .unwrap();
        let target = match url.query() {
            Some(q) => format!("{}?{q}", url.path()),
            None => url.path().to_string(),
        };
        s.write_all(format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    async fn start(state: &'static str) -> (String, tokio::task::JoinHandle<Outcome>) {
        let server = Loopback::bind().await.unwrap();
        let uri = server.redirect_uri();
        let task =
            tokio::spawn(async move { server.wait_for_code(state, Duration::from_secs(10)).await });
        (uri, task)
    }

    #[tokio::test]
    async fn returns_the_code_for_a_matching_state() {
        let (uri, task) = start("good").await;
        assert!(uri.starts_with("http://127.0.0.1:"));
        let page = get(&format!("{uri}?state=good&code=abc123")).await;
        assert!(page.starts_with("HTTP/1.1 200"));
        assert!(!page.contains("abc123"), "the page must not echo the code");
        assert_eq!(task.await.unwrap().unwrap().expose(), "abc123");
    }

    #[tokio::test]
    async fn wrong_state_and_other_paths_are_rejected_without_ending_the_flow() {
        let (uri, task) = start("good").await;
        let bad = get(&format!("{uri}?state=evil&code=stolen")).await;
        assert!(bad.starts_with("HTTP/1.1 400"));
        let other = get(&uri.replace(CALLBACK_PATH, "/favicon.ico")).await;
        assert!(other.starts_with("HTTP/1.1 404"));

        get(&format!("{uri}?state=good&code=real")).await;
        assert_eq!(task.await.unwrap().unwrap().expose(), "real");
    }

    #[tokio::test]
    async fn an_idle_connection_does_not_block_the_redirect() {
        let (uri, task) = start("good").await;
        let port = url::Url::parse(&uri).unwrap().port().unwrap();
        let _idle = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        get(&format!("{uri}?state=good&code=c")).await;
        assert_eq!(task.await.unwrap().unwrap().expose(), "c");
    }

    #[tokio::test]
    async fn user_denial_is_reported() {
        let (uri, task) = start("good").await;
        get(&format!("{uri}?state=good&error=access_denied")).await;
        assert_eq!(task.await.unwrap().unwrap_err(), OAuthError::Denied);
    }

    #[tokio::test]
    async fn times_out_without_a_callback() {
        let server = Loopback::bind().await.unwrap();
        let result = server.wait_for_code("s", Duration::from_millis(50)).await;
        assert_eq!(result.unwrap_err(), OAuthError::Timeout);
    }
}
