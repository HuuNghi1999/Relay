# M0 Findings — technical validation

Status of each ROADMAP.md M0 acceptance criterion, with what was actually verified.
Spike code lives in `src-tauri/src/spikes/` and `src-tauri/src/lifecycle.rs`; it uses synthetic data only.

## Acceptance status

| Criterion                                       | Status               | Evidence / gap                                                                                                                             |
| ----------------------------------------------- | -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| App builds and launches on Windows              | Verified             | `npm run tauri build` succeeded; release exe launched (~32 MB working set right after start, one sample, not a benchmark).                 |
| Packaged build can show a Windows notification  | **Not yet verified** | Toast command exists and compiles. Not visually confirmed, and the exe was run from `target/release`, not from an installed build.         |
| Tray icon/menu works in a packaged build        | **Not yet verified** | Tray is built in code (Open / Quit). Not clicked or visually confirmed.                                                                    |
| Close-to-tray and Quit behave distinctly        | Partially verified   | Verified: closing the window leaves the process alive and the window hidden. Not verified: tray Quit actually exits (calls `app.exit(0)`). |
| Secure token storage proof-of-concept works     | Verified             | `cargo test`: real write/read/delete round trip in Windows Credential Manager; report never contains the secret.                           |
| Known limitations and plugin choices documented | This file            | See below.                                                                                                                                 |

Also verified by tests: SQLite migrations (`PRAGMA user_version`, idempotent), FTS5 availability,
per-account message uniqueness and cascade delete scoped to one account.

## Choices made

- **Package manager:** npm. **Installer:** NSIS (`Relay_0.1.0_x64-setup.exe`, ~2.5 MiB).
- **Tray/window:** Tauri 2 built-in `tray-icon` feature; close handled in `on_window_event`.
- **Toast:** `tauri-plugin-notification`. Its Windows backend (`tauri-winrt-notification`) is the
  candidate; whether it supports action buttons ("Mark as read") and click-to-open routing is
  **unknown** and needs a packaged-build test. If not, M6 needs a native WinRT integration.
- **Secrets:** `keyring-core` + `windows-native-keyring-store` (the keyring v4 split). Entries are
  written with `persistence=Local`; the crate default is `Enterprise`, which can roam with a domain
  profile and is wrong for refresh tokens.
- **SQLite:** `rusqlite` with `bundled` (FTS5 confirmed present) and hand-rolled ordered
  migrations tracked in `user_version`. `sqlx` was not evaluated; revisit only if async access is needed.
- **Capabilities:** the default capability grants only `core:event:default`. The scaffold's
  `opener` plugin was removed. CSP is set (not `null`).

## Known limitations / risks

1. Toast identity: unpackaged or `target/release` runs may show toasts under a different app
   identity than an installed build (AUMID / Start Menu shortcut). Must be re-tested after install.
2. The tray icon reuses the default scaffold icon; real branding is an open question.
3. `keyring-core` logs entry creation (service/user) at `debug` level. Keep log levels sane and
   never use real account emails as the `user` value (use internal account IDs).
4. Windows 10 behavior is untested.

## OAuth desktop flow (design only, no Google calls made)

- Loopback redirect (`http://127.0.0.1:<port>`) with PKCE (S256) and `state` validation, handled
  entirely in Rust.
- Google's "Desktop app" client type still issues a client secret that Google documents as
  non-confidential. Decision: ship it with PKCE + `state` (conditions in OPEN_QUESTIONS.md, section 11).
- Scope-to-feature matrix to be written in M2 before requesting any scope. Reading message content
  uses restricted Gmail scopes; public distribution may require Google verification/assessment.

## Remaining manual checks (need a person at the screen)

1. Run the installed or release app; confirm the tray icon and menu appear.
2. Tray menu: "Open Relay" restores the window; "Quit" ends the process (check Task Manager).
3. Click "Run: Windows toast" in the app; confirm the toast appears. Note whether an app name and
   icon show correctly.
4. Untick close-to-tray, press the window close button; the app should exit.
