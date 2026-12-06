# PRODUCT.md — Relay Desktop

## 1. Product summary

**Relay Desktop** is a lightweight, privacy-focused Gmail desktop client for Windows. It gives users a convenient desktop place to manage multiple Gmail accounts, read and send email, search and organize conversations, and receive notifications while the main window is hidden.

The product is Gmail-first. It should preserve familiar Gmail concepts and behavior while providing a focused Windows desktop experience.

## 2. Problem statement

Users who rely on Gmail may need to keep a browser open and manually check multiple inboxes. This makes it easy to miss incoming messages and creates friction when switching between personal and work accounts.

Relay aims to provide:
- A desktop inbox for multiple Gmail accounts.
- Background synchronization and Windows notifications.
- Fast access to reading, composing, replying, forwarding, searching, and organizing email.
- A clear offline and recovery experience.
- A privacy-conscious local application without a custom mail relay server in the initial product.

## 3. Product principles

1. **Gmail-first:** Gmail concepts such as labels, threads, drafts, archive, snooze, spam, and trash should remain understandable.
2. **Windows-native:** use desktop conventions, native window behavior, System Tray, and Windows notifications where appropriate.
3. **Lightweight:** avoid unnecessary services, dashboards, and unrelated modules.
4. **Privacy-first:** minimize permissions, protect tokens and local data, and do not expose email content unnecessarily.
5. **Reliable:** sync and send states must be truthful; failures must be recoverable.
6. **Multi-account by design:** an account's failure must not make other accounts unusable.
7. **Consistent UI:** support Light, Dark, and System themes.

## 4. Target platform and users

- Platform: Windows 10 and Windows 11.
- Form factor: desktop application.
- Primary usage: people who use one or more Gmail accounts throughout the day.
- Interaction: mouse and keyboard, with keyboard shortcuts for common email actions.

## 5. Scope

### 5.1 Core MVP capabilities

#### Account management
- Connect multiple Gmail accounts using Google OAuth.
- Display account identity and connection/sync status.
- Switch between accounts.
- View an aggregated All Inboxes view.
- Filter All Inboxes by account.
- Reconnect an account whose authorization has expired.
- Remove an account without affecting other accounts.
- Support a default sending account.
- Identify the source account wherever an email is shown in a combined view.

#### Mailbox and conversation
- Inbox and All Inboxes.
- Starred and Important.
- Snoozed.
- Sent and Drafts.
- Archive.
- Spam and Trash.
- Gmail labels and categories.
- Thread/conversation view.
- Read/unread state.
- Star/unstar.
- Archive, delete, report spam, restore, and label operations.

#### Reading and composing
- Read messages and threads.
- Reply, Reply All, and Forward.
- Compose new messages.
- To, CC, BCC, subject, and rich-text body.
- Attachments: list, upload, download, and preview where supported.
- Auto-save drafts and expose saving/saved/failed states.
- Email signature per account (scope appears in the design direction; exact editor behavior is an implementation detail to confirm).
- Undo Send feedback, subject to Gmail API capabilities and configured send delay.

#### Search
- Search across connected accounts.
- Search within a selected account.
- Search by sender, recipient, subject, date range, attachment, unread, starred, and label.
- Support Gmail-style search query syntax to the extent supported by Gmail API.
- Local full-text search using SQLite FTS5 may be used for cached content; clearly distinguish local results from server search results.

#### Background and notifications
- Closing the main window hides it to System Tray by default (user-configurable).
- The app continues background synchronization while running.
- Show Windows notifications for new mail.
- Notification actions: Open email and Mark as read where supported by the OS and notification implementation.
- Notification click restores the app, selects the correct account, and opens the correct message/thread.
- Notification privacy option to hide sender and message content.
- Group or coalesce bursts of incoming notifications to avoid spam.
- Tray menu: Open, Check for new mail, Pause/Resume notifications, Sync status, Settings, Quit.
- Tray icon states: normal, unread, syncing, offline.

#### Offline and reliability
- Access cached email when offline.
- Show offline state and last successful sync.
- Retain local drafts and pending local changes safely.
- Retry synchronization after connectivity returns.
- Isolate failures per account.
- Recover from invalid or expired sync history by performing a controlled resync.
- Avoid duplicate notifications when processing the same incoming message more than once.

#### Settings
- Appearance: Light, Dark, System.
- General: startup behavior, close-to-tray behavior, default account/view, confirmations.
- Notifications: global and per-account settings.
- Synchronization: status, sync frequency, last successful sync, cache management.
- Privacy & Security: remote image behavior, notification privacy, clear cache, disconnect account.
- Keyboard shortcut reference.
- About/version information.

### 5.2 Suggested post-MVP scope

These are useful follow-ups, not requirements to block the first usable release:
- Advanced Gmail filter management.
- Templates.
- More extensive attachment preview formats.
- More customizable notification rules.
- Import/export of application preferences.
- Additional power-user keyboard shortcut customization.

### 5.3 Explicit non-goals for initial release

- Replacing Gmail Web feature-for-feature.
- Supporting non-Gmail providers in the first release.
- Building a custom backend or email relay service.
- Building calendar, contacts, chat, task management, or AI assistant features.
- Implementing Gmail push notifications through a server-side Pub/Sub relay in the initial no-backend MVP.
- Guaranteeing every Gmail Web feature is available through Gmail API.

## 6. Important user experience rules

1. The active account must always be clear.
2. Reply and Reply All must use the account that owns the conversation.
3. Forwarding and composing must show the From account clearly.
4. All Inboxes must visually identify the source account for every message.
5. Clicking a notification must open the correct account and conversation.
6. Dismissing a notification must not delete or archive the email.
7. Mark as read must update Gmail and the local cache, with a visible failure state if the operation fails.
8. Closing the window must not be confused with quitting the app.
9. Quit from the tray must stop background activity and exit the process.
10. A successful send state must only appear after Gmail has accepted the send request.
11. A single disconnected account must not disable other connected accounts.
12. Offline and cached data must be visibly distinguished from current server state.

## 7. Product success criteria

Measure rather than assume:
- Time from detection of a new message to display of a Windows notification.
- Idle memory use while running in the tray.
- CPU use while idle.
- Sync duration and failure/recovery rates.
- Duplicate notification rate.
- Draft loss rate (target: zero).
- Correct account selection rate for reply/notification flows (target: 100%).
- Successful recovery after sleep/wake and network interruption.

Performance numbers should be established through repeatable benchmarks on target Windows machines. Do not make hard numerical promises before measurement.
