//! Routine owners' plans, read from their billing entitlements.

use std::sync::Arc;

use ai_billing_core::{BuiltInPlanTerms, EntitlementSource, PlanTermsSource, PlanTier};
use anyhow::Result;
use rox_user_id::user_id::RoxUserIdStr;

use scheduled_action_core::ports::RoutinePlans;
use scheduled_action_core::routine_limit::RoutineLimit;

#[cfg(test)]
mod test;

/// A user's own seat plan, or Max for a member of an enterprise team, whose
/// AI is billed out of band. Uses [`EntitlementSource::user_plan`] so reading
/// a routine owner's tier never scans their team's full member roster.
pub struct EntitlementRoutinePlans<Entitlements> {
    entitlements: Entitlements,
    terms: Arc<dyn PlanTermsSource>,
}

impl<Entitlements> EntitlementRoutinePlans<Entitlements> {
    /// Read plans through `entitlements`.
    pub fn new(entitlements: Entitlements) -> Self {
        Self {
            entitlements,
            terms: Arc::new(BuiltInPlanTerms),
        }
    }

    /// Apply the routine limits the platform owner set.
    pub fn with_terms(mut self, terms: Arc<dyn PlanTermsSource>) -> Self {
        self.terms = terms;
        self
    }
}

impl<Entitlements: EntitlementSource> RoutinePlans for EntitlementRoutinePlans<Entitlements> {
    async fn plan(&self, owner: &RoxUserIdStr<'static>) -> Result<PlanTier> {
        let plan = self.entitlements.user_plan(owner).await?;
        Ok(if plan.unlimited {
            PlanTier::Max
        } else {
            plan.tier
        })
    }

    async fn limit(&self, plan: PlanTier) -> Result<RoutineLimit> {
        let terms = self.terms.plan_terms().await?.of(plan);
        Ok(terms
            .max_active_routines
            .map_or(RoutineLimit::for_plan(plan), |max| {
                RoutineLimit::set_by_owner(plan, max)
            }))
    }
}
