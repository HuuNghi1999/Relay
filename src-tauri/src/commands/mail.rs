//! `mail_*` commands: typed requests and responses for reading mail.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use ts_rs::TS;

use crate::db::Db;
use crate::error::{AppError, ErrorCode};
use crate::mail::actions::ThreadAction;
use crate::mail::sync::SyncEngine;
use crate::mail::{self, MailService, parse};
use crate::settings::{self, InboxCategory};

type Service<'a> = State<'a, Arc<MailService>>;
/// Nudged after a change, so the unread number on the tray follows at once.
type Engine<'a> = State<'a, Arc<SyncEngine>>;

const MAX_ID_LENGTH: usize = 256;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum MailboxRef {
    Inbox,
    Starred,
    Snoozed,
    Sent,
    Drafts,
    Archive,
    Spam,
    Trash,
    Label {
        id: String,
    },
    Category {
        category: InboxCategory,
        hidden: Vec<InboxCategory>,
    },
    /// Gmail's own search, on the server.
    Search {
        query: String,
    },
    /// Words searched in the copies kept on this device.
    Local {
        query: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailCursor {
    #[ts(type = "number")]
    pub account_id: i64,
    pub page_token: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailThreadSummary {
    #[ts(type = "number")]
    pub account_id: i64,
    pub id: String,
    pub senders: Vec<String>,
    pub subject: String,
    pub snippet: String,
    #[ts(type = "number")]
    pub date_ms: i64,
    pub unread: bool,
    pub starred: bool,
    pub message_count: u32,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailFailure {
    #[ts(type = "number")]
    pub account_id: i64,
    pub code: ErrorCode,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailPage {
    pub threads: Vec<MailThreadSummary>,
    pub next: Vec<MailCursor>,
    pub failures: Vec<MailFailure>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct MailAddress {
    pub name: String,
    pub email: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailAttachment {
    /// Opening the file could run code: saving it is confirmed first.
    pub risky: bool,
    /// A document or picture Relay may hand to the program Windows picks.
    pub openable: bool,
    pub filename: String,
    pub mime_type: String,
    #[ts(type = "number")]
    pub size: u64,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailMessage {
    pub id: String,
    pub from: MailAddress,
    pub to: Vec<MailAddress>,
    pub cc: Vec<MailAddress>,
    #[ts(type = "number")]
    pub date_ms: i64,
    pub unread: bool,
    /// Gmail marked it as spam; `html` then has no links and no remote images.
    pub spam: bool,
    /// Already sanitized; still only ever rendered in a sandboxed frame.
    pub html: String,
    pub blocked_remote_images: u32,
    /// HTTPS images may load in this message: asked for, or the setting is on.
    pub images_allowed: bool,
    pub draft: bool,
    pub attachments: Vec<MailAttachment>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailThread {
    #[ts(type = "number")]
    pub account_id: i64,
    pub id: String,
    pub subject: String,
    pub messages: Vec<MailMessage>,
    pub unread: bool,
    pub starred: bool,
    pub in_inbox: bool,
    pub spam: bool,
    pub trashed: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailLabel {
    #[ts(type = "number")]
    pub account_id: i64,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailInfo {
    pub inbox_unread: u32,
    pub labels: Vec<MailLabel>,
    pub failures: Vec<MailFailure>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailCategoryCount {
    pub category: InboxCategory,
    pub unread: u32,
    pub more: bool,
}

fn valid_id(id: &str) -> Result<(), AppError> {
    let ok = !id.is_empty()
        && id.len() <= MAX_ID_LENGTH
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then_some(())
        .ok_or(AppError::InvalidInput("Invalid mail identifier."))
}

fn scope(account_id: Option<i64>) -> mail::Scope {
    account_id.map_or(mail::Scope::All, mail::Scope::Account)
}

fn mailbox(value: MailboxRef) -> Result<mail::Mailbox, AppError> {
    Ok(match value {
        MailboxRef::Inbox => mail::Mailbox::Inbox,
        MailboxRef::Starred => mail::Mailbox::Starred,
        MailboxRef::Snoozed => mail::Mailbox::Snoozed,
        MailboxRef::Sent => mail::Mailbox::Sent,
        MailboxRef::Drafts => mail::Mailbox::Drafts,
        MailboxRef::Archive => mail::Mailbox::Archive,
        MailboxRef::Spam => mail::Mailbox::Spam,
        MailboxRef::Trash => mail::Mailbox::Trash,
        MailboxRef::Label { id } => {
            valid_id(&id)?;
            mail::Mailbox::Label(id)
        }
        MailboxRef::Category { category, hidden } => mail::Mailbox::Category { category, hidden },
        MailboxRef::Search { query } => mail::Mailbox::Search(mail::search_query(&query)?),
        MailboxRef::Local { query } => mail::Mailbox::Local(mail::search_query(&query)?),
    })
}

fn failure(f: mail::Failure) -> MailFailure {
    MailFailure {
        account_id: f.account_id,
        code: f.code,
    }
}

fn address(a: parse::Address) -> MailAddress {
    MailAddress {
        name: a.name,
        email: a.email,
    }
}

/// `account_id` null means All Inboxes. `cursors` null means the first page.
#[tauri::command]
pub async fn mail_threads_list(
    service: Service<'_>,
    account_id: Option<i64>,
    mailbox_ref: MailboxRef,
    cursors: Option<Vec<MailCursor>>,
) -> Result<MailPage, AppError> {
    let cursors = cursors.map(|list| {
        list.into_iter()
            .map(|c| mail::Cursor {
                account_id: c.account_id,
                page_token: c.page_token,
            })
            .collect()
    });
    let page = service
        .inner()
        .list(scope(account_id), mailbox(mailbox_ref)?, cursors)
        .await?;
    Ok(MailPage {
        threads: page
            .threads
            .into_iter()
            .map(|t| MailThreadSummary {
                account_id: t.account_id,
                id: t.id,
                senders: t.senders,
                subject: t.subject,
                snippet: t.snippet,
                date_ms: t.date_ms,
                unread: t.unread,
                starred: t.starred,
                message_count: t.message_count,
                labels: t.labels,
            })
            .collect(),
        next: page
            .next
            .into_iter()
            .map(|c| MailCursor {
                account_id: c.account_id,
                page_token: c.page_token,
            })
            .collect(),
        failures: page.failures.into_iter().map(failure).collect(),
    })
}

#[tauri::command]
pub async fn mail_thread_get(
    service: Service<'_>,
    db: State<'_, Db>,
    account_id: i64,
    thread_id: String,
    show_images_for: Vec<String>,
    refresh: bool,
) -> Result<MailThread, AppError> {
    valid_id(&thread_id)?;
    // If the setting cannot be read, images stay blocked.
    let all_images = db
        .run(|conn| settings::load(conn))
        .await
        .is_ok_and(|s| s.load_remote_images);
    let view = service
        .thread(
            account_id,
            &thread_id,
            &show_images_for,
            all_images,
            refresh,
        )
        .await?;
    Ok(MailThread {
        account_id: view.account_id,
        id: view.id,
        subject: view.subject,
        unread: view.unread,
        starred: view.starred,
        in_inbox: view.in_inbox,
        spam: view.spam,
        trashed: view.trashed,
        labels: view.labels,
        messages: view
            .messages
            .into_iter()
            .map(|m| MailMessage {
                id: m.id,
                from: address(m.from),
                to: m.to.into_iter().map(address).collect(),
                cc: m.cc.into_iter().map(address).collect(),
                date_ms: m.date_ms,
                unread: m.unread,
                spam: m.spam,
                html: m.html,
                blocked_remote_images: m.blocked_remote_images,
                images_allowed: m.images_allowed,
                draft: m.draft,
                attachments: m
                    .attachments
                    .into_iter()
                    .map(|a| MailAttachment {
                        risky: mail::filename::is_risky(&a.filename),
                        openable: mail::filename::can_open(&a.filename),
                        filename: a.filename,
                        mime_type: a.mime_type,
                        size: a.size,
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// Marks, moves or stars one conversation of one account.
#[tauri::command]
pub async fn mail_thread_act(
    service: Service<'_>,
    engine: Engine<'_>,
    account_id: i64,
    thread_id: String,
    action: ThreadAction,
) -> Result<(), AppError> {
    valid_id(&thread_id)?;
    service.act(account_id, &thread_id, action).await?;
    engine.sync_now();
    Ok(())
}

/// Adds and removes user labels on one conversation of one account.
#[tauri::command]
pub async fn mail_thread_labels(
    service: Service<'_>,
    engine: Engine<'_>,
    account_id: i64,
    thread_id: String,
    add: Vec<String>,
    remove: Vec<String>,
) -> Result<(), AppError> {
    valid_id(&thread_id)?;
    add.iter().chain(&remove).try_for_each(|id| valid_id(id))?;
    service
        .change_labels(account_id, &thread_id, &add, &remove)
        .await?;
    engine.sync_now();
    Ok(())
}

/// Moves one conversation to an Inbox tab.
#[tauri::command]
pub async fn mail_thread_set_category(
    service: Service<'_>,
    engine: Engine<'_>,
    account_id: i64,
    thread_id: String,
    category: InboxCategory,
) -> Result<(), AppError> {
    valid_id(&thread_id)?;
    service
        .set_category(account_id, &thread_id, category)
        .await?;
    engine.sync_now();
    Ok(())
}

/// Someone to suggest in a recipient field.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailContact {
    /// Empty when the mail never named them.
    pub name: String,
    pub email: String,
}

/// People from the account's own recent mail.
#[tauri::command]
pub async fn mail_contacts(
    service: Service<'_>,
    account_id: i64,
) -> Result<Vec<MailContact>, AppError> {
    Ok(service
        .contacts(account_id)
        .await?
        .into_iter()
        .map(|c| MailContact {
            name: c.name,
            email: c.email,
        })
        .collect())
}

#[tauri::command]
pub async fn mail_info(
    service: Service<'_>,
    account_id: Option<i64>,
) -> Result<MailInfo, AppError> {
    let info = service.info(scope(account_id)).await?;
    Ok(MailInfo {
        inbox_unread: info.inbox_unread,
        labels: info
            .labels
            .into_iter()
            .map(|l| MailLabel {
                account_id: l.account_id,
                id: l.id,
                name: l.name,
            })
            .collect(),
        failures: info.failures.into_iter().map(failure).collect(),
    })
}

#[tauri::command]
pub async fn mail_category_counts(
    service: Service<'_>,
    account_id: Option<i64>,
    hidden: Vec<InboxCategory>,
) -> Result<Vec<MailCategoryCount>, AppError> {
    let counts = service
        .inner()
        .category_counts(scope(account_id), hidden)
        .await?;
    Ok(counts
        .into_iter()
        .map(|c| MailCategoryCount {
            category: c.category,
            unread: c.unread,
            more: c.more,
        })
        .collect())
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ComposeMode {
    Reply,
    ReplyAll,
    Forward,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct MailPrefill {
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub body: String,
    /// Original attachments a forward carries.
    pub files: Vec<MailFile>,
}

/// A file waiting to go out. Only the name and size reach the page.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailFile {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub size: u64,
}

fn files(list: Vec<mail::staged::StagedInfo>) -> Vec<MailFile> {
    list.into_iter()
        .map(|f| MailFile {
            id: f.id,
            name: f.name,
            size: f.size,
        })
        .collect()
}

/// Lets the user pick files; Rust reads them. Returns what is attached now.
#[tauri::command]
pub async fn mail_file_attach(
    app: AppHandle,
    service: Service<'_>,
    draft_key: String,
) -> Result<Vec<MailFile>, AppError> {
    valid_client_id(&draft_key)?;
    let dialog = app.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        dialog
            .dialog()
            .file()
            .set_title("Attach files")
            .blocking_pick_files()
    })
    .await
    .map_err(|_| AppError::Internal("attach dialog".into()))?;
    let paths: Vec<std::path::PathBuf> = chosen
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect();
    if paths.is_empty() {
        return Ok(files(service.detach(&draft_key, "").await));
    }
    let read = tauri::async_runtime::spawn_blocking(move || {
        let mut total = 0usize;
        let mut picked = Vec::new();
        for path in paths {
            let size = std::fs::metadata(&path)
                .map_err(|e| AppError::Storage(format!("attachment: {}", e.kind())))?
                .len() as usize;
            total = total.saturating_add(size);
            if total > mail::staged::MAX_TOTAL {
                return Err(AppError::InvalidInput("Attachments can be 25 MB in all."));
            }
            let bytes = std::fs::read(&path)
                .map_err(|e| AppError::Storage(format!("attachment: {}", e.kind())))?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            picked.push((name, bytes));
        }
        Ok(picked)
    })
    .await
    .map_err(|_| AppError::Internal("attach".into()))??;
    Ok(files(service.attach(&draft_key, read).await?))
}

#[tauri::command]
pub async fn mail_file_remove(
    service: Service<'_>,
    draft_key: String,
    file_id: String,
) -> Result<Vec<MailFile>, AppError> {
    valid_client_id(&draft_key)?;
    Ok(files(service.detach(&draft_key, &file_id).await))
}

/// The window closed: the held bytes go. The Gmail draft keeps them.
#[tauri::command]
pub async fn mail_draft_release(service: Service<'_>, draft_key: String) -> Result<(), AppError> {
    valid_client_id(&draft_key)?;
    service.release_files(&draft_key).await;
    Ok(())
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailReplyRef {
    pub thread_id: String,
    pub message_id: String,
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailOutgoing {
    /// Stays the same across retries of one message.
    pub client_id: String,
    /// Stays the same for as long as the message is being written.
    pub draft_key: String,
    pub kind: DraftKind,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub reply_to: Option<MailReplyRef>,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum SendResult {
    Sent,
    Unknown,
}

#[tauri::command]
pub async fn mail_compose_prefill(
    service: Service<'_>,
    account_id: i64,
    thread_id: String,
    message_id: String,
    mode: ComposeMode,
    draft_key: String,
) -> Result<MailPrefill, AppError> {
    valid_id(&thread_id)?;
    valid_id(&message_id)?;
    valid_client_id(&draft_key)?;
    let forwarding = matches!(mode, ComposeMode::Forward);
    let mode = match mode {
        ComposeMode::Reply => mail::compose::Mode::Reply,
        ComposeMode::ReplyAll => mail::compose::Mode::ReplyAll,
        ComposeMode::Forward => mail::compose::Mode::Forward,
    };
    let p = service
        .prefill(account_id, &thread_id, &message_id, mode)
        .await?;
    let attached = if forwarding {
        files(
            service
                .stage_original(account_id, &thread_id, &message_id, &draft_key)
                .await?,
        )
    } else {
        Vec::new()
    };
    Ok(MailPrefill {
        to: p.to,
        cc: p.cc,
        subject: p.subject,
        body: p.body,
        files: attached,
    })
}

/// The identifier ends up in a mail header, so it is kept very plain.
fn valid_client_id(id: &str) -> Result<(), AppError> {
    let ok =
        (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(())
        .ok_or(AppError::InvalidInput("Invalid message identifier."))
}

/// What the compose window was opened as.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DraftKind {
    New,
    Reply,
    Forward,
    /// Reopened from Gmail Drafts.
    Draft,
}

impl DraftKind {
    fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Reply => "reply",
            Self::Forward => "forward",
            Self::Draft => "draft",
        }
    }

    fn from_name(name: &str) -> Self {
        match name {
            "reply" => Self::Reply,
            "forward" => Self::Forward,
            "draft" => Self::Draft,
            _ => Self::New,
        }
    }
}

/// Where a save ended up.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DraftSaved {
    Gmail,
    /// Only the encrypted copy on this computer has it.
    Local,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailOpenedDraft {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    /// Saving from Relay would keep only the text.
    pub formatted: bool,
    pub files: Vec<MailFile>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailRecoveredDraft {
    #[ts(type = "number")]
    pub account_id: i64,
    pub message: MailOutgoing,
}

fn send_request(message: MailOutgoing) -> Result<mail::SendRequest, AppError> {
    valid_client_id(&message.client_id)?;
    valid_client_id(&message.draft_key)?;
    let reply_to = match message.reply_to {
        Some(reply) => {
            valid_id(&reply.thread_id)?;
            valid_id(&reply.message_id)?;
            Some((reply.thread_id, reply.message_id))
        }
        None => None,
    };
    Ok(mail::SendRequest {
        client_id: message.client_id,
        draft_key: message.draft_key,
        kind: message.kind.name().to_owned(),
        to: message.to,
        cc: message.cc,
        bcc: message.bcc,
        subject: message.subject,
        body: message.body,
        reply_to,
    })
}

#[tauri::command]
pub async fn mail_draft_save(
    service: Service<'_>,
    account_id: i64,
    message: MailOutgoing,
) -> Result<DraftSaved, AppError> {
    let saved = service
        .save_draft(account_id, send_request(message)?)
        .await?;
    Ok(match saved {
        mail::drafts::Saved::Gmail => DraftSaved::Gmail,
        mail::drafts::Saved::Local => DraftSaved::Local,
    })
}

#[tauri::command]
pub async fn mail_draft_discard(service: Service<'_>, draft_key: String) -> Result<(), AppError> {
    valid_client_id(&draft_key)?;
    service.discard_draft(&draft_key).await
}

#[tauri::command]
pub async fn mail_draft_open(
    service: Service<'_>,
    account_id: i64,
    message_id: String,
    draft_key: String,
) -> Result<MailOpenedDraft, AppError> {
    valid_id(&message_id)?;
    valid_client_id(&draft_key)?;
    let (content, held) = service
        .open_draft(account_id, &message_id, &draft_key)
        .await?;
    Ok(MailOpenedDraft {
        to: content.to,
        cc: content.cc,
        bcc: content.bcc,
        subject: content.subject,
        body: content.body,
        formatted: content.formatted,
        files: files(held),
    })
}

#[tauri::command]
pub async fn mail_draft_recover(
    service: Service<'_>,
) -> Result<Option<MailRecoveredDraft>, AppError> {
    Ok(service
        .recover_draft()
        .await
        .map(|kept| MailRecoveredDraft {
            account_id: kept.account_id,
            message: MailOutgoing {
                client_id: kept.client_id,
                draft_key: kept.draft_key,
                kind: DraftKind::from_name(&kept.kind),
                to: kept.to,
                cc: kept.cc,
                bcc: kept.bcc,
                subject: kept.subject,
                body: kept.body,
                reply_to: kept.reply_to.map(|(thread_id, message_id)| MailReplyRef {
                    thread_id,
                    message_id,
                }),
            },
        }))
}

#[tauri::command]
pub async fn mail_send(
    service: Service<'_>,
    account_id: i64,
    message: MailOutgoing,
) -> Result<SendResult, AppError> {
    let outcome = service.send(account_id, send_request(message)?).await?;
    Ok(match outcome {
        mail::SendOutcome::Sent => SendResult::Sent,
        mail::SendOutcome::Unknown => SendResult::Unknown,
    })
}

/// Where saving an attachment ended.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailAttachmentSaved {
    /// The user closed the dialog.
    pub cancelled: bool,
    /// The name the file was saved under, without its folder.
    pub filename: String,
}

/// Marks a saved file as coming from the internet, so Windows warns before
/// running it. Best effort: only NTFS has the stream.
fn mark_from_internet(path: &std::path::Path) -> bool {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n").is_ok()
}

/// Removes what earlier opens left behind that is older than `older_than`.
pub fn purge_opened(root: &std::path::Path, older_than: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age >= older_than);
        // A file still open in a viewer cannot be removed; it is tried again.
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Opens a document or picture in the program Windows picks. The file goes to
/// a folder of its own, marked as downloaded, never to somewhere the user keeps.
#[tauri::command]
pub async fn mail_attachment_open(
    app: AppHandle,
    service: Service<'_>,
    account_id: i64,
    thread_id: String,
    message_id: String,
    index: u32,
    filename: String,
) -> Result<(), AppError> {
    valid_id(&thread_id)?;
    valid_id(&message_id)?;
    let found = service
        .find_attachment(
            account_id,
            &thread_id,
            &message_id,
            index as usize,
            &filename,
        )
        .await?;
    let name = mail::filename::safe_file_name(&found.filename);
    if !mail::filename::can_open(&name) {
        return Err(AppError::InvalidInput(
            "This type of file cannot be opened from Relay. Save it instead.",
        ));
    }
    let bytes = service
        .fetch_attachment(account_id, &message_id, &found)
        .await?;
    let root = app
        .path()
        .app_cache_dir()
        .map_err(|_| AppError::Internal("cache folder".into()))?
        .join("opened");
    let path = tauri::async_runtime::spawn_blocking(move || {
        purge_opened(&root, std::time::Duration::from_secs(3600));
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|_| AppError::Internal("random".into()))?;
        let folder = root.join(
            random
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        );
        let io = |e: std::io::Error| AppError::Storage(format!("attachment: {}", e.kind()));
        std::fs::create_dir_all(&folder).map_err(io)?;
        let path = folder.join(&name);
        std::fs::write(&path, &*bytes).map_err(io)?;
        // Without the mark Windows would treat the file as local and skip
        // Protected View, so it is not opened.
        if !mark_from_internet(&path) {
            let _ = std::fs::remove_dir_all(&folder);
            return Err(AppError::InvalidInput(
                "Windows could not mark this file as downloaded, so it was not opened. Save it instead.",
            ));
        }
        Ok::<_, AppError>(path)
    })
    .await
    .map_err(|_| AppError::Internal("open attachment".into()))??;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|_| AppError::Internal("could not open the file".into()))
}

/// Saves one attachment where the user chooses, in a dialog opened from here.
#[tauri::command]
// One argument per thing the page names; Tauri injects the state arguments.
#[allow(clippy::too_many_arguments)]
pub async fn mail_attachment_save(
    app: AppHandle,
    service: Service<'_>,
    db: State<'_, Db>,
    account_id: i64,
    thread_id: String,
    message_id: String,
    index: u32,
    filename: String,
) -> Result<MailAttachmentSaved, AppError> {
    valid_id(&thread_id)?;
    valid_id(&message_id)?;
    let found = service
        .find_attachment(
            account_id,
            &thread_id,
            &message_id,
            index as usize,
            &filename,
        )
        .await?;
    let suggested = mail::filename::safe_file_name(&found.filename);

    let dialog = app.clone();
    let name = suggested.clone();
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        dialog
            .dialog()
            .file()
            .set_file_name(name)
            .blocking_save_file()
    })
    .await
    .map_err(|_| AppError::Internal("save dialog".into()))?;
    let Some(path) = chosen.and_then(|p| p.into_path().ok()) else {
        return Ok(MailAttachmentSaved {
            cancelled: true,
            filename: suggested,
        });
    };

    let bytes = service
        .fetch_attachment(account_id, &message_id, &found)
        .await?;
    let target = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&target, &*bytes).map(|()| {
            mark_from_internet(&target);
        })
    })
    .await
    .map_err(|_| AppError::Internal("save attachment".into()))?
    .map_err(|e| AppError::Storage(format!("attachment: {}", e.kind())))?;
    // What to show is the user's choice. The save worked either way.
    let after = db
        .run(|c| settings::load(c))
        .await
        .map_or(settings::AfterSave::Show, |s| s.after_save);
    match after {
        settings::AfterSave::Show => {
            let _ = app.opener().reveal_item_in_dir(&path);
        }
        settings::AfterSave::Folder => {
            if let Some(folder) = path.parent() {
                let _ = app
                    .opener()
                    .open_path(folder.to_string_lossy(), None::<&str>);
            }
        }
        settings::AfterSave::Nothing => {}
    }
    let saved = path
        .file_name()
        .map_or(suggested, |n| n.to_string_lossy().into_owned());
    Ok(MailAttachmentSaved {
        cancelled: false,
        filename: saved,
    })
}

/// Links from mail may only open web pages or a mail address.
fn checked_link(url: &str) -> Result<url::Url, AppError> {
    let parsed = url::Url::parse(url).map_err(|_| AppError::InvalidInput("Invalid link."))?;
    if matches!(parsed.scheme(), "http" | "https" | "mailto") {
        Ok(parsed)
    } else {
        Err(AppError::InvalidInput(
            "This kind of link cannot be opened.",
        ))
    }
}

/// Opens a link from a message in the system browser, after the user confirmed it.
#[tauri::command]
pub fn mail_open_link(app: AppHandle, url: String) -> Result<(), AppError> {
    let link = checked_link(&url)?;
    app.opener()
        .open_url(link.as_str(), None::<&str>)
        .map_err(|_| AppError::Internal("could not open the link".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_and_mail_links_can_be_opened() {
        assert!(checked_link("https://example.test/a?b=1").is_ok());
        assert!(checked_link("mailto:a@example.test").is_ok());
        for bad in [
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "data:text/html,x",
            "ms-settings:privacy",
            "\\\\server\\share",
            "not a url",
        ] {
            assert!(checked_link(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn identifiers_are_restricted() {
        assert!(valid_id("18c_ab-9").is_ok());
        for bad in ["", "../x", "a/b", "a?b", &"x".repeat(300)] {
            assert!(valid_id(bad).is_err(), "{bad}");
        }
    }
}
