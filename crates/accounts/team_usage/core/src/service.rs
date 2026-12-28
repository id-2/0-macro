//! Team usage service implementation.

mod consumption;
#[cfg(test)]
mod test;

pub use consumption::TeamConsumptionServiceImpl;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, TimeDelta, Utc};
use entity_access_core::models::{AdminTeamRole, EntityAccessReceipt, MemberTeamRole};
use uuid::Uuid;

use crate::models::{TEAM_USAGE_FRESH, TeamUsage, TeamUsageError, USAGE_DAYS};
use crate::ports::{TeamUsageRepo, TeamUsageService, UsageScope};

/// Concrete team usage service backed by a [`TeamUsageRepo`].
///
/// A whole team's usage is kept in memory for [`TEAM_USAGE_FRESH`], and people
/// who ask for the same team at once wait for one read.
#[derive(Debug)]
pub struct TeamUsageServiceImpl<R> {
    repo: R,
    whole_teams: Mutex<HashMap<Uuid, Arc<LastRead>>>,
}

/// The last read of a whole team, locked while it is read anew.
type LastRead = tokio::sync::Mutex<Option<TeamUsage>>;

fn is_fresh(usage: &TeamUsage, now: DateTime<Utc>) -> bool {
    now - usage.until < TEAM_USAGE_FRESH
}

impl<R: TeamUsageRepo> TeamUsageServiceImpl<R> {
    /// Create a team usage service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self {
            repo,
            whole_teams: Mutex::default(),
        }
    }

    /// The team's last read. Drops other teams' stale ones, so memory holds
    /// only teams looked at in the last few minutes.
    fn last_read(&self, team_id: Uuid, now: DateTime<Utc>) -> Arc<LastRead> {
        let mut teams = self
            .whole_teams
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        teams.retain(|_, last| {
            // Someone waiting for a read shares the slot.
            Arc::strong_count(last) > 1
                || last
                    .try_lock()
                    .is_ok_and(|usage| usage.as_ref().is_some_and(|it| is_fresh(it, now)))
        });
        teams.entry(team_id).or_default().clone()
    }

    async fn read(
        &self,
        team_id: Uuid,
        scope: UsageScope,
        now: DateTime<Utc>,
    ) -> Result<TeamUsage, TeamUsageError> {
        let since = now - TimeDelta::days(USAGE_DAYS);
        let members = self
            .repo
            .usage(team_id, &scope, since)
            .await
            .map_err(internal)?;
        Ok(TeamUsage {
            since,
            until: now,
            whole_team: scope == UsageScope::Team,
            members,
        })
    }
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> TeamUsageError {
    TeamUsageError::Internal(rootcause::Report::new(error).into_dynamic())
}

impl<R: TeamUsageRepo> TeamUsageService for TeamUsageServiceImpl<R> {
    #[tracing::instrument(err, skip_all, fields(
        team_id = %team.entity().entity_id,
        whole_team = tracing::field::Empty,
        cached = tracing::field::Empty,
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
        let span = tracing::Span::current();
        span.record("whole_team", whole_team);

        let usage = if whole_team {
            let last = self.last_read(team_id, now);
            let mut last = last.lock().await;
            match last.as_ref().filter(|usage| is_fresh(usage, now)) {
                Some(usage) => {
                    span.record("cached", true);
                    usage.clone()
                }
                None => {
                    span.record("cached", false);
                    let usage = self.read(team_id, UsageScope::Team, now).await?;
                    last.insert(usage).clone()
                }
            }
        } else {
            self.read(team_id, UsageScope::Member(person), now).await?
        };

        span.record("members", usage.members.len());
        Ok(usage)
    }
}
