# M4 notes — compose, drafts and attachments

Three stages: **M4a (compose and send)**, M4b (drafts), M4c (attachments). Only M4a is built. Decisions are in
`OPEN_QUESTIONS.md` under "Decided for M4".

## What M4a does

- New message from the sidebar or the C key; Reply, Reply all and Forward under an open conversation, answering
  its newest message. None of the three is offered for spam, and Rust refuses it as well.
- A new message starts from the selected account, or the default sender in All Inboxes, and the account can be
  changed. A reply or forward always uses the account that holds the conversation. "From" is always shown.
- Plain text only. Quoted originals are converted to text. A reply keeps the history folded behind "•••"; it is
  still sent, and unfolding it lets you edit or remove it. It folds back while it is unchanged. A forward shows it from the start.
  Reply-To is honoured and your own address is left out.
- When reading, quoted history at the end of a message is folded behind "•••" (plain ">" quotes and the Gmail and
  Apple Mail containers). Forwarded messages, replies written between quotes and spam are shown in full.
- The compose window does not block the app. One message at a time: while one is waiting or has failed, another
  cannot be started.
- Undo Send holds the message for 10 seconds by default (Settings → Sending: off, 5, 10 or 30). Ctrl+Enter sends.
- The send notice sits at the bottom in inverted colours. "Message sent." has a green tick and stays 8 seconds
  unless closed; a failed or unconfirmed send is tinted red or amber and stays until the message is opened.

## Sending safely

- "Message sent." appears only after Gmail accepts the message.
- A send is never retried automatically. If Gmail did not receive it, it is shown as "Not sent" and kept.
- If the answer was lost (server error, dropped connection), Relay searches for the message by its Message-ID. If
  it is not found, the message may or may not have been sent, and Relay says so.
- Retrying an unchanged message reuses its id, so Relay looks for it before sending again. Editing it first makes
  it a new message; the warning to check Sent stays.
- Rust validates recipients and headers (no line breaks, at most 100 recipients, body at most 1 MiB).
- Nothing about a message being written or sent is logged or stored on disk.

## Limitations

- **Drafts are not saved yet (M4b).** Quitting Relay loses a message being written, one waiting for Undo Send,
  and one that failed.
- **No attachments yet (M4c).** Forwarding does not carry the original's attachments.
- No formatting, signatures or contact suggestions. Reply and forward act on the newest message only.
- The list does not refresh itself after a send; use Refresh.

## To check with a real account

- A reply stays in the same conversation, in Relay and in Gmail web, and at the recipient's side.
- The sender name the recipient sees.
- That Gmail keeps Relay's Message-ID: send, then search Gmail for `rfc822msgid:` with the value shown in
  "Show original". The duplicate check after a lost answer depends on it.
- Subjects and body with Vietnamese text and emoji.
- The quota cost assumed for sending (`src-tauri/src/mail/pacer.rs`) has not been verified.
