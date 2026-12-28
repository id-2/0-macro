//! Axum routers for the personal and team Home layout endpoints.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, put},
};
use entity_access_core::{
    models::{AdminTeamRole, MemberTeamRole},
    ports::EntityAccessService,
};
use entity_access_inbound::axum_extractors::{
    OptionalMacroUserTeamExtractorV2, RoxUserTeamExtractorV2,
};
use home_layouts_core::{
    models::{ApplicableHomeLayouts, HomeLayout, HomeLayoutError},
    ports::HomeLayoutsService,
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    AccountHolderOrInternal, RoxAuthorizationExtractor, RoxAuthorizationState,
};

/// Router state for the Home layout endpoints.
pub struct HomeLayoutsRouterState<S, Eas, Auth> {
    service: Arc<S>,
    entity_access_service: Arc<Eas>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Eas, Auth> Clone for HomeLayoutsRouterState<S, Eas, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            entity_access_service: self.entity_access_service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S: HomeLayoutsService, Eas, Auth> HomeLayoutsRouterState<S, Eas, Auth> {
    /// Create router state from shared services and authorization state.
    pub fn new(
        service: Arc<S>,
        entity_access_service: Arc<Eas>,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            service,
            entity_access_service,
            authorization_state,
        }
    }
}

impl<S, Eas, Auth> FromRef<HomeLayoutsRouterState<S, Eas, Auth>> for Arc<Eas> {
    fn from_ref(state: &HomeLayoutsRouterState<S, Eas, Auth>) -> Self {
        state.entity_access_service.clone()
    }
}

impl<S, Eas, Auth> FromRef<HomeLayoutsRouterState<S, Eas, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &HomeLayoutsRouterState<S, Eas, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the router for a person's own layout, nested under `/user`.
///
/// Routes:
/// - `GET /home-layout`: every layout that can apply to the caller.
/// - `PUT /home-layout`: save the caller's own layout.
/// - `DELETE /home-layout`: drop it, so the default applies again.
pub fn personal_home_layout_router<S, Eas, Auth, T>(
    state: HomeLayoutsRouterState<S, Eas, Auth>,
) -> Router<T>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/home-layout",
            get(get_home_layouts_handler::<S, Eas, Auth>)
                .put(put_personal_home_layout_handler::<S, Eas, Auth>)
                .delete(delete_personal_home_layout_handler::<S, Eas, Auth>),
        )
        .with_state(state)
}

/// Build the router for a team's default layout, nested under `/team`.
///
/// Routes, for the team's admins and owner:
/// - `PUT /home-layout`: set the default.
/// - `DELETE /home-layout`: drop it.
pub fn team_home_layout_router<S, Eas, Auth, T>(
    state: HomeLayoutsRouterState<S, Eas, Auth>,
) -> Router<T>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/home-layout",
            put(put_team_home_layout_handler::<S, Eas, Auth>)
                .delete(delete_team_home_layout_handler::<S, Eas, Auth>),
        )
        .with_state(state)
}

/// Every Home layout that can apply to the caller: their own, their team's
/// default and the installation's.
#[utoipa::path(
    get,
    tag = "user",
    operation_id = "get_home_layouts",
    path = "/user/home-layout",
    responses(
        (status = 200, body = ApplicableHomeLayouts),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_home_layouts_handler<S, Eas, Auth>(
    State(state): State<HomeLayoutsRouterState<S, Eas, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    team: OptionalMacroUserTeamExtractorV2<MemberTeamRole, Eas, Auth>,
) -> Result<Json<ApplicableHomeLayouts>, HomeLayoutsApiError>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let layouts = state
        .service
        .applicable(
            &user.authorization.user.rox_user_id,
            team.entity_access_receipt,
        )
        .await?;

    Ok(Json(layouts))
}

/// Save the caller's own Home layout.
#[utoipa::path(
    put,
    tag = "user",
    operation_id = "put_personal_home_layout",
    path = "/user/home-layout",
    request_body = HomeLayout,
    responses(
        (status = 200, body = HomeLayout),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn put_personal_home_layout_handler<S, Eas, Auth>(
    State(state): State<HomeLayoutsRouterState<S, Eas, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Json(body): Json<HomeLayout>,
) -> Result<Json<HomeLayout>, HomeLayoutsApiError>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let layout = state
        .service
        .save_personal(user.authorization.user.rox_user_id, body)
        .await?;

    Ok(Json(layout))
}

/// Drop the caller's own Home layout. One that is already gone succeeds.
#[utoipa::path(
    delete,
    tag = "user",
    operation_id = "delete_personal_home_layout",
    path = "/user/home-layout",
    responses(
        (status = 204, description = "The default applies again"),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_personal_home_layout_handler<S, Eas, Auth>(
    State(state): State<HomeLayoutsRouterState<S, Eas, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
) -> Result<StatusCode, HomeLayoutsApiError>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    state
        .service
        .reset_personal(user.authorization.user.rox_user_id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Set the Home layout that members of the caller's team start with. Members
/// who saved their own keep it. Requires a team Admin or Owner.
#[utoipa::path(
    put,
    tag = "team",
    operation_id = "put_team_home_layout",
    path = "/team/home-layout",
    request_body = HomeLayout,
    responses(
        (status = 200, body = HomeLayout),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn put_team_home_layout_handler<S, Eas, Auth>(
    team: RoxUserTeamExtractorV2<AdminTeamRole, Eas, Auth>,
    State(state): State<HomeLayoutsRouterState<S, Eas, Auth>>,
    Json(body): Json<HomeLayout>,
) -> Result<Json<HomeLayout>, HomeLayoutsApiError>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    let layout = state
        .service
        .save_team(team.entity_access_receipt, body)
        .await?;

    Ok(Json(layout))
}

/// Drop the team's default Home layout. Requires a team Admin or Owner.
#[utoipa::path(
    delete,
    tag = "team",
    operation_id = "delete_team_home_layout",
    path = "/team/home-layout",
    responses(
        (status = 204, description = "The team has no default"),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn delete_team_home_layout_handler<S, Eas, Auth>(
    team: RoxUserTeamExtractorV2<AdminTeamRole, Eas, Auth>,
    State(state): State<HomeLayoutsRouterState<S, Eas, Auth>>,
) -> Result<StatusCode, HomeLayoutsApiError>
where
    S: HomeLayoutsService,
    Eas: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    state.service.reset_team(team.entity_access_receipt).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// HTTP response mapping for Home layout use-case errors.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct HomeLayoutsApiError(#[from] HomeLayoutError);

impl IntoResponse for HomeLayoutsApiError {
    fn into_response(self) -> axum::response::Response {
        let Self(error) = self;
        let (status_code, message) = match &error {
            HomeLayoutError::Invalid(_) => (StatusCode::BAD_REQUEST, error.to_string()),
            HomeLayoutError::Internal(_) => {
                tracing::error!(error=?error, "Home layouts internal server error");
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
