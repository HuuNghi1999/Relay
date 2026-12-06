//! Spike: SQLite via `rusqlite` (bundled), migrations, and FTS5 availability.
//!
//! Migration strategy under evaluation: an ordered list of SQL steps applied
//! inside one transaction each, tracked with `PRAGMA user_version`. Spike data
//! is synthetic and lives in memory.

use rusqlite::Connection;

/// Ordered migrations; index + 1 is the schema version after applying it.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE accounts (
        id INTEGER PRIMARY KEY,
        google_sub TEXT NOT NULL UNIQUE
     );
     CREATE TABLE messages (
        account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        gmail_message_id TEXT NOT NULL,
        subject TEXT NOT NULL,
        PRIMARY KEY (account_id, gmail_message_id)
     );",
    "CREATE VIRTUAL TABLE messages_fts USING fts5(subject, content='');",
];

pub fn migrate(conn: &mut Connection) -> rusqlite::Result<i64> {
    conn.pragma_update(None, "foreign_keys", true)?;
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    conn.pragma_query_value(None, "user_version", |r| r.get(0))
}

fn run() -> rusqlite::Result<String> {
    let mut conn = Connection::open_in_memory()?;
    let version = migrate(&mut conn)?;
    // Idempotent: a second run must be a no-op.
    if migrate(&mut conn)? != version {
        return Err(rusqlite::Error::InvalidQuery);
    }

    conn.execute(
        "INSERT INTO accounts (id, google_sub) VALUES (1, 'sub-a')",
        [],
    )?;
    conn.execute(
        "INSERT INTO messages VALUES (1, 'm1', 'Quarterly security alert')",
        [],
    )?;
    conn.execute(
        "INSERT INTO messages_fts (rowid, subject) VALUES (1, 'Quarterly security alert')",
        [],
    )?;
    let hits: i64 = conn.query_row(
        "SELECT count(*) FROM messages_fts WHERE messages_fts MATCH 'security'",
        [],
        |r| r.get(0),
    )?;
    Ok(format!(
        "SQLite {} · schema v{version} · FTS5 match hits: {hits}",
        rusqlite::version()
    ))
}

pub fn check() -> Result<String, String> {
    run().map_err(|e| format!("sqlite: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&mut conn).unwrap(), MIGRATIONS.len() as i64);
        assert_eq!(migrate(&mut conn).unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn fts5_is_available() {
        assert!(check().unwrap().contains("FTS5 match hits: 1"));
    }

    #[test]
    fn message_identity_is_scoped_per_account() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO accounts (id, google_sub) VALUES (1,'a'),(2,'b')",
            [],
        )
        .unwrap();
        // Same Gmail message id under two accounts is allowed...
        conn.execute("INSERT INTO messages VALUES (1,'m','s'),(2,'m','s')", [])
            .unwrap();
        // ...but not twice within one account.
        assert!(
            conn.execute("INSERT INTO messages VALUES (1,'m','s')", [])
                .is_err()
        );
    }

    #[test]
    fn removing_an_account_only_removes_its_own_messages() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO accounts (id, google_sub) VALUES (1,'a'),(2,'b')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO messages VALUES (1,'m','s'),(2,'m','s')", [])
            .unwrap();
        conn.execute("DELETE FROM accounts WHERE id = 1", [])
            .unwrap();
        let left: i64 = conn
            .query_row(
                "SELECT count(*) FROM messages WHERE account_id = 2",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 1);
    }
}
