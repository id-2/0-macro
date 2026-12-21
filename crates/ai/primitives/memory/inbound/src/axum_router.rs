use agent_attribution::{context::current_scope, scope::SessionScope};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, Query, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use chrono::NaiveDate;
pub use memory_core::models::ImportExplicitMemoryRequest;
use memory_core::{
    BotMemoryService, MemoryError, MemoryService,
    models::{
        ActivityReports, ExplicitMemory, ImportExplicitMemoryResponse,
        MAX_IMPORT_MEMORY_BODY_BYTES, MemoryEdit,
    },
};
use rate_limit_core::{
    models::{RateLimitConfig, RateLimitKey},
    ports::RateLimitPort,
};
use rox_authorization_core::models::{CredentialOrigin, RoxUserAuthentication};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use utoipa::{IntoParams, ToSchema};
use {
    rox_authorization_core::ports::RoxAuthorizationService, rox_authorization_inbound::ActingUser,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState, rox_authorization_inbound::UserOrInternal,
};

/// Memory as separate entries: the user's general memory and an agent's own.
pub mod entries;
#[cfg(test)]
mod test;

/// The user's latest memory.
#[derive(Serialize, ToSchema)]
pub struct MemoryResponse {
    /// The generated memory text.
    pub memory: String,
}

#[derive(Serialize, ToSchema)]
pub struct MemoryErrorBody {
    /// Error description.
    pub error: String,
}

/// Router state containing the memory service and the authorization state
/// used to authenticate callers.
pub struct MemoryRouterState<T, Auth, L> {
    /// The memory service implementation.
    pub service: Arc<T>,
    /// The authorization state used by the request extractors.
    pub authorization_state: RoxAuthorizationState<Auth>,
    /// Shared rate-limit storage for authenticated memory import requests.
    pub import_rate_limiter: L,
}

// Manual Clone impl so T doesn't need to be Clone (it's behind Arc).
impl<T, Auth, L: Clone> Clone for MemoryRouterState<T, Auth, L> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
            import_rate_limiter: self.import_rate_limiter.clone(),
        }
    }
}

impl<T, Auth, L> FromRef<MemoryRouterState<T, Auth, L>> for Arc<T> {
    fn from_ref(state: &MemoryRouterState<T, Auth, L>) -> Self {
        state.service.clone()
    }
}

impl<T, Auth, L> FromRef<MemoryRouterState<T, Auth, L>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &MemoryRouterState<T, Auth, L>) -> Self {
        state.authorization_state.clone()
    }
}

/// Separates the rate limiter from the other extracted router state.
pub struct MemoryImportRateLimiter<L>(L);

impl<T, Auth, L: Clone> FromRef<MemoryRouterState<T, Auth, L>> for MemoryImportRateLimiter<L> {
    fn from_ref(state: &MemoryRouterState<T, Auth, L>) -> Self {
        Self(state.import_rate_limiter.clone())
    }
}

pub fn memory_router<T, Auth, L, S>(state: MemoryRouterState<T, Auth, L>) -> Router<S>
where
    T: MemoryService + BotMemoryService,
    Auth: RoxAuthorizationService,
    L: RateLimitPort + Clone,
    S: Send + Sync + Clone + 'static,
{
    Router::new()
        .route("/memory", get(get_memory_handler::<T, Auth>))
        .route(
            "/memory/explicit",
            get(get_explicit_memory_handler::<T, Auth>)
                .patch(update_explicit_memory_handler::<T, Auth>),
        )
        .route(
            "/memory/activity",
            get(get_user_activity_handler::<T, Auth>),
        )
        .route(
            "/memory/entries",
            get(entries::list_memory_entries_handler::<T, Auth>)
                .post(entries::create_memory_entry_handler::<T, Auth>),
        )
        .route(
            "/memory/entries/{id}",
            patch(entries::update_memory_entry_handler::<T, Auth>)
                .delete(entries::delete_memory_entry_handler::<T, Auth>),
        )
        .route(
            "/memory/import",
            post(import_explicit_memory_handler::<T, Auth, L>)
                .layer(DefaultBodyLimit::max(MAX_IMPORT_MEMORY_BODY_BYTES)),
        )
        .with_state(state)
}

/// Get the authenticated user's latest memory.
///
/// Compose stored private preferences, latest activity, and current team profiles.
/// Enrolls the caller for daily refresh; generation never runs on this request.
#[utoipa::path(
    get,
    path = "/memory",
    responses(
        (status = 200, description = "Latest memory for the user", body = MemoryResponse),
        (status = 404, description = "No composed memory exists for this user yet"),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(
    skip(service, user),
    fields(actor = %user.acting_entity())
)]
pub async fn get_memory_handler<T: MemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
) -> Response {
    let user = user.authorization.user;

    match service.get_memory(user.rox_user_id).await {
        Ok(Some(memory)) => Json(MemoryResponse { memory }).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::error!(error = ?e, "failed to get memory");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(MemoryErrorBody {
                    error: "failed to get memory".to_string(),
                }),
            )
                .into_response()
        }
    }
}

/// One explicit memory edit at the revision it was based on.
#[derive(Deserialize, ToSchema)]
pub struct UpdateExplicitMemoryRequest {
    /// The revision returned by the last read or successful edit.
    pub revision: i64,
    /// The one-based line edit to apply.
    pub edit: MemoryEdit,
}

/// Inclusive UTC date range of activity reports for one user.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UserActivityParams {
    /// A `macro|` user id; omit for the caller.
    pub user: Option<String>,
    /// Inclusive first UTC date.
    pub start: NaiveDate,
    /// Inclusive last UTC date, at most 366 days after `start`.
    pub end: NaiveDate,
}

/// Read the caller's private explicit memory and its revision.
///
/// Content is newline-separated; edits address one-based lines.
#[utoipa::path(
    get,
    operation_id = "read_explicit_memory",
    path = "/memory/explicit",
    responses(
        (status = 200, description = "The caller's explicit memory", body = ExplicitMemory),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity()))]
pub async fn get_explicit_memory_handler<T: MemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
) -> Response {
    let user = user.authorization.user;

    match service.explicit(&user.rox_user_id).await {
        Ok(memory) => Json(memory).into_response(),
        Err(error) => memory_error_response(error),
    }
}

/// Apply one edit to the caller's private explicit memory.
///
/// A stale revision changes nothing and answers 409; reread before retrying.
/// Additions that fail privacy review answer 422.
#[utoipa::path(
    patch,
    operation_id = "edit_explicit_memory",
    path = "/memory/explicit",
    request_body = UpdateExplicitMemoryRequest,
    responses(
        (status = 200, description = "The edited explicit memory", body = ExplicitMemory),
        (status = 400, description = "Invalid line or content", body = MemoryErrorBody),
        (status = 409, description = "The revision is stale", body = MemoryErrorBody),
        (status = 422, description = "Rejected by privacy review", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
        (status = 503, description = "Privacy review is unavailable; nothing was saved", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity(), revision = request.revision))]
pub async fn update_explicit_memory_handler<T: MemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    Json(request): Json<UpdateExplicitMemoryRequest>,
) -> Response {
    let user = user.authorization.user;

    match service
        .update_memory(user.rox_user_id, request.revision, &request.edit)
        .await
    {
        Ok(memory) => Json(memory).into_response(),
        Err(error) => memory_error_response(error),
    }
}

/// Review and import a batch of statements into the caller's private explicit memory.
#[utoipa::path(
    post,
    operation_id = "import_explicit_memory",
    path = "/memory/import",
    request_body = ImportExplicitMemoryRequest,
    responses(
        (status = 200, description = "Result for each input line", body = ImportExplicitMemoryResponse),
        (status = 400, description = "Invalid JSON or batch size", body = MemoryErrorBody),
        (status = 403, description = "Caller or onboarding run is not eligible for memory import", body = MemoryErrorBody),
        (status = 409, description = "Concurrent memory edits prevented import", body = MemoryErrorBody),
        (status = 413, description = "Request body exceeds 128 KiB", body = MemoryErrorBody),
        (status = 429, description = "Per-user import rate limit exceeded", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
        (status = 503, description = "Privacy review or rate limiter unavailable; nothing was saved", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity()))]
pub async fn import_explicit_memory_handler<
    T: MemoryService,
    Auth: RoxAuthorizationService,
    L: RateLimitPort,
>(
    State(service): State<Arc<T>>,
    State(MemoryImportRateLimiter(limiter)): State<MemoryImportRateLimiter<L>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    request: std::result::Result<Json<ImportExplicitMemoryRequest>, JsonRejection>,
) -> Response {
    let principal = user.authorization.user;
    if !can_import_memory(&principal, current_scope()) {
        return import_error(
            StatusCode::FORBIDDEN,
            "credential cannot import onboarding memory",
        );
    }
    let Json(request) = match request {
        Ok(request) => request,
        Err(error) if error.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return import_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "memory import body is too large",
            );
        }
        Err(_) => {
            return import_error(StatusCode::BAD_REQUEST, "invalid memory import request");
        }
    };
    let caller = principal.rox_user_id;
    let key = RateLimitKey::builder(&"byo_memory_import")
        .append(&caller.as_ref())
        .finish();
    match limiter
        .check(key, RateLimitConfig::new(6, Duration::from_secs(60)))
        .await
    {
        Ok(Ok(_)) => {}
        Ok(Err(exceeded)) => {
            let retry_after = exceeded
                .retry_after
                .as_secs()
                .saturating_add(u64::from(exceeded.retry_after.subsec_nanos() != 0))
                .max(1);
            return (
                [(header::RETRY_AFTER, retry_after.to_string())],
                import_error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "memory import rate limit exceeded",
                ),
            )
                .into_response();
        }
        Err(_) => {
            tracing::warn!("memory import rate limiter is unavailable");
            return import_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "memory import is temporarily unavailable",
            );
        }
    }
    match service.import_explicit_memory(caller, &request).await {
        Ok(response) => Json(response).into_response(),
        Err(error) => memory_error_response(error),
    }
}

fn can_import_memory(user: &RoxUserAuthentication, scope: Option<SessionScope>) -> bool {
    if user.routine_id.is_some() || user.artifact_id.is_some() {
        return false;
    }
    let mcp = user.agent_id.is_some() && scope == Some(SessionScope::Mcp);
    match &user.origin {
        CredentialOrigin::Session => user.is_human_session(),
        CredentialOrigin::UserApiKey => user.agent_id.is_none(),
        CredentialOrigin::RoxApiJwt => user.agent_id.is_none() || mcp,
        CredentialOrigin::ScopedMacroApiJwt => mcp,
        _ => false,
    }
}

fn import_error(status: StatusCode, error: &str) -> Response {
    (
        status,
        Json(MemoryErrorBody {
            error: error.to_owned(),
        }),
    )
        .into_response()
}

/// Read privacy-reviewed professional activity of the caller or a current teammate.
///
/// Reports use UTC calendar days, Monday-start weeks and calendar months.
/// An empty list means no stored activity, not no work.
#[utoipa::path(
    get,
    operation_id = "get_user_activity",
    path = "/memory/activity",
    params(UserActivityParams),
    responses(
        (status = 200, description = "Activity reports in the range", body = ActivityReports),
        (status = 400, description = "Invalid user id or date range", body = MemoryErrorBody),
        (status = 403, description = "The user is not the caller or a current teammate", body = MemoryErrorBody),
        (status = 500, description = "Internal server error", body = MemoryErrorBody),
    ),
    tag = "memory"
)]
#[tracing::instrument(skip_all, fields(actor = %user.acting_entity(), start = %params.start, end = %params.end))]
pub async fn get_user_activity_handler<T: MemoryService, Auth: RoxAuthorizationService>(
    State(service): State<Arc<T>>,
    user: RoxAuthorizationExtractor<Auth, ActingUser>,
    Query(params): Query<UserActivityParams>,
) -> Response {
    let caller = user.authorization.user.rox_user_id;

    let subject = match params.user {
        Some(id) => match RoxUserIdStr::try_from(id) {
            Ok(id) => id,
            Err(_) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(MemoryErrorBody {
                        error: "invalid Macro user id".to_string(),
                    }),
                )
                    .into_response();
            }
        },
        None => caller.clone(),
    };

    match service
        .get_user_activity(caller, subject, params.start, params.end)
        .await
    {
        Ok(reports) => Json(ActivityReports { reports }).into_response(),
        Err(error) => memory_error_response(error),
    }
}

fn memory_error_response(error: MemoryError) -> Response {
    let status = match &error {
        MemoryError::Conflict => StatusCode::CONFLICT,
        MemoryError::InvalidLine
        | MemoryError::InvalidContent
        | MemoryError::InvalidImportBatch
        | MemoryError::InvalidDate => StatusCode::BAD_REQUEST,
        MemoryError::Forbidden | MemoryError::ImportRunUnavailable => StatusCode::FORBIDDEN,
        MemoryError::NoBotMemory | MemoryError::EntryNotFound => StatusCode::NOT_FOUND,
        MemoryError::Rejected(_) => StatusCode::UNPROCESSABLE_ENTITY,
        MemoryError::ReviewUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        MemoryError::AgentError(_)
        | MemoryError::NoGeneration
        | MemoryError::Db(_)
        | MemoryError::Other(_) => {
            tracing::error!(error = ?error, "memory request failed");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(MemoryErrorBody {
                    error: "memory is temporarily unavailable".to_string(),
                }),
            )
                .into_response();
        }
    };

    (
        status,
        Json(MemoryErrorBody {
            error: error.to_string(),
        }),
    )
        .into_response()
}
