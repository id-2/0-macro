//! Progress and storage contract for an onboarding chat-export job.

use agent_session_core::archive::ArchiveSessionInput;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// Public processing phase of a chat-export job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatExportStatus {
    /// Accepted by the server and waiting for a worker.
    Queued,
    /// A worker is parsing and importing the export.
    Processing,
    /// Every conversation has been imported or recognized as a duplicate.
    Complete,
    /// The job will not make further progress.
    Failed,
}

/// Safe status for a chat-export job; never holds upload bytes or chat text.
#[derive(Clone, Copy)]
pub struct ChatExportJob {
    /// Identifies this particular upload.
    pub job_id: Uuid,
    /// Latest phase of the job.
    pub status: ChatExportStatus,
    /// Number of conversations committed or recognized as duplicates.
    pub processed: i32,
    /// Number of conversations in the export, once validation finishes.
    pub total: Option<i32>,
    /// Number of newly imported conversations.
    pub imported: i32,
    /// Number of conversations already present.
    pub duplicates: i32,
    /// Terminal failure, if any.
    pub error: Option<ChatExportError>,
}

impl ChatExportJob {
    /// Start with a queued job and no known counts.
    pub fn queued(job_id: Uuid) -> Self {
        Self {
            job_id,
            status: ChatExportStatus::Queued,
            processed: 0,
            total: None,
            imported: 0,
            duplicates: 0,
            error: None,
        }
    }
}

/// Safe, content-free failures observable by the upload client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatExportError {
    /// The request has invalid framing or parameters.
    InvalidRequest,
    /// Only an authenticated person at the Rox window may upload.
    HumanSessionRequired,
    /// The input does not start with a supported ZIP or JSON signature.
    UnsupportedFormat,
    /// The ZIP is corrupt, unsafe, or has no standard conversation entries.
    InvalidArchive,
    /// The conversation data is not a supported provider export.
    InvalidExport,
    /// An upload exceeds one of the bounded processing limits.
    TooLarge,
    /// The request exceeded a per-user limit.
    RateLimited,
    /// The format worker's bounded queue is full.
    QueueFull,
    /// An upload is already running for this onboarding run.
    InProgress,
    /// The job or run does not exist for this user.
    NotFound,
    /// The run was not active, has rolled back, or does not allow cloud uploads.
    InactiveRun,
    /// The upload body or accepted job exceeded its time limit.
    Expired,
    /// Processing storage or the rate limiter is unavailable.
    Unavailable,
}

/// Persist the latest job per run and delegate writes to the canonical archive importer.
pub trait ChatExportRepo: Clone + Send + Sync + 'static {
    /// Check that an incoming upload targets an active cloud run owned by the caller.
    fn check_upload(
        &self,
        owner: &str,
        run_id: Uuid,
    ) -> impl Future<Output = Result<(), ChatExportError>> + Send;

    /// Serialize with run writes and reserve the next job for an owned active cloud run.
    fn begin(
        &self,
        owner: &str,
        run_id: Uuid,
        job_id: Uuid,
    ) -> impl Future<Output = Result<(), ChatExportError>> + Send;

    /// Read a particular job only when its run belongs to the caller.
    fn get(
        &self,
        owner: &str,
        job_id: Uuid,
    ) -> impl Future<Output = Result<ChatExportJob, ChatExportError>> + Send;

    /// Read the newest job of an owned run, or no job if it has not uploaded any file.
    fn latest(
        &self,
        owner: &str,
        run_id: Uuid,
    ) -> impl Future<Output = Result<Option<ChatExportJob>, ChatExportError>> + Send;

    /// Update progress while the same job still holds an unexpired reservation.
    fn update(
        &self,
        job: ChatExportJob,
    ) -> impl Future<Output = Result<(), ChatExportError>> + Send;

    /// Import a bounded batch. The archive importer authenticates run ownership and
    /// verifies that the run still admits writes in its own transaction.
    fn import(
        &self,
        owner: &str,
        run_id: Uuid,
        sessions: Vec<ArchiveSessionInput>,
    ) -> impl Future<Output = Result<ImportCounts, ChatExportError>> + Send;
}

/// Results from importing a bounded batch.
pub struct ImportCounts {
    /// Number of new conversations added.
    pub imported: i32,
    /// Number of duplicates recognized.
    pub duplicates: i32,
}
