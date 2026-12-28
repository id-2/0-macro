//! Ports (trait contracts) for the team usage domain.

use chrono::{DateTime, Utc};
use entity_access_core::models::{EntityAccessReceipt, MemberTeamRole};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{MemberUsage, TeamUsage, TeamUsageError};

/// Whose usage to read.
#[derive(Debug, Clone, PartialEq)]
pub enum UsageScope {
    /// Every person on the team.
    Team,
    /// One person on the team.
    Member(RoxUserIdStr<'static>),
}

/// Outbound port that reads recorded usage.
pub trait TeamUsageRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// Usage of `scope`'s people on `team_id`, with AI usage from `since` on.
    fn usage(
        &self,
        team_id: Uuid,
        scope: &UsageScope,
        since: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<MemberUsage>, Self::Err>> + Send;
}

/// Inbound service port: team usage for drivers (HTTP).
pub trait TeamUsageService: Send + Sync + 'static {
    /// The usage the receipt's holder may see on the receipt's team at `now`:
    /// everyone's for an admin or the owner, their own for anyone else.
    fn team_usage(
        &self,
        team: EntityAccessReceipt<MemberTeamRole>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<TeamUsage, TeamUsageError>> + Send;
}
