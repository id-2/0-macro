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
    /// Omitted by one-off archives. A source-keyed job records the folder
    /// cursors its snapshot covers, and an occurrence key already imported
    /// by an earlier job of the same source never creates a second message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

/// The source account an archive was read from and how far it was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportSource {
    /// Opaque, stable account identity chosen by the source adapter.
    pub key: String,
    /// One cursor per read source folder; Gmail reads only All Mail.
    #[schema(max_items = 256)]
    pub folders: Vec<ImportSourceFolder>,
}

/// IMAP folder range: every UID after `after_uid` up to `last_uid` under
/// `uidvalidity` was in the snapshot. A different UIDVALIDITY invalidates it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportSourceFolder {
    /// Opaque folder reference chosen by the source adapter.
    pub folder: String,
    #[schema(minimum = 1)]
    pub uidvalidity: u32,
    /// Zero when the folder was empty.
    pub last_uid: u32,
    /// The catch-up start: earlier jobs read UIDs up to here. Zero for a
    /// full read, and always zero in a cursor.
    #[serde(default)]
    pub after_uid: u32,
}

/// The positions completed, not rolled back, jobs of one source cover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ImportSourceCursor {
    pub source_key: String,
    pub target_link_id: Uuid,
    /// The highest UID per folder and UIDVALIDITY up to which completed jobs
    /// cover every UID without a gap. A catch-up reads
    /// only later UIDs of a folder whose UIDVALIDITY still matches; any other
    /// folder is read in full and deduplicated by occurrence key.
    pub folders: Vec<ImportSourceFolder>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportState {
    Planned,
    Running,
    Paused,
    Completed,
    Cancelled,
    /// Terminal: the messages this job created and nobody changed are gone.
    RolledBack,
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

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportItem {
    pub entry: ImportEntry,
    pub state: ImportItemState,
    pub message_id: Option<Uuid>,
    pub thread_id: Option<Uuid>,
    /// A committed occurrence stays imported after its message is deleted.
    /// Retrying never recreates it.
    pub deleted: bool,
    /// An earlier job of the same source already imported this occurrence;
    /// the IDs name that message and this job created nothing.
    #[serde(default)]
    pub duplicate: bool,
    /// What rolling the job back did with this imported occurrence.
    #[serde(default)]
    pub rollback: Option<ImportRollbackOutcome>,
    /// Stable, bounded error code; no MIME, credentials or provider diagnostics.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportRollbackOutcome {
    /// The unchanged message this job created was removed.
    Removed,
    /// The owner moved, labelled, starred or replied to it; it was kept.
    KeptChanged,
    /// Another job created the message; it was kept.
    KeptDuplicate,
    /// The owner had already deleted the message.
    AlreadyDeleted,
}

/// One imported message a rollback keeps because its owner changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ImportRollbackKept {
    pub key: String,
    pub message_id: Uuid,
}

/// The rollback of one job. A preview counts what a rollback would do now;
/// after the rollback the same report is read from the durable outcomes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ImportRollbackReport {
    pub job_id: Uuid,
    pub state: ImportState,
    /// True when nothing was removed yet.
    pub preview: bool,
    pub removed: u32,
    pub duplicates: u32,
    pub already_deleted: u32,
    /// Messages changed since import, which a rollback never removes.
    pub kept: Vec<ImportRollbackKept>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct ImportCounts {
    pub total: u32,
    pub pending: u32,
    pub imported: u32,
    pub failed: u32,
    /// Imported occurrences an earlier job of the same source had created.
    #[serde(default)]
    pub duplicates: u32,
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
    /// The frozen source cursor, when the archive came from a keyed source.
    #[serde(default)]
    pub source: Option<ImportSource>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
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
