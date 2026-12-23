# OPEN_QUESTIONS.md — Decisions to Confirm

This file separates known requirements from unresolved implementation choices. The coding agent must not silently treat proposals as confirmed product decisions.

## 1. Google OAuth and distribution

- Which Google Cloud project and OAuth consent screen will be used?
- Which exact Gmail scopes are needed for the MVP?
- What Google verification/restricted-scope assessment is required before public distribution?
- Is the first release for personal use, private testing, or public distribution?

## 2. Account limits and All Inboxes

- Is there a maximum number of connected Gmail accounts?
- Should All Inboxes include every account by default, or only accounts explicitly enabled?
- What is the default sending account selection rule?
- Should account-specific categories and labels be shown in the combined view?

## 3. Synchronization

- **DECIDED (2026-12-12, M6):** poll every 60 seconds by default; configurable (10 s, 30 s, 1, 2, 5 min).
- **DECIDED (2026-12-12, M6):** background sync follows the Inbox only and announces all unread Inbox mail (changed 2026-12-23: category tabs are included, so toasts match the unread number).
- Define which folders/labels are synchronized by default (beyond the Inbox).
- Define initial sync depth and cache retention.
- Decide whether message bodies are cached automatically or fetched on demand.
- Decide how to handle Gmail History API invalid/expired history IDs and full resync UX.

## 4. Local encryption and cache

- **DECIDED (2026-12-11, M5b):** at-rest protection is AES-256-GCM in the app (not SQLCipher); the key is random, sealed with DPAPI in `cache.key`; if it cannot be read a new key is made and older entries are dropped. The FTS5 index is in memory only and rebuilt at start.
- **DECIDED:** one table in `relay.db`, partitioned by account id, removed with the account.
- **DECIDED:** default limit 500 MB (Off, 100 MB, 250 MB, 500 MB, 1 GB); the least recently kept conversations go first.
- **DECIDED:** what is kept is the list rows shown and the text of opened conversations; Spam and Trash are not kept. Clear Cache removes all of it, never anything in Gmail.

## 5. Notifications

- Confirm default notification privacy mode.
- Confirm whether Mark as read is available on all Windows versions/build configurations.
- Define grouping/coalescing interval and summary copy.
- Confirm whether notification sound is on or off by default.
- Confirm whether notifications are global, per-account, or both (design indicates per-account settings).

## 6. Compose and sending

- Confirm supported rich-text formatting.
- Confirm signature editor scope.
- Confirm Undo Send delay options and implementation semantics.
- Define behavior for uncertain send outcomes (e.g. request timed out after Gmail may have accepted it) to avoid duplicate sends.
- Confirm attachment size limits and preview formats.

## 7. Offline behavior

- Define which actions can be queued offline.
- Define conflict resolution for actions changed on another device.
- Define whether composing offline is supported and how queued drafts are synchronized.
- Clearly distinguish a locally saved draft from a Gmail-synchronized draft.

## 8. Windows lifecycle and packaging

- Confirm whether close-to-tray is enabled by default.
- Confirm whether launch at startup is enabled by default (recommended: off until user opts in).
- Choose installer/update strategy.
- Investigate code signing and SmartScreen implications.
- Test Windows 10 and Windows 11 notification behavior in packaged builds.

## 9. Product/UI details

- Confirm final Figma file access and exact design tokens.
- Confirm minimum supported window dimensions.
- **DECIDED (2026-12-23):** the app icon is two arrows circling an envelope, blue `#2563EB` and amber `#F59E0B` on white. Its source is `src/assets/relay-icon.svg`.
- Confirm localization scope (English only initially or Vietnamese/English).
- Confirm whether the notification center shown in the board is an in-app notification history or only a transient list.

## 10. Performance targets

- Set measurable idle RAM/CPU targets after a baseline build.
- Set acceptable notification latency under polling.
- Set acceptable initial sync time for a representative mailbox.
- Set cache storage target and test mailbox size.

## 11. Added during M0

- **DECIDED (M0):** ship Google's "Desktop app" OAuth client secret together with PKCE (S256) and `state` validation. Google documents this secret as non-confidential, so it does not violate the "no confidential secret in the binary" rule. Conditions: read it from a build-time environment variable (never commit it), never log it, request minimum scopes, validate `state`/PKCE in Rust, and document it as public-by-design. Revisit only if a no-secret client type proves viable for Tauri.
- Does `tauri-plugin-notification` support toast action buttons and click-to-open on Windows 10/11 packaged builds, or is a native WinRT integration needed? (M0 packaged test pending.)
- **DECIDED:** the tray uses the same icon (section 9).

## 12. Decided for M2

- **DECIDED:** request `openid`, `userinfo.email`, `userinfo.profile`, and `gmail.modify` at connect time (one consent through M4). See `docs/SCOPES.md`.
- **DECIDED (revised):** Relay is mainly for personal use. The Google app stays in **Testing** status for now, because publishing requires a homepage URL and a privacy policy URL that do not exist yet. Consequences: only listed test users can sign in, and refresh tokens **expire after 7 days**, so each account must be reconnected weekly. Switching to production later needs no code change. Public distribution would require Google verification and an annual security assessment and is not planned.
- **DECIDED:** no hard limit on connected accounts.
- **DECIDED:** a newly connected account is included in All Inboxes by default (can be turned off per account).
- **DECIDED:** the first connected account is the default sender; changeable; if removed, the earliest remaining account takes over. Replies always use the account that owns the conversation.
- **DECIDED:** removing an account revokes its token at Google. If revocation fails (offline), local data is still removed and the user is told to remove access manually.

## 13. Decided for M3

- **DECIDED:** mail data is cached **in memory only**; nothing from messages is written to disk. At-rest encryption is chosen before any persistent mail cache (local search, offline reading).
- **DECIDED:** show sanitized HTML in an isolated context with **remote images blocked by default** (per-message opt-in); links show their real address before opening. Safe rendering moves from M7 into M3.
- **DECIDED (2026-12-08):** the user can turn on automatic loading of remote images in Settings. Off by default; never applies to spam.
- **DECIDED:** opening an unread conversation marks it read in Gmail (built).
- **DECIDED:** refresh on launch, on mailbox/account change, and by button. No periodic fetching until M6.
- M3 is delivered in two stages: M3a (read) and M3b (actions).

### Decided for M4 (2026-12-08)

- **DECIDED:** drafts are autosaved to Gmail Drafts. While Gmail cannot be reached or saving fails, one **encrypted** copy is also kept on disk (key tied to the Windows user) and removed once Gmail has it. This is the only exception to "nothing from mail on disk".
- **DECIDED:** composing is plain text. Quoted originals in replies and forwards are plain text.
- **DECIDED:** Undo Send holds a message for 10 seconds by default; changeable in Settings, including off.
- **DECIDED:** attachments of spam messages cannot be downloaded; "Not spam" comes first.
- M4 is delivered in stages: M4a (compose, reply, forward, send), M4b (drafts), M4c (attachments). Per-account signatures are left for later.
- **Assumed in M4b, to confirm:** a draft with formatting written elsewhere can be continued after a warning that only the text is kept; a draft with attachments cannot be edited in Relay until M4c.

## 14. Inbox categories and spam (built; real-mail checks pending)

- **DECIDED (built):** Inbox has two layouts, "all in one list" and "by category" (Primary, Promotions, Social, Updates, Forums). The choice is available both in Settings and on the Inbox itself.
- **DECIDED (built):** "by category" is the default.
- **DECIDED (built):** individual category tabs can be hidden; mail from a hidden category is shown under Primary so nothing disappears.
- **DECIDED (2026-12-23, replaces "Primary only by default"):** notifications cover mail in every Inbox category. There is no per-category setting.
- **DECIDED (built):** Spam stays its own mailbox and never appears in Inbox. Spam messages get a warning banner, no "Load images", links that cannot be opened (address shown only), and no unread count next to Spam.
- Spam attachments stay blocked (decided for M4, §13).
- To check with real accounts: that the Primary tab matches Gmail web, including when tabs are turned off in Gmail.
- **Built:** "Not spam" and "Report spam". **Built:** moving a conversation to another category.
- **DECIDED (built):** read/unread must be clearly distinct in both themes: read rows use muted text, unread rows use full-strength bold text on a lighter row background (a change from the design's bold-and-dot only). Hover and keyboard focus are built; the selected-row style (stronger tint and a primary-colour edge) came with row selection.
- **DECIDED (built):** visuals follow option A for both inbox categories (tab bar under the header) and read/unread (tonal rows, weight and dot). After trying the app, the light read-row background is `#EDEDF9` (slightly stronger than first proposed) and unread text uses weight 500 with a regular-weight date. `src/design/tokens.css` and `src/shell/shell.css` are the source of truth; `docs/design/relay-ui-options.html` still shows the earlier values.
- **DECIDED (built):** the Inbox layout switch is two text buttons, "By category" and "All in one list", beside Refresh. Category settings are opened from Settings.
- **DECIDED (built):** each account gets a colour dot next to its address (list chips, account switcher, reader header, Settings). Colour never replaces the address and avoids the primary, error, warning and success colours. Six colours are assigned automatically from the account id; the user cannot change them yet. A seventh account reuses the first colour, and an account that is removed and added again may get another colour.
- **Built:** row checkboxes for bulk actions; J / K (with X, S and Escape) in the list. The "Not spam" button with a short hint is built.
- **DECIDED:** no "delete all spam" button.
- **DECIDED:** the theme (Light, Dark, System) is changed only in Settings; no quick toggle in the title bar or elsewhere. It can be revisited if switching often proves inconvenient.

## 15. Extra themes (idea for later, not scheduled)

Not part of any milestone yet. Nothing here changes current behaviour.

Direction discussed:
- Extra themes in the style of VS Code or Warp: a list of themes where each one is either light or dark. A theme does not need both variants (for example a pink light theme, or several dark themes).
- Light and Dark are the two basic themes and are always available.
- A theme that the computer cannot run (for example on an older Windows version) is not given a substitute: the app tells the user it is unavailable there.
- Theme selection stays in Settings.

Proposed, not yet confirmed:
- Show an unavailable theme as disabled with a short reason under its name, instead of a banner.
- "System" lets the user pick one theme for Windows light mode and one for dark mode; the defaults are Light and Dark.
- If the active theme stops working, fall back to Light or Dark, say so in Settings, and remember the choice.
- Presets only at first: no custom accent colour and no theme file import.
- Error, warning, success and star colours, and the white message body, stay the same in every theme.
- Ship colour-only themes first; a translucent theme later.

To resolve before building:
- Which themes to offer.
- Translucent theme: needs approval as an exception to the "no glassmorphism" style; test Mica/Acrylic support and performance on Windows 10 and 11; decide which surfaces may be translucent (suggested: sidebar and title bar only).
- Contrast must be checked for every theme, including read/unread rows.

## 16. Decided for M5

- **DECIDED (2026-12-11):** no search-scope switch. A search asks Gmail and, in parallel, the local copy; local matches show only while Gmail is pending or unreachable, labelled as coming from this device, and are never mixed with Gmail results. A switch to search only on this device (no query sent to Google) is not built; add it in Settings if wanted.
- **DECIDED:** the M3 rule "in memory only" now has one exception: the sealed local copy described in §4.

## 17. Decided for M6

- **DECIDED:** toasts show sender and subject, with a private mode (only the number and account) and an off switch; none while the window is open and in front.
- **DECIDED:** closing the window keeps Relay running in the tray (a setting, on by default); Quit in the tray stops everything.
- **DECIDED:** when Gmail no longer has history that old, the account starts over from a new baseline and lists are read again. The history id is kept in memory only, so mail that arrives while Relay is closed is not announced afterwards.
