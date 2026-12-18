//! The subset of Gmail API response shapes Relay reads. Unknown fields are ignored.

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct LabelList {
    pub labels: Vec<Label>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Label {
    pub id: String,
    pub name: String,
    /// "system" or "user".
    #[serde(rename = "type")]
    pub kind: String,
    pub threads_unread: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThreadList {
    pub threads: Vec<ThreadRef>,
    pub next_page_token: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThreadRef {
    pub id: String,
    pub snippet: String,
    /// Changes whenever anything in the conversation changes.
    pub history_id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Thread {
    pub id: String,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub thread_id: String,
    pub label_ids: Vec<String>,
    pub snippet: String,
    /// Milliseconds since the epoch, as a decimal string.
    pub internal_date: String,
    pub payload: Part,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct AttachmentData {
    /// URL-safe base64.
    pub data: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageList {
    pub messages: Vec<MessageRef>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageRef {
    pub id: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DraftList {
    pub drafts: Vec<DraftRef>,
    pub next_page_token: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct DraftRef {
    pub id: String,
    pub message: MessageRef,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub id: String,
    pub message: Message,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Part {
    pub mime_type: String,
    pub filename: String,
    pub headers: Vec<Header>,
    pub body: Body,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Body {
    pub size: u64,
    /// Set when the content has to be fetched separately.
    #[serde(rename = "attachmentId")]
    pub attachment_id: Option<String>,
    /// URL-safe base64; absent for attachments fetched separately.
    pub data: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    /// Where the mailbox's change history stands now.
    pub history_id: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HistoryPage {
    pub history: Vec<HistoryRecord>,
    pub next_page_token: Option<String>,
    /// Where the history stands after this answer; the next call starts here.
    pub history_id: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HistoryRecord {
    pub messages_added: Vec<HistoryMessage>,
    pub messages_deleted: Vec<HistoryMessage>,
    pub labels_added: Vec<HistoryMessage>,
    pub labels_removed: Vec<HistoryMessage>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HistoryMessage {
    pub message: ChangedMessage,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChangedMessage {
    pub id: String,
    pub thread_id: String,
    pub label_ids: Vec<String>,
}
