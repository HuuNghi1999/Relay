-- Local copy of mail the user has looked at. `sealed` holds AES-256-GCM
-- output only (see src/mail/cache.rs), so no sender, subject or text is
-- readable in this file. Removing an account removes its entries.
CREATE TABLE mail_cache (
    account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    thread_id  TEXT NOT NULL CHECK (length(thread_id) > 0),
    -- 'row' is the list row; 'body' is the text of an opened conversation.
    kind       TEXT NOT NULL CHECK (kind IN ('row', 'body')),
    sealed     BLOB NOT NULL,
    size       INTEGER NOT NULL,
    used_at    INTEGER NOT NULL,
    PRIMARY KEY (account_id, thread_id, kind)
) STRICT, WITHOUT ROWID;

CREATE INDEX mail_cache_used_at ON mail_cache (used_at);
