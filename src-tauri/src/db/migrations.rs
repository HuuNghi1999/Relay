//! Ordered, forward-only SQL migrations tracked with `PRAGMA user_version`.
//!
//! Each migration runs in its own transaction, so a failing step leaves the
//! database at the last good version. A database newer than this build knows
//! about is refused rather than silently used (downgrade protection).

use rusqlite::Connection;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// All migrations shipped with the app. Versions must be 1..=N with no gaps.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "app_settings",
        sql: include_str!("../../migrations/0001_app_settings.sql"),
    },
    Migration {
        version: 2,
        name: "accounts",
        sql: include_str!("../../migrations/0002_accounts.sql"),
    },
    Migration {
        version: 3,
        name: "mail_cache",
        sql: include_str!("../../migrations/0003_mail_cache.sql"),
    },
];

#[derive(Debug)]
pub enum MigrationError {
    /// The migration list itself is malformed (a programming error).
    InvalidList(&'static str),
    /// The database was created by a newer build.
    DatabaseTooNew {
        found: i64,
        supported: i64,
    },
    /// A specific migration failed and was rolled back.
    Failed {
        version: i64,
        name: &'static str,
        source: rusqlite::Error,
    },
    Sqlite(rusqlite::Error),
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MigrationError::InvalidList(why) => write!(f, "invalid migration list: {why}"),
            MigrationError::DatabaseTooNew { found, supported } => {
                write!(
                    f,
                    "database schema v{found} is newer than supported v{supported}"
                )
            }
            MigrationError::Failed {
                version,
                name,
                source,
            } => write!(f, "migration {version} ({name}) failed: {source}"),
            MigrationError::Sqlite(e) => write!(f, "migration setup failed: {e}"),
        }
    }
}

impl std::error::Error for MigrationError {}

impl From<rusqlite::Error> for MigrationError {
    fn from(e: rusqlite::Error) -> Self {
        MigrationError::Sqlite(e)
    }
}

pub fn run(conn: &mut Connection) -> Result<i64, MigrationError> {
    run_with(conn, MIGRATIONS)
}

pub fn run_with(conn: &mut Connection, migrations: &[Migration]) -> Result<i64, MigrationError> {
    for (i, m) in migrations.iter().enumerate() {
        if m.version != (i as i64) + 1 {
            return Err(MigrationError::InvalidList(
                "versions must be contiguous from 1",
            ));
        }
    }
    let supported = migrations.len() as i64;
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if current > supported {
        return Err(MigrationError::DatabaseTooNew {
            found: current,
            supported,
        });
    }
    for m in &migrations[current as usize..] {
        apply(conn, m).map_err(|source| MigrationError::Failed {
            version: m.version,
            name: m.name,
            source,
        })?;
    }
    Ok(supported)
}

/// Applies one migration atomically; dropping the transaction on error rolls it back.
fn apply(conn: &mut Connection, m: &Migration) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(m.sql)?;
    tx.pragma_update(None, "user_version", m.version)?;
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(conn: &Connection) -> i64 {
        conn.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [name],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            == 1
    }

    #[test]
    fn shipped_migrations_are_well_formed() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert_eq!(run(&mut conn).unwrap(), MIGRATIONS.len() as i64);
        assert!(table_exists(&conn, "app_settings"));
    }

    #[test]
    fn running_twice_is_a_no_op() {
        let mut conn = Connection::open_in_memory().unwrap();
        run(&mut conn).unwrap();
        conn.execute("INSERT INTO app_settings VALUES ('k','v')", [])
            .unwrap();
        run(&mut conn).unwrap();
        let n: i64 = conn
            .query_row("SELECT count(*) FROM app_settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn upgrades_an_older_database_and_keeps_data() {
        let v1 = Migration {
            version: 1,
            name: "a",
            sql: "CREATE TABLE a (x INTEGER);",
        };
        let v2 = Migration {
            version: 2,
            name: "b",
            sql: "CREATE TABLE b (y INTEGER);",
        };
        let mut conn = Connection::open_in_memory().unwrap();
        run_with(&mut conn, std::slice::from_ref(&v1)).unwrap();
        conn.execute("INSERT INTO a VALUES (7)", []).unwrap();

        assert_eq!(run_with(&mut conn, &[v1, v2]).unwrap(), 2);
        assert!(table_exists(&conn, "b"));
        let kept: i64 = conn.query_row("SELECT x FROM a", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, 7);
    }

    #[test]
    fn failing_migration_rolls_back_and_keeps_last_good_version() {
        let ok = Migration {
            version: 1,
            name: "ok",
            sql: "CREATE TABLE good (x INTEGER);",
        };
        let bad = Migration {
            version: 2,
            name: "bad",
            sql: "CREATE TABLE half_done (x INTEGER); THIS IS NOT SQL;",
        };
        let mut conn = Connection::open_in_memory().unwrap();
        assert!(run_with(&mut conn, &[ok, bad]).is_err());
        assert_eq!(version(&conn), 1);
        assert!(!table_exists(&conn, "half_done"));
    }

    #[test]
    fn refuses_a_database_from_a_newer_build() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 99_i64).unwrap();
        assert!(matches!(
            run(&mut conn),
            Err(MigrationError::DatabaseTooNew { found: 99, .. })
        ));
    }

    #[test]
    fn rejects_non_contiguous_versions() {
        let gap = Migration {
            version: 2,
            name: "gap",
            sql: "SELECT 1;",
        };
        let mut conn = Connection::open_in_memory().unwrap();
        assert!(matches!(
            run_with(&mut conn, &[gap]),
            Err(MigrationError::InvalidList(_))
        ));
    }
}
