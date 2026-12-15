//! PostgreSQL persistence for scheduled routine sponsorship consent and U5 verification.

use ai_billing_core::FALLBACK_TOKEN_PRICES;
use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use scheduled_action_core::models::ScheduledAction;
use scheduled_action_core::sponsorship::{
    NewSponsorshipConsent, PayerContext, SponsorshipActionSummary, SponsorshipPauseReason,
    SponsorshipRecord, SponsorshipRepository, SponsorshipStatus, SponsorshipTerm,
    SponsorshipTriggerSummary,
};
use sqlx::PgPool;

use crate::pg_scheduled_action_repo::ActionRow;

/// PostgreSQL adapter for [`SponsorshipRepository`].
#[derive(Clone)]
pub struct PgSponsorshipRepo {
    pool: PgPool,
}

impl PgSponsorshipRepo {
    /// Persist and verify scheduled sponsorship terms in `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct SponsorshipRow {
    action_id: Uuid,
    terms_version: i64,
    configuration_revision: i64,
    scope_digest: String,
    terms_digest: String,
    job_name: String,
    actions_snapshot: serde_json::Value,
    trigger_snapshot: serde_json::Value,
    user_id: String,
    payer_account_id: Option<Uuid>,
    membership_generation: i64,
    team_id: Option<Uuid>,
    term_starts_at: DateTime<Utc>,
    term_ends_at: Option<DateTime<Utc>>,
    ceiling_micro_usd: i64,
    status: String,
    pause_reason: Option<String>,
    confirmed_at: DateTime<Utc>,
    revoked_at: Option<DateTime<Utc>>,
}

impl TryFrom<SponsorshipRow> for SponsorshipRecord {
    type Error = anyhow::Error;

    fn try_from(row: SponsorshipRow) -> Result<Self> {
        let actions_snapshot: Vec<SponsorshipActionSummary> =
            serde_json::from_value(row.actions_snapshot)
                .context("invalid sponsorship actions snapshot")?;
        let trigger_snapshot: SponsorshipTriggerSummary =
            serde_json::from_value(row.trigger_snapshot)
                .context("invalid sponsorship trigger snapshot")?;
        let status = SponsorshipStatus::from_db(&row.status)
            .ok_or_else(|| anyhow!("unknown sponsorship consent status `{}`", row.status))?;
        let pause_reason = row
            .pause_reason
            .as_deref()
            .map(|code| {
                SponsorshipPauseReason::from_code(code)
                    .ok_or_else(|| anyhow!("unknown sponsorship pause reason `{code}`"))
            })
            .transpose()?;

        Ok(Self {
            action_id: row.action_id,
            terms_version: row.terms_version,
            configuration_revision: row.configuration_revision,
            scope_digest: row.scope_digest,
            terms_digest: row.terms_digest,
            job_name: row.job_name,
            actions_snapshot,
            trigger_snapshot,
            payer_user_id: row.user_id,
            payer_account_id: row.payer_account_id,
            membership_generation: row.membership_generation,
            team_id: row.team_id,
            term: SponsorshipTerm {
                starts_at: row.term_starts_at,
                ends_at: row.term_ends_at,
            },
            ceiling_micro_usd: row.ceiling_micro_usd,
            status,
            pause_reason,
            confirmed_at: row.confirmed_at,
            revoked_at: row.revoked_at,
        })
    }
}

impl SponsorshipRepository for PgSponsorshipRepo {
    fn resolve_payer_context<'a>(
        &'a self,
        owner: &'a RoxUserIdStr<'static>,
        action_id: Option<Uuid>,
        since: Option<DateTime<Utc>>,
    ) -> BoxFuture<'a, Result<PayerContext>> {
        Box::pin(async move {
            let owner_id = owner.to_string();
            let account = sqlx::query!(
                r#"
                SELECT a.id AS account_id, a.status
                FROM account_user_links AS l
                JOIN accounts AS a ON a.id = l.account_id
                WHERE l.user_profile_id = $1
                LIMIT 1
                "#,
                owner_id,
            )
            .fetch_optional(&self.pool)
            .await?;

            let (payer_account_id, membership_generation, team_id, payer_eligible) = match account {
                Some(acc) => {
                    let has_conflict = sqlx::query_scalar!(
                        r#"
                        SELECT EXISTS(
                            SELECT 1
                            FROM owner_team_membership_conflicts
                            WHERE account_id = $1
                        ) AS "exists!"
                        "#,
                        acc.account_id,
                    )
                    .fetch_one(&self.pool)
                    .await?;

                    let membership = sqlx::query!(
                        r#"
                        SELECT h.version, h.team_id, h.ended_version, t.archived_at
                        FROM owner_team_membership_history AS h
                        LEFT JOIN team AS t ON t.id = h.team_id
                        WHERE h.account_id = $1
                        ORDER BY h.version DESC
                        LIMIT 1
                        "#,
                        acc.account_id,
                    )
                    .fetch_optional(&self.pool)
                    .await?;

                    let (membership_generation, team_id) = match membership {
                        Some(row) if row.ended_version.is_none() && row.archived_at.is_none() => {
                            (row.version, Some(row.team_id))
                        }
                        Some(row) => (row.ended_version.unwrap_or(row.version), None),
                        None => (0, None),
                    };

                    (
                        Some(acc.account_id),
                        membership_generation,
                        team_id,
                        acc.status == "active" && !has_conflict,
                    )
                }
                None => (None, 0, None, true),
            };

            let spent_micro_usd = match (action_id, since) {
                (Some(action_id), Some(since)) => {
                    let spent_usd = sqlx::query_scalar!(
                        r#"
                        SELECT COALESCE(SUM(
                            COALESCE(
                                u.total::float8,
                                COALESCE(u.input_tokens::float8, 0.0) / 1000000.0 * $3
                                + COALESCE(u.output_tokens::float8, 0.0) / 1000000.0 * $4
                                + COALESCE(u.cache_read_input_tokens::float8, 0.0) / 1000000.0 * $5
                                + COALESCE(u.cache_write_input_tokens::float8, 0.0) / 1000000.0 * $6
                            )
                        ), 0.0)::float8 AS "spent_usd!"
                        FROM ai_usage AS u
                        WHERE (u.routine_root_id = $1 OR u.routine_id = $1)
                          AND u.created_at >= $2
                          AND u.count_usage
                          AND u.agent_api_key_id IS NULL
                        "#,
                        action_id,
                        since,
                        FALLBACK_TOKEN_PRICES.input,
                        FALLBACK_TOKEN_PRICES.output,
                        FALLBACK_TOKEN_PRICES.cache_read,
                        FALLBACK_TOKEN_PRICES.cache_write,
                    )
                    .fetch_one(&self.pool)
                    .await?;

                    if spent_usd <= 0.0 {
                        0
                    } else {
                        (spent_usd * 1_000_000.0).round() as i64
                    }
                }
                _ => 0,
            };

            Ok(PayerContext {
                payer_user_id: owner.clone(),
                payer_account_id,
                membership_generation,
                team_id,
                payer_eligible,
                spent_micro_usd,
            })
        })
    }

    fn load_latest_for_action(
        &self,
        action_id: Uuid,
    ) -> BoxFuture<'_, Result<(Option<ScheduledAction>, Option<SponsorshipRecord>)>> {
        Box::pin(async move {
            let action_row = sqlx::query_as!(
                ActionRow,
                r#"
                SELECT id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                       updated_at, next_run_at, enabled, trigger_type, event_filters,
                       configuration_revision, event_activated_at, trigger_config, run_visibility,
                       template_id, appearance AS "appearance: _", suggestion_id,
                       description, parent_id, created_by_run_id, child_key, paused_by_parent
                FROM scheduled_action
                WHERE id = $1
                "#,
                action_id,
            )
            .fetch_optional(&self.pool)
            .await?;

            let action = action_row.map(ScheduledAction::try_from).transpose()?;

            let record_row = sqlx::query_as!(
                SponsorshipRow,
                r#"
                SELECT
                    t.action_id,
                    t.terms_version,
                    t.configuration_revision,
                    t.scope_digest,
                    t.terms_digest,
                    t.job_name,
                    t.actions_snapshot,
                    t.trigger_snapshot,
                    c.user_id,
                    c.payer_account_id,
                    c.membership_generation,
                    c.team_id,
                    t.term_starts_at,
                    t.term_ends_at,
                    t.ceiling_micro_usd,
                    c.status,
                    c.pause_reason,
                    c.confirmed_at,
                    c.revoked_at
                FROM scheduled_sponsorship_consents AS c
                JOIN scheduled_sponsorship_terms AS t
                  ON t.action_id = c.action_id AND t.terms_version = c.terms_version
                WHERE c.action_id = $1
                ORDER BY c.terms_version DESC
                LIMIT 1
                "#,
                action_id,
            )
            .fetch_optional(&self.pool)
            .await?;

            let record = record_row.map(SponsorshipRecord::try_from).transpose()?;
            Ok((action, record))
        })
    }

    fn insert_confirmed_consent(
        &self,
        consent: NewSponsorshipConsent,
    ) -> BoxFuture<'_, Result<SponsorshipRecord>> {
        Box::pin(async move {
            let actions_snapshot = serde_json::to_value(&consent.actions_snapshot)?;
            let trigger_snapshot = serde_json::to_value(&consent.trigger_snapshot)?;

            let mut tx = self.pool.begin().await?;
            let terms_version = sqlx::query_scalar!(
                r#"
                INSERT INTO scheduled_sponsorship_terms (
                    action_id, configuration_revision, scope_digest, terms_digest,
                    job_name, actions_snapshot, trigger_snapshot, user_id,
                    payer_account_id, membership_generation, team_id,
                    term_starts_at, term_ends_at, ceiling_micro_usd
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                RETURNING terms_version
                "#,
                consent.action_id,
                consent.configuration_revision,
                consent.scope_digest,
                consent.terms_digest,
                consent.job_name,
                actions_snapshot,
                trigger_snapshot,
                consent.payer_user_id,
                consent.payer_account_id,
                consent.membership_generation,
                consent.team_id,
                consent.term.starts_at,
                consent.term.ends_at,
                consent.ceiling_micro_usd,
            )
            .fetch_one(&mut *tx)
            .await?;

            sqlx::query!(
                r#"
                UPDATE scheduled_sponsorship_consents
                SET status = 'superseded',
                    updated_at = now()
                WHERE action_id = $1 AND status IN ('confirmed', 'paused')
                "#,
                consent.action_id,
            )
            .execute(&mut *tx)
            .await?;

            let confirmed_at = sqlx::query_scalar!(
                r#"
                INSERT INTO scheduled_sponsorship_consents (
                    action_id, terms_version, user_id, payer_account_id,
                    membership_generation, team_id, status, pause_reason,
                    confirmed_by_user_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, 'confirmed', NULL, $7)
                RETURNING confirmed_at
                "#,
                consent.action_id,
                terms_version,
                consent.payer_user_id,
                consent.payer_account_id,
                consent.membership_generation,
                consent.team_id,
                consent.confirmed_by_user_id,
            )
            .fetch_one(&mut *tx)
            .await?;

            tx.commit().await?;

            Ok(SponsorshipRecord {
                action_id: consent.action_id,
                terms_version,
                configuration_revision: consent.configuration_revision,
                scope_digest: consent.scope_digest,
                terms_digest: consent.terms_digest,
                job_name: consent.job_name,
                actions_snapshot: consent.actions_snapshot,
                trigger_snapshot: consent.trigger_snapshot,
                payer_user_id: consent.payer_user_id,
                payer_account_id: consent.payer_account_id,
                membership_generation: consent.membership_generation,
                team_id: consent.team_id,
                term: consent.term,
                ceiling_micro_usd: consent.ceiling_micro_usd,
                status: SponsorshipStatus::Confirmed,
                pause_reason: None,
                confirmed_at,
                revoked_at: None,
            })
        })
    }

    fn pause_paid_runs(
        &self,
        action_id: Uuid,
        reason: SponsorshipPauseReason,
    ) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let mut tx = self.pool.begin().await?;
            sqlx::query!(
                r#"
                UPDATE scheduled_sponsorship_consents
                SET status = 'paused',
                    pause_reason = $2,
                    paused_at = COALESCE(paused_at, now()),
                    updated_at = now()
                WHERE action_id = $1
                  AND terms_version = (
                      SELECT terms_version
                      FROM scheduled_sponsorship_consents
                      WHERE action_id = $1
                      ORDER BY terms_version DESC
                      LIMIT 1
                  )
                  AND status IN ('confirmed', 'paused')
                "#,
                action_id,
                reason.code(),
            )
            .execute(&mut *tx)
            .await?;

            sqlx::query!(
                r#"
                UPDATE scheduled_action
                SET enabled = FALSE, updated_at = now()
                WHERE id = $1 AND enabled
                "#,
                action_id,
            )
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            Ok(())
        })
    }

    fn revoke_consent<'a>(
        &'a self,
        action_id: Uuid,
        revoked_by: &'a RoxUserIdStr<'static>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipRecord>>> {
        Box::pin(async move {
            let mut tx = self.pool.begin().await?;
            let row = sqlx::query_as!(
                SponsorshipRow,
                r#"
                UPDATE scheduled_sponsorship_consents AS c
                SET status = 'revoked',
                    pause_reason = 'consent_revoked',
                    revoked_at = now(),
                    revoked_by_user_id = $2,
                    updated_at = now()
                FROM scheduled_sponsorship_terms AS t
                WHERE c.action_id = $1
                  AND c.terms_version = (
                      SELECT terms_version
                      FROM scheduled_sponsorship_consents
                      WHERE action_id = $1
                      ORDER BY terms_version DESC
                      LIMIT 1
                  )
                  AND c.status <> 'superseded'
                  AND t.action_id = c.action_id
                  AND t.terms_version = c.terms_version
                RETURNING
                    t.action_id,
                    t.terms_version,
                    t.configuration_revision,
                    t.scope_digest,
                    t.terms_digest,
                    t.job_name,
                    t.actions_snapshot,
                    t.trigger_snapshot,
                    c.user_id,
                    c.payer_account_id,
                    c.membership_generation,
                    c.team_id,
                    t.term_starts_at,
                    t.term_ends_at,
                    t.ceiling_micro_usd,
                    c.status,
                    c.pause_reason,
                    c.confirmed_at,
                    c.revoked_at
                "#,
                action_id,
                revoked_by.as_ref(),
            )
            .fetch_optional(&mut *tx)
            .await?;

            sqlx::query!(
                r#"
                UPDATE scheduled_action
                SET enabled = FALSE, updated_at = now()
                WHERE id = $1 AND enabled
                "#,
                action_id,
            )
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            row.map(SponsorshipRecord::try_from).transpose()
        })
    }
}
