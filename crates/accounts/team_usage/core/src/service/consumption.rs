//! Team consumption service implementation.

#[cfg(test)]
mod test;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, Utc};
use entity_access_core::models::{EntityAccessReceipt, OwnerTeamRole};
use tracing::Instrument;
use uuid::Uuid;

use crate::ports::{ReadReportError, TeamConsumptionRepo, TeamConsumptionService};
use crate::report::{ReportPeriod, TeamConsumption, TeamConsumptionError};

/// Concrete team consumption service backed by a [`TeamConsumptionRepo`].
///
/// One report per team is read at a time. A year of a large team takes seconds,
/// and someone trying out periods must not take up the service's connections.
#[derive(Debug)]
pub struct TeamConsumptionServiceImpl<R> {
    repo: R,
    reading: Mutex<HashMap<Uuid, Arc<Turn>>>,
}

/// Held while a team's report is read.
type Turn = tokio::sync::Mutex<()>;

impl<R: TeamConsumptionRepo> TeamConsumptionServiceImpl<R> {
    /// Create a team consumption service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self {
            repo,
            reading: Mutex::default(),
        }
    }

    /// The team's turn. Drops the turns nobody holds or waits for.
    fn turn(&self, team_id: Uuid) -> Arc<Turn> {
        let mut reading = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
        reading.retain(|_, turn| Arc::strong_count(turn) > 1);
        reading.entry(team_id).or_default().clone()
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
        let turn = self.turn(team_id);
        let _reading = turn
            .lock()
            .instrument(tracing::info_span!("team_usage.consumption.queue"))
            .await;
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
