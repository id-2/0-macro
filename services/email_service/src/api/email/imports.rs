//! Owner-authorized historical mail imports. The domain owns every state transition.

use crate::api::context::{ApiContext, AuthorizationService};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{
        DefaultBodyLimit, Path, State,
        rejection::{BytesRejection, JsonRejection, PathRejection},
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use email_core::mail_import::{
    ImportError, MAX_IMPORT_MANIFEST_BYTES, MAX_IMPORT_MESSAGE_BYTES,
    models::{CreateImport, ImportControl, ImportJob},
};
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOnly};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

pub(crate) fn router() -> Router<ApiContext> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_job))
        .route("/{id}/control", post(control))
        .layer(DefaultBodyLimit::max(MAX_IMPORT_MANIFEST_BYTES))
        .route(
            "/{id}/items/{key}",
            put(upload).layer(DefaultBodyLimit::max(MAX_IMPORT_MESSAGE_BYTES)),
        )
}

#[derive(Serialize, ToSchema)]
pub(crate) struct ListImportsResponse {
    pub jobs: Vec<ImportJob>,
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

/// List the caller's recent historical imports, including interrupted uploads.
#[utoipa::path(
    get, tag = "Mail imports", path = "/email/imports", operation_id = "list_mail_imports",
    responses(
        (status = 200, body = ListImportsResponse),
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
) -> Result<Json<ListImportsResponse>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    Ok(Json(ListImportsResponse {
        jobs: ctx
            .mail_imports
            .list(&authorization.authorization.rox_user_id)
            .await?,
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

/// Upload one exact RFC 822 occurrence. Retries use its immutable manifest key.
#[utoipa::path(
    put, tag = "Mail imports", path = "/email/imports/{id}/items/{key}", operation_id = "upload_mail_import_item",
    params(
        ("id" = Uuid, Path, description = "Import ID"),
        ("key" = String, Path, description = "Occurrence key from the frozen manifest")
    ),
    request_body(content = super::messages::eml::EmlFile, content_type = "application/octet-stream"),
    responses(
        (status = 200, body = ImportJob),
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
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<ImportJob>, ImportApiError> {
    require_owner_session(&authorization.authorization, &headers)?;
    let Path((id, key)) = path?;
    let body = body?;
    tracing::Span::current().record("import_id", tracing::field::display(id));
    tracing::Span::current().record("import_bytes", body.len());
    Ok(Json(
        ctx.mail_imports
            .upload(
                &authorization.authorization.rox_user_id,
                id,
                &key,
                Vec::from(body),
            )
            .await?,
    ))
}
