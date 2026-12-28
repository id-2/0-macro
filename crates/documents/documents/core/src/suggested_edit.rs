//! Edits suggested for the text a document discussion is on.
//!
//! An agent suggests with comment access: the suggestion is a reply in the
//! discussion and leaves the document alone. A person with edit access accepts
//! or rejects it. Accepting replaces the text only while it still reads as it
//! did when the edit was suggested, and one accept runs per discussion at a
//! time, so of several suggestions for one text none overwrites another.

use chrono::{DateTime, Utc};
use entity_access_core::models::{
    EditAccessLevel, EntityAccessAuth, EntityAccessReceipt, EntityType,
};
use messages_core::{
    api::{MessageCommands, MessageReader},
    models::{MessageAttribution, PostMessage, PostMessageNotificationPolicy, ThreadAnchor},
    ports::MessageError,
    service::{MessageView, MessageWrite},
};
use permissions_types::share_permission::access_level::AccessLevel;
use shared_types::document::{DocumentBasic, FileType};
use std::future::Future;
use uuid::Uuid;

use super::models::DocumentError;
use super::permission_token::encode_receipt_permission_token;
use super::ports::editing::{EditingWorkerService, MarkedTextRefusal, MarkedTextReplacement};

#[cfg(test)]
mod test;

/// Longest replacement, in UTF-16 units as the editing worker counts it.
pub const REPLACEMENT_LIMIT: usize = 10_000;

/// Most suggestions that can wait in one discussion.
pub const WAITING_LIMIT: usize = 50;

/// Where a suggested edit stands.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, strum::Display, strum::EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub enum SuggestedEditStatus {
    /// Waits for a person's decision.
    Pending,
    /// Accepted, and being written into the document. One that stays here was
    /// interrupted; accepting it again finishes it.
    Applying,
    /// In the document.
    Accepted,
    /// Turned down; the document was left alone.
    Rejected,
}

/// An edit suggested in a discussion.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub struct SuggestedEdit {
    /// The reply that carries the suggestion.
    pub message_id: Uuid,
    /// The discussion it was made in.
    pub thread_id: Uuid,
    /// The text as it read when the edit was suggested.
    pub original_text: String,
    /// What the text would read instead.
    pub replacement_text: String,
    /// Where it stands.
    pub status: SuggestedEditStatus,
    /// Who accepted or rejected it.
    pub decided_by: Option<String>,
    /// When it was accepted or rejected.
    pub decided_at: Option<DateTime<Utc>>,
    /// When it was suggested.
    pub created_at: DateTime<Utc>,
    /// The running accept, which only its holder gives back or finishes.
    #[serde(skip)]
    pub claimed_at: Option<DateTime<Utc>>,
}

/// What a person decided about a suggested edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub enum SuggestedEditDecision {
    /// Write it into the document.
    Accept,
    /// Leave the document as it is.
    Reject,
}

/// What came of asking to accept or reject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claimed {
    /// The caller holds the decision; carries the edit as it now stands.
    Yes(SuggestedEdit),
    /// Another edit in this discussion, or this one, is being written.
    Busy,
    /// Already accepted or rejected.
    Settled(SuggestedEdit),
    /// No such suggestion.
    Missing,
}

/// Suggested edits, kept beside the replies that carry them.
#[cfg_attr(test, mockall::automock)]
pub trait SuggestedEditRepo: Send + Sync + 'static {
    /// Keep a suggestion for the reply about to be posted as `message_id`.
    fn insert(
        &self,
        message_id: Uuid,
        thread_id: Uuid,
        original_text: &str,
        replacement_text: &str,
    ) -> impl Future<Output = anyhow::Result<SuggestedEdit>> + Send;

    /// Drop a suggestion whose reply could not be posted.
    fn remove(&self, message_id: Uuid) -> impl Future<Output = anyhow::Result<()>> + Send;

    /// The suggestions of a discussion, oldest first.
    fn list(
        &self,
        thread_id: Uuid,
    ) -> impl Future<Output = anyhow::Result<Vec<SuggestedEdit>>> + Send;

    /// Take the discussion's one running accept for this suggestion.
    fn claim(&self, message_id: Uuid) -> impl Future<Output = anyhow::Result<Claimed>> + Send;

    /// Give the claim `claimed` holds back: the document was left alone. Does
    /// nothing once a later accept took it over.
    fn release(&self, claimed: &SuggestedEdit) -> impl Future<Output = anyhow::Result<()>> + Send;

    /// Record that a claimed suggestion is in the document. Not [`Claimed::Yes`]
    /// once a later accept took the claim over.
    fn accept(
        &self,
        claimed: &SuggestedEdit,
        decided_by: &str,
    ) -> impl Future<Output = anyhow::Result<Claimed>> + Send;

    /// Reject a suggestion that is still pending.
    fn reject(
        &self,
        message_id: Uuid,
        decided_by: &str,
    ) -> impl Future<Output = anyhow::Result<Claimed>> + Send;
}

/// An edit to suggest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestEditRequest<'a> {
    /// The discussion on the text.
    pub thread_id: Uuid,
    /// What the text should read instead, as plain text.
    pub replacement: &'a str,
    /// Why, in macro markdown; the body of the reply.
    pub reason: &'a str,
}

/// Why an edit was not suggested or not decided.
#[derive(Debug, thiserror::Error)]
pub enum SuggestedEditError {
    /// The request cannot be met as asked; the message says what to change.
    #[error("{0}")]
    Invalid(String),
    /// The text no longer reads as it did; nothing was written.
    #[error("the text has changed since this edit was suggested")]
    TextChanged,
    /// The text is gone from the document; nothing was written.
    #[error("the text this edit was for is no longer in the document")]
    TextGone,
    /// Another accept in the discussion is running.
    #[error("another edit of this text is being applied; try again in a minute")]
    Busy,
    /// Someone already decided otherwise.
    #[error("this edit was already {}", .0.status)]
    Settled(Box<SuggestedEdit>),
    /// No such suggestion in this document.
    #[error("suggested edit not found")]
    NotFound,
    /// Only a person decides.
    #[error("a person with edit access decides on suggested edits")]
    Forbidden,
    /// The receipt is not for this document, or the token could not be minted.
    #[error(transparent)]
    Document(#[from] DocumentError),
    /// The message service refused or failed.
    #[error(transparent)]
    Message(#[from] MessageError),
    /// The editing worker failed. An accept may have been applied; accepting
    /// again finishes it.
    #[error("the editing worker failed: {0}")]
    Editing(anyhow::Error),
    /// The suggestion could not be read or written.
    #[error("suggested edits could not be stored: {0}")]
    Storage(anyhow::Error),
}

/// Suggests edits, and applies the ones a person accepts.
pub struct SuggestedEdits<'a, Worker, Repo> {
    /// Reads and replaces the text under a discussion's mark.
    pub editing: &'a Worker,
    /// Reads discussions.
    pub messages: &'a dyn MessageReader,
    /// Posts the replies that carry suggestions.
    pub replies: &'a dyn MessageCommands,
    /// Keeps the suggestions.
    pub repo: &'a Repo,
    /// Signs the document tokens the worker joins with.
    pub jwt_secret: &'a str,
}

impl<Worker: EditingWorkerService, Repo: SuggestedEditRepo> SuggestedEdits<'_, Worker, Repo> {
    /// Suggest an edit of the text `request.thread_id` is on, as a reply there.
    #[tracing::instrument(
        skip_all,
        fields(
            document_id = %document.document_id,
            thread_id = %request.thread_id,
            replacement_len = request.replacement.len(),
        ),
        err
    )]
    pub async fn suggest(
        &self,
        write: EntityAccessReceipt<MessageWrite>,
        view: EntityAccessReceipt<MessageView>,
        document: &DocumentBasic,
        attribution: MessageAttribution,
        request: SuggestEditRequest<'_>,
    ) -> Result<SuggestedEdit, SuggestedEditError> {
        ensure_document(write.entity(), document)?;
        ensure_document(view.entity(), document)?;
        validate(document, &request)?;
        let document_id = document.document_id.as_str();
        let waiting = self.list(view.clone(), request.thread_id).await?;
        let waiting = waiting
            .iter()
            .filter(|edit| edit.status == SuggestedEditStatus::Pending)
            .count();
        if waiting >= WAITING_LIMIT {
            return Err(SuggestedEditError::Invalid(format!(
                "{WAITING_LIMIT} suggested edits already wait for a decision in this thread"
            )));
        }
        let mark_id = self
            .mark_of(view, request.thread_id)
            .await?
            .ok_or_else(|| {
                SuggestedEditError::Invalid(
                    "this discussion is not on text of the document, so there is no text to replace"
                        .to_string(),
                )
            })?;
        let token = encode_receipt_permission_token(&write, AccessLevel::Comment, self.jwt_secret)?;
        let original = match self
            .editing
            .replace_marked_text(
                document_id,
                &token,
                mark_id,
                request.replacement,
                None,
                true,
            )
            .await
            .map_err(SuggestedEditError::Editing)?
        {
            MarkedTextReplacement::Replaced { changed: false, .. } => {
                return Err(SuggestedEditError::Invalid(
                    "the text already reads exactly like this".to_string(),
                ));
            }
            MarkedTextReplacement::Replaced { previous_text, .. } => previous_text,
            MarkedTextReplacement::Refused(refusal) => return Err(refused(refusal)),
        };

        // Kept before the reply is posted: whoever hears of the reply finds it.
        let message_id = Uuid::now_v7();
        let edit = self
            .repo
            .insert(
                message_id,
                request.thread_id,
                &original,
                request.replacement,
            )
            .await
            .map_err(SuggestedEditError::Storage)?;
        let posted = self
            .replies
            .post(
                write,
                PostMessage {
                    id: Some(message_id),
                    attribution,
                    notification_policy: PostMessageNotificationPolicy::Default,
                    content: request.reason.to_owned(),
                    thread_id: Some(request.thread_id),
                    anchor: None,
                    mentions: vec![],
                    attachments: vec![],
                    nonce: None,
                },
            )
            .await;
        if let Err(error) = posted {
            if let Err(cleanup) = self.repo.remove(message_id).await {
                tracing::error!(error = ?cleanup, %message_id, "suggested edit left without its reply");
            }
            return Err(error.into());
        }
        Ok(edit)
    }

    /// The suggestions on the live replies of a discussion.
    #[tracing::instrument(skip_all, fields(%thread_id), err)]
    pub async fn list(
        &self,
        view: EntityAccessReceipt<MessageView>,
        thread_id: Uuid,
    ) -> Result<Vec<SuggestedEdit>, SuggestedEditError> {
        let thread = self.messages.get_thread(view, thread_id).await?;
        if thread.state.deleted_at.is_some() {
            return Err(SuggestedEditError::NotFound);
        }
        let mut edits = self
            .repo
            .list(thread_id)
            .await
            .map_err(SuggestedEditError::Storage)?;
        edits.retain(|edit| {
            thread
                .replies
                .iter()
                .any(|reply| reply.id == edit.message_id && reply.deleted_at.is_none())
        });
        Ok(edits)
    }

    /// Accept or reject a suggested edit. Repeating a decision that was already
    /// made succeeds; the opposite one is refused.
    #[tracing::instrument(
        skip_all,
        fields(document_id = %document.document_id, %message_id, ?decision),
        err
    )]
    pub async fn decide(
        &self,
        edit: EntityAccessReceipt<EditAccessLevel>,
        view: EntityAccessReceipt<MessageView>,
        document: &DocumentBasic,
        message_id: Uuid,
        decision: SuggestedEditDecision,
    ) -> Result<SuggestedEdit, SuggestedEditError> {
        ensure_document(edit.entity(), document)?;
        ensure_document(view.entity(), document)?;
        let EntityAccessAuth::Authenticated(person) = edit.auth() else {
            return Err(SuggestedEditError::Forbidden);
        };
        let person = person.to_string();
        // Under this document's receipt, so a suggestion elsewhere is not found.
        let reply = self.messages.get(view.clone(), message_id).await?;
        if reply.deleted_at.is_some() {
            return Err(SuggestedEditError::NotFound);
        }
        match decision {
            SuggestedEditDecision::Reject => {
                let claimed = self
                    .repo
                    .reject(message_id, &person)
                    .await
                    .map_err(SuggestedEditError::Storage)?;
                held(claimed, SuggestedEditStatus::Rejected)
            }
            SuggestedEditDecision::Accept => {
                let claimed = self
                    .repo
                    .claim(message_id)
                    .await
                    .map_err(SuggestedEditError::Storage)?;
                let suggestion = held(claimed, SuggestedEditStatus::Accepted)?;
                if suggestion.status == SuggestedEditStatus::Accepted {
                    return Ok(suggestion);
                }
                self.apply(edit, view, document, &suggestion, &person).await
            }
        }
    }

    /// Write a claimed suggestion into the document. The claim is given back
    /// whenever the document is known to be untouched.
    async fn apply(
        &self,
        edit: EntityAccessReceipt<EditAccessLevel>,
        view: EntityAccessReceipt<MessageView>,
        document: &DocumentBasic,
        suggestion: &SuggestedEdit,
        person: &str,
    ) -> Result<SuggestedEdit, SuggestedEditError> {
        let prepared = async {
            let mark_id = self
                .mark_of(view, suggestion.thread_id)
                .await?
                .ok_or(SuggestedEditError::TextGone)?;
            let token = encode_receipt_permission_token(&edit, AccessLevel::Edit, self.jwt_secret)?;
            Ok::<_, SuggestedEditError>((mark_id, token))
        }
        .await;
        let (mark_id, token) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.release(suggestion).await;
                return Err(error);
            }
        };
        let replaced = self
            .editing
            .replace_marked_text(
                &document.document_id,
                &token,
                mark_id,
                &suggestion.replacement_text,
                Some(&suggestion.original_text),
                false,
            )
            .await
            // The claim stays: the text may already be replaced.
            .map_err(SuggestedEditError::Editing)?;
        if let MarkedTextReplacement::Refused(refusal) = replaced {
            self.release(suggestion).await;
            return Err(refused(refusal));
        }
        let accepted = self
            .repo
            .accept(suggestion, person)
            .await
            .map_err(SuggestedEditError::Storage)?;
        held(accepted, SuggestedEditStatus::Accepted)
    }

    async fn release(&self, claimed: &SuggestedEdit) {
        if let Err(error) = self.repo.release(claimed).await {
            tracing::error!(error = ?error, message_id = %claimed.message_id, "suggested edit left claimed");
        }
    }

    /// The mark the discussion is on now; it changes when its text moves.
    async fn mark_of(
        &self,
        view: EntityAccessReceipt<MessageView>,
        thread_id: Uuid,
    ) -> Result<Option<Uuid>, SuggestedEditError> {
        let state = self.messages.get_thread(view, thread_id).await?.state;
        if state.deleted_at.is_some() {
            return Err(SuggestedEditError::NotFound);
        }
        Ok(match state.anchor {
            Some(ThreadAnchor::Markdown { mark_id, .. }) => Some(mark_id),
            _ => None,
        })
    }
}

fn ensure_document(
    entity: &entity_access_core::models::Entity,
    document: &DocumentBasic,
) -> Result<(), DocumentError> {
    if entity.entity_type != EntityType::Document || entity.entity_id != document.document_id {
        return Err(DocumentError::Unauthorized);
    }
    Ok(())
}

fn validate(
    document: &DocumentBasic,
    request: &SuggestEditRequest<'_>,
) -> Result<(), SuggestedEditError> {
    let invalid = |message: &str| Err(SuggestedEditError::Invalid(message.to_string()));
    if document.try_file_type() != Some(FileType::Md) {
        return invalid("edits can be suggested in Rox markdown documents only");
    }
    if request.replacement.trim().is_empty() {
        return invalid(
            "the replacement is empty; to suggest removing the text, say so in a comment",
        );
    }
    if request.replacement.contains(['\n', '\r']) {
        return invalid("the replacement must stay on one line: it replaces text inside one block");
    }
    if request.replacement.encode_utf16().count() > REPLACEMENT_LIMIT {
        return invalid("the replacement is longer than 10,000 characters");
    }
    if request.reason.trim().is_empty() {
        return invalid("say in a sentence why the text should change");
    }
    Ok(())
}

/// The suggestion once the caller holds it or finds it decided the same way.
fn held(
    claimed: Claimed,
    wanted: SuggestedEditStatus,
) -> Result<SuggestedEdit, SuggestedEditError> {
    match claimed {
        Claimed::Yes(edit) => Ok(edit),
        Claimed::Settled(edit) if edit.status == wanted => Ok(edit),
        Claimed::Settled(edit) => Err(SuggestedEditError::Settled(Box::new(edit))),
        Claimed::Busy => Err(SuggestedEditError::Busy),
        Claimed::Missing => Err(SuggestedEditError::NotFound),
    }
}

fn refused(refusal: MarkedTextRefusal) -> SuggestedEditError {
    match refusal {
        MarkedTextRefusal::Changed => SuggestedEditError::TextChanged,
        MarkedTextRefusal::Missing => SuggestedEditError::TextGone,
        MarkedTextRefusal::Unsupported(reason) => SuggestedEditError::Invalid(reason),
    }
}
