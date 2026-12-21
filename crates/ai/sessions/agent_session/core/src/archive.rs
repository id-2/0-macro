//! Plain-text external transcripts, permanently separate from executable sessions.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Maximum number of sessions per stored batch.
pub const MAX_ARCHIVE_SESSIONS: usize = 20;
/// Maximum aggregate number of messages per stored batch.
pub const MAX_ARCHIVE_MESSAGES: usize = 1_000;
/// Maximum aggregate UTF-8 text size per stored batch.
pub const MAX_ARCHIVE_TEXT_BYTES: usize = 1024 * 1024;
/// Maximum serialized JSON size, including escaping, timestamps and keys.
pub const MAX_ARCHIVE_BODY_BYTES: usize = 7 * 1024 * 1024;

/// Attribution for display only. No role can supply runtime instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ArchiveRole {
    /// Human author.
    User,
    /// External assistant.
    Assistant,
    /// External system text.
    System,
    /// External tool text, not a tool invocation.
    Tool,
}

/// A plain-text message in source ordering.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveMessageInput {
    /// Display role.
    pub role: ArchiveRole,
    /// Plain text; never interpreted as ACP, credentials, or tool arguments.
    pub content: String,
    /// Original message timestamp, when provided.
    pub created_at: Option<DateTime<Utc>>,
}

/// A concluded transcript identified by the source's stable session ID.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveSessionInput {
    /// Originating AI tool.
    pub source: String,
    /// Stable identifier within that source.
    pub external_id: String,
    /// Original title.
    pub title: String,
    /// Original creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Original last-modified timestamp.
    pub updated_at: DateTime<Utc>,
    /// Plain messages in original order.
    pub messages: Vec<ArchiveMessageInput>,
}

/// Session import request admitted against an owned, active onboarding run.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveImportRequest {
    /// Active onboarding run.
    pub run_id: Uuid,
    /// Bounded batch of concluded transcripts.
    pub sessions: Vec<ArchiveSessionInput>,
}

/// Outcome of one entry in a successful archive import batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ArchiveImportStatus {
    /// New archive created and attributed to the run.
    Added,
    /// Archive already existed and was not changed.
    Duplicate,
}

/// Result for a particular input position.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ArchiveImportItem {
    /// Zero-based index of the input.
    pub index: usize,
    /// Whether a new archive was created.
    pub status: ArchiveImportStatus,
    /// The newly created or pre-existing archive UUID.
    pub session_id: Uuid,
}

/// Import outcomes in input order.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
pub struct ArchiveImportResponse {
    /// One result per submitted archive.
    pub items: Vec<ArchiveImportItem>,
}

/// Safe error categories for HTTP and background import consumers.
#[derive(Debug, thiserror::Error)]
pub enum ArchiveImportError {
    /// Rejected by structural bounds before opening a transaction.
    #[error("{0}")]
    Invalid(&'static str),
    /// Missing, expired, rolled-back, or belonging to another principal.
    #[error("No active onboarding run")]
    InactiveRun,
    /// Persistence failed. Do not disclose this error to callers.
    #[error("Archive storage unavailable")]
    Storage(#[source] anyhow::Error),
}

/// Validates a batch before any writes, irrespective of which ingress called it.
pub fn validate_archive_batch(sessions: &[ArchiveSessionInput]) -> Result<(), ArchiveImportError> {
    use ArchiveImportError::Invalid;
    if sessions.is_empty() || sessions.len() > MAX_ARCHIVE_SESSIONS {
        return Err(Invalid("Expected 1 to 20 archived sessions"));
    }
    let mut message_count = 0;
    let mut text_bytes = 0;
    for session in sessions {
        if !bounded_label(&session.source, 128)
            || !bounded_label(&session.external_id, 512)
            || !bounded_label(&session.title, 512)
        {
            return Err(Invalid("Invalid archive source, identifier, or title"));
        }
        message_count += session.messages.len();
        if message_count > MAX_ARCHIVE_MESSAGES {
            return Err(Invalid("Too many archive messages"));
        }
        text_bytes += session.source.len() + session.external_id.len() + session.title.len();
        for message in &session.messages {
            let len = message.content.len();
            if len > 64 * 1024 || message.content.contains('\0') {
                return Err(Invalid("Invalid archive message text"));
            }
            text_bytes += len;
        }
        if text_bytes > MAX_ARCHIVE_TEXT_BYTES {
            return Err(Invalid("Archive text exceeds 1 MiB"));
        }
    }
    Ok(())
}

fn bounded_label(text: &str, max: usize) -> bool {
    !text.is_empty()
        && text.len() <= max
        && text == text.trim()
        && !text.chars().any(char::is_control)
}

/// Owner-only history and search summary without message data.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ArchiveSummary {
    /// Archive UUID, never a live session UUID.
    pub id: Uuid,
    /// Originating AI tool.
    pub source: String,
    /// Original title.
    pub title: String,
    /// Original creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Original last-modified timestamp.
    pub updated_at: DateTime<Utc>,
    /// Time imported into Rox.
    pub archived_at: DateTime<Utc>,
}

/// Owner-only archive transcript.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ArchiveDetail {
    /// List fields, flattened to the same JSON shape as archive summaries.
    #[serde(flatten)]
    pub summary: ArchiveSummary,
    /// Original plain-text messages.
    pub messages: Vec<ArchiveMessageInput>,
}

/// Bounded search parameters after validation.
pub struct ArchiveSearch {
    /// Optional plain-text query.
    pub query: Option<String>,
    /// Exclusive creation-order boundary.
    pub before: Option<(DateTime<Utc>, Uuid)>,
    /// Maximum rows to return.
    pub limit: u32,
}

impl ArchiveSearch {
    /// Reject excessive search input and parse the opaque cursor.
    pub fn new(
        query: Option<String>,
        before: Option<&str>,
        limit: u32,
    ) -> Result<Self, &'static str> {
        if !(1..=50).contains(&limit) {
            return Err("Archive page size must be between 1 and 50");
        }
        if query
            .as_ref()
            .is_some_and(|query| query.len() > 256 || query.contains('\0'))
        {
            return Err("Invalid archive search text");
        }
        let query = query.filter(|query| !query.trim().is_empty());
        let before = before
            .map(|cursor| -> Result<_, &'static str> {
                let (when, id) = cursor.split_once('~').ok_or("Invalid archive cursor")?;
                let date =
                    DateTime::parse_from_rfc3339(when).map_err(|_| "Invalid archive cursor")?;
                let id = Uuid::parse_str(id).map_err(|_| "Invalid archive cursor")?;
                Ok((date.to_utc(), id))
            })
            .transpose()?;
        Ok(Self {
            query,
            before,
            limit,
        })
    }
}

/// One owner-filtered page of archive entries.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ArchivePage {
    /// Latest matching archived sessions first.
    pub items: Vec<ArchiveSummary>,
    /// Pass back unchanged to obtain older entries.
    pub next_cursor: Option<String>,
}

/// Continuation reservation result.
#[derive(Debug, PartialEq, Eq)]
pub enum ArchiveContinuation {
    /// Live session already exists under a matching reservation.
    Open,
    /// The reserved ID may be used to open the live session.
    Reserved,
    /// The archive is absent for this principal.
    Missing,
    /// The requested live ID is already in use for another purpose.
    Conflict,
}

/// Storage port for the isolated archive data set.
pub trait ArchiveStore: Send + Sync + 'static {
    /// Import a bounded batch for the verified principal and run.
    fn import(
        &self,
        owner: &str,
        request: ArchiveImportRequest,
    ) -> impl Future<Output = Result<ArchiveImportResponse, ArchiveImportError>> + Send;

    /// Read a bounded owner-filtered page.
    fn list(
        &self,
        owner: &str,
        search: ArchiveSearch,
    ) -> impl Future<Output = anyhow::Result<ArchivePage>> + Send;

    /// Read one archive; returns none for a non-owner.
    fn read(
        &self,
        owner: &str,
        archive: Uuid,
    ) -> impl Future<Output = anyhow::Result<Option<ArchiveDetail>>> + Send;

    /// Protect a new live ID and attach it to an owned archive, or recognize a retry.
    fn reserve_continuation(
        &self,
        owner: &str,
        archive: Uuid,
        live_session: Uuid,
    ) -> impl Future<Output = anyhow::Result<ArchiveContinuation>> + Send;

    /// Read the archive reference when both archive and live session belong to the caller.
    fn context_for_live(
        &self,
        owner: &str,
        live_session: Uuid,
    ) -> impl Future<Output = anyhow::Result<Option<Uuid>>> + Send;
}
