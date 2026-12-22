//! `PUT /documents/{document_id}/file`: stores a whole file (the request body)
//! as a document's newest version, only on top of the version the writer
//! read. Extension document providers save through it, so a save never
//! overwrites an AI edit or another editor's save made in between.

use std::str::FromStr;

use crate::api::context::{AuthorizationService, EntityAccessService};
use crate::api::{context::ApiContext, documents::utils};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use entity_access_inbound::axum_extractors::DocumentAccessExtractor;
use permissions_types::share_permission::access_level::EditAccessLevel;
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOrInternal};
use rox_db_client::document::ConditionalSave;
use s3_key::build_cloud_storage_bucket_document_key;
use shared_types::{
    document::{DocumentBasic, FileType, check_simple_save},
    response::{GenericErrorResponse, GenericResponse},
};

/// Largest file this route stores: 100 MiB, as `simple_save`.
pub(in crate::api) const MAX_BODY_BYTES: usize = 100 * 1024 * 1024;

/// The version a save is based on.
#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct SaveFileQuery {
    /// The document version the saved file was based on: the one the editor
    /// read, or its last save.
    pub expected_version: i64,
}

/// The version a save was stored as.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileSaved {
    /// The new version's id.
    pub version: i64,
}

/// A save refused because the document was saved after the expected version;
/// read the latest version, bring its changes in and save again.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileSaveConflict {
    /// The latest version's id.
    pub latest_version: i64,
}

fn refuse(status: StatusCode, message: &str) -> Response {
    GenericResponse::builder()
        .message(message)
        .is_error(true)
        .send(status)
        .into_response()
}

/// Store a whole file (the request body) as the document's newest version if
/// `expectedVersion` is still the latest version. Otherwise nothing is stored
/// and `409` names the latest version.
#[utoipa::path(
    tag = "document",
    put,
    path = "/documents/{document_id}/file",
    operation_id = "save_document_file",
    params(
        ("document_id" = String, Path, description = "Document ID"),
        SaveFileQuery
    ),
    request_body(content = inline(documents_inbound::axum_router::upload_file::FileBytes), content_type = "application/octet-stream", description = "The whole file, at most 100 MiB."),
    responses(
        (status = 200, body = FileSaved),
        (status = 400, description = "A file type saved another way, or an empty body", body = GenericErrorResponse),
        (status = 401, body = GenericErrorResponse),
        (status = 404, body = GenericErrorResponse),
        (status = 409, description = "Saved after the expected version; nothing was stored", body = FileSaveConflict),
        (status = 413, description = "Larger than 100 MiB"),
        (status = 500, body = GenericErrorResponse),
    )
)]
#[tracing::instrument(
    skip(_access, _caller, state, document, body),
    fields(document_id = %document.document_id, expected_version = query.expected_version, bytes = body.len())
)]
pub async fn handler(
    _access: DocumentAccessExtractor<EditAccessLevel, EntityAccessService, AuthorizationService>,
    // Edit access alone also admits a public edit link; a save needs a caller.
    _caller: RoxAuthorizationExtractor<AuthorizationService, UserOrInternal>,
    State(state): State<ApiContext>,
    // Request-local metadata from ensure_document_exists, not a shared service.
    // ast-grep-ignore: rust-no-axum-extension-param
    Extension(document): Extension<DocumentBasic>,
    Query(query): Query<SaveFileQuery>,
    body: Bytes,
) -> Response {
    let Some(file_type) = document.file_type.as_deref() else {
        return refuse(StatusCode::BAD_REQUEST, "the document has no file type");
    };
    // Types Rox stores another way keep their own save; any other file type,
    // including one only an extension knows, is saved whole.
    if let Ok(known) = FileType::from_str(file_type)
        && let Err(refusal) = check_simple_save(known)
    {
        return refuse(StatusCode::BAD_REQUEST, &refusal.to_string());
    }
    if body.is_empty() {
        return refuse(StatusCode::BAD_REQUEST, "send the file as the request body");
    }

    let saved = match rox_db_client::document::save_document_if_latest(
        &state.db,
        &document.document_id,
        query.expected_version,
    )
    .await
    {
        Ok(saved) => saved,
        Err(error) => {
            tracing::error!(error = ?error, "unable to record the new version");
            return refuse(StatusCode::INTERNAL_SERVER_ERROR, "unable to save document");
        }
    };
    let (version, owner) = match saved {
        ConditionalSave::Saved {
            document_version_id,
            owner,
        } => (document_version_id, owner),
        ConditionalSave::Conflict { latest } => {
            return (
                StatusCode::CONFLICT,
                Json(FileSaveConflict {
                    latest_version: latest,
                }),
            )
                .into_response();
        }
    };

    let key = build_cloud_storage_bucket_document_key(&owner, &document.document_id, version);
    if let Err(error) = state.s3_client.upload_document(&key, body.to_vec()).await {
        tracing::error!(error = ?error, "unable to upload document");
        // Never leave a version that has no file behind.
        utils::cleanup_document_version_on_error(
            &state.db,
            &document.document_id,
            version,
            file_type,
        )
        .await;
        return refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            "unable to upload document",
        );
    }
    (StatusCode::OK, Json(FileSaved { version })).into_response()
}
