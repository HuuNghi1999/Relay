# UI_UX_SPEC.md — Relay Desktop

## 1. Design source

This specification is based on the supplied one-page Relay design board PDF. The board includes multiple desktop screens and state examples. Some fine print is too small to read reliably; details not clearly visible are called out as proposed behavior.

## 2. Visual direction

- Product name shown in the design: **Relay**.
- Windows desktop application.
- Clean, concise, productivity-focused interface with minimal decorative clutter.
- Light and Dark appearances are represented in the board.
- Product requirement: Light, Dark, and System theme modes.
- Use a consistent component system, spacing, typography, and semantic colors.
- Preserve the existing Figma design as the visual source of truth during implementation. Do not redesign screens without approval.

## 3. Main application shell

### Left navigation
The design shows a mailbox navigation area with:
- Inbox and unread count.
- Starred.
- Other mailbox folders and labels.
- Account identity and account management entry.
- Settings.

The exact final ordering and all navigation labels should follow the Figma source when inspectable.

### Main content
- Search field for mail, senders, and labels.
- Compose action.
- Email list with sender, subject, preview, time, unread state, and indicators.
- Toolbar for selection and mailbox actions.
- Clear distinction between selected and unread messages.

### Reading area
- Thread details and message content.
- Sender identity and message metadata.
- Actions including archive and snooze.
- Back to Inbox navigation.

### Compose
- New message view.
- From account.
- Recipient fields.
- Message body.
- Discard, Save draft, and Send email actions.
- Draft saved feedback.

## 4. Multi-account UI

The design board explicitly shows three example accounts:
- `alex.mercer@studio.dev`
- `alex.mercer.personal@gmail.com`
- `design-ops@studio.dev`

These are design sample identities, not real account requirements.

Visible account states include:
- Synced.
- Cached only.
- Auth expired / Reconnect.
- Multiple accounts live and one account offline/cached.
- All Inboxes with a combined count and account-specific counts.
- Account inclusion in All Inboxes.

Required implementation behavior:
- Every item in All Inboxes must carry an account identity.
- Account switching must update mailbox context.
- Reconnect is scoped to the affected account.
- Removing an account requires confirmation and must explain that Gmail mailbox data is not deleted.
- Local cached data removal must be separately explained.

## 5. Mail organization

The design direction includes:
- Inbox.
- Starred.
- Snoozed.
- Drafts.
- Archive.
- Spam.
- Trash.
- Labels.
- Categories.

Label management includes a label name input and Create action. Additional edit/delete/color behavior is in the broader product scope and should be designed consistently with the existing board.

## 6. Search

The board shows a search query example: `from:sarah has:attachment`.

Requirements:
- Search input supports Gmail-style query text.
- Search filters include Unread and Has attachment.
- Clear and Search actions.
- Results should identify the account when searching across multiple accounts.
- Empty and failed search states must be designed.

## 7. Notification center and Windows toast

The board shows an in-app notification center with:
- Notification count.
- Mark all read.
- Clear all.
- Individual notification content.

It also shows a Windows-style new-email notification example with:
- Sender: GitHub.
- Subject: New security alert.
- Preview: A new security alert requires your attention.
- Actions: Open email and Mark as read.

Required behavior:
- Notification click opens the correct account and message/thread.
- Mark as read performs the mailbox action.
- Dismiss/clear notification must not delete email.
- Privacy mode can hide sender and message content.
- Coalesce bursts of incoming messages where practical.
- Native toast rendering is controlled partly by Windows; treat the Figma screen as a reference, not a promise of pixel-identical rendering.

## 8. Settings

The board includes settings areas for:
- Appearance and preferences.
- Gmail accounts.
- Notifications.
- Synchronization.
- Privacy/security.

The board also shows:
- Add Gmail account.
- Default sending address.
- Sending accounts available.
- Enable Windows 11 notifications for an account.
- Include account in All Inboxes combined view.
- Changes apply immediately across open windows without restarting.

Implement settings as persistent, clearly grouped preferences. Exact control details should follow the Figma design where legible.

## 9. Background and System Tray

The design direction includes:
- Running quietly in the background.
- New emails sync and appear in Inbox.
- System Tray access and notification controls.
- Quit as a distinct action from closing the window.

Tray menu actions:
- Open Relay.
- Check for new emails.
- Pause/Resume notifications.
- Sync status.
- Settings.
- Quit.

Tray states:
- Normal.
- Unread.
- Syncing.
- Offline.

## 10. Operational states

The design board includes an “Empty, Loading & Error States” collection described as 10 reusable states. Visible examples and surrounding content indicate the need for:
- Empty states.
- Loading states.
- Offline/cached states.
- Authentication expired.
- Sync errors.
- Send failures.
- Draft save/recovery.
- Confirmation dialogs for destructive actions.
- Account removal and local cache clearing confirmations.

Do not invent exact copy for states not legible in the board. Use concise, actionable language consistent with the product.

## 11. Themes and desktop behavior

- Support Light, Dark, and System.
- Theme changes should apply consistently across the application.
- Design for Windows desktop window resizing.
- Keep navigation and email reading usable at common desktop resolutions.
- Keyboard focus and shortcuts should be visible and consistent.
- Avoid mobile-first layouts.

## 12. UI implementation notes

- Use the Figma file as the source for exact spacing, colors, typography, and component dimensions when available to the coding agent.
- If the agent cannot access Figma, it must not invent exact pixel values. It should use the supplied exported design assets/screenshots and document assumptions.
- Keep UI components separate from Gmail API and synchronization logic.
- Provide explicit loading, empty, error, offline, and success states for async operations.
