//! Team usage service implementation.

#[cfg(test)]
mod test;

use chrono::{DateTime, TimeDelta, Utc};
use entity_access_core::models::{AdminTeamRole, EntityAccessReceipt, MemberTeamRole};
use uuid::Uuid;

use crate::models::{TeamUsage, TeamUsageError, USAGE_DAYS};
use crate::ports::{TeamUsageRepo, TeamUsageService, UsageScope};

/// Concrete team usage service backed by a [`TeamUsageRepo`].
#[derive(Debug, Clone)]
pub struct TeamUsageServiceImpl<R> {
    repo: R,
}

impl<R: TeamUsageRepo> TeamUsageServiceImpl<R> {
    /// Create a team usage service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> TeamUsageError {
    TeamUsageError::Internal(rootcause::Report::new(error).into_dynamic())
}

impl<R: TeamUsageRepo> TeamUsageService for TeamUsageServiceImpl<R> {
    #[tracing::instrument(err, skip_all, fields(
        team_id = %team.entity().entity_id,
        whole_team = tracing::field::Empty,
        members = tracing::field::Empty,
    ))]
    async fn team_usage(
        &self,
        team: EntityAccessReceipt<MemberTeamRole>,
        now: DateTime<Utc>,
    ) -> Result<TeamUsage, TeamUsageError> {
        let person = team
            .get_authenticated_user()
            .map_err(|_| TeamUsageError::NotAPerson)?
            .clone();
        let team_id = Uuid::parse_str(&team.entity().entity_id).map_err(internal)?;
        let whole_team = team.entity_permission().satisfies::<AdminTeamRole>();
        let scope = if whole_team {
            UsageScope::Team
        } else {
            UsageScope::Member(person)
        };
        let since = now - TimeDelta::days(USAGE_DAYS);

        let members = self
            .repo
            .usage(team_id, &scope, since)
            .await
            .map_err(internal)?;

        let span = tracing::Span::current();
        span.record("whole_team", whole_team);
        span.record("members", members.len());
        Ok(TeamUsage {
            since,
            until: now,
            whole_team,
            members,
        })
    }
}
