//! Reading mail. Everything is keyed by `account_id`, kept **in memory only**
//! (OPEN_QUESTIONS.md §13), and one account's failure never hides another's mail.

pub mod parse;
pub mod sanitize;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::accounts::repository::{Account, AccountStatus};
use crate::accounts::service::AccountService;
use crate::error::{AppError, ErrorCode};
use crate::gmail::model::{Message, Thread};
use crate::gmail::{GmailClient, ListQuery, ThreadFormat};
use crate::secrets::Secret;

const PAGE_SIZE: u32 = 25;
const CONCURRENT_REQUESTS: usize = 5;
const CACHED_THREADS: usize = 50;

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
    pub attachments: Vec<parse::Attachment>,
}

#[derive(Debug, Clone)]
pub struct ThreadView {
    pub account_id: i64,
    pub id: String,
    pub subject: String,
    pub messages: Vec<MessageView>,
}

#[derive(Debug, Clone)]
pub struct LabelView {
    pub account_id: i64,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct MailboxInfo {
    pub inbox_unread: u32,
    /// Only filled for a single account: label ids are per account.
    pub labels: Vec<LabelView>,
    pub failures: Vec<Failure>,
}

type ThreadKey = (i64, String);

pub struct MailService {
    accounts: Arc<AccountService>,
    gmail: GmailClient,
    /// Most recently used last. Raw messages, so images can be re-filtered
    /// without downloading again.
    cache: Mutex<VecDeque<(ThreadKey, Thread)>>,
}

impl MailService {
    pub fn new(accounts: Arc<AccountService>, gmail: GmailClient) -> Self {
        Self {
            accounts,
            gmail,
            cache: Mutex::default(),
        }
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
                Err(e) => page.failures.push(Failure {
                    account_id,
                    code: e.code(),
                }),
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

    async fn list_account(
        self: &Arc<Self>,
        account_id: i64,
        query: ListQuery,
    ) -> Result<(Vec<ThreadSummary>, Option<String>), AppError> {
        let list = self
            .with_token(account_id, |token| {
                let (gmail, query) = (self.gmail.clone(), query.clone());
                async move { gmail.list_threads(&token, &query).await }
            })
            .await?;

        let limit = Arc::new(Semaphore::new(CONCURRENT_REQUESTS));
        let mut tasks = JoinSet::new();
        for reference in list.threads {
            let service = Arc::clone(self);
            let limit = Arc::clone(&limit);
            tasks.spawn(async move {
                let _permit = limit
                    .acquire_owned()
                    .await
                    .map_err(|e| AppError::Internal(format!("limiter: {e}")))?;
                let thread = service
                    .with_token(account_id, |token| {
                        let (gmail, id) = (service.gmail.clone(), reference.id.clone());
                        async move { gmail.thread(&token, &id, ThreadFormat::Metadata).await }
                    })
                    .await?;
                Ok::<_, AppError>(summarize(account_id, &thread, &reference.snippet))
            });
        }
        let mut threads = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            let summary = joined.map_err(|e| AppError::Internal(format!("thread task: {e}")))??;
            threads.extend(summary);
        }
        Ok((threads, list.next_page_token))
    }

    pub async fn thread(
        &self,
        account_id: i64,
        thread_id: &str,
        show_images_for: &[String],
        refresh: bool,
    ) -> Result<ThreadView, AppError> {
        // Fails for removed accounts even if something is still cached.
        self.targets(Scope::Account(account_id)).await?;
        let key = (account_id, thread_id.to_owned());
        let cached = if refresh { None } else { self.cached(&key) };
        let thread = match cached {
            Some(thread) => thread,
            None => {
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
        Ok(view(account_id, &thread, show_images_for))
    }

    pub async fn info(&self, scope: Scope) -> Result<MailboxInfo, AppError> {
        let (accounts, failures) = self.targets(scope).await?;
        let mut info = MailboxInfo {
            failures,
            ..MailboxInfo::default()
        };
        for account in accounts {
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

    /// Drops everything held for a removed account.
    pub fn forget(&self, account_id: i64) {
        self.lock_cache().retain(|((id, _), _)| *id != account_id);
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
    })
}

fn view(account_id: i64, thread: &Thread, show_images_for: &[String]) -> ThreadView {
    let messages = thread
        .messages
        .iter()
        .map(|m| {
            let content = parse::content(&m.payload);
            let spam = has_label(m, "SPAM");
            let allow = show_images_for.contains(&m.id);
            let body = match (&content.html, &content.text) {
                // Spam ignores any request for images.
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
                attachments: content.attachments,
            }
        })
        .collect();
    ThreadView {
        account_id,
        id: thread.id.clone(),
        subject: subject_of(thread),
        messages,
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
