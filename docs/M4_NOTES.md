# M4 notes — compose, drafts and attachments

Three stages: **M4a (compose and send)**, **M4b (drafts)**, M4c (attachments). M4a and M4b are built. Decisions are in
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

## Drafts (M4b)

- A message is saved to Gmail Drafts 2 seconds after typing pauses, and when Send starts the Undo delay. An
  untouched message is never saved. "Close" keeps the draft; "Discard" deletes it from Gmail after asking.
- If saving fails, one copy of that message is kept in `drafts/` under the app data folder, encrypted with Windows
  data protection (only this Windows user can read it). Relay retries every 30 seconds and removes the file once
  Gmail has the draft, or when the message is sent or discarded, or the account is removed.
- On start, a message still in that folder is opened again.
- A draft is continued from the conversation ("Edit draft"), including ones written elsewhere. Drafts with
  attachments cannot be edited here yet. Formatting is lost on saving; the window says so first.
- A draft is sent through Gmail's own send-draft call, so Gmail removes it. If it was already sent or deleted
  elsewhere, Relay sends nothing and says so.

Limits: typing in the last 2 seconds before quitting can be lost. A recipient that is not yet a complete address
is not stored in the Gmail draft. If several messages are waiting on disk, they come back one per start.

## Sending safely

- "Message sent." appears only after Gmail accepts the message.
- A send is never retried automatically. If Gmail did not receive it, it is shown as "Not sent" and kept.
- If the answer was lost (server error, dropped connection), Relay searches for the message by its Message-ID. If
  it is not found, the message may or may not have been sent, and Relay says so.
- Retrying an unchanged message reuses its id, so Relay looks for it before sending again. Editing it first makes
  it a new message; the warning to check Sent stays.
- Rust validates recipients and headers (no line breaks, at most 100 recipients, body at most 1 MiB).
- Nothing about a message being written or sent is logged. The only thing stored on disk is the encrypted copy
  described above.

## Limitations

- **No attachments yet (M4c).** Forwarding does not carry the original's attachments.
- No formatting or signatures. Reply and forward act on the newest message only.
- The list does not refresh itself after a send; use Refresh.

## To check with a real account

- Drafts: the draft appears in Gmail web as you type, only once, and disappears after sending.
- Going offline while writing, quitting, then starting again brings the message back.
- Continuing a draft started in Gmail web, including a reply, keeps it in its conversation.

- A reply stays in the same conversation, in Relay and in Gmail web, and at the recipient's side.
- The sender name the recipient sees.
- That Gmail keeps Relay's Message-ID: send, then search Gmail for `rfc822msgid:` with the value shown in
  "Show original". The duplicate check after a lost answer depends on it.
- Subjects and body with Vietnamese text and emoji.
- The quota cost assumed for sending (`src-tauri/src/mail/pacer.rs`) has not been verified.

## M4c, part 1: saving attachments (2026-12-10)

- Each attachment in a message is a button. Rust opens the "Save as" dialog (tauri-plugin-dialog, called only from Rust; no capability gives the page access to it), then fetches the bytes and writes them where the user chose. The bytes are never written anywhere else and never logged.
- The page sends only account, thread, message, position and the name it showed. Rust looks the attachment up again and refuses if the name no longer matches.
- Attachments of spam cannot be saved ("Not spam" first), as decided for M4.
- File names are untrusted: `mail/filename.rs` removes folders, control and direction-override characters, reserved Windows names and trailing dots, and shortens long names keeping the extension. The user can still type another name in the dialog.
- Types that can run code (exe, scr, bat, js, ps1, docm, ...) ask for confirmation before the dialog opens.
- After saving, what happens is a setting (Settings, Attachments): show the file in its folder (default, Windows Explorer), only open the folder (with the program Windows uses for folders, for people who use another file manager; not verified with one), or do nothing. Opening a file is not affected.
- Saved files get the `Zone.Identifier` stream (ZoneId=3, "from the internet"), so Windows warns before running them. Only works on NTFS; failure is ignored.
- Limit: 50 MB per attachment; quota cost of 40 per download is assumed, like SEND and DRAFT.
- Not done yet: attaching files when writing, forwarding original attachments, editing drafts that have attachments.
- To check with a real account: large attachment (> 1 MB, fetched separately), a small one inline, Vietnamese file names, saving over an existing file.

## M4c, part 2: attaching files (2026-12-10)

- **Attach** in the compose window opens the file dialog from Rust. Rust reads the files and holds them in memory (wiped on drop), per draft. The page only sees names and sizes. Nothing is written to disk.
- Limits: 20 files and 25 MB in all (Gmail's own cap). Names are cleaned the same way as for saving.
- Messages with files are sent as `multipart/mixed`, with an ASCII `filename` and an RFC 8187 `filename*`, so Vietnamese names survive. File content types are not guessed: picked files go as `application/octet-stream`; files taken from received mail keep their (checked) type.
- **Forward** now carries the original attachments (spam is still refused). **Edit draft** now works for drafts with attachments: Rust downloads them into the same list.
- Saving to Gmail Drafts re-uploads the files each time the draft changes. Attaching or removing a file counts as a change and saves after the usual pause.
- While Gmail cannot be reached the encrypted copy on this computer has the text only. The window warns that the files live only in it, so closing it then loses them. Closing after a successful save, or sending, drops the held files; the Gmail draft keeps them.
- To check with a real account: a 10–20 MB file (the JSON `raw` endpoint may reject big drafts; if so, the upload endpoint is needed), several files, Vietnamese names, forwarding a message with inline and large attachments, editing a draft that has files, Undo send with files.
- Not done: guessing content types, drag and drop, inline images, an attachment-size counter.

## M4c: opening attachments (2026-12-10)

- Documents and pictures get an **Open** button next to the chip (pdf, png, jpg, jpeg, gif, webp, bmp, tif, txt, docx, xlsx, pptx). Programs, scripts, macro files, svg, html and archives never do; the check is on the extension of the cleaned name, so `bill.pdf.exe` is refused. Rust checks again, so the page cannot ask for more.
- The file goes to a folder of its own under the app cache (`opened/<random>/`), marked as downloaded (`Zone.Identifier`), so Word and Excel use Protected View and SmartScreen still applies. It is handed to the program Windows picks for that type.
- Old files there are removed at start and on each open (older than an hour); one still open in a viewer stays until a later run.
- Spam attachments cannot be opened, as with saving.
- Still the user's choice, not ours: what the viewer does with the file once it is open.
- csv is not openable (a spreadsheet would read its cells as formulas). If Windows cannot write the "downloaded" mark (for example the cache is not on NTFS), the file is not opened, because Protected View would not apply.

## Recipient suggestions (2026-12-23)

- To, Cc and Bcc offer people from the sending account's own mail: the 50 latest Sent and 30 latest
  Inbox conversations, plus those opened in this run. People you wrote to come first. Matching is on
  the start of a name word or the address, ignoring accents; arrows, Enter, Tab and Escape work.
- No new permission and no Google Contacts. Nothing is written to disk. The mail is read when a
  compose window first opens and reused for 10 minutes; it waits behind other requests, so the first
  suggestions can take a few seconds.
- Spam, Trash, your own address and no-reply addresses are left out.
