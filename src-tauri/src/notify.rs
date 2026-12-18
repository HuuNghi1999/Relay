//! What the app does with the news from background sync: refreshes its
//! windows and shows Windows toasts. Nothing here logs mail content.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::db::Db;
use crate::mail::sync::{Notice, Sink};
use crate::settings::{self, NotifyMode};

pub const CHANGED_EVENT: &str = "mail://changed";
pub const OPEN_EVENT: &str = "mail://open";
pub const SYNC_EVENT: &str = "mail://sync";

/// Where background sync stands, sent after every pass.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncStatus {
    /// When the pass ended, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub checked_at_ms: i64,
    pub accounts: u32,
    /// Accounts that failed or are waiting to be tried again.
    pub failing: u32,
}

/// Sent to the windows when an account's mail changed.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailChanged {
    #[ts(type = "number")]
    pub account_id: i64,
    /// Messages arrived, so open lists should be read again.
    pub new_mail: bool,
}

/// Sent when a notification was clicked.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MailOpen {
    #[ts(type = "number")]
    pub account_id: i64,
    /// Null when the notification covered several conversations.
    pub thread_id: Option<String>,
}

pub struct TauriSink {
    app: AppHandle,
}

impl TauriSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Sink for TauriSink {
    fn changed(&self, account_id: i64, new_mail: bool) {
        let _ = self.app.emit(
            CHANGED_EVENT,
            MailChanged {
                account_id,
                new_mail,
            },
        );
    }

    fn checked(&self, accounts: usize, failing: usize) {
        let checked_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        let _ = self.app.emit(
            SYNC_EVENT,
            SyncStatus {
                checked_at_ms,
                accounts: u32::try_from(accounts).unwrap_or(u32::MAX),
                failing: u32::try_from(failing).unwrap_or(u32::MAX),
            },
        );
    }

    fn unread(&self, count: u32) {
        crate::lifecycle::set_unread(&self.app, count);
    }

    fn announce(&self, notice: Notice) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            let mode = match app.try_state::<Db>() {
                Some(db) => db
                    .run(|c| settings::load(c))
                    .await
                    .map(|s| s.notifications)
                    .unwrap_or(NotifyMode::Full),
                None => NotifyMode::Full,
            };
            if mode == NotifyMode::Off {
                #[cfg(debug_assertions)]
                eprintln!("toast skipped: notifications are off");
                return;
            }
            let text = text_of(&notice, mode);
            show(&app, &notice, &text);
        });
    }
}

/// The words of a toast.
#[derive(Debug, PartialEq, Eq)]
pub struct Text {
    pub title: String,
    pub line1: String,
    pub line2: String,
}

pub fn text_of(notice: &Notice, mode: NotifyMode) -> Text {
    let count = if notice.total == 1 {
        "1 new message".to_owned()
    } else {
        format!("{} new messages", notice.total)
    };
    match (mode, notice.items.as_slice()) {
        (NotifyMode::Full, [only]) if notice.total == 1 => Text {
            title: only.sender.clone(),
            line1: only.subject.clone(),
            line2: notice.account_email.clone(),
        },
        (NotifyMode::Full, items) if !items.is_empty() => Text {
            title: count,
            line1: items
                .iter()
                .take(2)
                .map(|i| format!("{}: {}", i.sender, i.subject))
                .collect::<Vec<_>>()
                .join("\n"),
            line2: notice.account_email.clone(),
        },
        _ => Text {
            title: "Relay".to_owned(),
            line1: count,
            line2: notice.account_email.clone(),
        },
    }
}

/// The conversation to open when the toast is clicked: only when it is one.
fn target(notice: &Notice) -> MailOpen {
    MailOpen {
        account_id: notice.account_id,
        thread_id: match notice.items.as_slice() {
            [only] if notice.total == 1 => Some(only.thread_id.clone()),
            _ => None,
        },
    }
}

fn open_window(app: &AppHandle, target: &MailOpen) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let _ = app.emit(OPEN_EVENT, target);
}

#[cfg(windows)]
fn show(app: &AppHandle, notice: &Notice, text: &Text) {
    use tauri_winrt_notification::Toast;

    // A program that is not installed has no toast identity of its own. A
    // development run registers one named "Relay" for the current Windows user
    // (the installer does this for an installed build, which uses ours).
    let id = dev_identity(&app.config().identifier);
    let (app, target) = (app.clone(), target(notice));
    let mut toast = Toast::new(&id).title(&text.title).text1(&text.line1);
    if !text.line2.is_empty() {
        toast = toast.text2(&text.line2);
    }
    // A failure to show only means no toast; the list still updates.
    let shown = toast
        .on_activated(move |_| {
            open_window(&app, &target);
            Ok(())
        })
        .show();
    #[cfg(debug_assertions)]
    eprintln!("toast shown: {}", shown.is_ok());
    #[cfg(not(debug_assertions))]
    let _ = shown;
}

/// Registers "<identifier>.dev" so toasts from a development run say "Relay"
/// and not "Windows PowerShell". Only touches the current user's registry.
#[cfg(all(windows, debug_assertions))]
fn dev_identity(identifier: &str) -> String {
    use std::os::windows::process::CommandExt;
    use std::sync::OnceLock;

    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let id = format!("{identifier}.dev");
        let key = format!(r"HKCU\Software\Classes\AppUserModelId\{id}");
        let icon = concat!(env!("CARGO_MANIFEST_DIR"), r"\icons\128x128.png");
        let set = |name: &str, value: &str| {
            std::process::Command::new("reg")
                .args(["add", &key, "/v", name, "/d", value, "/f"])
                .creation_flags(0x0800_0000) // no console window
                .output()
                .is_ok_and(|o| o.status.success())
        };
        if set("DisplayName", "Relay") && set("IconUri", icon) {
            id
        } else {
            tauri_winrt_notification::Toast::POWERSHELL_APP_ID.to_owned()
        }
    })
    .clone()
}

#[cfg(all(windows, not(debug_assertions)))]
fn dev_identity(identifier: &str) -> String {
    identifier.to_owned()
}

#[cfg(not(windows))]
fn show(_app: &AppHandle, _notice: &Notice, _text: &Text) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::sync::NewItem;

    fn notice(items: &[(&str, &str)], total: usize) -> Notice {
        Notice {
            account_id: 3,
            account_email: "me@example.test".into(),
            items: items
                .iter()
                .enumerate()
                .map(|(i, (sender, subject))| NewItem {
                    thread_id: format!("t{i}"),
                    sender: (*sender).into(),
                    subject: (*subject).into(),
                })
                .collect(),
            total,
        }
    }

    #[test]
    fn one_message_shows_sender_subject_and_account() {
        let text = text_of(&notice(&[("Sarah", "Invoice")], 1), NotifyMode::Full);
        assert_eq!(
            text,
            Text {
                title: "Sarah".into(),
                line1: "Invoice".into(),
                line2: "me@example.test".into()
            }
        );
    }

    #[test]
    fn several_messages_are_grouped_into_one_toast() {
        let text = text_of(
            &notice(&[("Sarah", "Invoice"), ("Bob", "Lunch"), ("Eve", "Hi")], 7),
            NotifyMode::Full,
        );
        assert_eq!(text.title, "7 new messages");
        assert_eq!(text.line1, "Sarah: Invoice\nBob: Lunch");
    }

    #[test]
    fn private_mode_says_neither_who_nor_what() {
        for count in [1, 4] {
            let text = text_of(&notice(&[("Sarah", "Invoice")], count), NotifyMode::Private);
            assert!(!format!("{text:?}").contains("Sarah"));
            assert!(!format!("{text:?}").contains("Invoice"));
            assert_eq!(text.title, "Relay");
            assert_eq!(text.line2, "me@example.test");
        }
        assert_eq!(
            text_of(&notice(&[("S", "x")], 1), NotifyMode::Private).line1,
            "1 new message"
        );
    }

    #[test]
    fn a_click_opens_the_conversation_only_when_there_is_one() {
        let one = target(&notice(&[("Sarah", "Invoice")], 1));
        assert_eq!((one.account_id, one.thread_id.as_deref()), (3, Some("t0")));
        let many = target(&notice(&[("Sarah", "Invoice")], 3));
        assert_eq!(many.thread_id, None);
    }
}
