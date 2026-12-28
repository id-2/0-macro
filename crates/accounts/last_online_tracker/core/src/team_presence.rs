//! Who on a team is online, and when everyone else was last seen.

#[cfg(test)]
mod test;

use chrono::{DateTime, TimeDelta, Utc};
use entity_access_core::models::{EntityAccessReceipt, MemberTeamRole};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ports::{LastOnlineRepo, SystemTime};

/// A person counts as online this long after their client's last ping, so one
/// missed ping doesn't take them offline.
const ONLINE_WINDOW: TimeDelta = TimeDelta::seconds(150);

/// One team member's presence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberPresence {
    /// The member.
    #[schema(value_type = String)]
    pub user_id: RoxUserIdStr<'static>,
    /// Whether a signed-in client of theirs is connected now.
    pub online: bool,
    /// When a signed-in client of theirs was last connected. This is not the
    /// time of a login. Absent when none has been recorded.
    pub last_seen_at: Option<DateTime<Utc>>,
}

/// The presence of a team's people. Agents are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamPresence {
    /// When this was read.
    pub checked_at: DateTime<Utc>,
    /// Every person on the team, in no particular order.
    pub members: Vec<TeamMemberPresence>,
}

/// A person on a team and the last time the database has them connected. That
/// record is hourly but, unlike [`LastOnlineRepo`]'s, never expires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenTeamMember {
    /// The person.
    pub user_id: RoxUserIdStr<'static>,
    /// The database's last record.
    pub seen_at: Option<DateTime<Utc>>,
}

/// Reads a team's people.
pub trait TeamSeenRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The people on the team, without its agents and closed accounts.
    fn team_people(
        &self,
        team_id: Uuid,
    ) -> impl Future<Output = Result<Vec<SeenTeamMember>, Self::Err>> + Send;
}

/// Why presence could not be read.
#[derive(Debug, thiserror::Error)]
pub enum TeamPresenceError {
    /// Any internal error.
    #[error("internal team presence error: {0:?}")]
    Internal(Report),
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> TeamPresenceError {
    TeamPresenceError::Internal(Report::new(error).into_dynamic())
}

/// Presence for a team's own members.
pub trait TeamPresenceService: Send + Sync + 'static {
    /// The presence of the people on the receipt's team.
    fn team_presence(
        &self,
        team: EntityAccessReceipt<MemberTeamRole>,
    ) -> impl Future<Output = Result<TeamPresence, TeamPresenceError>> + Send;
}

/// [`TeamPresenceService`] over the gateway's live records and the database.
pub struct TeamPresenceServiceImpl<T, L, S> {
    time: T,
    last_online: L,
    seen: S,
}

impl<T: SystemTime, L: LastOnlineRepo, S: TeamSeenRepo> TeamPresenceServiceImpl<T, L, S> {
    /// Create the service.
    pub fn new(time: T, last_online: L, seen: S) -> Self {
        Self {
            time,
            last_online,
            seen,
        }
    }

    async fn read(&self, team_id: Uuid) -> Result<TeamPresence, TeamPresenceError> {
        let people = self.seen.team_people(team_id).await.map_err(internal)?;
        let ids: Vec<_> = people.iter().map(|person| person.user_id.clone()).collect();
        let live = self
            .last_online
            .get_last_online_many(&ids)
            .await
            .map_err(TeamPresenceError::Internal)?;
        let now = self.time.now();

        let members = people
            .into_iter()
            .zip(live)
            .map(|(person, live)| TeamMemberPresence {
                user_id: person.user_id,
                online: live.is_some_and(|at| now - at < ONLINE_WINDOW),
                last_seen_at: live.max(person.seen_at),
            })
            .collect();
        Ok(TeamPresence {
            checked_at: now,
            members,
        })
    }
}

impl<T: SystemTime, L: LastOnlineRepo, S: TeamSeenRepo> TeamPresenceService
    for TeamPresenceServiceImpl<T, L, S>
{
    #[tracing::instrument(err, skip_all, fields(team_id = %team.entity().entity_id))]
    async fn team_presence(
        &self,
        team: EntityAccessReceipt<MemberTeamRole>,
    ) -> Result<TeamPresence, TeamPresenceError> {
        let team_id = Uuid::parse_str(&team.entity().entity_id).map_err(internal)?;
        self.read(team_id).await
    }
}
