# M1 notes — application foundation

## What exists

- **Rust:** `AppError` (stable `code` + fixed safe message), `Db` handle (WAL, foreign keys, work off the
  async runtime), forward-only migrations (`PRAGMA user_version`, transactional, downgrade protection),
  `settings_get` / `settings_set_theme`, native window theme sync, `settings://changed` event.
- **Types:** `ts-rs` generates `src/ipc/generated/*.ts` when `cargo test` runs from `src-tauri`
  (`npm run test:rust` does this). Generated files are committed. Do not run `cargo test` from the repo
  root with `--manifest-path`: the export directory is set in `src-tauri/.cargo/config.toml`.
- **Frontend:** tokens (`src/design/tokens.css`, copied verbatim from the design system), self-hosted fonts,
  UI primitives (`src/ui`), app shell (`src/shell`), theme provider (`src/theme`), typed IPC (`src/ipc`),
  centralized English strings (`src/i18n/strings.ts`).
- **Theme:** Light, Dark, System. Stored in SQLite (never localStorage). Applied as `data-theme` on `<html>`
  before first render; System follows Windows live.

## Acceptance status (ROADMAP.md M1)

| Criterion                                     | Status   | Evidence                                                                                                         |
| --------------------------------------------- | -------- | ---------------------------------------------------------------------------------------------------------------- |
| UI follows the design direction               | Verified | Tokens copied from the design system; real window captured; owner confirmed the packaged app.                    |
| Theme switching works without restart         | Verified | Owner switched Light/Dark/System in the packaged app; choice persisted across a restart (Quit and relaunch).     |
| Database migrations run reliably              | Verified | 6 migration tests (fresh, repeat, upgrade, rollback, too-new database, malformed list); real app created the DB. |
| No credentials or secrets in frontend storage | Verified | Theme lives in SQLite; no `localStorage`/`sessionStorage` use; no tokens exist yet (arrive in M2, Rust only).    |

## Deviations from the design, and why

| Design                                           | Implemented                   | Reason                                                                                                                                  |
| ------------------------------------------------ | ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Material Symbols icons                           | `lucide-react`                | Owner's choice. Shapes differ slightly from the design.                                                                                 |
| Google Fonts / Tailwind CDN / icon fonts         | Self-hosted via `@fontsource` | No third-party requests at runtime (privacy, strict CSP).                                                                               |
| Light is "Initial Default"                       | Default is **System**         | PRODUCT.md requires Light/Dark/System; the design's "(default)" note on the Light card was dropped. Revisit if Light should be default. |
| Sample mail, counts, labels, bell, context panel | Not rendered                  | No synthetic data is shown as real. Counts/labels arrive with M3, notification center with M6, context panel with M3.                   |
| Compose, search, Connect account                 | Present but disabled          | Truthful: these need accounts (M2) / search (M5) / compose (M4).                                                                        |

## Known limitations and risks

- **Custom title bar** (`decorations: false`): confirmed by the owner on Windows 11 that the Snap Layouts
  flyout does **not** appear when hovering the maximize button. Accepted: `Win + Z` and dragging to a screen
  edge still snap the window. Revisit only if it becomes a usability problem.
- **Diagnostics** (the M0 spike harness) exists only in development. Neither the view nor the `spike_*`
  Rust commands are compiled into release builds (verified: absent from the bundle and the exe).
- The sidebar account switcher, sync pill and "no account" label are static until M2/M3.
- Contrast and keyboard behavior were reviewed informally only; the formal review is M8.
- Not tested: Windows 10, and multi-window theme sync (the app has one window; sync is covered by a unit
  test of the event handler only).

## Verification run

`npm run check` (format, lint, typecheck, 47 tests) and `npm run test:rust` (27 tests) pass; `cargo clippy`
is clean for the debug and release profiles; `npm run tauri build` produces the NSIS installer.
