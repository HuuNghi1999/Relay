//! `accounts_*` commands. The frontend receives summaries only: never tokens,
//! Google subject ids, or credential references.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use ts_rs::TS;

use crate::accounts::repository::{Account, AccountStatus};
use crate::accounts::service::AccountService;
use crate::error::AppError;
use crate::mail::MailService;

pub const ACCOUNTS_CHANGED_EVENT: &str = "accounts://changed";

type Service<'a> = State<'a, Arc<AccountService>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AccountState {
    Active,
    AuthRequired,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountSummary {
    #[ts(type = "number")]
    pub id: i64,
    pub email: String,
    pub display_name: Option<String>,
    pub status: AccountState,
    pub include_in_all_inboxes: bool,
    pub is_default_sender: bool,
}

impl From<Account> for AccountSummary {
    fn from(a: Account) -> Self {
        Self {
            id: a.id,
            email: a.email,
            display_name: a.display_name,
            status: match a.status {
                AccountStatus::Active => AccountState::Active,
                AccountStatus::AuthRequired => AccountState::AuthRequired,
            },
            include_in_all_inboxes: a.include_in_all_inboxes,
            is_default_sender: a.is_default_sender,
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountsOverview {
    /// False when this build has no Google client configured.
    pub sign_in_available: bool,
    pub accounts: Vec<AccountSummary>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemovalResult {
    pub revoked_at_google: bool,
}

async fn overview(service: &AccountService) -> Result<AccountsOverview, AppError> {
    Ok(AccountsOverview {
        sign_in_available: service.sign_in_available(),
        accounts: service.list().await?.into_iter().map(Into::into).collect(),
    })
}

pub async fn emit_changed(app: &AppHandle, service: &AccountService) -> Result<(), AppError> {
    app.emit(ACCOUNTS_CHANGED_EVENT, overview(service).await?)
        .map_err(|e| AppError::Internal(format!("emit failed: {e}")))
}

#[tauri::command]
pub async fn accounts_list(service: Service<'_>) -> Result<AccountsOverview, AppError> {
    overview(&service).await
}

async fn sign_in(
    app: AppHandle,
    service: &AccountService,
    reconnect: Option<i64>,
) -> Result<AccountSummary, AppError> {
    let opener = app.clone();
    let account = service
        .connect(reconnect, move |url| {
            opener
                .opener()
                .open_url(url.as_str(), None::<&str>)
                // The plugin error can quote the URL, which carries `state`.
                .map_err(|_| AppError::Internal("could not open the browser".into()))
        })
        .await?;
    emit_changed(&app, service).await?;
    Ok(account.into())
}

#[tauri::command]
pub async fn accounts_connect(
    app: AppHandle,
    service: Service<'_>,
) -> Result<AccountSummary, AppError> {
    sign_in(app, &service, None).await
}

#[tauri::command]
pub async fn accounts_reconnect(
    app: AppHandle,
    service: Service<'_>,
    account_id: i64,
) -> Result<AccountSummary, AppError> {
    sign_in(app, &service, Some(account_id)).await
}

#[tauri::command]
pub fn accounts_cancel_connect(service: Service<'_>) {
    service.cancel_sign_in();
}

#[tauri::command]
pub async fn accounts_remove(
    app: AppHandle,
    service: Service<'_>,
    mail: State<'_, Arc<MailService>>,
    account_id: i64,
) -> Result<RemovalResult, AppError> {
    let removal = service.remove(account_id).await?;
    mail.forget(account_id);
    emit_changed(&app, &service).await?;
    Ok(RemovalResult {
        revoked_at_google: removal.revoked_at_google,
    })
}

#[tauri::command]
pub async fn accounts_set_default_sender(
    app: AppHandle,
    service: Service<'_>,
    account_id: i64,
) -> Result<(), AppError> {
    service.set_default_sender(account_id).await?;
    emit_changed(&app, &service).await
}

#[tauri::command]
pub async fn accounts_set_include_in_all_inboxes(
    app: AppHandle,
    service: Service<'_>,
    account_id: i64,
    include: bool,
) -> Result<(), AppError> {
    service
        .set_include_in_all_inboxes(account_id, include)
        .await?;
    emit_changed(&app, &service).await
}

/// Re-checks every account's consent with Google.
#[tauri::command]
pub async fn accounts_verify(app: AppHandle, service: Service<'_>) -> Result<(), AppError> {
    service.verify_all().await?;
    emit_changed(&app, &service).await
}
