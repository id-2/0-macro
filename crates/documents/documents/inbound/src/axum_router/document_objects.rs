//! Handlers for document objects: blocks registered under a stable id.
//!
//! - `PUT /documents/{document_id}/objects/{node_id}` registers a block.
//! - `GET /documents/objects/{object_id}` resolves a block's permanent link
//!   to where it lives now, for callers who can view that document.

use axum::{
    Extension, Json,
    body::Body,
    extract::{Path, State},
    http::Request,
    middleware::Next,
    response::{IntoResponse, Response},
};
use documents_core::adapters::DocumentAdapters;
use documents_core::document_object::{DocumentObject, DocumentObjectKind, NodeId};
use documents_core::models::DocumentError;
use documents_core::ports::DocumentService;
use entity_access_core::ports::EntityAccessService;
use entity_access_inbound::axum_extractors::DocumentAccessExtractor;
use permissions_types::share_permission::access_level::{EditAccessLevel, ViewAccessLevel};
use rox_authorization_core::ports::RoxAuthorizationService;
use serde::Deserialize;

use super::{DocumentRejection, DocumentRouterState};

/// A document object and where it lives now.
#[derive(Debug, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DocumentObjectResponse {
    /// The object's stable id, for its permanent link.
    pub object_id: uuid::Uuid,
    /// The document that holds the block.
    pub document_id: String,
    /// The block's id inside that document.
    pub node_id: String,
    /// What kind of block it is.
    pub kind: DocumentObjectKind,
}

impl From<DocumentObject> for DocumentObjectResponse {
    fn from(object: DocumentObject) -> Self {
        Self {
            object_id: object.id,
            document_id: object.document_id,
            node_id: object.node_id.as_str().to_owned(),
            kind: object.kind,
        }
    }
}

/// Body of `PUT /documents/{document_id}/objects/{node_id}`.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct RegisterDocumentObjectRequest {
    /// What kind of block it is.
    pub kind: DocumentObjectKind,
}

/// The block a `/{document_id}/objects/{node_id}` route names; the document
/// is the access receipt's.
#[derive(Debug, Deserialize)]
pub struct DocumentNodePath {
    node_id: String,
}

/// Path of a document object.
#[derive(Debug, Deserialize)]
pub struct DocumentObjectPath {
    object_id: uuid::Uuid,
}

/// Register a block of a document as an object, or set the kind of the object
/// it already is. The object keeps its id either way.
#[utoipa::path(
    tag = "document",
    put,
    path = "/documents/{document_id}/objects/{node_id}",
    operation_id = "register_document_object",
    params(
        ("document_id" = String, Path, description = "Document ID"),
        ("node_id" = String, Path, description = "The block's id inside the document")
    ),
    request_body = RegisterDocumentObjectRequest,
    responses(
        (status = 200, body = DocumentObjectResponse),
        (status = 400, body = model_error_response::ErrorResponse),
        (status = 401, body = model_error_response::ErrorResponse),
        (status = 404, body = model_error_response::ErrorResponse),
        (status = 500, body = model_error_response::ErrorResponse),
    )
)]
#[tracing::instrument(skip(state, access), err)]
pub async fn register_document_object_handler<
    T: DocumentService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    Adapters: DocumentAdapters,
>(
    State(state): State<DocumentRouterState<T, Svc, Auth, Adapters>>,
    access: DocumentAccessExtractor<EditAccessLevel, Svc, Auth>,
    Path(DocumentNodePath { node_id }): Path<DocumentNodePath>,
    Json(request): Json<RegisterDocumentObjectRequest>,
) -> Result<Json<DocumentObjectResponse>, DocumentRejection<DocumentError>> {
    let result: Result<_, DocumentError> = async move {
        let node_id = NodeId::parse(&node_id)?;
        let document_id = &access.entity_access_receipt.entity().entity_id;
        let object = state
            .document_objects
            .register(document_id, &node_id, request.kind)
            .await?;
        Ok(Json(object.into()))
    }
    .await;
    result.map_err(DocumentRejection)
}

/// Resolve a document object's permanent link to the block and document that
/// hold it now. Callers who cannot view that document get no part of it.
#[utoipa::path(
    tag = "document",
    get,
    path = "/documents/objects/{object_id}",
    operation_id = "get_document_object",
    params(
        ("object_id" = uuid::Uuid, Path, description = "Document object ID")
    ),
    responses(
        (status = 200, body = DocumentObjectResponse),
        (status = 401, body = model_error_response::ErrorResponse),
        (status = 404, body = model_error_response::ErrorResponse),
        (status = 500, body = model_error_response::ErrorResponse),
    )
)]
#[tracing::instrument(skip(_access), err)]
pub async fn get_document_object_handler<
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    _access: DocumentAccessExtractor<ViewAccessLevel, Svc, Auth>,
    Extension(object): Extension<DocumentObject>,
) -> Result<Json<DocumentObjectResponse>, DocumentRejection<DocumentError>> {
    Ok(Json(object.into()))
}

/// Load the object a `/objects/{object_id}` route names and the document that
/// holds it, so the route's access check applies to that document.
pub(super) async fn load_document_object<
    T: DocumentService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    Adapters: DocumentAdapters,
>(
    State(state): State<DocumentRouterState<T, Svc, Auth, Adapters>>,
    Path(DocumentObjectPath { object_id }): Path<DocumentObjectPath>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let loaded: Result<_, DocumentError> = async {
        let object = state
            .document_objects
            .get(object_id)
            .await?
            .ok_or_else(|| DocumentError::NotFound(object_id.to_string()))?;
        let document = state
            .service
            .internal_get_basic_document(&object.document_id)
            .await?;
        Ok((object, document))
    }
    .await;
    match loaded {
        Ok((object, document)) => {
            request.extensions_mut().insert(object);
            request.extensions_mut().insert(document);
            next.run(request).await
        }
        Err(error) => DocumentRejection(error).into_response(),
    }
}
