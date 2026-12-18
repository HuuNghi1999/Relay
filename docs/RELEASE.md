# Release checklist (M8)

Scope (OPEN_QUESTIONS.md): Relay is for personal use. The Google app stays in Testing status, so only listed test users can sign in and **each account must be reconnected every 7 days**. Public distribution would need Google verification and a yearly security assessment, and is not planned.

## Build

- `npm run check`, `npm run test:rust`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- `src-tauri/.env.local` holds the Google client values at build time. The installer contains them (public by design for a desktop client, OPEN_QUESTIONS.md). Do not commit that file.
- `npm run tauri build`; the installer is in `src-tauri/target/release/bundle/nsis/`.
- Raise `version` in `tauri.conf.json`, `package.json` and `Cargo.toml` for every release that is handed to someone.

## Publish

The README links to the latest GitHub release. `.github/workflows/release.yml` builds the installer for it; installers are never committed.

Once: in the repository, **Settings → Secrets and variables → Actions**, add `RELAY_GOOGLE_CLIENT_ID` and `RELAY_GOOGLE_CLIENT_SECRET` (the values from `src-tauri/.env.local`).

For each version:

1. Raise `version` in `tauri.conf.json`, `package.json` and `Cargo.toml`, commit and push.
2. Tag that commit and push the tag: `git tag v<version>`, then `git push origin v<version>`.
3. The workflow tests, builds and creates a **draft** release with the installer attached.
4. Try that installer (below), then publish the draft (not as a pre-release, or "latest" skips it).

The download only works for people who can see the repository.

## Test by hand on the installed app

Fresh install (Quit a running development copy first; the two share one identity):

- [ ] The installer runs; SmartScreen warns because it is not signed ("More info" → "Run anyway").
- [ ] Sign in to an account; mail lists, open, send, attachments, search.
- [ ] No Diagnostics entry; right-click shows no web menu; F5 and Ctrl+P do nothing.
- [ ] A toast says "Relay" and clicking it opens the right conversation.
- [ ] Close to tray, unread number on the tray icon, Quit stops the process.
- [ ] "Open Relay when Windows starts": sign out and in; it starts hidden in the tray.
- [ ] Sleep and wake: mail is checked again.
- [ ] Offline: a clear message, and recovery when the network returns.

Upgrade (install a higher version over the first):

- [ ] Accounts, settings, the local copy and the startup choice survive.

Uninstall:

- [ ] The "Relay" value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` is gone.
- [ ] Note what stays: the app data folder and the tokens in Windows Credential Manager. Remove accounts inside Relay first to delete them.

Also: Windows 10 as well as 11; 100 %, 150 % and 200 % display scaling; keyboard only; light and dark theme.

## Updates, signing, support

- **Updates:** none built in. A new version is installed by running its installer.
- **Signing:** not signed. A certificate costs money and is only worth it if others are to install Relay.
- **Crash reporting:** none, and no telemetry. Release builds write no logs.
- **Support:** the repository's issues.

## Not done

Accessibility review with a screen reader, performance measurements, a full regression pass, offline reading (M7).
