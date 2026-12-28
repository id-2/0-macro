//! Domain models for a team's usage.

use chrono::{DateTime, TimeDelta, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};

/// How many days of AI usage are counted.
pub const USAGE_DAYS: i64 = 30;

/// How long a whole team's usage is served again before it is read anew.
/// Reading it goes through every member's calls of the period.
pub const TEAM_USAGE_FRESH: TimeDelta = TimeDelta::minutes(5);

/// A model account of a person's own that Rox can use.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum ConnectedModel {
    /// A Claude account signed in on one of the team's computers.
    Claude,
    /// A Codex account.
    Codex,
    /// A Cursor API key.
    Cursor,
}

/// The disk space of a person's own files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberDisk {
    /// Bytes counted so far.
    pub used_bytes: u64,
    /// Bytes set aside for them.
    pub quota_bytes: u64,
    /// Whether `usedBytes` covers every file. When not, they use at least that.
    pub complete: bool,
}

/// What one person has used. AI figures cover the report's period; the rest is
/// as of now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberUsage {
    /// The person.
    #[schema(value_type = String)]
    pub user_id: RoxUserIdStr<'static>,
    /// Since when their AI usage is counted here: when they are known to have
    /// joined the team. Nothing means it is not recorded, so nothing is
    /// counted.
    pub counted_since: Option<DateTime<Utc>>,
    /// Tokens sent to models, without those read from or written to a cache.
    pub input_tokens: u64,
    /// Tokens models answered with.
    pub output_tokens: u64,
    /// Tokens read from or written to a model's cache.
    pub cached_tokens: u64,
    /// Agent sessions that called a model.
    pub agent_sessions: u64,
    /// Routine runs that called a model.
    pub routine_runs: u64,
    /// Their disk space, or nothing when none has been set up yet.
    pub disk: Option<MemberDisk>,
    /// Model accounts of their own that are connected now.
    pub connected_models: Vec<ConnectedModel>,
}

/// A team's usage, as far as the caller may see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamUsage {
    /// Start of the period AI usage is counted from.
    pub since: DateTime<Utc>,
    /// When this was read, and the period's end. A whole team's usage can be
    /// a few minutes old.
    pub until: DateTime<Utc>,
    /// Whether `members` is the whole team. Otherwise it is the caller alone.
    pub whole_team: bool,
    /// People and what they used, without agents and closed accounts.
    pub members: Vec<MemberUsage>,
}

/// Errors returned by the team usage service.
#[derive(Debug, thiserror::Error)]
pub enum TeamUsageError {
    /// The caller isn't a person, so there is no usage of their own to show.
    #[error("only a signed-in person has usage")]
    NotAPerson,
    /// Any other internal error.
    #[error("internal team usage error: {0:?}")]
    Internal(rootcause::Report),
}
