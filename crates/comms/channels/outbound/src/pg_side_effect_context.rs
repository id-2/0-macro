//! Postgres context adapter for channel side-effect policy.

#[cfg(test)]
mod tests;

use anyhow::Context;
use channels_core::ThreadId;
use channels_core::{
    models::{BotId, BotSenderProfile},
    ports::ChannelSideEffectContext,
    side_effects::{ChannelDocumentMention, ThreadNotificationContext},
};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::PgPool;
use std::collections::HashSet;
use uuid::Uuid;

struct SenderIdRow {
    sender_id: String,
}

struct UserIdRow {
    user_id: String,
}

struct DocumentMentionRow {
    document_name: String,
    owner: RoxUserIdStr<'static>,
    file_type: Option<String>,
    sub_type: Option<String>,
}

/// Postgres-backed context for channel side-effect policy.
#[derive(Clone)]
pub struct PgChannelSideEffectContext {
    pool: PgPool,
}

impl PgChannelSideEffectContext {
    /// Create a Postgres side-effect context adapter.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl ChannelSideEffectContext for PgChannelSideEffectContext {
    type Err = anyhow::Error;

    async fn get_channel_message_count(&self, channel_id: Uuid) -> Result<i64, Self::Err> {
        get_channel_message_count(&self.pool, channel_id).await
    }

    async fn get_existing_user_ids(
        &self,
        user_ids: Vec<RoxUserIdStr<'static>>,
    ) -> Result<HashSet<String>, Self::Err> {
        if user_ids.is_empty() {
            return Ok(HashSet::new());
        }

        let user_ids: Vec<String> = user_ids
            .into_iter()
            .map(|user_id| user_id.as_ref().to_string())
            .collect();
        let existing = sqlx::query_scalar!(
            r#"
            SELECT u.id
            FROM "User" u
            WHERE u.id = ANY($1)
            "#,
            &user_ids,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(existing.into_iter().collect())
    }

    async fn get_document_mentions(
        &self,
        document_ids: Vec<String>,
    ) -> Result<Vec<ChannelDocumentMention>, Self::Err> {
        if document_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mentions = sqlx::query_as!(
            DocumentMentionRow,
            r#"
            SELECT
                d.name AS document_name,
                d.owner AS "owner: RoxUserIdStr",
                d."fileType" AS file_type,
                dst.sub_type::text AS sub_type
            FROM "Document" d
            LEFT JOIN document_sub_type dst ON dst.document_id = d.id
            WHERE d.id = ANY($1)
            "#,
            &document_ids,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(mentions
            .into_iter()
            .map(|mention| ChannelDocumentMention {
                document_name: mention.document_name,
                owner: mention.owner,
                file_type: mention.file_type,
                sub_type: mention.sub_type,
            })
            .collect())
    }

    async fn get_thread_notification_context(
        &self,
        thread_id: ThreadId,
    ) -> Result<ThreadNotificationContext, Self::Err> {
        let thread_id = thread_id.into_uuid();
        let participants = get_channel_participants_for_thread_id(&self.pool, thread_id).await?;
        let parent_sender_id = get_message_owner(&self.pool, thread_id)
            .await
            .ok()
            .and_then(|id| {
                RoxUserIdStr::parse_from_str(&id)
                    .ok()
                    .map(|id| id.into_owned())
            });
        // Failing to read this must notify people rather than lose it for them.
        let connected_call_participants = get_connected_call_participants(&self.pool, thread_id)
            .await
            .inspect_err(|error| {
                tracing::warn!(
                    error = ?error,
                    %thread_id,
                    "failed to read who is connected to the thread's call"
                );
            })
            .unwrap_or_default();

        Ok(ThreadNotificationContext {
            participants,
            parent_sender_id,
            connected_call_participants,
        })
    }

    async fn get_sender_profile_picture_url(
        &self,
        sender_id: RoxUserIdStr<'static>,
    ) -> Option<String> {
        get_sender_profile_picture_url(&self.pool, &sender_id).await
    }

    async fn get_bot_sender_profile(&self, bot_id: BotId) -> Option<BotSenderProfile> {
        get_bot_sender_profile(&self.pool, bot_id).await
    }

    async fn personal_bot_owner_name(&self, bot_id: BotId) -> Result<Option<String>, Self::Err> {
        // `N/A` is how a missing part of a name is stored.
        let name = sqlx::query_scalar!(
            r#"
            SELECT NULLIF(CONCAT_WS(' ',
                NULLIF(info.first_name, 'N/A'),
                NULLIF(info.last_name, 'N/A')
            ), '') AS name
            FROM bots b
            JOIN "User" owner ON owner.id = b.owner_user_id
            JOIN rox_user_info info ON info.rox_user_id = owner.rox_user_id
            WHERE b.id = $1 AND b.personal
            LIMIT 1
            "#,
            bot_id.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(name.flatten())
    }

    async fn is_agent_dm(&self, channel_id: Uuid) -> Result<bool, Self::Err> {
        let is_agent_dm = sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM comms_channel_agents
                WHERE channel_id = $1 AND kind = 'direct'
            ) AS "is_agent_dm!"
            "#,
            channel_id,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(is_agent_dm)
    }
}

async fn get_bot_sender_profile(db: &PgPool, bot_id: BotId) -> Option<BotSenderProfile> {
    // First-party bots have no row; their profile comes from the registry.
    if let Some(system) = bot_id::system_bot(bot_id) {
        return Some(BotSenderProfile {
            name: system.name.to_owned(),
            avatar_url: None,
        });
    }
    sqlx::query!(
        r#"
        SELECT name, avatar_url
        FROM bots
        WHERE id = $1
        "#,
        bot_id.as_uuid(),
    )
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .map(|row| BotSenderProfile {
        name: row.name,
        avatar_url: row.avatar_url,
    })
}

async fn get_sender_profile_picture_url(
    db: &PgPool,
    sender_id: &RoxUserIdStr<'_>,
) -> Option<String> {
    sqlx::query_scalar!(
        r#"
        SELECT mui.profile_picture as "profile_picture!"
        FROM "User" u
        JOIN rox_user mu ON mu.id = u.rox_user_id
        JOIN rox_user_info mui ON mui.rox_user_id = mu.id
        WHERE u.id = $1
          AND mui.profile_picture IS NOT NULL
        LIMIT 1
        "#,
        sender_id.as_ref(),
    )
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
}

async fn get_message_owner(pool: &PgPool, message_id: Uuid) -> anyhow::Result<String> {
    let row = sqlx::query_as!(
        SenderIdRow,
        r#"
        SELECT sender_id
        FROM comms_messages
        WHERE id = $1 AND kind = 'message'
        ORDER BY created_at ASC
        "#,
        message_id,
    )
    .fetch_one(pool)
    .await
    .context("unable to get message owner")?;
    Ok(row.sender_id)
}

async fn get_channel_message_count(pool: &PgPool, channel_id: Uuid) -> anyhow::Result<i64> {
    let count = sqlx::query_scalar!(
        r#"
        SELECT COUNT(id) AS "count!"
        FROM comms_messages
        WHERE parent_entity_type = 'channel' AND parent_entity_id = $1::uuid::text
          AND kind = 'message'
        "#,
        channel_id,
    )
    .fetch_one(pool)
    .await?;
    Ok(count)
}

async fn get_connected_call_participants(
    pool: &PgPool,
    thread_id: Uuid,
) -> anyhow::Result<Vec<RoxUserIdStr<'static>>> {
    let rows = sqlx::query_as!(
        UserIdRow,
        r#"
        SELECT cp.user_id AS "user_id!"
        FROM comms_messages root
        JOIN call_participants cp ON cp.call_id = root.id
        WHERE root.id = $1 AND root.kind = 'call_root' AND cp.left_at IS NULL
        "#,
        thread_id,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            RoxUserIdStr::parse_from_str(&row.user_id)
                .ok()
                .map(RoxUserIdStr::into_owned)
        })
        .collect())
}

async fn get_channel_participants_for_thread_id(
    pool: &PgPool,
    thread_id: Uuid,
) -> anyhow::Result<Vec<RoxUserIdStr<'static>>> {
    let rows = sqlx::query_as!(
        UserIdRow,
        r#"
        SELECT DISTINCT id AS "user_id!" FROM (
            SELECT m.sender_id AS id
            FROM comms_messages m
            JOIN comms_channel_participants cp
              ON m.parent_entity_type = 'channel' AND m.parent_entity_id = cp.channel_id::text AND cp.user_id = m.sender_id
            WHERE (m.id = $1 OR m.thread_id = $1)
              AND m.deleted_at IS NULL
              AND m.kind = 'message'
              AND cp.left_at IS NULL
            UNION
            SELECT em.entity_id AS id
            FROM comms_entity_mentions em
            JOIN comms_messages m ON m.id::text = em.source_entity_id
            JOIN comms_channel_participants cp
              ON m.parent_entity_type = 'channel' AND m.parent_entity_id = cp.channel_id::text AND cp.user_id = em.entity_id
            WHERE (m.id = $1 OR m.thread_id = $1)
              AND m.deleted_at IS NULL
              AND em.source_entity_type = 'message'
              AND em.entity_type = 'user'
              AND cp.left_at IS NULL
        ) AS combined
        "#,
        thread_id,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| RoxUserIdStr::try_from(row.user_id).ok())
        .collect())
}
