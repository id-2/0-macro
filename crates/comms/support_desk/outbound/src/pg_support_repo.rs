//! PostgreSQL implementation of [`SupportRepo`].

#[cfg(test)]
mod test;

use anyhow::Context;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use support_desk_core::{
    models::{SupportChannelSummary, SupportLastMessage, SupportTeam},
    ports::{SupportChannelName, SupportRepo},
};
use uuid::Uuid;

/// Postgres-backed support channels.
#[derive(Debug, Clone)]
pub struct PgSupportRepo {
    pool: PgPool,
}

impl PgSupportRepo {
    /// Create a repository backed by the provided pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl SupportRepo for PgSupportRepo {
    #[tracing::instrument(err, skip_all)]
    async fn list_channels(
        &self,
        support_user: &RoxUserIdStr<'_>,
        operator: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Vec<SupportChannelSummary>> {
        let rows = sqlx::query!(
            r#"
            SELECT
                sc.channel_id,
                t.id AS team_id,
                t.name AS team_name,
                t.slug AS team_slug,
                members.count AS "member_count!",
                unread.count AS "unread_count!",
                last.sender_id AS "last_sender_id?",
                last.content AS "last_content?",
                last.created_at AS "last_created_at?"
            FROM support_channel sc
            JOIN team t ON t.id = sc.team_id AND t.archived_at IS NULL
            LEFT JOIN support_channel_read r
                ON r.channel_id = sc.channel_id AND r.operator_id = $2
            CROSS JOIN LATERAL (
                SELECT COUNT(*) AS count
                FROM comms_channel_participants p
                WHERE p.channel_id = sc.channel_id
                  AND p.left_at IS NULL
                  AND p.user_id <> $1
            ) members
            CROSS JOIN LATERAL (
                SELECT COUNT(*) AS count
                FROM comms_messages m
                WHERE m.channel_message_parent_id = sc.channel_id
                  AND m.deleted_at IS NULL
                  AND m.kind = 'message'
                  AND m.sender_id <> $1
                  AND m.sender_id <> $2
                  AND (r.last_read_at IS NULL OR m.created_at > r.last_read_at)
            ) unread
            LEFT JOIN LATERAL (
                SELECT m.sender_id, LEFT(m.content, 300) AS content, m.created_at
                FROM comms_messages m
                WHERE m.channel_message_parent_id = sc.channel_id
                  AND m.deleted_at IS NULL
                  AND m.kind = 'message'
                ORDER BY m.created_at DESC, m.id DESC
                LIMIT 1
            ) last ON TRUE
            ORDER BY last.created_at DESC NULLS LAST, t.name, t.id
            "#,
            support_user.as_ref(),
            operator.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list support channels")?;

        Ok(rows
            .into_iter()
            .map(|row| {
                let team = SupportTeam {
                    id: row.team_id,
                    name: row.team_name,
                    slug: row.team_slug,
                };
                SupportChannelSummary {
                    channel_id: row.channel_id,
                    team_id: team.id,
                    team_handle: team.handle().to_owned(),
                    team_name: team.name,
                    member_count: row.member_count,
                    unread_count: row.unread_count,
                    last_message: row
                        .last_sender_id
                        .zip(row.last_content)
                        .zip(row.last_created_at)
                        .map(|((sender_id, content), created_at)| SupportLastMessage {
                            sender_id,
                            content,
                            created_at,
                        }),
                }
            })
            .collect())
    }

    #[tracing::instrument(err, skip(self))]
    async fn is_support_channel(&self, channel_id: Uuid) -> anyhow::Result<bool> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM support_channel sc
                JOIN team t ON t.id = sc.team_id AND t.archived_at IS NULL
                WHERE sc.channel_id = $1
            ) AS "exists!"
            "#,
            channel_id,
        )
        .fetch_one(&self.pool)
        .await
        .context("unable to look up a support channel")
    }

    #[tracing::instrument(err, skip_all)]
    async fn channel_of_member(&self, user: &RoxUserIdStr<'_>) -> anyhow::Result<Option<Uuid>> {
        sqlx::query_scalar!(
            r#"
            SELECT sc.channel_id
            FROM team_user tu
            JOIN support_channel sc ON sc.team_id = tu.team_id
            JOIN team t ON t.id = sc.team_id AND t.archived_at IS NULL
            JOIN comms_channel_participants p
                ON p.channel_id = sc.channel_id
               AND p.user_id = tu.user_id
               AND p.left_at IS NULL
            WHERE tu.user_id = $1
            "#,
            user.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .context("unable to find a member's support channel")
    }

    #[tracing::instrument(err, skip(self))]
    async fn participants(&self, channel_id: Uuid) -> anyhow::Result<Vec<RoxUserIdStr<'static>>> {
        let ids = sqlx::query_scalar!(
            r#"
            SELECT user_id
            FROM comms_channel_participants
            WHERE channel_id = $1 AND left_at IS NULL
            ORDER BY joined_at, user_id
            "#,
            channel_id,
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list support channel participants")?;
        // Bots can join a channel too; they have no presence.
        Ok(ids
            .into_iter()
            .filter_map(|id| RoxUserIdStr::try_from(id).ok())
            .collect())
    }

    #[tracing::instrument(err, skip(self, operator))]
    async fn mark_read(&self, channel_id: Uuid, operator: &RoxUserIdStr<'_>) -> anyhow::Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO support_channel_read (channel_id, operator_id, last_read_at)
            VALUES ($1, $2, now())
            ON CONFLICT (channel_id, operator_id)
            DO UPDATE SET last_read_at = EXCLUDED.last_read_at
            "#,
            channel_id,
            operator.as_ref(),
        )
        .execute(&self.pool)
        .await
        .context("unable to mark a support channel read")?;
        Ok(())
    }

    #[tracing::instrument(err, skip(self, operator))]
    async fn record_reply(
        &self,
        message_id: Uuid,
        operator: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO support_reply_author (message_id, operator_id)
            VALUES ($1, $2)
            ON CONFLICT (message_id) DO NOTHING
            "#,
            message_id,
            operator.as_ref(),
        )
        .execute(&self.pool)
        .await
        .context("unable to record a support reply's author")?;
        Ok(())
    }

    #[tracing::instrument(err, skip_all)]
    async fn user_exists(&self, user: &RoxUserIdStr<'_>) -> anyhow::Result<bool> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM "User" WHERE id = $1) AS "exists!""#,
            user.as_ref(),
        )
        .fetch_one(&self.pool)
        .await
        .context("unable to look up the support account")
    }

    #[tracing::instrument(err, skip(self))]
    async fn teams_without_channel(&self, limit: i64) -> anyhow::Result<Vec<SupportTeam>> {
        sqlx::query_as!(
            SupportTeam,
            r#"
            SELECT t.id, t.name, t.slug
            FROM team t
            WHERE t.archived_at IS NULL
              AND NOT EXISTS (SELECT 1 FROM support_channel sc WHERE sc.team_id = t.id)
            ORDER BY t.id
            LIMIT $1
            "#,
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list teams without a support channel")
    }

    #[tracing::instrument(err, skip_all, fields(team_id = %team.id))]
    async fn create_channel(
        &self,
        team: &SupportTeam,
        support_user: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Option<Uuid>> {
        let mut transaction = self.pool.begin().await?;
        // Instances run the same round. The team's row lock lets one of them
        // create the channel; the others then see it.
        let locked = sqlx::query_scalar!(
            r#"
            SELECT id FROM team
            WHERE id = $1 AND archived_at IS NULL
            FOR NO KEY UPDATE
            "#,
            team.id,
        )
        .fetch_optional(&mut *transaction)
        .await
        .context("unable to lock the team")?;
        let exists = sqlx::query_scalar!(
            r#"SELECT channel_id FROM support_channel WHERE team_id = $1"#,
            team.id,
        )
        .fetch_optional(&mut *transaction)
        .await
        .context("unable to recheck the team's support channel")?;
        if locked.is_none() || exists.is_some() {
            return Ok(None);
        }

        let channel_id = rox_uuid::generate_uuid_v7();
        sqlx::query!(
            r#"
            INSERT INTO comms_channels (id, name, owner_id, team_id, channel_type, auto_join_team)
            VALUES ($1, $2, $3, $4, 'team', TRUE)
            "#,
            channel_id,
            team.channel_name(),
            support_user.as_ref(),
            team.id,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to create a support channel")?;
        sqlx::query!(
            r#"
            INSERT INTO comms_channel_participants (channel_id, role, user_id)
            VALUES ($1, 'owner', $2)
            "#,
            channel_id,
            support_user.as_ref(),
        )
        .execute(&mut *transaction)
        .await
        .context("unable to add support to its channel")?;
        sqlx::query!(
            r#"
            INSERT INTO comms_channel_participants (channel_id, role, user_id)
            SELECT $1, 'member', user_id FROM team_user WHERE team_id = $2
            ON CONFLICT (channel_id, user_id) DO NOTHING
            "#,
            channel_id,
            team.id,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to add the team to its support channel")?;
        sqlx::query!(
            r#"INSERT INTO support_channel (team_id, channel_id) VALUES ($1, $2)"#,
            team.id,
            channel_id,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to link a support channel")?;
        transaction.commit().await?;
        Ok(Some(channel_id))
    }

    #[tracing::instrument(err, skip_all)]
    async fn add_missing_members(&self, support_user: &RoxUserIdStr<'_>) -> anyhow::Result<u64> {
        // Archiving a workspace closes every seat, support's too; restoring it
        // does not open them again.
        let result = sqlx::query!(
            r#"
            INSERT INTO comms_channel_participants AS p (channel_id, role, user_id)
            SELECT sc.channel_id, seat.role, seat.user_id
            FROM support_channel sc
            JOIN team t ON t.id = sc.team_id AND t.archived_at IS NULL
            CROSS JOIN LATERAL (
                SELECT 'member'::comms_participant_role AS role, tu.user_id
                FROM team_user tu
                WHERE tu.team_id = sc.team_id AND tu.user_id <> $1
                UNION ALL
                SELECT 'owner'::comms_participant_role, $1
            ) seat
            WHERE NOT EXISTS (
                SELECT 1 FROM comms_channel_participants current
                WHERE current.channel_id = sc.channel_id
                  AND current.user_id = seat.user_id
                  AND current.left_at IS NULL
            )
            ON CONFLICT (channel_id, user_id)
            DO UPDATE SET left_at = NULL
            WHERE p.left_at IS NOT NULL
            "#,
            support_user.as_ref(),
        )
        .execute(&self.pool)
        .await
        .context("unable to add team members to support channels")?;
        Ok(result.rows_affected())
    }

    #[tracing::instrument(err, skip(self))]
    async fn channel_names(&self) -> anyhow::Result<Vec<SupportChannelName>> {
        let rows = sqlx::query!(
            r#"
            SELECT sc.channel_id, c.name AS "stored!", t.id, t.name, t.slug
            FROM support_channel sc
            JOIN comms_channels c ON c.id = sc.channel_id
            JOIN team t ON t.id = sc.team_id AND t.archived_at IS NULL
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list support channel names")?;
        Ok(rows
            .into_iter()
            .map(|row| SupportChannelName {
                channel_id: row.channel_id,
                stored: row.stored,
                team: SupportTeam {
                    id: row.id,
                    name: row.name,
                    slug: row.slug,
                },
            })
            .collect())
    }

    #[tracing::instrument(err, skip(self, name))]
    async fn rename_channel(&self, channel_id: Uuid, name: &str) -> anyhow::Result<()> {
        sqlx::query!(
            r#"UPDATE comms_channels SET name = $2, updated_at = now() WHERE id = $1"#,
            channel_id,
            name,
        )
        .execute(&self.pool)
        .await
        .context("unable to rename a support channel")?;
        Ok(())
    }
}
