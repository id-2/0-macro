//! PostgreSQL implementation of the [`TeamUsageRepo`] port.

mod consumption;
#[cfg(test)]
mod test;

use chrono::{DateTime, Utc};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::PgPool;
use uuid::Uuid;

use team_usage_core::models::{ConnectedModel, MemberDisk, MemberUsage};
use team_usage_core::ports::{TeamUsageRepo, UsageScope};

/// PostgreSQL-backed usage reader.
#[derive(Clone)]
pub struct PgTeamUsageRepo {
    pool: PgPool,
}

impl PgTeamUsageRepo {
    /// Create a repository backed by the given connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn decode(error: impl std::error::Error + Send + Sync + 'static) -> sqlx::Error {
    sqlx::Error::Decode(Box::new(error))
}

/// A count or size, which the database keeps as a signed number.
fn count(value: i64) -> Result<u64, sqlx::Error> {
    u64::try_from(value).map_err(decode)
}

impl TeamUsageRepo for PgTeamUsageRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(err, skip_all, fields(%team_id))]
    async fn usage(
        &self,
        team_id: Uuid,
        scope: &UsageScope,
        since: DateTime<Utc>,
    ) -> Result<Vec<MemberUsage>, Self::Err> {
        let only = match scope {
            UsageScope::Team => None,
            UsageScope::Member(user_id) => Some(user_id.as_ref()),
        };
        // A large team's calls of the period can be millions of rows, so a
        // read that takes too long gives its connection back.
        let mut transaction = self.pool.begin().await?;
        sqlx::query!("SET LOCAL statement_timeout = '15s'")
            .execute(&mut *transaction)
            .await?;
        // Each member is one range of an `ai_usage` index on (user_id,
        // created_at) from `since` on, matched to their stays on the team; the
        // other tables are keyed lookups.
        let rows = sqlx::query!(
            r#"
            WITH seat AS MATERIALIZED (
                -- A change of role ends one interval and starts the next.
                SELECT history.user_profile_id as user_id,
                       MIN(history.valid_from) as counted_since,
                       range_agg(tstzrange(history.valid_from, history.valid_until)) as during
                FROM owner_team_membership_history history
                WHERE history.team_id = $1
                  AND ($3::text IS NULL OR history.user_profile_id = $3)
                GROUP BY history.user_profile_id
            )
            SELECT
                member.user_id,
                seat.counted_since as "counted_since?",
                ai.input_tokens as "input_tokens!",
                ai.output_tokens as "output_tokens!",
                ai.cached_tokens as "cached_tokens!",
                ai.agent_sessions as "agent_sessions!",
                ai.routine_runs as "routine_runs!",
                disk.used_bytes as "used_bytes?",
                disk.quota_bytes as "quota_bytes?",
                disk.usage_complete as "usage_complete?",
                EXISTS (
                    SELECT 1 FROM harness_account_logins login
                    WHERE login.signed_in_by = member.user_id
                      AND login.provider = 'claude'
                      AND login.signed_out_at IS NULL
                      AND (login.expires_at IS NULL OR login.expires_at > now())
                ) as "claude!",
                EXISTS (
                    SELECT 1 FROM codex_connections codex
                    WHERE codex.user_id = member.user_id
                      AND codex.encrypted_state IS NOT NULL
                ) as "codex!",
                EXISTS (
                    SELECT 1 FROM cursor_configs cursor_config
                    WHERE cursor_config.user_id = member.user_id
                ) as "cursor!"
            FROM team_user member
            JOIN "User" person ON person.id = member.user_id
            LEFT JOIN seat ON seat.user_id = member.user_id
            CROSS JOIN LATERAL (
                SELECT
                    COALESCE(SUM(usage.input_tokens), 0)::bigint as input_tokens,
                    COALESCE(SUM(usage.output_tokens), 0)::bigint as output_tokens,
                    COALESCE(SUM(
                        usage.cache_read_input_tokens + usage.cache_write_input_tokens
                    ), 0)::bigint as cached_tokens,
                    COUNT(DISTINCT usage.agent_session_id) as agent_sessions,
                    COUNT(DISTINCT usage.routine_run_id) as routine_runs
                FROM unnest(seat.during) as stay(during)
                JOIN ai_usage usage
                  ON usage.user_id = member.user_id
                 -- Bounds the index range by itself: the planner can't use a
                 -- stay's own start for that.
                 AND usage.created_at >= $2
                 AND usage.created_at >= lower(stay.during)
                 AND usage.created_at < COALESCE(upper(stay.during), 'infinity')
            ) ai
            LEFT JOIN account_user_links link ON link.user_profile_id = member.user_id
            LEFT JOIN storage_accounts disk
                ON disk.owner_kind = 'account' AND disk.owner_id = link.account_id
            WHERE member.team_id = $1
              AND ($3::text IS NULL OR member.user_id = $3)
              AND NOT person."isAgent"
              AND person."deactivatedAt" IS NULL
            ORDER BY member.user_id
            "#,
            team_id,
            since,
            only,
        )
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;

        rows.into_iter()
            .map(|row| {
                Ok(MemberUsage {
                    user_id: RoxUserIdStr::parse_from_str(&row.user_id)
                        .map_err(decode)?
                        .into_owned(),
                    counted_since: row.counted_since,
                    input_tokens: count(row.input_tokens)?,
                    output_tokens: count(row.output_tokens)?,
                    cached_tokens: count(row.cached_tokens)?,
                    agent_sessions: count(row.agent_sessions)?,
                    routine_runs: count(row.routine_runs)?,
                    disk: match (row.used_bytes, row.quota_bytes, row.usage_complete) {
                        (Some(used_bytes), Some(quota_bytes), Some(complete)) => Some(MemberDisk {
                            used_bytes: count(used_bytes)?,
                            quota_bytes: count(quota_bytes)?,
                            complete,
                        }),
                        _ => None,
                    },
                    connected_models: [
                        (row.claude, ConnectedModel::Claude),
                        (row.codex, ConnectedModel::Codex),
                        (row.cursor, ConnectedModel::Cursor),
                    ]
                    .into_iter()
                    .filter_map(|(connected, model)| connected.then_some(model))
                    .collect(),
                })
            })
            .collect()
    }
}
