//! Action modes in Postgres.

use std::str::FromStr;

use ai_toolset::action_policy::{ActionDetails, ActionMode, ActionType, Grant, Wording};
use bot_id::BotId;
use bots_core::action_modes::{
    models::{
        ActionGrant, ActionModeSetting, ActionOutcome, ActionRequest, AutomationAction,
        ExternalAction, NewActionRequest, RequestStatus, SessionBot, StoredPolicy,
    },
    ports::{ActionModesRepo, mode_or_default},
};
use chrono::{DateTime, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

use super::agents;
use crate::owner_language::wording_of;

/// The most requests listed for a bot at once.
const OPEN_REQUESTS_LISTED: i64 = 100;

/// [`ActionModesRepo`] over the `bot_action_*` tables.
#[derive(Clone)]
pub struct PgActionModes {
    pool: PgPool,
}

impl PgActionModes {
    /// Action modes stored in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn storage(error: sqlx::Error) -> Report {
    rootcause::report!(error).into_dynamic()
}

/// Read a stored name this release has to know: a mode or a status it can't
/// read must not be taken for a looser one.
fn known<T: FromStr>(name: &str) -> Result<T, Report> {
    T::from_str(name)
        .map_err(|_| rootcause::report!("unknown stored value {name:?}").into_dynamic())
}

struct RequestRow {
    id: Uuid,
    bot_id: Uuid,
    agent_session_id: Uuid,
    action_type: Option<String>,
    operation: String,
    summary: String,
    details: Json<ActionDetails>,
    recipients: Vec<String>,
    content: serde_json::Value,
    status: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl RequestRow {
    fn into_request(self) -> Result<ActionRequest, Report> {
        Ok(ActionRequest {
            id: self.id,
            bot_id: BotId::new_from_uuid(self.bot_id),
            session_id: self.agent_session_id,
            // A newer release's type is only shown.
            action_type: self
                .action_type
                .and_then(|name| ActionType::from_str(&name).ok()),
            operation: self.operation,
            summary: self.summary,
            details: self.details.0,
            recipients: self.recipients,
            content: self.content,
            status: known(&self.status)?,
            created_at: self.created_at,
            expires_at: self.expires_at,
        })
    }
}

struct ExternalActionRow {
    id: Uuid,
    bot_id: Uuid,
    agent_session_id: Uuid,
    action_type: Option<String>,
    summary: String,
    details: Json<ActionDetails>,
    recipients: Vec<String>,
    outcome: String,
    grant_id: Option<Uuid>,
    request_id: Option<Uuid>,
    content: Option<serde_json::Value>,
    created_at: DateTime<Utc>,
}

impl ExternalActionRow {
    fn into_action(self) -> Result<ExternalAction, Report> {
        Ok(ExternalAction {
            id: self.id,
            bot_id: BotId::new_from_uuid(self.bot_id),
            session_id: self.agent_session_id,
            action_type: self
                .action_type
                .and_then(|name| ActionType::from_str(&name).ok()),
            summary: self.summary,
            details: self.details.0,
            recipients: self.recipients,
            outcome: known::<ActionOutcome>(&self.outcome)?,
            grant_id: self.grant_id,
            request_id: self.request_id,
            content: self.content,
            created_at: self.created_at,
        })
    }
}

/// Let nobody else change `bot`'s modes and grants until `tx` ends.
async fn lock_modes(tx: &mut Transaction<'_, Postgres>, bot: BotId) -> Result<(), Report> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('bot-action-modes:' || $1, 0))",
        bot.as_uuid().to_string(),
    )
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

impl ActionModesRepo for PgActionModes {
    async fn session_bot(&self, session: Uuid) -> Result<Option<SessionBot>, Report> {
        let row = sqlx::query!(
            r#"
            SELECT
                bot.id,
                bot.owner_user_id AS "owner!: RoxUserIdStr<'static>",
                bot.deleted_at IS NOT NULL AS "deleted!",
                (session.turn_prompter_kind = 'user'
                    AND session.turn_prompter IS NOT DISTINCT FROM bot.owner_user_id)
                    AS "asked_by_owner!"
            FROM agent_session AS session
            JOIN bots AS bot ON bot.id = session.bot_id
            WHERE session.id = $1
              AND bot.personal
              AND bot.owner_user_id IS NOT NULL
            "#,
            session,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        Ok(row.map(|row| SessionBot {
            bot_id: BotId::new_from_uuid(row.id),
            owner: row.owner,
            asked_by_owner: row.asked_by_owner,
            deleted: row.deleted,
        }))
    }

    async fn owner_of(&self, bot: BotId) -> Result<Option<RoxUserIdStr<'static>>, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT owner_user_id AS "owner!: RoxUserIdStr<'static>"
            FROM bots
            WHERE id = $1 AND personal AND owner_user_id IS NOT NULL AND deleted_at IS NULL
            "#,
            bot.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)
    }

    async fn any_agent(&self, ids: &[Uuid]) -> Result<bool, Report> {
        agents::any_agent(&self.pool, ids).await.map_err(storage)
    }

    async fn any_agent_chat(&self, ids: &[Uuid], bot: BotId) -> Result<bool, Report> {
        agents::any_agent_chat(&self.pool, ids, bot)
            .await
            .map_err(storage)
    }

    async fn any_agent_project(&self, ids: &[Uuid]) -> Result<bool, Report> {
        agents::any_agent_project(&self.pool, ids)
            .await
            .map_err(storage)
    }

    async fn any_agent_template(&self, ids: &[Uuid]) -> Result<bool, Report> {
        agents::any_agent_template(&self.pool, ids)
            .await
            .map_err(storage)
    }

    async fn wording(&self, owner: &RoxUserIdStr<'static>) -> Result<Wording, Report> {
        wording_of(&self.pool, owner.as_ref())
            .await
            .map_err(storage)
    }

    async fn policy(
        &self,
        bot: BotId,
        owner: &RoxUserIdStr<'static>,
        action_type: ActionType,
    ) -> Result<StoredPolicy, Report> {
        let row = sqlx::query!(
            r#"
            SELECT
                (SELECT mode FROM bot_action_modes WHERE bot_id = $1 AND action_type = $2)
                    AS mode,
                ARRAY(
                    SELECT lower(email_address)
                    FROM email_links
                    WHERE rox_id = $3 AND deleting_at IS NULL
                ) AS "inboxes!: Vec<String>"
            "#,
            bot.as_uuid(),
            action_type.as_str(),
            owner.as_ref(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage)?;
        let grants = sqlx::query!(
            r#"
            SELECT id, automation_id, recipients
            FROM bot_action_grants
            WHERE bot_id = $1 AND action_type = $2 AND user_id = $3 AND revoked_at IS NULL
            "#,
            bot.as_uuid(),
            action_type.as_str(),
            owner.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;

        let mut owner_addresses = row.inboxes;
        owner_addresses.push(owner.email_str().to_lowercase());
        Ok(StoredPolicy {
            mode: row.mode.as_deref().map(known).transpose()?,
            owner_addresses,
            grants: grants
                .into_iter()
                .map(|grant| Grant {
                    id: grant.id,
                    action_type,
                    automation_id: grant.automation_id,
                    recipients: grant.recipients,
                })
                .collect(),
        })
    }

    async fn modes(&self, bot: BotId) -> Result<Vec<ActionModeSetting>, Report> {
        let rows = sqlx::query!(
            "SELECT action_type, mode FROM bot_action_modes WHERE bot_id = $1",
            bot.as_uuid(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        rows.into_iter()
            .filter_map(|row| Some((ActionType::from_str(&row.action_type).ok()?, row.mode)))
            .map(|(action_type, mode)| {
                Ok(ActionModeSetting {
                    action_type,
                    mode: known(&mode)?,
                })
            })
            .collect()
    }

    async fn set_mode(
        &self,
        bot: BotId,
        by: &RoxUserIdStr<'static>,
        setting: ActionModeSetting,
        only_narrow: bool,
    ) -> Result<bool, Report> {
        let ActionModeSetting { action_type, mode } = setting;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        // One change of a bot's modes at a time, so "narrower than now" holds
        // until it is written.
        lock_modes(&mut tx, bot).await?;
        let chosen = sqlx::query_scalar!(
            "SELECT mode FROM bot_action_modes WHERE bot_id = $1 AND action_type = $2",
            bot.as_uuid(),
            action_type.as_str(),
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let current = mode_or_default(chosen.as_deref().map(known).transpose()?, action_type);
        if only_narrow && mode < current {
            return Ok(false);
        }

        sqlx::query!(
            r#"
            INSERT INTO bot_action_modes (bot_id, action_type, mode, user_id)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (bot_id, action_type) DO UPDATE
            SET mode = EXCLUDED.mode, user_id = EXCLUDED.user_id, updated_at = now()
            "#,
            bot.as_uuid(),
            action_type.as_str(),
            mode.as_str(),
            by.as_ref(),
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        // A person choosing "do it" gives a fresh grant; any other choice ends
        // the one there was. A program that repeats "do it" gives nothing.
        let gives_grant = mode == ActionMode::DoIt && !only_narrow;
        if action_type.needs_grant() && (gives_grant || mode != ActionMode::DoIt) {
            sqlx::query!(
                r#"
                UPDATE bot_action_grants SET revoked_at = now(), revoked_by = $3
                WHERE bot_id = $1 AND action_type = $2
                  AND automation_id IS NULL AND revoked_at IS NULL
                "#,
                bot.as_uuid(),
                action_type.as_str(),
                by.as_ref(),
            )
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        }
        if action_type.needs_grant() && gives_grant {
            sqlx::query!(
                r#"
                INSERT INTO bot_action_grants (id, bot_id, action_type, user_id)
                VALUES ($1, $2, $3, $4)
                "#,
                Uuid::now_v7(),
                bot.as_uuid(),
                action_type.as_str(),
                by.as_ref(),
            )
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(true)
    }

    async fn grants(
        &self,
        bot: BotId,
        owner: &RoxUserIdStr<'static>,
    ) -> Result<Vec<ActionGrant>, Report> {
        let rows = sqlx::query!(
            r#"
            SELECT id, action_type, automation_id, recipients, granted_at
            FROM bot_action_grants
            WHERE bot_id = $1 AND user_id = $2 AND revoked_at IS NULL
            ORDER BY granted_at DESC, id DESC
            "#,
            bot.as_uuid(),
            owner.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                Some(ActionGrant {
                    id: row.id,
                    action_type: ActionType::from_str(&row.action_type).ok()?,
                    automation_id: row.automation_id,
                    recipients: row.recipients,
                    granted_at: row.granted_at,
                })
            })
            .collect())
    }

    async fn revoke_grant(
        &self,
        bot: BotId,
        grant: Uuid,
        by: &RoxUserIdStr<'static>,
    ) -> Result<bool, Report> {
        let ended = sqlx::query!(
            r#"
            UPDATE bot_action_grants SET revoked_at = now(), revoked_by = $3
            WHERE id = $1 AND bot_id = $2 AND revoked_at IS NULL
            "#,
            grant,
            bot.as_uuid(),
            by.as_ref(),
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(ended.rows_affected() > 0)
    }

    async fn replace_automation_grants(
        &self,
        bot: BotId,
        automation: Uuid,
        by: &RoxUserIdStr<'static>,
        actions: &[AutomationAction],
    ) -> Result<(), Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_modes(&mut tx, bot).await?;
        sqlx::query!(
            r#"
            UPDATE bot_action_grants SET revoked_at = now(), revoked_by = $3
            WHERE bot_id = $1 AND automation_id = $2 AND revoked_at IS NULL
            "#,
            bot.as_uuid(),
            automation,
            by.as_ref(),
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        for action in actions {
            sqlx::query!(
                r#"
                INSERT INTO bot_action_grants
                    (id, bot_id, action_type, automation_id, recipients, user_id)
                VALUES ($1, $2, $3, $4, $5, $6)
                "#,
                Uuid::now_v7(),
                bot.as_uuid(),
                action.action_type.as_str(),
                automation,
                &action.recipients,
                by.as_ref(),
            )
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)
    }

    async fn add_automation_grants(
        &self,
        bot: BotId,
        automation: Uuid,
        by: &RoxUserIdStr<'static>,
        actions: &[AutomationAction],
    ) -> Result<(), Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_modes(&mut tx, bot).await?;
        for action in actions {
            // One live grant of a type is all there is for an automation.
            sqlx::query!(
                r#"
                INSERT INTO bot_action_grants AS live
                    (id, bot_id, action_type, automation_id, recipients, user_id)
                VALUES ($1, $2, $3, $4, $5, $6)
                ON CONFLICT (bot_id, action_type, automation_id) WHERE revoked_at IS NULL
                DO UPDATE SET recipients = ARRAY(
                    SELECT DISTINCT unnest(live.recipients || EXCLUDED.recipients) ORDER BY 1
                )
                "#,
                Uuid::now_v7(),
                bot.as_uuid(),
                action.action_type.as_str(),
                automation,
                &action.recipients,
                by.as_ref(),
            )
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)
    }

    async fn ask(&self, request: NewActionRequest) -> Result<ActionRequest, Report> {
        let waiting = sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, operation, summary,
                   details AS "details: Json<ActionDetails>", recipients, content, status,
                   created_at, expires_at
            FROM bot_action_requests
            WHERE bot_id = $1 AND digest = $2 AND agent_session_id = $3
              AND status = 'pending' AND expires_at > $4
            ORDER BY created_at DESC
            LIMIT 1
            "#,
            request.bot_id.as_uuid(),
            request.digest,
            request.session_id,
            request.created_at,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        if let Some(waiting) = waiting {
            return waiting.into_request();
        }
        sqlx::query_as!(
            RequestRow,
            r#"
            INSERT INTO bot_action_requests (
                id, bot_id, user_id, agent_session_id, action_type, operation, summary,
                recipients, content, digest, from_program, created_at, expires_at, details
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id, bot_id, agent_session_id, action_type, operation, summary,
                      details AS "details: Json<ActionDetails>", recipients, content, status,
                      created_at, expires_at
            "#,
            request.id,
            request.bot_id.as_uuid(),
            request.owner.as_ref(),
            request.session_id,
            request.action.mode_type().map(ActionType::as_str),
            request.action.operation,
            request.summary,
            request.action.recipients.names(),
            request.action.content,
            request.digest,
            request.from_program,
            request.created_at,
            request.expires_at,
            Json(request.action.details()) as _,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage)?
        .into_request()
    }

    async fn request(&self, bot: BotId, id: Uuid) -> Result<Option<ActionRequest>, Report> {
        sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, operation, summary,
                   details AS "details: Json<ActionDetails>", recipients, content, status,
                   created_at, expires_at
            FROM bot_action_requests
            WHERE id = $1 AND bot_id = $2
            "#,
            id,
            bot.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?
        .map(RequestRow::into_request)
        .transpose()
    }

    async fn open_requests(
        &self,
        bot: BotId,
        now: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>, Report> {
        sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, operation, summary,
                   details AS "details: Json<ActionDetails>", recipients, content, status,
                   created_at, expires_at
            FROM bot_action_requests
            WHERE bot_id = $1 AND status = 'pending' AND expires_at > $2
            ORDER BY created_at DESC, id DESC
            LIMIT $3
            "#,
            bot.as_uuid(),
            now,
            OPEN_REQUESTS_LISTED,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(RequestRow::into_request)
        .collect()
    }

    async fn program_requests(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>, Report> {
        sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, operation, summary,
                   details AS "details: Json<ActionDetails>", recipients, content, status,
                   created_at, expires_at
            FROM bot_action_requests
            WHERE agent_session_id = $1 AND created_at >= $2
              AND status = 'pending' AND from_program
            ORDER BY created_at, id
            "#,
            session,
            since,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(RequestRow::into_request)
        .collect()
    }

    async fn questions(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>, Report> {
        sqlx::query_as!(
            RequestRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, operation, summary,
                   details AS "details: Json<ActionDetails>", recipients, content, status,
                   created_at, expires_at
            FROM bot_action_requests
            WHERE agent_session_id = $1
              AND (status = 'pending' OR (status IN ('approved', 'denied') AND answered_at >= $2))
            ORDER BY created_at, id
            "#,
            session,
            since,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(RequestRow::into_request)
        .collect()
    }

    async fn resolve(
        &self,
        id: Uuid,
        status: RequestStatus,
        by: Option<&RoxUserIdStr<'static>>,
        now: DateTime<Utc>,
    ) -> Result<bool, Report> {
        let stored = sqlx::query_scalar!(
            r#"
            UPDATE bot_action_requests
            SET status = CASE WHEN expires_at > $4 THEN $2 ELSE 'expired' END,
                answered_by = $3,
                answered_at = $4
            WHERE id = $1 AND status = 'pending'
            RETURNING status
            "#,
            id,
            status.as_str(),
            by.map(|user| user.as_ref()),
            now,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        Ok(stored.is_some_and(|stored| stored == status.as_str()))
    }

    async fn take_back(
        &self,
        id: Uuid,
        status: RequestStatus,
        by: Option<&RoxUserIdStr<'static>>,
        now: DateTime<Utc>,
    ) -> Result<(), Report> {
        sqlx::query!(
            r#"
            UPDATE bot_action_requests
            SET status = CASE WHEN expires_at > $4 THEN $2 ELSE 'expired' END,
                answered_by = $3,
                answered_at = $4
            WHERE id = $1 AND status IN ('pending', 'approved')
            "#,
            id,
            status.as_str(),
            by.map(|user| user.as_ref()),
            now,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    async fn claim_approval(
        &self,
        bot: BotId,
        digest: &str,
        id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> Result<Option<Uuid>, Report> {
        // The status is checked again on the row the update locks, so two
        // claims of one approval can't both get it.
        sqlx::query_scalar!(
            r#"
            UPDATE bot_action_requests
            SET status = 'executed', executed_at = $4
            WHERE id = (
                SELECT id FROM bot_action_requests
                WHERE bot_id = $1 AND digest = $2 AND status = 'approved' AND expires_at > $4
                  AND ($3::uuid IS NULL OR id = $3)
                ORDER BY created_at
                LIMIT 1
                FOR UPDATE SKIP LOCKED
            )
              AND status = 'approved'
            RETURNING id
            "#,
            bot.as_uuid(),
            digest,
            id,
            now,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)
    }

    async fn cancel_open(&self, bot: BotId) -> Result<u64, Report> {
        // An approval not used yet goes too: it was for a bot at work.
        let cancelled = sqlx::query!(
            r#"
            UPDATE bot_action_requests SET status = 'cancelled'
            WHERE bot_id = $1 AND status IN ('pending', 'approved')
            "#,
            bot.as_uuid(),
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(cancelled.rows_affected())
    }

    async fn record(&self, action: &ExternalAction) -> Result<(), Report> {
        sqlx::query!(
            r#"
            INSERT INTO bot_external_actions (
                id, bot_id, agent_session_id, action_type, summary, recipients, outcome,
                grant_id, request_id, created_at, content, details
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            "#,
            action.id,
            action.bot_id.as_uuid(),
            action.session_id,
            action.action_type.map(ActionType::as_str),
            action.summary,
            &action.recipients,
            action.outcome.as_str(),
            action.grant_id,
            action.request_id,
            action.created_at,
            action.content,
            Json(&action.details) as _,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    async fn external_actions(
        &self,
        bot: BotId,
        limit: u16,
    ) -> Result<Vec<ExternalAction>, Report> {
        sqlx::query_as!(
            ExternalActionRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, summary,
                   details AS "details: Json<ActionDetails>", recipients, outcome, grant_id,
                   request_id, content, created_at
            FROM bot_external_actions
            WHERE bot_id = $1
            ORDER BY created_at DESC, id DESC
            LIMIT $2
            "#,
            bot.as_uuid(),
            i64::from(limit),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(ExternalActionRow::into_action)
        .collect()
    }

    async fn drafts(&self, session: Uuid) -> Result<Vec<ExternalAction>, Report> {
        sqlx::query_as!(
            ExternalActionRow,
            r#"
            SELECT id, bot_id, agent_session_id, action_type, summary,
                   details AS "details: Json<ActionDetails>", recipients, outcome, grant_id,
                   request_id, content, created_at
            FROM bot_external_actions
            WHERE agent_session_id = $1 AND outcome = 'draft'
            ORDER BY created_at, id
            "#,
            session,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(ExternalActionRow::into_action)
        .collect()
    }
}
