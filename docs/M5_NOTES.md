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
