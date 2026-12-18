# ROADMAP.md — Relay Desktop

## Delivery approach

Build a working vertical slice in small milestones. Do not implement the entire UI with mocked behavior and defer architecture. Each milestone must have tests and a usable result.

## M0 — Repository and technical validation

Goals:
- Inspect existing repository and preserve established conventions.
- Confirm Tauri 2 + Rust + React + TypeScript setup.
- Confirm Windows build and installer workflow.
- Spike System Tray, close-to-tray, Windows toast notifications, and Credential Manager.
- Confirm OAuth desktop flow and Google Cloud project configuration.
- Confirm SQLite and migration approach.

Acceptance:
- App builds and launches on Windows.
- A packaged build can show a Windows notification.
- Tray icon/menu works in a packaged build.
- Close-to-tray and Quit behave distinctly.
- A secure token storage proof-of-concept works.
- Known limitations and plugin choices are documented.

## M1 — Application foundation

Goals:
- Establish app shell and design tokens.
- Implement Light, Dark, and System themes.
- Implement navigation and reusable UI primitives.
- Add typed Tauri command boundary and structured error model.
- Add SQLite database and migrations.

Acceptance:
- UI follows the Figma design direction.
- Theme switching works without restart.
- Database migrations run reliably.
- No Gmail credentials or secrets are stored in frontend storage.

## M2 — Multi-account OAuth

Goals:
- Add Google OAuth flow.
- Connect multiple Gmail accounts.
- Store tokens securely.
- Load account identity and profile.
- Implement account switcher and account settings.

Acceptance:
- Two or more accounts can be connected.
- Tokens are not stored in plaintext in SQLite or frontend storage.
- One account can be disconnected without affecting another.
- Expired/revoked authorization is isolated to the affected account.

## M3 — Gmail read and mailbox experience

Goals:
- Fetch labels and inbox data.
- Implement message/thread list and reader.
- Implement All Inboxes.
- Implement unread/read, star, archive, spam, trash, and label actions.
- Add account-aware navigation.

Acceptance:
- Every cached item is scoped to an account.
- All Inboxes identifies the source account.
- Core actions update Gmail and local state.
- Errors and loading states are visible.

## M4 — Compose, drafts, and attachments

Progress: M4a (compose, reply, forward, send, Undo Send) and M4b (drafts) are built; attachments (M4c: saving, attaching, forwarding and editing drafts with files) are built. See
`docs/M4_NOTES.md`.

Goals:
- Compose and send.
- Reply, Reply All, Forward.
- Draft autosave and recovery.
- Attachment upload/download and supported previews.
- Account-specific signature if included in initial scope.
- Undo Send behavior where supported.

Acceptance:
- Sending account is explicit and correct.
- Draft survives app restart and recoverable failures.
- Send success is shown only after Gmail confirms acceptance.
- Failed sends are clearly represented and do not silently duplicate on retry.

## M5 — Search and local cache

Progress: M5a (search on Gmail's servers) and M5b (protected local copy, search on this device, size limit, clearing) are built. Reading from the copy while offline and background download wait for M6. See `docs/M5_NOTES.md`.

Goals:
- Gmail server search.
- Search filters and Gmail-style operators.
- SQLite FTS5 for cached local search.
- Cache size management and lazy message body loading.

Acceptance:
- Search scope (server/local) is clear.
- Results identify account.
- Cache can be cleared without deleting remote Gmail messages.
- Cache size remains bounded according to the chosen policy.

## M6 — Background sync and notifications

Progress: built, with automated tests only: the sync engine (History API, per-account back-off), toasts with grouping and a private mode, click to open, lists that refresh, check on focus and reconnect, close-to-tray setting, unread count on the tray icon, opening with Windows. Toast clicks, packaged-build behaviour, a real sleep and wake and real Gmail history answers are untested. See `docs/M6_NOTES.md`.

Goals:
- Per-account sync engine.
- Gmail History API incremental sync.
- Polling schedule for no-backend MVP.
- Notification deduplication and grouping.
- Windows toast notifications and tray integration.
- Notification click opens correct message/account.

Acceptance:
- App syncs while main window is hidden.
- Duplicate history events do not create duplicate notifications.
- One account failure does not stop others.
- Wake/reconnect triggers sync.
- Tray Quit stops background work and exits.

## M7 — Offline, privacy, and hardening

Goals:
- Offline cached reading.
- Retry/backoff and invalid history recovery.
- Remote image controls and safe email rendering.
- Cache encryption decision and implementation.
- Privacy settings and safe diagnostics.
- Performance profiling.

Acceptance:
- Offline state is clear.
- Cached data is distinguishable from current server state.
- Remote HTML cannot execute privileged code.
- Token/content data is absent from logs.
- Performance results are measured and recorded.

## M8 — Release readiness

Progress: started for personal use. Checklist, upgrade and uninstall steps in `docs/RELEASE.md`; the uninstaller removes the startup entry. Hand testing of the installed app is open.

Goals:
- Installer, update strategy, app identity, signing/distribution investigation.
- Google OAuth verification requirements.
- Accessibility and keyboard review.
- End-to-end regression testing.
- Crash/error reporting privacy review.
- Documentation and support information.

Acceptance:
- Fresh install and upgrade paths tested.
- OAuth consent and verification status understood.
- Packaged Windows 10/11 behavior tested.
- Release checklist completed.

## Milestone discipline

- Do not skip a failing acceptance criterion.
- Do not start a later milestone while foundational security or data integrity defects remain.
- Keep `ROADMAP.md` updated when scope changes.
- Each PR/commit should have a narrow purpose and tests.
