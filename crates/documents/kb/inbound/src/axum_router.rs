//! Axum HTTP router for `/kb/v1` Knowledge Base endpoints.

#[cfg(test)]
mod test;

use std::sync::Arc;

use agent_attribution::context::{SharingRefused, refuse_sharing};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal};
use serde::Deserialize;
use uuid::Uuid;

use kb_core::{
    models::{
        CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbSmartGroupCommand, KbBootstrapResponse, KbDatabase, KbError, KbGroup,
        KbRecordDetail, KbRecordSummary, KbSearchQuery, KbSearchResult, KbSmartGroup,
        KbSmartGroupRunResult, KbTag, UpdateKbRecordCommand, UpdateKbRecordTagsCommand,
        UpdateKbSmartGroupCommand,
    },
    ports::KbService,
};

/// Router state for `/kb/v1` endpoints.
pub struct KbRouterState<S, Auth> {
    service: Arc<S>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Auth> Clone for KbRouterState<S, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, Auth> KbRouterState<S, Auth>
where
    S: KbService,
{
    /// Construct a new router state from the KB domain service and authorization state.
    pub fn new(service: Arc<S>, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service,
            authorization_state,
        }
    }
}

impl<S, Auth> FromRef<KbRouterState<S, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &KbRouterState<S, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Maximum HTTP request body size allowed for `POST /kb/v1/records` (16 MiB to cover 10 MiB payloads encoded as base64).
const MAX_KB_RECORD_HTTP_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Newtype wrapper mapping domain [`KbError`] or sharing refusal into HTTP status codes and JSON error bodies.
#[derive(Debug)]
pub enum KbHttpError {
    /// Domain error from KB service.
    Domain(KbError),
    /// Scoped agent attempted a disallowed sharing mutation.
    SharingRefused(SharingRefused),
}

impl std::fmt::Display for KbHttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Domain(err) => std::fmt::Display::fmt(err, f),
            Self::SharingRefused(err) => std::fmt::Display::fmt(err, f),
        }
    }
}

impl From<KbError> for KbHttpError {
    fn from(value: KbError) -> Self {
        Self::Domain(value)
    }
}

impl From<SharingRefused> for KbHttpError {
    fn from(value: SharingRefused) -> Self {
        Self::SharingRefused(value)
    }
}

impl IntoResponse for KbHttpError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::SharingRefused(_) => (StatusCode::FORBIDDEN, SharingRefused::MESSAGE.to_string()),
            Self::Domain(err) => match err {
                KbError::NotFound => (StatusCode::NOT_FOUND, err.to_string()),
                KbError::Unauthorized => (StatusCode::FORBIDDEN, err.to_string()),
                KbError::BadRequest(msg) => {
                    let status = if msg == SharingRefused::MESSAGE {
                        StatusCode::FORBIDDEN
                    } else {
                        StatusCode::BAD_REQUEST
                    };
                    (status, msg)
                }
                KbError::Conflict(msg) => (StatusCode::CONFLICT, msg),
                KbError::Internal(internal) => {
                    tracing::error!(error = ?internal, "kb endpoint internal error");
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal knowledge base error".to_string(),
                    )
                }
            },
        };
        (
            status,
            Json(ErrorResponse {
                message: message.into(),
            }),
        )
            .into_response()
    }
}

/// Optional body for running a Smart Group with pagination overrides.
#[derive(Debug, Default, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunSmartGroupRequest {
    /// Optional page size override (`1..=100`, defaults to Smart Group's limit or 25).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Optional pagination cursor.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Response wrapper for tag update endpoint.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbTagsResponse {
    /// Current tags applied to the record.
    pub tags: Vec<KbTag>,
}

/// Build the `/kb/v1` Axum router.
pub fn kb_router<S, Auth, T>(state: KbRouterState<S, Auth>) -> Router<T>
where
    S: KbService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route("/bootstrap", get(bootstrap_handler::<S, Auth>))
        .route("/databases", post(create_database_handler::<S, Auth>))
        .route("/groups", post(create_group_handler::<S, Auth>))
        .route(
            "/records",
            post(create_record_handler::<S, Auth>)
                .layer(DefaultBodyLimit::max(MAX_KB_RECORD_HTTP_BODY_BYTES)),
        )
        .route(
            "/records/{id}",
            get(get_record_handler::<S, Auth>)
                .patch(update_record_handler::<S, Auth>)
                .layer(DefaultBodyLimit::max(MAX_KB_RECORD_HTTP_BODY_BYTES)),
        )
        .route(
            "/records/{id}/tags",
            post(update_record_tags_handler::<S, Auth>),
        )
        .route("/search", post(search_handler::<S, Auth>))
        .route("/smart-groups", post(create_smart_group_handler::<S, Auth>))
        .route(
            "/smart-groups/{id}",
            patch(update_smart_group_handler::<S, Auth>),
        )
        .route(
            "/smart-groups/{id}",
            delete(delete_smart_group_handler::<S, Auth>),
        )
        .route(
            "/smart-groups/{id}/run",
            post(run_smart_group_handler::<S, Auth>),
        )
        .with_state(state)
}

/// Idempotently bootstrap the caller's Universal Inbox KB and return databases, groups, and Smart Groups.
#[utoipa::path(
    get,
    tag = "kb",
    operation_id = "kb_bootstrap",
    path = "/kb/v1/bootstrap",
    responses(
        (status = 200, body = KbBootstrapResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn bootstrap_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
) -> Result<Json<KbBootstrapResponse>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .bootstrap(user.authorization.user.rox_user_id.as_ref())
        .await?;
    Ok(Json(res))
}

/// Create a personal or team-shared Knowledge Base database.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_create_database",
    path = "/kb/v1/databases",
    request_body = CreateKbDatabaseCommand,
    responses(
        (status = 200, body = KbDatabase),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_database_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateKbDatabaseCommand>,
) -> Result<Json<KbDatabase>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    refuse_sharing(body.team_id.is_some())?;
    let res = state
        .service
        .create_database(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Create a Group folder inside a Knowledge Base database.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_create_group",
    path = "/kb/v1/groups",
    request_body = CreateKbGroupCommand,
    responses(
        (status = 200, body = KbGroup),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_group_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateKbGroupCommand>,
) -> Result<Json<KbGroup>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .create_group(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Capture a file, quick note, web clip, or forwarded email into the Knowledge Base.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_create_record",
    path = "/kb/v1/records",
    request_body = CreateKbRecordCommand,
    responses(
        (status = 200, body = KbRecordSummary),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_record_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateKbRecordCommand>,
) -> Result<Json<KbRecordSummary>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .create_record(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Fetch full Knowledge Base record details, tags, bidirectional `@links`, and `See Also` items.
#[utoipa::path(
    get,
    tag = "kb",
    operation_id = "kb_get_record",
    path = "/kb/v1/records/{id}",
    params(
        ("id" = String, Path, description = "Document ID or canonical rox://kb/<id> URI")
    ),
    responses(
        (status = 200, body = KbRecordDetail),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_record_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<String>,
) -> Result<Json<KbRecordDetail>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .get_record(user.authorization.user.rox_user_id.as_ref(), &id)
        .await?;
    Ok(Json(res))
}

/// Rename, move to a Group, change inbox state, or update content on a Knowledge Base record.
#[utoipa::path(
    patch,
    tag = "kb",
    operation_id = "kb_update_record",
    path = "/kb/v1/records/{id}",
    params(
        ("id" = String, Path, description = "Document ID")
    ),
    request_body = UpdateKbRecordCommand,
    responses(
        (status = 200, body = KbRecordDetail),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn update_record_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<String>,
    Json(body): Json<UpdateKbRecordCommand>,
) -> Result<Json<KbRecordDetail>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .update_record(user.authorization.user.rox_user_id.as_ref(), &id, body)
        .await?;
    Ok(Json(res))
}

/// Add or remove tags on a Knowledge Base record.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_update_record_tags",
    path = "/kb/v1/records/{id}/tags",
    params(
        ("id" = String, Path, description = "Document ID")
    ),
    request_body = UpdateKbRecordTagsCommand,
    responses(
        (status = 200, body = KbTagsResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn update_record_tags_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<String>,
    Json(body): Json<UpdateKbRecordTagsCommand>,
) -> Result<Json<KbTagsResponse>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let tags = state
        .service
        .update_record_tags(user.authorization.user.rox_user_id.as_ref(), &id, body)
        .await?;
    Ok(Json(KbTagsResponse { tags }))
}

/// Search accessible Knowledge Base records with full-text + metadata filters and explicit `rank`.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_search",
    path = "/kb/v1/search",
    request_body = KbSearchQuery,
    responses(
        (status = 200, body = KbSearchResult),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn search_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<KbSearchQuery>,
) -> Result<Json<KbSearchResult>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .search(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Create a Knowledge Base Smart Group persisted in `saved_view`.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_create_smart_group",
    path = "/kb/v1/smart-groups",
    request_body = CreateKbSmartGroupCommand,
    responses(
        (status = 200, body = KbSmartGroup),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_smart_group_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateKbSmartGroupCommand>,
) -> Result<Json<KbSmartGroup>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    refuse_sharing(body.shared_team_id.is_some())?;
    let res = state
        .service
        .create_smart_group(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(res))
}

/// Update an owner's Knowledge Base Smart Group.
#[utoipa::path(
    patch,
    tag = "kb",
    operation_id = "kb_update_smart_group",
    path = "/kb/v1/smart-groups/{id}",
    params(
        ("id" = Uuid, Path, description = "Smart Group ID")
    ),
    request_body = UpdateKbSmartGroupCommand,
    responses(
        (status = 200, body = KbSmartGroup),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn update_smart_group_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateKbSmartGroupCommand>,
) -> Result<Json<KbSmartGroup>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .update_smart_group(user.authorization.user.rox_user_id.as_ref(), id, body)
        .await?;
    Ok(Json(res))
}

/// Delete an owner's Knowledge Base Smart Group.
#[utoipa::path(
    delete,
    tag = "kb",
    operation_id = "kb_delete_smart_group",
    path = "/kb/v1/smart-groups/{id}",
    params(
        ("id" = Uuid, Path, description = "Smart Group ID")
    ),
    responses(
        (status = 200, body = ()),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_smart_group_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
) -> Result<Json<()>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    state
        .service
        .delete_smart_group(user.authorization.user.rox_user_id.as_ref(), id)
        .await?;
    Ok(Json(()))
}

/// Execute a Knowledge Base Smart Group returning ranked matching records.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_run_smart_group",
    path = "/kb/v1/smart-groups/{id}/run",
    params(
        ("id" = Uuid, Path, description = "Smart Group ID")
    ),
    request_body = RunSmartGroupRequest,
    responses(
        (status = 200, body = KbSmartGroupRunResult),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn run_smart_group_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
    body: Option<Json<RunSmartGroupRequest>>,
) -> Result<Json<KbSmartGroupRunResult>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let res = state
        .service
        .run_smart_group(
            user.authorization.user.rox_user_id.as_ref(),
            id,
            req.limit,
            req.cursor.as_deref(),
        )
        .await?;
    Ok(Json(res))
}
