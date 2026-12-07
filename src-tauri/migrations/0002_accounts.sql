-- Connected Gmail accounts. Non-secret metadata only: tokens live in the OS
-- credential store and are found through `credential_ref`.
CREATE TABLE accounts (
    -- AUTOINCREMENT: an id is never reused, even after its account is removed.
    id                     INTEGER PRIMARY KEY AUTOINCREMENT,
    -- Stable Google identity. Email addresses can change and are not keys.
    google_sub             TEXT NOT NULL UNIQUE CHECK (length(google_sub) > 0),
    email                  TEXT NOT NULL CHECK (length(email) > 0),
    display_name           TEXT,
    status                 TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'auth_required')),
    include_in_all_inboxes INTEGER NOT NULL CHECK (include_in_all_inboxes IN (0, 1)),
    is_default_sender      INTEGER NOT NULL CHECK (is_default_sender IN (0, 1)),
    -- Random, non-secret lookup name in the credential store.
    credential_ref         TEXT NOT NULL UNIQUE CHECK (length(credential_ref) > 0),
    created_at             INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

-- At most one default sending account.
CREATE UNIQUE INDEX accounts_one_default_sender ON accounts (is_default_sender)
    WHERE is_default_sender = 1;
