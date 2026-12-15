//! PostgreSQL payer resolution for scheduled sponsorship.

use anyhow::{Context, Result, anyhow};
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
        let (spent_micro_usd, held_micro_usd) = match (action_id, since) {
            (Some(action_id), Some(_since)) => {
                let ledger = sqlx::query(
                    r#"SELECT c.status, s.spent_micro_usd, s.held_micro_usd
                       FROM scheduled_sponsorship_consents c
                       LEFT JOIN scheduled_sponsorship_spend s
                         ON s.action_id = c.action_id
                        AND s.terms_version = c.terms_version
                       WHERE c.action_id = $1
                       ORDER BY c.terms_version DESC
                       LIMIT 1"#,
                )
                .bind(action_id)
                .fetch_optional(&self.db)
                .await
                .context("could not read the sponsorship spend ledger")?;
                match ledger {
                    None => (0, 0),
                    Some(row) => {
                        let status: String = row.get("status");
                        let spent: Option<i64> = row.get("spent_micro_usd");
                        let held: Option<i64> = row.get("held_micro_usd");
                        match (spent, held) {
                            (Some(spent), Some(held)) => (spent, held),
                            _ => {
                                return Err(anyhow!(
                                    "missing sponsorship spend ledger for action {action_id} ({status})"
                                ));
                            }
                        }
                    }
                }
            }
            _ => (0, 0),
        };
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
            let mut context = PayerContext::personal(owner.clone());
            context.spent_micro_usd = spent_micro_usd;
            context.held_micro_usd = held_micro_usd;
            return Ok(context);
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
        Ok(PayerContext {
            payer_user_id: owner.clone(),
            payer_account_id: Some(account_id),
            membership_generation: generation,
            team_id,
            payer_eligible: status == "active" && !has_conflict,
            spent_micro_usd,
            held_micro_usd,
        })
    }
}
