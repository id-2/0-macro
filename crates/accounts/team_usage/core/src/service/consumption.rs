//! Team consumption service implementation.

#[cfg(test)]
mod test;

use chrono::{DateTime, Utc};
use entity_access_core::models::{EntityAccessReceipt, OwnerTeamRole};
use uuid::Uuid;

use crate::ports::{ReadReportError, TeamConsumptionRepo, TeamConsumptionService};
use crate::report::{ReportPeriod, TeamConsumption, TeamConsumptionError};

/// Concrete team consumption service backed by a [`TeamConsumptionRepo`].
#[derive(Debug)]
pub struct TeamConsumptionServiceImpl<R> {
    repo: R,
}

impl<R: TeamConsumptionRepo> TeamConsumptionServiceImpl<R> {
    /// Create a team consumption service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> TeamConsumptionError {
    TeamConsumptionError::Internal(rootcause::Report::new(error).into_dynamic())
}

impl<R: TeamConsumptionRepo> TeamConsumptionService for TeamConsumptionServiceImpl<R> {
    #[tracing::instrument(name = "team_usage.consumption", err, skip_all, fields(
        team_id = %team.entity().entity_id,
        from = %period.from(),
        to = %period.to(),
        members = tracing::field::Empty,
        days = tracing::field::Empty,
        resources = tracing::field::Empty,
    ))]
    async fn team_consumption(
        &self,
        team: EntityAccessReceipt<OwnerTeamRole>,
        period: ReportPeriod,
        now: DateTime<Utc>,
    ) -> Result<TeamConsumption, TeamConsumptionError> {
        let team_id = Uuid::parse_str(&team.entity().entity_id).map_err(internal)?;
        let rows = self
            .repo
            .consumption(team_id, period)
            .await
            .map_err(|error| match error {
                ReadReportError::TooSlow => TeamConsumptionError::TooSlow,
                ReadReportError::Other(error) => internal(error),
            })?;
        let report = TeamConsumption::new(period, now, rows);

        let span = tracing::Span::current();
        span.record("members", report.members.len());
        span.record("days", report.team.days.len());
        span.record("resources", report.team.resources.len());
        Ok(report)
    }
}
