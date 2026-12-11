pub(crate) mod eml;
pub(crate) mod get;
pub(crate) mod labels;

use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use axum_extra::extract::Cached;
use email::inbound::axum::{
    api_types::SendMessageRequest,
    axum_impls::{EmailLinkExtractor, MultiEmailLinkExtractor},
};
use macro_authorization::{MacroAuthorizationExtractor, UserOrInternal};
use uuid::Uuid;

use crate::api::context::{ApiContext, AuthorizationService, EmailSvc};

pub fn router(_state: ApiContext) -> Router<ApiContext> {
    // Every route resolves its own inbox — send via EmailLinkExtractor, label
    // batch from the messages, and the reads union across the caller's inboxes —
    // so none carry the single-inbox X-Email-Link-Id middleware.
    Router::new()
        .route("/", post(send_message_handler))
        .route("/labels", patch(labels::handler))
        .route("/batch", post(get::batch_handler))
        .route("/{id}", get(get::handler))
        .route("/{id}/eml", get(eml::handler))
}

#[derive(Debug, thiserror::Error)]
enum SendMessageRouteError {
    #[error(transparent)]
    RoxSender(#[from] crate::api::email::inbound::InboundEmailError),
    #[error(transparent)]
    Send(#[from] email::inbound::axum::send_router::SendMessageError),
}

impl IntoResponse for SendMessageRouteError {
    fn into_response(self) -> Response {
        match self {
            Self::RoxSender(error) => error.into_response(),
            Self::Send(error) => error.into_response(),
        }
    }
}

#[tracing::instrument(err, skip(ctx, headers, link, accessible_inboxes, authorization, body))]
async fn send_message_handler(
    State(ctx): State<ApiContext>,
    Cached(EmailLinkExtractor(link, link_marker)): Cached<
        EmailLinkExtractor<EmailSvc, AuthorizationService>,
    >,
    Cached(MultiEmailLinkExtractor(accessible_inboxes, multi_marker)): Cached<
        MultiEmailLinkExtractor<EmailSvc, AuthorizationService>,
    >,
    Cached(authorization): Cached<
        MacroAuthorizationExtractor<AuthorizationService, UserOrInternal>,
    >,
    headers: HeaderMap,
    Json(body): Json<SendMessageRequest>,
) -> Result<Response, SendMessageRouteError> {
    let requested_from = body
        .message
        .from
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let effective_from = requested_from.unwrap_or(link.email_address.0.as_ref());
    let macro_user_uuid =
        Uuid::parse_str(&authorization.authorization.user.user_context.fusion_user_id).ok();
    ctx.rox_inbound
        .verify_outbound_sender_if_rox(
            authorization.authorization.user.macro_user_id.as_ref(),
            macro_user_uuid,
            effective_from,
        )
        .await?;

    let response =
        email::inbound::axum::send_router::send_message_handler::<EmailSvc, AuthorizationService>(
            State(ctx.email_service),
            Cached(EmailLinkExtractor(link, link_marker)),
            Cached(MultiEmailLinkExtractor(accessible_inboxes, multi_marker)),
            Cached(authorization),
            headers,
            Json(body),
        )
        .await?;

    Ok(response.into_response())
}
