//! Axum router for a team's consumption over a period.

#[cfg(test)]
mod test;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{NaiveDate, Utc};
use entity_access_core::{models::OwnerTeamRole, ports::EntityAccessService};
use entity_access_inbound::axum_extractors::RoxUserTeamExtractorV2;
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly, is_in_person,
};
use serde::Deserialize;
use team_usage_core::{
    ports::TeamConsumptionService,
    report::{InvalidPeriod, ReportPeriod, TeamConsumption, TeamConsumptionError},
};

/// Router state for the team consumption endpoint.
pub struct TeamConsumptionRouterState<S, Eas, Auth> {
    /// Reads consumption.
    pub service: Arc<S>,
    /// Finds the caller's team and their role on it.
    pub entity_access_service: Arc<Eas>,
    /// Signs the caller in.
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Eas, Auth> Clone for TeamConsumptionRouterState<S, Eas, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            entity_access_service: self.entity_access_service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S, Eas, Auth> FromRef<TeamConsumptionRouterState<S, Eas, Auth>> for Arc<Eas> {
    fn from_ref(state: &TeamConsumptionRouterState<S, Eas, Auth>) -> Self {
        state.entity_access_service.clone()
    }
}

impl<S, Eas, Auth> FromRef<TeamConsumptionRouterState<S, Eas, Auth>>
    for RoxAuthorizationState<Auth>
{
    fn from_ref(state: &TeamConsumptionRouterState<S, Eas, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the router, nested under `/team`: `GET /consumption`, for the owner.
pub fn team_consumption_router<S, Eas, Auth, T>(
    state: TeamConsumptionRouterState<S, Eas, Auth>,
) -> Router<T>
where
    S: TeamConsumptionService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/consumption",
            get(get_team_consumption_handler::<S, Eas, Auth>),
        )
        .with_state(state)
}

/// The days to add up, in UTC, both included. At most 366.
#[derive(Debug, Clone, Copy, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsumptionPeriod {
    /// The first day, such as `2026-12-01`.
    from: NaiveDate,
    /// The last day, such as `2026-12-31`.
    to: NaiveDate,
}

/// What each person on the caller's own team consumed, by day and by
/// resource, with cost at model prices. Only the team's owner, signed in
/// themselves, gets it: it names people and what was spent on each.
#[utoipa::path(
    get,
    tag = "team",
    operation_id = "get_team_consumption",
    path = "/team/consumption",
    params(ConsumptionPeriod),
    responses(
        (status = 200, body = TeamConsumption),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
        (status = 503, body = ErrorResponse, description = "The period is too long to add up in time"),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_team_consumption_handler<S, Eas, Auth>(
    authorization: RoxAuthorizationExtractor<Auth, UserOnly>,
    team: RoxUserTeamExtractorV2<OwnerTeamRole, Eas, Auth>,
    State(state): State<TeamConsumptionRouterState<S, Eas, Auth>>,
    Query(period): Query<ConsumptionPeriod>,
    headers: HeaderMap,
) -> Result<Response, TeamConsumptionApiError>
where
    S: TeamConsumptionService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    if !is_in_person(&authorization.authorization, &headers) {
        return Err(TeamConsumptionApiError::NotInPerson);
    }
    let now = Utc::now();
    let period = ReportPeriod::new(period.from, period.to, now)?;
    let report = state
        .service
        .team_consumption(team.entity_access_receipt, period, now)
        .await?;

    let mut response = Json(report).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// HTTP response mapping for team consumption errors.
#[derive(Debug, thiserror::Error)]
pub enum TeamConsumptionApiError {
    /// An agent, an API key or another program asked.
    #[error("only the team's owner, signed in themselves, can see what people consumed")]
    NotInPerson,
    /// The period can't be reported on.
    #[error(transparent)]
    Period(#[from] InvalidPeriod),
    /// The service failed.
    #[error(transparent)]
    Service(#[from] TeamConsumptionError),
}

impl IntoResponse for TeamConsumptionApiError {
    fn into_response(self) -> Response {
        let (status_code, message) = match &self {
            Self::NotInPerson => (StatusCode::FORBIDDEN, self.to_string()),
            Self::Period(_) => (StatusCode::BAD_REQUEST, self.to_string()),
            Self::Service(TeamConsumptionError::TooSlow) => {
                (StatusCode::SERVICE_UNAVAILABLE, self.to_string())
            }
            Self::Service(error @ TeamConsumptionError::Internal(_)) => {
                tracing::error!(error = ?error, "team consumption internal server error");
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
