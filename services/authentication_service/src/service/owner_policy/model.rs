use super::*;
use chrono_tz::Tz;

// Core validates integer quotas and prices as JS safe integers, not floats.
const MAX_SAFE: u64 = (1_u64 << 53) - 1;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Channel {
    Internal,
    External,
}

impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::External => "external",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Level {
    Base,
    Plan,
    Type,
    Category,
    Group,
    Account,
    User,
    Key,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Access {
    Deny,
    Free,
    Included,
    Paid,
}

#[derive(Clone, Copy, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Scope {
    Account,
    #[default]
    Channel,
    Profile,
    Key,
    Team,
    Workspace,
    Model,
}

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Period {
    Concurrent,
    Minute,
    #[serde(rename = "5h")]
    Package,
    Day,
    Week,
    Month,
}

impl Period {
    pub fn calendar(self) -> bool {
        matches!(self, Self::Day | Self::Week | Self::Month)
    }
}

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Metric {
    Requests,
    Tokens,
    BudgetMicroUsd,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
    Inherit,
    Deny,
    Unlimited,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub(super) enum Setting {
    Number(u64),
    Mode(Mode),
}

impl Setting {
    pub fn ceiling(self) -> Option<u64> {
        match self {
            Self::Number(n) => Some(n),
            Self::Mode(Mode::Deny) => Some(0),
            Self::Mode(Mode::Unlimited | Mode::Inherit) => None,
        }
    }
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub(super) struct Field {
    pub scope: Scope,
    pub period: Period,
    pub metric: Metric,
}

impl Field {
    fn valid(self) -> bool {
        match self.period {
            Period::Concurrent => self.metric == Metric::Requests,
            Period::Minute => self.metric != Metric::BudgetMicroUsd,
            _ => true,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Limit {
    #[serde(default)]
    pub scope: Scope,
    pub id: Option<Uuid>,
    pub period: Period,
    pub metric: Metric,
    pub value: Setting,
}

impl Limit {
    pub fn field(&self) -> Field {
        Field {
            scope: self.scope,
            period: self.period,
            metric: self.metric,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    pub id: String,
    pub level: Level,
    pub subject: String,
    // Key IDs are opaque Core identifiers, scoped to the nominated payer.
    pub account_id: Option<Uuid>,
    pub channel: Option<Channel>,
    pub model: Option<String>,
    pub family: Option<String>,
    pub starts_at: Option<Stamp>,
    pub ends_at: Option<Stamp>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub mandatory: bool,
    pub access: Option<Access>,
    #[serde(default)]
    pub limits: Vec<Limit>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Membership {
    pub account_id: Uuid,
    pub category: Option<String>,
    pub group: Option<String>,
    pub starts_at: Option<Stamp>,
    pub ends_at: Option<Stamp>,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Available,
    Unavailable,
    Error,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Route {
    pub channel: Channel,
    pub path: String,
    pub provider: String,
    pub actual_model: String,
    pub price_micro_usd: Option<u64>,
    pub status: Status,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Model {
    pub id: String,
    pub family: String,
    pub routes: Vec<Route>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Policy {
    #[serde(default)]
    pub time_zone: Tz,
    pub models: Vec<Model>,
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub memberships: Vec<Membership>,
}

pub(super) struct Edition {
    pub version: i64,
    pub at: Stamp,
    pub policy: Policy,
}

#[derive(Clone, Serialize)]
pub(super) struct Identity {
    pub account_id: Uuid,
    pub user_id: Option<Uuid>,
    pub team_id: Option<Uuid>,
    pub primary: bool,
    pub agent: bool,
    pub active: bool,
    pub created_at: Stamp,
    pub plan: String,
    pub subscribed: bool,
    pub source: String,
    pub expires_at: Option<Stamp>,
}

impl Identity {
    pub fn subscribed_at(&self, at: Stamp) -> bool {
        self.subscribed && self.expires_at.is_none_or(|end| at < end)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Usage {
    pub scope: Scope,
    pub period: Period,
    pub metric: Metric,
    pub spent: u64,
    pub held: u64,
    pub opened_at: Option<Stamp>,
    pub policy_version: Option<i64>,
    pub forecast_demand: Option<u64>,
}

impl Usage {
    pub fn field(&self) -> Field {
        Field {
            scope: self.scope,
            period: self.period,
            metric: self.metric,
        }
    }
}

// These inputs describe a hypothetical request, never evidence of admission,
// available funds, or a verified key. No part of this type enters a command.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Simulation {
    pub account_id: Uuid,
    pub user_id: Option<Uuid>,
    pub key_id: Option<Uuid>,
    pub team_id: Option<Uuid>,
    pub workspace_id: Option<Uuid>,
    pub channel: Channel,
    pub model: String,
    pub provider: Option<String>,
    pub actual_model: Option<String>,
    pub route: Option<String>,
    pub at: Option<Stamp>,
    pub consent_until: Option<Stamp>,
    pub funding_micro_usd: Option<u64>,
    pub tokens: Option<u64>,
    #[serde(default)]
    pub usage: Vec<Usage>,
}

impl Simulation {
    pub fn validate(&self, at: Stamp) -> Result<(), ChangeError> {
        if self.workspace_id.is_some_and(|id| Some(id) != self.team_id)
            || (self.channel == Channel::External
                && (self.user_id.is_some() || self.team_id.is_some()))
            || self.tokens.is_some_and(|n| n > MAX_SAFE)
            || self.funding_micro_usd.is_some_and(|n| n > MAX_SAFE)
            || !identifier(&self.model)
            || !(1..=9998).contains(&chrono::Datelike::year(&at))
        {
            return Err(ChangeError::Invalid);
        }
        let mut seen = BTreeSet::new();
        for u in &self.usage {
            let evidence_valid = match (u.period, u.opened_at, u.policy_version) {
                (Period::Package, Some(start), Some(version)) => start <= at && version > 0,
                (Period::Package, None, None) => u.spent == 0 && u.held == 0,
                (_, None, None) => true,
                _ => false,
            };
            if !u.field().valid()
                || !seen.insert(u.field())
                || u.spent > MAX_SAFE
                || u.held > MAX_SAFE
                || u.forecast_demand.is_some_and(|n| n > MAX_SAFE)
                || !evidence_valid
            {
                return Err(ChangeError::Invalid);
            }
        }
        Ok(())
    }
}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:/-".contains(&b))
}

// Postgres checkpoints only retain microseconds. Compile and store the same
// bounds that the directory can actually evaluate.
fn checkpoint_precision(t: Stamp) -> Stamp {
    DateTime::from_timestamp_micros(t.timestamp_micros())
        .expect("a chrono timestamp fits in micros")
}

fn valid_range(from: Option<Stamp>, until: Option<Stamp>) -> bool {
    from.zip(until).is_none_or(|(a, b)| a < b)
        && [from, until]
            .into_iter()
            .flatten()
            .all(|t| (1..=9998).contains(&chrono::Datelike::year(&t)))
}

pub(super) fn parse_policy(input: &Value) -> Result<Policy, ChangeError> {
    let mut p: Policy = parse(input)?;
    let mut ids = BTreeSet::new();
    for m in &mut p.models {
        if !identifier(&m.id) || !identifier(&m.family) || !ids.insert(&m.id) {
            return Err(ChangeError::Invalid);
        }
        m.routes.sort_unstable_by(|a, b| {
            (a.channel, &a.path, &a.provider, &a.actual_model).cmp(&(
                b.channel,
                &b.path,
                &b.provider,
                &b.actual_model,
            ))
        });
        let mut seen = BTreeSet::new();
        for r in &m.routes {
            if !identifier(&r.provider)
                || !identifier(&r.actual_model)
                || !identifier(&r.path)
                || !r.path.starts_with("/v1/")
                || r.path.len() == 4
                || r.path.contains("..")
                || r.price_micro_usd.is_some_and(|n| n > MAX_SAFE)
                || !seen.insert((r.channel, &r.provider, &r.actual_model, &r.path))
            {
                return Err(ChangeError::Invalid);
            }
        }
    }
    for m in &mut p.memberships {
        m.starts_at = m.starts_at.map(checkpoint_precision);
        m.ends_at = m.ends_at.map(checkpoint_precision);
        if m.group.is_some() == m.category.is_some()
            || !m
                .group
                .as_deref()
                .or(m.category.as_deref())
                .is_some_and(identifier)
            || !valid_range(m.starts_at, m.ends_at)
        {
            return Err(ChangeError::Invalid);
        }
    }
    let mut rules = BTreeSet::new();
    for r in &mut p.rules {
        r.starts_at = r.starts_at.map(checkpoint_precision);
        r.ends_at = r.ends_at.map(checkpoint_precision);
        let valid_subject = match r.level {
            Level::Base => matches!(r.subject.as_str(), "subscribed" | "unsubscribed"),
            Level::Type => matches!(r.subject.as_str(), "person" | "agent"),
            Level::Account | Level::User | Level::Key => Uuid::parse_str(&r.subject)
                .is_ok_and(|id| !id.is_nil() && id.to_string() == r.subject),
            _ => identifier(&r.subject),
        };
        if !identifier(&r.id)
            || !rules.insert(&r.id)
            || !valid_subject
            || (r.level == Level::Key) != r.account_id.is_some()
            || !valid_range(r.starts_at, r.ends_at)
            || (r.model.is_some() && r.family.is_some())
            || r.model.as_deref().is_some_and(|s| !identifier(s))
            || r.family.as_deref().is_some_and(|s| !identifier(s))
            || (r.access.is_none() && r.limits.is_empty())
            || (r.mandatory && r.access.is_some_and(|a| a != Access::Deny))
        {
            return Err(ChangeError::Invalid);
        }
        let mut fields = BTreeSet::new();
        for l in &r.limits {
            if !l.field().valid()
                || !fields.insert((l.field(), l.id))
                || (l.id.is_some()
                    && !matches!(
                        l.scope,
                        Scope::Profile | Scope::Key | Scope::Team | Scope::Workspace
                    ))
                || (matches!(l.scope, Scope::Profile | Scope::Team | Scope::Workspace)
                    && r.channel != Some(Channel::Internal))
                || (l.scope == Scope::Account && r.channel.is_some())
                || l.value.ceiling().is_some_and(|n| n > MAX_SAFE)
                || (r.mandatory && l.value.ceiling().is_none())
            {
                return Err(ChangeError::Invalid);
            }
        }
    }
    Ok(p)
}
