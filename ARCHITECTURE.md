# ARCHITECTURE.md — Relay Desktop

## 1. Status and architecture principles

This is the proposed architecture for the initial implementation, based on prior product decisions and the design direction. Verify package/API compatibility against current official documentation before selecting exact crate/plugin versions.

Principles:
- No custom backend for the initial release.
- Gmail API is the remote source of truth.
- Rust owns privileged desktop capabilities and sensitive token operations.
- React owns presentation and user interaction.
- SQLite stores local metadata/cache and supports local search.
- Each Gmail account has isolated auth and sync state.
- Background sync and notification processing must work while the main window is hidden.

## 2. Proposed stack

- Desktop runtime: Tauri 2.
- Native/core layer: Rust.
- UI: React + TypeScript.
- Local persistence: SQLite.
- Local full-text search: SQLite FTS5.
- Remote mail API: Gmail API.
- Authentication: OAuth 2.0 Authorization Code with PKCE, subject to Google OAuth client configuration and current Google requirements.
- Token protection: Windows Credential Manager through an appropriate, maintained Rust integration.
- Windows notifications and System Tray: Tauri 2 plugins or native integrations, selected after a capability/limitations spike.

Do not assume a particular plugin supports every required Windows behavior until tested in a packaged Windows build.

## 3. High-level component model

```text
Relay Desktop
├── React UI
│   ├── App Shell / Navigation
│   ├── Account Switcher
│   ├── Inbox / All Inboxes
│   ├── Thread Reader
│   ├── Compose / Drafts
│   ├── Search
│   └── Settings
│
├── Tauri Command Boundary
│   ├── Account Commands
│   ├── Mail Commands
│   ├── Search Commands
│   ├── Sync Commands
│   └── Settings Commands
│
├── Rust Application Core
│   ├── Account Manager
│   ├── OAuth Manager
│   ├── Gmail API Client
│   ├── Sync Engine
│   ├── Notification Manager
│   ├── Tray / Window Manager
│   ├── Draft Manager
│   ├── Cache Repository
│   └── Settings Repository
│
├── Secure Storage
│   └── Windows Credential Manager
│
└── SQLite
    ├── Accounts (non-secret metadata)
    ├── Messages / Threads metadata
    ├── Labels
    ├── Draft metadata/cache
    ├── Sync state / history cursor
    ├── Notification deduplication
    ├── Settings
    └── FTS5 indexes
```

## 4. Account isolation

Every account-scoped record must include a stable local `account_id`.

Each account has its own:
- Google account identity.
- OAuth credential reference.
- Gmail API client context.
- Sync cursor/history ID.
- Sync status and last successful sync.
- Notification preferences.
- Last error and reconnect state.

Never use an email address as the only database identity. Use an internal stable ID and store the Gmail/Google account identifiers separately.

An account failure must be contained. A failed token refresh or sync for Account A must not stop Account B from syncing.

## 5. Gmail API integration

Create a dedicated Gmail API client layer. UI components must not call Gmail endpoints directly.

Responsibilities:
- OAuth authorization and token refresh.
- List and fetch messages/threads.
- Fetch labels.
- Apply label changes.
- Send messages.
- Create/update drafts.
- Download attachment content.
- Search using Gmail query syntax.
- Read Gmail History API changes for incremental synchronization.

Use Gmail API documentation as the authority for endpoint semantics, quotas, scopes, and supported operations. Do not assume Gmail Web UI functionality is automatically exposed by the API.

## 6. Synchronization

### Initial sync
- Connect and validate account identity.
- Fetch mailbox labels.
- Fetch the initial set of message/thread metadata required by the UI.
- Fetch message bodies lazily or according to a bounded cache policy.
- Persist the account's sync cursor/history ID after a successful sync.
- Show progress and partial/error states.

### Incremental sync
- Use Gmail History API to identify changes since the stored history ID.
- Update local metadata and relevant cached content.
- Deduplicate changes and notifications.
- Persist the new cursor only after processing the corresponding changes safely.
- If the history cursor is no longer valid, run a controlled resynchronization.

### Polling
For the no-backend MVP, use periodic polling while the desktop process is running. A starting interval such as 60 seconds can be tested, but should be configurable and adjusted for API quotas, responsiveness, and battery/resource usage.

### Sleep/wake and connectivity
- Suspend or back off while offline/asleep.
- On resume or connectivity restoration, perform a sync promptly.
- Use bounded retry with backoff and jitter.
- Do not create parallel sync loops for the same account.

### Gmail push notifications
Gmail push via Google Cloud Pub/Sub generally requires a reachable server endpoint and supporting cloud infrastructure. It is outside the no-backend MVP. Revisit only if a backend is intentionally introduced.

## 7. Notification processing

Notification Manager responsibilities:
- Consume newly discovered message events.
- Deduplicate by account and Gmail message ID.
- Apply global and per-account notification settings.
- Respect paused state and privacy mode.
- Coalesce bursts of messages.
- Create native Windows notifications.
- Route notification actions back to the correct account and message/thread.
- Keep notification state separate from mailbox deletion/read state.

The notification payload should contain only the minimum identifiers and display data needed. Do not persist unnecessary email body content in notification history.

## 8. Local database

Use SQLite with migrations.

Proposed logical entities:
- `accounts`
- `labels`
- `threads`
- `messages`
- `attachments`
- `drafts`
- `sync_states`
- `notification_events`
- `app_settings`
- `account_settings`

Use composite uniqueness constraints where appropriate, such as `(account_id, gmail_message_id)`.

Use FTS5 for local full-text search over cached fields/content, with an explicit policy for which message content is indexed and how it is deleted.

Do not treat SQLite as encryption by itself. Select and document an at-rest encryption strategy, key management, and backup/cache behavior before storing sensitive message content.

## 9. Cache policy

- Cache only what is needed for the product's offline/read experience.
- Use bounded pagination and lazy loading.
- Separate metadata cache from message body/attachment cache.
- Do not download all attachments automatically.
- Provide clear cache management controls.
- On account removal, delete that account's local cached data after explicit confirmation.
- Keep Gmail mailbox data untouched; deleting local cache must not delete remote mail.

## 10. Tauri command boundary

Expose narrow, typed commands. Do not expose broad filesystem, shell, or arbitrary HTTP capabilities to the frontend.

Suggested command groups:
- `accounts_*`
- `mail_*`
- `threads_*`
- `drafts_*`
- `search_*`
- `sync_*`
- `notifications_*`
- `settings_*`

Validate all command arguments in Rust. Treat email content, filenames, attachment metadata, and remote HTML as untrusted input.

Use typed request/response structures and a consistent error model.

## 11. Background lifecycle

- Closing the main window hides it when close-to-tray is enabled.
- Tray Quit performs a real process shutdown.
- Startup behavior is user-configurable.
- Background sync runs in the application process; do not create unnecessary helper processes.
- On shutdown, persist state safely and stop tasks cleanly.
- On startup, recover pending work and resume sync without duplicating notifications.

## 12. Error model

Use structured internal errors with safe user-facing messages.

Suggested categories:
- Authentication required/expired.
- Network unavailable.
- Gmail API error/quota.
- Sync cursor invalid.
- Local storage error.
- Message send failed.
- Draft save failed.
- Attachment transfer failed.
- Permission/notification unavailable.

Never include OAuth tokens, message bodies, or sensitive headers in logs.

## 13. Testing strategy

- Unit tests for parsing, account isolation, deduplication, sync state transitions, and error mapping.
- Integration tests for SQLite repositories and migrations.
- Mocked Gmail API tests for pagination, retries, history processing, send/draft flows.
- Windows packaged-build tests for notifications, tray, startup, close-to-tray, and sleep/wake.
- Manual UX tests for multiple accounts, offline transitions, and correct notification routing.
- Performance profiling for idle CPU, memory, sync cost, and large mailbox behavior.
