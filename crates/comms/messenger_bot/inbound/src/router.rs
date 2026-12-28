//! The caller's own messenger bots, under `/messenger-bots`: connecting,
//! disconnecting and the chats to add. Added chats are served by
//! `/external-chats`.

use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::StatusCode,
    routing::{get, post},
};
use external_chat_core::models::ExternalChatProvider;
use external_chat_inbound::router::{ApiError, PeopleOnly, authority, no_store, refuse_programs};
use messenger_bot_core::{
    bot::ConnectFields,
    models::{BotAccount, BotChat, BotsView},
    service::BotService,
};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

/// Capabilities supplied by DSS.
pub struct MessengerBotRouterState<Auth> {
    /// Use cases.
    pub service: Arc<BotService>,
    /// Standard authentication provider.
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<Auth> Clone for MessengerBotRouterState<Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Auth> FromRef<MessengerBotRouterState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &MessengerBotRouterState<Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// What the owner entered to connect their bot.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = MessengerBotConnect)]
pub struct Connect {
    /// Values by field name, as `GET /messenger-bots` lists the fields. A
    /// token is sealed at once and never returned.
    pub fields: BTreeMap<String, String>,
}

/// The connection the owner deliberately ends.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = MessengerBotDisconnect)]
pub struct Disconnect {
    /// Fences a retry against a later reconnect.
    pub generation: i64,
}

/// The routes under `/messenger-bots`.
pub fn messenger_bot_router<Auth, S>(state: MessengerBotRouterState<Auth>) -> Router<S>
where
    Auth: RoxAuthorizationService,
    S: Send + Sync + 'static,
{
    // A token gives lasting access to the bot, so only a person hands it over.
    let people_only = axum::middleware::from_fn_with_state(
        PeopleOnly {
            authorization: state.authorization_state.clone(),
            refusal: "An agent's program cannot connect a messenger bot. Tell the user to connect it themselves in Rox, under External.",
        },
        refuse_programs::<Auth>,
    );
    no_store(
        Router::new()
            .route("/", get(bots::<Auth>))
            .route(
                "/{provider}/connect",
                post(connect::<Auth>).layer(people_only),
            )
            .route("/{provider}/disconnect", post(disconnect::<Auth>))
            .route("/{provider}/chats", get(chats::<Auth>)),
    )
    .with_state(state)
}

/// The messengers that are on, what each allows, and the caller's bots.
#[utoipa::path(get, path = "/messenger-bots", operation_id = "messenger_bots", responses((status = 200, body = BotsView)))]
pub async fn bots<Auth: RoxAuthorizationService>(
    State(state): State<MessengerBotRouterState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
) -> Result<Json<BotsView>, ApiError> {
    Ok(Json(
        state.service.bots(&auth.authorization.rox_user_id).await?,
    ))
}

/// Check the caller's bot with its messenger and connect it.
#[utoipa::path(post, path = "/messenger-bots/{provider}/connect", operation_id = "messenger_bot_connect", params(("provider" = ExternalChatProvider, Path)), request_body = Connect, responses((status = 200, body = BotAccount)))]
pub async fn connect<Auth: RoxAuthorizationService>(
    State(state): State<MessengerBotRouterState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(provider): Path<ExternalChatProvider>,
    Json(body): Json<Connect>,
) -> Result<Json<BotAccount>, ApiError> {
    Ok(Json(
        state
            .service
            .connect(
                &auth.authorization.rox_user_id,
                provider,
                &ConnectFields::new(body.fields),
                authority(&auth.authorization),
            )
            .await?,
    ))
}

/// Forget the bot's token and stop reading. Added chats and their messages
/// stay; the token itself is revoked at the messenger.
#[utoipa::path(post, path = "/messenger-bots/{provider}/disconnect", operation_id = "messenger_bot_disconnect", params(("provider" = ExternalChatProvider, Path)), request_body = Disconnect, responses((status = 204)))]
pub async fn disconnect<Auth: RoxAuthorizationService>(
    State(state): State<MessengerBotRouterState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(provider): Path<ExternalChatProvider>,
    Json(body): Json<Disconnect>,
) -> Result<StatusCode, ApiError> {
    state
        .service
        .disconnect(
            &auth.authorization.rox_user_id,
            provider,
            body.generation,
            authority(&auth.authorization),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The chats the caller's connected bot is in.
#[utoipa::path(get, path = "/messenger-bots/{provider}/chats", operation_id = "messenger_bot_chats", params(("provider" = ExternalChatProvider, Path)), responses((status = 200, body = Vec<BotChat>)))]
pub async fn chats<Auth: RoxAuthorizationService>(
    State(state): State<MessengerBotRouterState<Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    Path(provider): Path<ExternalChatProvider>,
) -> Result<Json<Vec<BotChat>>, ApiError> {
    Ok(Json(
        state
            .service
            .chats(&auth.authorization.rox_user_id, provider)
            .await?,
    ))
}
