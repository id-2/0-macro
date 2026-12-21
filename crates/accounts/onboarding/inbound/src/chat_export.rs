//! Browser-only chat-export upload and background progress routes.

use crate::chat_export_parse::{
    Format, Limits, MAX_RAW_BYTES, check_format, parse_export, session_text_bytes,
};
use agent_session_core::archive::{
    ArchiveSessionInput, MAX_ARCHIVE_MESSAGES, MAX_ARCHIVE_SESSIONS, MAX_ARCHIVE_TEXT_BYTES,
};
use axum::{
    Json, Router,
    body::{Bytes, to_bytes},
    extract::{
        FromRef, Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use onboarding_core::chat_export::{ChatExportError as ExportError, ChatExportJob, ChatExportRepo};
use rate_limit_core::{RateLimitConfig, RateLimitKey, RateLimitService};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use serde::{Deserialize, Serialize};
use std::{error::Error, sync::Arc, time::Duration};
use tokio::{sync::Semaphore, time::timeout};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub use onboarding_core::chat_export::ChatExportStatus;

const MAX_ADMITTED: usize = 4;
const MAX_WORKERS: usize = 1;
const BODY_TIMEOUT: Duration = Duration::from_secs(90);

/// A typed error without filenames, chat text, provider data, or server internals.
#[derive(Serialize, ToSchema)]
pub struct ChatExportErrorBody {
    /// Stable machine-readable failure code.
    pub code: &'static str,
    /// Content-free user-facing description.
    pub message: &'static str,
}

impl From<ExportError> for ChatExportErrorBody {
    fn from(error: ExportError) -> Self {
        let (code, message) = match error {
            ExportError::InvalidRequest => (
                "invalid_request",
                "Supply an onboarding run and a valid upload.",
            ),
            ExportError::HumanSessionRequired => (
                "human_session_required",
                "Open the Rox onboarding window to upload an export.",
            ),
            ExportError::UnsupportedFormat => (
                "unsupported_format",
                "Upload a standard ChatGPT or Claude JSON or ZIP export.",
            ),
            ExportError::InvalidArchive => (
                "invalid_archive",
                "The ZIP is invalid or has no supported conversation files.",
            ),
            ExportError::InvalidExport => (
                "invalid_export",
                "The JSON is not a supported ChatGPT or Claude export.",
            ),
            ExportError::TooLarge => (
                "too_large",
                "The export exceeds a file, conversation, or expanded size limit.",
            ),
            ExportError::RateLimited => (
                "rate_limited",
                "Too many chat-export requests. Try again later.",
            ),
            ExportError::QueueFull => ("queue_full", "The export queue is full. Try again later."),
            ExportError::InProgress => (
                "export_in_progress",
                "An export is already running for this onboarding run.",
            ),
            ExportError::NotFound => (
                "not_found",
                "No matching export or onboarding run was found.",
            ),
            ExportError::InactiveRun => (
                "inactive_run",
                "An active cloud onboarding run is required.",
            ),
            ExportError::Expired => (
                "expired",
                "The upload timed out or its processing was interrupted. Upload it again to retry.",
            ),
            ExportError::Unavailable => (
                "unavailable",
                "Chat export processing is temporarily unavailable.",
            ),
        };
        Self { code, message }
    }
}

/// Public progress for an export upload.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChatExportProgress {
    /// Opaque job identifier.
    pub job_id: Uuid,
    /// Latest observed processing phase.
    pub status: ChatExportStatus,
    /// Number of conversations imported or matched as duplicates.
    pub processed: i32,
    /// Number of conversations found in the export, once validation finishes.
    pub total: Option<i32>,
    /// Number of conversations newly imported through this run.
    pub imported: i32,
    /// Number of already-imported conversations skipped.
    pub duplicates: i32,
    /// Terminal failure when processing did not complete.
    pub error: Option<ChatExportErrorBody>,
}

impl From<ChatExportJob> for ChatExportProgress {
    fn from(job: ChatExportJob) -> Self {
        Self {
            job_id: job.job_id,
            status: job.status,
            processed: job.processed,
            total: job.total,
            imported: job.imported,
            duplicates: job.duplicates,
            error: job.error.map(ChatExportErrorBody::from),
        }
    }
}

/// Result of looking up the latest upload in an owned run.
#[derive(Serialize, ToSchema)]
pub struct LatestChatExport {
    /// The latest job, or null when this run has not accepted any upload.
    pub job: Option<ChatExportProgress>,
}

/// Identifies the onboarding run that owns the upload.
#[derive(Deserialize, IntoParams)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct ChatExportRunQuery {
    /// Active onboarding run for this upload.
    pub run_id: Uuid,
}

/// State shared by the upload handler and its bounded background queue.
pub struct ChatExportRouterState<Repo, Rate, Auth> {
    repo: Repo,
    rate: Rate,
    authorization: RoxAuthorizationState<Auth>,
    admitted: Arc<Semaphore>,
    workers: Arc<Semaphore>,
}

impl<Repo: Clone, Rate: Clone, Auth> Clone for ChatExportRouterState<Repo, Rate, Auth> {
    fn clone(&self) -> Self {
        Self {
            repo: self.repo.clone(),
            rate: self.rate.clone(),
            authorization: self.authorization.clone(),
            admitted: self.admitted.clone(),
            workers: self.workers.clone(),
        }
    }
}

impl<Repo, Rate, Auth> FromRef<ChatExportRouterState<Repo, Rate, Auth>>
    for RoxAuthorizationState<Auth>
{
    fn from_ref(state: &ChatExportRouterState<Repo, Rate, Auth>) -> Self {
        state.authorization.clone()
    }
}

/// Build the chat-export routes using the host's repository, rate limiter and authentication.
pub fn chat_export_router<Repo, Rate, Auth, S>(
    repo: Repo,
    rate: Rate,
    authorization: RoxAuthorizationState<Auth>,
) -> Router<S>
where
    Repo: ChatExportRepo,
    Rate: RateLimitService + Clone,
    Auth: RoxAuthorizationService,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/onboarding/agent/chat-export",
            get(get_latest_chat_export::<Repo, Rate, Auth>)
                .post(upload_chat_export::<Repo, Rate, Auth>),
        )
        .route(
            "/onboarding/agent/chat-export/{job_id}",
            get(get_chat_export::<Repo, Rate, Auth>),
        )
        .with_state(ChatExportRouterState {
            repo,
            rate,
            authorization,
            admitted: Arc::new(Semaphore::new(MAX_ADMITTED)),
            workers: Arc::new(Semaphore::new(MAX_WORKERS)),
        })
}

/// Admit a raw JSON or ZIP export for background processing.
#[utoipa::path(
    post,
    path = "/onboarding/agent/chat-export",
    params(ChatExportRunQuery),
    request_body(content = String, content_type = "application/octet-stream", description = "Raw standard ChatGPT or Claude JSON or ZIP export, up to 32 MiB"),
    responses(
        (status = 202, description = "Export queued", body = ChatExportProgress),
        (status = 400, description = "Invalid request or format", body = ChatExportErrorBody),
        (status = 403, description = "A human Rox session is required", body = ChatExportErrorBody),
        (status = 404, description = "Run not found for this owner", body = ChatExportErrorBody),
        (status = 409, description = "Run inactive or already importing", body = ChatExportErrorBody),
        (status = 413, description = "Upload exceeds bounds", body = ChatExportErrorBody),
        (status = 429, description = "Request rate or queue capacity exceeded", body = ChatExportErrorBody),
        (status = 503, description = "Upload service unavailable", body = ChatExportErrorBody),
    ),
    tag = "onboarding"
)]
pub async fn upload_chat_export<Repo, Rate, Auth>(
    State(state): State<ChatExportRouterState<Repo, Rate, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    query: Result<Query<ChatExportRunQuery>, QueryRejection>,
    request: Request,
) -> Response
where
    Repo: ChatExportRepo,
    Rate: RateLimitService,
    Auth: RoxAuthorizationService,
{
    if !user.authorization.is_human_session() {
        return error_response(ExportError::HumanSessionRequired);
    }
    let Ok(Query(ChatExportRunQuery { run_id })) = query else {
        return error_response(ExportError::InvalidRequest);
    };
    let owner = user.authorization.rox_user_id.as_ref();
    match admit_upload(state, owner, run_id, request).await {
        Ok(job) => job_response(StatusCode::ACCEPTED, ChatExportProgress::from(job)),
        Err(error) => error_response(error),
    }
}

async fn admit_upload<Repo: ChatExportRepo, Rate: RateLimitService, Auth>(
    state: ChatExportRouterState<Repo, Rate, Auth>,
    owner: &str,
    run_id: Uuid,
    request: Request,
) -> Result<ChatExportJob, ExportError> {
    limit(
        &state.rate,
        owner,
        "byo-chat-export-upload",
        6,
        Duration::from_secs(3600),
    )
    .await?;
    state.repo.check_upload(owner, run_id).await?;
    if request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|header| header.to_str().ok()?.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_RAW_BYTES as u64)
    {
        return Err(ExportError::TooLarge);
    }
    // Reserve capacity before reading bytes so slow uploads, queued work, and active
    // workers share the same memory bound. The per-run reservation happens after upload.
    let admission = state
        .admitted
        .try_acquire_owned()
        .map_err(|_| ExportError::QueueFull)?;
    let bytes = timeout(BODY_TIMEOUT, to_bytes(request.into_body(), MAX_RAW_BYTES))
        .await
        .map_err(|_| ExportError::Expired)?
        .map_err(|error| match error.source() {
            Some(source) if source.is::<http_body_util::LengthLimitError>() => {
                ExportError::TooLarge
            }
            _ => ExportError::InvalidRequest,
        })?;
    let format = check_format(&bytes)?;
    let job = ChatExportJob::queued(Uuid::now_v7());
    state.repo.begin(owner, run_id, job.job_id).await?;

    let owner = owner.to_owned();
    tokio::spawn(async move {
        let _admission = admission;
        // This semaphore is never closed; an owned permit remains tied to the worker.
        let Ok(_worker) = state.workers.acquire_owned().await else {
            return;
        };
        process_job(state.repo, owner, run_id, job, bytes, format).await;
    });
    Ok(job)
}

/// Read an export's progress, scoped to the authenticated owner.
#[utoipa::path(
    get,
    path = "/onboarding/agent/chat-export/{job_id}",
    params(("job_id" = Uuid, Path, description = "Queued export UUID")),
    responses(
        (status = 200, description = "Current progress", body = ChatExportProgress),
        (status = 404, description = "Export not found for this owner", body = ChatExportErrorBody),
        (status = 429, description = "Request rate exceeded", body = ChatExportErrorBody),
    ),
    tag = "onboarding"
)]
pub async fn get_chat_export<Repo, Rate, Auth>(
    State(state): State<ChatExportRouterState<Repo, Rate, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    path: Result<Path<Uuid>, PathRejection>,
) -> Response
where
    Repo: ChatExportRepo,
    Rate: RateLimitService,
    Auth: RoxAuthorizationService,
{
    let Ok(Path(job_id)) = path else {
        return error_response(ExportError::InvalidRequest);
    };
    if !user.authorization.is_human_session() {
        return error_response(ExportError::HumanSessionRequired);
    }
    let owner = user.authorization.rox_user_id.as_ref();
    if let Err(error) = limit_reads(&state.rate, owner).await {
        return error_response(error);
    }
    match state.repo.get(owner, job_id).await {
        Ok(job) => job_response(StatusCode::OK, ChatExportProgress::from(job)),
        Err(error) => error_response(error),
    }
}

/// Read the most recently accepted job for an owned onboarding run.
#[utoipa::path(
    get,
    path = "/onboarding/agent/chat-export",
    params(ChatExportRunQuery),
    responses(
        (status = 200, description = "Latest progress, if any", body = LatestChatExport),
        (status = 404, description = "Run not found for this owner", body = ChatExportErrorBody),
        (status = 429, description = "Request rate exceeded", body = ChatExportErrorBody),
    ),
    tag = "onboarding"
)]
pub async fn get_latest_chat_export<Repo, Rate, Auth>(
    State(state): State<ChatExportRouterState<Repo, Rate, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    query: Result<Query<ChatExportRunQuery>, QueryRejection>,
) -> Response
where
    Repo: ChatExportRepo,
    Rate: RateLimitService,
    Auth: RoxAuthorizationService,
{
    let Ok(Query(ChatExportRunQuery { run_id })) = query else {
        return error_response(ExportError::InvalidRequest);
    };
    if !user.authorization.is_human_session() {
        return error_response(ExportError::HumanSessionRequired);
    }
    let owner = user.authorization.rox_user_id.as_ref();
    if let Err(error) = limit_reads(&state.rate, owner).await {
        return error_response(error);
    }
    match state.repo.latest(owner, run_id).await {
        Ok(job) => job_response(
            StatusCode::OK,
            LatestChatExport {
                job: job.map(ChatExportProgress::from),
            },
        ),
        Err(error) => error_response(error),
    }
}

fn job_response(status: StatusCode, body: impl Serialize) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn error_response(error: ExportError) -> Response {
    let status = match error {
        ExportError::InvalidRequest
        | ExportError::UnsupportedFormat
        | ExportError::InvalidArchive
        | ExportError::InvalidExport => StatusCode::BAD_REQUEST,
        ExportError::HumanSessionRequired => StatusCode::FORBIDDEN,
        ExportError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        ExportError::RateLimited | ExportError::QueueFull => StatusCode::TOO_MANY_REQUESTS,
        ExportError::InProgress | ExportError::InactiveRun => StatusCode::CONFLICT,
        ExportError::NotFound => StatusCode::NOT_FOUND,
        ExportError::Expired => StatusCode::REQUEST_TIMEOUT,
        ExportError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    };
    job_response(status, ChatExportErrorBody::from(error))
}

async fn limit_reads(rate: &impl RateLimitService, owner: &str) -> Result<(), ExportError> {
    limit(
        rate,
        owner,
        "byo-chat-export-read",
        120,
        Duration::from_secs(60),
    )
    .await
}

async fn limit(
    rate: &impl RateLimitService,
    owner: &str,
    domain: &str,
    max_requests: u64,
    period: Duration,
) -> Result<(), ExportError> {
    let key = RateLimitKey::builder(&domain).append(&owner).finish();
    rate.check_rate_limit(key, RateLimitConfig::new(max_requests, period))
        .await
        .map_err(|_| ExportError::Unavailable)?
        .map_err(|_| ExportError::RateLimited)?;
    Ok(())
}

async fn process_job(
    repo: impl ChatExportRepo,
    owner: String,
    run_id: Uuid,
    mut job: ChatExportJob,
    bytes: Bytes,
    format: Format,
) {
    job.status = ChatExportStatus::Processing;
    let result = import_export(&repo, &owner, run_id, &mut job, bytes, format).await;
    match result {
        Ok(()) => job.status = ChatExportStatus::Complete,
        Err(error) => {
            job.status = ChatExportStatus::Failed;
            job.error = Some(error);
        }
    }
    // After a process or database interruption, polling still reports a terminal
    // failure when the reservation expires. No upload bytes are persisted to retry.
    if repo.update(job).await == Err(ExportError::Unavailable) {
        tracing::warn!("could not persist terminal chat-export progress");
    }
}

async fn import_export(
    repo: &impl ChatExportRepo,
    owner: &str,
    run_id: Uuid,
    job: &mut ChatExportJob,
    bytes: Bytes,
    format: Format,
) -> Result<(), ExportError> {
    repo.update(*job).await?;
    repo.check_upload(owner, run_id).await?;
    let sessions =
        tokio::task::spawn_blocking(move || parse_export(&bytes, format, Limits::default()))
            .await
            .map_err(|_| ExportError::Unavailable)??;
    job.total = Some(i32::try_from(sessions.len()).map_err(|_| ExportError::TooLarge)?);
    repo.update(*job).await?;

    let mut sessions = sessions.into_iter().peekable();
    while sessions.peek().is_some() {
        let mut batch: Vec<ArchiveSessionInput> = Vec::new();
        let mut messages = 0;
        let mut text_bytes = 0;
        while batch.len() < MAX_ARCHIVE_SESSIONS {
            let Some(session) = sessions.peek() else {
                break;
            };
            let text = session_text_bytes(session);
            if messages + session.messages.len() > MAX_ARCHIVE_MESSAGES
                || text_bytes + text > MAX_ARCHIVE_TEXT_BYTES
            {
                if batch.is_empty() {
                    return Err(ExportError::TooLarge);
                }
                break;
            }
            messages += session.messages.len();
            text_bytes += text;
            batch.extend(sessions.next());
        }
        let counts = repo.import(owner, run_id, batch).await?;
        job.imported += counts.imported;
        job.duplicates += counts.duplicates;
        job.processed = job.imported + job.duplicates;
        repo.update(*job).await?;
    }
    Ok(())
}
