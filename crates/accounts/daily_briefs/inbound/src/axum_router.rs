//! Axum router for the daily brief endpoints.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use daily_briefs_core::{
    models::{DailyBriefError, DailyBriefSettings, DailyBriefState},
    ports::DailyBriefsService,
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    AccountHolderOrInternal, RoxAuthorizationExtractor, RoxAuthorizationState,
};

/// Router state for the daily brief endpoints.
pub struct DailyBriefsRouterState<S, Auth> {
    service: Arc<S>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Auth> Clone for DailyBriefsRouterState<S, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S: DailyBriefsService, Auth> DailyBriefsRouterState<S, Auth> {
    /// Create router state from the shared service and authorization state.
    pub fn new(service: Arc<S>, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service,
            authorization_state,
        }
    }
}

impl<S, Auth> FromRef<DailyBriefsRouterState<S, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &DailyBriefsRouterState<S, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the daily brief router, nested under `/user`.
///
/// Routes:
/// - `GET /daily-brief`: the caller's settings and last shown day.
/// - `PUT /daily-brief`: save the caller's settings.
/// - `POST /daily-brief/shown`: claim a day for opening the brief by itself.
pub fn daily_briefs_router<S, Auth, T>(state: DailyBriefsRouterState<S, Auth>) -> Router<T>
where
    S: DailyBriefsService,
    Auth: RoxAuthorizationService,
    T: Send + Sync + 'static,
{
    Router::new()
        .route(
            "/daily-brief",
            get(get_daily_brief_handler::<S, Auth>).put(put_daily_brief_handler::<S, Auth>),
        )
        .route(
            "/daily-brief/shown",
            post(post_daily_brief_shown_handler::<S, Auth>),
        )
        .with_state(state)
}

/// The day a client wants to open the brief on.
#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DailyBriefShownRequest {
    /// Today's date where the person is.
    pub day: chrono::NaiveDate,
}

/// Whether the client opens the brief.
#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DailyBriefShownResponse {
    /// True for the one client that opens it that day.
    pub claimed: bool,
}

/// The caller's daily brief settings, or the defaults, and the last day the
/// brief opened by itself.
#[utoipa::path(
    get,
    tag = "user",
    operation_id = "get_daily_brief",
    path = "/user/daily-brief",
    responses(
        (status = 200, body = DailyBriefState),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(err, skip_all)]
pub async fn get_daily_brief_handler<S, Auth>(
    State(state): State<DailyBriefsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
) -> Result<Json<DailyBriefState>, DailyBriefsApiError>
where
    S: DailyBriefsService,
    Auth: RoxAuthorizationService,
{
    let brief = state
        .service
        .state(&user.authorization.user.rox_user_id)
        .await?;

    Ok(Json(brief))
}

/// Save the caller's daily brief settings.
#[utoipa::path(
    put,
    tag = "user",
    operation_id = "put_daily_brief",
    path = "/user/daily-brief",
    request_body = DailyBriefSettings,
    responses(
        (status = 200, body = DailyBriefSettings),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn put_daily_brief_handler<S, Auth>(
    State(state): State<DailyBriefsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Json(body): Json<DailyBriefSettings>,
) -> Result<Json<DailyBriefSettings>, DailyBriefsApiError>
where
    S: DailyBriefsService,
    Auth: RoxAuthorizationService,
{
    let settings = state
        .service
        .save(&user.authorization.user.rox_user_id, body)
        .await?;

    Ok(Json(settings))
}

/// Claim a day for opening the caller's brief by itself. One client gets
/// `claimed: true` for a day; the caller's other tabs and devices get false.
#[utoipa::path(
    post,
    tag = "user",
    operation_id = "post_daily_brief_shown",
    path = "/user/daily-brief/shown",
    request_body = DailyBriefShownRequest,
    responses(
        (status = 200, body = DailyBriefShownResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all, fields(day = %body.day))]
pub async fn post_daily_brief_shown_handler<S, Auth>(
    State(state): State<DailyBriefsRouterState<S, Auth>>,
    user: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    Json(body): Json<DailyBriefShownRequest>,
) -> Result<Json<DailyBriefShownResponse>, DailyBriefsApiError>
where
    S: DailyBriefsService,
    Auth: RoxAuthorizationService,
{
    let claimed = state
        .service
        .claim_day(&user.authorization.user.rox_user_id, body.day)
        .await?;

    Ok(Json(DailyBriefShownResponse { claimed }))
}

/// HTTP response mapping for daily brief use-case errors.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct DailyBriefsApiError(#[from] DailyBriefError);

impl IntoResponse for DailyBriefsApiError {
    fn into_response(self) -> axum::response::Response {
        let Self(error) = self;
        let (status_code, message) = match &error {
            DailyBriefError::Invalid(_) => (StatusCode::BAD_REQUEST, error.to_string()),
            DailyBriefError::Internal(_) => {
                tracing::error!(error=?error, "Daily briefs internal server error");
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
