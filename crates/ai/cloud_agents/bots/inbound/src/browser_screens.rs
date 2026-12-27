//! The browsers a personal bot has open: their screen, taking one over, handing
//! it back and closing it.
//!
//! A screen's link lets whoever has it watch, so it is made anew for each
//! request, for the owner in person, and never cached or logged.

#[cfg(test)]
mod test;

use crate::browser_access::{BrowserAccessApiError, caller};
use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use bots_core::{
    browser_access::ports::BrowserAccessRepo,
    browser_screens::{
        BotBrowser, BotBrowserHandBack, BotBrowserScreenMode, BrowserScreenError, BrowserScreens,
    },
    models::BotId,
};
use model_error_response::ErrorResponse;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;

/// State of [`browser_screens_router`].
pub struct BrowserScreensRouterState<Repo, Auth> {
    screens: Arc<BrowserScreens<Repo>>,
    authorization: RoxAuthorizationState<Auth>,
}

impl<Repo, Auth> BrowserScreensRouterState<Repo, Auth> {
    /// Serve `screens` to callers `authorization` admits.
    pub fn new(
        screens: Arc<BrowserScreens<Repo>>,
        authorization: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            screens,
            authorization,
        }
    }
}

impl<Repo, Auth> Clone for BrowserScreensRouterState<Repo, Auth> {
    fn clone(&self) -> Self {
        Self {
            screens: Arc::clone(&self.screens),
            authorization: self.authorization.clone(),
        }
    }
}

impl<Repo, Auth> FromRef<BrowserScreensRouterState<Repo, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &BrowserScreensRouterState<Repo, Auth>) -> Self {
        state.authorization.clone()
    }
}

/// A bot's open browser, under `/bots/{bot_id}/browser`.
pub fn browser_screens_router<Repo, Auth, S>(
    state: BrowserScreensRouterState<Repo, Auth>,
) -> Router<S>
where
    Repo: BrowserAccessRepo,
    Auth: RoxAuthorizationService,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/bots/{bot_id}/browser", get(get_bot_browser::<Repo, Auth>))
        .route(
            "/bots/{bot_id}/browser/sessions/{browser_session_id}",
            delete(close_bot_browser::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/sessions/{browser_session_id}/screen",
            post(open_bot_browser_screen::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/sessions/{browser_session_id}/takeover",
            post(take_over_bot_browser::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/sessions/{browser_session_id}/handback",
            post(hand_back_bot_browser::<Repo, Auth>),
        )
        .with_state(state)
}

/// How to open a browser's screen.
#[derive(Clone, Copy, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenBotBrowserScreen {
    /// Whether to look or also to use it.
    pub mode: BotBrowserScreenMode,
}

/// A link to a browser's live screen. A secret: don't store or log it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotBrowserScreen {
    /// Where the screen is, for a frame.
    pub url: String,
}

/// How the owner gives a browser back.
#[derive(Clone, Copy, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandBackBotBrowser {
    /// Whether they did what was needed.
    pub outcome: BotBrowserHandBack,
}

/// Why a request about an open browser failed.
#[derive(Debug)]
pub struct BrowserScreenApiError(BrowserScreenError);

impl From<BrowserScreenError> for BrowserScreenApiError {
    fn from(error: BrowserScreenError) -> Self {
        Self(error)
    }
}

impl IntoResponse for BrowserScreenApiError {
    fn into_response(self) -> Response {
        let message = self.0.to_string().into();
        let status = match self.0 {
            BrowserScreenError::Access(error) => {
                return BrowserAccessApiError::from(error).into_response();
            }
            BrowserScreenError::NotFound => StatusCode::NOT_FOUND,
            BrowserScreenError::Closed
            | BrowserScreenError::NotTaken
            | BrowserScreenError::Changed
            | BrowserScreenError::PageNotListed
            | BrowserScreenError::Refused => StatusCode::CONFLICT,
            BrowserScreenError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            BrowserScreenError::Internal(error) => {
                tracing::error!(error = ?error, "a bot's browser failed");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(ErrorResponse { message })).into_response()
    }
}

type ApiResult<T> = Result<T, BrowserScreenApiError>;

/// Whether a personal bot can have a browser, and the one it has open.
#[utoipa::path(
    get, tag = "bots", operation_id = "get_bot_browser",
    path = "/bots/{bot_id}/browser",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = BotBrowser),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn get_bot_browser<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserScreensRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<BotBrowser>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.screens.browser(&caller, bot_id).await?))
}

/// Make a new link to the live screen of a personal bot's browser. Using the
/// screen takes a takeover first.
#[utoipa::path(
    post, tag = "bots", operation_id = "open_bot_browser_screen",
    path = "/bots/{bot_id}/browser/sessions/{browser_session_id}/screen",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("browser_session_id" = String, Path, description = "The browser"),
    ),
    request_body = OpenBotBrowserScreen,
    responses(
        (status = 200, body = BotBrowserScreen),
        (status = 403, body = ErrorResponse, description = "Not the person in their own session"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "Closed, or not taken over yet"),
        (status = 503, body = ErrorResponse),
    )
)]
pub async fn open_bot_browser_screen<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserScreensRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, browser_session_id)): Path<(BotId, String)>,
    Json(request): Json<OpenBotBrowserScreen>,
) -> ApiResult<Response> {
    let caller = caller(&user.authorization, &headers);
    let screen = state
        .screens
        .screen(&caller, bot_id, &browser_session_id, request.mode)
        .await?;
    let body = BotBrowserScreen {
        url: screen.into_secret_url(),
    };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response())
}

/// Take a personal bot's browser over. The bot's steps are refused until the
/// owner hands it back. Safe to repeat.
#[utoipa::path(
    post, tag = "bots", operation_id = "take_over_bot_browser",
    path = "/bots/{bot_id}/browser/sessions/{browser_session_id}/takeover",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("browser_session_id" = String, Path, description = "The browser"),
    ),
    responses(
        (status = 204),
        (status = 403, body = ErrorResponse, description = "Not the person in their own session"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "The browser is closed"),
        (status = 503, body = ErrorResponse),
    )
)]
pub async fn take_over_bot_browser<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserScreensRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, browser_session_id)): Path<(BotId, String)>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state
        .screens
        .take_over(&caller, bot_id, &browser_session_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Give a personal bot its browser back. `done` works on a page of a listed
/// site only, and keeps the login there; `cancelled` says the owner won't do
/// what was asked.
#[utoipa::path(
    post, tag = "bots", operation_id = "hand_back_bot_browser",
    path = "/bots/{bot_id}/browser/sessions/{browser_session_id}/handback",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("browser_session_id" = String, Path, description = "The browser"),
    ),
    request_body = HandBackBotBrowser,
    responses(
        (status = 204),
        (status = 403, body = ErrorResponse, description = "Not the person in their own session"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "Not taken over, closed, or on a page off the list"),
        (status = 503, body = ErrorResponse),
    )
)]
pub async fn hand_back_bot_browser<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserScreensRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, browser_session_id)): Path<(BotId, String)>,
    Json(request): Json<HandBackBotBrowser>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state
        .screens
        .hand_back(&caller, bot_id, &browser_session_id, request.outcome)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Close a personal bot's browser. Safe to repeat.
#[utoipa::path(
    delete, tag = "bots", operation_id = "close_bot_browser",
    path = "/bots/{bot_id}/browser/sessions/{browser_session_id}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("browser_session_id" = String, Path, description = "The browser"),
    ),
    responses(
        (status = 204),
        (status = 404, body = ErrorResponse),
        (status = 503, body = ErrorResponse),
    )
)]
pub async fn close_bot_browser<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserScreensRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, browser_session_id)): Path<(BotId, String)>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state
        .screens
        .close(&caller, bot_id, &browser_session_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
