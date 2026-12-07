//! Service tests. Google is a local canned server; the "browser" is a task that
//! follows the authorization URL back to the loopback server.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;
use crate::oauth::client::OAuthConfig;
use crate::oauth::test_server::TestServer;
use crate::secrets::MemorySecretStore;

const SCOPED: &str = r#"{"access_token":"at-a","refresh_token":"rt-a","expires_in":3600,"scope":"openid https://www.googleapis.com/auth/gmail.modify"}"#;
const SCOPED_B: &str = r#"{"access_token":"at-b","refresh_token":"rt-b","expires_in":3600,"scope":"openid https://www.googleapis.com/auth/gmail.modify"}"#;
const UNSCOPED: &str =
    r#"{"access_token":"at","refresh_token":"rt","expires_in":3600,"scope":"openid"}"#;
const USER_A: &str = r#"{"sub":"sub-a","email":"a@example.test","name":"A"}"#;
const USER_B: &str = r#"{"sub":"sub-b","email":"b@example.test","name":"B"}"#;
const MAIL_A: &str = r#"{"emailAddress":"a@example.test"}"#;
const MAIL_B: &str = r#"{"emailAddress":"b@example.test"}"#;

fn connect_a() -> [(u16, &'static str); 3] {
    [(200, SCOPED), (200, USER_A), (200, MAIL_A)]
}

fn connect_b() -> [(u16, &'static str); 3] {
    [(200, SCOPED_B), (200, USER_B), (200, MAIL_B)]
}

struct Fixture {
    service: Arc<AccountService>,
    secrets: Arc<MemorySecretStore>,
    server: TestServer,
    db: Db,
}

async fn fixture(responses: Vec<(u16, &'static str)>) -> Fixture {
    let server = TestServer::start(responses).await;
    let mut config = OAuthConfig::google("cid".into(), None);
    config.token_url = format!("{}/token", server.base);
    config.revoke_url = format!("{}/revoke", server.base);
    config.userinfo_url = format!("{}/userinfo", server.base);
    config.gmail_profile_url = format!("{}/profile", server.base);
    let db = Db::open_in_memory().unwrap();
    let secrets = Arc::new(MemorySecretStore::default());
    let service = Arc::new(AccountService::new(
        db.clone(),
        secrets.clone(),
        Some(OAuthClient::new(config).unwrap()),
    ));
    Fixture {
        service,
        secrets,
        server,
        db,
    }
}

/// Plays the browser: calls the redirect URI with `query` plus the real state.
fn browser(query: &'static str) -> impl FnOnce(&url::Url) -> Result<(), AppError> {
    move |url| {
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let redirect = url::Url::parse(&params["redirect_uri"]).unwrap();
        let state = params["state"].clone();
        tokio::spawn(async move {
            let mut stream =
                tokio::net::TcpStream::connect(("127.0.0.1", redirect.port().unwrap()))
                    .await
                    .unwrap();
            let request = format!(
                "GET {}?state={state}&{query} HTTP/1.1\r\n\r\n",
                redirect.path()
            );
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut sink = Vec::new();
            let _ = stream.read_to_end(&mut sink).await;
        });
        Ok(())
    }
}

async fn connect(f: &Fixture) -> Result<Account, AppError> {
    f.service.connect(None, browser("code=c")).await
}

fn stored(f: &Fixture, account: &Account) -> Option<String> {
    f.secrets
        .get(&account.credential_ref)
        .unwrap()
        .map(|s| s.expose().to_owned())
}

#[tokio::test]
async fn connects_two_accounts_keeping_tokens_out_of_the_database() {
    let f = fixture([connect_a(), connect_b()].concat()).await;
    let a = connect(&f).await.unwrap();
    let b = connect(&f).await.unwrap();

    assert_eq!(stored(&f, &a).as_deref(), Some("rt-a"));
    assert_eq!(stored(&f, &b).as_deref(), Some("rt-b"));
    assert!(a.is_default_sender && !b.is_default_sender);
    assert!(a.include_in_all_inboxes && b.include_in_all_inboxes);

    let dump: String = f
        .db
        .run(|c| {
            Ok(c.query_row(
                "SELECT group_concat(google_sub || email || coalesce(display_name,'') || status || credential_ref) FROM accounts",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    for secret in ["rt-a", "rt-b", "at-a", "at-b"] {
        assert!(!dump.contains(secret), "{secret} found in database");
    }
    // The cached access token is reused without another request.
    assert_eq!(f.service.access_token(a.id).await.unwrap().expose(), "at-a");
    assert_eq!(f.server.requests().len(), 6);
}

#[tokio::test]
async fn signing_in_again_updates_the_account_instead_of_duplicating_it() {
    let f = fixture([connect_a(), connect_a()].concat()).await;
    let first = connect(&f).await.unwrap();
    let again = connect(&f).await.unwrap();
    assert_eq!(first.id, again.id);
    assert_eq!(f.service.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn reconnecting_with_a_different_google_account_changes_nothing() {
    let f = fixture([connect_a(), connect_b()].concat()).await;
    let a = connect(&f).await.unwrap();
    // The server now answers as B; the third response is never requested.
    let result = f.service.connect(Some(a.id), browser("code=c")).await;
    assert!(matches!(result, Err(AppError::WrongAccount)));
    assert_eq!(f.service.list().await.unwrap(), vec![a.clone()]);
    assert_eq!(stored(&f, &a).as_deref(), Some("rt-a"));
}

#[tokio::test]
async fn unticking_the_gmail_permission_is_rejected_and_stores_nothing() {
    let f = fixture(vec![(200, UNSCOPED)]).await;
    assert!(matches!(connect(&f).await, Err(AppError::MissingScope)));
    assert!(f.service.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn declining_at_google_is_reported_and_frees_the_flow() {
    let f = fixture(connect_a().to_vec()).await;
    let denied = f
        .service
        .connect(None, browser("error=access_denied"))
        .await;
    assert!(matches!(denied, Err(AppError::AccessDenied)));
    assert!(connect(&f).await.is_ok(), "a new attempt must be possible");
}

#[tokio::test]
async fn only_one_sign_in_runs_at_a_time_and_it_can_be_cancelled() {
    let f = fixture(connect_a().to_vec()).await;
    let service = f.service.clone();
    // A browser that never comes back.
    let waiting = tokio::spawn(async move { service.connect(None, |_| Ok(())).await });
    tokio::time::sleep(Duration::from_millis(50)).await;

    assert!(matches!(
        connect(&f).await,
        Err(AppError::ConnectInProgress)
    ));
    f.service.cancel_sign_in();
    assert!(matches!(waiting.await.unwrap(), Err(AppError::Cancelled)));
    assert!(connect(&f).await.is_ok());
}

#[tokio::test]
async fn revoked_consent_marks_only_that_account() {
    let mut responses = [connect_a(), connect_b()].concat();
    responses.push((400, r#"{"error":"invalid_grant"}"#));
    let f = fixture(responses).await;
    let a = connect(&f).await.unwrap();
    let b = connect(&f).await.unwrap();

    let result = f.service.token(a.id, true).await;
    assert!(matches!(result, Err(AppError::AuthRequired)));

    let accounts = f.service.list().await.unwrap();
    assert_eq!(accounts[0].status, AccountStatus::AuthRequired);
    assert_eq!(accounts[1].status, AccountStatus::Active);
    assert_eq!(f.service.access_token(b.id).await.unwrap().expose(), "at-b");
}

#[tokio::test]
async fn a_google_outage_does_not_mark_the_account_broken() {
    let mut responses = connect_a().to_vec();
    responses.push((503, "{}"));
    let f = fixture(responses).await;
    let a = connect(&f).await.unwrap();
    assert!(f.service.token(a.id, true).await.is_err());
    assert_eq!(
        f.service.list().await.unwrap()[0].status,
        AccountStatus::Active
    );
}

#[tokio::test]
async fn removing_an_account_revokes_it_and_leaves_the_other_intact() {
    let mut responses = [connect_a(), connect_b()].concat();
    responses.push((200, "{}"));
    let f = fixture(responses).await;
    let a = connect(&f).await.unwrap();
    let b = connect(&f).await.unwrap();

    let removal = f.service.remove(a.id).await.unwrap();
    assert!(removal.revoked_at_google);
    assert!(f.server.requests().last().unwrap().contains("token=rt-a"));
    assert_eq!(stored(&f, &a), None);
    assert_eq!(stored(&f, &b).as_deref(), Some("rt-b"));

    let left = f.service.list().await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, b.id);
    assert!(
        left[0].is_default_sender,
        "the default moves to the next account"
    );
    assert!(f.service.access_token(a.id).await.is_err());
}

#[tokio::test]
async fn a_failed_revocation_still_removes_local_data_and_says_so() {
    let mut responses = connect_a().to_vec();
    responses.push((500, "{}"));
    let f = fixture(responses).await;
    let a = connect(&f).await.unwrap();
    let removal = f.service.remove(a.id).await.unwrap();
    assert!(!removal.revoked_at_google);
    assert_eq!(stored(&f, &a), None);
    assert!(f.service.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn without_a_configured_client_sign_in_says_so() {
    let service = AccountService::new(
        Db::open_in_memory().unwrap(),
        Arc::new(MemorySecretStore::default()),
        None,
    );
    assert!(!service.sign_in_available());
    let result = service.connect(None, |_| Ok(())).await;
    assert!(matches!(result, Err(AppError::SignInNotConfigured)));
}
