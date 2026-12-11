//! The local mail cache (M5b). What was seen is kept so it can be searched on
//! this device. See `docs/M5_NOTES.md`.
//!
//! * On disk (`mail_cache` table) everything is AES-256-GCM output. The key is
//!   random, sealed with Windows data protection and kept in its own file, so
//!   it never sits beside the data in clear.
//! * The search index (SQLite FTS5) lives **in memory only** and is rebuilt
//!   from the sealed entries when the app starts. No readable word of mail is
//!   ever written to disk.
//! * Gmail is never touched here. Clearing the cache removes local copies only.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::ThreadSummary;
use super::recovery::Seal;
use crate::db::Db;
use crate::error::AppError;

const KEY_BYTES: usize = 32;
const NONCE_BYTES: usize = 12;
/// A conversation's text is cut here before it is kept and indexed.
const MAX_BODY_CHARS: usize = 200_000;
/// Most results one local search returns.
pub const MAX_RESULTS: usize = 100;
/// When full, the oldest entries go until the cache is down to this share.
const TRIM_TO_PERCENT: u64 = 90;

const ROW: &str = "row";
const BODY: &str = "body";

/// The encryption key. It is zeroed when dropped.
pub struct Vault {
    key: Zeroizing<[u8; KEY_BYTES]>,
}

/// Whether the key was made now (so older entries cannot be read).
pub struct Loaded {
    pub vault: Vault,
    pub fresh: bool,
}

impl Vault {
    /// Reads the key file, or makes one. An unreadable key file (another
    /// Windows user, a damaged file) gives a new key and `fresh`.
    pub fn load_or_create(path: &Path, seal: &dyn Seal) -> Result<Loaded, AppError> {
        if let Ok(sealed) = std::fs::read(path)
            && let Some(plain) = seal.open(&sealed).map(Zeroizing::new)
            && plain.len() == KEY_BYTES
        {
            let mut key = Zeroizing::new([0_u8; KEY_BYTES]);
            key.copy_from_slice(&plain);
            return Ok(Loaded {
                vault: Self { key },
                fresh: false,
            });
        }
        let mut key = Zeroizing::new([0_u8; KEY_BYTES]);
        getrandom::fill(key.as_mut_slice()).map_err(|_| AppError::Internal("random".into()))?;
        let sealed = seal
            .seal(key.as_slice())
            .ok_or_else(|| AppError::Storage("cache key could not be protected".into()))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AppError::Storage(e.kind().to_string()))?;
        }
        std::fs::write(path, sealed).map_err(|e| AppError::Storage(e.kind().to_string()))?;
        Ok(Loaded {
            vault: Self { key },
            fresh: true,
        })
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self {
            key: Zeroizing::new([7; KEY_BYTES]),
        }
    }

    fn cipher(&self) -> Result<Aes256Gcm, AppError> {
        Aes256Gcm::new_from_slice(self.key.as_slice())
            .map_err(|_| AppError::Internal("cache key".into()))
    }

    /// nonce followed by the ciphertext. `context` is authenticated, so an
    /// entry cannot be moved to another account, conversation or kind.
    fn seal(&self, context: &[u8], plain: &[u8]) -> Result<Vec<u8>, AppError> {
        let mut nonce = [0_u8; NONCE_BYTES];
        getrandom::fill(&mut nonce).map_err(|_| AppError::Internal("random".into()))?;
        let sealed = self
            .cipher()?
            .encrypt(
                &nonce.into(),
                Payload {
                    msg: plain,
                    aad: context,
                },
            )
            .map_err(|_| AppError::Internal("cache seal".into()))?;
        let mut out = nonce.to_vec();
        out.extend(sealed);
        Ok(out)
    }

    fn open(&self, context: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (nonce, data) = sealed.split_at_checked(NONCE_BYTES)?;
        let nonce: [u8; NONCE_BYTES] = nonce.try_into().ok()?;
        self.cipher()
            .ok()?
            .decrypt(
                &nonce.into(),
                Payload {
                    msg: data,
                    aad: context,
                },
            )
            .ok()
            .map(Zeroizing::new)
    }
}

fn context(account_id: i64, thread_id: &str, kind: &str) -> Vec<u8> {
    format!("{account_id}\0{thread_id}\0{kind}").into_bytes()
}

/// A list row as it is kept.
#[derive(Serialize, Deserialize)]
struct StoredRow {
    senders: Vec<String>,
    subject: String,
    snippet: String,
    date_ms: i64,
    unread: bool,
    starred: bool,
    message_count: u32,
    labels: Vec<String>,
}

impl StoredRow {
    fn of(summary: &ThreadSummary) -> Self {
        Self {
            senders: summary.senders.clone(),
            subject: summary.subject.clone(),
            snippet: summary.snippet.clone(),
            date_ms: summary.date_ms,
            unread: summary.unread,
            starred: summary.starred,
            message_count: summary.message_count,
            labels: summary.labels.clone(),
        }
    }

    fn into_summary(self, account_id: i64, id: String) -> ThreadSummary {
        ThreadSummary {
            account_id,
            id,
            senders: self.senders,
            subject: self.subject,
            snippet: self.snippet,
            date_ms: self.date_ms,
            unread: self.unread,
            starred: self.starred,
            message_count: self.message_count,
            labels: self.labels,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    pub threads: u64,
    pub bytes: u64,
}

pub struct LocalCache {
    db: Db,
    vault: Vault,
    /// Plain text, in memory only. Never saved.
    index: Mutex<Connection>,
    /// Bytes allowed on disk; 0 means the cache is off.
    limit: AtomicU64,
}

const INDEX_SQL: &str = "
CREATE TABLE docs (
    id         INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL,
    thread_id  TEXT NOT NULL,
    date_ms    INTEGER NOT NULL DEFAULT 0,
    row_json   TEXT,
    senders    TEXT NOT NULL DEFAULT '',
    subject    TEXT NOT NULL DEFAULT '',
    snippet    TEXT NOT NULL DEFAULT '',
    body       TEXT NOT NULL DEFAULT '',
    UNIQUE (account_id, thread_id)
);
CREATE VIRTUAL TABLE fts USING fts5(
    senders, subject, snippet, body,
    content = 'docs', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER docs_ai AFTER INSERT ON docs BEGIN
    INSERT INTO fts (rowid, senders, subject, snippet, body)
    VALUES (new.id, new.senders, new.subject, new.snippet, new.body);
END;
CREATE TRIGGER docs_ad AFTER DELETE ON docs BEGIN
    INSERT INTO fts (fts, rowid, senders, subject, snippet, body)
    VALUES ('delete', old.id, old.senders, old.subject, old.snippet, old.body);
END;
CREATE TRIGGER docs_au AFTER UPDATE ON docs BEGIN
    INSERT INTO fts (fts, rowid, senders, subject, snippet, body)
    VALUES ('delete', old.id, old.senders, old.subject, old.snippet, old.body);
    INSERT INTO fts (rowid, senders, subject, snippet, body)
    VALUES (new.id, new.senders, new.subject, new.snippet, new.body);
END;
";

impl LocalCache {
    pub fn new(db: Db, vault: Vault, limit_bytes: u64) -> Result<Self, AppError> {
        let index = Connection::open_in_memory()?;
        index.execute_batch(INDEX_SQL)?;
        Ok(Self {
            db,
            vault,
            index: Mutex::new(index),
            limit: AtomicU64::new(limit_bytes),
        })
    }

    fn index(&self) -> MutexGuard<'_, Connection> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn limit_bytes(&self) -> u64 {
        self.limit.load(Ordering::Relaxed)
    }

    pub fn is_on(&self) -> bool {
        self.limit_bytes() > 0
    }

    /// Reads every sealed entry into the search index. Entries that cannot be
    /// opened are removed.
    pub async fn load(&self) -> Result<(), AppError> {
        let entries = self
            .db
            .run(|c| {
                let mut statement = c.prepare(
                    "SELECT account_id, thread_id, kind, sealed FROM mail_cache ORDER BY used_at",
                )?;
                let rows = statement.query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Vec<u8>>(3)?,
                    ))
                })?;
                rows.collect::<Result<Vec<_>, _>>().map_err(AppError::from)
            })
            .await?;
        let mut unreadable = Vec::new();
        for (account_id, thread_id, kind, sealed) in entries {
            let Some(plain) = self
                .vault
                .open(&context(account_id, &thread_id, &kind), &sealed)
            else {
                unreadable.push((account_id, thread_id, kind));
                continue;
            };
            let guard = self.index();
            let result = if kind == ROW {
                serde_json::from_slice::<StoredRow>(&plain)
                    .map_err(|_| ())
                    .and_then(|row| put_row(&guard, account_id, &thread_id, &row).map_err(|_| ()))
            } else {
                std::str::from_utf8(&plain)
                    .map_err(|_| ())
                    .and_then(|text| put_body(&guard, account_id, &thread_id, text).map_err(|_| ()))
            };
            drop(guard);
            if result.is_err() {
                unreadable.push((account_id, thread_id, kind));
            }
        }
        if !unreadable.is_empty() {
            self.db
                .run(move |c| {
                    for (account_id, thread_id, kind) in unreadable {
                        c.execute(
                            "DELETE FROM mail_cache WHERE account_id = ?1 AND thread_id = ?2 AND kind = ?3",
                            params![account_id, thread_id, kind],
                        )?;
                    }
                    Ok(())
                })
                .await?;
        }
        Ok(())
    }

    /// Keeps the list rows just shown. Does nothing while the cache is off.
    pub async fn store_rows(&self, rows: &[ThreadSummary]) -> Result<(), AppError> {
        if !self.is_on() {
            return Ok(());
        }
        let rows: Vec<&ThreadSummary> = rows.iter().filter(|r| keepable(r)).collect();
        if rows.is_empty() {
            return Ok(());
        }
        let mut sealed = Vec::with_capacity(rows.len());
        for summary in rows {
            let stored = StoredRow::of(summary);
            let json = Zeroizing::new(
                serde_json::to_vec(&stored).map_err(|_| AppError::Internal("cache row".into()))?,
            );
            let blob = self
                .vault
                .seal(&context(summary.account_id, &summary.id, ROW), &json)?;
            sealed.push((summary.account_id, summary.id.clone(), blob));
            put_row(&self.index(), summary.account_id, &summary.id, &stored)?;
        }
        self.save(sealed, ROW).await
    }

    /// Keeps an opened conversation: its row and its text.
    pub async fn store_opened(&self, row: &ThreadSummary, text: &str) -> Result<(), AppError> {
        if !self.is_on() || !keepable(row) {
            return Ok(());
        }
        let text: String = text.chars().take(MAX_BODY_CHARS).collect();
        let stored = StoredRow::of(row);
        let json = Zeroizing::new(
            serde_json::to_vec(&stored).map_err(|_| AppError::Internal("cache row".into()))?,
        );
        let row_blob = self
            .vault
            .seal(&context(row.account_id, &row.id, ROW), &json)?;
        let body_blob = self
            .vault
            .seal(&context(row.account_id, &row.id, BODY), text.as_bytes())?;
        {
            let index = self.index();
            put_row(&index, row.account_id, &row.id, &stored)?;
            put_body(&index, row.account_id, &row.id, &text)?;
        }
        self.save(vec![(row.account_id, row.id.clone(), row_blob)], ROW)
            .await?;
        self.save(vec![(row.account_id, row.id.clone(), body_blob)], BODY)
            .await
    }

    async fn save(
        &self,
        entries: Vec<(i64, String, Vec<u8>)>,
        kind: &'static str,
    ) -> Result<(), AppError> {
        let limit = self.limit_bytes();
        let now = now_ms();
        let removed = self
            .db
            .run(move |c| {
                let tx = c.transaction()?;
                for (account_id, thread_id, blob) in &entries {
                    tx.execute(
                        "INSERT INTO mail_cache (account_id, thread_id, kind, sealed, size, used_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                         ON CONFLICT (account_id, thread_id, kind)
                         DO UPDATE SET sealed = ?4, size = ?5, used_at = ?6",
                        params![
                            account_id,
                            thread_id,
                            kind,
                            blob,
                            i64::try_from(blob.len()).unwrap_or(i64::MAX),
                            now
                        ],
                    )?;
                }
                let removed = trim(&tx, limit)?;
                tx.commit()?;
                Ok(removed)
            })
            .await?;
        self.drop_docs(&removed);
        Ok(())
    }

    fn drop_docs(&self, threads: &[(i64, String)]) {
        if threads.is_empty() {
            return;
        }
        let index = self.index();
        for (account_id, thread_id) in threads {
            let _ = index.execute(
                "DELETE FROM docs WHERE account_id = ?1 AND thread_id = ?2",
                params![account_id, thread_id],
            );
        }
    }

    /// The conversation changed (a label, read state): the copy is stale.
    pub async fn forget_thread(&self, account_id: i64, thread_id: &str) -> Result<(), AppError> {
        self.drop_docs(&[(account_id, thread_id.to_owned())]);
        let id = thread_id.to_owned();
        self.db
            .run(move |c| {
                c.execute(
                    "DELETE FROM mail_cache WHERE account_id = ?1 AND thread_id = ?2",
                    params![account_id, id],
                )?;
                Ok(())
            })
            .await
    }

    /// Like `forget_thread`, for callers that cannot wait.
    pub fn forget_thread_later(self: &std::sync::Arc<Self>, account_id: i64, thread_id: &str) {
        self.drop_docs(&[(account_id, thread_id.to_owned())]);
        let (cache, id) = (std::sync::Arc::clone(self), thread_id.to_owned());
        tauri::async_runtime::spawn(async move {
            let _ = cache.forget_thread(account_id, &id).await;
        });
    }

    /// Drops the account's searchable text at once. Its sealed entries go
    /// with the account row (ON DELETE CASCADE).
    pub fn forget_account(&self, account_id: i64) {
        let _ = self
            .index()
            .execute("DELETE FROM docs WHERE account_id = ?1", [account_id]);
    }

    /// Removes every local copy. Nothing is deleted from Gmail.
    pub async fn clear(&self) -> Result<(), AppError> {
        self.index().execute("DELETE FROM docs", [])?;
        self.db
            .run(|c| {
                c.execute("DELETE FROM mail_cache", [])?;
                Ok(())
            })
            .await
    }

    pub async fn stats(&self) -> Result<Stats, AppError> {
        self.db
            .run(|c| {
                let (threads, bytes): (i64, i64) = c.query_row(
                    "SELECT COUNT(DISTINCT account_id || ':' || thread_id), COALESCE(SUM(size), 0)
                     FROM mail_cache",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                Ok(Stats {
                    threads: u64::try_from(threads).unwrap_or(0),
                    bytes: u64::try_from(bytes).unwrap_or(0),
                })
            })
            .await
    }

    /// Changes the size limit. 0 turns the cache off and clears it; a smaller
    /// limit removes the oldest entries now.
    pub async fn set_limit(&self, bytes: u64) -> Result<(), AppError> {
        self.limit.store(bytes, Ordering::Relaxed);
        if bytes == 0 {
            return self.clear().await;
        }
        let removed = self.db.run(move |c| trim(c, bytes)).await?;
        self.drop_docs(&removed);
        Ok(())
    }

    /// Conversations that contain every word typed, newest first.
    pub fn search(&self, accounts: &[i64], text: &str) -> Result<Vec<ThreadSummary>, AppError> {
        let Some(query) = match_query(text) else {
            return Ok(Vec::new());
        };
        if accounts.is_empty() {
            return Ok(Vec::new());
        }
        let index = self.index();
        let mut statement = index.prepare(
            "SELECT docs.account_id, docs.thread_id, docs.row_json
             FROM fts JOIN docs ON docs.id = fts.rowid
             WHERE fts MATCH ?1 AND docs.row_json IS NOT NULL
             ORDER BY docs.date_ms DESC, docs.account_id, docs.thread_id
             LIMIT ?2",
        )?;
        let found = statement.query_map(
            params![query, i64::try_from(MAX_RESULTS * 4).unwrap_or(400)],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )?;
        let mut out = Vec::new();
        for item in found {
            let (account_id, thread_id, json) = item?;
            if !accounts.contains(&account_id) {
                continue;
            }
            if let Ok(row) = serde_json::from_str::<StoredRow>(&json) {
                out.push(row.into_summary(account_id, thread_id));
            }
            if out.len() >= MAX_RESULTS {
                break;
            }
        }
        Ok(out)
    }
}

/// Spam and Trash are not kept: spam is untrusted, and deleted mail should
/// not linger in a search.
fn keepable(row: &ThreadSummary) -> bool {
    !row.labels.iter().any(|l| l == "SPAM" || l == "TRASH")
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// What the typed words become for FTS5: every word must match, and the last
/// one may be unfinished. Words are quoted, so operators typed by the user
/// mean nothing here. `None` when there is nothing to look for.
pub fn match_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(12)
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        return None;
    }
    let last = words.len() - 1;
    Some(
        words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == last {
                    format!("\"{w}\"*")
                } else {
                    format!("\"{w}\"")
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// Removes the least recently kept conversations until the cache is at most
/// `TRIM_TO_PERCENT` of `limit`. Returns the conversations removed.
fn trim(c: &Connection, limit: u64) -> Result<Vec<(i64, String)>, AppError> {
    let total: i64 = c.query_row("SELECT COALESCE(SUM(size), 0) FROM mail_cache", [], |r| {
        r.get(0)
    })?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    if total <= limit {
        return Ok(Vec::new());
    }
    let target = limit / 100 * i64::try_from(TRIM_TO_PERCENT).unwrap_or(90);
    let mut excess = total - target;
    let mut statement = c.prepare(
        "SELECT account_id, thread_id, SUM(size) AS bytes, MAX(used_at) AS last
         FROM mail_cache GROUP BY account_id, thread_id ORDER BY last, account_id, thread_id",
    )?;
    let oldest: Vec<(i64, String, i64)> = statement
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    drop(statement);
    let mut removed = Vec::new();
    for (account_id, thread_id, bytes) in oldest {
        if excess <= 0 {
            break;
        }
        c.execute(
            "DELETE FROM mail_cache WHERE account_id = ?1 AND thread_id = ?2",
            params![account_id, thread_id],
        )?;
        excess -= bytes;
        removed.push((account_id, thread_id));
    }
    Ok(removed)
}

fn put_row(
    index: &Connection,
    account_id: i64,
    thread_id: &str,
    row: &StoredRow,
) -> Result<(), AppError> {
    let json = serde_json::to_string(row).map_err(|_| AppError::Internal("cache row".into()))?;
    index.execute(
        "INSERT INTO docs (account_id, thread_id, date_ms, row_json, senders, subject, snippet)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (account_id, thread_id)
         DO UPDATE SET date_ms = ?3, row_json = ?4, senders = ?5, subject = ?6, snippet = ?7",
        params![
            account_id,
            thread_id,
            row.date_ms,
            json,
            row.senders.join(" "),
            row.subject,
            row.snippet
        ],
    )?;
    Ok(())
}

fn put_body(
    index: &Connection,
    account_id: i64,
    thread_id: &str,
    text: &str,
) -> Result<(), AppError> {
    index.execute(
        "INSERT INTO docs (account_id, thread_id, body) VALUES (?1, ?2, ?3)
         ON CONFLICT (account_id, thread_id) DO UPDATE SET body = ?3",
        params![account_id, thread_id, text],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    fn db_with_accounts(ids: &[i64]) -> Db {
        let db = Db::open_in_memory().unwrap();
        let ids = ids.to_vec();
        run(db.run(move |c| {
            for id in ids {
                c.execute(
                    "INSERT INTO accounts (id, google_sub, email, include_in_all_inboxes,
                                           is_default_sender, credential_ref)
                     VALUES (?1, ?2, ?3, 1, 0, ?4)",
                    params![
                        id,
                        format!("sub{id}"),
                        format!("a{id}@example.test"),
                        format!("ref{id}")
                    ],
                )?;
            }
            Ok(())
        }))
        .unwrap();
        db
    }

    fn cache(db: &Db, limit: u64) -> LocalCache {
        LocalCache::new(db.clone(), Vault::for_test(), limit).unwrap()
    }

    fn row(account_id: i64, id: &str, sender: &str, subject: &str, date_ms: i64) -> ThreadSummary {
        ThreadSummary {
            account_id,
            id: id.into(),
            senders: vec![sender.into()],
            subject: subject.into(),
            snippet: String::new(),
            date_ms,
            unread: false,
            starred: false,
            message_count: 1,
            labels: vec!["INBOX".into()],
        }
    }

    fn ids(found: Vec<ThreadSummary>) -> Vec<String> {
        found.into_iter().map(|t| t.id).collect()
    }

    #[test]
    fn what_is_kept_on_disk_is_not_readable() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_opened(
            &row(1, "t1", "Sarah Connor", "Quarterly invoice", 1),
            "wire the money to the usual account",
        ))
        .unwrap();
        let blobs: Vec<Vec<u8>> = run(db.run(|c| {
            let mut s = c.prepare("SELECT sealed FROM mail_cache")?;
            Ok(s.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
        }))
        .unwrap();
        assert_eq!(blobs.len(), 2);
        for blob in blobs {
            for secret in ["Sarah", "invoice", "usual account"] {
                assert!(!blob.windows(secret.len()).any(|w| w == secret.as_bytes()));
            }
        }
    }

    #[test]
    fn local_search_finds_words_in_senders_subjects_and_opened_text() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[
            row(1, "a", "Sarah Connor", "Quarterly invoice", 10),
            row(1, "b", "Github", "New sign-in", 20),
        ]))
        .unwrap();
        run(c.store_opened(
            &row(1, "c", "Bob", "Lunch", 30),
            "the deploy key was rotated",
        ))
        .unwrap();
        let find = |q: &str| ids(c.search(&[1], q).unwrap());
        assert_eq!(find("sarah"), ["a"]);
        assert_eq!(find("invoice quarterly"), ["a"]);
        assert_eq!(find("rotated deploy"), ["c"]);
        assert_eq!(find("sign"), ["b"], "the last word may be unfinished");
        assert_eq!(
            find("lunch OR github"),
            Vec::<String>::new(),
            "words only, no operators"
        );
        assert_eq!(find("\" AND ( NEAR *"), Vec::<String>::new());
        assert_eq!(find("!!!"), Vec::<String>::new());
    }

    #[test]
    fn accents_do_not_get_in_the_way() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[row(1, "a", "Nguyễn Văn Nghị", "Họp tuần", 1)])).unwrap();
        assert_eq!(ids(c.search(&[1], "nghi").unwrap()), ["a"]);
        assert_eq!(ids(c.search(&[1], "hop tuan").unwrap()), ["a"]);
    }

    #[test]
    fn results_stay_inside_the_chosen_accounts_and_are_newest_first() {
        let db = db_with_accounts(&[1, 2]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[
            row(1, "old", "x", "report", 1),
            row(2, "mid", "x", "report", 2),
        ]))
        .unwrap();
        run(c.store_rows(&[row(1, "new", "x", "report", 3)])).unwrap();
        assert_eq!(
            ids(c.search(&[1, 2], "report").unwrap()),
            ["new", "mid", "old"]
        );
        assert_eq!(ids(c.search(&[2], "report").unwrap()), ["mid"]);
        assert!(c.search(&[], "report").unwrap().is_empty());
    }

    #[test]
    fn a_new_run_rebuilds_the_index_from_the_sealed_entries() {
        let db = db_with_accounts(&[1]);
        let first = cache(&db, 1 << 30);
        run(first.store_opened(
            &row(1, "a", "Sarah", "Invoice", 1),
            "payment terms are net thirty",
        ))
        .unwrap();
        drop(first);
        let second = cache(&db, 1 << 30);
        assert!(
            second.search(&[1], "payment").unwrap().is_empty(),
            "the index starts empty"
        );
        run(second.load()).unwrap();
        assert_eq!(ids(second.search(&[1], "payment").unwrap()), ["a"]);
        assert_eq!(ids(second.search(&[1], "sarah").unwrap()), ["a"]);
    }

    #[test]
    fn an_entry_moved_to_another_conversation_is_refused_and_removed() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[
            row(1, "a", "Sarah", "Invoice", 1),
            row(1, "b", "Bob", "Lunch", 2),
        ]))
        .unwrap();
        run(db.run(|c| {
            // Swap the sealed data of two rows.
            c.execute_batch(
                "UPDATE mail_cache SET sealed = (SELECT sealed FROM mail_cache WHERE thread_id = 'b')
                 WHERE thread_id = 'a'",
            )?;
            Ok(())
        }))
        .unwrap();
        let fresh = cache(&db, 1 << 30);
        run(fresh.load()).unwrap();
        assert!(fresh.search(&[1], "invoice").unwrap().is_empty());
        assert!(fresh.search(&[1], "sarah").unwrap().is_empty());
        assert_eq!(ids(fresh.search(&[1], "lunch").unwrap()), ["b"]);
        assert_eq!(run(fresh.stats()).unwrap().threads, 1);
    }

    #[test]
    fn a_different_key_cannot_read_anything() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[row(1, "a", "Sarah", "Invoice", 1)])).unwrap();
        let other = LocalCache::new(
            db.clone(),
            Vault {
                key: Zeroizing::new([9; KEY_BYTES]),
            },
            1 << 30,
        )
        .unwrap();
        run(other.load()).unwrap();
        assert!(other.search(&[1], "sarah").unwrap().is_empty());
        assert_eq!(run(other.stats()).unwrap(), Stats::default());
    }

    #[test]
    fn the_oldest_conversations_go_first_when_the_limit_is_passed() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
            run(c.store_opened(
                &row(1, id, "x", "report", i64::try_from(i).unwrap()),
                &"word ".repeat(2000),
            ))
            .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let each = run(c.stats()).unwrap().bytes / 3;
        // Room for a little over two conversations.
        run(c.set_limit(each * 5 / 2)).unwrap();
        let left = ids(c.search(&[1], "report").unwrap());
        assert!(!left.contains(&"a".to_owned()), "{left:?}");
        assert!(left.contains(&"c".to_owned()), "{left:?}");
        assert!(run(c.stats()).unwrap().bytes <= each * 5 / 2);
    }

    #[test]
    fn storing_past_the_limit_trims_in_the_same_step() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 4000);
        for i in 0..20 {
            let id = format!("t{i}");
            run(c.store_opened(&row(1, &id, "x", "report", i), &"word ".repeat(100))).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(run(c.stats()).unwrap().bytes <= 4000);
        assert!(!c.search(&[1], "report").unwrap().is_empty());
    }

    #[test]
    fn off_keeps_nothing_and_clears_what_was_kept() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[row(1, "a", "Sarah", "Invoice", 1)])).unwrap();
        run(c.set_limit(0)).unwrap();
        assert!(c.search(&[1], "invoice").unwrap().is_empty());
        run(c.store_rows(&[row(1, "b", "Sarah", "Invoice", 1)])).unwrap();
        run(c.store_opened(&row(1, "c", "Sarah", "Invoice", 1), "text")).unwrap();
        assert_eq!(run(c.stats()).unwrap(), Stats::default());
        assert!(c.search(&[1], "invoice").unwrap().is_empty());
    }

    #[test]
    fn clearing_removes_every_copy() {
        let db = db_with_accounts(&[1, 2]);
        let c = cache(&db, 1 << 30);
        run(c.store_rows(&[row(1, "a", "x", "report", 1), row(2, "b", "x", "report", 2)])).unwrap();
        run(c.clear()).unwrap();
        assert!(c.search(&[1, 2], "report").unwrap().is_empty());
        assert_eq!(run(c.stats()).unwrap(), Stats::default());
    }

    #[test]
    fn removing_an_account_removes_only_its_copies() {
        let db = db_with_accounts(&[1, 2]);
        let c = cache(&db, 1 << 30);
        run(c.store_opened(&row(1, "a", "x", "report", 1), "one")).unwrap();
        run(c.store_opened(&row(2, "b", "x", "report", 2), "two")).unwrap();
        run(db.run(|c| {
            c.execute("DELETE FROM accounts WHERE id = 1", [])?;
            Ok(())
        }))
        .unwrap();
        c.forget_account(1);
        assert_eq!(ids(c.search(&[1, 2], "report").unwrap()), ["b"]);
        let stats = run(c.stats()).unwrap();
        assert_eq!(stats.threads, 1);
        let fresh = cache(&db, 1 << 30);
        run(fresh.load()).unwrap();
        assert_eq!(ids(fresh.search(&[1, 2], "report").unwrap()), ["b"]);
    }

    #[test]
    fn a_changed_conversation_is_dropped_so_no_stale_copy_is_found() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        run(c.store_opened(&row(1, "a", "x", "report", 1), "body")).unwrap();
        run(c.forget_thread(1, "a")).unwrap();
        assert!(c.search(&[1], "report").unwrap().is_empty());
        assert_eq!(run(c.stats()).unwrap(), Stats::default());
    }

    #[test]
    fn spam_and_trash_are_never_kept() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        let mut spam = row(1, "s", "x", "report", 1);
        spam.labels = vec!["SPAM".into()];
        let mut trash = row(1, "t", "x", "report", 2);
        trash.labels = vec!["INBOX".into(), "TRASH".into()];
        run(c.store_rows(&[spam.clone(), trash.clone(), row(1, "ok", "x", "report", 3)])).unwrap();
        run(c.store_opened(&spam, "buy now")).unwrap();
        run(c.store_opened(&trash, "bye")).unwrap();
        assert_eq!(ids(c.search(&[1], "report").unwrap()), ["ok"]);
        assert!(c.search(&[1], "buy").unwrap().is_empty());
        assert_eq!(run(c.stats()).unwrap().threads, 1);
    }

    #[test]
    fn a_long_conversation_is_cut_before_it_is_kept() {
        let db = db_with_accounts(&[1]);
        let c = cache(&db, 1 << 30);
        let text = format!("{} needle", "a ".repeat(MAX_BODY_CHARS));
        run(c.store_opened(&row(1, "a", "x", "long", 1), &text)).unwrap();
        assert!(c.search(&[1], "needle").unwrap().is_empty());
        assert_eq!(ids(c.search(&[1], "long").unwrap()), ["a"]);
    }

    #[test]
    fn typed_words_become_a_safe_match_query() {
        assert_eq!(
            match_query("Hello  world").as_deref(),
            Some("\"Hello\" \"world\"*")
        );
        assert_eq!(
            match_query("a\"b OR c").as_deref(),
            Some("\"a\" \"b\" \"OR\" \"c\"*")
        );
        assert_eq!(match_query(" ?! "), None);
    }

    struct Plain;
    impl Seal for Plain {
        fn seal(&self, plain: &[u8]) -> Option<Vec<u8>> {
            Some(plain.iter().map(|b| b ^ 0x5a).collect())
        }
        fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
            Some(sealed.iter().map(|b| b ^ 0x5a).collect())
        }
    }

    #[test]
    fn the_key_is_made_once_and_found_again() {
        let dir = std::env::temp_dir().join(format!("relay-key-{}", std::process::id()));
        let path = dir.join("cache.key");
        let first = Vault::load_or_create(&path, &Plain).unwrap();
        assert!(first.fresh);
        let on_disk = std::fs::read(&path).unwrap();
        assert!(
            !on_disk
                .windows(KEY_BYTES)
                .any(|w| w == first.vault.key.as_slice())
        );
        let again = Vault::load_or_create(&path, &Plain).unwrap();
        assert!(!again.fresh);
        assert_eq!(again.vault.key.as_slice(), first.vault.key.as_slice());
        std::fs::write(&path, b"damaged").unwrap();
        // XOR "opens" anything, but a key of the wrong size is not accepted.
        assert!(Vault::load_or_create(&path, &Plain).unwrap().fresh);
        let _ = std::fs::remove_dir_all(dir);
    }
}
