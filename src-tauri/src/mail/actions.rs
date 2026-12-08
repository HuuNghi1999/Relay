//! Changes the user can make to a conversation. All of them can be undone;
//! nothing here deletes permanently.

use serde::Deserialize;
use ts_rs::TS;

use crate::gmail::model::{Message, Thread};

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
