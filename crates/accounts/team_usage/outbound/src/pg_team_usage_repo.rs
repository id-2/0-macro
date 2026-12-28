//! PostgreSQL implementation of the [`TeamUsageRepo`] port.

#[cfg(test)]
mod test;

use chrono::{DateTime, Utc};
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
        // Each member is one range of `ai_usage_user_id_created_at_idx`; the
        // other tables are keyed lookups.
        let rows = sqlx::query!(
            r#"
            SELECT
                member.user_id,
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
            CROSS JOIN LATERAL (
                SELECT
                    COALESCE(SUM(usage.input_tokens), 0)::bigint as input_tokens,
                    COALESCE(SUM(usage.output_tokens), 0)::bigint as output_tokens,
                    COALESCE(SUM(
                        usage.cache_read_input_tokens + usage.cache_write_input_tokens
                    ), 0)::bigint as cached_tokens,
                    COUNT(DISTINCT usage.agent_session_id) as agent_sessions,
                    COUNT(DISTINCT usage.routine_run_id) as routine_runs
                FROM ai_usage usage
                WHERE usage.user_id = member.user_id AND usage.created_at >= $2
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
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| MemberUsage {
                user_id: row.user_id,
                input_tokens: row.input_tokens,
                output_tokens: row.output_tokens,
                cached_tokens: row.cached_tokens,
                agent_sessions: row.agent_sessions,
                routine_runs: row.routine_runs,
                disk: match (row.used_bytes, row.quota_bytes, row.usage_complete) {
                    (Some(used_bytes), Some(quota_bytes), Some(complete)) => Some(MemberDisk {
                        used_bytes,
                        quota_bytes,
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
            .collect())
    }
}
