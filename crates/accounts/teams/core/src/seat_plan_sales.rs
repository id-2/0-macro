//! Which seat plans the platform owner currently sells.

use std::{future::Future, pin::Pin};

use super::model::SeatPlan;

/// A boxed future, so the port can be shared as a trait object.
pub type OnSaleFuture<'a> = Pin<Box<dyn Future<Output = Result<bool, anyhow::Error>> + Send + 'a>>;

/// Answers whether a purchase or a plan move may pick a plan today. Seats
/// already on a plan keep it when its sale ends.
pub trait SeatPlanSales: std::fmt::Debug + Send + Sync + 'static {
    /// Whether `plan` may be picked now.
    fn on_sale(&self, plan: SeatPlan) -> OnSaleFuture<'_>;
}

/// Sells every [`SeatPlan::PURCHASABLE`] plan. The default until a
/// composition root wires the owner's settings in.
#[derive(Debug)]
pub struct EveryPlanOnSale;

impl SeatPlanSales for EveryPlanOnSale {
    fn on_sale(&self, plan: SeatPlan) -> OnSaleFuture<'_> {
        Box::pin(async move { Ok(SeatPlan::PURCHASABLE.contains(&plan)) })
    }
}
