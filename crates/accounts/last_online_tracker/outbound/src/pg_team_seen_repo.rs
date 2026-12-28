//! PostgreSQL implementation of [`TeamSeenRepo`].

#[cfg(test)]
mod test;

use last_online_tracker_core::team_presence::{SeenTeamMember, TeamSeenRepo};
use rootcause::Report;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::PgPool;
use uuid::Uuid;

/// Reads a team's people from `team_user` and `user_last_seen`.
#[derive(Clone)]
pub struct PgTeamSeenRepo {
    pool: PgPool,
}

impl PgTeamSeenRepo {
    /// Create a repository backed by the given pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl TeamSeenRepo for PgTeamSeenRepo {
    #[tracing::instrument(err, skip_all, fields(%team_id))]
    async fn team_people(&self, team_id: Uuid) -> Result<Vec<SeenTeamMember>, Report> {
        let rows = sqlx::query!(
            r#"
            SELECT member.user_id, seen.seen_at as "seen_at?"
            FROM team_user member
            JOIN "User" person ON person.id = member.user_id
            LEFT JOIN user_last_seen seen ON seen.user_id = member.user_id
            WHERE member.team_id = $1
              AND NOT person."isAgent"
              AND person."deactivatedAt" IS NULL
            "#,
            team_id,
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(SeenTeamMember {
                    user_id: RoxUserIdStr::parse_from_str(&row.user_id)?.into_owned(),
                    seen_at: row.seen_at,
                })
            })
            .collect()
    }
}
