//! The sites a personal bot's browser may visit, and its logins there, as the
//! owner sees them.
//!
//! Adding a site and saying that the owner watches need the person in their
//! own session. A program acting for them, the bot included, may read the
//! lists, take a site off and revoke a login. No route returns a login itself.

#[cfg(test)]
mod test;

use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, put},
};
use bots_core::{
    action_modes::models::Caller,
    browser_access::{
        BrowserAccess, BrowserAccessError,
        models::{BotLogin, BotSite},
        ports::BrowserAccessRepo,
    },
    models::BotId,
};
use model_error_response::ErrorResponse;
use rox_authorization_core::{models::RoxUserAuthentication, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly, is_program_run,
};
use std::sync::Arc;

/// State of [`browser_access_router`].
pub struct BrowserAccessRouterState<Repo, Auth> {
    access: Arc<BrowserAccess<Repo>>,
    authorization: RoxAuthorizationState<Auth>,
}

impl<Repo, Auth> BrowserAccessRouterState<Repo, Auth> {
    /// Serve `access` to callers `authorization` admits.
    pub fn new(
        access: Arc<BrowserAccess<Repo>>,
        authorization: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            access,
            authorization,
        }
    }
}

impl<Repo, Auth> Clone for BrowserAccessRouterState<Repo, Auth> {
    fn clone(&self) -> Self {
        Self {
            access: Arc::clone(&self.access),
            authorization: self.authorization.clone(),
        }
    }
}

impl<Repo, Auth> FromRef<BrowserAccessRouterState<Repo, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &BrowserAccessRouterState<Repo, Auth>) -> Self {
        state.authorization.clone()
    }
}

/// The owner's view of a bot's browser, under `/bots/{bot_id}/browser`.
pub fn browser_access_router<Repo, Auth, S>(
    state: BrowserAccessRouterState<Repo, Auth>,
) -> Router<S>
where
    Repo: BrowserAccessRepo,
    Auth: RoxAuthorizationService,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/bots/{bot_id}/browser/sites",
            get(list_bot_browser_sites::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/sites/{site}",
            put(add_bot_browser_site::<Repo, Auth>).delete(remove_bot_browser_site::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/logins",
            get(list_bot_browser_logins::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/logins/{site}",
            delete(revoke_bot_browser_login::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/browser/sessions/{browser_session_id}/presence",
            put(record_bot_browser_presence::<Repo, Auth>),
        )
        .with_state(state)
}

/// Why a request about a bot's browser failed.
#[derive(Debug)]
pub struct BrowserAccessApiError(BrowserAccessError);

impl From<BrowserAccessError> for BrowserAccessApiError {
    fn from(error: BrowserAccessError) -> Self {
        Self(error)
    }
}

impl IntoResponse for BrowserAccessApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            BrowserAccessError::NotFound => StatusCode::NOT_FOUND,
            BrowserAccessError::InvalidSite(_)
            | BrowserAccessError::RoxSite
            | BrowserAccessError::TooManySites => StatusCode::BAD_REQUEST,
            BrowserAccessError::PersonOnly
            | BrowserAccessError::NotAllowed
            | BrowserAccessError::Paused
            | BrowserAccessError::AccessChanged
            | BrowserAccessError::OwnerAway => StatusCode::FORBIDDEN,
            BrowserAccessError::Internal(error) => {
                tracing::error!(error = ?error, "a bot's browser access failed");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let message = self.0.to_string().into();
        (status, Json(ErrorResponse { message })).into_response()
    }
}

type ApiResult<T> = Result<T, BrowserAccessApiError>;

/// Who is calling. Only a person's own session is the person: a key or a token
/// may be in a program's hands.
fn caller(user: &RoxUserAuthentication, headers: &HeaderMap) -> Caller {
    Caller {
        user: user.rox_user_id.clone(),
        is_program: !user.is_human_session() || is_program_run(user.attribution(), headers),
    }
}

/// The sites a personal bot's browser may visit.
#[utoipa::path(
    get, tag = "bots", operation_id = "list_bot_browser_sites",
    path = "/bots/{bot_id}/browser/sites",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = Vec<BotSite>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn list_bot_browser_sites<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserAccessRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<Vec<BotSite>>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.access.sites(&caller, bot_id).await?))
}

/// Let a personal bot's browser visit a site and everything under it, from the
/// next browser it opens. Safe to repeat.
#[utoipa::path(
    put, tag = "bots", operation_id = "add_bot_browser_site",
    path = "/bots/{bot_id}/browser/sites/{site}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("site" = String, Path, description = "The site's domain name, in its ASCII form"),
    ),
    responses(
        (status = 200, body = BotSite),
        (status = 400, body = ErrorResponse, description = "Not a website, Rox itself, or one too many"),
        (status = 403, body = ErrorResponse, description = "Not the person in their own session"),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn add_bot_browser_site<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserAccessRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, site)): Path<(BotId, String)>,
) -> ApiResult<Json<BotSite>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.access.add_site(&caller, bot_id, &site).await?))
}

/// Take a site off a personal bot's list and forget its login there. A browser
/// the bot has open stops before its next step.
#[utoipa::path(
    delete, tag = "bots", operation_id = "remove_bot_browser_site",
    path = "/bots/{bot_id}/browser/sites/{site}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("site" = String, Path, description = "The site"),
    ),
    responses(
        (status = 204),
        (status = 400, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn remove_bot_browser_site<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserAccessRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, site)): Path<(BotId, String)>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state.access.remove_site(&caller, bot_id, &site).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The sites a personal bot is signed in to, and until when.
#[utoipa::path(
    get, tag = "bots", operation_id = "list_bot_browser_logins",
    path = "/bots/{bot_id}/browser/logins",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = Vec<BotLogin>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn list_bot_browser_logins<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserAccessRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<Vec<BotLogin>>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.access.logins(&caller, bot_id).await?))
}

/// Forget a personal bot's login for a site. A browser the bot has open stops
/// before its next step. The site itself is not told, so signing out of every
/// device there also ends what it remembers.
#[utoipa::path(
    delete, tag = "bots", operation_id = "revoke_bot_browser_login",
    path = "/bots/{bot_id}/browser/logins/{site}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("site" = String, Path, description = "The site"),
    ),
    responses(
        (status = 204),
        (status = 400, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn revoke_bot_browser_login<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserAccessRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, site)): Path<(BotId, String)>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state.access.revoke_login(&caller, bot_id, &site).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Say that the owner has the screen of a bot's browser open. The app repeats
/// it while they do; a minute after the last time they no longer count as
/// watching.
#[utoipa::path(
    put, tag = "bots", operation_id = "record_bot_browser_presence",
    path = "/bots/{bot_id}/browser/sessions/{browser_session_id}/presence",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("browser_session_id" = String, Path, description = "The browser on the screen"),
    ),
    responses(
        (status = 204),
        (status = 403, body = ErrorResponse, description = "Not the person in their own session"),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn record_bot_browser_presence<Repo: BrowserAccessRepo, Auth: RoxAuthorizationService>(
    State(state): State<BrowserAccessRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, browser_session_id)): Path<(BotId, String)>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state
        .access
        .owner_watches(&caller, bot_id, &browser_session_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
