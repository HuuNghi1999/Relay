# M3 notes — reading mail

Delivered in two stages: **M3a (read)** and **M3b (actions)**. Both parts of M3b are built; see below.

## What M3a does

- Gmail API client (threads, labels), bounded retry with backoff for 429/5xx, one forced token refresh on 401.
- Inbox, Starred, Snoozed, Sent, Drafts, Archive, Spam, Trash, and user labels (single account only).
- All Inboxes merges accounts newest first; each row names its account; a failing account shows a banner while
  the others stay visible. 25 conversations per account per page, "Load more".
- Each account is asked on its own. After 2 seconds the list shows what has arrived and names the accounts still
  loading; one that answers later is inserted only when you press "Show mail", so rows do not move under the
  pointer. Retry asks the failed account only.
- Reader with sender address always visible, recipients, date, attachment names (no download yet).
- Refresh on launch, on mailbox/account change, and by button. No background fetching.
- Unread rows differ from read rows by background, text strength, weight and a dot. Each account has a colour
  dot beside its address (list, account switcher, reader, Settings → Accounts). Values are in
  `src/design/tokens.css`.
- **Nothing from mail is written to disk.** Up to 50 opened conversations are kept in memory.

## Inbox categories

- The Inbox is shown "By category" (default) or "All in one list", chosen with the buttons beside Refresh or in
  Settings → Inbox. The choice and the hidden tabs are stored in `app_settings`.
- A category tab lists `INBOX` with `category:<name>`. Primary lists `INBOX` without the other **visible**
  categories, so mail with no category and mail of hidden tabs appear there.
- Tab numbers are unread conversations, counted with one id-only request per tab and account (shown as "99+"
  beyond 99). They are best effort: a failed request adds nothing.
- A visited tab keeps its list and scroll position until Refresh, or until you leave the mailbox.
- **To check with real accounts:** that each tab matches Gmail web, including when tabs are turned off in Gmail.
  A conversation whose messages fall in different categories may appear on more than one tab.
- Not built: notification settings per category (M6).

## Actions (M3b)

- In the reader: star and remove star, mark unread, archive or move to Inbox, report spam or "Not spam", move to
  Trash or restore. Opening an unread conversation marks it read.
- Rows and counts change only after Gmail accepts. A failure is shown and nothing changes on screen.
- Moving a conversation offers Undo until you refresh, leave the mailbox, or move another one.
- A new star goes on the newest message, as in Gmail; removing it clears every star in the conversation.
- Nothing is deleted permanently. Actions are not queued while offline.
- In the list: a star button on every row, a checkbox per row and "Select all loaded". The selection bar offers only
  what applies. Conversations are changed one at a time, each in its own account; those that fail stay selected and
  are counted. Opening a conversation, changing tab or layout, and Refresh clear the selection.
- Keys in the list: J / K next and previous, Enter opens, X selects, S stars, Escape clears the selection. They are
  not listed anywhere in the app yet, and there are none in the reader.
- Labels: the user's existing labels can be added and removed, from the selection bar or the reader. Label ids belong
  to an account, so the selection must be from one account. Rust refuses system labels.
- Move to tab: for Inbox conversations, with Undo. It sets one `CATEGORY_*` label and removes the others.
- **Not built:** creating, renaming or deleting labels; showing labels on rows; "select all" beyond what is loaded.
- **To check with real mail:** each action against Gmail web, including Undo of Trash and of spam, starring a long
  conversation from the list, and that moving between tabs matches Gmail.

## Safety of message content

Two independent layers:

1. Rust sanitizer (`ammonia`): no scripts, forms, frames, active content, or relative URLs; a CSS property
   allow-list without anything that loads resources or positions over the app; remote images removed unless the
   user asks for that message (https only).
2. `<iframe sandbox="allow-same-origin">` (no `allow-scripts`) with its own `default-src 'none'` CSP and no
   referrer. Links are intercepted and the real address is confirmed before opening; Rust only opens
   `http`, `https`, and `mailto`.

### Fidelity

- Mail that is not spam may also hide content (`max-height`, `min-height`, `overflow`, `opacity`, `visibility`),
  which newsletters use for preview text. A `background` is kept only when it is a plain colour.
- An image that is blocked or not allowed shows its description as a small label instead of a broken-image icon.
- The message's `<style>` blocks are kept in part (`src-tauri/src/mail/css.rs`), with `class` for them to match.
  The result is rebuilt from selectors, `@media` queries and the allowed properties only; `url()`, `@import`,
  `@font-face`, escapes and `<` cannot be written in it. Dark-mode queries are dropped because the frame is white.
- Spam gets no style sheet and no classes.
- **Still different from Gmail web:** web fonts, background images, floats and positioning are removed.

### Spam

A message with Gmail's `SPAM` label is treated more strictly, decided in Rust for each message:

- remote images are never loaded, even if a request asks for them;
- every link is replaced by its text followed by the real address. A final pass removes `a`, `area` and `map`,
  so nothing can be clicked whatever the rewrite produced;
- the address is shown in ASCII: look-alike domain names appear as punycode and hidden direction characters are
  percent-encoded;
- the reader shows a warning and no "Load images"; the Spam mailbox shows a notice and has no unread count.

Not decided: whether spam attachments stay blocked once downloading exists (M4). The confirmation dialog for
links in other mail still shows the address as written, without the punycode form.

Checked in a real Chromium page using the app's CSP: scripts and `onerror` did not run, a form could not
submit, and the app received the link click. Not yet checked inside the packaged WebView2 app.

**CSP change to review:** the app CSP now allows `img-src https:` (previously `'self' data:`). Frames inherit the
app's policy, so without this "Load images" could not work. The frame's own CSP still blocks remote images until
the user opts in, and the app UI itself loads no remote images.

Loading images contacts the sender's server directly, which reveals your IP address and that you opened the
message. A privacy proxy is not part of this design.

Settings → Inbox has "Load images automatically", **off by default**. When on, HTTPS images load in every opened
message that is not spam, including tracking pixels. Rust reads the setting; if it cannot, images stay blocked.
Plain `http` images are never loaded.

## Limitations

- Mailbox lists cost one request per conversation (Gmail's list returns ids only). Gmail allows each user 6,000
  quota units a minute and a new page of 25 costs about 1,000 per account, so opening many tabs or mailboxes
  quickly can still be refused. Rows whose `historyId` is unchanged are reused from memory; a refused request is
  retried after 2, 4 and 8 seconds, then the list says Gmail is limiting requests. **To check with real mail:**
  that a row changed in Gmail web (read, starred) updates here after Refresh.
- Requests are also paced (`src-tauri/src/mail/pacer.rs`): each account spends at most 5,600 units in any minute
  and waits beyond that. The newest list and opening a conversation come first; tab numbers and lists you have
  left stop at 4,200. A list still loading after 6 seconds says why. Only this run's requests are counted, a
  list you left still finishes in the background. The lasting fix is the local cache and incremental sync (M5, M6).
- Development builds print the status and reason code of a failed Gmail request to the terminal, never content.
- No attachment indicator in the list (metadata responses do not include parts).
- Inline `cid:` images are not shown (attachment download is M4).
- "Archive" is a search (`-in:inbox -in:sent -in:drafts`) and "Snoozed" is `in:snoozed`; **both need to be
  checked against real Gmail.** The API offers no way to snooze or unsnooze.
- Complex marketing mail may look different from Gmail web: safety wins over fidelity.
- Messages render on a white background in dark mode.

## Acceptance (ROADMAP.md M3)

| Criterion                              | Status                                                                       |
| -------------------------------------- | ---------------------------------------------------------------------------- |
| Every cached item is scoped to account | Automated tests (cache keyed by account, purged on removal).                 |
| All Inboxes identifies the source      | Automated tests. Awaiting a check with real mail.                            |
| Core actions update Gmail and local    | Automated tests, including bulk and labels. Awaiting a check with real mail. |
| Errors and loading states are visible  | Automated tests. Awaiting a check with real mail.                            |
