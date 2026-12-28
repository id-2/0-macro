//! Axum router for the team usage endpoint.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use chrono::Utc;
use entity_access_core::{models::MemberTeamRole, ports::EntityAccessService};
use entity_access_inbound::axum_extractors::RoxUserTeamExtractorV2;
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::RoxAuthorizationState;
use team_usage_core::{
    models::{TeamUsage, TeamUsageError},
    ports::TeamUsageService,
};

/// Router state for the team usage endpoint.
pub struct TeamUsageRouterState<S, Eas, Auth> {
    /// Reads usage.
    pub service: Arc<S>,
    /// Finds the caller's team and their role on it.
    pub entity_access_service: Arc<Eas>,
    /// Signs the caller in.
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Eas, Auth> Clone for TeamUsageRouterState<S, Eas, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            entity_access_service: self.entity_access_service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, Eas, Auth> FromRef<TeamUsageRouterState<S, Eas, Auth>> for Arc<Eas> {
    fn from_ref(state: &TeamUsageRouterState<S, Eas, Auth>) -> Self {
        state.entity_access_service.clone()
    }
}

impl<S, Eas, Auth> FromRef<TeamUsageRouterState<S, Eas, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &TeamUsageRouterState<S, Eas, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the router, nested under `/team`: `GET /usage`, for any member.
pub fn team_usage_router<S, Eas, Auth, T>(state: TeamUsageRouterState<S, Eas, Auth>) -> Router<T>
where
    S: TeamUsageService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route("/usage", get(get_team_usage_handler::<S, Eas, Auth>))
        .with_state(state)
}

/// What people on the caller's team used in the last 30 days. Admins and the
/// owner get the whole team, other members only themselves.
#[utoipa::path(
    get,
    tag = "team",
    operation_id = "get_team_usage",
    path = "/team/usage",
    responses(
        (status = 200, body = TeamUsage),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_team_usage_handler<S, Eas, Auth>(
    team: RoxUserTeamExtractorV2<MemberTeamRole, Eas, Auth>,
    State(state): State<TeamUsageRouterState<S, Eas, Auth>>,
) -> Result<Json<TeamUsage>, TeamUsageApiError>
where
    S: TeamUsageService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let usage = state
        .service
        .team_usage(team.entity_access_receipt, Utc::now())
        .await?;

    Ok(Json(usage))
}

/// HTTP response mapping for team usage errors.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct TeamUsageApiError(#[from] TeamUsageError);

impl IntoResponse for TeamUsageApiError {
    fn into_response(self) -> axum::response::Response {
        let Self(error) = self;
        let (status_code, message) = match &error {
            TeamUsageError::NotAPerson => (StatusCode::FORBIDDEN, error.to_string()),
            TeamUsageError::Internal(_) => {
                tracing::error!(error = ?error, "team usage internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal server error".to_string(),
                )
            }
        };

        (
            status_code,
            Json(ErrorResponse {
                message: message.into(),
            }),
        )
            .into_response()
    }
}
