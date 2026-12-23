//! Mail service tests against a fake Google with two synthetic accounts.

use std::sync::Mutex;
use std::time::Duration;

use super::*;
use crate::accounts::repository::{self, NewAccount};
use crate::db::Db;
use crate::oauth::client::{OAuthClient, OAuthConfig};
use crate::oauth::test_server::TestServer;
use crate::secrets::{MemorySecretStore, SecretStore};

fn thread_json(id: &str, who: &str, date: u64, labels: &str) -> String {
    format!(
        r#"{{"id":"{id}","messages":[{{"id":"m-{id}","labelIds":[{labels}],"snippet":"a &amp; b",
        "internalDate":"{date}","payload":{{"mimeType":"text/html",
        "headers":[{{"name":"From","value":"{who} <{who}@example.test>"}},{{"name":"Subject","value":"Subject {id}"}}],
        "body":{{"size":10,"data":"PHA-aGk8L3A-PGltZyBzcmM9Imh0dHBzOi8vdC50ZXN0L3AiPg"}}}}}}]}}"#
    )
}

/// Mail arrives for A (unread) and B (already read) after history id 100.
fn history(line: &str, is_a: bool) -> (u16, String) {
    let (thread, message, labels) = if is_a {
        ("a1", "m-a1", r#""INBOX","UNREAD""#)
    } else {
        ("b1", "m-b1", r#""INBOX""#)
    };
    let added = format!(
        r#"{{"id":"9","messagesAdded":[{{"message":{{"id":"{message}","threadId":"{thread}","labelIds":[{labels}]}}}}]}}"#
    );
    if line.contains("startHistoryId=100&") {
        return (200, format!(r#"{{"history":[{added}],"historyId":"105"}}"#));
    }
    // Gmail repeating itself.
    if line.contains("startHistoryId=105&") {
        return (200, format!(r#"{{"history":[{added}],"historyId":"110"}}"#));
    }
    if line.contains("startHistoryId=110&") {
        return (200, r#"{"historyId":"110"}"#.into());
    }
    (404, "{}".into())
}

/// Account A answers to token "at-a", B to "at-b". `broken_b` makes B fail.
fn route(request: &str, broken_b: bool) -> (u16, String) {
    let line = request.lines().next().unwrap_or_default().to_owned();
    if line.starts_with("POST /token") {
        let who = if request.contains("refresh_token=rt-a") {
            "a"
        } else {
            "b"
        };
        return (
            200,
            format!(r#"{{"access_token":"at-{who}","expires_in":3600}}"#),
        );
    }
    let is_a = request.to_ascii_lowercase().contains("bearer at-a");
    if !is_a && broken_b {
        return (403, "{}".into());
    }
    let who = if is_a { "a" } else { "b" };
    if line.starts_with("GET /gmail/profile") {
        return (200, r#"{"historyId":"100"}"#.into());
    }
    if line.starts_with("GET /gmail/history?") {
        return history(&line, is_a);
    }
    if line.contains("/labels/INBOX") {
        return (200, r#"{"id":"INBOX","threadsUnread":3}"#.into());
    }
    if line.contains("/labels") {
        return (
            200,
            r#"{"labels":[{"id":"INBOX","name":"INBOX","type":"system"},{"id":"L2","name":"zeta","type":"user"},{"id":"L1","name":"Alpha","type":"user"}]}"#.into(),
        );
    }
    // Drafts. Account B's creation gets no clear answer, as when offline.
    if line.starts_with("POST /gmail/drafts ") {
        return if is_a {
            (200, r#"{"id":"d1"}"#.into())
        } else {
            (503, "{}".into())
        };
    }
    if line.starts_with("GET /gmail/drafts/d1") {
        return (
            200,
            r#"{"id":"d1","message":{"id":"m-d1","threadId":"t-d1","payload":{"mimeType":"text/plain",
            "headers":[{"name":"To","value":"Friend <friend@example.test>"},{"name":"Subject","value":"Half written"}],
            "body":{"size":5,"data":"SGVsbG8"}}}}"#
                .into(),
        );
    }
    if line.starts_with("GET /gmail/drafts?") && !line.contains("rfc822msgid") {
        return (
            200,
            r#"{"drafts":[{"id":"d1","message":{"id":"m-d1"}}]}"#.into(),
        );
    }
    if line.starts_with("PUT /gmail/drafts/") || line.starts_with("DELETE /gmail/drafts/") {
        return (200, "{}".into());
    }
    // Account B's sending breaks half way: no clear answer.
    if line.starts_with("POST /gmail/messages/send ") && !is_a {
        return (500, "{}".into());
    }
    if line.starts_with("POST /gmail/") {
        return (200, "{}".into());
    }
    if line.contains("rfc822msgid") {
        return (200, "{}".into());
    }
    if line.contains("/threads?") {
        let next = if is_a && !line.contains("pageToken") {
            r#","nextPageToken":"a2""#
        } else {
            ""
        };
        return (
            200,
            format!(r#"{{"threads":[{{"id":"{who}1","historyId":"h1"}}]{next}}}"#),
        );
    }
    if line.contains("/threads/a1") {
        return (200, thread_json("a1", "alice", 1000, r#""INBOX","UNREAD""#));
    }
    if line.contains("/threads/f1") {
        return (
            200,
            r#"{"id":"f1","messages":[{"id":"m-f1","labelIds":["INBOX"],"snippet":"x","internalDate":"1000",
            "payload":{"mimeType":"multipart/mixed","headers":[{"name":"From","value":"Fay <fay@example.test>"},{"name":"Subject","value":"Files"}],
            "parts":[{"mimeType":"text/plain","body":{"size":2,"data":"aGk"}},
            {"mimeType":"application/pdf","filename":"..\\bill.pdf","body":{"size":5,"attachmentId":"att1"}},
            {"mimeType":"application/x-msdownload","filename":"setup.exe","body":{"size":2,"data":"aGk"}}]}}]}"#
                .into(),
        );
    }
    if line.contains("/messages/m-f1/attachments/att1") {
        return (200, r#"{"size":5,"data":"aGVsbG8"}"#.into());
    }
    if line.contains("/threads/s1") {
        return (200, thread_json("s1", "mallory", 3000, r#""SPAM""#));
    }
    if line.contains("/threads/b1") {
        return (200, thread_json("b1", "bob", 2000, r#""INBOX","STARRED""#));
    }
    (404, "{}".into())
}

struct Fixture {
    mail: Arc<MailService>,
    server: TestServer,
    a: i64,
    b: i64,
    db: Db,
}

async fn fixture(broken_b: bool) -> Fixture {
    fixture_with(broken_b, false).await
}

/// With a local copy that keeps what is seen, in this test's own database.
async fn fixture_with(broken_b: bool, keep_copies: bool) -> Fixture {
    let server = TestServer::routed(move |r| route(r, broken_b)).await;
    let db = Db::open_in_memory().unwrap();
    let secrets = Arc::new(MemorySecretStore::default());
    let mut ids = Vec::new();
    for who in ["a", "b"] {
        secrets
            .set(&format!("ref-{who}"), &Secret::new(format!("rt-{who}")))
            .unwrap();
        let account = db
            .run(move |c| {
                repository::insert(
                    c,
                    &NewAccount {
                        google_sub: format!("sub-{who}"),
                        email: format!("{who}@example.test"),
                        display_name: None,
                        include_in_all_inboxes: true,
                        credential_ref: format!("ref-{who}"),
                    },
                )
            })
            .await
            .unwrap();
        ids.push(account.id);
    }
    let mut config = OAuthConfig::google("cid".into(), None);
    config.token_url = format!("{}/token", server.base);
    let accounts = Arc::new(AccountService::new(
        db.clone(),
        secrets,
        Some(OAuthClient::new(config).unwrap()),
    ));
    let gmail =
        GmailClient::with_base(&format!("{}/gmail/", server.base), Duration::from_millis(1))
            .unwrap();
    let mut mail = MailService::new(accounts, gmail);
    if keep_copies {
        let cache =
            super::cache::LocalCache::new(db.clone(), super::cache::Vault::for_test(), 1 << 30)
                .unwrap();
        mail = mail.with_cache(Arc::new(cache));
    }
    Fixture {
        mail: Arc::new(mail),
        server,
        a: ids[0],
        b: ids[1],
        db,
    }
}

#[tokio::test]
async fn all_inboxes_merges_accounts_newest_first_and_says_who_owns_each() {
    let f = fixture(false).await;
    let page = f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    let rows: Vec<_> = page
        .threads
        .iter()
        .map(|t| (t.account_id, t.id.as_str()))
        .collect();
    assert_eq!(rows, vec![(f.b, "b1"), (f.a, "a1")]);
    assert!(page.threads[0].starred && !page.threads[0].unread);
    assert!(page.threads[1].unread);
    assert_eq!(page.threads[1].senders, vec!["alice"]);
    assert_eq!(page.threads[1].snippet, "a & b");
    assert_eq!(
        page.next,
        vec![Cursor {
            account_id: f.a,
            page_token: "a2".into()
        }]
    );
    assert!(page.failures.is_empty());
}

#[tokio::test]
async fn the_next_page_only_asks_accounts_that_have_more() {
    let f = fixture(false).await;
    let first = f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    let second = f
        .mail
        .list(Scope::All, Mailbox::Inbox, Some(first.next))
        .await
        .unwrap();
    assert!(second.threads.iter().all(|t| t.account_id == f.a));
    assert!(second.next.is_empty());
}

#[tokio::test]
async fn one_failing_account_does_not_hide_the_other() {
    let f = fixture(true).await;
    let page = f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    assert_eq!(page.threads.len(), 1);
    assert_eq!(page.threads[0].account_id, f.a);
    assert_eq!(page.failures.len(), 1);
    assert_eq!(page.failures[0].account_id, f.b);
}

#[tokio::test]
async fn expired_and_excluded_accounts_are_handled_without_calling_gmail_for_them() {
    let f = fixture(false).await;
    let (a, b) = (f.a, f.b);
    f.db.run(move |c| {
        repository::set_status(c, a, AccountStatus::AuthRequired)?;
        repository::set_include_in_all_inboxes(c, b, false)
    })
    .await
    .unwrap();
    let page = f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    assert!(page.threads.is_empty());
    assert_eq!(page.failures.len(), 1);
    assert_eq!(page.failures[0].code, ErrorCode::AuthRequired);
    assert!(f.server.requests().is_empty());
}

#[tokio::test]
async fn opening_a_thread_sanitizes_and_caches_it_per_account() {
    let f = fixture(false).await;
    let view = f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert_eq!(view.subject, "Subject a1");
    assert_eq!(view.messages[0].from.email, "alice@example.test");
    assert_eq!(view.messages[0].blocked_remote_images, 1);
    assert!(!view.messages[0].html.contains("t.test"));

    let calls = f.server.requests().len();
    let shown = f
        .mail
        .thread(f.a, "a1", &["m-a1".to_string()], false, false)
        .await
        .unwrap();
    assert!(shown.messages[0].html.contains("https://t.test/p"));
    assert_eq!(f.server.requests().len(), calls, "served from memory");

    f.mail.forget(f.a);
    f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert!(f.server.requests().len() > calls, "refetched after forget");
}

#[tokio::test]
async fn spam_is_recognised_from_gmail_and_never_loads_images_even_when_asked() {
    let f = fixture(false).await;
    let view = f
        .mail
        .thread(f.a, "s1", &["m-s1".to_string()], false, false)
        .await
        .unwrap();
    assert!(view.messages[0].spam);
    assert!(!view.messages[0].html.contains("t.test"));

    let normal = f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert!(!normal.messages[0].spam);
}

fn tab(category: InboxCategory, hidden: &[InboxCategory]) -> Mailbox {
    Mailbox::Category {
        category,
        hidden: hidden.to_vec(),
    }
}

#[test]
fn primary_takes_everything_no_other_visible_tab_shows() {
    use InboxCategory::{Forums, Primary, Promotions, Social, Updates};
    let all_shown = tab(Primary, &[]).query();
    assert_eq!(all_shown.label_id.as_deref(), Some("INBOX"));
    assert_eq!(
        all_shown.search.as_deref(),
        Some("-category:promotions -category:social -category:updates -category:forums")
    );
    // Hidden tabs are no longer excluded, so their mail appears here.
    assert_eq!(
        tab(Primary, &[Social, Forums]).query().search.as_deref(),
        Some("-category:promotions -category:updates")
    );
    let none = tab(Primary, &[Promotions, Social, Updates, Forums]).query();
    assert_eq!(none.search, None);
    assert_eq!(
        tab(Updates, &[]).query().search.as_deref(),
        Some("category:updates")
    );
}

#[tokio::test]
async fn unread_is_counted_per_visible_tab_across_accounts() {
    let f = fixture(false).await;
    let counts = f
        .mail
        .category_counts(
            Scope::All,
            vec![InboxCategory::Social, InboxCategory::Forums],
        )
        .await
        .unwrap();
    let found: Vec<_> = counts
        .iter()
        .map(|c| (c.category, c.unread, c.more))
        .collect();
    // The fake returns one conversation per account, and a next page for A.
    assert_eq!(
        found,
        vec![
            (InboxCategory::Primary, 2, true),
            (InboxCategory::Promotions, 2, true),
            (InboxCategory::Updates, 2, true),
        ]
    );
    assert!(
        f.server
            .requests()
            .iter()
            .any(|r| r.contains("is%3Aunread"))
    );
}

#[tokio::test]
async fn a_conversation_just_read_is_not_counted_while_gmail_search_still_lists_it() {
    let f = fixture(false).await;
    let count = async || {
        let counts = f.mail.category_counts(Scope::All, vec![]).await.unwrap();
        counts[0].unread
    };
    let page = f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    let row = page.threads[0].clone();
    assert_eq!(count().await, 2);

    // The fake keeps answering the search as before, as Gmail can for a while.
    f.mail
        .act(row.account_id, &row.id, ThreadAction::MarkRead)
        .await
        .unwrap();
    assert_eq!(count().await, 1);

    f.mail
        .act(row.account_id, &row.id, ThreadAction::MarkUnread)
        .await
        .unwrap();
    assert_eq!(count().await, 2);
}

#[tokio::test]
async fn unchanged_conversations_are_not_fetched_again() {
    let f = fixture(false).await;
    let fetched = || {
        f.server
            .requests()
            .iter()
            .filter(|r| r.contains("format=metadata"))
            .count()
    };
    let first = f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    assert_eq!(fetched(), 2);

    let again = f
        .mail
        .list(Scope::All, Mailbox::Starred, None)
        .await
        .unwrap();
    assert_eq!(fetched(), 2, "rows reused across mailboxes");
    assert_eq!(again.threads.len(), first.threads.len());

    // A removed account keeps nothing behind.
    f.mail.forget(f.a);
    f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    assert_eq!(fetched(), 3);
}

#[tokio::test]
async fn actions_use_the_owning_account_and_update_what_is_cached() {
    let f = fixture(false).await;
    f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    let before = f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert!(before.unread && before.in_inbox && !before.starred);

    for action in [ThreadAction::MarkRead, ThreadAction::Archive] {
        f.mail.act(f.a, "a1", action).await.unwrap();
    }
    let after = f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert!(!after.unread && !after.in_inbox);

    let posts: Vec<String> = f
        .server
        .requests()
        .into_iter()
        .filter(|r| r.starts_with("POST /gmail/"))
        .collect();
    assert_eq!(posts.len(), 2);
    assert!(
        posts
            .iter()
            .all(|r| r.to_ascii_lowercase().contains("bearer at-a"))
    );

    // The list row is fetched again rather than reused.
    let calls = f.server.requests().len();
    f.mail
        .list(Scope::Account(f.a), Mailbox::Inbox, None)
        .await
        .unwrap();
    assert_eq!(f.server.requests().len(), calls + 2);
}

#[tokio::test]
async fn a_star_goes_on_the_newest_message_and_unknown_accounts_are_refused() {
    let f = fixture(false).await;
    f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    f.mail.act(f.a, "a1", ThreadAction::Star).await.unwrap();
    let requests = f.server.requests();
    assert!(
        requests
            .last()
            .unwrap()
            .starts_with("POST /gmail/messages/m-a1/modify ")
    );
    assert!(
        f.mail
            .thread(f.a, "a1", &[], false, false)
            .await
            .unwrap()
            .starred
    );

    let calls = f.server.requests().len();
    assert!(f.mail.act(999, "a1", ThreadAction::Trash).await.is_err());
    assert_eq!(f.server.requests().len(), calls);
}

#[tokio::test]
async fn labels_are_listed_for_one_account_only() {
    let f = fixture(false).await;
    let all = f.mail.info(Scope::All).await.unwrap();
    assert_eq!(all.inbox_unread, 6);
    assert!(all.labels.is_empty());

    let one = f.mail.info(Scope::Account(f.a)).await.unwrap();
    assert_eq!(one.inbox_unread, 3);
    let names: Vec<_> = one.labels.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, vec!["Alpha", "zeta"]);

    let label_in_all = f
        .mail
        .list(Scope::All, Mailbox::Label("L1".into()), None)
        .await;
    assert!(label_in_all.is_err());
    assert!(
        f.mail
            .list(Scope::Account(999), Mailbox::Inbox, None)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn the_images_setting_never_applies_to_spam() {
    let f = fixture(false).await;
    let normal = f.mail.thread(f.a, "a1", &[], true, false).await.unwrap();
    assert!(normal.messages[0].images_allowed);
    assert_eq!(normal.messages[0].blocked_remote_images, 0);

    let spam = f.mail.thread(f.a, "s1", &[], true, false).await.unwrap();
    assert!(!spam.messages[0].images_allowed);
    assert_eq!(spam.messages[0].blocked_remote_images, 1);
}

#[tokio::test]
async fn starring_from_the_list_looks_up_the_newest_message_first() {
    let f = fixture(false).await;
    f.mail.act(f.a, "a1", ThreadAction::Star).await.unwrap();
    let requests = f.server.requests();
    assert!(
        requests
            .iter()
            .any(|r| r.starts_with("GET /gmail/threads/a1?")),
        "{requests:?}"
    );
    assert!(
        requests
            .last()
            .unwrap()
            .starts_with("POST /gmail/messages/m-a1/modify ")
    );
}

#[tokio::test]
async fn moving_to_a_tab_leaves_the_conversation_in_that_category_only() {
    let f = fixture(false).await;
    f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    f.mail
        .set_category(f.a, "a1", InboxCategory::Updates)
        .await
        .unwrap();
    let sent = f.server.requests().last().unwrap().clone();
    assert!(sent.starts_with("POST /gmail/threads/a1/modify "), "{sent}");
    assert!(
        sent.contains(r#""addLabelIds":["CATEGORY_UPDATES"]"#),
        "{sent}"
    );
    assert!(sent.contains("CATEGORY_PERSONAL"), "{sent}");

    let view = f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert!(view.labels.contains(&"CATEGORY_UPDATES".to_string()));
}

#[tokio::test]
async fn user_labels_can_be_changed_but_system_labels_cannot() {
    let f = fixture(false).await;
    f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    f.mail
        .change_labels(f.a, "a1", &["L1".to_string()], &[])
        .await
        .unwrap();
    let view = f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert!(view.labels.contains(&"L1".to_string()));

    let calls = f.server.requests().len();
    for system in ["INBOX", "TRASH", "SPAM", "CATEGORY_SOCIAL"] {
        let refused = f
            .mail
            .change_labels(f.a, "a1", &[], &[system.to_string()])
            .await;
        assert!(refused.is_err(), "{system}");
    }
    assert_eq!(f.server.requests().len(), calls, "nothing was sent");
}

fn letter(client_id: &str) -> SendRequest {
    SendRequest {
        client_id: client_id.into(),
        draft_key: format!("key-{client_id}"),
        kind: "new".into(),
        to: "friend@example.test".into(),
        cc: String::new(),
        bcc: String::new(),
        subject: "Hello".into(),
        body: "Hi".into(),
        reply_to: None,
    }
}

fn sends(server: &TestServer) -> Vec<String> {
    server
        .requests()
        .into_iter()
        .filter(|r| r.starts_with("POST /gmail/messages/send "))
        .collect()
}

#[tokio::test]
async fn a_message_is_sent_from_its_account_only_once() {
    let f = fixture(false).await;
    for _ in 0..2 {
        let outcome = f.mail.send(f.a, letter("client-0001")).await.unwrap();
        assert_eq!(outcome, SendOutcome::Sent);
    }
    let sent = sends(&f.server);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].to_ascii_lowercase().contains("bearer at-a"));
}

#[tokio::test]
async fn an_unclear_answer_is_reported_and_checked_before_any_retry() {
    let f = fixture(false).await;
    let outcome = f.mail.send(f.b, letter("client-0002")).await.unwrap();
    assert_eq!(outcome, SendOutcome::Unknown);
    assert_eq!(sends(&f.server).len(), 1, "never repeated on its own");

    let before = f.server.requests().len();
    f.mail.send(f.b, letter("client-0002")).await.unwrap();
    let after: Vec<_> = f.server.requests().split_off(before);
    assert!(after[0].contains("rfc822msgid"), "{after:?}");
    assert!(after[0].contains("in%3Asent"), "{after:?}");
    assert_eq!(sends(&f.server).len(), 2);
}

#[tokio::test]
async fn a_reply_stays_in_its_conversation() {
    let f = fixture(false).await;
    let reply = SendRequest {
        reply_to: Some(("a1".into(), "m-a1".into())),
        ..letter("client-0003")
    };
    f.mail.send(f.a, reply).await.unwrap();
    assert!(sends(&f.server)[0].contains(r#""threadId":"a1""#));
}

#[tokio::test]
async fn nothing_is_sent_for_bad_input_or_an_unknown_account() {
    let f = fixture(false).await;
    let nobody = SendRequest {
        to: String::new(),
        ..letter("client-0004")
    };
    assert!(f.mail.send(f.a, nobody).await.is_err());
    assert!(f.mail.send(999, letter("client-0005")).await.is_err());
    let spam = f
        .mail
        .prefill(f.a, "s1", "m-s1", compose::Mode::Reply)
        .await;
    assert!(spam.is_err());
    assert!(sends(&f.server).is_empty());
}

/// Reversible and obviously not the plain text; Windows encryption has its own test.
struct Flip;

impl recovery::Seal for Flip {
    fn seal(&self, plain: &[u8]) -> Option<Vec<u8>> {
        Some(plain.iter().map(|b| b ^ 0x5a).collect())
    }

    fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        self.seal(sealed)
    }
}

/// A fixture that keeps its offline copies in a folder of its own.
async fn drafting(name: &str) -> (Fixture, std::path::PathBuf) {
    let mut f = fixture(false).await;
    let dir = std::env::temp_dir().join(format!("relay-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mail = Arc::into_inner(f.mail).expect("not shared yet");
    f.mail =
        Arc::new(mail.with_recovery(recovery::RecoveryStore::new(dir.clone(), Box::new(Flip))));
    (f, dir)
}

fn calls(server: &TestServer, start: &str) -> usize {
    server
        .requests()
        .iter()
        .filter(|r| r.starts_with(start))
        .count()
}

fn kept_files(dir: &std::path::Path) -> Vec<Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| std::fs::read(e.path()).unwrap())
        .collect()
}

#[tokio::test]
async fn a_draft_is_created_once_then_updated_and_sent_as_itself() {
    let (f, dir) = drafting("send").await;
    for _ in 0..2 {
        let saved = f.mail.save_draft(f.a, letter("client-1000")).await.unwrap();
        assert_eq!(saved, drafts::Saved::Gmail);
    }
    assert_eq!(calls(&f.server, "POST /gmail/drafts "), 1);
    assert_eq!(calls(&f.server, "PUT /gmail/drafts/d1 "), 1);
    assert!(
        kept_files(&dir).is_empty(),
        "nothing on disk while Gmail works"
    );

    f.mail.send(f.a, letter("client-1000")).await.unwrap();
    assert_eq!(calls(&f.server, "POST /gmail/drafts/send "), 1);
    assert!(sends(&f.server).is_empty(), "not sent a second way");

    let before = f.server.requests().len();
    f.mail.save_draft(f.a, letter("client-1000")).await.unwrap();
    assert_eq!(f.server.requests().len(), before, "a late save is ignored");
}

#[tokio::test]
async fn what_gmail_cannot_take_is_kept_encrypted_until_discarded() {
    let (f, dir) = drafting("offline").await;
    let secret = SendRequest {
        body: "very private words".into(),
        ..letter("client-1001")
    };
    let saved = f.mail.save_draft(f.b, secret).await.unwrap();
    assert_eq!(saved, drafts::Saved::Local);
    let files = kept_files(&dir);
    assert_eq!(files.len(), 1);
    assert!(!String::from_utf8_lossy(&files[0]).contains("very private words"));

    let kept = f.mail.recover_draft().await.unwrap();
    assert_eq!(
        (kept.account_id, kept.body.as_str()),
        (f.b, "very private words")
    );

    f.mail.discard_draft("key-client-1001").await.unwrap();
    assert!(kept_files(&dir).is_empty());
    assert!(f.mail.recover_draft().await.is_none());
}

#[tokio::test]
async fn removing_an_account_removes_its_offline_copies() {
    let (f, dir) = drafting("forget").await;
    f.mail.save_draft(f.b, letter("client-1002")).await.unwrap();
    f.mail.forget(f.b);
    assert!(kept_files(&dir).is_empty());
}

#[tokio::test]
async fn a_gmail_draft_can_be_reopened_changed_and_thrown_away() {
    let f = fixture(false).await;
    let (opened, held) = f
        .mail
        .open_draft(f.a, "m-d1", "key-client-1003")
        .await
        .unwrap();
    assert_eq!(opened.to, "Friend <friend@example.test>");
    assert_eq!(
        (opened.subject.as_str(), opened.body.as_str()),
        ("Half written", "Hello")
    );
    assert!(!opened.formatted);
    assert!(held.is_empty());

    f.mail.save_draft(f.a, letter("client-1003")).await.unwrap();
    assert_eq!(calls(&f.server, "PUT /gmail/drafts/d1 "), 1);
    assert_eq!(calls(&f.server, "POST /gmail/drafts "), 0);

    f.mail.discard_draft("key-client-1003").await.unwrap();
    assert_eq!(calls(&f.server, "DELETE /gmail/drafts/d1 "), 1);
}

#[tokio::test]
async fn attachments_are_fetched_on_demand_and_never_from_spam() {
    let f = fixture(false).await;
    let view = f.mail.thread(f.a, "f1", &[], false, false).await.unwrap();
    let files = &view.messages[0].attachments;
    assert_eq!(files.len(), 2);
    let before = f.server.requests().len();

    let big = f
        .mail
        .find_attachment(f.a, "f1", "m-f1", 0, &files[0].filename)
        .await
        .unwrap();
    let bytes = f.mail.fetch_attachment(f.a, "m-f1", &big).await.unwrap();
    assert_eq!(&bytes[..], b"hello");
    assert!(f.server.requests().len() > before);

    // Small ones are inside the message: no extra request.
    let small = f
        .mail
        .find_attachment(f.a, "f1", "m-f1", 1, "setup.exe")
        .await
        .unwrap();
    let calls = f.server.requests().len();
    assert_eq!(
        &f.mail.fetch_attachment(f.a, "m-f1", &small).await.unwrap()[..],
        b"hi"
    );
    assert_eq!(f.server.requests().len(), calls);

    // A name that no longer matches, or an index that does not exist.
    assert!(
        f.mail
            .find_attachment(f.a, "f1", "m-f1", 1, "other.txt")
            .await
            .is_err()
    );
    assert!(
        f.mail
            .find_attachment(f.a, "f1", "m-f1", 9, "x")
            .await
            .is_err()
    );
    // Another account cannot reach it.
    assert!(
        f.mail
            .find_attachment(f.b, "f1", "m-f1", 0, "x")
            .await
            .is_err()
    );

    f.mail.thread(f.a, "s1", &[], false, false).await.unwrap();
    assert!(
        f.mail
            .find_attachment(f.a, "s1", "m-s1", 0, "x")
            .await
            .is_err()
    );
}

#[test]
fn attachments_marked_risky_are_flagged_for_the_list() {
    assert!(super::filename::is_risky("setup.exe"));
    assert!(!super::filename::is_risky("bill.pdf"));
}

/// The message of the one request that starts with `start`, as text.
fn posted(server: &TestServer, start: &str) -> String {
    let request = server
        .requests()
        .into_iter()
        .find(|r| r.starts_with(start))
        .expect("request");
    let raw = request
        .split("\"raw\":\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    String::from_utf8(URL_SAFE_NO_PAD.decode(raw).unwrap()).unwrap()
}

#[tokio::test]
async fn attached_files_go_with_the_message_and_only_from_memory() {
    let f = fixture(false).await;
    let held = f
        .mail
        .attach(
            "key-client-2000",
            vec![(r"..\bill ü.pdf".into(), b"hello".to_vec())],
        )
        .await
        .unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].name, "bill ü.pdf");

    f.mail.send(f.a, letter("client-2000")).await.unwrap();
    let raw = posted(&f.server, "POST /gmail/messages/send ");
    assert!(raw.contains("multipart/mixed"));
    assert!(raw.contains("filename*=UTF-8''bill%20%C3%BC.pdf"));
    assert!(raw.contains("aGVsbG8="), "the file's bytes, base64");

    // Sent: nothing is kept, and a closed message takes no more files.
    assert!(
        f.mail
            .attach("key-client-2000", vec![("x".into(), vec![1])])
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_removed_file_is_not_sent_and_too_much_is_refused() {
    let f = fixture(false).await;
    let held = f
        .mail
        .attach(
            "key-client-2001",
            vec![("a.txt".into(), vec![1]), ("b.txt".into(), vec![2])],
        )
        .await
        .unwrap();
    let left = f.mail.detach("key-client-2001", &held[0].id).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].name, "b.txt");
    assert!(
        f.mail
            .attach(
                "key-client-2001",
                vec![("big".into(), vec![0; 26 * 1024 * 1024])]
            )
            .await
            .is_err()
    );
    f.mail.release_files("key-client-2001").await;
    assert!(f.mail.detach("key-client-2001", "none").await.is_empty());
}

#[tokio::test]
async fn a_forward_carries_the_original_files_but_spam_is_refused() {
    let f = fixture(false).await;
    let held = f
        .mail
        .stage_original(f.a, "f1", "m-f1", "key-client-2002")
        .await
        .unwrap();
    assert_eq!(held.len(), 2);
    assert_eq!(held[0].name, "bill.pdf");
    f.mail.send(f.a, letter("client-2002")).await.unwrap();
    let raw = posted(&f.server, "POST /gmail/messages/send ");
    assert!(raw.contains("filename=\"bill.pdf\""));
    assert!(raw.contains("aGVsbG8="));

    f.mail.thread(f.a, "s1", &[], false, false).await.unwrap();
    assert!(
        f.mail
            .stage_original(f.a, "s1", "m-s1", "key-client-2003")
            .await
            .is_err()
    );
}

fn thread_lists(server: &TestServer) -> Vec<String> {
    server
        .requests()
        .into_iter()
        .filter(|r| r.starts_with("GET /gmail/threads?"))
        .map(|r| r.lines().next().unwrap_or_default().to_owned())
        .collect()
}

#[tokio::test]
async fn a_search_asks_every_account_or_only_the_chosen_one() {
    let f = fixture(false).await;
    let found = f
        .mail
        .list(
            Scope::All,
            Mailbox::Search("from:sarah has:attachment".into()),
            None,
        )
        .await
        .unwrap();
    let owners: Vec<i64> = found.threads.iter().map(|t| t.account_id).collect();
    assert!(
        owners.contains(&f.a) && owners.contains(&f.b),
        "each result names its account"
    );
    let asked = thread_lists(&f.server);
    assert_eq!(asked.len(), 2);
    assert!(
        asked
            .iter()
            .all(|l| l.contains("q=from%3Asarah+has%3Aattachment"))
    );
    assert!(
        asked.iter().all(|l| !l.contains("includeSpamTrash")),
        "spam and trash stay out"
    );
    // A page of results is as long as Gmail's own.
    assert!(asked.iter().all(|l| l.contains("maxResults=50")));

    let before = thread_lists(&f.server).len();
    let one = f
        .mail
        .list(Scope::Account(f.b), Mailbox::Search("invoice".into()), None)
        .await
        .unwrap();
    assert!(one.threads.iter().all(|t| t.account_id == f.b));
    assert_eq!(thread_lists(&f.server).len(), before + 1);
}

#[tokio::test]
async fn searching_for_spam_or_trash_asks_for_them() {
    let f = fixture(false).await;
    for text in ["in:spam bank", "IN:TRASH", "in:anywhere x"] {
        f.mail
            .list(Scope::Account(f.a), Mailbox::Search(text.into()), None)
            .await
            .unwrap();
    }
    let asked = thread_lists(&f.server);
    assert_eq!(asked.len(), 3);
    assert!(asked.iter().all(|l| l.contains("includeSpamTrash=true")));
}

#[tokio::test]
async fn a_failing_account_does_not_hide_the_other_accounts_results() {
    let f = fixture(true).await;
    let found = f
        .mail
        .list(Scope::All, Mailbox::Search("anything".into()), None)
        .await
        .unwrap();
    assert!(found.threads.iter().all(|t| t.account_id == f.a));
    assert!(!found.threads.is_empty());
    assert_eq!(found.failures.len(), 1);
    assert_eq!(found.failures[0].account_id, f.b);
}

#[test]
fn a_typed_search_is_checked_before_it_is_sent() {
    assert_eq!(search_query("  from:ann  ").unwrap(), "from:ann");
    assert!(search_query("   ").is_err());
    assert!(search_query(&"a".repeat(501)).is_err());
    assert!(search_query(&"a".repeat(500)).is_ok());
    assert!(search_query("a\r\nb").is_err());
    assert!(search_query("hóa đơn").is_ok());
}

async fn local(f: &Fixture, scope: Scope, words: &str) -> Vec<(i64, String)> {
    f.mail
        .list(scope, Mailbox::Local(words.into()), None)
        .await
        .unwrap()
        .threads
        .into_iter()
        .map(|t| (t.account_id, t.id))
        .collect()
}

fn requests_made(f: &Fixture) -> usize {
    f.server.requests().len()
}

#[tokio::test]
async fn local_search_finds_what_was_listed_without_asking_gmail() {
    let f = fixture_with(false, true).await;
    f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    let asked = requests_made(&f);

    assert_eq!(
        local(&f, Scope::All, "alice").await,
        [(f.a, "a1".to_owned())]
    );
    let both = local(&f, Scope::All, "subject").await;
    assert_eq!(both.len(), 2, "{both:?}");
    assert_eq!(
        local(&f, Scope::Account(f.b), "subject").await,
        [(f.b, "b1".to_owned())],
        "only the chosen account"
    );
    assert!(local(&f, Scope::All, "nobody").await.is_empty());
    assert_eq!(requests_made(&f), asked, "nothing was sent to Gmail");
}

#[tokio::test]
async fn an_opened_conversation_can_be_found_by_its_text() {
    let f = fixture_with(false, true).await;
    assert!(local(&f, Scope::All, "hi").await.is_empty());
    f.mail.thread(f.a, "a1", &[], false, false).await.unwrap();
    assert_eq!(local(&f, Scope::All, "hi").await, [(f.a, "a1".to_owned())]);
}

#[tokio::test]
async fn changing_a_conversation_removes_its_stale_copy() {
    let f = fixture_with(false, true).await;
    f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    assert_eq!(local(&f, Scope::All, "alice").await.len(), 1);
    f.mail.act(f.a, "a1", ThreadAction::Star).await.unwrap();
    assert!(local(&f, Scope::All, "alice").await.is_empty());
    assert_eq!(local(&f, Scope::All, "bob").await.len(), 1);
}

#[tokio::test]
async fn removing_an_account_drops_its_copies_from_search() {
    let f = fixture_with(false, true).await;
    f.mail.list(Scope::All, Mailbox::Inbox, None).await.unwrap();
    f.mail.forget(f.a);
    let left = local(&f, Scope::All, "subject").await;
    assert_eq!(left, [(f.b, "b1".to_owned())]);
}

#[tokio::test]
async fn local_search_says_so_when_this_device_keeps_nothing() {
    let f = fixture(false).await;
    let error = f
        .mail
        .list(Scope::All, Mailbox::Local("alice".into()), None)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::InvalidInput(_)));
}

#[tokio::test]
async fn suggestions_come_from_the_accounts_own_mail_and_are_reused() {
    let f = fixture(false).await;
    let found = f.mail.contacts(f.a).await.unwrap();
    assert!(found.iter().any(|c| c.email == "alice@example.test"));
    assert!(!found.iter().any(|c| c.email == "bob@example.test"));
    let asked = gmail_calls(&f, "threads");
    assert_eq!(f.mail.contacts(f.a).await.unwrap(), found);
    assert_eq!(gmail_calls(&f, "threads"), asked);
}

#[derive(Default)]
struct Recorder {
    notices: Mutex<Vec<super::sync::Notice>>,
    changes: Mutex<Vec<(i64, bool)>>,
    passes: Mutex<Vec<(usize, usize)>>,
    counts: Mutex<Vec<u32>>,
}

impl super::sync::Sink for Recorder {
    fn changed(&self, account_id: i64, new_mail: bool) {
        self.changes.lock().unwrap().push((account_id, new_mail));
    }
    fn announce(&self, notice: super::sync::Notice) {
        self.notices.lock().unwrap().push(notice);
    }
    fn checked(&self, accounts: usize, failing: usize) {
        self.passes.lock().unwrap().push((accounts, failing));
    }
    fn unread(&self, count: u32) {
        self.counts.lock().unwrap().push(count);
    }
}

fn engine(f: &Fixture) -> (Arc<super::sync::SyncEngine>, Arc<Recorder>) {
    let sink = Arc::new(Recorder::default());
    (
        super::sync::SyncEngine::new(Arc::clone(&f.mail), sink.clone()),
        sink,
    )
}

fn gmail_calls(f: &Fixture, path: &str) -> usize {
    f.server
        .requests()
        .iter()
        .filter(|r| r.starts_with(&format!("GET /gmail/{path}")))
        .count()
}

#[tokio::test]
async fn the_first_answer_is_a_baseline_and_announces_nothing() {
    let f = fixture(false).await;
    let (engine, sink) = engine(&f);
    engine.round(true).await;
    assert_eq!(*sink.passes.lock().unwrap(), [(2, 0)]);
    assert_eq!(gmail_calls(&f, "profile"), 2, "one per account");
    assert_eq!(gmail_calls(&f, "history"), 0);
    assert!(sink.notices.lock().unwrap().is_empty());
    assert!(sink.changes.lock().unwrap().is_empty());
    // The tray count covers both accounts and is asked for once.
    assert_eq!(*sink.counts.lock().unwrap(), [6]);
}

#[tokio::test]
async fn new_unread_mail_is_announced_once_with_who_and_what() {
    let f = fixture(false).await;
    let (engine, sink) = engine(&f);
    engine.round(true).await; // baseline: history id 100
    engine.round(true).await;
    {
        let notices = sink.notices.lock().unwrap();
        assert_eq!(notices.len(), 1, "B's message was already read");
        let notice = &notices[0];
        assert_eq!(notice.account_id, f.a);
        assert_eq!(notice.account_email, "a@example.test");
        assert_eq!(notice.total, 1);
        assert_eq!(notice.items[0].thread_id, "a1");
        assert_eq!(notice.items[0].sender, "alice");
        assert_eq!(notice.items[0].subject, "Subject a1");
    }
    let mut changes = sink.changes.lock().unwrap().clone();
    changes.sort_unstable();
    assert_eq!(changes, [(f.a, true), (f.b, false)]);

    // Gmail repeats the same message: no second announcement.
    engine.round(true).await;
    assert_eq!(sink.notices.lock().unwrap().len(), 1);
    // Nothing changed after that.
    let before = sink.changes.lock().unwrap().len();
    engine.round(true).await;
    assert_eq!(sink.changes.lock().unwrap().len(), before);
}

#[tokio::test]
async fn with_notifications_off_lists_still_learn_of_new_mail() {
    let f = fixture(false).await;
    let (engine, sink) = engine(&f);
    engine.round(false).await;
    engine.round(false).await;
    assert!(sink.notices.lock().unwrap().is_empty());
    assert!(sink.changes.lock().unwrap().contains(&(f.a, true)));
    assert_eq!(
        gmail_calls(&f, "threads/"),
        0,
        "no look-ups were made for toasts"
    );
}

#[tokio::test]
async fn history_that_is_too_old_starts_over_and_refreshes() {
    let f = fixture(false).await;
    let (engine, sink) = engine(&f);
    engine.start_from(f.a, "1");
    engine.start_from(f.b, "1");
    engine.round(true).await;
    let mut changes = sink.changes.lock().unwrap().clone();
    changes.sort_unstable();
    assert_eq!(changes, [(f.a, false), (f.b, false)]);
    assert!(sink.notices.lock().unwrap().is_empty());
    // From now on it asks from the new baseline.
    engine.round(true).await;
    assert!(
        f.server
            .requests()
            .iter()
            .any(|r| r.starts_with("GET /gmail/history?startHistoryId=100&"))
    );
}

#[tokio::test]
async fn one_account_failing_does_not_stop_the_others_and_is_left_alone_for_a_while() {
    let f = fixture(true).await; // B is refused
    let (engine, sink) = engine(&f);
    engine.round(true).await; // A's baseline works, B's fails
    engine.round(true).await; // A hears of new mail
    assert_eq!(sink.notices.lock().unwrap().len(), 1);
    let asked_b = |f: &Fixture| {
        f.server
            .requests()
            .iter()
            .filter(|r| r.to_ascii_lowercase().contains("bearer at-b"))
            .count()
    };
    let before = asked_b(&f);
    engine.round(true).await;
    assert_eq!(asked_b(&f), before, "B is not asked again straight away");
    // The tray counts the account that answers; the failing one is not asked.
    assert_eq!(*sink.counts.lock().unwrap(), [3]);
    // Every pass says how many accounts were asked and how many are failing.
    assert_eq!(*sink.passes.lock().unwrap(), [(2, 1), (2, 1), (2, 1)]);
}
