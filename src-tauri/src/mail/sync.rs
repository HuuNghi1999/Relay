//! Background sync (M6). Once a minute (by default) each active account is
//! asked what changed since the last answer, using Gmail's History API. There
//! is no server of ours that Gmail could push to, so this is polling.
//!
//! * Accounts are independent: one failing, expired or rate limited only
//!   backs off that account.
//! * The first answer for an account is a baseline. Mail that was already
//!   there is never announced.
//! * A message is announced once, even if Gmail repeats it in its history.
//! * When Gmail no longer has history that old (it keeps about a week), the
//!   account starts over from a new baseline and the lists are refreshed.
//! * Nothing from mail is logged. Only the kind of failure is.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use tokio::sync::Notify;
use tokio::task::JoinSet;

use super::pacer::{Priority, cost};
use super::{MailService, from_address, subject_of};
use crate::accounts::repository::{Account, AccountStatus};
use crate::db::Db;
use crate::error::AppError;
use crate::gmail::ThreadFormat;
use crate::gmail::model::HistoryPage;
use crate::settings::{self, NotifyMode};

/// Message ids remembered per account, so a repeated one is not announced twice.
const SEEN: usize = 500;
/// History pages read in one pass. Beyond this the account starts over.
const MAX_PAGES: usize = 20;
/// Conversations looked up for one announcement; more are only counted.
const MAX_ANNOUNCED: usize = 5;
const MAX_BACKOFF: Duration = Duration::from_secs(600);
const BASE_BACKOFF: Duration = Duration::from_secs(30);
/// Waiting is done in slices so a computer waking from sleep notices at once.
const SLICE: Duration = Duration::from_secs(5);

/// One announced message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewItem {
    pub thread_id: String,
    pub sender: String,
    pub subject: String,
}

/// What to tell the user about one account's new mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub account_id: i64,
    pub account_email: String,
    /// Up to `MAX_ANNOUNCED` of them.
    pub items: Vec<NewItem>,
    /// All new messages, which can be more than `items`.
    pub total: usize,
}

/// Where results go. The app shows toasts and refreshes windows; tests record.
pub trait Sink: Send + Sync {
    /// Something changed for the account; `new_mail` when messages arrived.
    fn changed(&self, account_id: i64, new_mail: bool);
    fn announce(&self, notice: Notice);
    /// A pass over the accounts ended: how many were asked, and how many are
    /// failing or waiting before the next try.
    fn checked(&self, accounts: usize, failing: usize);
    /// Unread Inbox conversations across All Inboxes, when it may have changed.
    fn unread(&self, count: u32);
}

/// What one pass over the history found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Delta {
    /// (conversation, message) that could be announced.
    pub new_mail: Vec<(String, String)>,
    /// Every conversation that changed in any way.
    pub touched: BTreeSet<String>,
}

/// Mail worth a notification: unread, in the Inbox, and of the kind Gmail
/// itself would notify for. Promotions, Social, Updates and Forums are not.
pub fn announceable(labels: &[String]) -> bool {
    let has = |wanted: &str| labels.iter().any(|l| l == wanted);
    has("INBOX")
        && has("UNREAD")
        && !["SPAM", "TRASH", "DRAFT", "SENT"].iter().any(|l| has(l))
        && !labels
            .iter()
            .any(|l| l.starts_with("CATEGORY_") && l != "CATEGORY_PERSONAL")
}

pub fn digest(pages: &[HistoryPage]) -> Delta {
    let mut delta = Delta::default();
    let mut seen = HashSet::new();
    for record in pages.iter().flat_map(|p| &p.history) {
        for added in &record.messages_added {
            let message = &added.message;
            delta.touched.insert(message.thread_id.clone());
            if announceable(&message.label_ids) && seen.insert(message.id.clone()) {
                delta
                    .new_mail
                    .push((message.thread_id.clone(), message.id.clone()));
            }
        }
        for other in record
            .messages_deleted
            .iter()
            .chain(&record.labels_added)
            .chain(&record.labels_removed)
        {
            delta.touched.insert(other.message.thread_id.clone());
        }
    }
    delta
}

#[derive(Default)]
struct AccountState {
    history_id: Option<String>,
    seen: VecDeque<String>,
    failures: u32,
    retry_at: Option<SystemTime>,
    /// Unread Inbox conversations, and whether that needs reading again.
    unread: Option<u32>,
    stale: bool,
}

impl AccountState {
    fn remember(&mut self, message_id: &str) {
        self.seen.push_back(message_id.to_owned());
        while self.seen.len() > SEEN {
            self.seen.pop_front();
        }
    }
}

#[derive(Default)]
struct Outcome {
    changed: bool,
    new_mail: bool,
}

pub struct SyncEngine {
    service: Arc<MailService>,
    sink: Arc<dyn Sink>,
    states: Mutex<HashMap<i64, AccountState>>,
    nudge: Notify,
    /// The unread count last shown.
    shown: Mutex<Option<u32>>,
}

impl SyncEngine {
    pub fn new(service: Arc<MailService>, sink: Arc<dyn Sink>) -> Arc<Self> {
        Arc::new(Self {
            service,
            sink,
            states: Mutex::default(),
            nudge: Notify::new(),
            shown: Mutex::default(),
        })
    }

    /// Checks soon instead of waiting for the timer: the window gained focus,
    /// or the network came back.
    pub fn sync_now(&self) {
        self.nudge.notify_one();
    }

    /// Runs until the app exits. Settings are read again every pass.
    pub async fn run(self: Arc<Self>, db: Db) {
        loop {
            let prefs = db.run(|c| settings::load(c)).await.unwrap_or_default();
            self.round(prefs.notifications != NotifyMode::Off).await;
            self.wait(Duration::from_secs(u64::from(prefs.sync_interval_seconds)))
                .await;
        }
    }

    async fn wait(&self, interval: Duration) {
        let deadline = SystemTime::now() + interval;
        loop {
            let left = deadline
                .duration_since(SystemTime::now())
                .unwrap_or_default();
            if left.is_zero() {
                return;
            }
            tokio::select! {
                () = self.nudge.notified() => return,
                () = tokio::time::sleep(left.min(SLICE)) => {}
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, AccountState>> {
        self.states.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One pass over every active account, each on its own.
    pub async fn round(self: &Arc<Self>, announce: bool) {
        let Ok(accounts) = self.service.accounts.list().await else {
            return;
        };
        let active: Vec<Account> = accounts
            .into_iter()
            .filter(|a| a.status == AccountStatus::Active)
            .collect();
        // Removed or signed-out accounts forget where they were.
        self.lock()
            .retain(|id, _| active.iter().any(|a| a.id == *id));
        let total = active.len();
        let in_all: Vec<i64> = active
            .iter()
            .filter(|a| a.include_in_all_inboxes)
            .map(|a| a.id)
            .collect();
        let mut tasks = JoinSet::new();
        for account in active {
            let engine = Arc::clone(self);
            tasks.spawn(async move { engine.sync_account(&account, announce).await });
        }
        let mut failing = 0;
        while let Some(done) = tasks.join_next().await {
            // A task that panicked counts as failing too.
            failing += usize::from(!done.unwrap_or(false));
        }
        self.sink.checked(total, failing);
        self.show_unread(&in_all);
    }

    /// Adds up what each account last reported, as All Inboxes does. An account
    /// that is failing keeps its last number.
    fn show_unread(&self, in_all: &[i64]) {
        let counts: Vec<u32> = {
            let states = self.lock();
            in_all
                .iter()
                .filter_map(|id| states.get(id).and_then(|s| s.unread))
                .collect()
        };
        // Accounts that never answered say nothing about what is unread.
        if counts.is_empty() && !in_all.is_empty() {
            return;
        }
        let total = counts.into_iter().sum();
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown != Some(total) {
            *shown = Some(total);
            self.sink.unread(total);
        }
    }

    /// Reads the account's unread count again after a change.
    async fn count_unread(&self, account_id: i64, state: &mut AccountState) {
        let service = &self.service;
        service
            .pacer
            .spend(account_id, cost::LABELS, Priority::Later)
            .await;
        let inbox = service
            .with_token(account_id, |token| {
                let gmail = service.gmail.clone();
                async move { gmail.label(&token, "INBOX").await }
            })
            .await;
        // A failure leaves it stale, so the next pass asks again.
        if let Ok(label) = inbox {
            state.unread = Some(label.threads_unread);
            state.stale = false;
        }
    }

    /// Whether the account is in good order after this pass.
    async fn sync_account(&self, account: &Account, announce: bool) -> bool {
        let mut state = self.lock().remove(&account.id).unwrap_or_default();
        if state.retry_at.is_some_and(|at| at > SystemTime::now()) {
            self.lock().insert(account.id, state);
            return false;
        }
        let ok = match self.tick(account, &mut state, announce).await {
            Ok(outcome) => {
                state.failures = 0;
                state.retry_at = None;
                if outcome.changed {
                    self.sink.changed(account.id, outcome.new_mail);
                }
                state.stale |= outcome.changed;
                if state.stale || state.unread.is_none() {
                    self.count_unread(account.id, &mut state).await;
                }
                true
            }
            Err(e) => {
                state.failures = state.failures.saturating_add(1);
                let wait =
                    (BASE_BACKOFF * 2_u32.saturating_pow(state.failures.min(5))).min(MAX_BACKOFF);
                state.retry_at = Some(SystemTime::now() + wait);
                // The kind only: details can hold more than is safe to log.
                #[cfg(debug_assertions)]
                eprintln!("sync failed for account {}: {:?}", account.id, e.code());
                let _ = e;
                false
            }
        };
        self.lock().insert(account.id, state);
        ok
    }

    async fn tick(
        &self,
        account: &Account,
        state: &mut AccountState,
        announce: bool,
    ) -> Result<Outcome, AppError> {
        let service = &self.service;
        let Some(start) = state.history_id.clone() else {
            state.history_id = Some(self.baseline(account.id).await?);
            return Ok(Outcome::default());
        };

        let mut pages = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            service
                .pacer
                .spend(account.id, cost::HISTORY, Priority::Later)
                .await;
            let answer = service
                .with_token(account.id, |token| {
                    let (gmail, start, page) =
                        (service.gmail.clone(), start.clone(), page_token.clone());
                    async move { gmail.history(&token, &start, page.as_deref()).await }
                })
                .await?;
            let Some(page) = answer else {
                // Too old: start over, and have the lists read again.
                state.history_id = Some(self.baseline(account.id).await?);
                return Ok(Outcome {
                    changed: true,
                    new_mail: false,
                });
            };
            page_token = page.next_page_token.clone();
            pages.push(page);
            if page_token.is_none() {
                break;
            }
            if pages.len() >= MAX_PAGES {
                state.history_id = Some(self.baseline(account.id).await?);
                return Ok(Outcome {
                    changed: true,
                    new_mail: false,
                });
            }
        }
        if let Some(latest) = pages.last().map(|p| p.history_id.clone())
            && !latest.is_empty()
        {
            state.history_id = Some(latest);
        }

        let delta = digest(&pages);
        for thread in &delta.touched {
            service.changed_thread(account.id, Some(thread));
        }
        let fresh: Vec<&(String, String)> = delta
            .new_mail
            .iter()
            .filter(|(_, message)| !state.seen.contains(message))
            .collect();
        for (thread, message) in &fresh {
            state.remember(message);
            // New mail in it makes it count again.
            service.settle(account.id, thread, false);
        }
        let new_mail = !fresh.is_empty();
        // Development builds only: counts, never mail.
        #[cfg(debug_assertions)]
        eprintln!(
            "sync account {}: {} changed, {} new unread, {} already announced, announce={announce}",
            account.id,
            delta.touched.len(),
            fresh.len(),
            delta.new_mail.len() - fresh.len(),
        );
        if new_mail && announce {
            let notice = self
                .describe(
                    account,
                    &fresh.iter().map(|p| (*p).clone()).collect::<Vec<_>>(),
                )
                .await;
            if let Some(notice) = notice {
                self.sink.announce(notice);
            }
        }
        Ok(Outcome {
            changed: !delta.touched.is_empty(),
            new_mail,
        })
    }

    async fn baseline(&self, account_id: i64) -> Result<String, AppError> {
        let service = &self.service;
        service
            .pacer
            .spend(account_id, cost::HISTORY, Priority::Later)
            .await;
        let profile = service
            .with_token(account_id, |token| {
                let gmail = service.gmail.clone();
                async move { gmail.profile(&token).await }
            })
            .await?;
        if profile.history_id.is_empty() {
            return Err(AppError::Google("no history id".into()));
        }
        Ok(profile.history_id)
    }

    /// Who the new mail is from and about, for up to a few conversations. A
    /// message that was read or moved in the meantime is not announced.
    async fn describe(&self, account: &Account, fresh: &[(String, String)]) -> Option<Notice> {
        let service = &self.service;
        let mut items = Vec::new();
        let mut total = 0;
        let mut looked: HashSet<&str> = HashSet::new();
        for (thread_id, message_id) in fresh {
            if items.len() >= MAX_ANNOUNCED {
                // Not looked up, only counted.
                total += 1;
                continue;
            }
            if !looked.insert(thread_id) {
                total += 1;
                continue;
            }
            service
                .pacer
                .spend(account.id, cost::THREAD_ROW, Priority::Later)
                .await;
            let thread = service
                .with_token(account.id, |token| {
                    let (gmail, id) = (service.gmail.clone(), thread_id.clone());
                    async move { gmail.thread(&token, &id, ThreadFormat::Metadata).await }
                })
                .await
                .ok()?;
            let Some(message) = thread.messages.iter().find(|m| m.id == *message_id) else {
                continue;
            };
            if !announceable(&message.label_ids) {
                continue;
            }
            let from = from_address(message);
            let sender = if from.name.is_empty() {
                from.email
            } else {
                from.name
            };
            total += 1;
            items.push(NewItem {
                thread_id: thread_id.clone(),
                sender,
                subject: subject_of(&thread),
            });
        }
        (total > 0).then(|| Notice {
            account_id: account.id,
            account_email: account.email.clone(),
            items,
            total,
        })
    }

    #[cfg(test)]
    pub fn start_from(&self, account_id: i64, history_id: &str) {
        self.lock().entry(account_id).or_default().history_id = Some(history_id.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gmail::model::{ChangedMessage, HistoryMessage, HistoryRecord};

    fn labels(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| (*s).to_owned()).collect()
    }

    fn added(thread: &str, id: &str, l: &[&str]) -> HistoryMessage {
        HistoryMessage {
            message: ChangedMessage {
                id: id.into(),
                thread_id: thread.into(),
                label_ids: labels(l),
            },
        }
    }

    #[test]
    fn only_unread_inbox_mail_of_the_main_kind_is_announced() {
        assert!(announceable(&labels(&["INBOX", "UNREAD"])));
        assert!(announceable(&labels(&[
            "INBOX",
            "UNREAD",
            "CATEGORY_PERSONAL",
            "IMPORTANT"
        ])));
        for other in [
            &["INBOX"][..],
            &["UNREAD"],
            &["INBOX", "UNREAD", "SPAM"],
            &["INBOX", "UNREAD", "TRASH"],
            &["INBOX", "UNREAD", "DRAFT"],
            &["INBOX", "UNREAD", "SENT"],
            &["INBOX", "UNREAD", "CATEGORY_PROMOTIONS"],
            &["INBOX", "UNREAD", "CATEGORY_SOCIAL"],
            &["INBOX", "UNREAD", "CATEGORY_UPDATES"],
            &["INBOX", "UNREAD", "CATEGORY_FORUMS"],
        ] {
            assert!(!announceable(&labels(other)), "{other:?}");
        }
    }

    #[test]
    fn the_history_is_read_for_new_mail_and_for_every_changed_conversation() {
        let page = HistoryPage {
            history: vec![
                HistoryRecord {
                    messages_added: vec![
                        added("t1", "m1", &["INBOX", "UNREAD"]),
                        added("t2", "m2", &["INBOX", "UNREAD", "CATEGORY_PROMOTIONS"]),
                    ],
                    ..HistoryRecord::default()
                },
                HistoryRecord {
                    // The same message again, as Gmail sometimes does.
                    messages_added: vec![added("t1", "m1", &["INBOX", "UNREAD"])],
                    labels_removed: vec![added("t3", "m3", &["INBOX"])],
                    messages_deleted: vec![added("t4", "m4", &[])],
                    ..HistoryRecord::default()
                },
            ],
            ..HistoryPage::default()
        };
        let delta = digest(&[page]);
        assert_eq!(delta.new_mail, [("t1".to_owned(), "m1".to_owned())]);
        assert_eq!(
            delta.touched.into_iter().collect::<Vec<_>>(),
            ["t1", "t2", "t3", "t4"]
        );
    }

    #[test]
    fn an_empty_history_changes_nothing() {
        assert_eq!(digest(&[HistoryPage::default()]), Delta::default());
        assert_eq!(digest(&[]), Delta::default());
    }

    #[test]
    fn only_the_newest_messages_the_engine_remembers_are_kept() {
        let mut state = AccountState::default();
        for i in 0..SEEN + 10 {
            state.remember(&format!("m{i}"));
        }
        assert_eq!(state.seen.len(), SEEN);
        assert!(!state.seen.contains(&"m0".to_owned()));
        assert!(state.seen.contains(&format!("m{}", SEEN + 9)));
    }
}
