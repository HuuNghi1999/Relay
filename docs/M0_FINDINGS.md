# M0 Findings — technical validation

Status of each ROADMAP.md M0 acceptance criterion, with what was actually verified.
Spike code lives in `src-tauri/src/spikes/` and `src-tauri/src/lifecycle.rs`; it uses synthetic data only.

## Acceptance status

| Criterion                                       | Status            | Evidence / gap                                                                                                                                                        |
| ----------------------------------------------- | ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| App builds and launches on Windows              | Verified          | `npm run tauri build` succeeded; release exe launched (~32 MB working set right after start, one sample, not a benchmark).                                            |
| Packaged build can show a Windows notification  | Verified (manual) | Shown by the NSIS-installed build. The same exe run from `target/release` (not installed) showed nothing, see limitation 1. Action buttons untested.                  |
| Tray icon/menu works in a packaged build        | Verified (manual) | Confirmed by the owner on the installed build.                                                                                                                        |
| Close-to-tray and Quit behave distinctly        | Verified          | Close hides the window and keeps the process alive (checked by script and by the owner); tray Quit and the toggle-off exit confirmed manually on the installed build. |
| Secure token storage proof-of-concept works     | Verified          | `cargo test`: real write/read/delete round trip in Windows Credential Manager; report never contains the secret.                                                      |
| Known limitations and plugin choices documented | This file         | See below.                                                                                                                                                            |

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

1. Toasts only appear for an **installed** build (registered identity via the Start Menu
   shortcut). Running the exe from `target/release` returns success from the plugin but shows
   nothing. Always test notifications on an installed build; `tauri dev` behavior is separate.
   Toast action buttons ("Mark as read") and click-to-open routing are still untested.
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

## Manual checks (done on the installed build, reported by the owner)

1. Tray icon and menu appear. 2. Open Relay restores the window; Quit ends the process.
2. Toast appears. 4. With close-to-tray off, the close button exits the app.

Not covered: toast action buttons and click routing (M6 spike), Windows 10, exact toast app name/icon.
