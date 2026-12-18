//! Drafts: saved to Gmail as the user writes, with an encrypted copy on this
//! computer only while that fails.

use std::sync::{Arc, PoisonError};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use super::pacer::{Priority, cost};
use super::{MailService, SendRequest, compose, parse, recovery};
use crate::error::AppError;
use crate::gmail::SendFailure;
use crate::secrets::Secret;

/// Pages of 500 searched for a draft before giving up.
const DRAFT_PAGES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    Gmail,
    /// Gmail does not have it yet; the encrypted copy does.
    Local,
}

/// What is known about one message being written. Locked for the whole of a
/// save, send or discard, so they happen one after another.
#[derive(Default)]
pub(super) struct Handle {
    pub account_id: Option<i64>,
    pub draft_id: Option<String>,
    pub thread_id: Option<String>,
    pub threading: compose::Threading,
    /// Waiting to go out with the message. Never written to disk.
    pub files: Vec<super::staged::Staged>,
    /// Message-ID of a create whose answer was lost.
    unsure: Option<String>,
    /// Sent or discarded: a late save must not bring it back.
    pub closed: bool,
}

pub(super) fn message_id(client_id: &str, email: &str) -> String {
    let domain = email.rsplit('@').next().unwrap_or("localhost");
    format!("{client_id}.relay@{domain}")
}

impl MailService {
    pub(super) fn draft_handle(&self, key: &str) -> Arc<tokio::sync::Mutex<Handle>> {
        let mut drafts = self.drafts.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(drafts.entry(key.to_owned()).or_default())
    }

    /// Runs a one-attempt write, refreshing the token if Gmail rejects it
    /// before accepting anything.
    pub(super) async fn once<T, F, Fut>(&self, account_id: i64, call: F) -> Result<T, SendFailure>
    where
        F: Fn(Secret) -> Fut,
        Fut: Future<Output = Result<T, SendFailure>>,
    {
        let token = self
            .accounts
            .access_token(account_id)
            .await
            .map_err(SendFailure::NotSent)?;
        match call(token).await {
            Err(SendFailure::NotSent(AppError::AuthRequired)) => {
                let fresh = self
                    .accounts
                    .refresh_access_token(account_id)
                    .await
                    .map_err(SendFailure::NotSent)?;
                call(fresh).await
            }
            other => other,
        }
    }

    pub async fn save_draft(
        &self,
        account_id: i64,
        request: SendRequest,
    ) -> Result<Saved, AppError> {
        let handle = self.draft_handle(&request.draft_key);
        let mut handle = handle.lock().await;
        if handle.closed {
            return Ok(Saved::Gmail);
        }
        match self.upload(account_id, &request, &mut handle).await {
            Ok(()) => {
                if let Some(store) = &self.recovery {
                    store.remove(&request.draft_key);
                }
                Ok(Saved::Gmail)
            }
            Err(e @ AppError::InvalidInput(_)) => Err(e),
            Err(e) => {
                let Some(store) = &self.recovery else {
                    return Err(e);
                };
                store.write(&recovery::Kept {
                    account_id,
                    client_id: request.client_id,
                    draft_key: request.draft_key,
                    kind: request.kind,
                    to: request.to,
                    cc: request.cc,
                    bcc: request.bcc,
                    subject: request.subject,
                    body: request.body,
                    reply_to: request.reply_to,
                    draft_id: handle.draft_id.clone(),
                    thread_id: handle.thread_id.clone(),
                    in_reply_to: handle.threading.in_reply_to.clone(),
                    references: handle.threading.references.clone(),
                })?;
                Ok(Saved::Local)
            }
        }
    }

    /// Creates or replaces the Gmail draft.
    async fn upload(
        &self,
        account_id: i64,
        request: &SendRequest,
        handle: &mut Handle,
    ) -> Result<(), AppError> {
        let account = self.sender(account_id).await?;
        if handle.account_id.is_some_and(|id| id != account_id) {
            // "From" changed: the draft moves to the other account.
            if let (Some(old), Some(draft)) = (handle.account_id, handle.draft_id.take()) {
                let _ = self.delete_draft(old, &draft).await;
            }
            let files = std::mem::take(&mut handle.files);
            *handle = Handle::default();
            handle.files = files;
        }
        handle.account_id = Some(account_id);
        if handle.thread_id.is_none()
            && let Some((thread_id, original)) = &request.reply_to
        {
            let original = self.message(account_id, thread_id, original).await?;
            handle.threading = compose::threading(&original);
            handle.thread_id = Some(thread_id.clone());
        }

        let from = parse::Address {
            name: account.display_name.clone().unwrap_or_default(),
            email: account.email.clone(),
        };
        let message = compose::draft(
            from,
            &request.to,
            &request.cc,
            &request.bcc,
            &request.subject,
            &request.body,
        )?;
        let id = message_id(&request.client_id, &account.email);
        let raw = URL_SAFE_NO_PAD.encode(compose::mime(
            &message,
            &id,
            &handle.threading,
            &handle.files,
        ));
        self.pacer
            .spend(account_id, cost::DRAFT, Priority::Now)
            .await;

        // A create that may have worked is looked for before making another.
        if handle.draft_id.is_none()
            && let Some(lost) = handle.unsure.clone()
        {
            handle.draft_id = self.find_draft(account_id, &lost).await?;
            handle.unsure = None;
        }
        let thread = handle.thread_id.clone();
        let thread = thread.as_deref();
        if let Some(draft) = handle.draft_id.clone() {
            let updated = self
                .once(account_id, |token| {
                    let (gmail, draft, raw) = (self.gmail.clone(), draft.clone(), raw.clone());
                    async move { gmail.update_draft(&token, &draft, &raw, thread).await }
                })
                .await;
            match updated {
                Ok(()) => {
                    self.changed_thread(account_id, thread);
                    return Ok(());
                }
                // Removed elsewhere: what is being written still gets saved.
                Err(SendFailure::NotSent(AppError::DraftGone)) => handle.draft_id = None,
                Err(SendFailure::NotSent(e)) => return Err(e),
                Err(SendFailure::Unknown) => return Err(AppError::Network),
            }
        }
        let created = self
            .once(account_id, |token| {
                let (gmail, raw) = (self.gmail.clone(), raw.clone());
                async move { gmail.create_draft(&token, &raw, thread).await }
            })
            .await;
        match created {
            Ok(draft) => {
                handle.draft_id = Some(draft);
                self.changed_thread(account_id, thread);
                Ok(())
            }
            Err(SendFailure::NotSent(e)) => Err(e),
            Err(SendFailure::Unknown) => {
                handle.unsure = Some(id);
                Err(AppError::Network)
            }
        }
    }

    /// The draft carrying a Message-ID, if there is one.
    async fn find_draft(
        &self,
        account_id: i64,
        message_id: &str,
    ) -> Result<Option<String>, AppError> {
        let search = format!("rfc822msgid:{message_id}");
        let list = self
            .with_token(account_id, |token| {
                let (gmail, search) = (self.gmail.clone(), search.clone());
                async move { gmail.list_drafts(&token, Some(&search), None).await }
            })
            .await?;
        Ok(list.drafts.into_iter().next().map(|d| d.id))
    }

    async fn delete_draft(&self, account_id: i64, draft_id: &str) -> Result<(), AppError> {
        self.pacer
            .spend(account_id, cost::DRAFT, Priority::Now)
            .await;
        self.with_token(account_id, |token| {
            let (gmail, id) = (self.gmail.clone(), draft_id.to_owned());
            async move { gmail.delete_draft(&token, &id).await }
        })
        .await
    }

    /// Deletes the draft the user chose to throw away.
    pub async fn discard_draft(&self, draft_key: &str) -> Result<(), AppError> {
        let handle = self.draft_handle(draft_key);
        let mut handle = handle.lock().await;
        if let Some(account_id) = handle.account_id {
            if handle.draft_id.is_none()
                && let Some(lost) = handle.unsure.clone()
            {
                handle.draft_id = self.find_draft(account_id, &lost).await?;
            }
            if let Some(draft) = handle.draft_id.clone() {
                self.delete_draft(account_id, &draft).await?;
                self.changed_thread(account_id, handle.thread_id.as_deref());
            }
        }
        handle.draft_id = None;
        handle.closed = true;
        handle.files.clear();
        if let Some(store) = &self.recovery {
            store.remove(draft_key);
        }
        Ok(())
    }

    /// Reads the Gmail draft behind one message so it can be edited here.
    pub async fn open_draft(
        &self,
        account_id: i64,
        message_id: &str,
        draft_key: &str,
    ) -> Result<(compose::Reopened, Vec<super::staged::StagedInfo>), AppError> {
        self.sender(account_id).await?;
        let mut page = None;
        let mut found = None;
        for _ in 0..DRAFT_PAGES {
            self.pacer
                .spend(account_id, cost::DRAFT, Priority::Now)
                .await;
            let list = self
                .with_token(account_id, |token| {
                    let (gmail, page) = (self.gmail.clone(), page.clone());
                    async move { gmail.list_drafts(&token, None, page.as_deref()).await }
                })
                .await?;
            found = list
                .drafts
                .into_iter()
                .find(|d| d.message.id == message_id)
                .map(|d| d.id);
            page = list.next_page_token;
            if found.is_some() || page.is_none() {
                break;
            }
        }
        let Some(draft_id) = found else {
            return Err(AppError::InvalidInput("That draft is no longer there."));
        };
        self.pacer
            .spend(account_id, cost::THREAD_FULL, Priority::Now)
            .await;
        let draft = self
            .with_token(account_id, |token| {
                let (gmail, id) = (self.gmail.clone(), draft_id.clone());
                async move { gmail.draft(&token, &id).await }
            })
            .await?;
        let files = self
            .stage_listed(
                account_id,
                &draft.message.id,
                &parse::content(&draft.message.payload).attachments,
            )
            .await?;
        let content = compose::reopen(&draft.message);
        let handle = self.draft_handle(draft_key);
        let mut handle = handle.lock().await;
        handle.account_id = Some(account_id);
        handle.draft_id = Some(draft_id);
        let shown = super::staged::infos(&files);
        handle.files = files;
        // A draft that answers something stays in that conversation.
        handle.threading = compose::draft_threading(&draft.message);
        handle.thread_id = handle
            .threading
            .in_reply_to
            .is_some()
            .then(|| draft.message.thread_id.clone())
            .filter(|id| !id.is_empty());
        Ok((content, shown))
    }

    /// A message left over from an earlier run that Gmail never received.
    pub async fn recover_draft(&self) -> Option<recovery::Kept> {
        let kept = self.recovery.as_ref()?.first()?;
        let handle = self.draft_handle(&kept.draft_key);
        let mut handle = handle.lock().await;
        handle.account_id = Some(kept.account_id);
        handle.draft_id = kept.draft_id.clone();
        handle.thread_id = kept.thread_id.clone();
        handle.threading = compose::Threading {
            in_reply_to: kept.in_reply_to.clone(),
            references: kept.references.clone(),
        };
        Some(kept)
    }
}
