//! SQLite repository for connected accounts. Every operation is keyed by the
//! stable local `account_id`, never by email address.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::error::AppError;

const UNKNOWN_ACCOUNT: &str = "Unknown account.";
const COLUMNS: &str = "id, google_sub, email, display_name, status, include_in_all_inboxes, \
                       is_default_sender, credential_ref";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    Active,
    /// Consent expired or was revoked; only this account needs reconnecting.
    AuthRequired,
}

impl AccountStatus {
    fn as_str(self) -> &'static str {
        match self {
            AccountStatus::Active => "active",
            AccountStatus::AuthRequired => "auth_required",
        }
    }

    fn parse(value: &str) -> Self {
        // The CHECK constraint limits stored values; anything else is treated
        // as needing attention rather than silently as healthy.
        if value == "active" {
            AccountStatus::Active
        } else {
            AccountStatus::AuthRequired
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub google_sub: String,
    pub email: String,
    pub display_name: Option<String>,
    pub status: AccountStatus,
    pub include_in_all_inboxes: bool,
    pub is_default_sender: bool,
    pub credential_ref: String,
}

#[derive(Debug, Clone)]
pub struct NewAccount {
    pub google_sub: String,
    pub email: String,
    pub display_name: Option<String>,
    pub include_in_all_inboxes: bool,
    pub credential_ref: String,
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        google_sub: row.get(1)?,
        email: row.get(2)?,
        display_name: row.get(3)?,
        status: AccountStatus::parse(&row.get::<_, String>(4)?),
        include_in_all_inboxes: row.get(5)?,
        is_default_sender: row.get(6)?,
        credential_ref: row.get(7)?,
    })
}

pub fn insert(conn: &Connection, new: &NewAccount) -> Result<Account, AppError> {
    conn.execute(
        "INSERT INTO accounts
             (google_sub, email, display_name, include_in_all_inboxes, is_default_sender, credential_ref)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![
            new.google_sub,
            new.email,
            new.display_name,
            new.include_in_all_inboxes,
            new.credential_ref
        ],
    )?;
    get(conn, conn.last_insert_rowid())
}

pub fn get(conn: &Connection, id: i64) -> Result<Account, AppError> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM accounts WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or(AppError::InvalidInput(UNKNOWN_ACCOUNT))
}

pub fn find_by_sub(conn: &Connection, google_sub: &str) -> Result<Option<Account>, AppError> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM accounts WHERE google_sub = ?1"),
            [google_sub],
            from_row,
        )
        .optional()?)
}

/// All accounts in the order they were connected.
pub fn list(conn: &Connection) -> Result<Vec<Account>, AppError> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM accounts ORDER BY id"))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Refreshes profile data after a (re)connect and marks the account healthy.
pub fn update_identity(
    conn: &Connection,
    id: i64,
    email: &str,
    display_name: Option<&str>,
) -> Result<(), AppError> {
    expect_one(conn.execute(
        "UPDATE accounts SET email = ?2, display_name = ?3, status = 'active' WHERE id = ?1",
        params![id, email, display_name],
    )?)
}

pub fn set_status(conn: &Connection, id: i64, status: AccountStatus) -> Result<(), AppError> {
    expect_one(conn.execute(
        "UPDATE accounts SET status = ?2 WHERE id = ?1",
        params![id, status.as_str()],
    )?)
}

pub fn set_include_in_all_inboxes(
    conn: &Connection,
    id: i64,
    include: bool,
) -> Result<(), AppError> {
    expect_one(conn.execute(
        "UPDATE accounts SET include_in_all_inboxes = ?2 WHERE id = ?1",
        params![id, include],
    )?)
}

/// Makes `id` the only default sender. Atomic: an unknown id changes nothing.
pub fn set_default_sender(conn: &mut Connection, id: i64) -> Result<(), AppError> {
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE accounts SET is_default_sender = 0 WHERE is_default_sender = 1",
        [],
    )?;
    expect_one(tx.execute(
        "UPDATE accounts SET is_default_sender = 1 WHERE id = ?1",
        [id],
    )?)?;
    tx.commit()?;
    Ok(())
}

/// Removes one account's local row. Remote Gmail data is never touched.
pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
    expect_one(conn.execute("DELETE FROM accounts WHERE id = ?1", [id])?)
}

fn expect_one(changed: usize) -> Result<(), AppError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(AppError::InvalidInput(UNKNOWN_ACCOUNT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations;

    fn conn() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::run(&mut c).unwrap();
        c
    }

    fn new(sub: &str) -> NewAccount {
        NewAccount {
            google_sub: sub.into(),
            email: format!("{sub}@example.test"),
            display_name: None,
            include_in_all_inboxes: true,
            credential_ref: format!("ref-{sub}"),
        }
    }

    #[test]
    fn inserts_and_lists_accounts_in_connection_order() {
        let c = conn();
        let a = insert(&c, &new("a")).unwrap();
        let b = insert(&c, &new("b")).unwrap();
        assert_eq!(a.status, AccountStatus::Active);
        assert_eq!(list(&c).unwrap(), vec![a.clone(), b]);
        assert_eq!(find_by_sub(&c, "a").unwrap(), Some(a));
        assert_eq!(find_by_sub(&c, "zzz").unwrap(), None);
    }

    #[test]
    fn google_identity_cannot_be_connected_twice() {
        let c = conn();
        insert(&c, &new("a")).unwrap();
        let mut dup = new("a");
        dup.credential_ref = "other".into();
        assert!(insert(&c, &dup).is_err());
    }

    #[test]
    fn ids_are_never_reused_after_removal() {
        let c = conn();
        let first = insert(&c, &new("a")).unwrap();
        delete(&c, first.id).unwrap();
        assert!(insert(&c, &new("b")).unwrap().id > first.id);
    }

    #[test]
    fn status_and_removal_affect_only_the_named_account() {
        let c = conn();
        let a = insert(&c, &new("a")).unwrap();
        let b = insert(&c, &new("b")).unwrap();

        set_status(&c, a.id, AccountStatus::AuthRequired).unwrap();
        assert_eq!(get(&c, b.id).unwrap().status, AccountStatus::Active);

        delete(&c, a.id).unwrap();
        assert_eq!(list(&c).unwrap(), vec![b]);
    }

    #[test]
    fn reconnecting_updates_profile_and_restores_active_status() {
        let c = conn();
        let a = insert(&c, &new("a")).unwrap();
        set_status(&c, a.id, AccountStatus::AuthRequired).unwrap();
        update_identity(&c, a.id, "new@example.test", Some("New Name")).unwrap();
        let after = get(&c, a.id).unwrap();
        assert_eq!(after.status, AccountStatus::Active);
        assert_eq!(after.email, "new@example.test");
        assert_eq!(after.display_name.as_deref(), Some("New Name"));
    }

    #[test]
    fn there_is_at_most_one_default_sender() {
        let mut c = conn();
        let a = insert(&c, &new("a")).unwrap();
        let b = insert(&c, &new("b")).unwrap();
        set_default_sender(&mut c, a.id).unwrap();
        set_default_sender(&mut c, b.id).unwrap();
        assert!(!get(&c, a.id).unwrap().is_default_sender);
        assert!(get(&c, b.id).unwrap().is_default_sender);

        // Unknown id: rolled back, the previous default stays.
        assert!(set_default_sender(&mut c, 999).is_err());
        assert!(get(&c, b.id).unwrap().is_default_sender);
    }

    #[test]
    fn operations_on_unknown_accounts_are_errors() {
        let c = conn();
        assert!(get(&c, 1).is_err());
        assert!(delete(&c, 1).is_err());
        assert!(set_status(&c, 1, AccountStatus::Active).is_err());
        assert!(set_include_in_all_inboxes(&c, 1, false).is_err());
    }
}
