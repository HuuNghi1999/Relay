# SECURITY.md — Relay Desktop

## 1. Security objectives

Relay handles private email and account credentials. Security is a product requirement, not a later enhancement.

Objectives:
- Never collect Gmail passwords.
- Use OAuth with least-privilege scopes.
- Protect refresh/access tokens.
- Isolate accounts.
- Treat email content and attachments as untrusted.
- Avoid leaking email content through logs, notifications, or telemetry.
- Give users clear control over connected accounts and local data.

## 2. OAuth and permissions

- Use Google OAuth 2.0 Authorization Code with PKCE where supported by the chosen desktop flow.
- Use the minimum scopes that support the implemented features.
- Maintain a scope-to-feature matrix.
- Do not request broad scopes merely for convenience.
- Verify current Google verification and restricted-scope requirements before public distribution.
- Explain why permissions are needed before redirecting to Google.
- Never embed a client secret in the frontend or ship a confidential client secret in the desktop binary.
- Validate OAuth state and PKCE verifier during the callback flow.
- Handle revoked consent and token refresh failures cleanly.

Some Gmail scopes, especially those allowing access to message content, may trigger additional Google verification or security assessment requirements for public distribution. This must be investigated before release; do not promise unrestricted public distribution without it.

## 3. Token storage

- Keep tokens out of React state, browser localStorage, IndexedDB, SQLite plaintext columns, and logs.
- Store token material using Windows Credential Manager or another approved OS-backed secret store.
- Store only a non-secret credential reference in SQLite.
- Restrict token access to the Rust core.
- Clear credentials on account disconnect after user confirmation.
- Handle refresh token rotation/replacement safely.

## 4. Local email data

- SQLite is not inherently encrypted.
- Before caching sensitive message bodies, choose an encryption-at-rest solution and define key management.
- Do not hardcode encryption keys.
- Do not claim local cache is encrypted until the implementation and tests prove it.
- The one thing from mail written to disk (M4b) is a message Gmail Drafts could not take. It is encrypted with Windows data protection (DPAPI) under the app data `drafts/` folder and deleted once Gmail has it, or on send, discard or account removal. This does not protect against software running as the same Windows user.
- Attachments (M4c) are saved only where the user picks in a dialog that Rust opens; Rust writes the bytes and marks the file as from the internet (Zone.Identifier). Names are sanitised, risky types are confirmed, and spam attachments are refused.
- Files being attached are read by Rust and held only in memory until the message is sent or the window closes; they are never written to disk here (the encrypted offline copy has text only).
- Opening an attachment is limited to documents and pictures. The file is written to its own folder under the app cache, marked as downloaded (Zone.Identifier), and cleaned up later; executables, scripts, macro files, svg and html are never opened from Relay.
- Mail seen in the app is kept in `mail_cache` (M5b) only as AES-256-GCM output, bound to its account and conversation. The key is random and sealed with DPAPI in its own file, so it protects against other Windows users and a copied disk, not against a program running as the same user. The search index is in memory only. Spam and Trash are never kept. Tests check that no readable text reaches the disk, that moved entries and other keys fail, and that the key file does not hold the key. If the key cannot be protected, nothing is kept.
- Background sync (M6) logs only the kind of failure, never mail. A toast shows sender and subject by default; "Only the number" shows neither. Toasts are shown whether or not the window is open. Toasts are built and clicked in Rust; no new capability was given to the page.
- "Open Relay when Windows starts" is off until the user turns it on; it writes one quoted path under the current user's Run key and nothing elsewhere.
- Release builds contain no DevTools (the `devtools` feature stays off) and block the web page menu and the reload, print, save and inspect keys, also inside the message frame. Text fields keep their edit menu.
- Provide a clear cache deletion flow. Settings → Storage clears the copy (after asking), sets the size limit or turns it off; Gmail is never touched.
- Keep per-account cache ownership explicit.
- Ensure removing an account cannot accidentally delete another account's cache.

## 5. Email HTML and remote content

Email body content is untrusted.

- Render HTML email in a restricted context.
- Prevent scripts and active content from executing.
- Restrict navigation and external resource loading.
- Block remote images by default or require explicit user action, consistent with the product setting.
- Sanitize or safely transform HTML before display.
- Do not expose privileged Tauri commands to the email rendering context.
- Use a strict Content Security Policy appropriate to the app.
- Treat links as untrusted and make external navigation explicit.

## 6. Attachments

- Treat downloaded attachments as untrusted files.
- Do not automatically execute or open attachments.
- Use safe filenames and prevent path traversal.
- Save only to user-selected or app-managed locations.
- Validate file sizes and handle interrupted downloads.
- Do not trust MIME type or file extension alone.

## 7. Notifications and privacy

- Provide a setting to hide sender, subject, and preview text.
- Minimize data included in notification payloads.
- Do not include full email bodies.
- Respect per-account and global notification preferences.
- Notification dismissal must not modify mailbox content.
- Avoid logging notification payloads.

## 8. Logging and diagnostics

- Never log access tokens, refresh tokens, OAuth codes, message bodies, attachment contents, or sensitive recipient lists.
- Use structured logs with redaction.
- Prefer message/account internal IDs over email addresses where practical.
- Diagnostics export must be opt-in and reviewed for sensitive content.

## 9. Tauri boundary

- Keep Tauri capabilities minimal.
- Use narrow commands with typed arguments.
- Validate all input in Rust.
- Avoid arbitrary shell execution and unrestricted filesystem access.
- Keep remote email content isolated from privileged application code.
- Review plugin permissions and update dependencies regularly.

## 10. Account disconnect and data deletion

Clearly distinguish:
- Disconnect account / revoke local access.
- Delete local cached data.
- Delete a message from Gmail.

Removing a connected account must not imply deleting the user's Gmail mailbox. Confirm exactly which local data will be removed before proceeding.
