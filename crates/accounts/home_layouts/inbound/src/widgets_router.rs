//! Axum router for a person's own Home widget settings.

#[cfg(test)]
mod test;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::StatusCode,
    routing::{get, post},
};
use home_layouts_core::{
    ports::HomeWidgetsService,
    widgets::{HomeSurfaceReport, HomeWidgetSettings, HomeWidgetSettingsPatch, HomeWidgets},
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    AccountHolderOrInternal, RoxAuthorizationExtractor, RoxAuthorizationState,
};

use crate::axum_router::HomeLayoutsApiError;

/// Router state for the Home widget settings endpoints.
pub struct HomeWidgetsRouterState<S, Auth> {
    service: Arc<S>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Auth> Clone for HomeWidgetsRouterState<S, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S: HomeWidgetsService, Auth> HomeWidgetsRouterState<S, Auth> {
    /// Create router state from the shared service and authorization state.
    pub fn new(service: Arc<S>, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service,
            authorization_state,
        }
    }
}

impl<S, Auth> FromRef<HomeWidgetsRouterState<S, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &HomeWidgetsRouterState<S, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the router for a person's widget settings, nested under `/user`.
///
/// Routes:
/// - `GET /home-widgets`: the settings and what is remembered about their use.
/// - `PATCH /home-widgets`: change the settings.
/// - `POST /home-widgets/report`: what one surface saw.
pub fn home_widgets_router<S, Auth, T>(state: HomeWidgetsRouterState<S, Auth>) -> Router<T>
where
    S: HomeWidgetsService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/home-widgets",
            get(get_home_widgets_handler::<S, Auth>).patch(patch_home_widgets_handler::<S, Auth>),
        )
        .route(
            "/home-widgets/report",
            post(report_home_widgets_handler::<S, Auth>),
        )
        .with_state(state)
}

/// The caller's Home widget settings, and what is remembered about their use.
#[utoipa::path(
    get,
    tag = "user",
    operation_id = "get_home_widgets",
    path = "/user/home-widgets",
    responses(
        (status = 200, body = HomeWidgets),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_home_widgets_handler<S, Auth>(
    State(state): State<HomeWidgetsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
) -> Result<Json<HomeWidgets>, HomeLayoutsApiError>
where
    S: HomeWidgetsService,
    Auth: RoxAuthorizationService,
{
    let widgets = state
        .service
        .read(&user.authorization.user.rox_user_id)
        .await?;

    Ok(Json(widgets))
}

/// Change the caller's Home widget settings. What the body leaves out stays.
/// Turning a tracking choice off deletes what it had collected.
#[utoipa::path(
    patch,
    tag = "user",
    operation_id = "patch_home_widgets",
    path = "/user/home-widgets",
    request_body = HomeWidgetSettingsPatch,
    responses(
        (status = 200, body = HomeWidgetSettings),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn patch_home_widgets_handler<S, Auth>(
    State(state): State<HomeWidgetsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Json(body): Json<HomeWidgetSettingsPatch>,
) -> Result<Json<HomeWidgetSettings>, HomeLayoutsApiError>
where
    S: HomeWidgetsService,
    Auth: RoxAuthorizationService,
{
    let settings = state
        .service
        .change(&user.authorization.user.rox_user_id, body)
        .await?;

    Ok(Json(settings))
}

/// Take what one of the caller's surfaces saw: which widgets it shows, in
/// what order and state. Action counts and the workspace are kept only when
/// the caller lets them be.
#[utoipa::path(
    post,
    tag = "user",
    operation_id = "report_home_widgets",
    path = "/user/home-widgets/report",
    request_body = HomeSurfaceReport,
    responses(
        (status = 204, description = "Taken"),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn report_home_widgets_handler<S, Auth>(
    State(state): State<HomeWidgetsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Json(body): Json<HomeSurfaceReport>,
) -> Result<StatusCode, HomeLayoutsApiError>
where
    S: HomeWidgetsService,
    Auth: RoxAuthorizationService,
{
    state
        .service
        .record(&user.authorization.user.rox_user_id, body)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
