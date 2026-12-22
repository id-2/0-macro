//! Owner-only historical mail capture. This service has no live-mail, calendar,
//! CRM, notification, agent or search ports: archive uploads cannot invoke them.
pub mod models;

use chrono::{DateTime, Utc};
use email_types::service::message::Message;
use models::*;
use rox_user_id::user_id::RoxUserIdStr;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, future::Future, sync::Arc, time::Duration};
use uuid::Uuid;

pub const MAX_IMPORT_ENTRIES: usize = 1000;
pub const MAX_IMPORT_MESSAGE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_IMPORT_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_IMPORT_MANIFEST_BYTES: usize = 2 * 1024 * 1024;
pub const IMPORT_LIST_LIMIT: i64 = 20;
pub const MAX_IMPORT_SOURCE_FOLDERS: usize = 256;
const MAX_CONCURRENT_IMPORT_UPLOADS: usize = 2;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("invalid import: {0}")]
    Invalid(&'static str),
    #[error("import not found")]
    NotFound,
    #[error("only the owner of a Rox archive inbox can import mail")]
    Forbidden,
    #[error("import conflict: {0}")]
    Conflict(&'static str),
    #[error("import is paused")]
    Paused,
    #[error("import is cancelled")]
    Cancelled,
    #[error("import exceeds its size limit")]
    TooLarge,
    #[error("message bytes do not match the frozen manifest")]
    Integrity,
    #[error("import storage is unavailable")]
    Infrastructure,
    #[error("import is busy; retry later")]
    Busy,
}
impl ImportError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_mime",
            Self::Integrity => "integrity_mismatch",
            Self::TooLarge => "size_limit",
            Self::Busy => "busy",
            _ => "storage_unavailable",
        }
    }
}

/// The importer accepts only the direct owner's non-removing Rox archive.
/// Storage calls this policy again with facts read under the target lock.
pub fn authorize_target(
    owner: &str,
    actor: &str,
    is_rox: bool,
    is_removing: bool,
) -> Result<(), ImportError> {
    if owner != actor || !is_rox || is_removing {
        return Err(ImportError::Forbidden);
    }
    Ok(())
}

/// Enforce limits before any repository or object-store work.
pub fn validate_manifest(manifest: &CreateImport) -> Result<(), ImportError> {
    if manifest.id.get_version_num() != 7 || manifest.target_link_id.is_nil() {
        return Err(ImportError::Invalid(
            "job ID must be UUIDv7 and inbox ID must be non-nil",
        ));
    }
    if manifest.entries.is_empty() || manifest.entries.len() > MAX_IMPORT_ENTRIES {
        return Err(ImportError::Invalid("select between 1 and 1000 messages"));
    }
    if manifest.fallback_received_at.timestamp_subsec_nanos() % 1000 != 0
        || manifest
            .entries
            .iter()
            .filter_map(|entry| entry.received_at)
            .any(|date| date.timestamp_subsec_nanos() % 1000 != 0)
    {
        return Err(ImportError::Invalid(
            "received dates must use at most microsecond precision",
        ));
    }
    if let Some(source) = &manifest.source {
        validate_source(source)?;
    }
    let mut keys = HashSet::new();
    let mut size = 0_u64;
    for entry in &manifest.entries {
        if !valid_key(&entry.key) || !keys.insert(&entry.key) {
            return Err(ImportError::Invalid(
                "occurrence keys must be unique and URL-safe",
            ));
        }
        if entry.filename.is_empty()
            || entry.filename.len() > 255
            || entry.filename.chars().any(char::is_control)
        {
            return Err(ImportError::Invalid("invalid filename"));
        }
        if entry.sha256.len() != 64
            || !entry
                .sha256
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(ImportError::Invalid("sha256 must be lowercase hexadecimal"));
        }
        let entry_size = usize::try_from(entry.size).map_err(|_| ImportError::TooLarge)?;
        if entry_size == 0 {
            return Err(ImportError::Invalid("messages must not be empty"));
        }
        if entry_size > MAX_IMPORT_MESSAGE_BYTES {
            return Err(ImportError::TooLarge);
        }
        size = size.checked_add(entry.size).ok_or(ImportError::TooLarge)?;
        if size > MAX_IMPORT_TOTAL_BYTES {
            return Err(ImportError::TooLarge);
        }
        if entry.folders.len() > 32 || entry.folders.iter().any(|folder| !valid_folder(folder)) {
            return Err(ImportError::Invalid("invalid source folder path"));
        }
    }
    if serde_json::to_vec(manifest)
        .map_err(|_| ImportError::Infrastructure)?
        .len()
        > MAX_IMPORT_MANIFEST_BYTES
    {
        return Err(ImportError::TooLarge);
    }
    Ok(())
}

/// Occurrence, source and folder references share one URL-safe alphabet.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        && !matches!(key, "." | "..")
}

fn validate_source(source: &ImportSource) -> Result<(), ImportError> {
    if !valid_key(&source.key) {
        return Err(ImportError::Invalid("source key must be URL-safe"));
    }
    if source.folders.len() > MAX_IMPORT_SOURCE_FOLDERS {
        return Err(ImportError::Invalid("too many source folders"));
    }
    let mut folders = HashSet::new();
    for folder in &source.folders {
        if !valid_key(&folder.folder)
            || !folders.insert(&folder.folder)
            || folder.uidvalidity == 0
            || folder.after_uid > folder.last_uid
        {
            return Err(ImportError::Invalid(
                "source folders must be unique and carry a UIDVALIDITY",
            ));
        }
    }
    Ok(())
}

/// Join the ranges of completed jobs per folder and UIDVALIDITY into the
/// highest UID reached from zero without a gap. A rolled-back or unfinished
/// earlier range therefore holds the cursor back for every later range.
pub fn source_positions(mut ranges: Vec<ImportSourceFolder>) -> Vec<ImportSourceFolder> {
    ranges.sort_unstable_by(|a, b| {
        (&a.folder, a.uidvalidity, a.after_uid).cmp(&(&b.folder, b.uidvalidity, b.after_uid))
    });
    let mut positions: Vec<ImportSourceFolder> = Vec::new();
    for range in ranges {
        match positions.last_mut() {
            Some(last) if last.folder == range.folder && last.uidvalidity == range.uidvalidity => {
                if range.after_uid <= last.last_uid {
                    last.last_uid = last.last_uid.max(range.last_uid);
                }
            }
            _ if range.after_uid == 0 => positions.push(ImportSourceFolder {
                after_uid: 0,
                ..range
            }),
            _ => {}
        }
    }
    positions
}

/// Where one manifest folder lands in the target mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportDestination<'a> {
    /// A system label of the mailbox, by provider label ID.
    System(&'static str),
    /// All Mail only, without a label.
    Archive,
    /// A user label named by the whole `/`-separated source path.
    User(&'a str),
}

/// Source adapters name system roles `Inbox` (any ASCII case), `Sent`,
/// `Drafts` and `Archive`; every other path is a user label of that name.
/// `None` marks a path kept as provenance only: one that would collide with
/// another system label ID or exceed the 255-character label name. Manifests
/// are not rejected for it, so a job frozen earlier can still be resumed.
pub fn import_destination(folder: &str) -> Option<ImportDestination<'_>> {
    use email_types::service::label::system_labels;
    if folder.chars().count() > 255 {
        return None;
    }
    Some(match folder {
        _ if folder.eq_ignore_ascii_case(system_labels::INBOX) => {
            ImportDestination::System(system_labels::INBOX)
        }
        "Sent" | system_labels::SENT => ImportDestination::System(system_labels::SENT),
        "Drafts" | system_labels::DRAFT => ImportDestination::System(system_labels::DRAFT),
        "Archive" => ImportDestination::Archive,
        _ if system_labels::is_system(folder) => return None,
        _ => ImportDestination::User(folder),
    })
}

/// The provider label IDs an occurrence gets when committed: sorted, unique,
/// with the system label or `User` kind each one is created as.
pub fn import_labels(folders: &[String]) -> Vec<(&str, &'static str)> {
    let mut labels: Vec<(&str, &'static str)> = folders
        .iter()
        .filter_map(|folder| match import_destination(folder)? {
            ImportDestination::System(id) => Some((id, "System")),
            ImportDestination::User(name) => Some((name, "User")),
            ImportDestination::Archive => None,
        })
        .collect();
    labels.sort_unstable();
    labels.dedup();
    labels
}

/// Rollback acts only on a finished job; a repeat is a no-op.
/// Returns whether the job was already rolled back.
pub fn rollback_state(state: ImportState) -> Result<bool, ImportError> {
    match state {
        ImportState::Completed | ImportState::Cancelled => Ok(false),
        ImportState::RolledBack => Ok(true),
        _ => Err(ImportError::Conflict(
            "cancel or finish the import before rolling it back",
        )),
    }
}

/// What a rollback sees of one message this job created, read under lock.
#[derive(Debug, Clone, Default)]
pub struct RollbackFacts {
    pub exists: bool,
    /// Provider label IDs currently on the message.
    pub labels: Vec<String>,
    pub is_starred: bool,
    /// The message is still the only message of the thread it was imported into.
    pub alone_in_thread: bool,
    /// A message not created by this job replies to it.
    pub replied_to: bool,
    /// The owner filed its thread into a project.
    pub thread_filed: bool,
}

/// Remove an imported message only when its owner left it as imported: same
/// labels (read state aside), same star, an unfiled thread and no reply or
/// other thread message.
pub fn rollback_outcome(entry: &ImportEntry, facts: &RollbackFacts) -> ImportRollbackOutcome {
    use email_types::service::label::system_labels;
    if !facts.exists {
        return ImportRollbackOutcome::AlreadyDeleted;
    }
    let mut labels: Vec<&str> = facts
        .labels
        .iter()
        .map(String::as_str)
        .filter(|label| *label != system_labels::UNREAD)
        .collect();
    labels.sort_unstable();
    labels.dedup();
    let imported: Vec<&str> = import_labels(&entry.folders)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    if labels != imported
        || facts.is_starred != entry.is_starred
        || !facts.alone_in_thread
        || facts.replied_to
        || facts.thread_filed
    {
        ImportRollbackOutcome::KeptChanged
    } else {
        ImportRollbackOutcome::Removed
    }
}

/// Summarize per-occurrence rollback outcomes.
pub fn rollback_report<'a>(
    job_id: Uuid,
    state: ImportState,
    preview: bool,
    outcomes: impl IntoIterator<Item = (&'a str, Option<Uuid>, ImportRollbackOutcome)>,
) -> ImportRollbackReport {
    let mut report = ImportRollbackReport {
        job_id,
        state,
        preview,
        removed: 0,
        duplicates: 0,
        already_deleted: 0,
        kept: Vec::new(),
    };
    for (key, message_id, outcome) in outcomes {
        match outcome {
            ImportRollbackOutcome::Removed => report.removed += 1,
            ImportRollbackOutcome::KeptDuplicate => report.duplicates += 1,
            ImportRollbackOutcome::AlreadyDeleted => report.already_deleted += 1,
            ImportRollbackOutcome::KeptChanged => {
                if let Some(message_id) = message_id {
                    report.kept.push(ImportRollbackKept {
                        key: key.into(),
                        message_id,
                    });
                }
            }
        }
    }
    report
}

fn valid_folder(folder: &str) -> bool {
    !folder.is_empty()
        && folder.len() <= 1024
        && !folder.chars().any(char::is_control)
        && folder
            .split('/')
            .all(|part| !part.is_empty() && part.len() <= 200 && !matches!(part, "." | ".."))
}

/// Repository adapters apply this same policy while holding the job's lock.
pub fn transition(state: ImportState, action: ImportAction) -> Result<ImportState, ImportError> {
    use ImportAction as A;
    use ImportState as S;
    match (state, action) {
        (S::Planned | S::Running, A::Start) | (S::Paused | S::Running, A::Resume) => Ok(S::Running),
        (S::Running | S::Paused, A::Pause) => Ok(S::Paused),
        (S::Planned | S::Running | S::Paused | S::Cancelled, A::Cancel) => Ok(S::Cancelled),
        (S::Cancelled, _) => Err(ImportError::Cancelled),
        _ => Err(ImportError::Conflict(
            "job action is not valid in its current state",
        )),
    }
}

pub fn require_running(state: ImportState) -> Result<(), ImportError> {
    match state {
        ImportState::Running => Ok(()),
        ImportState::Paused => Err(ImportError::Paused),
        ImportState::Cancelled => Err(ImportError::Cancelled),
        _ => Err(ImportError::Conflict(
            "start the import before uploading messages",
        )),
    }
}

#[derive(Debug, Clone)]
pub struct ImportBlob {
    pub key: String,
    pub sha256: String,
    pub size: i64,
    /// None is the byte-exact original MIME; Some is a decoded MIME part.
    pub attachment_provider_id: Option<String>,
}
pub struct ImportObject {
    pub reference: ImportBlob,
    pub bytes: Vec<u8>,
}
pub struct ParsedImport {
    pub message: Message,
    pub attachments: Vec<(String, Vec<u8>)>,
}

/// Storage repeats ownership and running-state checks under link/job locks at
/// staging and commit. An imported ledger entry always wins over an upsert,
/// including after its message is deleted or the job is paused/cancelled.
pub trait ImportRepository: Send + Sync + 'static {
    fn create(
        &self,
        actor: &RoxUserIdStr<'static>,
        manifest: &CreateImport,
    ) -> impl Future<Output = Result<ImportJob, ImportError>> + Send;
    fn list(
        &self,
        actor: &RoxUserIdStr<'static>,
        cursor: Option<&ImportCursor>,
    ) -> impl Future<Output = Result<ImportPage, ImportError>> + Send;
    fn get(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
    ) -> impl Future<Output = Result<ImportJob, ImportError>> + Send;
    fn get_item(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
    ) -> impl Future<Output = Result<ImportItemSnapshot, ImportError>> + Send;
    fn control(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        action: ImportAction,
    ) -> impl Future<Output = Result<ImportJob, ImportError>> + Send;
    fn stage(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        blobs: &[ImportBlob],
        receipt: ImportReceiptKind,
    ) -> impl Future<Output = Result<Option<ImportUploadReceipt>, ImportError>> + Send;
    fn commit(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        message: Message,
        blobs: &[ImportBlob],
        receipt: ImportReceiptKind,
    ) -> impl Future<Output = Result<ImportUploadReceipt, ImportError>> + Send;
    fn failed(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        code: &'static str,
        state: ImportItemState,
    ) -> impl Future<Output = Result<(), ImportError>> + Send;
    /// Positions of the owner's completed jobs for one source and mailbox.
    fn source_cursor(
        &self,
        actor: &RoxUserIdStr<'static>,
        target_link_id: Uuid,
        source_key: &str,
    ) -> impl Future<Output = Result<ImportSourceCursor, ImportError>> + Send;
    /// Classify, and unless `preview`, remove under the link and job locks
    /// the unchanged messages this job created. Idempotent.
    fn rollback(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        preview: bool,
    ) -> impl Future<Output = Result<ImportRollbackReport, ImportError>> + Send;
}

pub trait ImportParser: Send + Sync + 'static {
    fn parse(
        &self,
        target: Uuid,
        job_id: Uuid,
        entry: &ImportEntry,
        fallback: DateTime<Utc>,
        bytes: &[u8],
    ) -> Result<ParsedImport, ImportError>;
}
pub trait ImportStorage: Send + Sync + 'static {
    fn put(&self, object: &ImportObject) -> impl Future<Output = Result<(), ImportError>> + Send;
}

pub struct MailImportService<R, P, S> {
    repository: R,
    parser: Arc<P>,
    storage: S,
    uploads: Arc<tokio::sync::Semaphore>,
}
impl<R: ImportRepository, P: ImportParser, S: ImportStorage> MailImportService<R, P, S> {
    pub fn new(repository: R, parser: P, storage: S) -> Self {
        Self {
            repository,
            parser: Arc::new(parser),
            storage,
            uploads: Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_IMPORT_UPLOADS)),
        }
    }

    pub async fn create(
        &self,
        actor: &RoxUserIdStr<'static>,
        manifest: &CreateImport,
    ) -> Result<ImportJob, ImportError> {
        validate_manifest(manifest)?;
        self.repository.create(actor, manifest).await
    }
    pub async fn list(
        &self,
        actor: &RoxUserIdStr<'static>,
        cursor: Option<&ImportCursor>,
    ) -> Result<ImportPage, ImportError> {
        self.repository.list(actor, cursor).await
    }
    pub async fn get(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
    ) -> Result<ImportJob, ImportError> {
        self.repository.get(actor, id).await
    }
    pub async fn get_item(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
    ) -> Result<ImportItemReceipt, ImportError> {
        Ok(self.repository.get_item(actor, id, key).await?.receipt)
    }

    pub async fn control(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        action: ImportAction,
    ) -> Result<ImportJob, ImportError> {
        self.repository.control(actor, id, action).await
    }
    pub async fn source_cursor(
        &self,
        actor: &RoxUserIdStr<'static>,
        target_link_id: Uuid,
        source_key: &str,
    ) -> Result<ImportSourceCursor, ImportError> {
        if !valid_key(source_key) {
            return Err(ImportError::Invalid("source key must be URL-safe"));
        }
        self.repository
            .source_cursor(actor, target_link_id, source_key)
            .await
    }
    pub async fn rollback(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        preview: bool,
    ) -> Result<ImportRollbackReport, ImportError> {
        self.repository.rollback(actor, id, preview).await
    }
    pub async fn upload(
        &self,
        actor: &RoxUserIdStr<'static>,
        id: Uuid,
        key: &str,
        bytes: Vec<u8>,
        receipt: ImportReceiptKind,
    ) -> Result<ImportUploadReceipt, ImportError> {
        let (existing, fallback_received_at) = match receipt {
            ImportReceiptKind::Job => {
                let job = self.repository.get(actor, id).await?;
                let fallback = job.fallback_received_at;
                (ImportUploadReceipt::Job(job), fallback)
            }
            ImportReceiptKind::Item => {
                let snapshot = self.repository.get_item(actor, id, key).await?;
                (
                    ImportUploadReceipt::Item(snapshot.receipt),
                    snapshot.fallback_received_at,
                )
            }
        };
        let (target, job_state, item) = match &existing {
            ImportUploadReceipt::Job(job) => {
                let item = job
                    .entries
                    .iter()
                    .find(|item| item.entry.key == key)
                    .ok_or(ImportError::NotFound)?;
                (job.target_link_id, job.state, item)
            }
            ImportUploadReceipt::Item(receipt) => {
                (receipt.target_link_id, receipt.job_state, &receipt.item)
            }
        };
        if matches!(
            item.state,
            ImportItemState::Imported | ImportItemState::Failed
        ) {
            let entry = item.entry.clone();
            let permit = self
                .uploads
                .clone()
                .try_acquire_owned()
                .map_err(|_| ImportError::Busy)?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                verify_bytes(&entry, &bytes)
            })
            .await
            .map_err(|_| ImportError::Infrastructure)??;
            // A lost HTTP response or a later user edit must never run the writer again.
            return Ok(existing);
        }

        require_running(job_state)?;
        let entry = item.entry.clone();
        drop(existing);
        let result = self
            .upload_pending(
                actor,
                UploadOccurrence {
                    job_id: id,
                    target_link_id: target,
                    fallback_received_at,
                    entry,
                },
                bytes,
                receipt,
            )
            .await;
        if let Err(error) = &result {
            if matches!(
                error,
                ImportError::Invalid(_)
                    | ImportError::TooLarge
                    | ImportError::Integrity
                    | ImportError::Infrastructure
                    | ImportError::Busy
            ) {
                let state = if matches!(error, ImportError::Invalid(_)) {
                    ImportItemState::Failed
                } else {
                    ImportItemState::Pending
                };
                self.repository
                    .failed(actor, id, key, error.code(), state)
                    .await?;
            }
        }
        result
    }
    async fn upload_pending(
        &self,
        actor: &RoxUserIdStr<'static>,
        occurrence: UploadOccurrence,
        bytes: Vec<u8>,
        receipt: ImportReceiptKind,
    ) -> Result<ImportUploadReceipt, ImportError> {
        // Own the bytes and permit on the blocking worker. Cancelling the HTTP
        // future cannot free a slot while its MIME parsing is still running.
        let permit = self
            .uploads
            .clone()
            .try_acquire_owned()
            .map_err(|_| ImportError::Busy)?;
        let parser = self.parser.clone();
        let UploadOccurrence {
            job_id: id,
            target_link_id: target,
            fallback_received_at: fallback,
            entry,
        } = occurrence;
        let (message, objects, entry, _permit) = tokio::task::spawn_blocking(move || {
            verify_bytes(&entry, &bytes)?;
            let parsed = parser.parse(target, id, &entry, fallback, &bytes)?;
            // Fresh attempt identity keeps an earlier attempt's delayed
            // garbage collector away from this upload's objects.
            let attempt = rox_uuid::generate_uuid_v7();
            let mut objects = vec![object(id, &entry.key, attempt, None, bytes)?];
            for (part, bytes) in parsed.attachments {
                objects.push(object(id, &entry.key, attempt, Some(part), bytes)?);
            }
            Ok::<_, ImportError>((parsed.message, objects, entry, permit))
        })
        .await
        .map_err(|_| ImportError::Infrastructure)??;
        let references: Vec<_> = objects
            .iter()
            .map(|object| object.reference.clone())
            .collect();
        if let Some(existing) = self
            .repository
            .stage(actor, id, &entry.key, &references, receipt)
            .await?
        {
            return Ok(existing);
        }
        // Cleanup is deferred for an hour; no request may still be uploading
        // when its uncommitted objects become eligible for that queue.
        tokio::time::timeout(Duration::from_secs(120), async {
            for object in &objects {
                self.storage.put(object).await?;
            }
            Ok::<_, ImportError>(())
        })
        .await
        .map_err(|_| ImportError::Infrastructure)??;
        self.repository
            .commit(actor, id, &entry.key, message, &references, receipt)
            .await
    }
}

struct UploadOccurrence {
    job_id: Uuid,
    target_link_id: Uuid,
    fallback_received_at: DateTime<Utc>,
    entry: ImportEntry,
}

fn verify_bytes(entry: &ImportEntry, bytes: &[u8]) -> Result<(), ImportError> {
    if bytes.len() > MAX_IMPORT_MESSAGE_BYTES {
        return Err(ImportError::TooLarge);
    }
    if usize::try_from(entry.size).map_err(|_| ImportError::TooLarge)? != bytes.len()
        || format!("{:x}", Sha256::digest(bytes)) != entry.sha256
    {
        return Err(ImportError::Integrity);
    }
    Ok(())
}

fn object(
    job: Uuid,
    key: &str,
    attempt: Uuid,
    part: Option<String>,
    bytes: Vec<u8>,
) -> Result<ImportObject, ImportError> {
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let kind = if part.is_some() {
        "attachment"
    } else {
        "source"
    };
    Ok(ImportObject {
        reference: ImportBlob {
            key: format!("mail-import/{job}/{key}/{attempt}/{kind}/{sha256}"),
            sha256,
            size: i64::try_from(bytes.len()).map_err(|_| ImportError::TooLarge)?,
            attachment_provider_id: part,
        },
        bytes,
    })
}
