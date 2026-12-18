//! Downloading the attachments of a message the user is reading.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use zeroize::Zeroizing;

use super::pacer::{Priority, cost};
use super::staged::{self, Staged, StagedInfo};
use super::{MailService, has_label, parse};
use crate::error::AppError;

/// Gmail itself does not allow attachments above 25 MB.
const MAX_BYTES: usize = 50 * 1024 * 1024;

/// An attachment of a message, found from what Gmail says about it.
#[derive(Debug, Clone)]
pub struct Found {
    pub filename: String,
    pub attachment_id: Option<String>,
    /// Small attachments can be inside the message itself.
    pub inline: Option<String>,
}

fn decode(data: &str) -> Result<Zeroizing<Vec<u8>>, AppError> {
    URL_SAFE_NO_PAD
        .decode(data.trim_end_matches('='))
        .map(Zeroizing::new)
        .map_err(|_| AppError::Google("unexpected Gmail response".into()))
}

impl MailService {
    /// Adds files the user picked. The bytes are not kept anywhere else.
    pub async fn attach(
        &self,
        draft_key: &str,
        picked: Vec<(String, Vec<u8>)>,
    ) -> Result<Vec<StagedInfo>, AppError> {
        let handle = self.draft_handle(draft_key);
        let mut handle = handle.lock().await;
        if handle.closed {
            return Err(AppError::InvalidInput("This message is already closed."));
        }
        let bytes = picked.iter().map(|(_, b)| b.len()).sum();
        staged::fits(&handle.files, picked.len(), bytes)?;
        for (name, data) in picked {
            handle.files.push(Staged::new(&name, "", data));
        }
        Ok(staged::infos(&handle.files))
    }

    /// Takes one file off the message.
    pub async fn detach(&self, draft_key: &str, id: &str) -> Vec<StagedInfo> {
        let handle = self.draft_handle(draft_key);
        let mut handle = handle.lock().await;
        handle.files.retain(|f| f.id != id);
        staged::infos(&handle.files)
    }

    /// Drops the held bytes when the window closes. The Gmail draft keeps them.
    pub async fn release_files(&self, draft_key: &str) {
        let handle = self.draft_handle(draft_key);
        handle.lock().await.files.clear();
    }

    /// Downloads attachments of a received message or draft, to be held.
    pub(super) async fn stage_listed(
        &self,
        account_id: i64,
        message_id: &str,
        listed: &[parse::Attachment],
    ) -> Result<Vec<Staged>, AppError> {
        staged::fits(
            &[],
            listed.len(),
            listed.iter().map(|a| a.size as usize).sum(),
        )?;
        let mut held: Vec<Staged> = Vec::new();
        for a in listed {
            let found = Found {
                filename: a.filename.clone(),
                attachment_id: a.attachment_id.clone(),
                inline: a.inline.clone(),
            };
            let bytes = self
                .fetch_attachment(account_id, message_id, &found)
                .await?;
            held.push(Staged::new(&a.filename, &a.mime_type, bytes.to_vec()));
        }
        Ok(held)
    }

    /// For a forward: the original's attachments go along.
    pub async fn stage_original(
        &self,
        account_id: i64,
        thread_id: &str,
        message_id: &str,
        draft_key: &str,
    ) -> Result<Vec<StagedInfo>, AppError> {
        let message = self.message(account_id, thread_id, message_id).await?;
        if has_label(&message, "SPAM") {
            return Err(AppError::InvalidInput(
                "Spam cannot be answered or forwarded here.",
            ));
        }
        let listed = parse::content(&message.payload).attachments;
        let files = self.stage_listed(account_id, message_id, &listed).await?;
        let shown = staged::infos(&files);
        let handle = self.draft_handle(draft_key);
        handle.lock().await.files = files;
        Ok(shown)
    }

    /// Finds attachment number `index`. `name` is what the list showed: if it
    /// no longer matches, the message changed and nothing is downloaded.
    pub async fn find_attachment(
        &self,
        account_id: i64,
        thread_id: &str,
        message_id: &str,
        index: usize,
        name: &str,
    ) -> Result<Found, AppError> {
        let message = self.message(account_id, thread_id, message_id).await?;
        if has_label(&message, "SPAM") {
            return Err(AppError::InvalidInput(
                "Attachments of spam cannot be saved. Use Not spam first.",
            ));
        }
        let listed = parse::content(&message.payload).attachments;
        let attachment =
            listed
                .get(index)
                .filter(|a| a.filename == name)
                .ok_or(AppError::InvalidInput(
                    "That attachment is no longer there.",
                ))?;
        if attachment.attachment_id.is_none() && attachment.inline.is_none() {
            return Err(AppError::InvalidInput("That attachment cannot be saved."));
        }
        Ok(Found {
            filename: attachment.filename.clone(),
            attachment_id: attachment.attachment_id.clone(),
            inline: attachment.inline.clone(),
        })
    }

    /// The bytes. They are only ever held in memory, then written where the
    /// user chose.
    pub async fn fetch_attachment(
        &self,
        account_id: i64,
        message_id: &str,
        found: &Found,
    ) -> Result<Zeroizing<Vec<u8>>, AppError> {
        let bytes = match (&found.inline, &found.attachment_id) {
            (Some(data), _) => decode(data)?,
            (None, Some(id)) => {
                self.pacer
                    .spend(account_id, cost::ATTACHMENT, Priority::Now)
                    .await;
                let data = self
                    .with_token(account_id, |token| {
                        let (gmail, message, id) =
                            (self.gmail.clone(), message_id.to_owned(), id.clone());
                        async move { gmail.attachment(&token, &message, &id).await }
                    })
                    .await?;
                decode(&data)?
            }
            (None, None) => return Err(AppError::InvalidInput("That attachment cannot be saved.")),
        };
        if bytes.len() > MAX_BYTES {
            return Err(AppError::InvalidInput("That attachment is too large."));
        }
        Ok(bytes)
    }
}
