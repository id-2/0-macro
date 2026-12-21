//! Proposals to change personal bots, and pausing and deleting bots.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post},
};
use bots_core::{
    lifecycle::{BotLifecycle, BotPause},
    models::BotId,
    proposals::{
        BotCaller, BotChangeGate, BotProposal, BotProposals, ProposeBotChangeRequest,
        RequestedChange,
    },
};
use model_error_response::ErrorResponse;
use rox_authorization_core::{models::RoxAuthorization, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal, UserOrInternalAuthorization,
    UserOrInternalCaller, is_program_run,
};
use rox_user_id::user_id::RoxUserIdStr;
use serde::Deserialize;
use uuid::Uuid;

use super::{BotPath, BotProposalRefused, BotsHandlerErr};

/// Who a request speaks for. Only a user's own credential, signed for no
/// program, speaks for the user in person; an internal service names the user
/// it works for too.
pub(super) fn bot_caller(
    authorization: &UserOrInternalAuthorization,
    headers: &HeaderMap,
) -> BotCaller {
    let is_user = authorization.caller == UserOrInternalCaller::User;
    if is_user && !is_program_run(authorization.user.attribution(), headers) {
        BotCaller::Owner
    } else {
        BotCaller::Program {
            bot_id: authorization.user.agent_id,
        }
    }
}

/// [`bot_caller`] for a route that admits every principal: a bot's or a
/// harness's credential is a program's.
pub(super) fn principal_caller(authorization: &RoxAuthorization, headers: &HeaderMap) -> BotCaller {
    match authorization {
        RoxAuthorization::User(user) if !is_program_run(user.attribution(), headers) => {
            BotCaller::Owner
        }
        RoxAuthorization::User(user) => BotCaller::Program {
            bot_id: user.agent_id,
        },
        RoxAuthorization::Bot(bot) => BotCaller::Program {
            bot_id: Some(bot.bot_id),
        },
        RoxAuthorization::Harness(_) | RoxAuthorization::Internal(_) => {
            BotCaller::Program { bot_id: None }
        }
    }
}

/// Stop a program's change that the bot's owner has to approve.
pub(super) async fn hold_for_owner<S: BotChangeGate>(
    service: &S,
    user: &RoxUserIdStr<'static>,
    caller: BotCaller,
    change: RequestedChange<'_>,
) -> Result<(), BotsHandlerErr> {
    match service.hold_for_owner(user.clone(), caller, change).await? {
        Some(proposal) => Err(BotsHandlerErr::Proposed(Box::new(proposal))),
        None => Ok(()),
    }
}

/// State for the bot changes router.
pub struct BotChangesRouterState<Auth> {
    proposals: Arc<dyn BotProposals>,
    lifecycle: Arc<dyn BotLifecycle>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<Auth> Clone for BotChangesRouterState<Auth> {
    fn clone(&self) -> Self {
        Self {
            proposals: self.proposals.clone(),
            lifecycle: self.lifecycle.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Auth> BotChangesRouterState<Auth> {
    /// Create a router state.
    pub fn new(
        proposals: Arc<dyn BotProposals>,
        lifecycle: Arc<dyn BotLifecycle>,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            proposals,
            lifecycle,
            authorization_state,
        }
    }
}

impl<Auth> FromRef<BotChangesRouterState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &BotChangesRouterState<Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Proposal path.
#[derive(Debug, Deserialize)]
pub struct ProposalPath {
    /// Proposal id.
    pub proposal_id: Uuid,
}

/// Query for `GET /bots/proposals`.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BotProposalsQuery {
    /// Only what waits in this bot's chat: changes to it, changes its own
    /// programs asked for, and new bots asked for outside any bot's chat.
    pub bot_id: Option<BotId>,
}

/// Create the bot changes router. Merge it with
/// [`bots_router`](super::bots_router), which serves the rest of `/bots`.
pub fn bot_changes_router<Auth, T>(state: BotChangesRouterState<Auth>) -> Router<T>
where
    Auth: RoxAuthorizationService,
    T: Send + Sync,
{
    Router::new()
        .route("/bots/proposals", get(list_bot_proposals_handler::<Auth>))
        .route(
            "/bots/proposals/{proposal_id}/apply",
            post(apply_bot_proposal_handler::<Auth>),
        )
        .route(
            "/bots/proposals/{proposal_id}/reject",
            post(reject_bot_proposal_handler::<Auth>),
        )
        .route(
            "/bots/{bot_id}/proposals",
            post(propose_bot_change_handler::<Auth>),
        )
        .route("/bots/{bot_id}/pause", post(pause_bot_handler::<Auth>))
        .route("/bots/{bot_id}/resume", post(resume_bot_handler::<Auth>))
        .route("/bots/{bot_id}", delete(delete_bot_handler::<Auth>))
        .with_state(state)
}

/// Handler for `GET /bots/proposals`: the changes to the caller's personal bots
/// that wait for them, newest first.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "list_bot_proposals",
    path = "/bots/proposals",
    params(BotProposalsQuery),
    responses(
        (status = 200, body = Vec<BotProposal>),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn list_bot_proposals_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Query(query): Query<BotProposalsQuery>,
) -> Result<Json<Vec<BotProposal>>, BotsHandlerErr> {
    let user = authorization.authorization.user.rox_user_id;
    Ok(Json(state.proposals.pending(user, query.bot_id).await?))
}

/// Handler for `POST /bots/{bot_id}/proposals`: ask the bot's owner to turn a
/// skill or routine on, or to change a routine's priority. Changes to the bot
/// itself become proposals when a program sends them to their own routes.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "propose_bot_change",
    path = "/bots/{bot_id}/proposals",
    params(("bot_id" = BotId, Path, description = "Bot ID")),
    request_body = ProposeBotChangeRequest,
    responses(
        (status = 201, body = BotProposal),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
        (status = 503, body = ErrorResponse),
    )
)]
pub async fn propose_bot_change_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(path): Path<BotPath>,
    Json(request): Json<ProposeBotChangeRequest>,
) -> Result<(StatusCode, Json<BotProposal>), BotsHandlerErr> {
    let user = authorization.authorization.user;
    let proposal = state
        .proposals
        .propose(user.rox_user_id, user.agent_id, path.bot_id, request)
        .await?;
    Ok((StatusCode::CREATED, Json(proposal)))
}

/// Handler for `POST /bots/proposals/{proposal_id}/apply`: make the proposed
/// change. Only the owner in person may.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "apply_bot_proposal",
    path = "/bots/proposals/{proposal_id}/apply",
    params(("proposal_id" = Uuid, Path, description = "Proposal ID")),
    responses(
        (status = 200, body = BotProposal),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "A program cannot answer a proposal"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = BotProposalRefused, description = "The bot changed since, the proposal was answered or ran out, the owner has no room for another bot, or the handle is taken"),
        (status = 500, body = ErrorResponse),
        (status = 503, body = ErrorResponse),
    )
)]
pub async fn apply_bot_proposal_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
    Path(path): Path<ProposalPath>,
) -> Result<Json<BotProposal>, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    Ok(Json(
        state
            .proposals
            .apply(user, caller, path.proposal_id)
            .await?,
    ))
}

/// Handler for `POST /bots/proposals/{proposal_id}/reject`: turn the proposed
/// change down. Only the owner in person may.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "reject_bot_proposal",
    path = "/bots/proposals/{proposal_id}/reject",
    params(("proposal_id" = Uuid, Path, description = "Proposal ID")),
    responses(
        (status = 200, body = BotProposal),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "A program cannot answer a proposal"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = BotProposalRefused, description = "The proposal was applied already"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn reject_bot_proposal_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
    Path(path): Path<ProposalPath>,
) -> Result<Json<BotProposal>, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    Ok(Json(
        state
            .proposals
            .reject(user, caller, path.proposal_id)
            .await?,
    ))
}

/// Handler for `POST /bots/{bot_id}/pause`: stop a personal bot's work and hold
/// its routines. It still answers in its chats. A program may pause a bot too.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "pause_bot",
    path = "/bots/{bot_id}/pause",
    params(("bot_id" = BotId, Path, description = "Bot ID")),
    responses(
        (status = 200, body = BotPause),
        (status = 400, body = ErrorResponse, description = "Not a personal bot"),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
        (status = 503, body = ErrorResponse, description = "Paused, but some of its work may still be stopping; pause it again"),
    )
)]
pub async fn pause_bot_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
    Path(path): Path<BotPath>,
) -> Result<Json<BotPause>, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    Ok(Json(
        state.lifecycle.pause(user, caller, path.bot_id).await?,
    ))
}

/// Handler for `POST /bots/{bot_id}/resume`: let a paused bot work again. Only
/// its owner in person may; runs missed meanwhile are not made up.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "resume_bot",
    path = "/bots/{bot_id}/resume",
    params(("bot_id" = BotId, Path, description = "Bot ID")),
    responses(
        (status = 204),
        (status = 400, body = ErrorResponse, description = "Not a personal bot"),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "A program cannot resume a bot"),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
        (status = 503, body = ErrorResponse, description = "Resumed, but its routines are still on hold; resume it again"),
    )
)]
pub async fn resume_bot_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
    Path(path): Path<BotPath>,
) -> Result<StatusCode, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    state.lifecycle.resume(user, caller, path.bot_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Handler for `DELETE /bots/{bot_id}`. A user's own agent is out of use at
/// once; deleting it again finishes removing what it kept.
#[utoipa::path(
    delete,
    tag = "bots",
    operation_id = "delete_bot",
    path = "/bots/{bot_id}",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID")
    ),
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "A program cannot delete a personal bot"),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
        (status = 503, body = ErrorResponse, description = "Deleted, but some of its data is still being removed; delete it again to finish"),
    )
)]
pub async fn delete_bot_handler<Auth: RoxAuthorizationService>(
    State(state): State<BotChangesRouterState<Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
    Path(path): Path<BotPath>,
) -> Result<StatusCode, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    state.lifecycle.delete(user, caller, path.bot_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
