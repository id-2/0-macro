//! Transport-independent, authoritative schema for historical mail imports.
use chrono::{DateTime, Utc};
use pagination_types::Paginated;
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use utoipa::ToSchema;
use uuid::Uuid;

/// One occurrence in a frozen archive manifest. Equal MIME bytes may have
/// different keys: neither Message-ID nor a digest is an occurrence identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportEntry {
    pub key: String,
    pub filename: String,
    pub sha256: String,
    #[schema(minimum = 1, maximum = 33554432)]
    pub size: u64,
    #[serde(default, deserialize_with = "optional_received_date")]
    pub received_at: Option<DateTime<Utc>>,
    pub is_read: bool,
    pub is_starred: bool,
    /// Destination folders: `Inbox`, `Sent`, `Drafts` and `Archive` name system
    /// folders; other `/`-separated paths become labels created on commit.
    #[serde(default)]
    pub folders: Vec<String>,
}

/// The protocol that names a source's occurrences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportSourceKind {
    /// `UIDVALIDITY` and UID within one folder.
    Imap,
    /// `X-GM-MSGID`, which survives moves and folder resets.
    Gmail,
}

/// How far one complete snapshot read a source folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportFolderCursor {
    /// Opaque digest of the source folder name, never the name itself.
    #[schema(min_length = 64, max_length = 64)]
    pub folder: String,
    #[schema(minimum = 1)]
    pub uid_validity: u32,
    /// Zero when the folder was empty.
    pub last_uid: u32,
}

/// The mailbox a complete snapshot came from. A manifest that names its source
/// takes part in catch-up: occurrences an earlier import of the same inbox
/// already delivered are adopted instead of being imported twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportSource {
    /// Opaque digest of the source account and tag.
    #[schema(min_length = 64, max_length = 64)]
    pub key: String,
    pub kind: ImportSourceKind,
    /// A folder's `UIDVALIDITY` changed, so this snapshot reads the source from
    /// the start under new occurrence keys. Equal bytes in equal folders then
    /// identify what earlier imports already delivered.
    #[serde(default)]
    pub reset: bool,
    #[schema(max_items = 1000)]
    pub cursors: Vec<ImportFolderCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateImport {
    /// Client-generated UUID. Retrying the same immutable manifest is safe.
    pub id: Uuid,
    pub target_link_id: Uuid,
    #[schema(min_items = 1, max_items = 1000)]
    pub entries: Vec<ImportEntry>,
    #[serde(deserialize_with = "received_date")]
    pub fallback_received_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportState {
    Planned,
    Running,
    Paused,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportItemState {
    Pending,
    Imported,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportAction {
    Start,
    Pause,
    Resume,
    Cancel,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportControl {
    pub action: ImportAction,
}

/// What a rollback decided for one message its job created. Both are final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportRollbackOutcome {
    Removed,
    /// The message was changed or used after the import.
    Kept,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportItem {
    pub entry: ImportEntry,
    pub state: ImportItemState,
    pub message_id: Option<Uuid>,
    pub thread_id: Option<Uuid>,
    /// A committed occurrence stays imported after its message is deleted.
    /// Retrying never recreates it.
    pub deleted: bool,
    /// An earlier import of this inbox created the message; this job only
    /// refers to it, so its rollback never touches the message.
    pub already_present: bool,
    pub rollback: Option<ImportRollbackOutcome>,
    /// Stable, bounded error code; no MIME, credentials or provider diagnostics.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct ImportCounts {
    pub total: u32,
    pub pending: u32,
    /// Occurrences now in the inbox, including `already_present` ones.
    pub imported: u32,
    pub already_present: u32,
    pub failed: u32,
    pub total_bytes: u64,
    pub imported_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportJob {
    pub id: Uuid,
    pub target_link_id: Uuid,
    pub state: ImportState,
    #[schema(min_items = 1, max_items = 1000)]
    pub entries: Vec<ImportItem>,
    pub counts: ImportCounts,
    pub fallback_received_at: DateTime<Utc>,
    pub source: Option<ImportSource>,
    /// Set once a rollback has decided every message this job created.
    pub rolled_back_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// One message a rollback leaves in the inbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ImportKeptMessage {
    pub key: String,
    pub filename: String,
    pub message_id: Uuid,
    pub thread_id: Uuid,
}

/// The preview before a rollback and its report afterwards share one shape:
/// `removable` falls to zero as `removed` grows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ImportRollbackReport {
    pub job_id: Uuid,
    pub target_link_id: Uuid,
    pub rolled_back_at: Option<DateTime<Utc>>,
    /// Untouched messages of this job that a rollback would remove now.
    pub removable: u32,
    pub removed: u32,
    /// Messages of this job their owner had already deleted.
    pub already_deleted: u32,
    /// Messages an earlier import created; a rollback never touches them.
    pub already_present: u32,
    #[schema(max_items = 1000)]
    pub kept: Vec<ImportKeptMessage>,
}

/// The authoritative outcome of one occurrence in a frozen archive.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportItemReceipt {
    pub job_id: Uuid,
    pub target_link_id: Uuid,
    pub job_state: ImportState,
    pub item: ImportItem,
    pub updated_at: DateTime<Utc>,
}

/// The response projection selected by a caller uploading an occurrence.
#[derive(Debug, Clone, Copy)]
pub enum ImportReceiptKind {
    Job,
    Item,
}

/// The default upload response remains the full job; compact receipts are opt-in.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ImportUploadReceipt {
    Job(ImportJob),
    Item(ImportItemReceipt),
}

/// Facts read together for upload preparation, including the MIME date fallback.
pub struct ImportItemSnapshot {
    pub receipt: ImportItemReceipt,
    pub fallback_received_at: DateTime<Utc>,
}

/// Position in the owner's immutable creation order, never an access grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportCursor {
    #[serde(deserialize_with = "received_date")]
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

/// A bounded scan can return no accessible jobs and still have a continuation.
pub type ImportPage = Paginated<ImportJob, ImportCursor>;

/// Parse a frozen import date, with PostgreSQL's microsecond precision.
pub fn parse_received_date(value: &str) -> Result<DateTime<Utc>, &'static str> {
    // Validate before Chrono parses and discards extra fractional digits.
    if let Some((_, fraction)) = value.split_once('.') {
        let fraction = fraction
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap_or_default();
        if fraction.trim_end_matches('0').len() > 6 {
            return Err("received dates must use at most microsecond precision");
        }
    }
    let date: DateTime<Utc> = value.parse().map_err(|_| "invalid received date")?;
    if date.timestamp_subsec_nanos() % 1000 != 0 {
        return Err("received dates must use at most microsecond precision");
    }
    Ok(date)
}
fn received_date<'de, D: Deserializer<'de>>(deserializer: D) -> Result<DateTime<Utc>, D::Error> {
    parse_received_date(&String::deserialize(deserializer)?).map_err(D::Error::custom)
}
fn optional_received_date<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<DateTime<Utc>>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|value| parse_received_date(&value).map_err(D::Error::custom))
        .transpose()
}
