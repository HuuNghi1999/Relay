//! Google OAuth 2.0 for desktop apps: system browser + loopback redirect +
//! PKCE (S256) + `state`. Rust owns the whole flow; the frontend never sees a
//! code or token. Errors never carry response bodies, codes, or tokens.

pub mod client;
pub mod loopback;
pub mod pkce;
#[cfg(test)]
pub mod test_server;

#[derive(Debug, PartialEq, Eq)]
pub enum OAuthError {
    /// The user declined consent at Google.
    Denied,
    /// No callback arrived in time.
    Timeout,
    /// Refresh token expired or revoked: the account must be reconnected.
    InvalidGrant,
    /// Consent succeeded but a required scope was not granted.
    MissingScope,
    /// Could not reach Google.
    Network,
    /// Google answered with an error. Holds the HTTP status and the short
    /// OAuth error code only.
    Server { status: u16, code: Option<String> },
    /// The response did not have the expected shape.
    BadResponse,
    /// Local failure (random generator, socket).
    Local(String),
}

impl std::fmt::Display for OAuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "oauth error: {self:?}")
    }
}

impl std::error::Error for OAuthError {}
