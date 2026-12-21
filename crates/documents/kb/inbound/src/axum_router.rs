//! Axum HTTP router for `/kb/v1` Knowledge Base endpoints.

#[cfg(test)]
mod test;

use std::sync::Arc;

use agent_attribution::context::{SharingRefused, refuse_sharing};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, FromRef, Path, Query, State},
    http::{
        HeaderValue, StatusCode,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, ETAG},
    },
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
        CreateKbReplicantCommand, CreateKbSmartGroupCommand, CreateKbSmartRuleCommand,
        KbBootstrapResponse, KbClassifyResponse, KbDatabase, KbError, KbGroup, KbRecordDetail,
        KbRecordSummary, KbSearchQuery, KbSearchResult, KbSmartGroup, KbSmartGroupRunResult,
        KbSmartRule, KbSmartRuleRunResult, KbTag, KbTagCount, UpdateKbRecordCommand,
        UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand, UpdateKbSmartRuleCommand,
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

/// Query parameters for `GET /kb/v1/records/{id}/blob`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetRecordBlobQuery {
    /// When true, force `Content-Disposition: attachment` download instead of inline preview.
    #[serde(default)]
    pub download: Option<bool>,
}

/// Query parameters for `GET /kb/v1/tags`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListKbTagsQuery {
    /// Optional KB database UUID filter.
    #[serde(default)]
    pub database_id: Option<Uuid>,
}

/// Response wrapper for tag update endpoint.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbTagsResponse {
    /// Current tags applied to the record.
    pub tags: Vec<KbTag>,
}

/// Response wrapper for database-wide tag listing (`GET /kb/v1/tags`).
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbTagCountsResponse {
    /// Tags applied across accessible KB records with live counts.
    pub tags: Vec<KbTagCount>,
}

/// Response wrapper for listing Smart Rules on a KB database (`GET /kb/v1/databases/{id}/smart-rules`).
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbSmartRulesResponse {
    /// Smart Rules configured on the database.
    pub rules: Vec<KbSmartRule>,
}

fn sanitize_disposition_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '\\' | '/' | '\r' | '\n'))
        .map(|c| if c.is_ascii() { c } else { '_' })
        .take(180)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "kb-record".to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_safe_inline_mime(mime_type: &str) -> bool {
    let base = mime_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(
        base.as_str(),
        "application/pdf"
            | "image/png"
            | "image/jpeg"
            | "image/webp"
            | "image/gif"
            | "text/plain"
            | "text/markdown"
            | "message/rfc822"
    )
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
        .route(
            "/databases/{id}/smart-rules",
            get(list_smart_rules_handler::<S, Auth>),
        )
        .route("/groups", post(create_group_handler::<S, Auth>))
        .route("/tags", get(list_tags_handler::<S, Auth>))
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
            "/records/{id}/blob",
            get(get_record_blob_handler::<S, Auth>),
        )
        .route(
            "/records/{id}/tags",
            post(update_record_tags_handler::<S, Auth>),
        )
        .route(
            "/records/{id}/replicants",
            post(add_replicant_handler::<S, Auth>),
        )
        .route(
            "/records/{id}/replicants/{group_id}",
            delete(remove_replicant_handler::<S, Auth>),
        )
        .route(
            "/records/{id}/classify",
            post(classify_record_handler::<S, Auth>),
        )
        .route("/search", post(search_handler::<S, Auth>))
        .route("/smart-groups", post(create_smart_group_handler::<S, Auth>))
        .route(
            "/smart-groups/{id}",
            patch(update_smart_group_handler::<S, Auth>)
                .delete(delete_smart_group_handler::<S, Auth>),
        )
        .route(
            "/smart-groups/{id}/run",
            post(run_smart_group_handler::<S, Auth>),
        )
        .route("/smart-rules", post(create_smart_rule_handler::<S, Auth>))
        .route(
            "/smart-rules/{id}",
            patch(update_smart_rule_handler::<S, Auth>)
                .delete(delete_smart_rule_handler::<S, Auth>),
        )
        .route(
            "/smart-rules/{id}/run",
            post(run_smart_rule_handler::<S, Auth>),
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

/// List all tags applied across accessible Knowledge Base records (optionally scoped to a database) with counts.
#[utoipa::path(
    get,
    tag = "kb",
    operation_id = "kb_list_tags",
    path = "/kb/v1/tags",
    params(
        ("databaseId" = Option<Uuid>, Query, description = "Optional KB database UUID filter")
    ),
    responses(
        (status = 200, body = KbTagCountsResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn list_tags_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Query(query): Query<ListKbTagsQuery>,
) -> Result<Json<KbTagCountsResponse>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let tags = state
        .service
        .list_tags(
            user.authorization.user.rox_user_id.as_ref(),
            query.database_id,
        )
        .await?;
    Ok(Json(KbTagCountsResponse { tags }))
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

/// Stream or download the raw content-addressed file blob for a Knowledge Base record.
#[utoipa::path(
    get,
    tag = "kb",
    operation_id = "kb_get_record_blob",
    path = "/kb/v1/records/{id}/blob",
    params(
        ("id" = String, Path, description = "Document ID or canonical rox://kb/<id> URI"),
        ("download" = Option<bool>, Query, description = "Force attachment Content-Disposition when true")
    ),
    responses(
        (status = 200, description = "Raw file bytes", body = Vec<u8>, content_type = "application/octet-stream"),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_record_blob_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<String>,
    Query(query): Query<GetRecordBlobQuery>,
) -> Result<Response, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let payload = state
        .service
        .get_record_blob(user.authorization.user.rox_user_id.as_ref(), &id)
        .await?;

    let force_download = query.download.unwrap_or(false);
    let disposition_mode = if !force_download && is_safe_inline_mime(&payload.mime_type) {
        "inline"
    } else {
        "attachment"
    };
    let safe_filename = sanitize_disposition_filename(&payload.file_name);
    let disposition = format!("{disposition_mode}; filename=\"{safe_filename}\"");
    let content_type = HeaderValue::from_str(&payload.mime_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_header = HeaderValue::from_str(&disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, content_type)
        .header(CONTENT_DISPOSITION, disposition_header)
        .header(
            "x-content-type-options",
            HeaderValue::from_static("nosniff"),
        )
        .header(
            CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=3600"),
        );

    if let Some(sha) = payload.content_sha256.as_deref()
        && let Ok(etag) = HeaderValue::from_str(&format!("\"{sha}\""))
    {
        builder = builder.header(ETAG, etag);
    }

    builder
        .body(Body::from(payload.bytes))
        .map_err(|e| KbHttpError::Domain(KbError::Internal(e.into())))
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

/// Replicate a Knowledge Base record into an additional Group in the same KB database.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_add_replicant",
    path = "/kb/v1/records/{id}/replicants",
    params(
        ("id" = String, Path, description = "Document ID")
    ),
    request_body = CreateKbReplicantCommand,
    responses(
        (status = 200, body = KbRecordDetail),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn add_replicant_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<String>,
    Json(body): Json<CreateKbReplicantCommand>,
) -> Result<Json<KbRecordDetail>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let detail = state
        .service
        .add_replicant(user.authorization.user.rox_user_id.as_ref(), &id, body)
        .await?;
    Ok(Json(detail))
}

/// Remove a secondary Replicant Group membership from a Knowledge Base record.
#[utoipa::path(
    delete,
    tag = "kb",
    operation_id = "kb_remove_replicant",
    path = "/kb/v1/records/{id}/replicants/{group_id}",
    params(
        ("id" = String, Path, description = "Document ID"),
        ("group_id" = String, Path, description = "Replicant Group Project ID")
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
pub async fn remove_replicant_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path((id, group_id)): Path<(String, String)>,
) -> Result<Json<KbRecordDetail>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let detail = state
        .service
        .remove_replicant(user.authorization.user.rox_user_id.as_ref(), &id, &group_id)
        .await?;
    Ok(Json(detail))
}

/// Compute ranked destination Group and Tag auto-filing suggestions for a Knowledge Base record.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_classify_record",
    path = "/kb/v1/records/{id}/classify",
    params(
        ("id" = String, Path, description = "Document ID or canonical rox://kb/<id> URI")
    ),
    responses(
        (status = 200, body = KbClassifyResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn classify_record_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<String>,
) -> Result<Json<KbClassifyResponse>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .classify_record(user.authorization.user.rox_user_id.as_ref(), &id)
        .await?;
    Ok(Json(res))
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

/// List Smart Rules configured on a Knowledge Base database.
#[utoipa::path(
    get,
    tag = "kb",
    operation_id = "kb_list_smart_rules",
    path = "/kb/v1/databases/{id}/smart-rules",
    params(
        ("id" = Uuid, Path, description = "KB Database ID")
    ),
    responses(
        (status = 200, body = KbSmartRulesResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn list_smart_rules_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
) -> Result<Json<KbSmartRulesResponse>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let rules = state
        .service
        .list_smart_rules(user.authorization.user.rox_user_id.as_ref(), id)
        .await?;
    Ok(Json(KbSmartRulesResponse { rules }))
}

/// Create an automated Smart Rule on a Knowledge Base database.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_create_smart_rule",
    path = "/kb/v1/smart-rules",
    request_body = CreateKbSmartRuleCommand,
    responses(
        (status = 200, body = KbSmartRule),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn create_smart_rule_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(body): Json<CreateKbSmartRuleCommand>,
) -> Result<Json<KbSmartRule>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let rule = state
        .service
        .create_smart_rule(user.authorization.user.rox_user_id.as_ref(), body)
        .await?;
    Ok(Json(rule))
}

/// Update an existing Knowledge Base Smart Rule.
#[utoipa::path(
    patch,
    tag = "kb",
    operation_id = "kb_update_smart_rule",
    path = "/kb/v1/smart-rules/{id}",
    params(
        ("id" = Uuid, Path, description = "Smart Rule ID")
    ),
    request_body = UpdateKbSmartRuleCommand,
    responses(
        (status = 200, body = KbSmartRule),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn update_smart_rule_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateKbSmartRuleCommand>,
) -> Result<Json<KbSmartRule>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let rule = state
        .service
        .update_smart_rule(user.authorization.user.rox_user_id.as_ref(), id, body)
        .await?;
    Ok(Json(rule))
}

/// Delete a Knowledge Base Smart Rule.
#[utoipa::path(
    delete,
    tag = "kb",
    operation_id = "kb_delete_smart_rule",
    path = "/kb/v1/smart-rules/{id}",
    params(
        ("id" = Uuid, Path, description = "Smart Rule ID")
    ),
    responses(
        (status = 200, body = ()),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_smart_rule_handler<S, Auth>(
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
        .delete_smart_rule(user.authorization.user.rox_user_id.as_ref(), id)
        .await?;
    Ok(Json(()))
}

/// Manually execute a Knowledge Base Smart Rule across all matching records in its database.
#[utoipa::path(
    post,
    tag = "kb",
    operation_id = "kb_run_smart_rule",
    path = "/kb/v1/smart-rules/{id}/run",
    params(
        ("id" = Uuid, Path, description = "Smart Rule ID")
    ),
    responses(
        (status = 200, body = KbSmartRuleRunResult),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn run_smart_rule_handler<S, Auth>(
    State(state): State<KbRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
) -> Result<Json<KbSmartRuleRunResult>, KbHttpError>
where
    S: KbService,
    Auth: RoxAuthorizationService,
{
    let res = state
        .service
        .run_smart_rule(user.authorization.user.rox_user_id.as_ref(), id)
        .await?;
    Ok(Json(res))
}

/// Knowledge Base OpenAPI paths and schemas merged into the host storage service specification.
#[derive(utoipa::OpenApi)]
#[openapi(
    paths(
        bootstrap_handler,
        create_database_handler,
        list_smart_rules_handler,
        create_group_handler,
        list_tags_handler,
        create_record_handler,
        get_record_handler,
        get_record_blob_handler,
        update_record_handler,
        update_record_tags_handler,
        add_replicant_handler,
        remove_replicant_handler,
        classify_record_handler,
        search_handler,
        create_smart_group_handler,
        update_smart_group_handler,
        delete_smart_group_handler,
        run_smart_group_handler,
        create_smart_rule_handler,
        update_smart_rule_handler,
        delete_smart_rule_handler,
        run_smart_rule_handler,
    ),
    components(schemas(
        kb_core::models::InboxState,
        kb_core::models::CaptureSource,
        kb_core::models::TagScope,
        kb_core::models::KbSortField,
        kb_core::models::KbSortDirection,
        kb_core::models::KbTag,
        kb_core::models::KbTagCount,
        kb_core::models::KbDatabase,
        kb_core::models::KbGroup,
        kb_core::models::KbSmartGroupPredicate,
        kb_core::models::KbSmartGroupConfig,
        kb_core::models::KbSmartGroup,
        kb_core::models::KbSmartRuleTrigger,
        kb_core::models::KbSmartRuleAction,
        kb_core::models::KbSmartRule,
        kb_core::models::KbSmartRuleRunResult,
        kb_core::models::KbRecordSummary,
        kb_core::models::EmlParsedHeaders,
        kb_core::models::KbLink,
        kb_core::models::KbSeeAlsoItem,
        kb_core::models::KbRecordDetail,
        kb_core::models::KbClassifyGroupSuggestion,
        kb_core::models::KbClassifyTagSuggestion,
        kb_core::models::KbClassifyResponse,
        kb_core::models::KbBootstrapResponse,
        kb_core::models::KbSearchResult,
        kb_core::models::KbSmartGroupRunResult,
        kb_core::models::CreateKbDatabaseCommand,
        kb_core::models::CreateKbGroupCommand,
        kb_core::models::CreateKbRecordCommand,
        kb_core::models::CreateKbReplicantCommand,
        kb_core::models::UpdateKbRecordCommand,
        kb_core::models::UpdateKbRecordTagsCommand,
        kb_core::models::KbSearchQuery,
        kb_core::models::CreateKbSmartGroupCommand,
        kb_core::models::UpdateKbSmartGroupCommand,
        kb_core::models::CreateKbSmartRuleCommand,
        kb_core::models::UpdateKbSmartRuleCommand,
        RunSmartGroupRequest,
        KbTagsResponse,
        KbTagCountsResponse,
        KbSmartRulesResponse,
    ))
)]
pub struct KbApi;
