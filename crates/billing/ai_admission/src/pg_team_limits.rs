//! The sizes a team's admins set for its members' daily limits, in
//! `bot_team_limit`. They only lower what the platform allows: a size above it
//! is refused, and one the platform's own size dropped below since has no
//! effect ([`crate::bot_limit::LimitSizes::resolve`]).

use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::{PgPool, Postgres, Transaction};

use crate::bot_limit::LimitSizes;
use crate::pg_bot_limits::LIMIT_CHANGED_CHANNEL;

#[cfg(test)]
mod test;

/// A member's size, as their team's admins see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberLimit {
    /// The member.
    pub user_id: String,
    /// What the admins set for them alone.
    pub limit_micros: Option<i64>,
    /// The most the admins can set for them.
    pub allowed_micros: i64,
}

/// A team's sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamLimits {
    /// What the admins set for every member without a size of their own.
    pub limit_micros: Option<i64>,
    /// The most the admins can set for the team.
    pub allowed_micros: i64,
    /// The people of the team.
    pub members: Vec<MemberLimit>,
}

/// Why a team's sizes can't be read or changed.
#[derive(Debug, thiserror::Error)]
pub enum TeamLimitError {
    /// The caller administers no team.
    #[error("Only a team's owner and admins can see and set its bots' limits.")]
    NotAdmin,
    /// Not a person of the team.
    #[error("This person isn't in your team.")]
    NotMember,
    /// A size below zero or above what the platform allows.
    #[error("The limit must be between $0 and what Rox allows for them.")]
    OutOfRange {
        /// The most that can be set.
        allowed_micros: i64,
    },
    /// The store failed.
    #[error("the team's limits are unavailable")]
    Store(#[from] sqlx::Error),
}

/// The team `admin` is an owner or admin of, for the transaction's time.
async fn administered(
    tx: &mut Transaction<'_, Postgres>,
    admin: &RoxUserIdStr<'_>,
) -> Result<Uuid, TeamLimitError> {
    sqlx::query_scalar!(
        r#"
        SELECT team_id FROM team_user
        WHERE user_id = $1 AND team_role IN ('owner', 'admin')
        FOR SHARE
        "#,
        admin.as_ref(),
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(TeamLimitError::NotAdmin)
}

async fn read(
    tx: &mut Transaction<'_, Postgres>,
    team: Uuid,
) -> Result<TeamLimits, TeamLimitError> {
    let sizes = sqlx::query!(
        r#"
        SELECT (SELECT limit_micros FROM bot_daily_limit
                WHERE user_id IS NULL AND team_id IS NULL) AS of_platform,
               (SELECT limit_micros FROM bot_daily_limit WHERE team_id = $1) AS of_team,
               (SELECT limit_micros FROM bot_team_limit
                WHERE team_id = $1 AND user_id IS NULL) AS by_admins
        "#,
        team,
    )
    .fetch_one(&mut **tx)
    .await?;
    let allowed = |user| {
        let sizes = LimitSizes {
            user,
            team: sizes.of_team,
            platform: sizes.of_platform,
            by_team_admins: None,
        };
        sizes.resolve().micros
    };
    let members = sqlx::query!(
        r#"
        SELECT member.user_id, own.limit_micros AS "of_user?", set_for.limit_micros AS "by_admins?"
        FROM team_user AS member
        JOIN "User" AS person ON person.id = member.user_id AND NOT person."isAgent"
        LEFT JOIN bot_daily_limit AS own ON own.user_id = member.user_id
        LEFT JOIN bot_team_limit AS set_for
            ON set_for.team_id = member.team_id AND set_for.user_id = member.user_id
        WHERE member.team_id = $1
        ORDER BY member.user_id
        "#,
        team,
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(TeamLimits {
        limit_micros: sizes.by_admins,
        allowed_micros: allowed(None),
        members: members
            .into_iter()
            .map(|member| MemberLimit {
                user_id: member.user_id,
                limit_micros: member.by_admins,
                allowed_micros: allowed(member.of_user),
            })
            .collect(),
    })
}

/// The sizes of the team `admin` administers.
#[tracing::instrument(name = "bot_limit.team_sizes", skip_all, err(level = "warn"))]
pub async fn team_limits(
    pool: &PgPool,
    admin: &RoxUserIdStr<'_>,
) -> Result<TeamLimits, TeamLimitError> {
    let mut tx = pool.begin().await?;
    let team = administered(&mut tx, admin).await?;
    let limits = read(&mut tx, team).await?;
    tx.commit().await?;
    Ok(limits)
}

/// Set the size for `member` of the team `admin` administers, or without one
/// for the whole team; `None` removes it. The sizes after that. Only for a
/// request the admin made in person.
#[tracing::instrument(name = "bot_limit.set_team_size", skip_all, err(level = "warn"))]
pub async fn set_team_limit(
    pool: &PgPool,
    admin: &RoxUserIdStr<'_>,
    member: Option<&str>,
    limit_micros: Option<i64>,
) -> Result<TeamLimits, TeamLimitError> {
    let mut tx = pool.begin().await?;
    let team = administered(&mut tx, admin).await?;
    let before = read(&mut tx, team).await?;
    let allowed_micros = match member {
        None => before.allowed_micros,
        Some(member) => {
            let found = before.members.iter().find(|found| found.user_id == member);
            found.ok_or(TeamLimitError::NotMember)?.allowed_micros
        }
    };
    if limit_micros.is_some_and(|micros| !(0..=allowed_micros).contains(&micros)) {
        return Err(TeamLimitError::OutOfRange { allowed_micros });
    }

    match limit_micros {
        Some(micros) => {
            sqlx::query!(
                r#"
                INSERT INTO bot_team_limit (team_id, user_id, limit_micros, set_by)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT ON CONSTRAINT bot_team_limit_scope_unique DO UPDATE
                SET limit_micros = EXCLUDED.limit_micros, set_by = EXCLUDED.set_by,
                    updated_at = now()
                "#,
                team,
                member,
                micros,
                admin.as_ref(),
            )
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query!(
                r#"
                DELETE FROM bot_team_limit
                WHERE team_id = $1 AND user_id IS NOT DISTINCT FROM $2
                "#,
                team,
                member,
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query!("SELECT pg_notify($1, '')", LIMIT_CHANGED_CHANNEL)
        .execute(&mut *tx)
        .await?;
    let after = read(&mut tx, team).await?;
    tx.commit().await?;
    Ok(after)
}
