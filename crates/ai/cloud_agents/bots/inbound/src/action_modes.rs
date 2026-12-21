//! What the owner of a personal bot sees and chooses about its actions.
//!
//! Anything that lets a bot do more, takes a grant back or approves a request
//! needs the person in their own session. A program acting for them, their
//! bots included, may read all of it, make a mode stricter and decline.

#[cfg(test)]
mod test;

use ai_toolset::action_policy::{ActionMode, ActionType};
use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use bots_core::action_modes::{
    ActionModes, ActionModesError,
    models::{ActionGrant, ActionModeSetting, ActionRequest, Caller, ExternalAction},
    ports::ActionModesRepo,
};
use bots_core::models::BotId;
use model_error_response::ErrorResponse;
use rox_authorization_core::{models::RoxUserAuthentication, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly, is_program_run,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;
use uuid::Uuid;

/// How many external actions one read returns.
const EXTERNAL_ACTIONS_LISTED: u16 = 200;

/// State of [`action_modes_router`].
pub struct ActionModesRouterState<Repo, Auth> {
    modes: Arc<ActionModes<Repo>>,
    authorization: RoxAuthorizationState<Auth>,
}

impl<Repo, Auth> ActionModesRouterState<Repo, Auth> {
    /// Serve `modes` to callers `authorization` admits.
    pub fn new(modes: Arc<ActionModes<Repo>>, authorization: RoxAuthorizationState<Auth>) -> Self {
        Self {
            modes,
            authorization,
        }
    }
}

impl<Repo, Auth> Clone for ActionModesRouterState<Repo, Auth> {
    fn clone(&self) -> Self {
        Self {
            modes: Arc::clone(&self.modes),
            authorization: self.authorization.clone(),
        }
    }
}

impl<Repo, Auth> FromRef<ActionModesRouterState<Repo, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &ActionModesRouterState<Repo, Auth>) -> Self {
        state.authorization.clone()
    }
}

/// The owner's view of a bot's permissions, under `/bots/{bot_id}`.
pub fn action_modes_router<Repo, Auth, S>(state: ActionModesRouterState<Repo, Auth>) -> Router<S>
where
    Repo: ActionModesRepo,
    Auth: RoxAuthorizationService,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/bots/{bot_id}/action-modes",
            get(list_bot_action_modes::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/action-modes/{action_type}",
            put(set_bot_action_mode::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/action-grants",
            get(list_bot_action_grants::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/action-grants/{grant_id}",
            delete(revoke_bot_action_grant::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/action-requests",
            get(list_bot_action_requests::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/action-requests/{request_id}",
            post(answer_bot_action_request::<Repo, Auth>),
        )
        .route(
            "/bots/{bot_id}/external-actions",
            get(list_bot_external_actions::<Repo, Auth>),
        )
        .with_state(state)
}

/// Why a request about a bot's permissions failed.
#[derive(Debug)]
pub struct ActionModesApiError(ActionModesError);

impl From<ActionModesError> for ActionModesApiError {
    fn from(error: ActionModesError) -> Self {
        Self(error)
    }
}

impl IntoResponse for ActionModesApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            ActionModesError::NotFound => StatusCode::NOT_FOUND,
            ActionModesError::PersonOnly => StatusCode::FORBIDDEN,
            ActionModesError::AlreadyAnswered => StatusCode::CONFLICT,
            ActionModesError::Expired => StatusCode::GONE,
            ActionModesError::Internal(error) => {
                tracing::error!(error = ?error, "a bot's action modes failed");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let message = self.0.to_string().into();
        (status, Json(ErrorResponse { message })).into_response()
    }
}

type ApiResult<T> = Result<T, ActionModesApiError>;

/// Who is calling. Only a person's own session is the person: a key or a token
/// may be in a program's hands.
fn caller(user: &RoxUserAuthentication, headers: &HeaderMap) -> Caller {
    Caller {
        user: user.rox_user_id.clone(),
        is_program: !user.is_human_session() || is_program_run(user.attribution(), headers),
    }
}

/// A bot's mode for one type of action.
#[derive(Debug, Deserialize)]
pub struct ActionModePath {
    /// The bot.
    pub bot_id: BotId,
    /// The type of action.
    pub action_type: ActionType,
}

/// The mode to use from now on.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetActionModeRequest {
    /// The mode.
    pub mode: ActionMode,
}

/// The owner's answer to a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActionRequestAnswer {
    /// Let exactly this happen, once.
    Approve,
    /// Don't.
    Deny,
}

/// Body answering a request.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnswerActionRequest {
    /// The answer.
    pub answer: ActionRequestAnswer,
}

/// The mode of every type of action of a personal bot.
#[utoipa::path(
    get, tag = "bots", operation_id = "list_bot_action_modes", path = "/bots/{bot_id}/action-modes",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = Vec<ActionModeSetting>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn list_bot_action_modes<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<Vec<ActionModeSetting>>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.modes.modes(&caller, bot_id).await?))
}

/// Choose what a personal bot does about one type of action, from its next
/// action on. Choosing `do_it` for email, messages or the calendar lets it
/// reach the owner's own addresses without asking.
#[utoipa::path(
    put, tag = "bots", operation_id = "set_bot_action_mode",
    path = "/bots/{bot_id}/action-modes/{action_type}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("action_type" = ActionType, Path, description = "The type of action"),
    ),
    request_body = SetActionModeRequest,
    responses(
        (status = 204),
        (status = 403, body = ErrorResponse, description = "A program asked for a looser mode"),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn set_bot_action_mode<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(path): Path<ActionModePath>,
    Json(body): Json<SetActionModeRequest>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    let setting = ActionModeSetting {
        action_type: path.action_type,
        mode: body.mode,
    };
    state.modes.set_mode(&caller, path.bot_id, setting).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The standing permissions a personal bot and its automations have.
#[utoipa::path(
    get, tag = "bots", operation_id = "list_bot_action_grants",
    path = "/bots/{bot_id}/action-grants",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = Vec<ActionGrant>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn list_bot_action_grants<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<Vec<ActionGrant>>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.modes.grants(&caller, bot_id).await?))
}

/// Take a standing permission back, from the bot's next action on.
#[utoipa::path(
    delete, tag = "bots", operation_id = "revoke_bot_action_grant",
    path = "/bots/{bot_id}/action-grants/{grant_id}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("grant_id" = Uuid, Path, description = "The permission"),
    ),
    responses(
        (status = 204),
        (status = 403, body = ErrorResponse, description = "Not the person in their own session"),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn revoke_bot_action_grant<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, grant_id)): Path<(BotId, Uuid)>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    state.modes.revoke_grant(&caller, bot_id, grant_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a personal bot waits for its owner to approve.
#[utoipa::path(
    get, tag = "bots", operation_id = "list_bot_action_requests",
    path = "/bots/{bot_id}/action-requests",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = Vec<ActionRequest>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn list_bot_action_requests<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<Vec<ActionRequest>>> {
    let caller = caller(&user.authorization, &headers);
    Ok(Json(state.modes.open_requests(&caller, bot_id).await?))
}

/// Answer what a personal bot asked. An approval is good for exactly the
/// content shown, one time, and for 24 hours from when the bot asked.
#[utoipa::path(
    post, tag = "bots", operation_id = "answer_bot_action_request",
    path = "/bots/{bot_id}/action-requests/{request_id}",
    params(
        ("bot_id" = Uuid, Path, description = "The personal bot"),
        ("request_id" = Uuid, Path, description = "The request"),
    ),
    request_body = AnswerActionRequest,
    responses(
        (status = 204),
        (status = 403, body = ErrorResponse, description = "A program tried to approve"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "Already answered"),
        (status = 410, body = ErrorResponse, description = "Expired; nothing was done"),
    )
)]
pub async fn answer_bot_action_request<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path((bot_id, request_id)): Path<(BotId, Uuid)>,
    Json(body): Json<AnswerActionRequest>,
) -> ApiResult<StatusCode> {
    let caller = caller(&user.authorization, &headers);
    let approve = body.answer == ActionRequestAnswer::Approve;
    state
        .modes
        .answer_request(&caller, bot_id, request_id, approve)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a personal bot did outside its owner's workspace, newest first, with
/// the permission or approval that allowed each.
#[utoipa::path(
    get, tag = "bots", operation_id = "list_bot_external_actions",
    path = "/bots/{bot_id}/external-actions",
    params(("bot_id" = Uuid, Path, description = "The personal bot")),
    responses(
        (status = 200, body = Vec<ExternalAction>),
        (status = 404, body = ErrorResponse),
    )
)]
pub async fn list_bot_external_actions<Repo: ActionModesRepo, Auth: RoxAuthorizationService>(
    State(state): State<ActionModesRouterState<Repo, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(bot_id): Path<BotId>,
) -> ApiResult<Json<Vec<ExternalAction>>> {
    let caller = caller(&user.authorization, &headers);
    let actions = state
        .modes
        .external_actions(&caller, bot_id, EXTERNAL_ACTIONS_LISTED)
        .await?;
    Ok(Json(actions))
}
