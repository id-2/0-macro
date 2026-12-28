#[cfg(test)]
mod test;

use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use entity_access_inbound::axum_extractors::{
    ExtractorError, entity_scopes, message_sender_entity_access_receipt,
    principal_entity_access_receipt, refuse_out_of_scope,
};
use messages_core::{api::MessageServiceApi, mentions::MessageReferenceKind, models::*, ports::*};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;
use {
    entity_access_core::models::EntityAccessReceipt, entity_access_core::models::EntityType,
    entity_access_core::models::RequiredPermission, entity_access_core::ports::EntityAccessService,
};
use {
    rox_authorization_core::models::CredentialOrigin,
    rox_authorization_core::models::RoxAuthorization,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::AnyPrincipal, rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState,
};

/// Composition state for shared messages.
pub struct MessagesRouterState<A, Auth> {
    /// Shared message domain service.
    pub service: Arc<dyn MessageServiceApi>,
    /// Existing parent access boundary.
    pub access: Arc<A>,
    /// Authentication state.
    pub authorization: RoxAuthorizationState<Auth>,
}

impl<A, Auth> Clone for MessagesRouterState<A, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            access: self.access.clone(),
            authorization: self.authorization.clone(),
        }
    }
}

impl<A, Auth> FromRef<MessagesRouterState<A, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &MessagesRouterState<A, Auth>) -> Self {
        state.authorization.clone()
    }
}

/// Routes mounted at `/messages` by the service composition root.
pub fn router<A, Auth, S>(state: MessagesRouterState<A, Auth>) -> Router<S>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService + Send + Sync + 'static,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/{parent_type}/{parent_id}",
            get(timeline::<A, Auth>).post(create::<A, Auth>),
        )
        .route(
            "/{parent_type}/{parent_id}/timeline",
            get(timeline_entries::<A, Auth>),
        )
        .route(
            "/{parent_type}/{parent_id}/items/{id}",
            get(get_message::<A, Auth>)
                .patch(edit::<A, Auth>)
                .delete(delete_message::<A, Auth>),
        )
        .route(
            "/{parent_type}/{parent_id}/items/{id}/reactions",
            post(react::<A, Auth>),
        )
        .route(
            "/{parent_type}/{parent_id}/threads/{id}",
            get(get_thread::<A, Auth>)
                .patch(patch_thread::<A, Auth>)
                .delete(delete_thread::<A, Auth>),
        )
        .route(
            "/{parent_type}/{parent_id}/threads/{id}/move",
            post(move_thread::<A, Auth>),
        )
        .route("/{parent_type}/{parent_id}/typing", post(typing::<A, Auth>))
        .route(
            "/{parent_type}/{parent_id}/legacy/{legacy_id}",
            get(legacy::<A, Auth>),
        )
        .with_state(state)
}

/// Query selection encoded as JSON to retain structured cursor and root ID types.
#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
pub struct TimelineQuery {
    /// Serialized MessageTimelineQuery; absent selects the latest roots.
    pub selection: Option<String>,
}

impl TimelineQuery {
    /// The requested selection, or the default one.
    pub fn selection(&self) -> Result<MessageTimelineQuery, MessageError> {
        self.selection
            .as_deref()
            .map(serde_json::from_str::<MessageTimelineQuery>)
            .transpose()
            .map_err(|_| MessageError::Invalid("invalid timeline query"))
            .map(Option::unwrap_or_default)
    }
}

#[utoipa::path(operation_id = "message_timeline", get, path = "/messages/{parent_type}/{parent_id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), TimelineQuery), responses((status = 200, body = MessagePage)))]
/// Read a bounded timeline with lazy thread previews.
pub async fn timeline<A: EntityAccessService, Auth: RoxAuthorizationService>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Query(query): Query<TimelineQuery>,
) -> Result<Json<MessagePage>, MessageHttpError> {
    let query = query.selection()?;
    Ok(Json(
        state
            .service
            .timeline(receipt(state.access.as_ref(), &user, &path).await?, query)
            .await?,
    ))
}

#[utoipa::path(operation_id = "message_timeline_entries", get, path = "/messages/{parent_type}/{parent_id}/timeline", params(("parent_type" = String, Path), ("parent_id" = String, Path), TimelineQuery), responses((status = 200, body = MessageTimelinePage)))]
/// Read a bounded window of messages and the parent's activity, ordered by the server.
pub async fn timeline_entries<A: EntityAccessService, Auth: RoxAuthorizationService>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Query(query): Query<TimelineQuery>,
) -> Result<Json<MessageTimelinePage>, MessageHttpError> {
    let query = query.selection()?;
    Ok(Json(
        state
            .service
            .timeline_entries(receipt(state.access.as_ref(), &user, &path).await?, query)
            .await?,
    ))
}

/// Parent path shared by every operation.
#[derive(Debug, Deserialize)]
pub struct ParentPath {
    /// Parent entity type.
    pub parent_type: String,
    /// Parent entity id.
    pub parent_id: String,
    /// Message or root id for item routes.
    pub id: Option<Uuid>,
    /// Historical numeric id for link resolution.
    pub legacy_id: Option<i64>,
}

/// HTTP failure mapping; business decisions are made by the domain service.
#[derive(Debug, thiserror::Error)]
pub enum MessageHttpError {
    /// The message service refused or failed.
    #[error(transparent)]
    Message(#[from] MessageError),
    /// An account manager's grant doesn't reach the parent; the response names
    /// the scope it lacks.
    #[error(transparent)]
    OutOfScope(ExtractorError),
}
impl IntoResponse for MessageHttpError {
    fn into_response(self) -> Response {
        let error = match self {
            Self::Message(error) => error,
            Self::OutOfScope(refusal) => return refusal.into_response(),
        };
        let (status, message) = match error {
            MessageError::NotFound => (StatusCode::NOT_FOUND, "message or parent not found"),
            MessageError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            MessageError::Invalid(message) => (StatusCode::BAD_REQUEST, message),
            MessageError::Conflict => (StatusCode::CONFLICT, "message id already exists"),
            MessageError::Repository(error) => {
                tracing::error!(error=?error, "message request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "message operation failed",
                )
            }
        };
        (status, Json(serde_json::json!({ "message": message }))).into_response()
    }
}

async fn receipt<P: RequiredPermission, A: EntityAccessService, Auth: RoxAuthorizationService>(
    access: &A,
    user: &RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    path: &ParentPath,
) -> Result<EntityAccessReceipt<P>, MessageHttpError> {
    receipt_with_sender(access, user, path, false).await
}

async fn receipt_with_sender<
    P: RequiredPermission,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    access: &A,
    user: &RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    path: &ParentPath,
    as_sender: bool,
) -> Result<EntityAccessReceipt<P>, MessageHttpError> {
    let parent = MessageParent::parse(&path.parent_type, &path.parent_id)
        .map_err(|_| MessageError::Invalid("invalid message parent"))?;
    let kind = match parent {
        MessageParent::Channel(_) => EntityType::Channel,
        MessageParent::Document(_) => EntityType::Document,
        MessageParent::Initiative(_) => EntityType::Initiative,
        MessageParent::CrmCompany(_) => EntityType::CrmCompany,
        MessageParent::CrmContact(_) => EntityType::CrmContact,
        MessageParent::Call(_) => EntityType::Call,
    };
    // The receipt below refuses these too, but without naming the scope.
    refuse_out_of_scope(Some(&user.authorization), entity_scopes(kind))
        .map_err(MessageHttpError::OutOfScope)?;
    let receipt = async {
        // A merged company's or contact's discussion moved with it, so its old
        // id reads and writes the discussion of the record it was merged into.
        let parent_id = access.current_entity_id(&path.parent_id, kind).await?;
        if as_sender {
            message_sender_entity_access_receipt::<P>(access, &user.authorization, &parent_id, kind)
                .await
        } else {
            principal_entity_access_receipt::<P>(access, &user.authorization, &parent_id, kind)
                .await
        }
    };
    receipt.await.map_err(|error| match error {
        entity_access_core::models::AccessError::Unavailable(error)
        | entity_access_core::models::AccessError::Internal(error) => {
            MessageError::Repository(error).into()
        }
        _ => MessageError::Forbidden.into(),
    })
}

/// Hold what a message refers to within an account manager's grant, since a
/// channel's members get access to it. As for an item the sender can't view, an
/// attachment is refused and a mention stays in the text but isn't recorded.
fn hold_references_to_grant(
    principal: &RoxAuthorization,
    mentions: &mut Vec<SimpleMention>,
    attachments: &[NewAttachment],
) -> Result<(), MessageHttpError> {
    let within_grant = |kind: &str| {
        // Delivery shares some kinds the message vocabulary doesn't have, such
        // as databases. A kind neither knows is a display chip and shares nothing.
        match MessageReferenceKind::parse(kind) {
            Some(kind) => kind.entity_type(),
            None => kind.parse().ok(),
        }
        .map_or(Ok(()), |entity_type| {
            refuse_out_of_scope(Some(principal), entity_scopes(entity_type))
        })
    };
    for attachment in attachments {
        within_grant(&attachment.entity_type).map_err(MessageHttpError::OutOfScope)?;
    }
    mentions.retain(|mention| within_grant(&mention.entity_type).is_ok());
    Ok(())
}

fn path_id(path: &ParentPath) -> Result<Uuid, MessageHttpError> {
    path.id
        .ok_or_else(|| MessageError::Invalid("message id required").into())
}

#[utoipa::path(operation_id = "entity_message_create", post, path = "/messages/{parent_type}/{parent_id}", params(("parent_type" = String, Path), ("parent_id" = String, Path)), request_body = PostMessage, responses((status = 200, body = Message)))]
/// Create a root message or reply.
pub async fn create<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Json(mut input): Json<PostMessage>,
) -> Result<Json<Message>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    input.attribution = sender_attribution(&user.authorization);
    hold_references_to_grant(&user.authorization, &mut input.mentions, &input.attachments)?;
    Ok(Json(
        state
            .service
            .post(
                receipt_with_sender(state.access.as_ref(), &user, &path, true).await?,
                input,
            )
            .await?,
    ))
}

/// How a new message's signed agent attribution labels it: with the client a
/// user drives the agent through, when the credential names one.
/// Only a user credential carries one; it is set only alongside `agent_id`.
pub fn sender_attribution(principal: &RoxAuthorization) -> MessageAttribution {
    if let RoxAuthorization::User(user) = principal
        && let CredentialOrigin::AccountManager(credential) = &user.origin
    {
        return MessageAttribution::AccountManager {
            manager_user_id: credential.manager_user_id.as_ref().to_owned(),
            grant_id: credential.grant_id,
        };
    }

    let via = match principal {
        RoxAuthorization::User(user) => user.agent_via.as_ref(),
        RoxAuthorization::Bot(_) | RoxAuthorization::Harness(_) | RoxAuthorization::Internal(_) => {
            None
        }
    };
    match via {
        Some(client) => MessageAttribution::ActingUserVia {
            client: client.clone(),
        },
        None => MessageAttribution::ActingUser,
    }
}

#[utoipa::path(operation_id = "entity_message_get_message", get, path = "/messages/{parent_type}/{parent_id}/items/{id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path)), responses((status = 200, body = Message)))]
/// Resolve a message within its parent.
pub async fn get_message<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
) -> Result<Json<Message>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .get(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
            )
            .await?,
    ))
}

#[utoipa::path(operation_id = "entity_message_edit", patch, path = "/messages/{parent_type}/{parent_id}/items/{id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path)), request_body = MessagePatch, responses((status = 200, body = Message)))]
/// Edit an owned message.
pub async fn edit<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Json(mut input): Json<MessagePatch>,
) -> Result<Json<Message>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let added = match &input.attachments {
        AttachmentChange::Preserve => &[][..],
        AttachmentChange::Replace(attachments)
        | AttachmentChange::Delta {
            add: attachments, ..
        } => attachments,
    };
    hold_references_to_grant(
        &user.authorization,
        input.mentions.as_mut().unwrap_or(&mut Vec::new()),
        added,
    )?;
    Ok(Json(
        state
            .service
            .patch(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
                input,
            )
            .await?,
    ))
}

/// Mutation nonce echoed to realtime listeners.
#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
pub struct NonceQuery {
    /// Client nonce.
    pub nonce: Option<String>,
}

#[utoipa::path(operation_id = "entity_message_delete_message", delete, path = "/messages/{parent_type}/{parent_id}/items/{id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path), NonceQuery), responses((status = 200, body = Message)))]
/// Tombstone one message; deleting a discussion's root deletes the discussion.
pub async fn delete_message<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Query(query): Query<NonceQuery>,
) -> Result<Json<Message>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .delete(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
                query.nonce,
            )
            .await?,
    ))
}

/// Reaction mutation for the authenticated user.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ReactionInput {
    /// Emoji.
    pub emoji: String,
    /// Add when true, remove when false.
    pub add: bool,
    /// Client nonce.
    pub nonce: Option<String>,
}

#[utoipa::path(operation_id = "entity_message_react", post, path = "/messages/{parent_type}/{parent_id}/items/{id}/reactions", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path)), request_body = ReactionInput, responses((status = 200, body = Message)))]
/// Change the caller's reaction.
pub async fn react<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Json(input): Json<ReactionInput>,
) -> Result<Json<Message>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .react(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
                input.emoji,
                input.add,
                input.nonce,
            )
            .await?,
    ))
}

#[utoipa::path(operation_id = "entity_message_get_thread", get, path = "/messages/{parent_type}/{parent_id}/threads/{id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path)), responses((status = 200, body = MessageThread)))]
/// Open a specific discussion from a link or annotation.
pub async fn get_thread<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
) -> Result<Json<MessageThread>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .get_thread(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
            )
            .await?,
    ))
}

/// Transient typing update.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct TypingInput {
    /// Root being replied to, absent for the parent composer.
    pub thread_id: Option<Uuid>,
    /// Whether the caller is typing.
    pub active: bool,
    /// Client mutation nonce.
    pub nonce: Option<String>,
}

#[utoipa::path(operation_id = "entity_message_typing", post, path = "/messages/{parent_type}/{parent_id}/typing", params(("parent_type" = String, Path), ("parent_id" = String, Path)), request_body = TypingInput, responses((status = 204)))]
/// Broadcast typing within an authorized discussion.
pub async fn typing<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Json(input): Json<TypingInput>,
) -> Result<StatusCode, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    state
        .service
        .typing(
            receipt(state.access.as_ref(), &user, &path).await?,
            input.thread_id,
            input.active,
            input.nonce,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(operation_id = "entity_message_patch_thread", patch, path = "/messages/{parent_type}/{parent_id}/threads/{id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path)), request_body = ThreadPatch, responses((status = 200, body = ThreadState)))]
/// Update a discussion's lifecycle and placement.
pub async fn patch_thread<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Json(input): Json<ThreadPatch>,
) -> Result<Json<ThreadState>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .patch_thread(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
                input,
            )
            .await?,
    ))
}

#[utoipa::path(operation_id = "entity_message_move_thread", post, path = "/messages/{parent_type}/{parent_id}/threads/{id}/move", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path)), request_body = ThreadMove, responses((status = 200, body = ThreadState)))]
/// Move a document discussion to the document its marked text moved to.
pub async fn move_thread<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Json(input): Json<ThreadMove>,
) -> Result<Json<ThreadState>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let target = ParentPath {
        parent_type: "document".to_owned(),
        parent_id: input.document_id.clone(),
        id: None,
        legacy_id: None,
    };
    Ok(Json(
        state
            .service
            .move_thread(
                receipt(state.access.as_ref(), &user, &path).await?,
                receipt(state.access.as_ref(), &user, &target).await?,
                path_id(&path)?,
                input,
            )
            .await?,
    ))
}

#[utoipa::path(operation_id = "entity_message_delete_thread", delete, path = "/messages/{parent_type}/{parent_id}/threads/{id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("id" = Uuid, Path), NonceQuery), responses((status = 200, body = ThreadState)))]
/// Explicitly remove a discussion.
pub async fn delete_thread<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Query(query): Query<NonceQuery>,
) -> Result<Json<ThreadState>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .delete_thread(
                receipt(state.access.as_ref(), &user, &path).await?,
                path_id(&path)?,
                query.nonce,
            )
            .await?,
    ))
}

/// Historical link kind.
#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
pub struct LegacyQuery {
    /// Resolve a thread id instead of a comment id.
    #[serde(default)]
    pub thread: bool,
}

#[utoipa::path(operation_id = "entity_message_legacy", get, path = "/messages/{parent_type}/{parent_id}/legacy/{legacy_id}", params(("parent_type" = String, Path), ("parent_id" = String, Path), ("legacy_id" = i64, Path), LegacyQuery), responses((status = 200, body = Message)))]
/// Resolve an old link under current parent permissions.
pub async fn legacy<A, Auth>(
    State(state): State<MessagesRouterState<A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<ParentPath>,
    Query(query): Query<LegacyQuery>,
) -> Result<Json<Message>, MessageHttpError>
where
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let id = path
        .legacy_id
        .ok_or(MessageError::Invalid("legacy id required"))?;
    Ok(Json(
        state
            .service
            .resolve_legacy(
                receipt(state.access.as_ref(), &user, &path).await?,
                id,
                query.thread,
            )
            .await?,
    ))
}
