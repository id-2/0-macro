//! Read the edits suggested in a document's discussion, and accept or reject
//! one.
use super::{DocumentRejection, DocumentRouterState};
use axum::{
    Extension, Json,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use documents_core::{
    adapters::DocumentAdapters,
    models::DocumentError,
    ports::DocumentService,
    suggested_edit::{SuggestedEdit, SuggestedEditDecision, SuggestedEditError, SuggestedEdits},
};
use entity_access_core::{models::EditAccessLevel, ports::EntityAccessService};
use entity_access_inbound::axum_extractors::DocumentAccessExtractor;
use messages_core::{ports::MessageError, service::MessageView};
use rox_authorization_core::{
    models::{CredentialAttribution, RoxAuthorization},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::{AnyPrincipal, RoxAuthorizationExtractor};
use shared_types::document::DocumentBasic;
use uuid::Uuid;

/// Path of a discussion in a document.
#[derive(serde::Deserialize)]
pub struct DiscussionParams {
    /// Root message of the discussion.
    pub thread_id: Uuid,
}

/// Path of a suggested edit in a document.
#[derive(serde::Deserialize)]
pub struct SuggestedEditParams {
    /// The reply that carries the suggestion.
    pub message_id: Uuid,
}

/// The edits suggested in a discussion.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct SuggestedEditList {
    /// Oldest first.
    pub items: Vec<SuggestedEdit>,
}

/// A decision on a suggested edit.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DecideSuggestedEditRequest {
    /// Accept or reject.
    pub decision: SuggestedEditDecision,
}

/// Why a decision was not carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SuggestedEditFailureCode {
    /// The text changed since the edit was suggested; nothing was written.
    TextChanged,
    /// The text is gone from the document; nothing was written.
    TextGone,
    /// Another edit of the text is being applied.
    Busy,
    /// It was already decided the other way.
    AlreadyDecided,
    /// The edit would change more than plain text; nothing was written.
    Unsupported,
    /// The write failed after it was sent and may have applied. Accepting
    /// again finishes it.
    WriteFailed,
}

/// A decision that was not carried out.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct SuggestedEditFailure {
    /// What went wrong.
    pub error: SuggestedEditFailureCode,
    /// What happened, in a sentence; internal causes are logged, not returned.
    pub message: String,
}

impl IntoResponse for DocumentRejection<SuggestedEditError> {
    fn into_response(self) -> Response {
        use SuggestedEditFailureCode as Code;
        let message = self.0.to_string();
        let (status, error) = match self.0 {
            SuggestedEditError::TextChanged => (StatusCode::CONFLICT, Code::TextChanged),
            SuggestedEditError::TextGone => (StatusCode::CONFLICT, Code::TextGone),
            SuggestedEditError::Busy => (StatusCode::CONFLICT, Code::Busy),
            SuggestedEditError::Settled(_) => (StatusCode::CONFLICT, Code::AlreadyDecided),
            SuggestedEditError::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, Code::Unsupported),
            SuggestedEditError::Editing(error) => {
                tracing::error!(error = ?error, "suggested edit not written");
                let failure = SuggestedEditFailure {
                    error: Code::WriteFailed,
                    message: "the edit may not have been written; accept it again".to_string(),
                };
                return (StatusCode::BAD_GATEWAY, Json(failure)).into_response();
            }
            SuggestedEditError::NotFound | SuggestedEditError::Message(MessageError::NotFound) => {
                return StatusCode::NOT_FOUND.into_response();
            }
            SuggestedEditError::Forbidden
            | SuggestedEditError::Message(MessageError::Forbidden) => {
                return StatusCode::FORBIDDEN.into_response();
            }
            SuggestedEditError::Document(error) => return DocumentRejection(error).into_response(),
            SuggestedEditError::Message(error) => {
                tracing::error!(error = ?error, "discussion of a suggested edit not read");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            SuggestedEditError::Storage(error) => {
                tracing::error!(error = ?error, "suggested edit not stored");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };
        (status, Json(SuggestedEditFailure { error, message })).into_response()
    }
}

/// The edits suggested in a discussion, for anyone who can read the document.
#[utoipa::path(
    get,
    tag = "document",
    path = "/documents/{document_id}/discussions/{thread_id}/suggested-edits",
    operation_id = "list_suggested_edits",
    params(
        ("document_id" = String, Path, description = "Document identity"),
        ("thread_id" = Uuid, Path, description = "Root message of the discussion")
    ),
    responses(
        (status = 200, body = SuggestedEditList),
        (status = 401, description = "Authentication required"),
        (status = 403, description = "Document access denied"),
        (status = 404, description = "Document or discussion not found")
    )
)]
pub async fn list_suggested_edits_handler<
    T: DocumentService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    Adapters: DocumentAdapters,
>(
    access: DocumentAccessExtractor<MessageView, Svc, Auth>,
    State(state): State<DocumentRouterState<T, Svc, Auth, Adapters>>,
    Path(DiscussionParams { thread_id }): Path<DiscussionParams>,
) -> Result<Json<SuggestedEditList>, DocumentRejection<SuggestedEditError>> {
    let repo = state.adapters.suggested_edits();
    let items = edits(&state, &repo)
        .list(access.entity_access_receipt, thread_id)
        .await?;
    Ok(Json(SuggestedEditList { items }))
}

/// Accept or reject a suggested edit. Only a signed-in person decides: an agent
/// acting for one, an API key or an account manager is refused, so an agent
/// cannot accept its own edit. Accepting replaces the text the discussion is on
/// only while it still reads as it did when the edit was suggested. Repeating a
/// decision succeeds.
#[utoipa::path(
    post,
    tag = "document",
    path = "/documents/{document_id}/suggested-edits/{message_id}/decision",
    operation_id = "decide_suggested_edit",
    params(
        ("document_id" = String, Path, description = "Document identity"),
        ("message_id" = Uuid, Path, description = "The reply that carries the suggestion")
    ),
    request_body = DecideSuggestedEditRequest,
    responses(
        (status = 200, body = SuggestedEdit),
        (status = 400, description = "Not a decision", body = model_error_response::ErrorResponse),
        (status = 401, description = "Authentication required"),
        (status = 403, description = "Edit access denied, or the caller is not a signed-in person"),
        (status = 404, description = "Document or suggested edit not found"),
        (status = 409, description = "The text changed or is gone, another edit is being applied, or it was already decided the other way", body = SuggestedEditFailure),
        (status = 422, description = "The edit would change more than plain text", body = SuggestedEditFailure),
        (status = 502, description = "The write failed and may have applied", body = SuggestedEditFailure)
    )
)]
pub async fn decide_suggested_edit_handler<
    T: DocumentService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    Adapters: DocumentAdapters,
>(
    caller: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    edit: DocumentAccessExtractor<EditAccessLevel, Svc, Auth>,
    view: DocumentAccessExtractor<MessageView, Svc, Auth>,
    State(state): State<DocumentRouterState<T, Svc, Auth, Adapters>>,
    // Request-local metadata from validate_document_exists_middleware, not a shared service.
    // ast-grep-ignore: rust-no-axum-extension-param
    Extension(document): Extension<DocumentBasic>,
    Path(SuggestedEditParams { message_id }): Path<SuggestedEditParams>,
    body: Result<Json<DecideSuggestedEditRequest>, JsonRejection>,
) -> Result<Json<SuggestedEdit>, DocumentRejection<SuggestedEditError>> {
    let RoxAuthorization::User(person) = &caller.authorization else {
        return Err(SuggestedEditError::Forbidden.into());
    };
    // The first refuses API keys, bots and agents; the second also an
    // artifact's page or a routine under the person's session.
    if !person.is_human_session() || person.attribution() != CredentialAttribution::Person {
        return Err(SuggestedEditError::Forbidden.into());
    }
    let Json(request) = body.map_err(|rejection| {
        SuggestedEditError::Document(DocumentError::BadRequest(rejection.body_text()))
    })?;
    let repo = state.adapters.suggested_edits();
    let decided = edits(&state, &repo)
        .decide(
            edit.entity_access_receipt,
            view.entity_access_receipt,
            &document,
            message_id,
            request.decision,
        )
        .await?;
    Ok(Json(decided))
}

fn edits<'a, T, Svc, Auth, Adapters: DocumentAdapters>(
    state: &'a DocumentRouterState<T, Svc, Auth, Adapters>,
    repo: &'a Adapters::SuggestedEdits,
) -> SuggestedEdits<'a, Adapters::EditingWorker, Adapters::SuggestedEdits> {
    SuggestedEdits {
        editing: state.editing_worker.as_ref(),
        messages: state.messages.as_ref(),
        replies: state.messages.as_ref(),
        repo,
        jwt_secret: &state.document_permission_jwt_secret,
    }
}
