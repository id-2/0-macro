//! Stored proposals to change personal bots.

use super::PgBotsRepo;
use anyhow::Context;
use bot_id::BotId;
use bots_core::proposals::{
    BotEdit, BotProposal, BotProposalRepo, NewProposal, ProposalStatus, ProposedChange,
    StoredProposal,
};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

/// Most waiting proposals one read returns.
const PENDING_LIMIT: i64 = 50;

struct ProposalRow {
    id: Uuid,
    bot_id: Option<Uuid>,
    proposed_by: Option<Uuid>,
    change: serde_json::Value,
    previous: Option<serde_json::Value>,
    subject: Option<String>,
    object_version: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl TryFrom<ProposalRow> for StoredProposal {
    type Error = anyhow::Error;

    fn try_from(row: ProposalRow) -> Result<Self, Self::Error> {
        let id = row.id;
        let change: ProposedChange = serde_json::from_value(row.change)
            .with_context(|| format!("proposal {id} holds an unknown change"))?;
        let previous: Option<BotEdit> = row
            .previous
            .map(serde_json::from_value)
            .transpose()
            .with_context(|| format!("proposal {id} holds unknown previous values"))?;
        let status: ProposalStatus = row
            .status
            .parse()
            .with_context(|| format!("proposal {id} has an unknown status"))?;
        let status = if status == ProposalStatus::Pending && row.expires_at <= Utc::now() {
            ProposalStatus::Expired
        } else {
            status
        };
        Ok(Self {
            proposal: BotProposal {
                id,
                bot_id: row.bot_id.map(BotId::new_from_uuid),
                proposed_by: row.proposed_by.map(BotId::new_from_uuid),
                change,
                previous,
                subject: row.subject,
                status,
                created_at: row.created_at,
                expires_at: row.expires_at,
            },
            object_version: row.object_version,
        })
    }
}

impl BotProposalRepo for PgBotsRepo {
    async fn save_proposal(&self, new: NewProposal) -> Result<BotProposal, anyhow::Error> {
        let row = sqlx::query_as!(
            ProposalRow,
            r#"
            INSERT INTO bot_change_proposals (
                id, user_id, bot_id, proposed_by, change, previous, subject,
                object_version, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (
                user_id,
                (COALESCE(bot_id, '00000000-0000-0000-0000-000000000000'::uuid)),
                (md5(change::text))
            ) WHERE status = 'pending'
            DO UPDATE SET
                proposed_by = EXCLUDED.proposed_by,
                previous = EXCLUDED.previous,
                subject = EXCLUDED.subject,
                object_version = EXCLUDED.object_version,
                created_at = now(),
                expires_at = EXCLUDED.expires_at
            RETURNING
                id, bot_id, proposed_by, change, previous, subject, object_version,
                status, created_at, expires_at
            "#,
            rox_uuid::generate_uuid_v7(),
            new.user_id.as_ref(),
            new.bot_id.map(BotId::as_uuid),
            new.proposed_by.map(BotId::as_uuid),
            serde_json::to_value(&new.change).context("failed to encode a proposed change")?,
            new.previous
                .as_ref()
                .map(serde_json::to_value)
                .transpose()
                .context("failed to encode the values a proposal replaces")?,
            new.subject,
            new.object_version,
            new.expires_at,
        )
        .fetch_one(&self.pool)
        .await
        .context("failed to store a proposal")?;
        Ok(StoredProposal::try_from(row)?.proposal)
    }

    async fn proposal(
        &self,
        user: &RoxUserIdStr<'static>,
        id: Uuid,
    ) -> Result<Option<StoredProposal>, anyhow::Error> {
        sqlx::query_as!(
            ProposalRow,
            r#"
            SELECT
                id, bot_id, proposed_by, change, previous, subject, object_version,
                status, created_at, expires_at
            FROM bot_change_proposals
            WHERE id = $1 AND user_id = $2
            "#,
            id,
            user.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .context("failed to read a proposal")?
        .map(StoredProposal::try_from)
        .transpose()
    }

    async fn pending_proposals(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: Option<BotId>,
    ) -> Result<Vec<BotProposal>, anyhow::Error> {
        let rows = sqlx::query_as!(
            ProposalRow,
            r#"
            SELECT
                p.id, p.bot_id, p.proposed_by, p.change, p.previous, p.subject,
                p.object_version, p.status, p.created_at, p.expires_at
            FROM bot_change_proposals p
            WHERE p.user_id = $1
              AND p.status = 'pending'
              AND p.expires_at > now()
              AND (
                  $2::uuid IS NULL
                  OR p.bot_id = $2
                  OR p.proposed_by = $2
                  -- A new bot asked for outside any personal bot's work has no
                  -- chat of its own to wait in.
                  OR (
                      p.bot_id IS NULL
                      AND NOT EXISTS (
                          SELECT 1
                          FROM bots b
                          WHERE b.id = p.proposed_by
                            AND b.owner_user_id = $1
                            AND b.personal
                            AND b.deleted_at IS NULL
                      )
                  )
              )
            ORDER BY p.created_at DESC, p.id DESC
            LIMIT $3
            "#,
            user.as_ref(),
            bot_id.map(BotId::as_uuid),
            PENDING_LIMIT,
        )
        .fetch_all(&self.pool)
        .await
        .context("failed to list the waiting proposals")?;

        // One a newer release wrote must not hide the others.
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                StoredProposal::try_from(row)
                    .inspect_err(|error| tracing::error!(error = ?error, "skipped a proposal"))
                    .ok()
            })
            .map(|stored| stored.proposal)
            .collect())
    }

    async fn resolve_proposal(
        &self,
        user: &RoxUserIdStr<'static>,
        id: Uuid,
        status: ProposalStatus,
        created_bot: Option<BotId>,
    ) -> Result<(), anyhow::Error> {
        sqlx::query!(
            r#"
            UPDATE bot_change_proposals
            SET status = $3,
                resolved_at = now(),
                bot_id = COALESCE(bot_id, $4)
            WHERE id = $1
              AND user_id = $2
              AND (status = 'pending' OR ($3 = 'applied' AND status <> 'applied'))
            "#,
            id,
            user.as_ref(),
            <&'static str>::from(status),
            created_bot.map(BotId::as_uuid),
        )
        .execute(&self.pool)
        .await
        .context("failed to record the answer to a proposal")?;
        Ok(())
    }
}
