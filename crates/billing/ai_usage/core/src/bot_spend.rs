//! What a user's bots spent, read from recorded usage.
//!
//! Every number is provider cost Rox paid, in micro-dollars: calls paid for
//! with an agent's own API key are left out. Days are UTC days.

use chrono::{DateTime, NaiveDate, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;

use crate::Result;

/// Dollars per million tokens for calls recorded before their model had a
/// price, so an unpriced model still spends. The host passes the rates
/// billing uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallbackTokenRates {
    /// Uncached input tokens.
    pub input: f64,
    /// Output tokens.
    pub output: f64,
    /// Input tokens read from a prompt cache.
    pub cache_read: f64,
    /// Input tokens written to a prompt cache.
    pub cache_write: f64,
}

/// Spend and tokens summed over some calls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BotSpend {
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

/// One bot's spend on one UTC day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotDaySpend {
    /// The day.
    pub day: NaiveDate,
    /// Background work: the sum of the day's automation runs.
    pub background: BotSpend,
    /// Conversations with the bot.
    pub conversation: BotSpend,
}

/// What one automation's runs of a bot spent, its sub-routines' included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationSpend {
    /// The top-level routine.
    pub automation_id: Uuid,
    /// Runs that spent anything.
    pub runs: i64,
    /// Their spend.
    pub spend: BotSpend,
}

/// What one bot spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotCost {
    /// The bot. `None` for work recorded without one.
    pub bot_id: Option<Uuid>,
    /// Provider cost, in micro-dollars.
    pub cost_micros: i64,
}

/// What one routine run spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunCost {
    /// The run.
    pub run_id: Uuid,
    /// Provider cost, in micro-dollars.
    pub cost_micros: i64,
}

/// The time a read covers: `[from, until)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpendWindow {
    /// Start, included.
    pub from: DateTime<Utc>,
    /// End, left out.
    pub until: DateTime<Utc>,
}

/// Reads what a user's bots spent. Trusted: callers pass the owner they
/// authorized. A deleted bot's spend is still read.
pub trait BotSpendReader: Send + Sync + 'static {
    /// What all of `owner`'s bots spent on background work since `since`,
    /// which the daily limit for bots is held against.
    fn background_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        since: DateTime<Utc>,
    ) -> impl Future<Output = Result<BotSpend>> + Send;

    /// What each of `owner`'s bots spent on background work since `since`, in
    /// micro-dollars. Together what [`Self::background_spend`] reads.
    fn background_by_bot(
        &self,
        owner: &RoxUserIdStr<'_>,
        since: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<BotCost>>> + Send;

    /// What each of routine runs `runs` spent on background work so far. A run
    /// that spent nothing is left out.
    fn run_costs(&self, runs: &[Uuid]) -> impl Future<Output = Result<Vec<RunCost>>> + Send;

    /// What `owner`'s `bot_id` spent on each day of `window`, oldest first.
    /// Days without spend are left out.
    fn daily_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot_id: Uuid,
        window: SpendWindow,
    ) -> impl Future<Output = Result<Vec<BotDaySpend>>> + Send;

    /// What each automation spent running `owner`'s `bot_id` in `window`,
    /// dearest first.
    fn automation_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot_id: Uuid,
        window: SpendWindow,
    ) -> impl Future<Output = Result<Vec<AutomationSpend>>> + Send;
}
