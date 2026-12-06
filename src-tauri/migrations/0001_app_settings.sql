-- Application-wide key/value settings (non-secret). Account-scoped settings
-- arrive with the accounts table in M2.
CREATE TABLE app_settings (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;
