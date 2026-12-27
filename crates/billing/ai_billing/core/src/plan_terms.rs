//! What the platform owner changed about each plan, on top of the built-in
//! values of [`PlanTier`].

use std::collections::HashMap;

use super::models::{BillingError, PlanTier, Result};

#[cfg(test)]
mod test;

/// The owner's changes to one plan. `None` keeps the built-in value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanTerms {
    /// Display name.
    pub name: Option<String>,
    /// One sentence about who the plan is for.
    pub description: Option<String>,
    /// What the plan gives, in the owner's words.
    pub benefits: Option<Vec<String>>,
    /// The owner stopped new purchases of the plan.
    pub sale_closed: bool,
    /// The month-to-month price per seat the owner wants, cents.
    pub monthly_price_cents: Option<i64>,
    /// The price per seat per month the owner wants when billed annually, cents.
    pub annual_price_per_month_cents: Option<i64>,
    /// How many routines a person may keep active at once.
    pub max_active_routines: Option<u32>,
    /// Personal storage, bytes.
    pub storage_quota_bytes: Option<i64>,
}

impl PlanTerms {
    /// Whether the owner wants a price other than the one the payment
    /// provider charges for `tier`.
    pub fn price_differs(&self, tier: PlanTier) -> bool {
        self.monthly_price_cents
            .is_some_and(|price| price != tier.monthly_price_cents())
            || self
                .annual_price_per_month_cents
                .is_some_and(|price| Some(price) != tier.annual_price_per_month_cents())
    }

    /// Whether a new purchase or plan move may pick `tier`. A plan whose
    /// wanted price is not charged yet is off sale, so nobody is shown one
    /// price and billed another.
    pub fn on_sale(&self, tier: PlanTier) -> bool {
        tier.is_paid() && !self.sale_closed && !self.price_differs(tier)
    }
}

/// Every plan's [`PlanTerms`]; a plan without a row keeps its built-in values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanTermsByTier(HashMap<PlanTier, PlanTerms>);

impl PlanTermsByTier {
    /// The owner's changes to `tier`.
    pub fn of(&self, tier: PlanTier) -> PlanTerms {
        self.0.get(&tier).cloned().unwrap_or_default()
    }
}

impl FromIterator<(PlanTier, PlanTerms)> for PlanTermsByTier {
    fn from_iter<T: IntoIterator<Item = (PlanTier, PlanTerms)>>(terms: T) -> Self {
        Self(terms.into_iter().collect())
    }
}

/// Where the owner's plan changes are kept. Object-safe (`async_trait`), so
/// hosts share one `Arc<dyn PlanTermsSource>`.
#[async_trait::async_trait]
pub trait PlanTermsSource: std::fmt::Debug + Send + Sync + 'static {
    /// The current terms of every plan.
    async fn plan_terms(&self) -> Result<PlanTermsByTier, BillingError>;
}

/// Plans exactly as built in, for a composition without the owner's changes.
#[derive(Debug)]
pub struct BuiltInPlanTerms;

#[async_trait::async_trait]
impl PlanTermsSource for BuiltInPlanTerms {
    async fn plan_terms(&self) -> Result<PlanTermsByTier, BillingError> {
        Ok(PlanTermsByTier::default())
    }
}
