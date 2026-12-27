//! What one of the caller's personal bots spent, over HTTP.
//!
//! Reads are scoped to the caller as the owner: another person's bot reads as
//! one that spent nothing, and a deleted bot's spend stays readable.

use std::sync::Arc;

use ai_usage_core::{AutomationSpend, BotDaySpend, BotSpend, BotSpendReader, SpendWindow};
use axum::extract::{FromRef, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOrInternal};
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::axum_router::{ErrorBody, error_response};

#[cfg(test)]
mod test;

/// The most days one request reads.
const MAX_DAYS: u8 = 31;

/// Router state: the spend reader and how callers are authenticated.
pub struct BotSpendRouterState<Spend, Auth> {
    /// Reads recorded spend.
    pub spend: Arc<Spend>,
    /// The authorization state used by the request extractors.
    pub authorization_state: RoxAuthorizationState<Auth>,
}

// Manual, so neither parameter has to be `Clone` behind its `Arc`.
impl<Spend, Auth> Clone for BotSpendRouterState<Spend, Auth> {
    fn clone(&self) -> Self {
        Self {
            spend: Arc::clone(&self.spend),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Spend, Auth> FromRef<BotSpendRouterState<Spend, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &BotSpendRouterState<Spend, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the router of bots' spend.
pub fn bot_spend_router<Spend, Auth, S>(state: BotSpendRouterState<Spend, Auth>) -> Router<S>
where
    Spend: BotSpendReader,
    Auth: RoxAuthorizationService,
    S: Send + Sync + Clone + 'static,
{
    Router::new()
        .route("/bot-spend/{bot_id}", get(bot_spend::<Spend, Auth>))
        .with_state(state)
}

/// Which days to read.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BotSpendQuery {
    /// How many UTC days, today included; 1 to 31, only today when absent.
    pub days: Option<u8>,
}

/// Spend and tokens summed over some AI calls.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpendTotals {
    /// Recorded AI calls: model calls, searches and other metered requests.
    pub calls: i64,
    /// Provider cost, in micro-dollars.
    pub cost_micros: i64,
    /// Input tokens neither read from nor written to a prompt cache.
    pub input_tokens: i64,
    /// Output tokens.
    pub output_tokens: i64,
    /// Input tokens read from a prompt cache.
    pub cache_read_tokens: i64,
    /// Input tokens written to a prompt cache.
    pub cache_write_tokens: i64,
}

impl From<BotSpend> for SpendTotals {
    fn from(spend: BotSpend) -> Self {
        Self {
            calls: spend.calls,
            cost_micros: spend.cost_micros,
            input_tokens: spend.input_tokens,
            output_tokens: spend.output_tokens,
            cache_read_tokens: spend.cache_read_tokens,
            cache_write_tokens: spend.cache_write_tokens,
        }
    }
}

/// What the bot spent on one UTC day.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotSpendDay {
    /// The day.
    pub day: NaiveDate,
    /// Its automations' runs, which count toward the daily limit for bots.
    pub background: SpendTotals,
    /// Conversations with it, which don't.
    pub conversation: SpendTotals,
}

impl From<BotDaySpend> for BotSpendDay {
    fn from(day: BotDaySpend) -> Self {
        Self {
            day: day.day,
            background: day.background.into(),
            conversation: day.conversation.into(),
        }
    }
}

/// What one automation's runs spent, its sub-routines' included.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotAutomationSpend {
    /// The automation. It may be deleted by now.
    #[schema(value_type = String, format = Uuid)]
    pub automation_id: Uuid,
    /// Runs that spent anything.
    pub runs: i64,
    /// Their spend.
    pub spend: SpendTotals,
}

impl From<AutomationSpend> for BotAutomationSpend {
    fn from(automation: AutomationSpend) -> Self {
        Self {
            automation_id: automation.automation_id,
            runs: automation.runs,
            spend: automation.spend.into(),
        }
    }
}

/// What one bot spent over the days asked for.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotSpendReport {
    /// Start of the first day: midnight UTC.
    #[schema(value_type = String, format = DateTime)]
    pub from: DateTime<Utc>,
    /// When it was read, the end of what is counted.
    #[schema(value_type = String, format = DateTime)]
    pub until: DateTime<Utc>,
    /// Days with spend, oldest first.
    pub days: Vec<BotSpendDay>,
    /// Automations that spent anything over all those days, dearest first.
    pub automations: Vec<BotAutomationSpend>,
}

/// The last `days` UTC days up to `now`, today included.
fn window(days: u8, now: DateTime<Utc>) -> SpendWindow {
    let today = now.date_naive();
    let first = today
        .checked_sub_days(Days::new(u64::from(days.saturating_sub(1))))
        .unwrap_or(today);
    SpendWindow {
        from: first.and_time(NaiveTime::MIN).and_utc(),
        until: now,
    }
}

/// What one of the caller's bots spent by day and by automation.
#[utoipa::path(
    get,
    path = "/bot-spend/{bot_id}",
    operation_id = "get_bot_spend",
    params(("bot_id" = String, Path, description = "ID of one of the caller's bots"), BotSpendQuery),
    responses(
        (status = 200, description = "Empty for a bot that spent nothing, or isn't the caller's", body = BotSpendReport),
        (status = 400, description = "Too many days, or none", body = ErrorBody),
        (status = 401, description = "Not signed in"),
        (status = 500, description = "Internal server error", body = ErrorBody),
    ),
    tag = "ai_usage"
)]
#[tracing::instrument(skip_all, fields(%bot_id, actor = %user.acting_entity()))]
pub async fn bot_spend<Spend: BotSpendReader, Auth: RoxAuthorizationService>(
    State(state): State<BotSpendRouterState<Spend, Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    Path(bot_id): Path<Uuid>,
    Query(query): Query<BotSpendQuery>,
) -> Response {
    let days = query.days.unwrap_or(1);
    if !(1..=MAX_DAYS).contains(&days) {
        let error = format!("days must be from 1 to {MAX_DAYS}");
        return (StatusCode::BAD_REQUEST, Json(ErrorBody { error })).into_response();
    }

    let owner = &user.authorization.user.rox_user_id;
    let window = window(days, Utc::now());
    let read = async {
        let days = state.spend.daily_spend(owner, bot_id, window).await?;
        let automations = state.spend.automation_spend(owner, bot_id, window).await?;
        Ok(BotSpendReport {
            from: window.from,
            until: window.until,
            days: days.into_iter().map(Into::into).collect(),
            automations: automations.into_iter().map(Into::into).collect(),
        })
    };
    match read.await {
        Ok(report) => Json(report).into_response(),
        Err(error) => error_response(error, "failed to read a bot's spend"),
    }
}
