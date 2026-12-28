//! What an object shows an agent at each level.
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    models::{CharRange, ObjectRef},
    ports::AccessError,
};

#[cfg(test)]
mod test;

/// The properties [`crate::models::ObjectKind::metadata_fields`] allows, those
/// of the object's kind set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectMetadata {
    /// When the message was sent or received.
    pub date: Option<DateTime<Utc>>,
    /// The message's mailbox labels.
    pub labels: Option<Vec<String>>,
    /// Whether the message has attachments.
    pub has_attachments: Option<bool>,
    /// When the document last changed.
    pub updated_at: Option<DateTime<Utc>>,
}

/// What an approved request opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// Only that the object exists.
    Exists,
    /// Its allow-listed properties.
    Metadata(ObjectMetadata),
    /// Text: the fragment, or all of the content.
    Text(String),
}

/// People's objects, read without any access check of their own: the caller
/// decides first. Each read answers `None` when the object does not exist or
/// is not `owner`'s, so a request never reaches a third person's object.
/// `async_trait` because the router holds it as an `Arc<dyn ObjectContents>`.
#[async_trait]
pub trait ObjectContents: Send + Sync + 'static {
    /// The object's allow-listed properties.
    async fn metadata(
        &self,
        owner: &RoxUserIdStr<'_>,
        object: &ObjectRef,
    ) -> Result<Option<ObjectMetadata>, AccessError>;

    /// The document's text or the message's body; [`AccessError::NoText`]
    /// when it has no text form.
    async fn text(
        &self,
        owner: &RoxUserIdStr<'_>,
        object: &ObjectRef,
    ) -> Result<Option<String>, AccessError>;

    /// The text of one of the message's attachments; [`AccessError::NoText`]
    /// when it has none.
    async fn attachment_text(
        &self,
        owner: &RoxUserIdStr<'_>,
        message: &ObjectRef,
        attachment: &str,
    ) -> Result<Option<String>, AccessError>;
}

/// The tasks agents work on. `async_trait` because the router holds it as an
/// `Arc<dyn AgentTasks>`.
#[async_trait]
pub trait AgentTasks: Send + Sync + 'static {
    /// Whether `task` is an open task assigned to `agent`. An agent says
    /// itself which of its tasks it works on; that the task is its own is
    /// what the server can confirm.
    async fn works_on(&self, agent: &RoxUserIdStr<'_>, task: Uuid) -> Result<bool, AccessError>;
}

/// The characters of `text` in `range`, short or empty when it ends before.
pub(crate) fn select(text: &str, range: CharRange) -> &str {
    let at = |position: u32| {
        text.char_indices()
            .nth(position as usize)
            .map_or(text.len(), |(index, _)| index)
    };
    text.get(at(range.start)..at(range.end)).unwrap_or_default()
}

/// Identifies a fragment's text without keeping it.
pub fn digest(text: &str) -> Vec<u8> {
    Sha256::digest(text.as_bytes()).to_vec()
}
