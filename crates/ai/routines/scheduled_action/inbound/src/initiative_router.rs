//! Whether a user's bot looks for things to propose on its own, over HTTP.

use axum::extract::{FromRef, Path, State, rejection::JsonRejection};
use axum::routing::get;
use axum::{Json, Router};
use bots_core::models::BotId;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal};
use rox_uuid::Uuid;
use scheduled_action_core::initiative::{Initiative, InitiativeSettings};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::axum_router::{ScheduledActionApiError, requester};

#[cfg(test)]
mod test;

/// What the initiative routes run on.
pub struct InitiativeRouterState<Auth> {
    /// The bots' settings.
    pub settings: InitiativeSettings,
    /// Who asks.
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<Auth> Clone for InitiativeRouterState<Auth> {
    fn clone(&self) -> Self {
        Self {
            settings: self.settings.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Auth> FromRef<InitiativeRouterState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &InitiativeRouterState<Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// The routes that read and set it.
pub fn initiative_router<Auth, St>(state: InitiativeRouterState<Auth>) -> Router<St>
where
    Auth: RoxAuthorizationService,
    St: Send + Sync,
{
    Router::new()
        .route(
            "/scheduled-actions/initiative/bots/{bot_id}",
            get(get_initiative::<Auth>).put(set_initiative::<Auth>),
        )
        .with_state(state)
}

/// Turns a bot's initiative on or off.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInitiative {
    /// Whether the bot looks for things to propose.
    pub enabled: bool,
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/initiative/bots/{bot_id}",
    tag = "scheduled actions",
    operation_id = "get_bot_initiative",
    params(("bot_id" = String, Path, description = "ID of one of the user's personal bots")),
    responses(
        (status = 200, body = Initiative),
        (status = 401, body = String),
        (status = 404, body = String, description = "No such bot"),
    )
)]
/// Whether one of the user's bots looks through their services each working
/// morning and proposes things in its chat.
pub async fn get_initiative<Auth>(
    State(state): State<InitiativeRouterState<Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Initiative>, ScheduledActionApiError>
where
    Auth: RoxAuthorizationService,
{
    let initiative = state
        .settings
        .get(
            &user.authorization.user.rox_user_id,
            BotId::new_from_uuid(bot_id),
        )
        .await?;
    Ok(Json(initiative))
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/initiative/bots/{bot_id}",
    tag = "scheduled actions",
    operation_id = "set_bot_initiative",
    params(("bot_id" = String, Path, description = "ID of one of the user's personal bots")),
    request_body = SetInitiative,
    responses(
        (status = 200, body = Initiative),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String, description = "A program asked to turn it on; only the owner may"),
        (status = 404, body = String, description = "No such bot"),
    )
)]
/// Let one of the user's bots look for things to propose, or stop it.
pub async fn set_initiative<Auth>(
    State(state): State<InitiativeRouterState<Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(bot_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    body: Result<Json<SetInitiative>, JsonRejection>,
) -> Result<Json<Initiative>, ScheduledActionApiError>
where
    Auth: RoxAuthorizationService,
{
    let Json(change) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let initiative = state
        .settings
        .set(
            requester(Some(&user.authorization), &headers),
            &user.authorization.user.rox_user_id,
            BotId::new_from_uuid(bot_id),
            change.enabled,
        )
        .await?;
    Ok(Json(initiative))
}
