//! Keeps each account's Gmail requests inside the per-minute allowance, so
//! heavy browsing waits instead of being refused.
//!
//! Google allows 6,000 quota units per user per minute. Only what Relay sends
//! in this run is counted, so the client's retry still handles a refusal.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

/// Quota units charged by Google for each request Relay makes.
pub mod cost {
    pub const LABELS: u32 = 1;
    /// Asking what changed, or where the history stands. Assumed, like `SEND`.
    pub const HISTORY: u32 = 2;
    pub const LIST_THREADS: u32 = 10;
    pub const THREAD_ROW: u32 = 40;
    pub const THREAD_FULL: u32 = 120;
    /// Label and Trash changes. Assumed no dearer than reading a row.
    pub const CHANGE: u32 = 40;
    pub const SEND: u32 = 100;
    /// Saving, listing or deleting a draft. Assumed, like `SEND`.
    pub const DRAFT: u32 = 40;
    /// Downloading one attachment. Assumed, like `SEND`.
    pub const ATTACHMENT: u32 = 40;
}

const WINDOW: Duration = Duration::from_secs(60);
/// A margin below Google's 6,000.
const LIMIT: u32 = 5_600;
/// Less urgent work stops here, leaving room for what the user is looking at.
const BACKGROUND_LIMIT: u32 = 4_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// The user asked for exactly this, such as opening a conversation.
    Now,
    /// Part of a list. Urgent only while it is the account's newest list.
    List(u64),
    /// Nice to have, such as the numbers on tabs.
    Later,
}

#[derive(Default)]
struct Usage {
    spent: VecDeque<(Instant, u32)>,
    newest_list: u64,
}

pub struct Pacer {
    window: Duration,
    limit: u32,
    background_limit: u32,
    accounts: Mutex<HashMap<i64, Usage>>,
}

impl Default for Pacer {
    fn default() -> Self {
        Self::new(WINDOW, LIMIT, BACKGROUND_LIMIT)
    }
}

impl Pacer {
    fn new(window: Duration, limit: u32, background_limit: u32) -> Self {
        Self {
            window,
            limit,
            background_limit,
            accounts: Mutex::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Usage>> {
        self.accounts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a new list for the account; earlier ones become less urgent.
    pub fn new_list(&self, account_id: i64) -> Priority {
        let mut accounts = self.lock();
        let usage = accounts.entry(account_id).or_default();
        usage.newest_list += 1;
        Priority::List(usage.newest_list)
    }

    /// Waits until `units` fit in the allowance, then counts them as used.
    pub async fn spend(&self, account_id: i64, units: u32, priority: Priority) {
        loop {
            let wait = {
                let mut accounts = self.lock();
                let usage = accounts.entry(account_id).or_default();
                let now = Instant::now();
                while usage
                    .spent
                    .front()
                    .is_some_and(|(at, _)| now.duration_since(*at) >= self.window)
                {
                    usage.spent.pop_front();
                }
                let urgent = match priority {
                    Priority::Now => true,
                    Priority::List(list) => list == usage.newest_list,
                    Priority::Later => false,
                };
                let limit = if urgent {
                    self.limit
                } else {
                    self.background_limit
                };
                let used: u32 = usage.spent.iter().map(|(_, units)| units).sum();
                match usage.spent.front() {
                    Some((oldest, _)) if used + units > limit => {
                        self.window.saturating_sub(now.duration_since(*oldest))
                    }
                    _ => {
                        usage.spent.push_back((now, units));
                        return;
                    }
                }
            };
            // Short naps, so a change in urgency is noticed.
            tokio::time::sleep(wait.min(self.window / 60)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(300);

    fn pacer() -> Pacer {
        Pacer::new(SHORT, 100, 60)
    }

    /// Whether the request may go out without waiting for the window to move.
    async fn goes_now(pacer: &Pacer, account: i64, units: u32, priority: Priority) -> bool {
        tokio::time::timeout(SHORT / 6, pacer.spend(account, units, priority))
            .await
            .is_ok()
    }

    #[tokio::test]
    async fn waits_for_the_window_instead_of_exceeding_the_limit() {
        let p = pacer();
        let start = Instant::now();
        p.spend(1, 100, Priority::Now).await;
        p.spend(1, 10, Priority::Now).await;
        assert!(start.elapsed() >= SHORT);
    }

    #[tokio::test]
    async fn each_account_has_its_own_allowance() {
        let p = pacer();
        p.spend(1, 100, Priority::Now).await;
        assert!(goes_now(&p, 2, 100, Priority::Now).await);
    }

    #[tokio::test]
    async fn less_urgent_work_leaves_room_for_the_current_list() {
        let p = pacer();
        let old = p.new_list(1);
        p.spend(1, 60, old).await;
        assert!(!goes_now(&p, 1, 10, Priority::Later).await);

        // The user moved on: the old list now waits, the new one does not.
        let new = p.new_list(1);
        assert!(!goes_now(&p, 1, 10, old).await);
        assert!(goes_now(&p, 1, 10, new).await);
        assert!(goes_now(&p, 1, 10, Priority::Now).await);
    }

    #[tokio::test]
    async fn one_request_larger_than_the_limit_still_goes_out() {
        let p = pacer();
        assert!(goes_now(&p, 1, 500, Priority::Later).await);
    }
}
