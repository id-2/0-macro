//! Axum handlers for Team join applications (`team_join_applications`):
//! - `POST /team/applications`
//! - `GET /team/{team_id}/applications`
//! - `POST /team/applications/{id}/approve`
//! - `POST /team/applications/{id}/reject`
//! - `POST /team/applications/{id}/withdraw`

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use entity_access_core::{models::AdminTeamRole, ports::EntityAccessService};
use entity_access_inbound::axum_extractors::RoxUserTeamExtractorV2;
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOrInternal};
use uuid::Uuid;

use teams_core::{
    team_repo::TeamService,
    team_service::applications::{
        ApproveApplicationResult, TeamJoinApplication, TeamJoinApplicationError,
        TeamJoinApplicationService, TeamJoinApplicationStatus,
    },
};

use super::{TeamHttpError, TeamRouterState};

/// Request body for `POST /team/applications`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct SubmitTeamApplicationRequest {
    /// Target team UUID to apply to.
    pub team_id: Uuid,
    /// Optional note from the applicant (at most 500 characters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Query filter for `GET /team/{team_id}/applications`.
#[derive(Debug, Default, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListTeamApplicationsQuery {
    /// Optional lifecycle status filter (`pending`, `approved`, `rejected`, `withdrawn`, `expired`).
    #[serde(default)]
    pub status: Option<TeamJoinApplicationStatus>,
}

/// Response body for `GET /team/{team_id}/applications`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TeamJoinApplicationsResponse {
    /// Matching join applications ordered newest first.
    pub applications: Vec<TeamJoinApplication>,
}

/// Path parameter for `GET /team/{team_id}/applications`.
#[derive(Debug, serde::Deserialize)]
pub struct TeamApplicationsTeamPath {
    /// Target team UUID.
    pub team_id: Uuid,
}

/// Path parameter for `/team/applications/{id}/{approve,reject,withdraw}`.
#[derive(Debug, serde::Deserialize)]
pub struct TeamApplicationIdPath {
    /// Application UUID.
    pub id: Uuid,
}

impl IntoResponse for TeamHttpError<TeamJoinApplicationError> {
    fn into_response(self) -> Response {
        let error = self.0;
        match error {
            TeamJoinApplicationError::TeamNotFound | TeamJoinApplicationError::ApplicationNotFound => (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse {
                    message: error.to_string().into(),
                }),
            )
                .into_response(),
            TeamJoinApplicationError::AlreadyPending
            | TeamJoinApplicationError::AlreadyMember
            | TeamJoinApplicationError::AlreadyInAnotherTeam
            | TeamJoinApplicationError::NotPending(_) => (
                StatusCode::CONFLICT,
                Json(ErrorResponse {
                    message: error.to_string().into(),
                }),
            )
                .into_response(),
            TeamJoinApplicationError::Forbidden(_) => (
                StatusCode::FORBIDDEN,
                Json(ErrorResponse {
                    message: error.to_string().into(),
                }),
            )
                .into_response(),
            TeamJoinApplicationError::InvalidNote(_) => (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    message: error.to_string().into(),
                }),
            )
                .into_response(),
            TeamJoinApplicationError::Storage(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    message: "internal server error".into(),
                }),
            )
                .into_response(),
        }
    }
}

/// Submits a pending Team join application (`POST /team/applications`).
/// Never bills a seat or creates membership.
#[utoipa::path(
    post,
    path = "/team/applications",
    operation_id = "submit_team_join_application",
    request_body = SubmitTeamApplicationRequest,
    responses(
        (status = 201, body = TeamJoinApplication),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn submit_handler<
    T: TeamService<stripe_sdk_types::StripeSdk> + TeamJoinApplicationService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Json(req): Json<SubmitTeamApplicationRequest>,
) -> Result<(StatusCode, Json<TeamJoinApplication>), TeamHttpError<TeamJoinApplicationError>> {
    let application = state
        .service
        .submit_team_join_application(
            &user.authorization.user.macro_user_id,
            req.team_id,
            req.note,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(application)))
}

/// Lists join applications for a team (`GET /team/{team_id}/applications`). Admin/owner only.
#[utoipa::path(
    get,
    path = "/team/{team_id}/applications",
    operation_id = "list_team_join_applications",
    params(
        ("team_id" = Uuid, Path, description = "Team ID"),
        ListTeamApplicationsQuery,
    ),
    responses(
        (status = 200, body = TeamJoinApplicationsResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all)]
pub async fn list_handler<
    T: TeamService<stripe_sdk_types::StripeSdk> + TeamJoinApplicationService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    access: RoxUserTeamExtractorV2<AdminTeamRole, Eas, Auth>,
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    Path(TeamApplicationsTeamPath { team_id }): Path<TeamApplicationsTeamPath>,
    Query(query): Query<ListTeamApplicationsQuery>,
) -> Response {
    if !super::is_expected_team(&access.entity_access_receipt, Some(team_id)) {
        return super::not_current_team_response();
    }
    match state
        .service
        .list_team_join_applications(access.entity_access_receipt, query.status)
        .await
    {
        Ok(applications) => Json(TeamJoinApplicationsResponse { applications }).into_response(),
        Err(error) => TeamHttpError(error).into_response(),
    }
}

/// Approves a pending join application (`POST /team/applications/{id}/approve`). Admin/owner only.
#[utoipa::path(
    post,
    path = "/team/applications/{id}/approve",
    operation_id = "approve_team_join_application",
    params(("id" = Uuid, Path, description = "Application ID")),
    responses(
        (status = 200, body = ApproveApplicationResult),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn approve_handler<
    T: TeamService<stripe_sdk_types::StripeSdk> + TeamJoinApplicationService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    access: RoxUserTeamExtractorV2<AdminTeamRole, Eas, Auth>,
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    Path(TeamApplicationIdPath { id }): Path<TeamApplicationIdPath>,
) -> Result<Json<ApproveApplicationResult>, TeamHttpError<TeamJoinApplicationError>> {
    let result = state
        .service
        .approve_team_join_application(access.entity_access_receipt, id)
        .await?;
    Ok(Json(result))
}

/// Rejects a pending join application (`POST /team/applications/{id}/reject`). Admin/owner only.
#[utoipa::path(
    post,
    path = "/team/applications/{id}/reject",
    operation_id = "reject_team_join_application",
    params(("id" = Uuid, Path, description = "Application ID")),
    responses(
        (status = 200, body = TeamJoinApplication),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn reject_handler<
    T: TeamService<stripe_sdk_types::StripeSdk> + TeamJoinApplicationService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    access: RoxUserTeamExtractorV2<AdminTeamRole, Eas, Auth>,
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    Path(TeamApplicationIdPath { id }): Path<TeamApplicationIdPath>,
) -> Result<Json<TeamJoinApplication>, TeamHttpError<TeamJoinApplicationError>> {
    let application = state
        .service
        .reject_team_join_application(access.entity_access_receipt, id)
        .await?;
    Ok(Json(application))
}

/// Withdraws the caller's own pending join application (`POST /team/applications/{id}/withdraw`).
#[utoipa::path(
    post,
    path = "/team/applications/{id}/withdraw",
    operation_id = "withdraw_team_join_application",
    params(("id" = Uuid, Path, description = "Application ID")),
    responses(
        (status = 200, body = TeamJoinApplication),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    ),
)]
#[tracing::instrument(skip_all, err)]
pub async fn withdraw_handler<
    T: TeamService<stripe_sdk_types::StripeSdk> + TeamJoinApplicationService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<TeamRouterState<T, Eas, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(TeamApplicationIdPath { id }): Path<TeamApplicationIdPath>,
) -> Result<Json<TeamJoinApplication>, TeamHttpError<TeamJoinApplicationError>> {
    let application = state
        .service
        .withdraw_team_join_application(&user.authorization.user.macro_user_id, id)
        .await?;
    Ok(Json(application))
}
