//! The daily limit on what a user's personal bots spend on background work.
//!
//! One limit covers all of a user's bots and starts again at midnight UTC. A
//! bot may have a daily cap of its own below it, and every run has a cap. The
//! limit holds whatever the AI usage enforcement and billing switches say, and
//! a conversation with a bot never counts toward it.
//!
//! Amounts are micro-dollars of provider cost, whole numbers throughout.

use std::sync::Arc;

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;

#[cfg(test)]
mod test;

/// The limit of a user nobody set one for: 50 dollars a day.
pub const DEFAULT_DAILY_LIMIT_MICROS: i64 = 50_000_000;

/// What one run may spend when its bot's owner set nothing: 5 dollars.
pub const DEFAULT_RUN_CAP_MICROS: i64 = 5_000_000;

/// The largest limit or cap that can be set, a million dollars: far above any
/// use, and low enough that sums of them can't overflow.
pub const MAX_LIMIT_MICROS: i64 = 1_000_000_000_000;

/// The share of the limit, in percent, at which its user is warned and
/// ordinary automations stop.
pub const WARNING_PERCENT: i64 = 80;

/// Who set the limit that holds for a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LimitSource {
    /// Set for this user.
    User,
    /// Set for the user's team.
    Team,
    /// Set for everyone.
    Platform,
    /// Nobody set one.
    Default,
}

/// A user's daily limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyLimit {
    /// Its size, in micro-dollars.
    pub micros: i64,
    /// Who set it.
    pub source: LimitSource,
}

/// The sizes set for a user, their team and everyone, where set. The first
/// three are the platform's; what the team's admins set only lowers them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LimitSizes {
    /// For the user.
    pub user: Option<i64>,
    /// For the user's team.
    pub team: Option<i64>,
    /// For everyone.
    pub platform: Option<i64>,
    /// By the admins of the user's team, for the user or else for the team.
    pub by_team_admins: Option<i64>,
}

impl LimitSizes {
    /// The most specific size the platform set, or what the team's admins set
    /// when that is less.
    pub fn resolve(self) -> DailyLimit {
        let allowed = self.allowed();
        match self.by_team_admins {
            Some(micros) if micros < allowed.micros => DailyLimit {
                micros,
                source: LimitSource::Team,
            },
            _ => allowed,
        }
    }

    fn allowed(self) -> DailyLimit {
        let (micros, source) = match self {
            Self {
                user: Some(micros), ..
            } => (micros, LimitSource::User),
            Self {
                team: Some(micros), ..
            } => (micros, LimitSource::Team),
            Self {
                platform: Some(micros),
                ..
            } => (micros, LimitSource::Platform),
            _ => (DEFAULT_DAILY_LIMIT_MICROS, LimitSource::Default),
        };
        DailyLimit { micros, source }
    }
}

/// What a bot's owner lets it spend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BotCaps {
    /// In a day, when the owner set a cap.
    pub daily_micros: Option<i64>,
    /// In one run, when the owner set a cap.
    pub run_micros: Option<i64>,
}

impl BotCaps {
    /// What one run may spend.
    pub fn run_cap(self) -> i64 {
        self.run_micros.unwrap_or(DEFAULT_RUN_CAP_MICROS)
    }
}

/// A change of a bot's caps: absent leaves a cap as it is, `null` removes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BotCapsChange {
    /// The daily cap, in micro-dollars.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(value_type = Option<i64>)]
    pub daily_cap_micros: Option<Option<i64>>,
    /// The cap of one run, in micro-dollars.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(value_type = Option<i64>)]
    pub run_cap_micros: Option<Option<i64>>,
}

/// Tells `null` from a field left out.
fn present<'de, D: Deserializer<'de>>(value: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::deserialize(value).map(Some)
}

impl BotCapsChange {
    fn check(self) -> Result<(), BotLimitError> {
        let fits = |cap: Option<Option<i64>>, least: i64| {
            cap.flatten()
                .is_none_or(|micros| (least..=MAX_LIMIT_MICROS).contains(&micros))
        };
        if fits(self.daily_cap_micros, 0) && fits(self.run_cap_micros, 1) {
            Ok(())
        } else {
            Err(BotLimitError::InvalidAmount)
        }
    }
}

/// How far a user's limit is spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LimitLevel {
    /// Everything runs.
    Open,
    /// Ordinary automations are stopped; important ones run.
    Warned,
    /// Every automation is stopped.
    Spent,
}

/// When work stops as the limit runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopsAt {
    /// With the warning.
    Warning,
    /// When the limit is spent.
    Limit,
}

/// Why background work isn't started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BotLimitReached {
    /// The day's limit is spent, or spent as far as this work may go.
    #[error("The daily limit for your bots is used up. It starts again at midnight UTC.")]
    DailyLimit,
    /// The bot's own daily cap is spent.
    #[error("This bot's daily cap is used up. It starts again at midnight UTC.")]
    BotCap,
    /// Runs in progress may still spend all that is left.
    #[error(
        "Runs in progress may use up what is left of the daily limit. Try again when they end."
    )]
    Reserved,
}

impl BotLimitReached {
    /// A stable machine-readable code for API error bodies.
    pub fn code(self) -> &'static str {
        match self {
            Self::DailyLimit => "bot_daily_limit_reached",
            Self::BotCap => "bot_cap_reached",
            Self::Reserved => "bot_limit_reserved",
        }
    }
}

/// One bot's day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotToday {
    /// The bot.
    pub bot_id: Uuid,
    /// What its background work spent.
    pub spent_micros: i64,
    /// Its caps.
    pub caps: BotCaps,
}

impl BotToday {
    /// Whether the bot has a daily cap and spent it.
    pub fn cap_reached(&self) -> bool {
        self.caps
            .daily_micros
            .is_some_and(|cap| self.spent_micros >= cap)
    }
}

/// A user's limit and what their bots spent of it on one UTC day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitDay {
    /// The day.
    pub day: NaiveDate,
    /// The limit.
    pub limit: DailyLimit,
    /// What all of the user's bots spent, deleted ones included.
    pub spent_micros: i64,
    /// Each personal bot the user has.
    pub bots: Vec<BotToday>,
}

/// What runs in progress may still spend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reserved {
    /// Of all the user's bots.
    pub all_micros: i64,
    /// Of the bot that asks for a run.
    pub bot_micros: i64,
}

impl LimitDay {
    /// How far the limit is spent.
    pub fn level(&self) -> LimitLevel {
        let (spent, limit) = (i128::from(self.spent_micros), i128::from(self.limit.micros));
        if spent >= limit {
            LimitLevel::Spent
        } else if spent * 100 >= limit * i128::from(WARNING_PERCENT) {
            LimitLevel::Warned
        } else {
            LimitLevel::Open
        }
    }

    /// What is left of the limit.
    pub fn remaining_micros(&self) -> i64 {
        (self.limit.micros - self.spent_micros).max(0)
    }

    /// When the limit starts again.
    pub fn resets_at(&self) -> DateTime<Utc> {
        let next = self.day.checked_add_days(Days::new(1)).unwrap_or(self.day);
        next.and_time(NaiveTime::MIN).and_utc()
    }

    /// One of the user's personal bots.
    pub fn bot(&self, bot_id: Uuid) -> Option<&BotToday> {
        self.bots.iter().find(|bot| bot.bot_id == bot_id)
    }

    /// Whether spending alone stops work of `bot` now.
    pub fn check(&self, bot: &BotToday, stops_at: StopsAt) -> Result<(), BotLimitReached> {
        match (self.level(), stops_at) {
            (LimitLevel::Spent, _) | (LimitLevel::Warned, StopsAt::Warning) => {
                Err(BotLimitReached::DailyLimit)
            }
            _ if bot.cap_reached() => Err(BotLimitReached::BotCap),
            _ => Ok(()),
        }
    }

    /// What a new run of `bot` may spend while `reserved` is set aside for the
    /// runs in progress: its run cap, or what is left when that is less. So
    /// all of them together stay within the limit and the bot's daily cap.
    pub fn allot(
        &self,
        bot: &BotToday,
        stops_at: StopsAt,
        reserved: Reserved,
    ) -> Result<i64, BotLimitReached> {
        self.check(bot, stops_at)?;

        let of_limit = self.limit.micros - self.spent_micros - reserved.all_micros;
        let of_cap = bot
            .caps
            .daily_micros
            .map_or(i64::MAX, |cap| cap - bot.spent_micros - reserved.bot_micros);
        let left = of_limit.min(of_cap);
        if left <= 0 {
            return Err(BotLimitReached::Reserved);
        }
        Ok(bot.caps.run_cap().min(left))
    }
}

/// A message about the limit, sent at most once a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum LimitNotice {
    /// The warning before the limit is spent.
    Warning,
    /// The limit is spent.
    Spent,
}

/// What an automation's runs cost, for telling what the next may cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunCosts {
    /// The runs these are from.
    pub samples: u16,
    /// The middle run's cost, in micro-dollars.
    pub median_micros: i64,
    /// The cheapest run's cost, in micro-dollars.
    pub lowest_micros: i64,
    /// The dearest run's cost, in micro-dollars.
    pub highest_micros: i64,
}

impl RunCosts {
    /// Of runs that cost `costs`, or `None` without any.
    pub fn of(mut costs: Vec<i64>) -> Option<Self> {
        costs.sort_unstable();
        let (lowest, highest) = (*costs.first()?, *costs.last()?);
        let upper = *costs.get(costs.len() / 2)?;
        let lower = *costs.get((costs.len() - 1) / 2)?;
        Some(Self {
            samples: u16::try_from(costs.len()).unwrap_or(u16::MAX),
            median_micros: lower + (upper - lower) / 2,
            lowest_micros: lowest,
            highest_micros: highest,
        })
    }
}

/// Why a limit couldn't be read or changed.
#[derive(Debug, thiserror::Error)]
pub enum BotLimitError {
    /// Not one of the user's personal bots.
    #[error("You have no such bot.")]
    UnknownBot,
    /// A cap below its least or above [`MAX_LIMIT_MICROS`].
    #[error("A cap is a whole number of micro-dollars up to a million dollars.")]
    InvalidAmount,
    /// The limit or what was spent couldn't be read.
    #[error("the daily limit for bots is unavailable: {0}")]
    Internal(rootcause::Report),
}

/// Stores limits and caps, and reads what bots spent. Object-safe, so hosts
/// share one erased. Trusted: callers pass the user they authorized.
#[async_trait::async_trait]
pub trait BotLimitStore: Send + Sync + 'static {
    /// The sizes that apply to `user`.
    async fn sizes(&self, user: &RoxUserIdStr<'static>) -> Result<LimitSizes, BotLimitError>;

    /// The caps of each personal bot `user` has.
    async fn caps(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> Result<Vec<(Uuid, BotCaps)>, BotLimitError>;

    /// What each of `user`'s bots, deleted ones included, spent on background
    /// work since `since`.
    async fn spent_by_bot(
        &self,
        user: &RoxUserIdStr<'static>,
        since: DateTime<Utc>,
    ) -> Result<Vec<(Option<Uuid>, i64)>, BotLimitError>;

    /// What each of `runs` spent so far. One that spent nothing is left out.
    async fn spent_by_runs(&self, runs: &[Uuid]) -> Result<Vec<(Uuid, i64)>, BotLimitError>;

    /// Change the caps of `user`'s personal bot. `false` when it isn't theirs.
    async fn set_caps(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: Uuid,
        change: BotCapsChange,
    ) -> Result<bool, BotLimitError>;

    /// Take the day's one message of its kind for the caller to send. `false`
    /// when it was taken before.
    async fn claim_notice(
        &self,
        user: &RoxUserIdStr<'static>,
        day: NaiveDate,
        notice: LimitNotice,
    ) -> Result<bool, BotLimitError>;

    /// Give a message that couldn't be sent back.
    async fn release_notice(
        &self,
        user: &RoxUserIdStr<'static>,
        day: NaiveDate,
        notice: LimitNotice,
    ) -> Result<(), BotLimitError>;
}

/// Reads and changes limits.
#[derive(Clone)]
pub struct BotLimits {
    store: Arc<dyn BotLimitStore>,
}

impl BotLimits {
    /// Limits kept in `store`.
    pub fn new(store: Arc<dyn BotLimitStore>) -> Self {
        Self { store }
    }

    /// Where limits are kept.
    pub fn store(&self) -> &dyn BotLimitStore {
        self.store.as_ref()
    }

    /// `user`'s limit, and what was spent of it on the UTC day of `now`.
    #[tracing::instrument(name = "bot_limit.day", skip_all, err)]
    pub async fn day(
        &self,
        user: &RoxUserIdStr<'static>,
        now: DateTime<Utc>,
    ) -> Result<LimitDay, BotLimitError> {
        let day = now.date_naive();
        let since = day.and_time(NaiveTime::MIN).and_utc();
        let limit = self.store.sizes(user).await?.resolve();
        let caps = self.store.caps(user).await?;
        let spent = self.store.spent_by_bot(user, since).await?;

        let bots = caps
            .into_iter()
            .map(|(bot_id, caps)| BotToday {
                bot_id,
                caps,
                spent_micros: spent
                    .iter()
                    .filter(|(bot, _)| *bot == Some(bot_id))
                    .map(|(_, micros)| micros)
                    .sum(),
            })
            .collect();
        Ok(LimitDay {
            day,
            limit,
            spent_micros: spent.iter().map(|(_, micros)| micros).sum(),
            bots,
        })
    }

    /// Change the caps of `user`'s bot. Only for a request a person made.
    #[tracing::instrument(name = "bot_limit.set_caps", skip_all, fields(%bot_id), err)]
    pub async fn set_caps(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: Uuid,
        change: BotCapsChange,
    ) -> Result<(), BotLimitError> {
        change.check()?;
        if !self.store.set_caps(user, bot_id, change).await? {
            return Err(BotLimitError::UnknownBot);
        }
        Ok(())
    }
}
