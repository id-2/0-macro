//! Reads the platform owner's plan changes.

use ai_billing_core::{BillingError, PlanTerms, PlanTermsByTier, PlanTermsSource};
use anyhow::Context;
use sqlx::PgPool;

#[cfg(test)]
mod test;

/// [`PlanTermsSource`] over `owner_plan_terms`, which the owner panel writes.
#[derive(Debug, Clone)]
pub struct PgPlanTerms(PgPool);

impl PgPlanTerms {
    /// Read through `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self(pool)
    }
}

#[async_trait::async_trait]
impl PlanTermsSource for PgPlanTerms {
    #[tracing::instrument(name = "plan_terms.read", skip_all, err)]
    async fn plan_terms(&self) -> Result<PlanTermsByTier, BillingError> {
        // One row per plan, so the whole table is the answer.
        let rows = sqlx::query!(
            "SELECT tier, name, description, benefits, sale_closed, monthly_price_cents,
                    annual_price_per_month_cents, max_active_routines, storage_quota_bytes
             FROM owner_plan_terms"
        )
        .fetch_all(&self.0)
        .await
        .map_err(|error| BillingError::Storage(error.into()))?;
        rows.into_iter()
            .map(|row| {
                let terms = PlanTerms {
                    name: row.name,
                    description: row.description,
                    benefits: row.benefits,
                    sale_closed: row.sale_closed,
                    monthly_price_cents: row.monthly_price_cents,
                    annual_price_per_month_cents: row.annual_price_per_month_cents,
                    max_active_routines: row
                        .max_active_routines
                        .map(u32::try_from)
                        .transpose()
                        .context("negative routine limit")?,
                    storage_quota_bytes: row.storage_quota_bytes,
                };
                Ok((row.tier.parse().context("unknown plan")?, terms))
            })
            .collect::<anyhow::Result<PlanTermsByTier>>()
            .map_err(BillingError::Storage)
    }
}
