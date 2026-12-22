//! A user's daily limit for their bots over HTTP: today's spend and caps,
//! changing a bot's caps, and what an automation's runs cost.

use std::sync::Arc;

use ai_admission::bot_limit::{
    BotCapsChange, DEFAULT_RUN_CAP_MICROS, LimitDay, LimitLevel, LimitSource, RunCosts,
};
use axum::extract::{FromRef, Path, State, rejection::JsonRejection};
use axum::routing::{get, put};
use axum::{Json, Router};
use bots_core::models::BotId;
use chrono::{DateTime, Utc};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal};
use rox_uuid::Uuid;
use scheduled_action_core::bot_limits::BotLimitKeeper;
use scheduled_action_core::models::Requester;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::axum_router::{ScheduledActionApiError, requester};

#[cfg(test)]
mod test;

pub struct BotLimitRouterState<Auth> {
    pub limits: Arc<BotLimitKeeper>,
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<Auth> Clone for BotLimitRouterState<Auth> {
    fn clone(&self) -> Self {
        Self {
            limits: Arc::clone(&self.limits),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Auth> FromRef<BotLimitRouterState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &BotLimitRouterState<Auth>) -> Self {
        state.authorization_state.clone()
    }
}

pub fn bot_limit_router<Auth, St>(state: BotLimitRouterState<Auth>) -> Router<St>
where
    Auth: RoxAuthorizationService,
    St: Send + Sync,
{
    Router::new()
        .route("/scheduled-actions/bot-limit", get(bot_limit::<Auth>))
        .route(
            "/scheduled-actions/bot-limit/bots/{bot_id}",
            put(set_bot_caps::<Auth>),
        )
        .route("/scheduled-actions/{id}/run-costs", get(run_costs::<Auth>))
        .with_state(state)
}

/// A user's daily limit for their bots, and what is spent of it. Amounts are
/// micro-dollars.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotLimit {
    /// The day's limit.
    pub limit_micros: i64,
    /// Who set it.
    pub source: LimitSource,
    /// What the bots' background work spent today. Conversations don't count.
    pub spent_micros: i64,
    /// What is left today.
    pub remaining_micros: i64,
    /// What is stopped now.
    pub level: LimitLevel,
    /// When the limit starts again: midnight UTC.
    #[schema(value_type = String, format = DateTime)]
    pub resets_at: DateTime<Utc>,
    /// What one run may spend when its bot has no cap for a run.
    pub default_run_cap_micros: i64,
    /// Each of the user's bots.
    pub bots: Vec<BotLimitBot>,
}

/// One bot's part in its owner's limit.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotLimitBot {
    /// The bot.
    #[schema(value_type = String, format = Uuid)]
    pub bot_id: Uuid,
    /// What its background work spent today.
    pub spent_micros: i64,
    /// Its own daily cap, when its owner set one.
    pub daily_cap_micros: Option<i64>,
    /// What one of its runs may spend, when its owner set that.
    pub run_cap_micros: Option<i64>,
}

impl From<LimitDay> for BotLimit {
    fn from(day: LimitDay) -> Self {
        Self {
            limit_micros: day.limit.micros,
            source: day.limit.source,
            spent_micros: day.spent_micros,
            remaining_micros: day.remaining_micros(),
            level: day.level(),
            resets_at: day.resets_at(),
            default_run_cap_micros: DEFAULT_RUN_CAP_MICROS,
            bots: day
                .bots
                .iter()
                .map(|bot| BotLimitBot {
                    bot_id: bot.bot_id,
                    spent_micros: bot.spent_micros,
                    daily_cap_micros: bot.caps.daily_micros,
                    run_cap_micros: bot.caps.run_micros,
                })
                .collect(),
        }
    }
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/bot-limit",
    tag = "scheduled actions",
    operation_id = "get_bot_limit",
    responses(
        (status = 200, body = BotLimit),
        (status = 401, body = String),
        (status = 503, body = String, description = "The limit can't be read now"),
    )
)]
pub async fn bot_limit<Auth>(
    State(state): State<BotLimitRouterState<Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
) -> Result<Json<BotLimit>, ScheduledActionApiError>
where
    Auth: RoxAuthorizationService,
{
    let today = state
        .limits
        .today(&user.authorization.user.rox_user_id)
        .await
        .map_err(anyhow::Error::from)?;
    Ok(Json(today.into()))
}

#[utoipa::path(
    put,
    path = "/scheduled-actions/bot-limit/bots/{bot_id}",
    tag = "scheduled actions",
    operation_id = "set_bot_caps",
    params(("bot_id" = String, Path, description = "ID of one of the user's personal bots")),
    request_body = BotCapsChange,
    responses(
        (status = 200, body = BotLimit),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 403, body = String, description = "A program asked; only the owner may"),
        (status = 404, body = String, description = "No such bot"),
        (status = 503, body = String, description = "The limit can't be read now"),
    )
)]
/// Change what one of the user's bots may spend in a day and in a run. Its
/// automations stop or resume to match at once.
pub async fn set_bot_caps<Auth>(
    State(state): State<BotLimitRouterState<Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(bot_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    body: Result<Json<BotCapsChange>, JsonRejection>,
) -> Result<Json<BotLimit>, ScheduledActionApiError>
where
    Auth: RoxAuthorizationService,
{
    if requester(Some(&user.authorization), &headers) != Requester::Person {
        return Err(ScheduledActionApiError::OnlyOwner(
            "only the owner can change what a bot may spend",
        ));
    }
    let Json(change) = body.map_err(ScheduledActionApiError::InvalidRequest)?;
    let today = state
        .limits
        .set_caps(
            &user.authorization.user.rox_user_id,
            BotId::new_from_uuid(bot_id),
            change,
        )
        .await?;
    Ok(Json(today.into()))
}

#[utoipa::path(
    get,
    path = "/scheduled-actions/{id}/run-costs",
    tag = "scheduled actions",
    operation_id = "get_scheduled_action_run_costs",
    params(("id" = String, Path, description = "ID of an automation of one of the user's bots")),
    responses(
        (status = 200, body = Option<RunCosts>, description = "What its latest completed runs cost; null without any, or when it isn't an automation of the user's bot"),
        (status = 401, body = String),
        (status = 503, body = String, description = "Spend can't be read now"),
    )
)]
/// What an automation's runs cost, for telling what the next may cost.
pub async fn run_costs<Auth>(
    State(state): State<BotLimitRouterState<Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(id): Path<Uuid>,
) -> Result<Json<Option<RunCosts>>, ScheduledActionApiError>
where
    Auth: RoxAuthorizationService,
{
    let costs = state
        .limits
        .run_costs(&user.authorization.user.rox_user_id, id)
        .await?;
    Ok(Json(costs))
}
