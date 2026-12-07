//! HTTP side of the flow: authorization URL, code exchange, refresh, revoke,
//! and identity lookup.

use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::OAuthError;
use crate::secrets::Secret;

pub const GMAIL_SCOPE: &str = "https://www.googleapis.com/auth/gmail.modify";

/// Exactly the scopes listed in docs/SCOPES.md.
pub const SCOPES: [&str; 4] = [
    "openid",
    "https://www.googleapis.com/auth/userinfo.email",
    "https://www.googleapis.com/auth/userinfo.profile",
    GMAIL_SCOPE,
];

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct OAuthConfig {
    pub client_id: String,
    /// Non-confidential for desktop clients (see OPEN_QUESTIONS.md §11).
    pub client_secret: Option<Secret>,
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: String,
    pub userinfo_url: String,
    pub gmail_profile_url: String,
}

impl OAuthConfig {
    pub fn google(client_id: String, client_secret: Option<Secret>) -> Self {
        Self {
            client_id,
            client_secret,
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            revoke_url: "https://oauth2.googleapis.com/revoke".into(),
            userinfo_url: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            gmail_profile_url: "https://gmail.googleapis.com/gmail/v1/users/me/profile".into(),
        }
    }

    /// Credentials injected at build time. `None` means sign-in is not configured.
    pub fn from_build_env() -> Option<Self> {
        let id = option_env!("RELAY_GOOGLE_CLIENT_ID").filter(|v| !v.is_empty())?;
        let secret = option_env!("RELAY_GOOGLE_CLIENT_SECRET").filter(|v| !v.is_empty());
        Some(Self::google(id.into(), secret.map(Secret::new)))
    }

    /// URL to open in the system browser.
    pub fn authorization_url(
        &self,
        redirect_uri: &str,
        state: &str,
        code_challenge: &str,
        login_hint: Option<&str>,
    ) -> Result<url::Url, OAuthError> {
        let mut url = url::Url::parse(&self.auth_url)
            .map_err(|e| OAuthError::Local(format!("auth url: {e}")))?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("client_id", &self.client_id)
                .append_pair("redirect_uri", redirect_uri)
                .append_pair("response_type", "code")
                .append_pair("scope", &SCOPES.join(" "))
                .append_pair("state", state)
                .append_pair("code_challenge", code_challenge)
                .append_pair("code_challenge_method", "S256")
                // offline + consent: always receive a refresh token.
                .append_pair("access_type", "offline")
                .append_pair("prompt", "consent select_account");
            if let Some(hint) = login_hint {
                q.append_pair("login_hint", hint);
            }
        }
        Ok(url)
    }
}

#[derive(Debug)]
pub struct TokenSet {
    pub access_token: Secret,
    /// Present on first consent; on refresh only if Google rotates it.
    pub refresh_token: Option<Secret>,
    pub expires_in: Duration,
    pub scope: Option<String>,
}

impl TokenSet {
    /// Google's consent screen lets users untick individual scopes.
    pub fn grants(&self, scope: &str) -> bool {
        self.scope
            .as_deref()
            .is_some_and(|s| s.split_whitespace().any(|g| g == scope))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Identity {
    pub sub: String,
    pub email: String,
    pub name: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
    scope: Option<String>,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct GmailProfile {
    #[serde(rename = "emailAddress")]
    email_address: String,
}

#[derive(Clone)]
pub struct OAuthClient {
    http: reqwest::Client,
    pub config: OAuthConfig,
}

impl OAuthClient {
    pub fn new(config: OAuthConfig) -> Result<Self, OAuthError> {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            // Never replay credentials to a redirect target.
            .redirect(reqwest::redirect::Policy::none())
            // Plain http is only ever used against the local test server.
            .https_only(!cfg!(test))
            .build()
            .map_err(|e| OAuthError::Local(format!("http client: {e}")))?;
        Ok(Self { http, config })
    }

    pub async fn exchange_code(
        &self,
        code: &Secret,
        verifier: &Secret,
        redirect_uri: &str,
    ) -> Result<TokenSet, OAuthError> {
        self.token_request(&[
            ("grant_type", "authorization_code"),
            ("code", code.expose()),
            ("code_verifier", verifier.expose()),
            ("redirect_uri", redirect_uri),
        ])
        .await
    }

    pub async fn refresh(&self, refresh_token: &Secret) -> Result<TokenSet, OAuthError> {
        self.token_request(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.expose()),
        ])
        .await
    }

    async fn token_request(&self, fields: &[(&str, &str)]) -> Result<TokenSet, OAuthError> {
        let mut form: Vec<(&str, &str)> = fields.to_vec();
        form.push(("client_id", &self.config.client_id));
        if let Some(secret) = &self.config.client_secret {
            form.push(("client_secret", secret.expose()));
        }
        let response = self
            .http
            .post(&self.config.token_url)
            .form(&form)
            .send()
            .await
            .map_err(|_| OAuthError::Network)?;
        let body: TokenResponse = decode(response).await?;
        Ok(TokenSet {
            access_token: Secret::new(body.access_token),
            refresh_token: body.refresh_token.map(Secret::new),
            expires_in: Duration::from_secs(body.expires_in),
            scope: body.scope,
        })
    }

    /// Revokes a token at Google. Revoking a refresh token ends the grant.
    pub async fn revoke(&self, token: &Secret) -> Result<(), OAuthError> {
        let response = self
            .http
            .post(&self.config.revoke_url)
            .form(&[("token", token.expose())])
            .send()
            .await
            .map_err(|_| OAuthError::Network)?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(server_error(response).await)
        }
    }

    pub async fn identity(&self, access_token: &Secret) -> Result<Identity, OAuthError> {
        let identity: Identity = self.get(&self.config.userinfo_url, access_token).await?;
        if identity.sub.is_empty() || identity.email.is_empty() {
            return Err(OAuthError::BadResponse);
        }
        Ok(identity)
    }

    /// Confirms the token really gives Gmail access; returns the mailbox address.
    pub async fn gmail_address(&self, access_token: &Secret) -> Result<String, OAuthError> {
        let profile: GmailProfile = self
            .get(&self.config.gmail_profile_url, access_token)
            .await?;
        Ok(profile.email_address)
    }

    async fn get<T: DeserializeOwned>(&self, url: &str, token: &Secret) -> Result<T, OAuthError> {
        let response = self
            .http
            .get(url)
            .bearer_auth(token.expose())
            .send()
            .await
            .map_err(|_| OAuthError::Network)?;
        decode(response).await
    }
}

async fn decode<T: DeserializeOwned>(response: reqwest::Response) -> Result<T, OAuthError> {
    if !response.status().is_success() {
        return Err(server_error(response).await);
    }
    // The serde error is dropped on purpose: it can quote the body.
    response
        .json::<T>()
        .await
        .map_err(|_| OAuthError::BadResponse)
}

/// Keeps only the status and the short error code from a failure response.
async fn server_error(response: reqwest::Response) -> OAuthError {
    let status = response.status().as_u16();
    let code = response
        .json::<ErrorResponse>()
        .await
        .ok()
        .and_then(|b| b.error)
        .and_then(|v| v.as_str().map(str::to_owned));
    if code.as_deref() == Some("invalid_grant") {
        OAuthError::InvalidGrant
    } else {
        OAuthError::Server { status, code }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::test_server::TestServer;

    fn client(base: &str) -> OAuthClient {
        let mut config = OAuthConfig::google("client-id".into(), Some(Secret::new("client-s")));
        config.token_url = format!("{base}/token");
        config.revoke_url = format!("{base}/revoke");
        config.userinfo_url = format!("{base}/userinfo");
        config.gmail_profile_url = format!("{base}/profile");
        OAuthClient::new(config).unwrap()
    }

    #[test]
    fn authorization_url_carries_pkce_state_and_only_the_documented_scopes() {
        let url = OAuthConfig::google("cid".into(), Some(Secret::new("shh")))
            .authorization_url(
                "http://127.0.0.1:1/oauth/callback",
                "st",
                "ch",
                Some("a@b.c"),
            )
            .unwrap();
        let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(url.host_str(), Some("accounts.google.com"));
        assert_eq!(q["code_challenge"], "ch");
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["state"], "st");
        assert_eq!(q["access_type"], "offline");
        assert_eq!(q["login_hint"], "a@b.c");
        assert_eq!(q["scope"], SCOPES.join(" "));
        assert!(
            !url.as_str().contains("shh"),
            "the secret never goes to the browser"
        );
    }

    #[tokio::test]
    async fn exchanges_a_code_sending_the_verifier() {
        let server = TestServer::start(vec![(
            200,
            r#"{"access_token":"at","refresh_token":"rt","expires_in":3600,
                "scope":"openid https://www.googleapis.com/auth/gmail.modify"}"#,
        )])
        .await;
        let tokens = client(&server.base)
            .exchange_code(
                &Secret::new("the-code"),
                &Secret::new("the-verifier"),
                "http://r",
            )
            .await
            .unwrap();
        assert_eq!(tokens.access_token.expose(), "at");
        assert_eq!(tokens.refresh_token.as_ref().unwrap().expose(), "rt");
        assert_eq!(tokens.expires_in, Duration::from_secs(3600));
        assert!(tokens.grants(GMAIL_SCOPE));
        assert!(!tokens.grants("https://mail.google.com/"));

        let sent = &server.requests()[0];
        assert!(sent.contains("grant_type=authorization_code"));
        assert!(sent.contains("code_verifier=the-verifier"));
        assert!(sent.contains("client_secret=client-s"));
        assert!(!format!("{tokens:?}").contains("\"at\""));
    }

    #[tokio::test]
    async fn expired_or_revoked_consent_is_invalid_grant() {
        let server = TestServer::start(vec![(400, r#"{"error":"invalid_grant"}"#)]).await;
        let result = client(&server.base).refresh(&Secret::new("old")).await;
        assert_eq!(result.unwrap_err(), OAuthError::InvalidGrant);
    }

    #[tokio::test]
    async fn server_errors_keep_only_status_and_code() {
        let server = TestServer::start(vec![(
            401,
            r#"{"error":"invalid_client","error_description":"private detail"}"#,
        )])
        .await;
        let error = client(&server.base)
            .refresh(&Secret::new("t"))
            .await
            .unwrap_err();
        assert_eq!(
            error,
            OAuthError::Server {
                status: 401,
                code: Some("invalid_client".into())
            }
        );
        assert!(!error.to_string().contains("private detail"));
    }

    #[tokio::test]
    async fn reads_identity_and_gmail_address_with_a_bearer_token() {
        let server = TestServer::start(vec![
            (200, r#"{"sub":"123","email":"a@example.test","name":"A"}"#),
            (200, r#"{"emailAddress":"a@example.test","historyId":"9"}"#),
        ])
        .await;
        let c = client(&server.base);
        let token = Secret::new("tok");
        assert_eq!(c.identity(&token).await.unwrap().sub, "123");
        assert_eq!(c.gmail_address(&token).await.unwrap(), "a@example.test");
        assert!(
            server.requests()[0]
                .to_ascii_lowercase()
                .contains("authorization: bearer tok")
        );
    }

    #[tokio::test]
    async fn unexpected_bodies_and_unreachable_hosts_are_classified() {
        let server = TestServer::start(vec![(200, r#"{"nope":true}"#)]).await;
        let bad = client(&server.base).identity(&Secret::new("t")).await;
        assert_eq!(bad.unwrap_err(), OAuthError::BadResponse);

        // Port 1 on loopback refuses connections.
        let down = client("http://127.0.0.1:1").revoke(&Secret::new("t")).await;
        assert_eq!(down.unwrap_err(), OAuthError::Network);
    }
}
