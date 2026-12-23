# Relay Desktop

A lightweight, privacy-focused Gmail client for Windows 10 and 11.

**[⬇ Download the latest installer](https://github.com/HuuNghi1999/Relay/releases/latest)** —
get the file ending in `-setup.exe`.

[Home page](https://relay-desktop-blue.vercel.app/) ·
[Privacy policy](https://relay-desktop-blue.vercel.app/privacy)

![The inbox of two accounts together](docs/images/inbox.png)

| Reading, dark theme                             | Writing, with recipient suggestions                        |
| ----------------------------------------------- | ---------------------------------------------------------- |
| ![An open conversation](docs/images/reader.png) | ![A new message with suggestions](docs/images/compose.png) |

The pictures show invented mail.

## Features

- Several Gmail accounts, one by one or together in All Inboxes.
- Inbox tabs, labels, search (with Gmail's operators), conversations.
- Write, reply and forward with attachments and recipient suggestions; drafts are saved to Gmail.
- New mail notifications, an unread number on the tray icon, keeps running in the tray, and can
  open when Windows starts.
- An encrypted local copy of the mail you have viewed, for searching on your PC.
- Remote images are blocked until you allow them. No server of its own, no analytics, no ads.

## Install

1. Download the installer from [Releases](https://github.com/HuuNghi1999/Relay/releases/latest) and
   run it.
2. The installer is not signed, so Windows SmartScreen warns. Choose **More info → Run anyway**.
3. Open Relay and add your Google account. Google says **"Google hasn't verified this app"**: choose
   **Advanced → Go to Relay Desktop** only if you trust this project.

This is a personal project. It is not affiliated with Google, and Google limits an unverified app to
100 accounts.

To update, run the installer of a newer version; there is no automatic update. Before uninstalling,
remove your accounts inside Relay so that their local data and tokens are deleted.

## Good to know

- Mail is checked on a timer (10 seconds to 5 minutes), so a notification can be that late.
- Mail that arrives while Relay is not running is not announced afterwards.
- Reading mail offline is not available yet.

## Build from source

Needs Node.js with npm, Rust (stable, MSVC toolchain), Visual Studio Build Tools with the C++
workload, and the WebView2 runtime (preinstalled on Windows 11).

You also need your own Google OAuth client ([setup guide](docs/GOOGLE_CLOUD_SETUP.md)). Put it in
`src-tauri/.env.local`, which git ignores:

```
RELAY_GOOGLE_CLIENT_ID=...
RELAY_GOOGLE_CLIENT_SECRET=...
```

| Command               | Purpose                                              |
| --------------------- | ---------------------------------------------------- |
| `npm install`         | Install dependencies                                 |
| `npm run tauri dev`   | Run the app in development                           |
| `npm run tauri build` | Build the release app and the NSIS installer         |
| `npm run check`       | Format check, lint, typecheck, frontend tests        |
| `npm run test:rust`   | Rust tests (includes a real Credential Manager test) |

Built with Tauri 2, Rust, React and TypeScript.

## Documentation

[Product](PRODUCT.md) · [UI and UX](UI_UX_SPEC.md) · [Architecture](ARCHITECTURE.md) ·
[Security](SECURITY.md) · [Roadmap](ROADMAP.md) · [Open questions](OPEN_QUESTIONS.md) ·
[Scopes](docs/SCOPES.md) · [Release checklist](docs/RELEASE.md)
