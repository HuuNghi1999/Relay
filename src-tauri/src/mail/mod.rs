//! Reading mail. Everything is keyed by `account_id`, kept **in memory only**
//! (OPEN_QUESTIONS.md §13), and one account's failure never hides another's mail.

pub mod actions;
pub mod attachments;
pub mod cache;
pub mod compose;
pub mod contacts;
mod css;
pub mod drafts;
pub mod filename;
mod pacer;
pub mod parse;
pub mod recovery;
pub mod sanitize;
pub mod staged;
pub mod sync;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::accounts::repository::{Account, AccountStatus};
use crate::accounts::service::AccountService;
use crate::error::{AppError, ErrorCode};
use crate::gmail::model::{Message, Thread, ThreadRef};
use crate::gmail::{GmailClient, ListQuery, SendFailure, Target, ThreadFormat};
use crate::secrets::Secret;
use crate::settings::InboxCategory;
use actions::ThreadAction;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use pacer::{Pacer, Priority, cost};

const PAGE_SIZE: u32 = 25;
/// A search page holds what Gmail's own page does. Lists stay smaller: every
/// new row costs a request against the per-minute allowance.
const SEARCH_PAGE_SIZE: u32 = 50;
const CONCURRENT_REQUESTS: usize = 5;
const CACHED_THREADS: usize = 50;
const CACHED_SUMMARIES: usize = 2000;
/// Unread counts per tab and account stop here; the tab then says "more".
const COUNT_LIMIT: u32 = 100;
/// How long Gmail's search is given to catch up with a change.
const SEARCH_LAG: Duration = Duration::from_secs(120);
/// Conversations read to learn whom the account writes with.
const CONTACT_SENT: u32 = 50;
const CONTACT_INBOX: u32 = 30;
/// How long what they said is reused.
const CONTACT_AGE: Duration = Duration::from_secs(600);

/// When each account's conversations were read for suggestions, and what came.
type Correspondence = HashMap<i64, (Instant, Arc<Vec<Thread>>)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    All,
    Account(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mailbox {
    Inbox,
    Starred,
    Snoozed,
    Sent,
    Drafts,
    Archive,
    Spam,
    Trash,
    /// A user label; belongs to one account.
    Label(String),
    /// What the user typed, in Gmail's search syntax. See `search_query`.
    Search(String),
    /// Words searched in the copies kept on this device. Gmail is not asked.
    Local(String),
    /// One Inbox tab. Mail of `hidden` tabs is shown under Primary.
    Category {
        category: InboxCategory,
        hidden: Vec<InboxCategory>,
    },
}

/// Longest search accepted.
const MAX_SEARCH_CHARS: usize = 500;

/// A typed search, checked. It goes to Google as written; it is never logged.
pub fn search_query(text: &str) -> Result<String, AppError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::InvalidInput("Type something to search for."));
    }
    if text.chars().count() > MAX_SEARCH_CHARS {
        return Err(AppError::InvalidInput("That search is too long."));
    }
    if text.chars().any(char::is_control) {
        return Err(AppError::InvalidInput(
            "The search contains a character that cannot be used.",
        ));
    }
    Ok(text.to_owned())
}

impl Mailbox {
    fn query(&self) -> ListQuery {
        let mut q = ListQuery {
            max_results: PAGE_SIZE,
            ..ListQuery::default()
        };
        let label = |q: &mut ListQuery, id: &str| q.label_id = Some(id.to_owned());
        match self {
            Mailbox::Inbox => label(&mut q, "INBOX"),
            Mailbox::Starred => label(&mut q, "STARRED"),
            Mailbox::Sent => label(&mut q, "SENT"),
            Mailbox::Drafts => label(&mut q, "DRAFT"),
            Mailbox::Spam => {
                label(&mut q, "SPAM");
                q.include_spam_trash = true;
            }
            Mailbox::Trash => {
                label(&mut q, "TRASH");
                q.include_spam_trash = true;
            }
            // Gmail has no label for these two; they are search queries.
            Mailbox::Snoozed => q.search = Some("in:snoozed".into()),
            Mailbox::Archive => q.search = Some("-in:inbox -in:sent -in:drafts".into()),
            Mailbox::Label(id) => label(&mut q, id),
            Mailbox::Search(text) => {
                q.search = Some(text.clone());
                q.max_results = SEARCH_PAGE_SIZE;
                // Like Gmail's own box: Spam and Trash only when asked for.
                let lower = text.to_ascii_lowercase();
                q.include_spam_trash = ["in:spam", "in:trash", "in:anywhere"]
                    .iter()
                    .any(|operator| lower.contains(operator));
            }
            // Answered from the local cache; never sent to Gmail.
            Mailbox::Local(_) => {}
            Mailbox::Category { category, hidden } => {
                label(&mut q, "INBOX");
                q.search = match category {
                    // Everything no other visible tab shows, including mail
                    // Gmail gave no category.
                    InboxCategory::Primary => {
                        let elsewhere: Vec<String> = InboxCategory::OPTIONAL
                            .iter()
                            .filter(|c| !hidden.contains(c))
                            .map(|c| format!("-category:{}", c.as_str()))
                            .collect();
                        (!elsewhere.is_empty()).then(|| elsewhere.join(" "))
                    }
                    other => Some(format!("category:{}", other.as_str())),
                };
            }
        }
        q
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub account_id: i64,
    pub page_token: String,
}

#[derive(Debug, Clone)]
pub struct ThreadSummary {
    pub account_id: i64,
    pub id: String,
    pub senders: Vec<String>,
    pub subject: String,
    pub snippet: String,
    pub date_ms: i64,
    pub unread: bool,
    pub starred: bool,
    pub message_count: u32,
    /// Label ids carried by any message.
    pub labels: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Failure {
    pub account_id: i64,
    pub code: ErrorCode,
}

#[derive(Debug, Default)]
pub struct Page {
    pub threads: Vec<ThreadSummary>,
    pub next: Vec<Cursor>,
    pub failures: Vec<Failure>,
}

#[derive(Debug, Clone)]
pub struct MessageView {
    pub id: String,
    pub from: parse::Address,
    pub to: Vec<parse::Address>,
    pub cc: Vec<parse::Address>,
    pub date_ms: i64,
    pub unread: bool,
    /// Gmail marked it as spam: shown without remote images or clickable links.
    pub spam: bool,
    pub html: String,
    pub blocked_remote_images: u32,
    pub images_allowed: bool,
    /// Not sent yet.
    pub draft: bool,
    pub attachments: Vec<parse::Attachment>,
}

#[derive(Debug, Clone)]
pub struct ThreadView {
    pub account_id: i64,
    pub id: String,
    pub subject: String,
    pub messages: Vec<MessageView>,
    /// The rest say whether any message carries the label.
    pub unread: bool,
    pub starred: bool,
    pub in_inbox: bool,
    pub spam: bool,
    pub trashed: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct LabelView {
    pub account_id: i64,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryCount {
    pub category: InboxCategory,
    /// Unread conversations.
    pub unread: u32,
    /// There are more than were counted.
    pub more: bool,
}

#[derive(Debug, Default)]
pub struct MailboxInfo {
    pub inbox_unread: u32,
    /// Only filled for a single account: label ids are per account.
    pub labels: Vec<LabelView>,
    pub failures: Vec<Failure>,
}

type ThreadKey = (i64, String);

/// A message the user wants sent.
#[derive(Debug, Clone)]
pub struct SendRequest {
    /// Chosen by the compose window and kept across retries.
    pub client_id: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    /// Conversation and message being answered.
    pub reply_to: Option<(String, String)>,
    /// Names the draft; unlike `client_id` it never changes.
    pub draft_key: String,
    /// What the compose window was opened as, to restore it the same way.
    pub kind: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendOutcome {
    Sent,
    /// It may or may not have gone; the user has to look in Sent.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SendState {
    InFlight,
    Sent,
    Unknown,
}

pub struct MailService {
    accounts: Arc<AccountService>,
    gmail: GmailClient,
    /// Most recently used last. Raw messages, so images can be re-filtered
    /// without downloading again.
    cache: Mutex<VecDeque<(ThreadKey, Thread)>>,
    /// List rows with the history id they were built from. Fetching a row
    /// costs four times a list request, so unchanged ones are reused.
    summaries: Mutex<HashMap<ThreadKey, (String, ThreadSummary)>>,
    /// Conversations just read or moved out of the Inbox. Gmail's search can
    /// list them as unread for a while, so tab counts leave them out.
    settled: Mutex<HashMap<ThreadKey, Instant>>,
    pacer: Pacer,
    /// Conversations read for address suggestions, per account.
    correspondence: Mutex<Correspondence>,
    /// One account is read for suggestions at a time.
    reading_contacts: tokio::sync::Mutex<()>,
    /// What happened to each message sent this run, so none goes twice.
    sends: Mutex<HashMap<String, SendState>>,
    drafts: Mutex<HashMap<String, Arc<tokio::sync::Mutex<drafts::Handle>>>>,
    /// Absent in tests that do not need it.
    recovery: Option<recovery::RecoveryStore>,
    /// Absent when mail cannot be kept protected (and in most tests).
    local: Option<Arc<cache::LocalCache>>,
}

impl MailService {
    pub fn new(accounts: Arc<AccountService>, gmail: GmailClient) -> Self {
        Self {
            accounts,
            gmail,
            cache: Mutex::default(),
            summaries: Mutex::default(),
            settled: Mutex::default(),
            pacer: Pacer::default(),
            correspondence: Mutex::default(),
            reading_contacts: tokio::sync::Mutex::default(),
            sends: Mutex::default(),
            drafts: Mutex::default(),
            recovery: None,
            local: None,
        }
    }

    /// Keeps what is seen, sealed, so it can be searched on this device.
    pub fn with_cache(mut self, local: Arc<cache::LocalCache>) -> Self {
        self.local = Some(local);
        self
    }

    pub fn local_cache(&self) -> Option<&Arc<cache::LocalCache>> {
        self.local.as_ref()
    }

    /// Where messages Gmail could not take are kept until it does.
    pub fn with_recovery(mut self, store: recovery::RecoveryStore) -> Self {
        self.recovery = Some(store);
        self
    }

    /// Accounts a request applies to, and the ones that cannot be asked.
    async fn targets(&self, scope: Scope) -> Result<(Vec<Account>, Vec<Failure>), AppError> {
        let all = self.accounts.list().await?;
        let chosen: Vec<Account> = match scope {
            Scope::All => all
                .into_iter()
                .filter(|a| a.include_in_all_inboxes)
                .collect(),
            Scope::Account(id) => {
                let found: Vec<_> = all.into_iter().filter(|a| a.id == id).collect();
                if found.is_empty() {
                    return Err(AppError::InvalidInput("Unknown account."));
                }
                found
            }
        };
        let (active, expired): (Vec<_>, Vec<_>) = chosen
            .into_iter()
            .partition(|a| a.status == AccountStatus::Active);
        let failures = expired
            .into_iter()
            .map(|a| Failure {
                account_id: a.id,
                code: ErrorCode::AuthRequired,
            })
            .collect();
        Ok((active, failures))
    }

    /// Runs a Gmail call, refreshing the token once if Gmail rejects it.
    async fn with_token<T, F, Fut>(&self, account_id: i64, call: F) -> Result<T, AppError>
    where
        F: Fn(Secret) -> Fut,
        Fut: Future<Output = Result<T, AppError>>,
    {
        let token = self.accounts.access_token(account_id).await?;
        match call(token).await {
            Err(AppError::AuthRequired) => {
                let fresh = self.accounts.refresh_access_token(account_id).await?;
                call(fresh).await
            }
            other => other,
        }
    }

    pub async fn list(
        self: &Arc<Self>,
        scope: Scope,
        mailbox: Mailbox,
        cursors: Option<Vec<Cursor>>,
    ) -> Result<Page, AppError> {
        if scope == Scope::All && matches!(mailbox, Mailbox::Label(_)) {
            return Err(AppError::InvalidInput(
                "Choose one account to view a label.",
            ));
        }
        if let Mailbox::Local(text) = &mailbox {
            return self.list_local(scope, text).await;
        }
        let (accounts, mut failures) = self.targets(scope).await?;
        let mut tasks = JoinSet::new();
        for account in accounts {
            let mut query = mailbox.query();
            if let Some(cursors) = &cursors {
                // Later pages: only accounts that said they have more.
                let Some(cursor) = cursors.iter().find(|c| c.account_id == account.id) else {
                    continue;
                };
                query.page_token = Some(cursor.page_token.clone());
            }
            let service = Arc::clone(self);
            tasks.spawn(async move { (account.id, service.list_account(account.id, query).await) });
        }
        if cursors.is_some() {
            failures.clear(); // already reported with the first page
        }

        let mut page = Page {
            failures,
            ..Page::default()
        };
        while let Some(joined) = tasks.join_next().await {
            let (account_id, result) =
                joined.map_err(|e| AppError::Internal(format!("list task: {e}")))?;
            match result {
                Ok((threads, next)) => {
                    page.threads.extend(threads);
                    page.next.extend(next.map(|page_token| Cursor {
                        account_id,
                        page_token,
                    }));
                }
                Err(e) => {
                    // Development builds only. Details hold statuses, never mail.
                    #[cfg(debug_assertions)]
                    eprintln!("mail list failed for account {account_id}: {e}");
                    page.failures.push(Failure {
                        account_id,
                        code: e.code(),
                    });
                }
            }
        }
        // Newest first across accounts; ids break ties so order is stable.
        page.threads.sort_by(|a, b| {
            b.date_ms
                .cmp(&a.date_ms)
                .then_with(|| (a.account_id, &a.id).cmp(&(b.account_id, &b.id)))
        });
        Ok(page)
    }

    /// Words searched in what this device kept. No page after the first.
    async fn list_local(&self, scope: Scope, text: &str) -> Result<Page, AppError> {
        let Some(local) = &self.local else {
            return Err(AppError::InvalidInput(
                "Local search is not available on this device.",
            ));
        };
        let accounts: Vec<i64> = self
            .accounts
            .list()
            .await?
            .into_iter()
            .filter(|a| match scope {
                Scope::All => a.include_in_all_inboxes,
                Scope::Account(id) => a.id == id,
            })
            .map(|a| a.id)
            .collect();
        if let Scope::Account(id) = scope
            && !accounts.contains(&id)
        {
            return Err(AppError::InvalidInput("Unknown account."));
        }
        Ok(Page {
            threads: local.search(&accounts, text)?,
            ..Page::default()
        })
    }

    async fn list_account(
        self: &Arc<Self>,
        account_id: i64,
        query: ListQuery,
    ) -> Result<(Vec<ThreadSummary>, Option<String>), AppError> {
        let priority = self.pacer.new_list(account_id);
        self.pacer
            .spend(account_id, cost::LIST_THREADS, priority)
            .await;
        let list = self
            .with_token(account_id, |token| {
                let (gmail, query) = (self.gmail.clone(), query.clone());
                async move { gmail.list_threads(&token, &query).await }
            })
            .await?;

        let limit = Arc::new(Semaphore::new(CONCURRENT_REQUESTS));
        let mut tasks = JoinSet::new();
        let mut threads = Vec::new();
        for reference in list.threads {
            if let Some(summary) = self.known_summary(account_id, &reference) {
                threads.push(summary);
                continue;
            }
            let service = Arc::clone(self);
            let limit = Arc::clone(&limit);
            tasks.spawn(async move {
                let _permit = limit
                    .acquire_owned()
                    .await
                    .map_err(|e| AppError::Internal(format!("limiter: {e}")))?;
                service
                    .pacer
                    .spend(account_id, cost::THREAD_ROW, priority)
                    .await;
                let thread = service
                    .with_token(account_id, |token| {
                        let (gmail, id) = (service.gmail.clone(), reference.id.clone());
                        async move { gmail.thread(&token, &id, ThreadFormat::Metadata).await }
                    })
                    .await?;
                let summary = summarize(account_id, &thread, &reference.snippet);
                // Kept at once, so a retry after a failure only fetches the rest.
                if let Some(summary) = &summary {
                    service.keep_summary(&reference, summary);
                }
                Ok::<_, AppError>(summary)
            });
        }
        while let Some(joined) = tasks.join_next().await {
            let summary = joined.map_err(|e| AppError::Internal(format!("thread task: {e}")))??;
            threads.extend(summary);
        }
        if let Some(local) = &self.local {
            // Best effort: a failure here never hides mail that was fetched.
            let _ = local.store_rows(&threads).await;
        }
        Ok((threads, list.next_page_token))
    }

    pub async fn thread(
        &self,
        account_id: i64,
        thread_id: &str,
        show_images_for: &[String],
        all_images: bool,
        refresh: bool,
    ) -> Result<ThreadView, AppError> {
        // Fails for removed accounts even if something is still cached.
        self.targets(Scope::Account(account_id)).await?;
        let key = (account_id, thread_id.to_owned());
        let cached = if refresh { None } else { self.cached(&key) };
        let thread = match cached {
            Some(thread) => thread,
            None => {
                self.pacer
                    .spend(account_id, cost::THREAD_FULL, Priority::Now)
                    .await;
                let thread = self
                    .with_token(account_id, |token| {
                        let (gmail, id) = (self.gmail.clone(), thread_id.to_owned());
                        async move { gmail.thread(&token, &id, ThreadFormat::Full).await }
                    })
                    .await?;
                self.remember(key, thread.clone());
                if let Some(local) = &self.local
                    && let Some(row) = summarize(account_id, &thread, "")
                {
                    let _ = local.store_opened(&row, &thread_text(&thread)).await;
                }
                thread
            }
        };
        Ok(view(account_id, &thread, show_images_for, all_images))
    }

    /// What a reply or forward of one message starts with.
    pub async fn prefill(
        &self,
        account_id: i64,
        thread_id: &str,
        message_id: &str,
        mode: compose::Mode,
    ) -> Result<compose::Prefill, AppError> {
        let account = self.sender(account_id).await?;
        let original = self.message(account_id, thread_id, message_id).await?;
        if has_label(&original, "SPAM") {
            return Err(AppError::InvalidInput(
                "Spam cannot be answered or forwarded here.",
            ));
        }
        Ok(compose::prefill(&original, mode, &account.email))
    }

    /// Sends from `account_id`. Success means Gmail accepted the message.
    pub async fn send(
        &self,
        account_id: i64,
        request: SendRequest,
    ) -> Result<SendOutcome, AppError> {
        let account = self.sender(account_id).await?;
        let from = parse::Address {
            name: account.display_name.clone().unwrap_or_default(),
            email: account.email.clone(),
        };
        let message = compose::outgoing(
            from,
            &request.to,
            &request.cc,
            &request.bcc,
            &request.subject,
            &request.body,
        )?;
        let message_id = drafts::message_id(&request.client_id, &account.email);
        // Waits for a save in progress, and holds later ones off.
        let handle = self.draft_handle(&request.draft_key);
        let mut handle = handle.lock().await;

        let previous = {
            let mut sends = self.sends.lock().unwrap_or_else(PoisonError::into_inner);
            match sends.get(&request.client_id) {
                Some(SendState::Sent) => return Ok(SendOutcome::Sent),
                Some(SendState::InFlight) => {
                    return Err(AppError::InvalidInput("This message is being sent."));
                }
                _ => sends.insert(request.client_id.clone(), SendState::InFlight),
            }
        };
        let result = self
            .deliver(
                account_id,
                &request,
                &message,
                &message_id,
                previous,
                &mut handle,
            )
            .await;
        if matches!(result, Ok(SendOutcome::Sent)) {
            handle.closed = true;
            handle.files.clear();
            if let Some(store) = &self.recovery {
                store.remove(&request.draft_key);
            }
        }
        {
            let mut sends = self.sends.lock().unwrap_or_else(PoisonError::into_inner);
            let state = match &result {
                Ok(SendOutcome::Sent) => Some(SendState::Sent),
                Ok(SendOutcome::Unknown) => Some(SendState::Unknown),
                // A refused retry does not settle what happened before.
                Err(_) => previous,
            };
            match state {
                Some(state) => sends.insert(request.client_id.clone(), state),
                None => sends.remove(&request.client_id),
            };
        }
        if result.as_ref().is_ok_and(|o| *o == SendOutcome::Sent) {
            let thread = request.reply_to.as_ref().map(|(id, _)| id.as_str());
            self.changed_thread(account_id, thread.or(handle.thread_id.as_deref()));
        }
        result
    }

    async fn deliver(
        &self,
        account_id: i64,
        request: &SendRequest,
        message: &compose::Outgoing,
        message_id: &str,
        previous: Option<SendState>,
        handle: &mut drafts::Handle,
    ) -> Result<SendOutcome, AppError> {
        // After an unclear attempt, look before sending again.
        if previous == Some(SendState::Unknown)
            && self.was_delivered(account_id, message_id).await?
        {
            return Ok(SendOutcome::Sent);
        }
        let ours = handle.account_id == Some(account_id);
        let (thread_id, threading) = match &request.reply_to {
            _ if ours && handle.thread_id.is_some() => {
                (handle.thread_id.clone(), handle.threading.clone())
            }
            Some((thread_id, original)) => {
                let original = self.message(account_id, thread_id, original).await?;
                (Some(thread_id.clone()), compose::threading(&original))
            }
            None if ours => (None, handle.threading.clone()),
            None => (None, compose::Threading::default()),
        };
        let thread_id = thread_id.as_deref();
        let draft_id = handle.draft_id.clone().filter(|_| ours);
        let raw = URL_SAFE_NO_PAD.encode(compose::mime(
            message,
            message_id,
            &threading,
            &handle.files,
        ));
        self.pacer
            .spend(account_id, cost::SEND, Priority::Now)
            .await;
        let sent = self
            .once(account_id, |token| {
                let (gmail, raw, draft) = (self.gmail.clone(), raw.clone(), draft_id.clone());
                async move {
                    match draft {
                        // Gmail removes the draft as it sends it.
                        Some(id) => gmail.send_draft(&token, &id, &raw, thread_id).await,
                        None => gmail.send_message(&token, &raw, thread_id).await,
                    }
                }
            })
            .await;
        match sent {
            Ok(()) => Ok(SendOutcome::Sent),
            // Sent or deleted elsewhere. Nothing goes out without the user
            // asking again.
            Err(SendFailure::NotSent(AppError::DraftGone)) => {
                handle.draft_id = None;
                if self.was_delivered(account_id, message_id).await? {
                    Ok(SendOutcome::Sent)
                } else {
                    Err(AppError::DraftGone)
                }
            }
            Err(SendFailure::NotSent(e)) => Err(e),
            Err(SendFailure::Unknown) => {
                let found = self.was_delivered(account_id, message_id).await;
                Ok(if found.unwrap_or(false) {
                    SendOutcome::Sent
                } else {
                    SendOutcome::Unknown
                })
            }
        }
    }

    /// Whether Sent holds this message. Drafts carry the same identifier.
    async fn was_delivered(&self, account_id: i64, message_id: &str) -> Result<bool, AppError> {
        self.pacer
            .spend(account_id, cost::LIST_THREADS, Priority::Now)
            .await;
        let search = format!("rfc822msgid:{message_id} in:sent");
        self.with_token(account_id, |token| {
            let (gmail, search) = (self.gmail.clone(), search.clone());
            async move { gmail.has_message(&token, &search).await }
        })
        .await
    }

    /// Forgets what is cached about a conversation that now differs.
    fn changed_thread(&self, account_id: i64, thread_id: Option<&str>) {
        let Some(thread_id) = thread_id else {
            return;
        };
        let key = (account_id, thread_id.to_owned());
        self.lock_cache().retain(|(k, _)| *k != key);
        self.lock_summaries().remove(&key);
        if let Some(local) = &self.local {
            local.forget_thread_later(account_id, &key.1);
        }
    }

    /// The account to send from, which must be signed in.
    async fn sender(&self, account_id: i64) -> Result<Account, AppError> {
        let (active, _) = self.targets(Scope::Account(account_id)).await?;
        active.into_iter().next().ok_or(AppError::AuthRequired)
    }

    /// One message of a conversation, from memory when it was opened.
    async fn message(
        &self,
        account_id: i64,
        thread_id: &str,
        message_id: &str,
    ) -> Result<Message, AppError> {
        let key = (account_id, thread_id.to_owned());
        let thread = match self.cached(&key) {
            Some(thread) => thread,
            None => {
                self.pacer
                    .spend(account_id, cost::THREAD_FULL, Priority::Now)
                    .await;
                let thread = self
                    .with_token(account_id, |token| {
                        let (gmail, id) = (self.gmail.clone(), thread_id.to_owned());
                        async move { gmail.thread(&token, &id, ThreadFormat::Full).await }
                    })
                    .await?;
                self.remember(key, thread.clone());
                thread
            }
        };
        thread
            .messages
            .into_iter()
            .find(|m| m.id == message_id)
            .ok_or(AppError::InvalidInput("That message is no longer there."))
    }

    /// Changes a conversation in Gmail, then mirrors it in what is cached.
    pub async fn act(
        &self,
        account_id: i64,
        thread_id: &str,
        action: ThreadAction,
    ) -> Result<(), AppError> {
        self.require_active(account_id).await?;
        // As in Gmail, a new star goes on the newest message only. Removing
        // stars clears them all.
        let newest = if action == ThreadAction::Star {
            Some(self.newest_message(account_id, thread_id).await?)
        } else {
            None
        };
        match action.labels() {
            Some((add, remove)) => {
                self.modify(account_id, thread_id, newest.as_deref(), add, remove)
                    .await?;
                if remove.contains(&"UNREAD") || remove.contains(&"INBOX") {
                    self.settle(account_id, thread_id, true);
                } else if add.contains(&"UNREAD") || add.contains(&"INBOX") {
                    self.settle(account_id, thread_id, false);
                }
                Ok(())
            }
            None => {
                let trashed = action == ThreadAction::Trash;
                self.pacer
                    .spend(account_id, cost::CHANGE, Priority::Now)
                    .await;
                self.with_token(account_id, |token| {
                    let (gmail, id) = (self.gmail.clone(), thread_id.to_owned());
                    async move { gmail.set_trashed(&token, &id, trashed).await }
                })
                .await?;
                let key = (account_id, thread_id.to_owned());
                self.lock_cache().retain(|(k, _)| *k != key);
                self.lock_summaries().remove(&key);
                self.settle(account_id, thread_id, trashed);
                Ok(())
            }
        }
    }

    /// Notes whether a conversation should be left out of unread counts.
    fn settle(&self, account_id: i64, thread_id: &str, leave_out: bool) {
        let mut settled = self.settled.lock().unwrap_or_else(PoisonError::into_inner);
        settled.retain(|_, at| at.elapsed() < SEARCH_LAG);
        let key = (account_id, thread_id.to_owned());
        if leave_out {
            settled.insert(key, Instant::now());
        } else {
            settled.remove(&key);
        }
    }

    fn is_settled(&self, account_id: i64, thread_id: &str) -> bool {
        self.settled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(account_id, thread_id.to_owned()))
            .is_some_and(|at| at.elapsed() < SEARCH_LAG)
    }

    /// Adds and removes the user's own labels on one conversation.
    pub async fn change_labels(
        &self,
        account_id: i64,
        thread_id: &str,
        add: &[String],
        remove: &[String],
    ) -> Result<(), AppError> {
        if add
            .iter()
            .chain(remove)
            .any(|l| actions::is_system_label(l))
        {
            return Err(AppError::InvalidInput("This label cannot be changed here."));
        }
        self.require_active(account_id).await?;
        let add: Vec<&str> = add.iter().map(String::as_str).collect();
        let remove: Vec<&str> = remove.iter().map(String::as_str).collect();
        self.modify(account_id, thread_id, None, &add, &remove)
            .await
    }

    /// Moves a conversation to another Inbox tab.
    pub async fn set_category(
        &self,
        account_id: i64,
        thread_id: &str,
        category: InboxCategory,
    ) -> Result<(), AppError> {
        self.require_active(account_id).await?;
        let (add, remove) = actions::category_change(category);
        self.modify(account_id, thread_id, None, &add, &remove)
            .await
    }

    async fn require_active(&self, account_id: i64) -> Result<(), AppError> {
        let (active, _) = self.targets(Scope::Account(account_id)).await?;
        if active.is_empty() {
            return Err(AppError::AuthRequired);
        }
        Ok(())
    }

    /// The id of the latest message, from memory if the conversation was opened.
    async fn newest_message(&self, account_id: i64, thread_id: &str) -> Result<String, AppError> {
        let key = (account_id, thread_id.to_owned());
        let thread = match self.cached(&key) {
            Some(thread) => thread,
            None => {
                self.pacer
                    .spend(account_id, cost::THREAD_ROW, Priority::Now)
                    .await;
                self.with_token(account_id, |token| {
                    let (gmail, id) = (self.gmail.clone(), thread_id.to_owned());
                    async move { gmail.thread(&token, &id, ThreadFormat::Metadata).await }
                })
                .await?
            }
        };
        thread
            .messages
            .last()
            .map(|m| m.id.clone())
            .ok_or(AppError::InvalidInput("This conversation has no messages."))
    }

    /// Changes labels of a conversation, or of one of its messages, then
    /// mirrors the change in what is cached.
    async fn modify(
        &self,
        account_id: i64,
        thread_id: &str,
        message: Option<&str>,
        add: &[&str],
        remove: &[&str],
    ) -> Result<(), AppError> {
        let (target, id) = match message {
            Some(message) => (Target::Message, message),
            None => (Target::Thread, thread_id),
        };
        self.pacer
            .spend(account_id, cost::CHANGE, Priority::Now)
            .await;
        self.with_token(account_id, |token| {
            let (gmail, id) = (self.gmail.clone(), id.to_owned());
            let owned = |list: &[&str]| list.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
            let (add, remove) = (owned(add), owned(remove));
            async move {
                let add: Vec<&str> = add.iter().map(String::as_str).collect();
                let remove: Vec<&str> = remove.iter().map(String::as_str).collect();
                gmail
                    .modify_labels(&token, target, &id, &add, &remove)
                    .await
            }
        })
        .await?;
        let key = (account_id, thread_id.to_owned());
        if let Some((_, thread)) = self.lock_cache().iter_mut().find(|(k, _)| *k == key) {
            actions::apply(thread, message, add, remove);
        }
        self.lock_summaries().remove(&key);
        if let Some(local) = &self.local {
            local.forget_thread_later(account_id, thread_id);
        }
        Ok(())
    }

    pub async fn info(&self, scope: Scope) -> Result<MailboxInfo, AppError> {
        let (accounts, failures) = self.targets(scope).await?;
        let mut info = MailboxInfo {
            failures,
            ..MailboxInfo::default()
        };
        for account in accounts {
            self.pacer
                .spend(account.id, cost::LABELS, Priority::Now)
                .await;
            let inbox = self
                .with_token(account.id, |token| {
                    let gmail = self.gmail.clone();
                    async move { gmail.label(&token, "INBOX").await }
                })
                .await;
            match inbox {
                Ok(label) => info.inbox_unread += label.threads_unread,
                Err(e) => {
                    info.failures.push(Failure {
                        account_id: account.id,
                        code: e.code(),
                    });
                    continue;
                }
            }
            if scope == Scope::Account(account.id) {
                self.pacer
                    .spend(account.id, cost::LABELS, Priority::Now)
                    .await;
                let labels = self
                    .with_token(account.id, |token| {
                        let gmail = self.gmail.clone();
                        async move { gmail.labels(&token).await }
                    })
                    .await?;
                info.labels = labels
                    .into_iter()
                    .filter(|l| l.kind == "user")
                    .map(|l| LabelView {
                        account_id: account.id,
                        id: l.id,
                        name: l.name,
                    })
                    .collect();
                info.labels.sort_by_key(|l| l.name.to_lowercase());
            }
        }
        Ok(info)
    }

    /// Unread conversations behind each visible Inbox tab. Best effort: a
    /// failed request adds nothing, and the list reports the account's error.
    pub async fn category_counts(
        self: &Arc<Self>,
        scope: Scope,
        hidden: Vec<InboxCategory>,
    ) -> Result<Vec<CategoryCount>, AppError> {
        let (accounts, _) = self.targets(scope).await?;
        let mut counts: Vec<CategoryCount> = std::iter::once(InboxCategory::Primary)
            .chain(
                InboxCategory::OPTIONAL
                    .into_iter()
                    .filter(|c| !hidden.contains(c)),
            )
            .map(|category| CategoryCount {
                category,
                unread: 0,
                more: false,
            })
            .collect();

        let limit = Arc::new(Semaphore::new(CONCURRENT_REQUESTS));
        let mut tasks = JoinSet::new();
        for account in accounts {
            for (index, count) in counts.iter().enumerate() {
                let mut query = Mailbox::Category {
                    category: count.category,
                    hidden: hidden.clone(),
                }
                .query();
                query.search = Some(match query.search {
                    Some(search) => format!("{search} is:unread"),
                    None => "is:unread".into(),
                });
                query.max_results = COUNT_LIMIT;
                let service = Arc::clone(self);
                let limit = Arc::clone(&limit);
                tasks.spawn(async move {
                    let _permit = limit.acquire_owned().await.ok()?;
                    service
                        .pacer
                        // Cheap, and a number that lags behind looks broken.
                        .spend(account.id, cost::LIST_THREADS, Priority::Now)
                        .await;
                    let list = service
                        .with_token(account.id, |token| {
                            let (gmail, query) = (service.gmail.clone(), query.clone());
                            async move { gmail.list_threads(&token, &query).await }
                        })
                        .await
                        .ok()?;
                    let unread = list
                        .threads
                        .iter()
                        .filter(|t| !service.is_settled(account.id, &t.id))
                        .count();
                    Some((index, unread, list.next_page_token.is_some()))
                });
            }
        }
        while let Some(joined) = tasks.join_next().await {
            let result = joined.map_err(|e| AppError::Internal(format!("count task: {e}")))?;
            if let Some((index, found, more)) = result {
                counts[index].unread += u32::try_from(found).unwrap_or(COUNT_LIMIT);
                counts[index].more |= more;
            }
        }
        Ok(counts)
    }

    /// Drops everything held for a removed account.
    pub fn forget(&self, account_id: i64) {
        if let Some(store) = &self.recovery {
            store.forget(account_id);
        }
        self.lock_cache().retain(|((id, _), _)| *id != account_id);
        self.lock_summaries().retain(|(id, _), _| *id != account_id);
        self.lock_correspondence().remove(&account_id);
        if let Some(local) = &self.local {
            local.forget_account(account_id);
        }
    }

    /// Addresses to offer while one is typed, taken from recent Sent and Inbox
    /// conversations and from those opened in this run.
    pub async fn contacts(&self, account_id: i64) -> Result<Vec<contacts::Contact>, AppError> {
        let own = self
            .targets(Scope::Account(account_id))
            .await?
            .0
            .into_iter()
            .next()
            .ok_or(AppError::AuthRequired)?
            .email;
        let recent = self.correspondence(account_id).await?;
        let opened: Vec<Thread> = self
            .lock_cache()
            .iter()
            .filter(|((id, _), _)| *id == account_id)
            .map(|(_, thread)| thread.clone())
            .collect();
        let messages = recent.iter().chain(&opened).flat_map(|t| &t.messages);
        Ok(contacts::rank(messages, &own))
    }

    async fn correspondence(&self, account_id: i64) -> Result<Arc<Vec<Thread>>, AppError> {
        let _turn = self.reading_contacts.lock().await;
        if let Some((read_at, threads)) = self.lock_correspondence().get(&account_id)
            && read_at.elapsed() < CONTACT_AGE
        {
            return Ok(Arc::clone(threads));
        }
        let mut ids: Vec<String> = Vec::new();
        for (label, max_results) in [("SENT", CONTACT_SENT), ("INBOX", CONTACT_INBOX)] {
            let query = ListQuery {
                label_id: Some(label.into()),
                max_results,
                ..ListQuery::default()
            };
            self.pacer
                .spend(account_id, cost::LIST_THREADS, Priority::Later)
                .await;
            let list = self
                .with_token(account_id, |token| {
                    let (gmail, query) = (self.gmail.clone(), query.clone());
                    async move { gmail.list_threads(&token, &query).await }
                })
                .await?;
            for reference in list.threads {
                if !ids.contains(&reference.id) {
                    ids.push(reference.id);
                }
            }
        }
        let mut threads = Vec::with_capacity(ids.len());
        for id in ids {
            self.pacer
                .spend(account_id, cost::THREAD_ROW, Priority::Later)
                .await;
            let thread = self
                .with_token(account_id, |token| {
                    let (gmail, id) = (self.gmail.clone(), id.clone());
                    async move { gmail.thread(&token, &id, ThreadFormat::Metadata).await }
                })
                .await;
            // One that cannot be read only means fewer names to offer.
            threads.extend(thread.ok());
        }
        let threads = Arc::new(threads);
        self.lock_correspondence()
            .insert(account_id, (Instant::now(), Arc::clone(&threads)));
        Ok(threads)
    }

    fn lock_correspondence(&self) -> std::sync::MutexGuard<'_, Correspondence> {
        self.correspondence
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_summaries(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<ThreadKey, (String, ThreadSummary)>> {
        self.summaries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The row built earlier, if the conversation has not changed since.
    fn known_summary(&self, account_id: i64, reference: &ThreadRef) -> Option<ThreadSummary> {
        if reference.history_id.is_empty() {
            return None;
        }
        self.lock_summaries()
            .get(&(account_id, reference.id.clone()))
            .filter(|(history, _)| *history == reference.history_id)
            .map(|(_, summary)| summary.clone())
    }

    fn keep_summary(&self, reference: &ThreadRef, summary: &ThreadSummary) {
        if reference.history_id.is_empty() {
            return;
        }
        let mut summaries = self.lock_summaries();
        if summaries.len() >= CACHED_SUMMARIES {
            summaries.clear();
        }
        summaries.insert(
            (summary.account_id, summary.id.clone()),
            (reference.history_id.clone(), summary.clone()),
        );
    }

    fn lock_cache(&self) -> std::sync::MutexGuard<'_, VecDeque<(ThreadKey, Thread)>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cached(&self, key: &ThreadKey) -> Option<Thread> {
        let mut cache = self.lock_cache();
        let index = cache.iter().position(|(k, _)| k == key)?;
        let entry = cache.remove(index)?;
        let thread = entry.1.clone();
        cache.push_back(entry);
        Some(thread)
    }

    fn remember(&self, key: ThreadKey, thread: Thread) {
        let mut cache = self.lock_cache();
        cache.retain(|(k, _)| *k != key);
        cache.push_back((key, thread));
        while cache.len() > CACHED_THREADS {
            cache.pop_front();
        }
    }
}

/// The words of every message, for the local copy. Nothing here is logged.
fn thread_text(thread: &Thread) -> String {
    let mut text = String::new();
    for message in &thread.messages {
        let content = parse::content(&message.payload);
        let words = match (&content.text, &content.html) {
            (Some(text), _) => text.clone(),
            (None, Some(html)) => compose::html_to_text(html),
            (None, None) => unescape(&message.snippet),
        };
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&words);
    }
    text
}

fn date_ms(message: &Message) -> i64 {
    message.internal_date.parse().unwrap_or(0)
}

fn has_label(message: &Message, label: &str) -> bool {
    message.label_ids.iter().any(|l| l == label)
}

fn from_address(message: &Message) -> parse::Address {
    parse::header(&message.payload, "From")
        .and_then(|v| parse::addresses(&v).into_iter().next())
        .unwrap_or(parse::Address {
            name: String::new(),
            email: String::new(),
        })
}

fn subject_of(thread: &Thread) -> String {
    thread
        .messages
        .first()
        .and_then(|m| parse::header(&m.payload, "Subject"))
        .unwrap_or_default()
}

/// Gmail snippets arrive HTML-escaped.
fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Every label id on any message, each once.
fn labels_of(thread: &Thread) -> Vec<String> {
    let mut labels: Vec<String> = thread
        .messages
        .iter()
        .flat_map(|m| m.label_ids.iter().cloned())
        .collect();
    labels.sort();
    labels.dedup();
    labels
}

/// `None` for a thread without messages.
fn summarize(account_id: i64, thread: &Thread, snippet: &str) -> Option<ThreadSummary> {
    let last = thread.messages.last()?;
    let mut senders: Vec<String> = Vec::new();
    for message in &thread.messages {
        let from = from_address(message);
        let shown = if from.name.is_empty() {
            from.email
        } else {
            from.name
        };
        if !senders.contains(&shown) {
            senders.push(shown);
        }
    }
    let snippet = if snippet.is_empty() {
        &last.snippet
    } else {
        snippet
    };
    Some(ThreadSummary {
        account_id,
        id: thread.id.clone(),
        senders,
        subject: subject_of(thread),
        snippet: unescape(snippet),
        date_ms: date_ms(last),
        unread: thread.messages.iter().any(|m| has_label(m, "UNREAD")),
        starred: thread.messages.iter().any(|m| has_label(m, "STARRED")),
        message_count: u32::try_from(thread.messages.len()).unwrap_or(u32::MAX),
        labels: labels_of(thread),
    })
}

fn view(
    account_id: i64,
    thread: &Thread,
    show_images_for: &[String],
    all_images: bool,
) -> ThreadView {
    let messages = thread
        .messages
        .iter()
        .map(|m| {
            let content = parse::content(&m.payload);
            let spam = has_label(m, "SPAM");
            // Spam never loads images, whatever was asked or set.
            let allow = !spam && (all_images || show_images_for.contains(&m.id));
            let body = match (&content.html, &content.text) {
                (Some(html), _) if spam => sanitize::spam_html(html),
                (Some(html), _) => sanitize::html(html, allow),
                (None, Some(text)) => sanitize::plain_text(text),
                (None, None) => sanitize::plain_text(&unescape(&m.snippet)),
            };
            let list = |name: &str| {
                parse::header(&m.payload, name)
                    .map(|v| parse::addresses(&v))
                    .unwrap_or_default()
            };
            MessageView {
                id: m.id.clone(),
                from: from_address(m),
                to: list("To"),
                cc: list("Cc"),
                date_ms: date_ms(m),
                unread: has_label(m, "UNREAD"),
                spam,
                html: body.html,
                blocked_remote_images: body.blocked_remote_images,
                images_allowed: allow,
                draft: has_label(m, "DRAFT"),
                attachments: content.attachments,
            }
        })
        .collect();
    let any = |label: &str| thread.messages.iter().any(|m| has_label(m, label));
    ThreadView {
        account_id,
        id: thread.id.clone(),
        subject: subject_of(thread),
        messages,
        unread: any("UNREAD"),
        starred: any("STARRED"),
        in_inbox: any("INBOX"),
        spam: any("SPAM"),
        trashed: any("TRASH"),
        labels: labels_of(thread),
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
