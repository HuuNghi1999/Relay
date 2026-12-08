# M3 notes — reading mail

Delivered in two stages. **M3a (read)** is described here; **M3b (actions)** is not built yet.

## What M3a does

- Gmail API client (threads, labels), bounded retry with backoff for 429/5xx, one forced token refresh on 401.
- Inbox, Starred, Snoozed, Sent, Drafts, Archive, Spam, Trash, and user labels (single account only).
- All Inboxes merges accounts newest first; each row names its account; a failing account shows a banner while
  the others stay visible. 25 conversations per account per page, "Load more".
- Reader with sender address always visible, recipients, date, attachment names (no download yet).
- Refresh on launch, on mailbox/account change, and by button. No background fetching.
- Unread rows differ from read rows by background, text strength, weight and a dot. Each account has a colour
  dot beside its address (list, account switcher, reader, Settings → Accounts). Values are in
  `src/design/tokens.css`.
- **Nothing from mail is written to disk.** Up to 50 opened conversations are kept in memory.

## Safety of message content

Two independent layers:

1. Rust sanitizer (`ammonia`): no scripts, forms, frames, active content, or relative URLs; a CSS property
   allow-list without anything that loads resources or positions over the app; remote images removed unless the
   user asks for that message (https only).
2. `<iframe sandbox="allow-same-origin">` (no `allow-scripts`) with its own `default-src 'none'` CSP and no
   referrer. Links are intercepted and the real address is confirmed before opening; Rust only opens
   `http`, `https`, and `mailto`.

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

## Limitations

- Mailbox lists cost one request per conversation (Gmail's list returns ids only).
- No attachment indicator in the list (metadata responses do not include parts).
- Inline `cid:` images are not shown (attachment download is M4).
- "Archive" is a search (`-in:inbox -in:sent -in:drafts`) and "Snoozed" is `in:snoozed`; **both need to be
  checked against real Gmail.** The API offers no way to snooze or unsnooze.
- Opening a conversation does not mark it read yet (M3b).
- Complex marketing mail may look different from Gmail web: safety wins over fidelity.
- Messages render on a white background in dark mode.

## Acceptance (ROADMAP.md M3)

| Criterion                              | Status                                                       |
| -------------------------------------- | ------------------------------------------------------------ |
| Every cached item is scoped to account | Automated tests (cache keyed by account, purged on removal). |
| All Inboxes identifies the source      | Automated tests. Awaiting a check with real mail.            |
| Core actions update Gmail and local    | **M3b, not built.**                                          |
| Errors and loading states are visible  | Automated tests. Awaiting a check with real mail.            |
