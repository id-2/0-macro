//! Archive-only HTTP endpoints. No archived data is sent to the runtime.

use std::sync::Arc;

use agent_session_core::{
    archive::{
        ArchiveContinuation, ArchiveDetail, ArchiveImportError, ArchiveImportRequest,
        ArchiveImportResponse, ArchivePage, ArchiveSearch, ArchiveStore, MAX_ARCHIVE_BODY_BYTES,
    },
    error::AgentSessionError,
    model::{AgentSessionId, SessionSource, SessionVisibility},
    ports::{OpenManagedSession, SessionOpener},
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, Path, Query, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use model_owner::Owner;
use rox_authorization_core::{
    models::{CredentialOrigin, RoxUserAuthentication},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::CreateSessionApiError;

/// Every deployment must supply its shared, fail-closed limiter.
pub trait ArchiveWriteBudget: Send + Sync + 'static {
    /// Consume the verified principal's archive write budget.
    fn spend(&self, owner: &str) -> impl Future<Output = Result<(), ArchiveBudgetError>> + Send;
}

/// Safe rate limit failure categories.
pub enum ArchiveBudgetError {
    /// Principal exhausted its current quota.
    Exceeded,
    /// The shared limiter could not be reached; do not write.
    Unavailable,
}

/// State for the isolated archive routes.
pub struct ArchiveState<Storage, Opener, Auth, Budget>(
    Arc<ArchiveInner<Storage, Opener, Auth, Budget>>,
);

impl<S, O, A, B> Clone for ArchiveState<S, O, A, B> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

struct ArchiveInner<Storage, Opener, Auth, Budget> {
    store: Storage,
    opener: Arc<Opener>,
    authorization: RoxAuthorizationState<Auth>,
    budget: Budget,
    signed_mcp_scope: fn() -> bool,
}

impl<S, O, A, B> FromRef<ArchiveState<S, O, A, B>> for RoxAuthorizationState<A> {
    fn from_ref(state: &ArchiveState<S, O, A, B>) -> Self {
        state.0.authorization.clone()
    }
}

/// Build archive routes to be mounted below `/agent-sessions`.
/// `signed_mcp_scope` must only report scope from verified credential claims.
pub fn agent_archives_router<Storage, Opener, Auth, Budget>(
    store: Storage,
    opener: Arc<Opener>,
    authorization: RoxAuthorizationState<Auth>,
    budget: Budget,
    signed_mcp_scope: fn() -> bool,
) -> Router
where
    Storage: ArchiveStore,
    Opener: SessionOpener,
    Auth: RoxAuthorizationService,
    Budget: ArchiveWriteBudget,
{
    Router::new()
        .route(
            "/import",
            post(import_agent_sessions::<Storage, Opener, Auth, Budget>)
                .layer(DefaultBodyLimit::max(MAX_ARCHIVE_BODY_BYTES)),
        )
        .route(
            "/archives",
            get(list_agent_archives::<Storage, Opener, Auth, Budget>),
        )
        .route(
            "/archives/{archive_id}",
            get(get_agent_archive::<Storage, Opener, Auth, Budget>),
        )
        .route(
            "/archives/{archive_id}/continue",
            post(continue_agent_archive::<Storage, Opener, Auth, Budget>)
                .layer(DefaultBodyLimit::max(256)),
        )
        .route(
            "/{session_id}/archive-context",
            get(get_agent_session_archive_context::<Storage, Opener, Auth, Budget>),
        )
        .with_state(ArchiveState(Arc::new(ArchiveInner {
            store,
            opener,
            authorization,
            budget,
            signed_mcp_scope,
        })))
}

/// A stable archive API error, with no archive text or internal diagnostics.
#[derive(Serialize, ToSchema)]
pub struct ArchiveErrorBody {
    code: &'static str,
    message: &'static str,
}

/// Archive request rejection.
pub struct ArchiveApiError(Response);

impl ArchiveApiError {
    fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self((status, Json(ArchiveErrorBody { code, message })).into_response())
    }

    fn bad_request(message: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_archive_request", message)
    }

    fn not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "archive_not_found",
            "Archive not found",
        )
    }

    fn store_error(error: anyhow::Error) -> Self {
        tracing::error!(error = %error, "archive persistence operation failed");
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "archive_unavailable",
            "Archive storage unavailable",
        )
    }

    fn conflict() -> Self {
        Self::new(
            StatusCode::CONFLICT,
            "continuation_id_in_use",
            "Live session ID already in use",
        )
    }
}

impl IntoResponse for ArchiveApiError {
    fn into_response(self) -> Response {
        self.0
    }
}

fn request_body<T>(payload: Result<Json<T>, JsonRejection>) -> Result<T, ArchiveApiError> {
    match payload {
        Ok(Json(body)) => Ok(body),
        Err(error) if error.status() == StatusCode::PAYLOAD_TOO_LARGE => Err(ArchiveApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "archive_payload_too_large",
            "Archive request body too large",
        )),
        Err(_) => Err(ArchiveApiError::bad_request("Invalid archive JSON body")),
    }
}

fn archive_owner<'a>(
    user: &'a RoxUserAuthentication,
    headers: &HeaderMap,
    signed_mcp_scope: fn() -> bool,
) -> Result<&'a str, ArchiveApiError> {
    if user.routine_id.is_none() && user.artifact_id.is_none() {
        let direct = (user.is_human_session()
            || matches!(
                user.origin,
                CredentialOrigin::RoxApiJwt | CredentialOrigin::UserApiKey
            ))
            && !rox_authorization_inbound::is_program_run(user.attribution(), headers);
        let mcp = user.agent_id.is_some()
            && matches!(
                user.origin,
                CredentialOrigin::RoxApiJwt | CredentialOrigin::ScopedMacroApiJwt
            )
            && signed_mcp_scope();
        if direct || mcp {
            return Ok(user.rox_user_id.as_ref());
        }
    }
    Err(ArchiveApiError::new(
        StatusCode::FORBIDDEN,
        "archive_credential_forbidden",
        "Use your own Rox session, user API key, or an approved MCP client",
    ))
}

async fn spend(budget: &impl ArchiveWriteBudget, owner: &str) -> Result<(), ArchiveApiError> {
    budget.spend(owner).await.map_err(|error| match error {
        ArchiveBudgetError::Exceeded => ArchiveApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "archive_rate_limit",
            "Archive request limit exceeded",
        ),
        ArchiveBudgetError::Unavailable => ArchiveApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "archive_rate_limit_unavailable",
            "Archive requests temporarily unavailable",
        ),
    })
}

#[utoipa::path(
    post,
    path = "/agent-sessions/import",
    tag = "agent-sessions",
    operation_id = "import_agent_sessions",
    request_body = ArchiveImportRequest,
    responses(
        (status = 200, body = ArchiveImportResponse), (status = 400, body = ArchiveErrorBody),
        (status = 403, body = ArchiveErrorBody),
        (status = 409, body = ArchiveErrorBody), (status = 413, body = ArchiveErrorBody),
        (status = 429, body = ArchiveErrorBody), (status = 503, body = ArchiveErrorBody)
    )
)]
/// Import read-only transcripts for the verified caller's onboarding run.
pub async fn import_agent_sessions<
    S: ArchiveStore,
    O: SessionOpener,
    A: RoxAuthorizationService,
    B: ArchiveWriteBudget,
>(
    caller: RoxAuthorizationExtractor<A, UserOnly>,
    State(ArchiveState(state)): State<ArchiveState<S, O, A, B>>,
    headers: HeaderMap,
    payload: Result<Json<ArchiveImportRequest>, JsonRejection>,
) -> Result<Json<ArchiveImportResponse>, ArchiveApiError> {
    let owner = archive_owner(&caller.authorization, &headers, state.signed_mcp_scope)?;
    spend(&state.budget, owner).await?;
    let request = request_body(payload)?;
    state
        .store
        .import(owner, request)
        .await
        .map(Json)
        .map_err(|error| match error {
            ArchiveImportError::Invalid(message) => ArchiveApiError::bad_request(message),
            ArchiveImportError::InactiveRun => ArchiveApiError::new(
                StatusCode::CONFLICT,
                "inactive_onboarding_run",
                "No active onboarding run",
            ),
            ArchiveImportError::Storage(error) => ArchiveApiError::store_error(error),
        })
}

/// Search and pagination parameters.
#[derive(Deserialize)]
pub struct ArchiveQuery {
    q: Option<String>,
    before: Option<String>,
    limit: Option<u32>,
}

#[utoipa::path(
    get,
    path = "/agent-sessions/archives",
    tag = "agent-sessions",
    operation_id = "list_agent_archives",
    params(("q" = Option<String>, Query), ("before" = Option<String>, Query), ("limit" = Option<u32>, Query)),
    responses((status = 200, body = ArchivePage), (status = 400, body = ArchiveErrorBody))
)]
/// List or search the caller's archives without loading any message bodies.
pub async fn list_agent_archives<
    S: ArchiveStore,
    O: SessionOpener,
    A: RoxAuthorizationService,
    B: ArchiveWriteBudget,
>(
    caller: RoxAuthorizationExtractor<A, UserOnly>,
    State(ArchiveState(state)): State<ArchiveState<S, O, A, B>>,
    headers: HeaderMap,
    Query(query): Query<ArchiveQuery>,
) -> Result<Json<ArchivePage>, ArchiveApiError> {
    let owner = archive_owner(&caller.authorization, &headers, state.signed_mcp_scope)?;
    let search = ArchiveSearch::new(query.q, query.before.as_deref(), query.limit.unwrap_or(30))
        .map_err(ArchiveApiError::bad_request)?;
    state
        .store
        .list(owner, search)
        .await
        .map(Json)
        .map_err(ArchiveApiError::store_error)
}

#[utoipa::path(
    get,
    path = "/agent-sessions/archives/{archive_id}",
    tag = "agent-sessions",
    operation_id = "get_agent_archive",
    params(("archive_id" = Uuid, Path)),
    responses((status = 200, body = ArchiveDetail), (status = 404, body = ArchiveErrorBody))
)]
/// Read a transcript as plain text for its owner.
pub async fn get_agent_archive<
    S: ArchiveStore,
    O: SessionOpener,
    A: RoxAuthorizationService,
    B: ArchiveWriteBudget,
>(
    caller: RoxAuthorizationExtractor<A, UserOnly>,
    State(ArchiveState(state)): State<ArchiveState<S, O, A, B>>,
    Path(archive_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<ArchiveDetail>, ArchiveApiError> {
    let owner = archive_owner(&caller.authorization, &headers, state.signed_mcp_scope)?;
    state
        .store
        .read(owner, archive_id)
        .await
        .map_err(ArchiveApiError::store_error)?
        .map(Json)
        .ok_or_else(ArchiveApiError::not_found)
}

/// Client-generated live identity, reused for a retry of the same action.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContinueArchiveRequest {
    session_id: Uuid,
}

/// The new live session is distinct from the immutable archive.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContinueArchiveResponse {
    archive_id: Uuid,
    session_id: Uuid,
}

#[utoipa::path(
    post,
    path = "/agent-sessions/archives/{archive_id}/continue",
    tag = "agent-sessions",
    operation_id = "continue_agent_archive",
    params(("archive_id" = Uuid, Path)),
    request_body = ContinueArchiveRequest,
    responses(
        (status = 200, body = ContinueArchiveResponse), (status = 400, body = ArchiveErrorBody),
        (status = 403, body = ArchiveErrorBody), (status = 404, body = ArchiveErrorBody),
        (status = 409, body = ArchiveErrorBody), (status = 429, body = ArchiveErrorBody)
    )
)]
/// Start a separate live session. The only imported context is an owner-only
/// backlink; transcript text is never used as a prompt or runtime instructions.
pub async fn continue_agent_archive<
    S: ArchiveStore,
    O: SessionOpener,
    A: RoxAuthorizationService,
    B: ArchiveWriteBudget,
>(
    caller: RoxAuthorizationExtractor<A, UserOnly>,
    State(ArchiveState(state)): State<ArchiveState<S, O, A, B>>,
    Path(archive_id): Path<Uuid>,
    headers: HeaderMap,
    payload: Result<Json<ContinueArchiveRequest>, JsonRejection>,
) -> Result<Json<ContinueArchiveResponse>, ArchiveApiError> {
    if !caller.authorization.is_human_session()
        || rox_authorization_inbound::is_program_run(caller.authorization.attribution(), &headers)
    {
        return Err(ArchiveApiError::new(
            StatusCode::FORBIDDEN,
            "human_required",
            "Only the archive owner can continue it",
        ));
    }
    let owner = caller.authorization.rox_user_id;
    spend(&state.budget, owner.as_ref()).await?;
    let ContinueArchiveRequest { session_id } = request_body(payload)?;
    let response = Json(ContinueArchiveResponse {
        archive_id,
        session_id,
    });
    match state
        .store
        .reserve_continuation(owner.as_ref(), archive_id, session_id)
        .await
        .map_err(ArchiveApiError::store_error)?
    {
        ArchiveContinuation::Open => return Ok(response),
        ArchiveContinuation::Missing => return Err(ArchiveApiError::not_found()),
        ArchiveContinuation::Conflict => return Err(ArchiveApiError::conflict()),
        ArchiveContinuation::Reserved => {}
    }
    let result = state
        .opener
        .open_managed_session(OpenManagedSession {
            billing: Default::default(),
            id: Some(AgentSessionId::new_from_uuid(session_id)),
            repo_url: None,
            repo_branch: None,
            owner: Owner::User(owner.clone()),
            prompt: None,
            profile: None,
            instructions: None,
            model: None,
            source: SessionSource::User,
            visibility: SessionVisibility::Listed,
            origin: trigger_context::TriggerOrigin::Requested { by: owner.clone() },
            parent_session_id: None,
            reasoning_effort: None,
        })
        .await;
    match result {
        Ok(_) => Ok(response),
        Err(AgentSessionError::SessionIdTaken(_)) => {
            if state
                .store
                .context_for_live(owner.as_ref(), session_id)
                .await
                .map_err(ArchiveApiError::store_error)?
                == Some(archive_id)
            {
                Ok(response)
            } else {
                Err(ArchiveApiError::conflict())
            }
        }
        Err(error) => Err(ArchiveApiError(
            CreateSessionApiError::from(error).into_response(),
        )),
    }
}

/// The owner-visible backlink from a live session to its archive.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveContext {
    archive_id: Uuid,
}

#[utoipa::path(
    get,
    path = "/agent-sessions/{session_id}/archive-context",
    tag = "agent-sessions",
    operation_id = "get_agent_session_archive_context",
    params(("session_id" = Uuid, Path)),
    responses((status = 200, body = ArchiveContext), (status = 404, body = ArchiveErrorBody))
)]
/// Read an archive reference only while both records belong to the caller.
pub async fn get_agent_session_archive_context<
    S: ArchiveStore,
    O: SessionOpener,
    A: RoxAuthorizationService,
    B: ArchiveWriteBudget,
>(
    caller: RoxAuthorizationExtractor<A, UserOnly>,
    State(ArchiveState(state)): State<ArchiveState<S, O, A, B>>,
    Path(session_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<ArchiveContext>, ArchiveApiError> {
    let owner = archive_owner(&caller.authorization, &headers, state.signed_mcp_scope)?;
    state
        .store
        .context_for_live(owner, session_id)
        .await
        .map_err(ArchiveApiError::store_error)?
        .map(|archive_id| Json(ArchiveContext { archive_id }))
        .ok_or_else(ArchiveApiError::not_found)
}
