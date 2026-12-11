# M5 notes

## M5a: search on Gmail's servers (2026-12-11)

What it does

- The search box above the list is on. Enter or **Search** runs it, **Clear** or Escape ends it, `/` jumps to the box.
- **Unread** and **Has attachment** add `is:unread` and `has:attachment` to what was typed. The header of the results shows the whole query, so nothing is hidden.
- It follows the account chosen in the switcher: "All Inboxes" searches every active account, one account searches only that one. The header says "Gmail search in <All accounts | address>: <query>".
- Results are the usual list: each row names its account, rows open in the reader, and the actions work. After an action the row stays (the search is not a mailbox). Choosing another mailbox ends the search.
- Spam and Trash are left out unless the query asks for them (`in:spam`, `in:trash`, `in:anywhere`), as in Gmail. Results from spam are still shown without images or links.
- One account failing does not hide the others' results; the failure is shown like in other lists. An empty result has its own message.

Decisions

- The query goes to Google as typed (500 characters at most, no control characters). It is not logged and not saved: no search history, in line with "nothing from messages is written to disk".
- Search covers all mail, not only the mailbox being viewed.
- No label picker in this step; `label:name` works because Gmail reads it.

Not done yet (M5b)

- Local full-text search (SQLite FTS5), the cache size policy, clearing the cache, lazy body loading. Local results must be told apart from server results; this step has only server results.
- Date-range controls (the operators `after:` and `before:` work when typed).

## M5b: a protected local copy and search on this device (2026-12-11)

What it does

- Relay keeps a copy of the mail it has shown: the rows of every list page, and the text of each conversation that was opened. Nothing else is fetched in the background (that is M6).
- There is no search-scope switch: a search always asks Gmail. At the same time it looks in the local copy (words typed, every word must match, the last may be unfinished; accents ignored, so "nghi" finds "Nghị"; newest first, 100 at most). Those matches are shown only **while Gmail has not answered** (with a note saying they come from this device and will be replaced) and **when Gmail cannot be reached** (with a note saying so and a Retry). Once Gmail answers, its results replace them. If nothing was kept, the usual loading or offline state shows.
- The command behind it (`mail_threads_list` with the `local` mailbox) never contacts Gmail.
- Settings → **Storage** shows how much is kept, the size limit (Off, 100 MB, 250 MB, 500 MB default, 1 GB) and **Clear local copy** (asks first). Off keeps nothing and clears what was kept. When the limit is reached, the conversations kept least recently go first (down to 90% of the limit).
- Clearing or turning off never touches Gmail. Removing an account removes its copies. Changing a conversation (star, archive, labels, trash, send) drops its local copy so no stale copy is found. Spam and Trash are never kept.

How it is protected (OPEN_QUESTIONS §4, decided with the user)

- On disk: table `mail_cache` in `relay.db`. Every row is AES-256-GCM output only. The associated data names the account, conversation and kind, so an entry moved to another account or conversation fails to open and is deleted at start.
- The 256-bit key is random and sealed with Windows data protection (DPAPI, like the offline draft copy). It is kept in `cache.key` next to the database. It protects against other Windows users and a copied disk, not against a program running as the same user. If the key cannot be read (another Windows user, damaged file), a new key is made and the older entries, which cannot be opened, are removed.
- The search index (SQLite FTS5) exists **only in memory** and is rebuilt from the sealed entries when Relay starts, in the background. Until then local search finds nothing. No readable word of mail is written to disk. The price: start-up reads and decrypts the whole copy (500 MB at most).
- If the key cannot be protected (not Windows, DPAPI failure) nothing is kept and Settings says so.
- Tests prove the disk holds no readable text, that a swapped entry or another key opens nothing, and that the key file does not contain the key.

Decisions

- SQLCipher was not used: building OpenSSL from source on Windows needs Perl and NASM, and it protects the whole file where only mail content needs it.
- Lazy loading: bodies were already fetched only when a conversation is opened; this step keeps them, it does not add background download. Offline reading from the copy is not built: the copy holds text for search, not the full message.
- Per-conversation text is cut at 200,000 characters.
- One cache for all accounts, partitioned by account id, with account removal cascading.

Not done

- Reading a conversation from the local copy while offline, and keeping more than was viewed (background sync, M6).
- Per-account clearing, and a per-account switch to keep nothing.
- Checking on a real mailbox how long start-up takes with a full 500 MB copy.

## To test by hand later (nothing below has been tried in the running app)

- M5a: search with a keyword, then switch on Unread / Has attachment; `from:`, `subject:`, `in:spam`; All Inboxes against one account; one account failing; `/` and Escape.
- M5b, after viewing and opening some mail:
  - a Gmail search shows the matches kept on this device first, then Gmail's results replace them;
  - with the network off, a search of words in opened mail shows the "Gmail could not be reached" note and the kept matches; with nothing kept, the usual offline state;
  - Settings → Storage: numbers, each size limit (a smaller one removes the oldest), Off clears and keeps nothing, Clear local copy asks first;
  - restart Relay, wait a few seconds, and check the kept matches are back (the in-memory index is rebuilt); note how long start-up takes with a large copy;
  - star or archive a conversation and check its stale kept copy no longer appears; remove an account and check its copies are gone;
  - Spam and Trash mail never appears among kept matches.
- Earlier, still unchecked on a real mailbox: M4 items (large attachments, threading, forwarding, Vietnamese file names, quota costs).
- All of M5a and M5b is uncommitted.
