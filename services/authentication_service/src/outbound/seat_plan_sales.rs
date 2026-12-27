//! Seat plans on sale, by the platform owner's plan terms.

use std::sync::Arc;

use ai_billing_core::{PlanTermsSource, PlanTier};
use teams_core::{
    model::SeatPlan,
    seat_plan_sales::{OnSaleFuture, SeatPlanSales},
};

/// Bridges the billing catalog's terms to checkout, plan changes and teams.
#[derive(Debug)]
pub(crate) struct OwnerSeatPlanSales(pub(crate) Arc<dyn PlanTermsSource>);

impl SeatPlanSales for OwnerSeatPlanSales {
    fn on_sale(&self, plan: SeatPlan) -> OnSaleFuture<'_> {
        let tier = match plan {
            SeatPlan::Premium => PlanTier::Premium,
            SeatPlan::Business => PlanTier::Business,
            SeatPlan::Max => PlanTier::Max,
        };
        Box::pin(async move { Ok(self.0.plan_terms().await?.of(tier).on_sale(tier)) })
    }
}
