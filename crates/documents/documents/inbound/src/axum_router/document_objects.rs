//! Handlers for document objects: blocks registered under a stable id.
//!
//! - `PUT /documents/{document_id}/objects/{node_id}` registers a block.
//! - `POST /documents/{document_id}/objects/{node_id}/move` records that a
//!   block moved to another document, so its object follows it.
//! - `GET /documents/objects/{object_id}` resolves a block's permanent link
//!   to where it lives now, for callers who can view that document.

use axum::{
    Extension, Json,
    body::Body,
    extract::{Path, State},
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use documents_core::adapters::DocumentAdapters;
use documents_core::document_object::{DocumentObject, DocumentObjectKind, NodeId};
use documents_core::models::DocumentError;
use documents_core::ports::DocumentService;
use entity_access_core::models::EntityType;
use entity_access_core::ports::EntityAccessService;
use entity_access_inbound::axum_extractors::{
    DocumentAccessExtractor, principal_entity_access_receipt,
};
use permissions_types::share_permission::access_level::{EditAccessLevel, ViewAccessLevel};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{AnyPrincipal, RoxAuthorizationExtractor};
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

/// Body of `POST /documents/{document_id}/objects/{node_id}/move`.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveDocumentObjectRequest {
    /// The document the block now lives in.
    pub to_document_id: String,
    /// The block's id in that document, as it committed there: the same id
    /// unless the document already held a block with it.
    pub to_node_id: String,
}

/// What a move did to the block's object.
#[derive(Debug, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct MoveDocumentObjectResponse {
    /// The object, now in the new document; `null` when the block was never
    /// registered, so there was nothing to move.
    pub object: Option<DocumentObjectResponse>,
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

/// Record that a block moved, under the same node id, to another document the
/// caller can edit. Its object keeps its id and permanent link, which now open
/// the new document. Call it once the block is in the new document.
#[utoipa::path(
    tag = "document",
    post,
    path = "/documents/{document_id}/objects/{node_id}/move",
    operation_id = "move_document_object",
    params(
        ("document_id" = String, Path, description = "The document the block left"),
        ("node_id" = String, Path, description = "The block's id in the document it left")
    ),
    request_body = MoveDocumentObjectRequest,
    responses(
        (status = 200, body = MoveDocumentObjectResponse),
        (status = 400, body = model_error_response::ErrorResponse),
        (status = 401, body = model_error_response::ErrorResponse),
        (status = 404, description = "Either document is missing or the caller cannot edit it", body = model_error_response::ErrorResponse),
        (status = 409, description = "The block was registered in the new document meanwhile; retry", body = model_error_response::ErrorResponse),
        (status = 500, body = model_error_response::ErrorResponse),
    )
)]
#[tracing::instrument(skip(state, access, caller), err)]
pub async fn move_document_object_handler<
    T: DocumentService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    Adapters: DocumentAdapters,
>(
    State(state): State<DocumentRouterState<T, Svc, Auth, Adapters>>,
    access: DocumentAccessExtractor<EditAccessLevel, Svc, Auth>,
    caller: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(DocumentNodePath { node_id }): Path<DocumentNodePath>,
    Json(request): Json<MoveDocumentObjectRequest>,
) -> Result<Json<MoveDocumentObjectResponse>, DocumentRejection<DocumentError>> {
    let result: Result<_, DocumentError> = async move {
        let node_id = NodeId::parse(&node_id)?;
        let to_node_id = NodeId::parse(&request.to_node_id)?;
        let from = &access.entity_access_receipt.entity().entity_id;
        let to = request.to_document_id;
        // A destination the caller cannot edit answers like a missing one.
        principal_entity_access_receipt::<EditAccessLevel>(
            state.access_service.as_ref(),
            &caller.authorization,
            &to,
            EntityType::Document,
        )
        .await
        .map_err(|error| {
            tracing::info!(error = ?error, "block move destination denied");
            DocumentError::NotFound(to.clone())
        })?;
        // Nothing moves into a deleted document, whoever owns it.
        match state.service.internal_get_basic_document(&to).await {
            Ok(document) if document.deleted_at.is_none() => {}
            Ok(_) | Err(DocumentError::NotFound(_)) => {
                return Err(DocumentError::NotFound(to));
            }
            Err(error) => return Err(error),
        }
        let object = state
            .document_objects
            .relocate(from, &node_id, &to, &to_node_id)
            .await?;
        Ok(Json(MoveDocumentObjectResponse {
            object: object.map(Into::into),
        }))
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
        (status = 404, description = "No such object, or the caller cannot view its document", body = model_error_response::ErrorResponse),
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
/// holds it, so the route's access check applies to that document. A missing
/// object, a missing document and a refused caller all get the same 404 that
/// names only the object, so a link reveals neither its document nor whether
/// it exists.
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
    let not_found = || DocumentRejection(DocumentError::NotFound(object_id.to_string()));
    let object = match state.document_objects.get(object_id).await {
        Ok(Some(object)) => object,
        Ok(None) => return not_found().into_response(),
        Err(error) => return DocumentRejection(error).into_response(),
    };
    let document = match state
        .service
        .internal_get_basic_document(&object.document_id)
        .await
    {
        Ok(document) => document,
        Err(DocumentError::NotFound(_)) => return not_found().into_response(),
        Err(error) => {
            tracing::error!(error = ?error, %object_id, "unable to load the object's document");
            return DocumentRejection(DocumentError::Internal(anyhow::anyhow!(
                "unable to load document object {object_id}"
            )))
            .into_response();
        }
    };
    request.extensions_mut().insert(object);
    request.extensions_mut().insert(document);
    let response = next.run(request).await;
    if matches!(
        response.status(),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
    ) {
        return not_found().into_response();
    }
    response
}
