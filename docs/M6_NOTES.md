# M6 notes: background sync and notifications (2026-12-12)

Acceptance in ROADMAP: syncs while the window is hidden; duplicate history events make no duplicate notifications; one account failing does not stop others; wake or reconnect triggers a sync; tray Quit stops background work; a click opens the right message and account.

Built (automated checks pass; nothing below was tried on a real mailbox or a real toast)

- **Engine** (`src-tauri/src/mail/sync.rs`). A task started at launch asks every active account what changed, then waits (10 s, 30 s, 1, 2 or 5 min; default 1 min, Settings → Notifications). Each account is independent: its own state, its own back-off (30 s doubling to 10 min) after a failure, so a failing, expired or rate limited account only waits while the others carry on. Requests go through the same per-account pacer as the lists, as background work.
- **Gmail History API.** The first answer per account is a baseline (`users.profile` history id): mail already there is never announced. Later passes call `history.list` from that id for `messageAdded`, `messageDeleted`, `labelAdded` and `labelRemoved`, following pages. If Gmail no longer has history that old (HTTP 404) or more than 20 pages came back, the account starts over from a new baseline and open lists are read again. The history id is kept in memory only: mail that arrives while Relay is not running is not announced at the next start (it is just in the Inbox).
- **What is announced.** Unread mail in the Inbox that is not Spam, Trash, Draft or Sent, in every category tab (until 2026-12-23 only the main category was announced). The message is looked up (sender, subject) and checked again, so mail read in the meantime is skipped. Up to 5 conversations are looked up; the rest are only counted. Each message id is remembered (500 per account), so a message Gmail repeats is announced once.
- **Toasts** (`src-tauri/src/notify.rs`, Windows toast through `tauri-winrt-notification`, already a dependency of the notification plugin). One message: sender, subject and account. Several: "N new messages" with the first two, grouped in one toast per account per pass. Settings: sender and subject (default), only the number and account (private), or off. A toast is shown even while the window is open and in front. A click shows the window and goes to that account's Inbox, opening the conversation if the toast was about one.
- **Lists.** When new mail arrived the lists read themselves again without clearing (`useThreads` follows `SyncProvider`). Any change found (including read or starred elsewhere) also makes the sidebar counts read again; the rows of an open list are only read again for new mail, so a read mark made elsewhere shows after the next refresh.
- **Check now.** Focus on the window and the browser `online` event call `sync_now`. Waiting is done in 5-second slices against the wall clock, so a computer waking from sleep checks at once.
- **One copy.** Starting Relay again hands over to the running one, which shows its window (`tauri-plugin-single-instance`), so there is never a second sync loop or a doubled toast.
- **Tray count.** The unread Inbox conversations of All Inboxes are painted onto the tray icon ("99+" past two digits) with the exact number in the tooltip. An account's count is read again after it changes; a failing account keeps its last number.
- **Open with Windows.** A switch in Settings → Notifications writes `Relay` under the current user's Run key with `--hidden`, which leaves the window in the tray. The registry is the only record. Disabled in development runs (they need the Vite server). The uninstaller does not remove the value yet.
- **Tray.** Close-to-tray is now a setting (default on). Quit in the tray menu exits the process, which ends all background work.
- Cached copies (M5b) of changed conversations are dropped when history says they changed.

Decisions (OPEN_QUESTIONS §17)

- Poll every 60 s by default; Inbox only; sender and subject in toasts with a private mode; keep running in the tray.
- No new capability was given to the page; the engine, toasts and tray are all Rust.

Not done / unverified

- A toast click was not tried. `on_activated` only works while Relay is running (it is, in the tray). A development run registers its own "Relay" identity (`com.relay.desktop.dev`) under `HKCU\Software\Classes\AppUserModelId`; packaged builds use `com.relay.desktop`, which needs the installer's shortcut to be registered: test on a packaged build before relying on it.
- Gmail's real `history.list` answers were not seen; the shapes follow the API reference. Repeated or out-of-order records are handled by id.
- Real sleep and wake, and a flaky network, were only simulated by the wall-clock wait.
- No sound or Do Not Disturb handling beyond what Windows does.
- Opening with Windows was not tried: it needs an installed or release build.
- The tray count was not checked on a real tray.
- A development run and an installed build share one identifier, so only one of the two can run at a time.

- After something is changed in Relay (read, archived, moved, labelled), Gmail is checked at once, so the unread number on the tray does not wait for the timer. Changes made elsewhere still do.
