//! What each person on a team consumed over a period, by day and by resource.

#[cfg(test)]
mod test;

use std::collections::{BTreeMap, HashMap};
use std::ops::AddAssign;

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};

use crate::models::MemberDisk;

/// The longest period a report covers, in days.
pub const MAX_REPORT_DAYS: u32 = 366;

/// Whole days in UTC, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPeriod {
    from: NaiveDate,
    to: NaiveDate,
}

/// Why a period can't be reported on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidPeriod {
    /// The last day is before the first.
    #[error("the period ends before it starts")]
    Backwards,
    /// More than [`MAX_REPORT_DAYS`].
    #[error("the period is longer than {MAX_REPORT_DAYS} days")]
    TooLong,
    /// Nothing can have happened in it yet.
    #[error("the period has not started yet")]
    InFuture,
}

impl ReportPeriod {
    /// The days `from` to `to`, as seen at `now`.
    pub fn new(from: NaiveDate, to: NaiveDate, now: DateTime<Utc>) -> Result<Self, InvalidPeriod> {
        if to < from {
            return Err(InvalidPeriod::Backwards);
        }
        if (to - from).num_days() >= i64::from(MAX_REPORT_DAYS) {
            return Err(InvalidPeriod::TooLong);
        }
        if from > now.date_naive() {
            return Err(InvalidPeriod::InFuture);
        }
        Ok(Self { from, to })
    }

    /// The first day.
    pub fn from(&self) -> NaiveDate {
        self.from
    }

    /// The last day.
    pub fn to(&self) -> NaiveDate {
        self.to
    }

    /// The first instant of the period.
    pub fn start(&self) -> DateTime<Utc> {
        self.from.and_time(NaiveTime::MIN).and_utc()
    }

    /// The first instant after the period.
    pub fn end(&self) -> DateTime<Utc> {
        (self.to + Days::new(1)).and_time(NaiveTime::MIN).and_utc()
    }
}

/// Errors returned by the team consumption service.
#[derive(Debug, thiserror::Error)]
pub enum TeamConsumptionError {
    /// Reading the period ran into the time limit. A shorter one may not.
    #[error("the period took too long to add up, choose a shorter one")]
    TooSlow,
    /// Any other internal error.
    #[error("internal team consumption error: {0:?}")]
    Internal(rootcause::Report),
}

/// Amounts that add up. Money is in billionths of a dollar, so that days and
/// resources sum to exactly the same total.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Consumption {
    /// Requests to AI models and AI services.
    pub calls: u64,
    /// Tokens sent to models, without those read from or written to a cache.
    pub input_tokens: u64,
    /// Tokens models answered with.
    pub output_tokens: u64,
    /// Tokens read from or written to a model's cache.
    pub cached_tokens: u64,
    /// Audio that was transcribed, in milliseconds.
    pub audio_ms: u64,
    /// Everything with a known price, at model prices. Not a bill. Calls paid
    /// by a key of the person's own are left out.
    pub cost_nano_usd: u64,
    /// The part of `costNanoUsd` that is running time of browsers for bots.
    pub browser_cost_nano_usd: u64,
    /// Calls whose price is unknown, so `costNanoUsd` misses them.
    pub unpriced_calls: u64,
    /// Calls paid by an API key an agent brought, not by the team.
    pub own_key_calls: u64,
}

impl AddAssign for Consumption {
    fn add_assign(&mut self, other: Self) {
        self.calls += other.calls;
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
        self.cached_tokens += other.cached_tokens;
        self.audio_ms += other.audio_ms;
        self.cost_nano_usd += other.cost_nano_usd;
        self.browser_cost_nano_usd += other.browser_cost_nano_usd;
        self.unpriced_calls += other.unpriced_calls;
        self.own_key_calls += other.own_key_calls;
    }
}

/// One day's consumption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DayConsumption {
    /// The day, in UTC.
    pub day: NaiveDate,
    /// What was used on it.
    pub used: Consumption,
}

/// What a consumption was spent on.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "camelCase")]
pub struct ConsumedResource {
    /// The part of Rox that used it, such as `chat`.
    pub feature: String,
    /// The model or service.
    pub model: String,
}

/// One resource's consumption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResourceConsumption {
    /// What was used.
    pub resource: ConsumedResource,
    /// How much of it.
    pub used: Consumption,
}

/// The same consumption three ways: `days` and `resources` each add up to
/// `total`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConsumptionBreakdown {
    /// The whole period.
    pub total: Consumption,
    /// By day, oldest first, without days nothing was used on.
    pub days: Vec<DayConsumption>,
    /// By resource, the most expensive first.
    pub resources: Vec<ResourceConsumption>,
}

/// Whether someone is still on the team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MemberSeat {
    /// On the team now.
    Current,
    /// Left it during or after the period.
    Former,
}

/// Someone who was on the team in the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPerson {
    /// Who.
    pub user_id: RoxUserIdStr<'static>,
    /// Whether they still are on the team.
    pub seat: MemberSeat,
    /// Whether this is an agent teammate.
    pub agent: bool,
    /// Since when their being on the team is recorded, or nothing when it
    /// never was. Earlier usage may belong to another team or to themselves.
    pub recorded_since: Option<DateTime<Utc>>,
    /// Their disk space now, while they are on the team.
    pub disk: Option<MemberDisk>,
}

/// One person's consumption on the team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberConsumption {
    /// Who.
    #[schema(value_type = String)]
    pub user_id: RoxUserIdStr<'static>,
    /// Whether they still are on the team.
    pub seat: MemberSeat,
    /// Whether this is an agent teammate. What its creator pays for is counted
    /// with the creator.
    pub agent: bool,
    /// Since when their usage is counted here: when they are known to have
    /// joined. Nothing means it is not recorded, so nothing is counted.
    pub counted_since: Option<DateTime<Utc>>,
    /// Their disk space now, not at the end of the period. Nothing when they
    /// left or none has been set up.
    pub disk: Option<MemberDisk>,
    /// What they used.
    pub used: ConsumptionBreakdown,
}

/// A team's consumption over a period, for its owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamConsumption {
    /// The first day, in UTC.
    pub from: NaiveDate,
    /// The last day, in UTC.
    pub to: NaiveDate,
    /// When this was read. Later usage isn't in it.
    pub read_at: DateTime<Utc>,
    /// Since when it is recorded who is on the team. Usage before that can't
    /// be told apart from people's own and isn't counted.
    pub recorded_since: Option<DateTime<Utc>>,
    /// The whole team.
    pub team: ConsumptionBreakdown,
    /// Everyone who was on the team in the period, the most expensive first.
    pub members: Vec<MemberConsumption>,
}

/// What a recorded amount is broken down by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slice {
    /// One day.
    Day(NaiveDate),
    /// One resource.
    Resource(ConsumedResource),
}

/// One person's amount in one slice. Every call is in exactly one day and in
/// exactly one resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportAmount {
    /// Who used it.
    pub user_id: RoxUserIdStr<'static>,
    /// In which slice.
    pub slice: Slice,
    /// How much.
    pub used: Consumption,
}

/// What a repository read for a report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportRows {
    /// Since when it is recorded who is on the team.
    pub recorded_since: Option<DateTime<Utc>>,
    /// Everyone who was on the team in the period, and everyone on it now
    /// whose joining was never recorded.
    pub people: Vec<ReportPerson>,
    /// What they used.
    pub amounts: Vec<ReportAmount>,
}

#[derive(Default)]
struct Sums {
    days: BTreeMap<NaiveDate, Consumption>,
    resources: BTreeMap<ConsumedResource, Consumption>,
}

impl Sums {
    fn add(&mut self, slice: Slice, used: Consumption) {
        match slice {
            Slice::Day(day) => *self.days.entry(day).or_default() += used,
            Slice::Resource(resource) => *self.resources.entry(resource).or_default() += used,
        }
    }

    fn finish(self) -> ConsumptionBreakdown {
        let mut total = Consumption::default();
        for used in self.days.values() {
            total += *used;
        }
        let mut resources: Vec<_> = self
            .resources
            .into_iter()
            .map(|(resource, used)| ResourceConsumption { resource, used })
            .collect();
        resources.sort_by_key(|it| most_used_first(&it.used));
        ConsumptionBreakdown {
            total,
            days: self
                .days
                .into_iter()
                .map(|(day, used)| DayConsumption { day, used })
                .collect(),
            resources,
        }
    }
}

fn most_used_first(used: &Consumption) -> std::cmp::Reverse<(u64, u64)> {
    std::cmp::Reverse((used.cost_nano_usd, used.calls))
}

impl TeamConsumption {
    /// Adds `rows` up. Amounts of someone who isn't among the rows' people
    /// are left out of the team too, so members always add up to the team.
    pub fn new(period: ReportPeriod, read_at: DateTime<Utc>, rows: ReportRows) -> Self {
        let mut sums: HashMap<RoxUserIdStr<'static>, Sums> = rows
            .people
            .iter()
            .map(|person| (person.user_id.clone(), Sums::default()))
            .collect();
        let mut team = Sums::default();
        for amount in rows.amounts {
            let Some(member) = sums.get_mut(&amount.user_id) else {
                continue;
            };
            member.add(amount.slice.clone(), amount.used);
            team.add(amount.slice, amount.used);
        }
        let mut members: Vec<_> = rows
            .people
            .into_iter()
            .map(|person| MemberConsumption {
                used: sums.remove(&person.user_id).unwrap_or_default().finish(),
                user_id: person.user_id,
                seat: person.seat,
                agent: person.agent,
                counted_since: person.recorded_since,
                disk: person.disk,
            })
            .collect();
        members.sort_by_key(|it| most_used_first(&it.used.total));
        Self {
            from: period.from(),
            to: period.to(),
            read_at,
            recorded_since: rows.recorded_since,
            team: team.finish(),
            members,
        }
    }
}
