use std::sync::Arc;

use ai_billing_core::{PlanTerms, PlanTermsByTier, PlanTermsSource};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use {
    ai_billing_core::BillingError, ai_billing_core::Entitlement,
    ai_billing_core::EntitlementSource, ai_billing_core::PlanTier, ai_billing_core::UserPlan,
};

use super::EntitlementRoutinePlans;
use scheduled_action_core::ports::RoutinePlans;

struct FixedPlan {
    plan: UserPlan,
}

impl EntitlementSource for FixedPlan {
    async fn entitlement(&self, _user: &RoxUserIdStr<'_>) -> ai_billing_core::Result<Entitlement> {
        panic!("routine plan lookup must use user_plan, not the full team-roster entitlement read");
    }

    async fn user_plan(&self, _user: &RoxUserIdStr<'_>) -> ai_billing_core::Result<UserPlan> {
        Ok(self.plan)
    }

    async fn stripe_customer_id(
        &self,
        _user: &RoxUserIdStr<'_>,
    ) -> ai_billing_core::Result<Option<String>> {
        Ok(None)
    }

    async fn team_payer(
        &self,
        _team_id: Uuid,
    ) -> ai_billing_core::Result<Option<RoxUserIdStr<'static>>> {
        Ok(None)
    }
}

struct FailingPlans;

impl EntitlementSource for FailingPlans {
    async fn entitlement(&self, _user: &RoxUserIdStr<'_>) -> ai_billing_core::Result<Entitlement> {
        Err(BillingError::Entitlement(anyhow::anyhow!("db unavailable")))
    }

    async fn user_plan(&self, _user: &RoxUserIdStr<'_>) -> ai_billing_core::Result<UserPlan> {
        Err(BillingError::Entitlement(anyhow::anyhow!("db unavailable")))
    }

    async fn stripe_customer_id(
        &self,
        _user: &RoxUserIdStr<'_>,
    ) -> ai_billing_core::Result<Option<String>> {
        Ok(None)
    }

    async fn team_payer(
        &self,
        _team_id: Uuid,
    ) -> ai_billing_core::Result<Option<RoxUserIdStr<'static>>> {
        Ok(None)
    }
}

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|owner@example.com").unwrap()
}

#[tokio::test]
async fn maps_each_seat_tier_without_reading_full_entitlement() {
    for tier in [
        PlanTier::Free,
        PlanTier::Premium,
        PlanTier::Business,
        PlanTier::Max,
    ] {
        let plans = EntitlementRoutinePlans::new(FixedPlan {
            plan: UserPlan {
                tier,
                unlimited: false,
            },
        });
        assert_eq!(plans.plan(&owner()).await.unwrap(), tier);
    }
}

#[tokio::test]
async fn enterprise_teams_count_as_max() {
    let plans = EntitlementRoutinePlans::new(FixedPlan {
        plan: UserPlan {
            tier: PlanTier::Premium,
            unlimited: true,
        },
    });
    assert_eq!(plans.plan(&owner()).await.unwrap(), PlanTier::Max);
}

#[tokio::test]
async fn propagates_billing_lookup_errors() {
    let plans = EntitlementRoutinePlans::new(FailingPlans);
    assert!(plans.plan(&owner()).await.is_err());
}

#[derive(Debug)]
struct TenOnMax;

#[async_trait::async_trait]
impl PlanTermsSource for TenOnMax {
    async fn plan_terms(&self) -> ai_billing_core::Result<PlanTermsByTier> {
        let terms = PlanTerms {
            max_active_routines: Some(10),
            ..PlanTerms::default()
        };
        Ok([(PlanTier::Max, terms)].into_iter().collect())
    }
}

#[tokio::test]
async fn the_owners_limit_replaces_the_built_in_one_of_that_plan_only() {
    let plans = EntitlementRoutinePlans::new(FailingPlans).with_terms(Arc::new(TenOnMax));
    for (tier, expected) in [(PlanTier::Max, 10), (PlanTier::Business, 3_000)] {
        let limit = plans.limit(tier).await.unwrap();
        assert_eq!((limit.plan(), limit.max_active()), (tier, expected));
    }
}
