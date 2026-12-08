//! Changes the user can make to a conversation. All of them can be undone;
//! nothing here deletes permanently.

use serde::Deserialize;
use ts_rs::TS;

use crate::gmail::model::{Message, Thread};
use crate::settings::InboxCategory;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ThreadAction {
    MarkRead,
    MarkUnread,
    Star,
    Unstar,
    Archive,
    MoveToInbox,
    ReportSpam,
    NotSpam,
    Trash,
    Untrash,
}

impl ThreadAction {
    /// Labels to add and to remove. `None` for the two Trash operations, which
    /// have their own Gmail endpoints.
    pub fn labels(self) -> Option<(&'static [&'static str], &'static [&'static str])> {
        Some(match self {
            Self::MarkRead => (&[], &["UNREAD"]),
            Self::MarkUnread => (&["UNREAD"], &[]),
            Self::Star => (&["STARRED"], &[]),
            Self::Unstar => (&[], &["STARRED"]),
            Self::Archive => (&[], &["INBOX"]),
            Self::MoveToInbox => (&["INBOX"], &[]),
            Self::ReportSpam => (&["SPAM"], &["INBOX"]),
            Self::NotSpam => (&["INBOX"], &["SPAM"]),
            Self::Trash | Self::Untrash => return None,
        })
    }
}

/// Gmail's label for each Inbox tab.
pub fn category_label(category: InboxCategory) -> &'static str {
    match category {
        InboxCategory::Primary => "CATEGORY_PERSONAL",
        InboxCategory::Promotions => "CATEGORY_PROMOTIONS",
        InboxCategory::Social => "CATEGORY_SOCIAL",
        InboxCategory::Updates => "CATEGORY_UPDATES",
        InboxCategory::Forums => "CATEGORY_FORUMS",
    }
}

/// Labels to add and remove so a conversation is in exactly one category.
pub fn category_change(to: InboxCategory) -> (Vec<&'static str>, Vec<&'static str>) {
    let others = std::iter::once(InboxCategory::Primary)
        .chain(InboxCategory::OPTIONAL)
        .filter(|c| *c != to)
        .map(category_label)
        .collect();
    (vec![category_label(to)], others)
}

/// Labels Gmail manages. They change only through the actions above.
pub fn is_system_label(id: &str) -> bool {
    matches!(
        id,
        "INBOX" | "SPAM" | "TRASH" | "UNREAD" | "STARRED" | "IMPORTANT" | "SENT" | "DRAFT" | "CHAT"
    ) || id.starts_with("CATEGORY_")
}

/// Mirrors a label change onto a cached message.
fn relabel(message: &mut Message, add: &[&str], remove: &[&str]) {
    message.label_ids.retain(|l| !remove.contains(&l.as_str()));
    for label in add {
        if !message.label_ids.iter().any(|l| l == label) {
            message.label_ids.push((*label).to_owned());
        }
    }
}

/// Mirrors a change onto a cached conversation, or onto one of its messages.
pub fn apply(thread: &mut Thread, only: Option<&str>, add: &[&str], remove: &[&str]) {
    thread
        .messages
        .iter_mut()
        .filter(|m| only.is_none_or(|id| m.id == id))
        .for_each(|m| relabel(m, add, remove));
}
