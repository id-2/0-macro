//! Axum router for bot management and channel reach.

mod changes;
mod error;

pub use changes::*;
pub use error::{BotChangeProposed, BotProposalRefused, BotsHandlerErr, PersonalBotRefused};

use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, patch, post, put},
};
use axum_extra::extract::Query;
use bots_core::{
    models::{
        AddChannelBotRequest, Agent, Bot, BotChannel, BotChannelListCaller, BotId, BotOwnerProfile,
        BotToken, ChannelBot, CreateAgentRequest, CreateBotRequest, CreateBotTokenRequest,
        CreateBotTokenResponse, DefaultBotStatus, PatchAgentRequest, PatchBotRequest,
        UpdateAgentRequest,
    },
    ports::{BotError, BotService, DefaultBots},
    proposals::{BotCaller, BotChangeGate, RequestedChange},
};
use model_error_response::ErrorResponse;
use rox_user_id::user_id::RoxUserIdStr;
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;
use {
    entity_access_core::models::EntityAccessReceipt,
    entity_access_core::models::MemberParticipantRole,
    entity_access_core::ports::EntityAccessService,
    entity_access_inbound::axum_extractors::ChannelAccessLevelExtractor,
};
use {
    rox_authorization_core::models::CredentialAttribution,
    rox_authorization_core::models::RoxAuthorization,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::AccountHolderOrInternal, rox_authorization_inbound::AnyPrincipal,
    rox_authorization_inbound::BotOnly, rox_authorization_inbound::NotAccountManager,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState, rox_authorization_inbound::UserOrInternal,
    rox_authorization_inbound::is_program_run,
};

/// State for the bots router.
pub struct BotsRouterState<S, Svc, Auth> {
    service: Arc<S>,
    default_bots: Arc<dyn DefaultBots>,
    access_service: Arc<Svc>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<S, Svc, Auth> Clone for BotsRouterState<S, Svc, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            default_bots: self.default_bots.clone(),
            access_service: self.access_service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<S: BotService, Svc: EntityAccessService, Auth> BotsRouterState<S, Svc, Auth> {
    /// Create a router state.
    pub fn new(
        service: S,
        default_bots: Arc<dyn DefaultBots>,
        access_service: Svc,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            service: Arc::new(service),
            default_bots,
            access_service: Arc::new(access_service),
            authorization_state,
        }
    }
}

impl<S, Svc, Auth> FromRef<BotsRouterState<S, Svc, Auth>> for Arc<Svc> {
    fn from_ref(state: &BotsRouterState<S, Svc, Auth>) -> Self {
        state.access_service.clone()
    }
}

impl<S, Svc, Auth> FromRef<BotsRouterState<S, Svc, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &BotsRouterState<S, Svc, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Bot path.
#[derive(Debug, serde::Deserialize)]
pub struct BotPath {
    /// Bot id.
    pub bot_id: BotId,
}

/// Agent path.
#[derive(Debug, serde::Deserialize)]
pub struct AgentPath {
    /// Agent bot id.
    pub agent_id: BotId,
}

/// Bot token path.
#[derive(Debug, serde::Deserialize)]
pub struct BotTokenPath {
    /// Bot id.
    pub bot_id: BotId,
    /// Token id.
    pub token_id: Uuid,
}

/// Channel path.
#[derive(Debug, serde::Deserialize)]
pub struct ChannelPath {
    /// Channel id.
    pub channel_id: Uuid,
}

/// Channel bot path.
#[derive(Debug, serde::Deserialize)]
pub struct ChannelBotPath {
    /// Channel id.
    pub channel_id: Uuid,
    /// Bot id.
    pub bot_id: BotId,
}

/// Query for `GET /bots/profiles`.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BotOwnerProfilesQuery {
    /// Bot ids. Repeat the key: `?ids=<uuid>&ids=<uuid>`.
    #[param(style = Form, explode)]
    #[serde(default)]
    pub ids: Vec<BotId>,
}

/// Bot channel path.
#[derive(Debug, serde::Deserialize)]
pub struct BotChannelPath {
    /// Bot id.
    pub bot_id: BotId,
    /// Channel id.
    pub channel_id: Uuid,
}

/// Create a bots router.
pub fn bots_router<S, Svc, Auth, T>(state: BotsRouterState<S, Svc, Auth>) -> Router<T>
where
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
    T: Send + Sync,
{
    Router::new()
        .route("/agents", get(list_agents_handler::<S, Svc, Auth>))
        .route("/agents", post(create_agent_handler::<S, Svc, Auth>))
        .route(
            "/agents/{agent_id}",
            put(update_agent_handler::<S, Svc, Auth>).patch(patch_agent_handler::<S, Svc, Auth>),
        )
        .route("/bots", get(list_bots_handler::<S, Svc, Auth>))
        .route("/bots", post(create_bot_handler::<S, Svc, Auth>))
        .route("/bots/me", get(get_self_bot_handler::<S, Svc, Auth>))
        .route(
            "/bots/default",
            post(ensure_default_bot_handler::<S, Svc, Auth>),
        )
        .route(
            "/bots/profiles",
            get(get_bot_owner_profiles_handler::<S, Svc, Auth>),
        )
        .route("/bots/{bot_id}", get(get_bot_handler::<S, Svc, Auth>))
        .route("/bots/{bot_id}", patch(patch_bot_handler::<S, Svc, Auth>))
        .route(
            "/bots/{bot_id}/channels",
            get(list_bot_channels_handler::<S, Svc, Auth>),
        )
        .route(
            "/bots/{bot_id}/channels/{channel_id}",
            delete(remove_bot_channel_handler::<S, Svc, Auth>),
        )
        .route(
            "/bots/{bot_id}/tokens",
            get(list_tokens_handler::<S, Svc, Auth>),
        )
        .route(
            "/bots/{bot_id}/tokens",
            post(create_token_handler::<S, Svc, Auth>),
        )
        .route(
            "/bots/{bot_id}/tokens/{token_id}",
            delete(revoke_token_handler::<S, Svc, Auth>),
        )
        .route(
            "/channels/{channel_id}/bots",
            get(list_channel_bots_handler::<S, Svc, Auth>),
        )
        .route(
            "/channels/{channel_id}/bots",
            post(add_channel_bot_handler::<S, Svc, Auth>),
        )
        .route(
            "/channels/{channel_id}/bots/{bot_id}",
            delete(remove_channel_bot_handler::<S, Svc, Auth>),
        )
        .with_state(state)
}

/// Handler for `POST /agents`.
#[utoipa::path(
    post,
    tag = "agents",
    operation_id = "create_agent",
    path = "/agents",
    request_body = CreateAgentRequest,
    responses(
        (status = 201, body = Agent),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = BotChangeProposed, description = "A program asked to change a personal bot: nothing changed, and the change waits for the bot's owner"),
        (status = 409, body = PersonalBotRefused, description = "The caller has no room for another personal bot, or its handle is taken"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn create_agent_handler<
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, NotAccountManager<UserOrInternal>>,
    headers: HeaderMap,
    Json(req): Json<CreateAgentRequest>,
) -> Result<(StatusCode, Json<Agent>), BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    let change = RequestedChange::CreateAgent(&req);
    hold_for_owner(state.service.as_ref(), &user, caller, change).await?;
    let agent = state.service.create_agent(user, req).await?;
    Ok((StatusCode::CREATED, Json(agent)))
}

/// Handler for `GET /agents`.
#[utoipa::path(
    get,
    tag = "agents",
    operation_id = "list_agents",
    path = "/agents",
    responses(
        (status = 200, body = Vec<Agent>),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn list_agents_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
) -> Result<Json<Vec<Agent>>, BotsHandlerErr> {
    Ok(Json(
        state
            .service
            .list_agents(authorization.authorization.user.rox_user_id)
            .await?,
    ))
}

/// Handler for `PUT /agents/{agent_id}`.
#[utoipa::path(
    put,
    tag = "agents",
    operation_id = "update_agent",
    path = "/agents/{agent_id}",
    params(
        ("agent_id" = BotId, Path, description = "Agent bot ID")
    ),
    request_body = UpdateAgentRequest,
    responses(
        (status = 200, body = Agent),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = BotChangeProposed, description = "A program asked to change a personal bot: nothing changed, and the change waits for the bot's owner"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "A personal bot rule refuses the change: the limit, or a handle that is taken"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn update_agent_handler<
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, NotAccountManager<UserOrInternal>>,
    headers: HeaderMap,
    Path(path): Path<AgentPath>,
    Json(req): Json<UpdateAgentRequest>,
) -> Result<Json<Agent>, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    let change = RequestedChange::Replace(path.agent_id, &req);
    hold_for_owner(state.service.as_ref(), &user, caller, change).await?;
    Ok(Json(
        state.service.update_agent(user, path.agent_id, req).await?,
    ))
}

/// Handler for `PATCH /agents/{agent_id}`: change only the settings the body
/// names, keeping every other one, as the `ConfigureAgent` tool does.
#[utoipa::path(
    patch,
    tag = "agents",
    operation_id = "patch_agent",
    path = "/agents/{agent_id}",
    params(
        ("agent_id" = BotId, Path, description = "Agent bot ID")
    ),
    request_body = PatchAgentRequest,
    responses(
        (status = 200, body = Agent),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = BotChangeProposed, description = "A program asked to change a personal bot: nothing changed, and the change waits for the bot's owner"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "A personal bot rule refuses the change: the limit, or a handle that is taken"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn patch_agent_handler<
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, NotAccountManager<UserOrInternal>>,
    headers: HeaderMap,
    Path(path): Path<AgentPath>,
    Json(req): Json<PatchAgentRequest>,
) -> Result<Json<Agent>, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    let change = RequestedChange::Configure(path.agent_id, &req);
    hold_for_owner(state.service.as_ref(), &user, caller, change).await?;
    Ok(Json(
        state.service.patch_agent(user, path.agent_id, req).await?,
    ))
}

fn caller_from_receipt(
    receipt: &EntityAccessReceipt<MemberParticipantRole>,
) -> Result<RoxUserIdStr<'static>, BotsHandlerErr> {
    receipt
        .get_authenticated_user()
        .cloned()
        .map_err(|_| BotsHandlerErr::BadRequest("authenticated user required"))
}

/// Handler for `POST /bots`.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "create_bot",
    path = "/bots",
    request_body = CreateBotRequest,
    responses(
        (status = 201, body = Bot),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = BotChangeProposed, description = "A program asked to change a personal bot: nothing changed, and the change waits for the bot's owner"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn create_bot_handler<
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, NotAccountManager<UserOrInternal>>,
    headers: HeaderMap,
    Json(req): Json<CreateBotRequest>,
) -> Result<(StatusCode, Json<Bot>), BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    let change = RequestedChange::CreateBot(&req);
    hold_for_owner(state.service.as_ref(), &user, caller, change).await?;
    let bot = state.service.create_bot(user, req).await?;
    Ok((StatusCode::CREATED, Json(bot)))
}

/// Handler for `GET /bots`: the bots the caller can manage.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "list_bots",
    path = "/bots",
    responses(
        (status = 200, body = Vec<Bot>),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn list_bots_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
) -> Result<Json<Vec<Bot>>, BotsHandlerErr> {
    Ok(Json(
        state
            .service
            .list_bots(authorization.authorization.user.rox_user_id)
            .await?,
    ))
}

/// Handler for `GET /bots/me`.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "get_self_bot",
    path = "/bots/me",
    responses(
        (status = 200, body = Bot),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn get_self_bot_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, BotOnly>,
) -> Result<Json<Bot>, BotsHandlerErr> {
    Ok(Json(
        state
            .service
            .get_self(authorization.authorization.bot_id)
            .await?,
    ))
}

/// Handler for `POST /bots/default`: make sure the caller was given their
/// default personal bot, with a pinned direct chat. Safe to repeat; call it
/// again while the state is `creating`.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "ensure_default_bot",
    path = "/bots/default",
    responses(
        (status = 200, body = DefaultBotStatus),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "A program cannot create the default bot"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn ensure_default_bot_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
) -> Result<Json<DefaultBotStatus>, BotsHandlerErr> {
    if bot_caller(&authorization.authorization, &headers) != BotCaller::Owner {
        return Err(BotsHandlerErr::Forbidden(
            "Only a person opening the app is given their first bot.",
        ));
    }
    Ok(Json(
        state
            .default_bots
            .ensure_default_bot(authorization.authorization.user.rox_user_id)
            .await?,
    ))
}

/// Handler for `GET /bots/profiles`.
///
/// Returns display fields and the sponsor for each requested bot. Not a
/// manageability check: any authenticated user or internal caller may look up
/// ids they already have.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "get_bot_owner_profiles",
    path = "/bots/profiles",
    params(BotOwnerProfilesQuery),
    responses(
        (status = 200, body = Vec<BotOwnerProfile>),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn get_bot_owner_profiles_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    _authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Query(query): Query<BotOwnerProfilesQuery>,
) -> Result<Json<Vec<BotOwnerProfile>>, BotsHandlerErr> {
    Ok(Json(state.service.get_owner_profiles(&query.ids).await?))
}

/// Handler for `GET /bots/{bot_id}`.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "get_bot",
    path = "/bots/{bot_id}",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID")
    ),
    responses(
        (status = 200, body = Bot),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn get_bot_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(path): Path<BotPath>,
) -> Result<Json<Bot>, BotsHandlerErr> {
    Ok(Json(
        state
            .service
            .get_bot(authorization.authorization.user.rox_user_id, path.bot_id)
            .await?,
    ))
}

/// Handler for `PATCH /bots/{bot_id}`.
#[utoipa::path(
    patch,
    tag = "bots",
    operation_id = "patch_bot",
    path = "/bots/{bot_id}",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID")
    ),
    request_body = PatchBotRequest,
    responses(
        (status = 200, body = Bot),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = BotChangeProposed, description = "A program asked to change a personal bot: nothing changed, and the change waits for the bot's owner"),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "A personal bot rule refuses the change: the limit, or a handle that is taken"),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn patch_bot_handler<
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    headers: HeaderMap,
    Path(path): Path<BotPath>,
    Json(req): Json<PatchBotRequest>,
) -> Result<Json<Bot>, BotsHandlerErr> {
    let caller = bot_caller(&authorization.authorization, &headers);
    let user = authorization.authorization.user.rox_user_id;
    let change = RequestedChange::Profile(path.bot_id, &req);
    hold_for_owner(state.service.as_ref(), &user, caller, change).await?;
    Ok(Json(state.service.patch_bot(user, path.bot_id, req).await?))
}

/// Handler for `POST /bots/{bot_id}/tokens`.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "create_bot_token",
    path = "/bots/{bot_id}/tokens",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID")
    ),
    request_body = CreateBotTokenRequest,
    responses(
        (status = 201, body = CreateBotTokenResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn create_token_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, AccountHolderOrInternal>,
    headers: HeaderMap,
    Path(path): Path<BotPath>,
    Json(req): Json<CreateBotTokenRequest>,
) -> Result<(StatusCode, Json<CreateBotTokenResponse>), BotsHandlerErr> {
    if refuses_program_mint(authorization.authorization.user.attribution(), &headers) {
        return Err(BotsHandlerErr::Forbidden(PROGRAM_MINT_REFUSAL));
    }
    let token = state
        .service
        .create_token(
            authorization.authorization.user.rox_user_id,
            path.bot_id,
            req,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(token)))
}

/// Why an agent's program may not mint a bot token: the response carries the
/// secret, which would reach the model.
pub(crate) const PROGRAM_MINT_REFUSAL: &str = "An agent's program cannot mint a bot token: its secret would reach you. In an agent session, present execution.views.present({widgets: [{type: 'botCredential', botId}]}); the user mints the token on that card and sees the secret, which never reaches you. Elsewhere, tell the user to mint it in the bot's settings.";

/// Whether a request that would return a new bot token's secret must be
/// refused because a program made it ([`is_program_run`]): its signed agent
/// or routine claims, which re-minting an API token keeps, or the code-mode
/// runtime's header. A person mints from the card or bot settings.
pub(crate) fn refuses_program_mint(
    attribution: CredentialAttribution,
    headers: &HeaderMap,
) -> bool {
    let refused = is_program_run(attribution, headers);
    if refused {
        tracing::warn!(?attribution, "refused a bot token mint from a program");
    }
    refused
}

/// Handler for `GET /bots/{bot_id}/tokens`.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "list_bot_tokens",
    path = "/bots/{bot_id}/tokens",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID")
    ),
    responses(
        (status = 200, body = Vec<BotToken>),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn list_tokens_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(path): Path<BotPath>,
) -> Result<Json<Vec<BotToken>>, BotsHandlerErr> {
    Ok(Json(
        state
            .service
            .list_tokens(authorization.authorization.user.rox_user_id, path.bot_id)
            .await?,
    ))
}

/// Handler for `DELETE /bots/{bot_id}/tokens/{token_id}`.
#[utoipa::path(
    delete,
    tag = "bots",
    operation_id = "revoke_bot_token",
    path = "/bots/{bot_id}/tokens/{token_id}",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID"),
        ("token_id" = Uuid, Path, description = "Token ID")
    ),
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn revoke_token_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(path): Path<BotTokenPath>,
) -> Result<StatusCode, BotsHandlerErr> {
    state
        .service
        .revoke_token(
            authorization.authorization.user.rox_user_id,
            path.bot_id,
            path.token_id,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Handler for `GET /bots/{bot_id}/channels`.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "list_bot_channels",
    path = "/bots/{bot_id}/channels",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID")
    ),
    responses(
        (status = 200, body = Vec<BotChannel>),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn list_bot_channels_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    Path(path): Path<BotPath>,
) -> Result<Json<Vec<BotChannel>>, BotsHandlerErr> {
    let caller = match authorization.authorization {
        RoxAuthorization::User(user) => BotChannelListCaller::User(user.rox_user_id),
        RoxAuthorization::Bot(bot) => BotChannelListCaller::Bot(bot.bot_id),
        RoxAuthorization::Harness(_) => {
            return Err(BotsHandlerErr::Bot(BotError::Unauthorized));
        }
        RoxAuthorization::Internal(_) => BotChannelListCaller::Internal,
    };
    Ok(Json(
        state.service.list_bot_channels(caller, path.bot_id).await?,
    ))
}

/// Handler for `DELETE /bots/{bot_id}/channels/{channel_id}`.
#[utoipa::path(
    delete,
    tag = "bots",
    operation_id = "remove_bot_from_channel_by_bot",
    path = "/bots/{bot_id}/channels/{channel_id}",
    params(
        ("bot_id" = BotId, Path, description = "Bot ID"),
        ("channel_id" = Uuid, Path, description = "Channel ID")
    ),
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn remove_bot_channel_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    authorization: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(path): Path<BotChannelPath>,
) -> Result<StatusCode, BotsHandlerErr> {
    state
        .service
        .remove_bot_from_channel(
            authorization.authorization.user.rox_user_id,
            path.channel_id,
            path.bot_id,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Handler for `GET /channels/{channel_id}/bots`.
#[utoipa::path(
    get,
    tag = "bots",
    operation_id = "list_channel_bots",
    path = "/channels/{channel_id}/bots",
    params(
        ("channel_id" = Uuid, Path, description = "Channel ID")
    ),
    responses(
        (status = 200, body = Vec<ChannelBot>),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn list_channel_bots_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    _access: ChannelAccessLevelExtractor<MemberParticipantRole, Svc, Auth>,
    Path(path): Path<ChannelPath>,
) -> Result<Json<Vec<ChannelBot>>, BotsHandlerErr> {
    Ok(Json(
        state.service.list_channel_bots(path.channel_id).await?,
    ))
}

/// Handler for `POST /channels/{channel_id}/bots`.
#[utoipa::path(
    post,
    tag = "bots",
    operation_id = "add_channel_bot",
    path = "/channels/{channel_id}/bots",
    params(
        ("channel_id" = Uuid, Path, description = "Channel ID")
    ),
    request_body = AddChannelBotRequest,
    responses(
        (status = 204),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = BotChangeProposed, description = "A program asked to change a personal bot: nothing changed, and the change waits for the bot's owner"),
        (status = 404, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
pub async fn add_channel_bot_handler<
    S: BotService + BotChangeGate,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    access: ChannelAccessLevelExtractor<MemberParticipantRole, Svc, Auth>,
    // The channel receipt drops who sent the request.
    authorization: RoxAuthorizationExtractor<Auth, AnyPrincipal>,
    headers: HeaderMap,
    Path(path): Path<ChannelPath>,
    Json(req): Json<AddChannelBotRequest>,
) -> Result<StatusCode, BotsHandlerErr> {
    // Without a user the service refuses the request itself.
    if let Ok(user) = access.entity_access_receipt.get_authenticated_user() {
        let caller = principal_caller(&authorization.authorization, &headers);
        let change = RequestedChange::JoinChannel(req.bot_id, path.channel_id);
        hold_for_owner(state.service.as_ref(), user, caller, change).await?;
    }
    state
        .service
        .add_bot_to_channel(access.entity_access_receipt, req.bot_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_channel_bot_handler<
    S: BotService,
    Svc: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    State(state): State<BotsRouterState<S, Svc, Auth>>,
    access: ChannelAccessLevelExtractor<MemberParticipantRole, Svc, Auth>,
    Path(path): Path<ChannelBotPath>,
) -> Result<StatusCode, BotsHandlerErr> {
    let caller = caller_from_receipt(&access.entity_access_receipt)?;
    state
        .service
        .remove_bot_from_channel(caller, path.channel_id, path.bot_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
