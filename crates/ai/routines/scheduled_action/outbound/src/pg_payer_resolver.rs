//! PostgreSQL payer resolution for scheduled sponsorship.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::PgPool;

use scheduled_action_core::sponsorship::PayerContext;

/// Payer identity, eligibility, and accrued spend, read live: the current
/// `owner_team_membership_history` generation for the payer's account (0 for
/// a personal payer with no team seat), whether the account may still
/// sponsor, and what this job spent since `since` (ceiling input).
pub struct PgPayerResolver {
    db: PgPool,
}

impl PgPayerResolver {
    /// Create a payer resolver over `db`.
    #[must_use]
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    /// Resolve the payer's live account, membership, and sponsored spend.
    pub async fn payer_context(
        &self,
        owner: &RoxUserIdStr<'static>,
        action_id: Option<Uuid>,
        since: Option<DateTime<Utc>>,
    ) -> Result<PayerContext> {
        use sqlx::Row as _;
        let account = sqlx::query(
            r#"SELECT a.id AS account_id, a.status AS status
               FROM accounts a JOIN account_user_links l
                 ON l.account_id = a.id
               WHERE l.user_profile_id = $1
               LIMIT 1"#,
        )
        .bind(owner.as_ref())
        .fetch_optional(&self.db)
        .await
        .context("could not read the payer's account")?;
        let Some(account) = account else {
            // No team account: a personal payer with no team seat.
            return Ok(PayerContext::personal(owner.clone()));
        };
        let account_id: Uuid = account.get("account_id");
        let status: String = account.get("status");
        let has_conflict: bool = sqlx::query_scalar(
            r#"SELECT EXISTS(
                   SELECT 1 FROM owner_team_membership_conflicts WHERE account_id = $1
               )"#,
        )
        .bind(account_id)
        .fetch_one(&self.db)
        .await
        .context("could not check membership conflicts")?;
        // The live generation: the newest history row, current or ended.
        // A drift from the confirmed generation pauses paid runs.
        let generation: i64 = sqlx::query_scalar(
            r#"SELECT COALESCE(
                   (SELECT COALESCE(ended_version, version)
                    FROM owner_team_membership_history
                    WHERE account_id = $1 ORDER BY version DESC LIMIT 1), 0)"#,
        )
        .bind(account_id)
        .fetch_one(&self.db)
        .await
        .context("could not read the membership generation")?;
        let seat: Option<(Uuid,)> = sqlx::query_as(
            r#"SELECT h.team_id
               FROM owner_team_membership_history h
               LEFT JOIN team t ON t.id = h.team_id
               WHERE h.account_id = $1 AND h.valid_until IS NULL AND t.archived_at IS NULL"#,
        )
        .bind(account_id)
        .fetch_optional(&self.db)
        .await
        .context("could not read the current team seat")?;
        let team_id = seat.map(|seat| seat.0);
        let spent_micro_usd = match (action_id, since) {
            (Some(action_id), Some(since)) => {
                // This job's counted Rox spend since the term started.
                // Personal-key rows never count toward the ceiling (BYOK
                // hits neither Rox balance).
                let usd: Option<f64> = sqlx::query_scalar(
                    r#"SELECT SUM(COALESCE(u.total::float8,
                           u.input_tokens::float8 / 1000000.0 * $3
                           + u.output_tokens::float8 / 1000000.0 * $4
                           + u.cache_read_input_tokens::float8 / 1000000.0 * $5
                           + u.cache_write_input_tokens::float8 / 1000000.0 * $6))
                       FROM ai_usage u
                       WHERE u.created_at >= $2
                         AND u.agent_api_key_id IS NULL
                         AND u.count_usage
                         AND (
                             u.routine_root_id = $1
                             OR u.routine_id = $1
                             OR u.agent_session_id IN (
                                 SELECT r.id FROM action_execution_record r
                                 WHERE r.action_id = $1 AND r.start_time >= $2 - interval '1 hour'
                             )
                         )"#,
                )
                .bind(action_id)
                .bind(since)
                .bind(ai_billing_core::FALLBACK_TOKEN_PRICES.input)
                .bind(ai_billing_core::FALLBACK_TOKEN_PRICES.output)
                .bind(ai_billing_core::FALLBACK_TOKEN_PRICES.cache_read)
                .bind(ai_billing_core::FALLBACK_TOKEN_PRICES.cache_write)
                .fetch_one(&self.db)
                .await
                .context("could not read the sponsorship spend")?;
                (usd.unwrap_or(0.0) * 1_000_000.0) as i64
            }
            _ => 0,
        };
        Ok(PayerContext {
            payer_user_id: owner.clone(),
            payer_account_id: Some(account_id),
            membership_generation: generation,
            team_id,
            payer_eligible: status == "active" && !has_conflict,
            spent_micro_usd,
        })
    }
}
