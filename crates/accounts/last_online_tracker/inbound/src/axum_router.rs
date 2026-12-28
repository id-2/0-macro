//! The route a team's members read each other's presence from.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use entity_access_core::{models::MemberTeamRole, ports::EntityAccessService};
use entity_access_inbound::axum_extractors::RoxUserTeamExtractorV2;
use last_online_tracker_core::team_presence::{
    TeamPresence, TeamPresenceError, TeamPresenceService,
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::RoxAuthorizationState;

/// Router state for the team presence route.
pub struct TeamPresenceRouterState<S, Eas, Auth> {
    /// Reads presence.
    pub service: Arc<S>,
    /// Finds the caller's team and their role on it.
    pub entity_access_service: Arc<Eas>,
    /// Signs the caller in.
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Eas, Auth> Clone for TeamPresenceRouterState<S, Eas, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            entity_access_service: self.entity_access_service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, Eas, Auth> FromRef<TeamPresenceRouterState<S, Eas, Auth>> for Arc<Eas> {
    fn from_ref(state: &TeamPresenceRouterState<S, Eas, Auth>) -> Self {
        state.entity_access_service.clone()
    }
}

impl<S, Eas, Auth> FromRef<TeamPresenceRouterState<S, Eas, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &TeamPresenceRouterState<S, Eas, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the router: `GET /team/presence`, for any member of a team.
pub fn team_presence_router<S, Eas, Auth, T>(
    state: TeamPresenceRouterState<S, Eas, Auth>,
) -> Router<T>
where
    S: TeamPresenceService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
    T: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/team/presence",
            get(get_team_presence_handler::<S, Eas, Auth>),
        )
        .with_state(state)
}

/// Who on the caller's team is online, and when the others were last seen.
#[utoipa::path(
    get,
    operation_id = "get_team_presence",
    path = "/team/presence",
    responses(
        (status = 200, body = TeamPresence),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_team_presence_handler<S, Eas, Auth>(
    team: RoxUserTeamExtractorV2<MemberTeamRole, Eas, Auth>,
    State(state): State<TeamPresenceRouterState<S, Eas, Auth>>,
) -> Result<Json<TeamPresence>, TeamPresenceApiError>
where
    S: TeamPresenceService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    Ok(Json(
        state
            .service
            .team_presence(team.entity_access_receipt)
            .await?,
    ))
}

/// HTTP response for a failed read.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct TeamPresenceApiError(#[from] TeamPresenceError);

impl IntoResponse for TeamPresenceApiError {
    fn into_response(self) -> axum::response::Response {
        tracing::error!(error = ?self.0, "team presence failed");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                message: "internal server error".into(),
            }),
        )
            .into_response()
    }
}
