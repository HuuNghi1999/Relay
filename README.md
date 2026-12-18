# Relay Desktop

A lightweight, privacy-focused Gmail desktop client for Windows (Tauri 2 + Rust + React + TypeScript).

Status: M1 to M6 are built (see [ROADMAP.md](ROADMAP.md)); release readiness is in progress, see
[docs/RELEASE.md](docs/RELEASE.md). For personal use: not signed, and Google sign-in expires weekly.

## Documentation

[PRODUCT.md](PRODUCT.md) · [UI_UX_SPEC.md](UI_UX_SPEC.md) · [ARCHITECTURE.md](ARCHITECTURE.md) ·
[SECURITY.md](SECURITY.md) · [ROADMAP.md](ROADMAP.md) · [OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) ·
[AGENTS.md](AGENTS.md) · [docs/M0_FINDINGS.md](docs/M0_FINDINGS.md) · [docs/RELEASE.md](docs/RELEASE.md)

## Prerequisites (Windows 10/11)

- Node.js and npm
- Rust (stable, MSVC toolchain) and Visual Studio Build Tools with the C++ workload
- WebView2 runtime (preinstalled on Windows 11)

## Commands

| Command               | Purpose                                              |
| --------------------- | ---------------------------------------------------- |
| `npm install`         | Install dependencies                                 |
| `npm run tauri dev`   | Run the app in development                           |
| `npm run tauri build` | Build the release app and NSIS installer             |
| `npm run check`       | Format check, lint, typecheck, frontend tests        |
| `npm run test:rust`   | Rust tests (includes a real Credential Manager test) |
