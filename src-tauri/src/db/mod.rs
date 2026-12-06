//! Local SQLite access. All SQL lives behind repositories (see `settings`),
//! never in UI-facing code. Commands run DB work off the main thread via
//! `Db::run`.

pub mod migrations;

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::error::AppError;

/// Shared handle to the application database.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    /// Opens (creating if needed) the database file, applies pragmas, and
    /// runs all pending migrations.
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let mut conn = Connection::open(path)?;
        Self::init(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory()?;
        Self::init(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn init(conn: &mut Connection) -> Result<(), AppError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        // journal_mode returns a row, so it cannot go through pragma_update.
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        migrations::run(conn).map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
    }

    /// Runs `f` with the connection on a blocking thread, so slow SQL never
    /// stalls the async runtime or the UI.
    pub async fn run<T, F>(&self, f: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, AppError> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tauri::async_runtime::spawn_blocking(move || {
            let mut guard = conn
                .lock()
                .map_err(|_| AppError::Internal("database lock poisoned".into()))?;
            f(&mut guard)
        })
        .await
        .map_err(|e| AppError::Internal(format!("database task failed: {e}")))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{self, Theme};

    #[test]
    fn run_executes_work_on_a_blocking_thread_and_returns_the_result() {
        let db = Db::open_in_memory().unwrap();
        let theme = tauri::async_runtime::block_on(async {
            db.run(|c| settings::save_theme(c, Theme::Dark)).await?;
            db.run(|c| settings::load(c)).await
        })
        .unwrap()
        .theme;
        assert_eq!(theme, Theme::Dark);
    }

    #[test]
    fn errors_from_the_closure_are_propagated() {
        let db = Db::open_in_memory().unwrap();
        let result = tauri::async_runtime::block_on(db.run(|c| {
            c.execute("INSERT INTO no_such_table VALUES (1)", [])
                .map_err(Into::into)
        }));
        assert!(matches!(result, Err(AppError::Storage(_))));
    }
}
