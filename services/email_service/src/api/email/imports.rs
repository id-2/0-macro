//! Owner-authorized historical mail imports. The domain owns every state transition.

use crate::api::context::{ApiContext, AuthorizationService};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{
        DefaultBodyLimit, Path, Query, State,
        rejection::{BytesRejection, JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Datelike;
use email_core::mail_import::{
    ImportError, MAX_IMPORT_MANIFEST_BYTES, MAX_IMPORT_MESSAGE_BYTES,
    models::{
        CreateImport, ImportControl, ImportCursor, ImportItemReceipt, ImportJob, ImportReceiptKind,
        ImportRollbackReport, ImportSourceCursor, ImportUploadReceipt,
    },
};
use pagination_types::Base64Str;
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOnly};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub(crate) fn router() -> Router<ApiContext> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_job))
        .route("/{id}/control", post(control))
        .route("/{id}/rollback", get(preview_rollback).post(rollback))
        .route("/sources/{source_key}", get(source_cursor))
        .layer(DefaultBodyLimit::max(MAX_IMPORT_MANIFEST_BYTES))
        .route(
            "/{id}/items/{key}",
            get(get_item)
                .put(upload)
                .layer(DefaultBodyLimit::max(MAX_IMPORT_MESSAGE_BYTES)),
        )
}

#[derive(Serialize, ToSchema)]
pub(crate) struct ListImportsResponse {
    pub jobs: Vec<ImportJob>,
    /// Continue even when this page contains no currently accessible inboxes.
    pub next_cursor: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub(crate) struct ListImportsQuery {
    /// Opaque continuation from the previous response. Omit for the newest page.
    #[param(max_length = 512)]
    pub cursor: Option<String>,
}

impl ListImportsQuery {
    pub(crate) fn into_cursor(self) -> Result<Option<ImportCursor>, ImportApiError> {
        let Some(encoded) = self.cursor else {
            return Ok(None);
        };
        if encoded.len() > 512 {
            return Err(ImportError::Invalid("invalid import cursor").into());
        }
        let cursor = Base64Str::<ImportCursor>::new_from_string(encoded)
            .decode_json()
            .map_err(|_| ImportError::Invalid("invalid import cursor"))?;
        if cursor.id.get_version_num() != 7 || !(1..=9999).contains(&cursor.created_at.year()) {
            return Err(ImportError::Invalid("invalid import cursor").into());
        }
        Ok(Some(cursor))
    }
}

/// A bounded error code, never a provider response or message body.
#[derive(Serialize, ToSchema)]
pub(crate) struct ImportErrorResponse {
    pub code: String,
    pub message: String,
}

pub(crate) struct ImportApiError(ImportError);

impl From<ImportError> for ImportApiError {
    fn from(error: ImportError) -> Self {
        Self(error)
    }
}

impl From<JsonRejection> for ImportApiError {
    fn from(error: JsonRejection) -> Self {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Self(ImportError::TooLarge)
        } else {
            Self(ImportError::Invalid("invalid JSON request"))
        }
    }
}

impl From<PathRejection> for ImportApiError {
    fn from(_: PathRejection) -> Self {
        Self(ImportError::Invalid("invalid import path"))
    }
}

impl From<QueryRejection> for ImportApiError {
    fn from(_: QueryRejection) -> Self {
        Self(ImportError::Invalid("invalid import query"))
    }
}

impl From<BytesRejection> for ImportApiError {
    fn from(error: BytesRejection) -> Self {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Self(ImportError::TooLarge)
        } else {
            Self(ImportError::Invalid("invalid message body"))
        }
    }
}

impl IntoResponse for ImportApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self.0 {
            ImportError::Invalid(message) => (StatusCode::BAD_REQUEST, "invalid", message),
            ImportError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Import not found"),
            ImportError::Forbidden => {
                (StatusCode::FORBIDDEN, "forbidden", "Mailbox owner required")
            }
            ImportError::Conflict(message) => (StatusCode::CONFLICT, "conflict", message),
            ImportError::Paused => (StatusCode::CONFLICT, "paused", "Import is paused"),
            ImportError::Cancelled => (StatusCode::CONFLICT, "cancelled", "Import is cancelled"),
            ImportError::TooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                "Import limit exceeded",
            ),
            ImportError::Integrity => (
                StatusCode::CONFLICT,
                "integrity",
                "File does not match the manifest",
            ),
            ImportError::Infrastructure => (
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "Import storage is unavailable",
            ),
            ImportError::Busy => (
                StatusCode::CONFLICT,
                "busy",
                "This occurrence is being saved; refresh before retrying",
            ),
        };
        (
            status,
            Json(ImportErrorResponse {
                code: code.into(),
                message: message.into(),
            }),
        )
            .into_response()
    }
}

// UserOnly also admits user API keys and scoped user JWTs. Archive content
// and import control require the owner's personal session at every route.
pub(crate) fn require_owner_session(
    user: &rox_authorization_core::models::RoxUserAuthentication,
    headers: &HeaderMap,
) -> Result<(), ImportApiError> {
    if !user.is_human_session()
        || rox_authorization_inbound::is_program_run(user.attribution(), headers)
    {
        return Err(ImportError::Forbidden.into());
    }
    Ok(())
}

/// Freeze a manifest before any historical messages are uploaded.
#[utoipa::path(
    post, tag = "Mail imports", path = "/email/imports", operation_id = "create_mail_import",
    request_body = CreateImport,
    responses(
        (status = 200, body = ImportJob),
        (status = 400, body = ImportErrorResponse),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 409, body = ImportErrorResponse),
        (status = 413, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id))]
pub(crate) async fn create(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    body: Result<Json<CreateImport>, JsonRejection>,
) -> Result<Json<ImportJob>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Json(body) = body?;
    tracing::Span::current().record("import_id", tracing::field::display(body.id));
    Ok(Json(
        ctx.mail_imports
            .create(&authorization.authorization.rox_user_id, &body)
            .await?,
    ))
}

/// Scan one bounded page of the caller's historical imports, newest first.
#[utoipa::path(
    get, tag = "Mail imports", path = "/email/imports", operation_id = "list_mail_imports",
    params(ListImportsQuery),
    responses(
        (status = 200, body = ListImportsResponse),
        (status = 400, body = ImportErrorResponse),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all)]
pub(crate) async fn list(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    query: Result<Query<ListImportsQuery>, QueryRejection>,
) -> Result<Json<ListImportsResponse>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Query(query) = query?;
    let cursor = query.into_cursor()?;
    let page = ctx
        .mail_imports
        .list(&authorization.authorization.rox_user_id, cursor.as_ref())
        .await?;
    let (jobs, next_cursor) = page.into_parts();
    Ok(Json(ListImportsResponse {
        jobs,
        next_cursor: next_cursor.map(|cursor| Base64Str::encode_json(cursor).type_erase()),
    }))
}

/// Read the authoritative manifest and outcomes; a missing reply is not a failed import.
#[utoipa::path(
    get, tag = "Mail imports", path = "/email/imports/{id}", operation_id = "get_mail_import",
    params(("id" = Uuid, Path, description = "Import ID")),
    responses(
        (status = 200, body = ImportJob),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id))]
pub(crate) async fn get_job(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<ImportJob>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path(id) = path?;
    tracing::Span::current().record("import_id", tracing::field::display(id));
    Ok(Json(
        ctx.mail_imports
            .get(&authorization.authorization.rox_user_id, id)
            .await?,
    ))
}

/// Start, pause, resume or cancel an import at the durable item boundary.
#[utoipa::path(
    post, tag = "Mail imports", path = "/email/imports/{id}/control", operation_id = "control_mail_import",
    params(("id" = Uuid, Path, description = "Import ID")),
    request_body = ImportControl,
    responses(
        (status = 200, body = ImportJob),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 409, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id))]
pub(crate) async fn control(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<ImportControl>, JsonRejection>,
) -> Result<Json<ImportJob>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path(id) = path?;
    let Json(body) = body?;
    tracing::Span::current().record("import_id", tracing::field::display(id));
    Ok(Json(
        ctx.mail_imports
            .control(&authorization.authorization.rox_user_id, id, body.action)
            .await?,
    ))
}

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub(crate) struct SourceCursorQuery {
    /// The Rox archive inbox the source is imported into.
    pub target_link_id: Uuid,
}

/// Read how far completed imports of one source reached, for a catch-up plan.
#[utoipa::path(
    get, tag = "Mail imports", path = "/email/imports/sources/{source_key}", operation_id = "get_mail_import_source_cursor",
    params(
        ("source_key" = String, Path, description = "Opaque source key from the import manifests"),
        SourceCursorQuery
    ),
    responses(
        (status = 200, body = ImportSourceCursor),
        (status = 400, body = ImportErrorResponse),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all)]
pub(crate) async fn source_cursor(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<SourceCursorQuery>, QueryRejection>,
) -> Result<Json<ImportSourceCursor>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path(source_key) = path?;
    let Query(query) = query?;
    Ok(Json(
        ctx.mail_imports
            .source_cursor(
                &authorization.authorization.rox_user_id,
                query.target_link_id,
                &source_key,
            )
            .await?,
    ))
}

/// Count what rolling back a finished import would remove and keep now.
#[utoipa::path(
    get, tag = "Mail imports", path = "/email/imports/{id}/rollback", operation_id = "preview_mail_import_rollback",
    params(("id" = Uuid, Path, description = "Import ID")),
    responses(
        (status = 200, body = ImportRollbackReport),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 409, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id))]
pub(crate) async fn preview_rollback(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<ImportRollbackReport>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path(id) = path?;
    tracing::Span::current().record("import_id", tracing::field::display(id));
    Ok(Json(
        ctx.mail_imports
            .rollback(&authorization.authorization.rox_user_id, id, true)
            .await?,
    ))
}

/// Remove the messages a finished import created and nobody changed since.
/// Changed messages and duplicates are kept and reported; a repeat is a no-op.
#[utoipa::path(
    post, tag = "Mail imports", path = "/email/imports/{id}/rollback", operation_id = "rollback_mail_import",
    params(("id" = Uuid, Path, description = "Import ID")),
    responses(
        (status = 200, body = ImportRollbackReport),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 409, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id))]
pub(crate) async fn rollback(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<ImportRollbackReport>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path(id) = path?;
    tracing::Span::current().record("import_id", tracing::field::display(id));
    Ok(Json(
        ctx.mail_imports
            .rollback(&authorization.authorization.rox_user_id, id, false)
            .await?,
    ))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UploadReceipt {
    Item,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct UploadQuery {
    /// Omit for the legacy full job. Use `item` for the compact ImportItemReceipt.
    #[param(inline)]
    receipt: Option<UploadReceipt>,
}

/// Read one durable occurrence without downloading the rest of its manifest.
#[utoipa::path(
    get, tag = "Mail imports", path = "/email/imports/{id}/items/{key}", operation_id = "get_mail_import_item",
    params(
        ("id" = Uuid, Path, description = "Import ID"),
        ("key" = String, Path, description = "Occurrence key from the frozen manifest")
    ),
    responses(
        (status = 200, body = ImportItemReceipt),
        (status = 400, body = ImportErrorResponse),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 409, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id))]
pub(crate) async fn get_item(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<(Uuid, String)>, PathRejection>,
) -> Result<Json<ImportItemReceipt>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path((id, key)) = path?;
    tracing::Span::current().record("import_id", tracing::field::display(id));
    Ok(Json(
        ctx.mail_imports
            .get_item(&authorization.authorization.rox_user_id, id, &key)
            .await?,
    ))
}

/// Upload one exact RFC 822 occurrence. Retries use its immutable manifest key.
#[utoipa::path(
    put, tag = "Mail imports", path = "/email/imports/{id}/items/{key}", operation_id = "upload_mail_import_item",
    params(
        ("id" = Uuid, Path, description = "Import ID"),
        ("key" = String, Path, description = "Occurrence key from the frozen manifest"),
        UploadQuery
    ),
    request_body(content = super::messages::eml::EmlFile, content_type = "application/octet-stream"),
    responses(
        (status = 200, body = ImportJob, description = "Full job by default. With receipt=item, returns ImportItemReceipt (the keyed GET response)."),
        (status = 400, body = ImportErrorResponse),
        (status = 401, description = "A signed-in user session is required"),
        (status = 403, description = "The mailbox owner must use an interactive user session"),
        (status = 404, body = ImportErrorResponse),
        (status = 409, body = ImportErrorResponse),
        (status = 413, body = ImportErrorResponse),
        (status = 503, body = ImportErrorResponse)
    )
)]
#[tracing::instrument(skip_all, fields(import_id, import_bytes))]
pub(crate) async fn upload(
    State(ctx): State<ApiContext>,
    authorization: RoxAuthorizationExtractor<AuthorizationService, UserOnly>,
    headers: HeaderMap,
    path: Result<Path<(Uuid, String)>, PathRejection>,
    query: Result<Query<UploadQuery>, QueryRejection>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<ImportUploadReceipt>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path((id, key)) = path?;
    let Query(query) = query?;
    let body = body?;
    let receipt = match query.receipt {
        Some(UploadReceipt::Item) => ImportReceiptKind::Item,
        None => ImportReceiptKind::Job,
    };
    tracing::Span::current().record("import_id", tracing::field::display(id));
    tracing::Span::current().record("import_bytes", body.len());
    Ok(Json(
        ctx.mail_imports
            .upload(
                &authorization.authorization.rox_user_id,
                id,
                &key,
                Vec::from(body),
                receipt,
            )
            .await?,
    ))
}
