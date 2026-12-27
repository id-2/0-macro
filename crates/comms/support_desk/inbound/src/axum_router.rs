//! `/support` endpoints.
//!
//! Operators read and answer support channels here, acting as the support user
//! in one verified channel at a time. Members only ask who is connected; they
//! write through the ordinary channel endpoints.

use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use entity_access_core::{
    models::{EntityAccessReceipt, EntityType, RequiredPermission},
    ports::EntityAccessService,
};
use messages_core::{
    api::MessageServiceApi,
    models::{Message, MessageThread, PostMessage},
    ports::{MessageError, MessagePage},
    service::{MessageView, MessageWrite},
};
use messages_inbound::axum_router::{MessageHttpError, TimelineQuery};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use rox_user_id::user_id::RoxUserIdStr;
use serde::Deserialize;
use std::sync::Arc;
use support_desk_core::{
    models::{SupportChannelSummary, SupportError, SupportParticipant, SupportViewer},
    ports::{PresenceReader, SupportRepo},
    service::{OperatorChannel, SupportDeskService},
};
use uuid::Uuid;

/// Composition state of the support endpoints.
pub struct SupportRouterState<R, P, A, Auth> {
    /// The support desk.
    pub desk: SupportDeskService<R, P>,
    /// Shared message domain service.
    pub messages: Arc<dyn MessageServiceApi>,
    /// Checks the support user's own membership before every read and write.
    pub access: Arc<A>,
    /// Authentication state.
    pub authorization: RoxAuthorizationState<Auth>,
}

impl<R, P, A, Auth> Clone for SupportRouterState<R, P, A, Auth> {
    fn clone(&self) -> Self {
        Self {
            desk: self.desk.clone(),
            messages: self.messages.clone(),
            access: self.access.clone(),
            authorization: self.authorization.clone(),
        }
    }
}

impl<R, P, A, Auth> FromRef<SupportRouterState<R, P, A, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &SupportRouterState<R, P, A, Auth>) -> Self {
        state.authorization.clone()
    }
}

/// Routes mounted at `/support` by the service composition root.
pub fn support_router<R, P, A, Auth, S>(state: SupportRouterState<R, P, A, Auth>) -> Router<S>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService + Send + Sync + 'static,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/me", get(viewer::<R, P, A, Auth>))
        .route("/channels", get(list::<R, P, A, Auth>))
        .route(
            "/channels/{channel_id}/participants",
            get(participants::<R, P, A, Auth>),
        )
        .route(
            "/channels/{channel_id}/messages",
            get(timeline::<R, P, A, Auth>).post(reply::<R, P, A, Auth>),
        )
        .route(
            "/channels/{channel_id}/threads/{root_id}",
            get(thread::<R, P, A, Auth>),
        )
        .route(
            "/channels/{channel_id}/read",
            post(mark_read::<R, P, A, Auth>),
        )
        .with_state(state)
}

/// Failures of the support endpoints.
#[derive(Debug, thiserror::Error)]
pub enum SupportHttpError {
    /// The desk refused or failed.
    #[error(transparent)]
    Desk(#[from] SupportError),
    /// The message domain refused or failed.
    #[error(transparent)]
    Messages(#[from] MessageHttpError),
}

impl From<MessageError> for SupportHttpError {
    fn from(error: MessageError) -> Self {
        Self::Messages(error.into())
    }
}

impl IntoResponse for SupportHttpError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Messages(error) => return error.into_response(),
            Self::Desk(SupportError::NotFound) => {
                (StatusCode::NOT_FOUND, "support channel not found")
            }
            Self::Desk(SupportError::Internal(error)) => {
                tracing::error!(?error, "support request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "support operation failed",
                )
            }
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

/// Path of a support channel.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Path)]
pub struct SupportChannelPath {
    /// Channel id.
    pub channel_id: Uuid,
}

/// Path of a thread in a support channel.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Path)]
pub struct SupportThreadPath {
    /// Channel id.
    pub channel_id: Uuid,
    /// Root message id.
    pub root_id: Uuid,
}

fn caller<Auth: RoxAuthorizationService>(
    user: &RoxAuthorizationExtractor<Auth, UserOnly>,
) -> RoxUserIdStr<'static> {
    user.authorization.rox_user_id.clone()
}

/// The support user's own capability in a channel the desk has verified.
async fn support_receipt<T: RequiredPermission>(
    access: &impl EntityAccessService,
    channel: &OperatorChannel,
) -> Result<EntityAccessReceipt<T>, SupportHttpError> {
    use entity_access_core::models::AccessError;
    access
        .generate_entity_access_receipt::<T>(
            &channel.support_user().0,
            None,
            &channel.channel_id().to_string(),
            EntityType::Channel,
        )
        .await
        .map_err(|error| match error {
            AccessError::Unavailable(error) | AccessError::Internal(error) => {
                MessageError::Repository(error).into()
            }
            _ => MessageError::Forbidden.into(),
        })
}

/// What the support desk is for the caller.
#[utoipa::path(get, tag = "support", operation_id = "get_support_viewer", path = "/support/me", responses((status = 200, body = SupportViewer), (status = 401, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all)]
pub async fn viewer<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
) -> Result<Json<SupportViewer>, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(state.desk.viewer(&caller(&user)).await?))
}

/// Every workspace's support channel, for operators.
#[utoipa::path(get, tag = "support", operation_id = "list_support_channels", path = "/support/channels", responses((status = 200, body = Vec<SupportChannelSummary>), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all)]
pub async fn list<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
) -> Result<Json<Vec<SupportChannelSummary>>, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(state.desk.list(&caller(&user)).await?))
}

/// People of a support channel and whether they are connected, for its members
/// and operators.
#[utoipa::path(get, tag = "support", operation_id = "list_support_participants", path = "/support/channels/{channel_id}/participants", params(SupportChannelPath), responses((status = 200, body = Vec<SupportParticipant>), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all, fields(channel_id = %path.channel_id))]
pub async fn participants<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(path): Path<SupportChannelPath>,
) -> Result<Json<Vec<SupportParticipant>>, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .desk
            .participants(&caller(&user), path.channel_id, chrono::Utc::now())
            .await?,
    ))
}

/// Read a support channel as an operator.
#[utoipa::path(get, tag = "support", operation_id = "list_support_messages", path = "/support/channels/{channel_id}/messages", params(SupportChannelPath, TimelineQuery), responses((status = 200, body = MessagePage), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all, fields(channel_id = %path.channel_id))]
pub async fn timeline<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(path): Path<SupportChannelPath>,
    Query(query): Query<TimelineQuery>,
) -> Result<Json<MessagePage>, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let selection = query.selection()?;
    let channel = state.desk.open(&caller(&user), path.channel_id).await?;
    let receipt = support_receipt::<MessageView>(state.access.as_ref(), &channel).await?;
    Ok(Json(state.messages.timeline(receipt, selection).await?))
}

/// Read a whole thread of a support channel as an operator.
#[utoipa::path(get, tag = "support", operation_id = "get_support_thread", path = "/support/channels/{channel_id}/threads/{root_id}", params(SupportThreadPath), responses((status = 200, body = MessageThread), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all, fields(channel_id = %path.channel_id, root_id = %path.root_id))]
pub async fn thread<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(path): Path<SupportThreadPath>,
) -> Result<Json<MessageThread>, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let channel = state.desk.open(&caller(&user), path.channel_id).await?;
    let receipt = support_receipt::<MessageView>(state.access.as_ref(), &channel).await?;
    Ok(Json(
        state.messages.get_thread(receipt, path.root_id).await?,
    ))
}

/// Answer a support channel. Members see the support user as the author.
#[utoipa::path(post, tag = "support", operation_id = "post_support_reply", path = "/support/channels/{channel_id}/messages", params(SupportChannelPath), request_body = PostMessage, responses((status = 200, body = Message), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all, fields(channel_id = %path.channel_id))]
pub async fn reply<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(path): Path<SupportChannelPath>,
    Json(input): Json<PostMessage>,
) -> Result<Json<Message>, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let channel = state.desk.open(&caller(&user), path.channel_id).await?;
    let receipt = support_receipt::<MessageWrite>(state.access.as_ref(), &channel).await?;
    // The default attribution names no other person, so nothing in the message
    // tells members who is behind support.
    let message = state.messages.post(receipt, input).await?;
    // The reply is already delivered: a failure here must not make the client
    // send it again.
    if let Err(error) = state.desk.record_reply(&channel, message.id).await {
        tracing::error!(?error, message_id = %message.id, "support reply has no recorded author");
    }
    if let Err(error) = state.desk.mark_read(&channel).await {
        tracing::warn!(?error, "could not mark an answered channel read");
    }
    Ok(Json(message))
}

/// Mark a support channel read for the calling operator.
#[utoipa::path(post, tag = "support", operation_id = "mark_support_channel_read", path = "/support/channels/{channel_id}/read", params(SupportChannelPath), responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 500, body = ErrorResponse)))]
#[tracing::instrument(err, skip_all, fields(channel_id = %path.channel_id))]
pub async fn mark_read<R, P, A, Auth>(
    State(state): State<SupportRouterState<R, P, A, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(path): Path<SupportChannelPath>,
) -> Result<StatusCode, SupportHttpError>
where
    R: SupportRepo,
    P: PresenceReader,
    A: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let channel = state.desk.open(&caller(&user), path.channel_id).await?;
    state.desk.mark_read(&channel).await?;
    Ok(StatusCode::NO_CONTENT)
}
