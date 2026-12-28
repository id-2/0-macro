//! PostgreSQL implementation of [`SupportRepo`].

#[cfg(test)]
mod test;

use anyhow::Context;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use support_desk_core::{
    models::{SupportChannelSummary, SupportClient, SupportLastMessage, SupportOwner},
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

/// The one owner a row names: the table allows neither none nor both.
fn owner(team_id: Option<Uuid>, user_id: Option<String>) -> anyhow::Result<SupportOwner> {
    match (team_id, user_id) {
        (Some(id), None) => Ok(SupportOwner::Team(id)),
        (None, Some(id)) => Ok(SupportOwner::Person(id)),
        _ => anyhow::bail!("a support channel must have exactly one owner"),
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
                sc.team_id,
                sc.user_id,
                COALESCE(t.name, COALESCE(
                    NULLIF(TRIM(CONCAT_WS(' ', i.first_name, i.last_name)), ''),
                    NULLIF(TRIM(u.name), ''),
                    CASE
                    WHEN ru.mailbox_handle_claimed_at IS NOT NULL THEN ru.username
                    ELSE SPLIT_PART(u.email, '@', 1)
                END
                )) AS "name!",
                COALESCE(t.slug, CASE
                    WHEN ru.mailbox_handle_claimed_at IS NOT NULL THEN ru.username
                    ELSE SPLIT_PART(u.email, '@', 1)
                END) AS "slug!",
                members.count AS "member_count!",
                unread.count AS "unread_count!",
                last.sender_id AS "last_sender_id?",
                last.content AS "last_content?",
                last.created_at AS "last_created_at?"
            FROM support_channel sc
            LEFT JOIN team t ON t.id = sc.team_id
            LEFT JOIN "User" u ON u.id = sc.user_id
            LEFT JOIN rox_user ru ON ru.id = u.rox_user_id
            LEFT JOIN rox_user_info i ON i.rox_user_id = ru.id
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
            WHERE t.archived_at IS NULL
            ORDER BY last.created_at DESC NULLS LAST, 4, sc.channel_id
            "#,
            support_user.as_ref(),
            operator.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list support channels")?;

        rows.into_iter()
            .map(|row| {
                let client = SupportClient {
                    owner: owner(row.team_id, row.user_id)?,
                    name: row.name,
                    slug: row.slug,
                };
                Ok(SupportChannelSummary {
                    channel_id: row.channel_id,
                    team_id: row.team_id,
                    team_handle: client.handle().to_owned(),
                    team_name: client.name,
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
                })
            })
            .collect()
    }

    #[tracing::instrument(err, skip(self))]
    async fn is_support_channel(&self, channel_id: Uuid) -> anyhow::Result<bool> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM support_channel sc
                LEFT JOIN team t ON t.id = sc.team_id
                WHERE sc.channel_id = $1 AND t.archived_at IS NULL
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
            FROM support_channel sc
            JOIN comms_channel_participants p
                ON p.channel_id = sc.channel_id
               AND p.user_id = $1
               AND p.left_at IS NULL
            LEFT JOIN team t ON t.id = sc.team_id
            LEFT JOIN team_user tu ON tu.team_id = sc.team_id AND tu.user_id = $1
            WHERE (tu.user_id IS NOT NULL AND t.archived_at IS NULL) OR sc.user_id = $1
            -- Someone who joined a workspace later keeps their own channel.
            ORDER BY sc.team_id IS NULL
            LIMIT 1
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
    async fn ensure_account(&self, user: &RoxUserIdStr<'_>, name: &str) -> anyhow::Result<bool> {
        let mut transaction = self.pool.begin().await?;
        // Instances run the same round; one creates the account and the others
        // then see it.
        sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended('support_desk.account', 0))")
            .fetch_one(&mut *transaction)
            .await
            .context("unable to lock the support account")?;
        let exists = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM "User" WHERE id = $1) AS "exists!""#,
            user.as_ref(),
        )
        .fetch_one(&mut *transaction)
        .await
        .context("unable to look up the support account")?;
        if exists {
            return Ok(false);
        }

        let rox_user_id = rox_uuid::generate_uuid_v7();
        let email = user.email_part();
        let email = email.as_ref();
        // The identity provider never hears of this account, so nobody can
        // sign in to it. Its username is its id, as agents have, so it cannot
        // clash with a person's. Support never pays; the placeholder keeps the
        // column unique.
        sqlx::query!(
            r#"
            INSERT INTO rox_user (id, username, email, stripe_customer_id, signup_confirmed)
            VALUES ($1, $2, $3, $4, TRUE)
            "#,
            rox_user_id,
            user.as_ref(),
            email,
            format!("cus_support_{rox_user_id}"),
        )
        .execute(&mut *transaction)
        .await
        .context("unable to create the support identity")?;
        sqlx::query!(
            r#"
            INSERT INTO rox_user_email_verification (rox_user_id, email, is_verified)
            VALUES ($1, $2, TRUE)
            "#,
            rox_user_id,
            email,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to record the support address")?;
        sqlx::query!(
            r#"INSERT INTO rox_user_info (rox_user_id, first_name) VALUES ($1, $2)"#,
            rox_user_id,
            name,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to name the support identity")?;
        sqlx::query!(
            r#"
            INSERT INTO "User" (id, email, name, "firstName", rox_user_id)
            VALUES ($1, $2, $3::text, $3::text, $4)
            "#,
            user.as_ref(),
            email,
            name,
            rox_user_id,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to create the support account")?;
        transaction.commit().await?;
        Ok(true)
    }

    #[tracing::instrument(err, skip_all)]
    async fn clients_without_channel(
        &self,
        staff: &[RoxUserIdStr<'static>],
        limit: i64,
    ) -> anyhow::Result<Vec<SupportClient>> {
        let teams = sqlx::query!(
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
        .context("unable to list teams without a support channel")?;
        let staff: Vec<String> = staff.iter().map(ToString::to_string).collect();
        // A person has one main profile. Further addresses, shared mailboxes,
        // agents, unfinished registrations, and closed accounts are not people
        // to talk to.
        let people = sqlx::query!(
            r#"
            SELECT u.id, CASE
                    WHEN ru.mailbox_handle_claimed_at IS NOT NULL THEN ru.username
                    ELSE SPLIT_PART(u.email, '@', 1)
                END AS "handle!", COALESCE(
                    NULLIF(TRIM(CONCAT_WS(' ', i.first_name, i.last_name)), ''),
                    NULLIF(TRIM(u.name), ''),
                    CASE
                    WHEN ru.mailbox_handle_claimed_at IS NOT NULL THEN ru.username
                    ELSE SPLIT_PART(u.email, '@', 1)
                END
                ) AS "name!"
            FROM "User" u
            JOIN rox_user ru ON ru.id = u.rox_user_id AND ru.signup_confirmed
            LEFT JOIN rox_user_info i ON i.rox_user_id = ru.id
            LEFT JOIN account_user_links l ON l.user_profile_id = u.id
            LEFT JOIN accounts a ON a.id = l.account_id
            LEFT JOIN enterprise_member_state m ON m.rox_user_id = u.id
            WHERE NOT u."isAgent"
              AND u."deactivatedAt" IS NULL
              AND COALESCE(l.is_primary, u.email = ru.email)
              AND COALESCE(a.status NOT IN ('closed', 'suspended'), TRUE)
              AND m.disabled_at IS NULL
              AND u.id <> ALL($1)
              AND NOT EXISTS (
                  SELECT 1 FROM team_user tu
                  JOIN team t ON t.id = tu.team_id AND t.archived_at IS NULL
                  WHERE tu.user_id = u.id
              )
              AND NOT EXISTS (
                  SELECT 1 FROM promoted_shared_mailboxes s WHERE s.rox_id = u.id
              )
              AND NOT EXISTS (SELECT 1 FROM support_channel sc WHERE sc.user_id = u.id)
            ORDER BY u.id
            LIMIT $2
            "#,
            &staff,
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list people without a support channel")?;
        Ok(teams
            .into_iter()
            .map(|row| SupportClient {
                owner: SupportOwner::Team(row.id),
                name: row.name,
                slug: row.slug,
            })
            .chain(people.into_iter().map(|row| SupportClient {
                owner: SupportOwner::Person(row.id),
                name: row.name,
                slug: row.handle,
            }))
            .collect())
    }

    #[tracing::instrument(err, skip_all)]
    async fn create_channel(
        &self,
        client: &SupportClient,
        support_user: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Option<Uuid>> {
        let (team_id, user_id) = match &client.owner {
            SupportOwner::Team(id) => (Some(*id), None),
            SupportOwner::Person(id) => (None, Some(id.as_str())),
        };
        let mut transaction = self.pool.begin().await?;
        // Instances run the same round. The owner's row lock lets one of them
        // create the channel; the others then see it.
        let locked = match (team_id, user_id) {
            (Some(id), _) => sqlx::query_scalar!(
                r#"
                SELECT id FROM team
                WHERE id = $1 AND archived_at IS NULL
                FOR NO KEY UPDATE
                "#,
                id,
            )
            .fetch_optional(&mut *transaction)
            .await
            .context("unable to lock the team")?
            .is_some(),
            (None, Some(id)) => sqlx::query_scalar!(
                r#"SELECT id FROM "User" WHERE id = $1 FOR NO KEY UPDATE"#,
                id
            )
            .fetch_optional(&mut *transaction)
            .await
            .context("unable to lock the person")?
            .is_some(),
            (None, None) => false,
        };
        let exists = sqlx::query_scalar!(
            r#"SELECT channel_id FROM support_channel WHERE team_id = $1 OR user_id = $2"#,
            team_id,
            user_id,
        )
        .fetch_optional(&mut *transaction)
        .await
        .context("unable to recheck the support channel")?;
        if !locked || exists.is_some() {
            return Ok(None);
        }

        let channel_id = rox_uuid::generate_uuid_v7();
        sqlx::query!(
            r#"
            INSERT INTO comms_channels (id, name, owner_id, team_id, channel_type, auto_join_team)
            VALUES (
                $1, $2, $3, $4,
                CASE WHEN $4::uuid IS NULL THEN 'private' ELSE 'team' END::comms_channel_type,
                $4::uuid IS NOT NULL
            )
            "#,
            channel_id,
            client.channel_name(),
            support_user.as_ref(),
            team_id,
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
            SELECT $1::uuid, 'member'::comms_participant_role, user_id
            FROM team_user WHERE team_id = $2
            UNION ALL
            SELECT $1::uuid, 'member'::comms_participant_role, $3::text WHERE $3::text IS NOT NULL
            ON CONFLICT (channel_id, user_id) DO NOTHING
            "#,
            channel_id,
            team_id,
            user_id,
        )
        .execute(&mut *transaction)
        .await
        .context("unable to add people to their support channel")?;
        sqlx::query!(
            r#"INSERT INTO support_channel (team_id, user_id, channel_id) VALUES ($1, $2, $3)"#,
            team_id,
            user_id,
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
            LEFT JOIN team t ON t.id = sc.team_id
            LEFT JOIN account_user_links l ON l.user_profile_id = sc.user_id
            LEFT JOIN accounts a ON a.id = l.account_id
            LEFT JOIN enterprise_member_state m ON m.rox_user_id = sc.user_id
            CROSS JOIN LATERAL (
                SELECT 'member'::comms_participant_role AS role, tu.user_id
                FROM team_user tu
                WHERE tu.team_id = sc.team_id AND tu.user_id <> $1
                UNION ALL
                SELECT 'member'::comms_participant_role, sc.user_id
                WHERE sc.user_id IS NOT NULL
                UNION ALL
                SELECT 'owner'::comms_participant_role, $1
            ) seat
            WHERE t.archived_at IS NULL
              -- A closed account's seats stay closed.
              AND COALESCE(a.status NOT IN ('closed', 'suspended'), TRUE)
              AND m.disabled_at IS NULL
              AND NOT EXISTS (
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
        .context("unable to add people to support channels")?;
        Ok(result.rows_affected())
    }

    #[tracing::instrument(err, skip(self))]
    async fn channel_names(&self) -> anyhow::Result<Vec<SupportChannelName>> {
        let rows = sqlx::query!(
            r#"
            SELECT
                sc.channel_id,
                c.name AS "stored!",
                sc.team_id,
                sc.user_id,
                COALESCE(t.name, COALESCE(
                    NULLIF(TRIM(CONCAT_WS(' ', i.first_name, i.last_name)), ''),
                    NULLIF(TRIM(u.name), ''),
                    CASE
                    WHEN ru.mailbox_handle_claimed_at IS NOT NULL THEN ru.username
                    ELSE SPLIT_PART(u.email, '@', 1)
                END
                )) AS "name!",
                COALESCE(t.slug, CASE
                    WHEN ru.mailbox_handle_claimed_at IS NOT NULL THEN ru.username
                    ELSE SPLIT_PART(u.email, '@', 1)
                END) AS "slug!"
            FROM support_channel sc
            JOIN comms_channels c ON c.id = sc.channel_id
            LEFT JOIN team t ON t.id = sc.team_id
            LEFT JOIN "User" u ON u.id = sc.user_id
            LEFT JOIN rox_user ru ON ru.id = u.rox_user_id
            LEFT JOIN rox_user_info i ON i.rox_user_id = ru.id
            WHERE t.archived_at IS NULL
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .context("unable to list support channel names")?;
        rows.into_iter()
            .map(|row| {
                Ok(SupportChannelName {
                    channel_id: row.channel_id,
                    stored: row.stored,
                    client: SupportClient {
                        owner: owner(row.team_id, row.user_id)?,
                        name: row.name,
                        slug: row.slug,
                    },
                })
            })
            .collect()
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
