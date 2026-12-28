//! Ports (trait contracts) for the team usage domain.

use chrono::{DateTime, Utc};
use entity_access_core::models::{EntityAccessReceipt, MemberTeamRole, OwnerTeamRole};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{MemberUsage, TeamUsage, TeamUsageError};
use crate::report::{ReportPeriod, ReportRows, TeamConsumption, TeamConsumptionError};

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

/// Why a report's rows could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ReadReportError<E> {
    /// The read ran into its time limit.
    #[error("the read took too long")]
    TooSlow,
    /// Anything else.
    #[error(transparent)]
    Other(#[from] E),
}

/// Outbound port that reads what a team consumed over a period.
pub trait TeamConsumptionRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// What everyone used in `period` while they were on `team_id`, and
    /// nothing they used outside it.
    fn consumption(
        &self,
        team_id: Uuid,
        period: ReportPeriod,
    ) -> impl Future<Output = Result<ReportRows, ReadReportError<Self::Err>>> + Send;
}

/// Inbound service port: a team's consumption for drivers (HTTP).
pub trait TeamConsumptionService: Send + Sync + 'static {
    /// What the receipt's team consumed in `period`, read at `now`.
    fn team_consumption(
        &self,
        team: EntityAccessReceipt<OwnerTeamRole>,
        period: ReportPeriod,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<TeamConsumption, TeamConsumptionError>> + Send;
}
