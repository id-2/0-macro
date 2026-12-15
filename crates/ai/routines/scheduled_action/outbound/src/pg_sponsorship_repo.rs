//! PostgreSQL persistence for scheduled routine sponsorship consent.

#[cfg(test)]
mod test;

use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::PgPool;

use scheduled_action_core::models::ScheduledAction;
use scheduled_action_core::ports::ScheduledActionRepo;
use scheduled_action_core::sponsorship::{
    NewSponsorshipConsent, PayerContext, SponsorshipPauseReason, SponsorshipRecord,
    SponsorshipRepository, SponsorshipStatus, SponsorshipTerm,
};

use crate::pg_payer_resolver::PgPayerResolver;
use crate::pg_scheduled_action_repo::PgScheduledActionRepo;

/// Confirmed sponsorship plus the active membership generation, enforced
/// before queue start and before each paid model/agent call.
///
/// [`PgSponsorshipRepo`] is the [`SponsorshipRepository`] over the
/// `scheduled_sponsorship_*` tables plus `owner_team_membership_history` and
/// the per-terms spend ledger. It only *uses* `scheduled_action_core::sponsorship`
/// types and the membership history the auth service owns: digests,
/// evaluation, and the pause reasons all come from there. Personal
/// provider-keyed rows (`ai_usage.agent_api_key_id IS NOT NULL`) never count
/// toward the ceiling, and a missing personal key fails closed upstream at
/// the model router rather than falling back to any shared key.
pub struct PgSponsorshipRepo<B: entity_registry_core::BotFacts + 'static> {
    db: PgPool,
    actions: Arc<PgScheduledActionRepo<B>>,
}

impl<B: entity_registry_core::BotFacts + 'static> PgSponsorshipRepo<B> {
    /// Create a sponsorship repository over `db` and the scheduled-action store.
    #[must_use]
    pub fn new(db: PgPool, actions: Arc<PgScheduledActionRepo<B>>) -> Self {
        Self { db, actions }
    }

    fn record(
        terms_version: i64,
        action_id: Uuid,
        configuration_revision: i64,
        scope_digest: String,
        terms_digest: String,
        job_name: String,
        actions_snapshot: serde_json::Value,
        trigger_snapshot: serde_json::Value,
        payer_user_id: String,
        payer_account_id: Option<Uuid>,
        membership_generation: i64,
        team_id: Option<Uuid>,
        term_starts_at: DateTime<Utc>,
        term_ends_at: Option<DateTime<Utc>>,
        ceiling_micro_usd: i64,
        status: &str,
        pause_reason: Option<&str>,
        confirmed_at: DateTime<Utc>,
        revoked_at: Option<DateTime<Utc>>,
    ) -> Result<SponsorshipRecord> {
        Ok(SponsorshipRecord {
            action_id,
            terms_version,
            configuration_revision,
            scope_digest,
            terms_digest,
            job_name,
            actions_snapshot: serde_json::from_value(actions_snapshot)
                .context("stored sponsorship actions are not action summaries")?,
            trigger_snapshot: serde_json::from_value(trigger_snapshot)
                .context("stored sponsorship trigger is not a trigger summary")?,
            payer_user_id,
            payer_account_id,
            membership_generation,
            team_id,
            term: SponsorshipTerm {
                starts_at: term_starts_at,
                ends_at: term_ends_at,
            },
            ceiling_micro_usd,
            status: SponsorshipStatus::from_db(status).context("unknown sponsorship status")?,
            pause_reason: pause_reason.and_then(SponsorshipPauseReason::from_code),
            confirmed_at,
            revoked_at,
        })
    }
}

impl<B: entity_registry_core::BotFacts + 'static> SponsorshipRepository for PgSponsorshipRepo<B> {
    fn resolve_payer_context<'a>(
        &'a self,
        owner: &'a RoxUserIdStr<'static>,
        action_id: Option<Uuid>,
        since: Option<DateTime<Utc>>,
    ) -> BoxFuture<'a, Result<PayerContext>> {
        Box::pin(async move {
            PgPayerResolver::new(self.db.clone())
                .payer_context(owner, action_id, since)
                .await
        })
    }

    fn load_latest_for_action<'a>(
        &'a self,
        action_id: Uuid,
    ) -> BoxFuture<'a, Result<(Option<ScheduledAction>, Option<SponsorshipRecord>)>> {
        Box::pin(async move {
            use sqlx::Row as _;
            let action = self
                .actions
                .get_action(&action_id)
                .await
                .context("could not read the scheduled action")?;
            let row = sqlx::query(
                r#"SELECT t.terms_version, t.configuration_revision, t.scope_digest,
                          t.terms_digest, t.job_name, t.actions_snapshot, t.trigger_snapshot,
                          t.user_id, t.payer_account_id,
                          c.membership_generation, c.team_id,
                          t.term_starts_at, t.term_ends_at, t.ceiling_micro_usd,
                          c.status, c.pause_reason, c.confirmed_at, c.revoked_at
                   FROM scheduled_sponsorship_terms t
                   JOIN scheduled_sponsorship_consents c
                     ON c.action_id = t.action_id AND c.terms_version = t.terms_version
                   WHERE t.action_id = $1
                   ORDER BY t.terms_version DESC LIMIT 1"#,
            )
            .bind(action_id)
            .fetch_optional(&self.db)
            .await
            .context("could not read the latest sponsorship consent")?;
            let Some(row) = row else {
                return Ok((action, None));
            };
            let record = Self::record(
                row.get("terms_version"),
                action_id,
                row.get("configuration_revision"),
                row.get("scope_digest"),
                row.get("terms_digest"),
                row.get("job_name"),
                row.get("actions_snapshot"),
                row.get("trigger_snapshot"),
                row.get("user_id"),
                row.get("payer_account_id"),
                row.get("membership_generation"),
                row.get("team_id"),
                row.get("term_starts_at"),
                row.get("term_ends_at"),
                row.get("ceiling_micro_usd"),
                row.get("status"),
                row.get::<Option<String>, _>("pause_reason").as_deref(),
                row.get("confirmed_at"),
                row.get("revoked_at"),
            )?;
            Ok((action, Some(record)))
        })
    }

    fn insert_confirmed_consent<'a>(
        &'a self,
        consent: NewSponsorshipConsent,
    ) -> BoxFuture<'a, Result<SponsorshipRecord>> {
        Box::pin(async move {
            let mut tx = self.db.begin().await.context("could not begin consent")?;
            let terms_version: i64 = sqlx::query_scalar(
                r#"INSERT INTO scheduled_sponsorship_terms
                       (action_id, configuration_revision, scope_digest, terms_digest, job_name,
                        actions_snapshot, trigger_snapshot, user_id, payer_account_id,
                        membership_generation, team_id, term_starts_at, term_ends_at,
                        ceiling_micro_usd)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
                   RETURNING terms_version"#,
            )
            .bind(consent.action_id)
            .bind(consent.configuration_revision)
            .bind(consent.scope_digest.as_str())
            .bind(consent.terms_digest.as_str())
            .bind(consent.job_name.as_str())
            .bind(serde_json::to_value(&consent.actions_snapshot).context("actions snapshot")?)
            .bind(serde_json::to_value(&consent.trigger_snapshot).context("trigger snapshot")?)
            .bind(consent.payer_user_id.as_str())
            .bind(consent.payer_account_id)
            .bind(consent.membership_generation)
            .bind(consent.team_id)
            .bind(consent.term.starts_at)
            .bind(consent.term.ends_at)
            .bind(consent.ceiling_micro_usd)
            .fetch_one(&mut *tx)
            .await
            .context("could not mint sponsorship terms")?;
            // One confirmed consent per action: supersede, never duplicate.
            sqlx::query(
                r#"UPDATE scheduled_sponsorship_consents SET status = 'superseded', updated_at = now()
                   WHERE action_id = $1 AND status = 'confirmed'"#,
            )
            .bind(consent.action_id)
            .execute(&mut *tx)
            .await
            .context("could not supersede prior consent")?;
            let confirmed_at: DateTime<Utc> = sqlx::query_scalar(
                r#"INSERT INTO scheduled_sponsorship_consents
                       (action_id, terms_version, user_id, payer_account_id,
                        membership_generation, team_id, status, confirmed_by_user_id)
                   VALUES ($1,$2,$3,$4,$5,$6,'confirmed',$7)
                   RETURNING confirmed_at"#,
            )
            .bind(consent.action_id)
            .bind(terms_version)
            .bind(consent.payer_user_id.as_str())
            .bind(consent.payer_account_id)
            .bind(consent.membership_generation)
            .bind(consent.team_id)
            .bind(consent.confirmed_by_user_id.as_str())
            .fetch_one(&mut *tx)
            .await
            .context("could not confirm sponsorship consent")?;
            sqlx::query(
                r#"INSERT INTO scheduled_sponsorship_spend
                       (action_id, terms_version, spent_micro_usd, held_micro_usd)
                   VALUES ($1, $2, 0, 0)"#,
            )
            .bind(consent.action_id)
            .bind(terms_version)
            .execute(&mut *tx)
            .await
            .context("could not create sponsorship spend ledger")?;
            tx.commit().await.context("could not commit consent")?;
            Self::record(
                terms_version,
                consent.action_id,
                consent.configuration_revision,
                consent.scope_digest,
                consent.terms_digest,
                consent.job_name,
                serde_json::to_value(&consent.actions_snapshot).context("actions snapshot")?,
                serde_json::to_value(&consent.trigger_snapshot).context("trigger snapshot")?,
                consent.payer_user_id,
                consent.payer_account_id,
                consent.membership_generation,
                consent.team_id,
                consent.term.starts_at,
                consent.term.ends_at,
                consent.ceiling_micro_usd,
                "confirmed",
                None,
                confirmed_at,
                None,
            )
        })
    }

    fn pause_paid_runs<'a>(
        &'a self,
        action_id: Uuid,
        reason: SponsorshipPauseReason,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mut tx = self.db.begin().await.context("could not begin pause")?;
            sqlx::query(
                r#"UPDATE scheduled_sponsorship_consents
                   SET status = 'paused', pause_reason = $2, paused_at = now(), updated_at = now()
                   WHERE action_id = $1 AND status IN ('confirmed', 'paused')"#,
            )
            .bind(action_id)
            .bind(reason.code())
            .execute(&mut *tx)
            .await
            .context("could not pause paid runs")?;
            sqlx::query(r#"UPDATE scheduled_action SET enabled = false WHERE id = $1"#)
                .bind(action_id)
                .execute(&mut *tx)
                .await
                .context("could not disable the schedule")?;
            tx.commit().await.context("could not commit pause")?;
            Ok(())
        })
    }

    fn revoke_consent<'a>(
        &'a self,
        action_id: Uuid,
        revoked_by: &'a RoxUserIdStr<'static>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipRecord>>> {
        Box::pin(async move {
            use sqlx::Row as _;
            let mut tx = self.db.begin().await.context("could not begin revoke")?;
            let row = sqlx::query(
                r#"UPDATE scheduled_sponsorship_consents
                   SET status = 'revoked', pause_reason = 'consent_revoked',
                       revoked_at = now(), revoked_by_user_id = $2, updated_at = now()
                   WHERE action_id = $1 AND status IN ('confirmed', 'paused')
                   RETURNING terms_version"#,
            )
            .bind(action_id)
            .bind(revoked_by.as_ref())
            .fetch_optional(&mut *tx)
            .await
            .context("could not revoke consent")?;
            sqlx::query(r#"UPDATE scheduled_action SET enabled = false WHERE id = $1"#)
                .bind(action_id)
                .execute(&mut *tx)
                .await
                .context("could not disable the schedule")?;
            tx.commit().await.context("could not commit revoke")?;
            let Some(row) = row else {
                return Ok(None);
            };
            let _revoked_version: i64 = row.get("terms_version");
            let (_, latest) = self.load_latest_for_action(action_id).await?;
            Ok(latest)
        })
    }
}
