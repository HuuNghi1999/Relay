//! Account lifecycle: connect, reconnect, remove, and per-account access
//! tokens. Every failure is contained to the account it concerns.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use super::repository::{self, Account, AccountStatus, NewAccount};
use crate::db::Db;
use crate::error::AppError;
use crate::oauth::OAuthError;
use crate::oauth::client::{GMAIL_SCOPE, OAuthClient, TokenSet};
use crate::oauth::loopback::Loopback;
use crate::oauth::pkce::{self, Pkce};
use crate::secrets::{Secret, SecretStore};

/// How long the user has to finish signing in at Google.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Refresh this long before an access token actually expires.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

struct CachedToken {
    token: Secret,
    expires_at: Instant,
}

type TokenSlot = Arc<tokio::sync::Mutex<Option<CachedToken>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removal {
    /// False when Google could not be told; the user should remove access
    /// manually. Local data is removed either way.
    pub revoked_at_google: bool,
}

pub struct AccountService {
    db: Db,
    secrets: Arc<dyn SecretStore>,
    /// `None` when the build has no Google client configured.
    oauth: Option<OAuthClient>,
    /// One lock per account, so a token is never refreshed twice in parallel
    /// and one slow account never blocks another.
    tokens: Mutex<HashMap<i64, TokenSlot>>,
    /// Present while a browser sign-in is running (only one at a time).
    pending: Mutex<Option<oneshot::Sender<()>>>,
}

/// Frees the single sign-in slot however the flow ends.
struct PendingGuard<'a>(&'a Mutex<Option<oneshot::Sender<()>>>);

impl Drop for PendingGuard<'_> {
    fn drop(&mut self) {
        *lock(self.0) = None;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AccountService {
    pub fn new(db: Db, secrets: Arc<dyn SecretStore>, oauth: Option<OAuthClient>) -> Self {
        Self {
            db,
            secrets,
            oauth,
            tokens: Mutex::default(),
            pending: Mutex::default(),
        }
    }

    pub fn sign_in_available(&self) -> bool {
        self.oauth.is_some()
    }

    pub async fn list(&self) -> Result<Vec<Account>, AppError> {
        self.db.run(|c| repository::list(c)).await
    }

    async fn get(&self, id: i64) -> Result<Account, AppError> {
        self.db.run(move |c| repository::get(c, id)).await
    }

    fn slot(&self, id: i64) -> TokenSlot {
        Arc::clone(lock(&self.tokens).entry(id).or_default())
    }

    pub fn cancel_sign_in(&self) {
        if let Some(cancel) = lock(&self.pending).take() {
            let _ = cancel.send(());
        }
    }

    /// Runs the browser flow. With `reconnect`, the signed-in Google identity
    /// must be the same one as that account.
    pub async fn connect(
        &self,
        reconnect: Option<i64>,
        open_browser: impl FnOnce(&url::Url) -> Result<(), AppError>,
    ) -> Result<Account, AppError> {
        let oauth = self.oauth.as_ref().ok_or(AppError::SignInNotConfigured)?;
        let expected = match reconnect {
            Some(id) => Some(self.get(id).await?),
            None => None,
        };

        let mut cancelled = {
            let mut pending = lock(&self.pending);
            if pending.is_some() {
                return Err(AppError::ConnectInProgress);
            }
            let (tx, rx) = oneshot::channel();
            *pending = Some(tx);
            rx
        };
        let _guard = PendingGuard(&self.pending);

        let flow = async {
            let loopback = Loopback::bind().await?;
            let redirect_uri = loopback.redirect_uri();
            let pkce = Pkce::generate()?;
            let state = pkce::random_token()?;
            let url = oauth.config.authorization_url(
                &redirect_uri,
                &state,
                &pkce.challenge,
                expected.as_ref().map(|a| a.email.as_str()),
            )?;
            open_browser(&url)?;
            let code = loopback.wait_for_code(&state, SIGN_IN_TIMEOUT).await?;
            let tokens = oauth
                .exchange_code(&code, &pkce.verifier, &redirect_uri)
                .await?;

            // Rejected tokens are discarded, not revoked: revoking would also
            // end the grant of an account already connected with that identity.
            if !tokens.grants(GMAIL_SCOPE) {
                return Err(AppError::from(OAuthError::MissingScope));
            }
            let identity = oauth.identity(&tokens.access_token).await?;
            if expected
                .as_ref()
                .is_some_and(|a| a.google_sub != identity.sub)
            {
                return Err(AppError::WrongAccount);
            }
            let address = oauth.gmail_address(&tokens.access_token).await?;
            Ok((identity, address, tokens))
        };

        let (identity, address, tokens) = tokio::select! {
            biased;
            _ = &mut cancelled => return Err(AppError::Cancelled),
            result = flow => result?,
        };

        self.save(identity.sub, address, identity.name, tokens)
            .await
    }

    async fn save(
        &self,
        google_sub: String,
        email: String,
        display_name: Option<String>,
        tokens: TokenSet,
    ) -> Result<Account, AppError> {
        let refresh = tokens
            .refresh_token
            .clone()
            .ok_or(OAuthError::BadResponse)?;
        let sub = google_sub.clone();
        let existing = self
            .db
            .run(move |c| repository::find_by_sub(c, &sub))
            .await?;

        let id = match existing {
            Some(account) => {
                let slot = self.slot(account.id);
                let _lock = slot.lock().await;
                self.secrets.set(&account.credential_ref, &refresh)?;
                let id = account.id;
                self.db
                    .run(move |c| {
                        repository::update_identity(c, id, &email, display_name.as_deref())
                    })
                    .await?;
                id
            }
            None => {
                let reference = format!("account-{}", pkce::random_token()?);
                // Secret first: a row must never point at a missing credential.
                self.secrets.set(&reference, &refresh)?;
                let new = NewAccount {
                    google_sub,
                    email,
                    display_name,
                    include_in_all_inboxes: true,
                    credential_ref: reference.clone(),
                };
                let inserted = self
                    .db
                    .run(move |c| {
                        let account = repository::insert(c, &new)?;
                        ensure_default_sender(c)?;
                        Ok(account)
                    })
                    .await;
                match inserted {
                    Ok(account) => account.id,
                    Err(e) => {
                        self.secrets.delete(&reference)?;
                        return Err(e);
                    }
                }
            }
        };

        *self.slot(id).lock().await = Some(cached(&tokens));
        self.get(id).await
    }

    /// A usable access token for one account, refreshing when needed.
    pub async fn access_token(&self, id: i64) -> Result<Secret, AppError> {
        self.token(id, false).await
    }

    /// Used when Gmail rejects a cached token.
    pub async fn refresh_access_token(&self, id: i64) -> Result<Secret, AppError> {
        self.token(id, true).await
    }

    async fn token(&self, id: i64, force_refresh: bool) -> Result<Secret, AppError> {
        let oauth = self.oauth.as_ref().ok_or(AppError::SignInNotConfigured)?;
        let slot = self.slot(id);
        let mut cache = slot.lock().await;
        // Read inside the lock so a concurrent removal is observed.
        let account = self.get(id).await?;

        if !force_refresh
            && let Some(c) = cache.as_ref()
            && c.expires_at > Instant::now() + EXPIRY_MARGIN
        {
            return Ok(c.token.clone());
        }

        let Some(refresh) = self.secrets.get(&account.credential_ref)? else {
            *cache = None;
            self.set_status(id, AccountStatus::AuthRequired).await?;
            return Err(AppError::AuthRequired);
        };
        match oauth.refresh(&refresh).await {
            Ok(tokens) => {
                if let Some(rotated) = &tokens.refresh_token {
                    self.secrets.set(&account.credential_ref, rotated)?;
                }
                if account.status != AccountStatus::Active {
                    self.set_status(id, AccountStatus::Active).await?;
                }
                let token = tokens.access_token.clone();
                *cache = Some(cached(&tokens));
                Ok(token)
            }
            Err(OAuthError::InvalidGrant) => {
                *cache = None;
                self.set_status(id, AccountStatus::AuthRequired).await?;
                Err(AppError::AuthRequired)
            }
            // Offline or a Google hiccup: the account is not marked broken.
            Err(e) => Err(e.into()),
        }
    }

    async fn set_status(&self, id: i64, status: AccountStatus) -> Result<(), AppError> {
        self.db
            .run(move |c| repository::set_status(c, id, status))
            .await
    }

    /// Checks every account against Google concurrently so expired or revoked
    /// consent shows up. One account's failure does not affect the others.
    pub async fn verify_all(self: &Arc<Self>) -> Result<(), AppError> {
        if self.oauth.is_none() {
            return Ok(());
        }
        let mut checks = tokio::task::JoinSet::new();
        for account in self.list().await? {
            let service = Arc::clone(self);
            // The outcome is recorded in the account's status.
            checks.spawn(async move { service.token(account.id, true).await.map(drop) });
        }
        while checks.join_next().await.is_some() {}
        Ok(())
    }

    /// Removes an account from this device and revokes its grant at Google.
    /// The Gmail mailbox itself is never touched.
    pub async fn remove(&self, id: i64) -> Result<Removal, AppError> {
        let slot = self.slot(id);
        let mut cache = slot.lock().await;
        let account = self.get(id).await?;

        let revoked_at_google = match self.secrets.get(&account.credential_ref)? {
            Some(refresh) => match &self.oauth {
                Some(oauth) => matches!(
                    oauth.revoke(&refresh).await,
                    // 400: Google no longer knows the token, so nothing is left to revoke.
                    Ok(()) | Err(OAuthError::InvalidGrant | OAuthError::Server { status: 400, .. })
                ),
                None => false,
            },
            None => false,
        };

        // If this fails the row stays, so removal can be retried.
        self.secrets.delete(&account.credential_ref)?;
        self.db
            .run(move |c| {
                repository::delete(c, id)?;
                ensure_default_sender(c)
            })
            .await?;
        *cache = None;
        lock(&self.tokens).remove(&id);
        Ok(Removal { revoked_at_google })
    }

    pub async fn set_default_sender(&self, id: i64) -> Result<(), AppError> {
        self.db
            .run(move |c| repository::set_default_sender(c, id))
            .await
    }

    pub async fn set_include_in_all_inboxes(&self, id: i64, include: bool) -> Result<(), AppError> {
        self.db
            .run(move |c| repository::set_include_in_all_inboxes(c, id, include))
            .await
    }
}

fn cached(tokens: &TokenSet) -> CachedToken {
    CachedToken {
        token: tokens.access_token.clone(),
        expires_at: Instant::now() + tokens.expires_in,
    }
}

/// Keeps one default sender: if none is set, the earliest connected account.
fn ensure_default_sender(conn: &mut rusqlite::Connection) -> Result<(), AppError> {
    let accounts = repository::list(conn)?;
    if let Some(first) = accounts.first()
        && !accounts.iter().any(|a| a.is_default_sender)
    {
        repository::set_default_sender(conn, first.id)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
