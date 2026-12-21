//! Axum handler and router for `POST /public/invites/exchange` (`rox-one-web` contract).
//!
//! Never joins a team or bills a seat; validates the invite link and exchanges
//! it for a single-use opaque 15-minute `intentToken` without logging raw codes.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};

use super::TeamHttpError;
use teams_core::team_service::invite_link_v2::{
    ExchangeInviteRequest, ExchangeInviteResponse, InviteExchangeError, InviteExchangeService,
};

/// JSON error payload returned by `POST /public/invites/exchange`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct InviteExchangeErrorResponse {
    /// Stable machine-readable error code (`invalid`, `handle_mismatch`, `revoked`, `expired`).
    pub code: String,
    /// Human-readable diagnostic message.
    pub message: String,
}

impl IntoResponse for TeamHttpError<InviteExchangeError> {
    fn into_response(self) -> Response {
        let error = self.0;
        let status = match &error {
            InviteExchangeError::Invalid(_) => StatusCode::BAD_REQUEST,
            InviteExchangeError::NotFound => StatusCode::NOT_FOUND,
            InviteExchangeError::HandleMismatch => StatusCode::FORBIDDEN,
            InviteExchangeError::Revoked => StatusCode::GONE,
            InviteExchangeError::Expired => StatusCode::CONFLICT,
            InviteExchangeError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let message = match &error {
            InviteExchangeError::Internal(_) => "internal server error".to_owned(),
            other => other.to_string(),
        };
        (
            status,
            Json(InviteExchangeErrorResponse {
                code: error.code().to_owned(),
                message,
            }),
        )
            .into_response()
    }
}

/// Router state for public invite link exchange endpoints.
pub struct PublicInvitesRouterState<S> {
    /// Service validating invite links and minting single-use opaque intent tokens.
    pub service: Arc<S>,
}

impl<S> Clone for PublicInvitesRouterState<S> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
        }
    }
}

/// Exchanges a v2 (`https://rox.one/@handle/join/<code>`) or legacy
/// (`/app/team-invite?link=<code>`) invite link for a single-use opaque
/// 15-minute `intentToken`. Never logs the raw invite code and never joins a team.
#[utoipa::path(
    post,
    path = "/public/invites/exchange",
    operation_id = "exchange_public_invite",
    request_body = ExchangeInviteRequest,
    responses(
        (status = 200, body = ExchangeInviteResponse),
        (status = 400, body = InviteExchangeErrorResponse, description = "Invalid format or payload"),
        (status = 403, body = InviteExchangeErrorResponse, description = "Handle does not match team"),
        (status = 404, body = InviteExchangeErrorResponse, description = "Unknown invite code"),
        (status = 409, body = InviteExchangeErrorResponse, description = "Invite expired or max uses reached"),
        (status = 410, body = InviteExchangeErrorResponse, description = "Invite link was revoked"),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn exchange_handler<S: InviteExchangeService>(
    State(state): State<PublicInvitesRouterState<S>>,
    Json(req): Json<ExchangeInviteRequest>,
) -> Result<Json<ExchangeInviteResponse>, TeamHttpError<InviteExchangeError>> {
    let response = state.service.exchange_invite_to_intent(req).await?;
    Ok(Json(response))
}

/// Router exposing `/invites/exchange` for nesting under `/public`.
pub fn public_invites_router<S, State>(state: PublicInvitesRouterState<S>) -> Router<State>
where
    S: InviteExchangeService,
    State: Send + Sync + 'static,
{
    Router::new()
        .route("/invites/exchange", post(exchange_handler::<S>))
        .with_state(state)
}

/// Router exposing the full `/public/invites/exchange` path for direct `.merge(...)`.
pub fn public_invites_full_router<S, State>(state: PublicInvitesRouterState<S>) -> Router<State>
where
    S: InviteExchangeService,
    State: Send + Sync + 'static,
{
    Router::new()
        .route("/public/invites/exchange", post(exchange_handler::<S>))
        .with_state(state)
}
