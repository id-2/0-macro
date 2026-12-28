use super::*;

#[test]
fn a_plan_is_sold_only_at_the_price_that_is_charged() {
    let unchanged = PlanTerms::default();
    assert!(!unchanged.on_sale(PlanTier::Free));
    assert!(unchanged.on_sale(PlanTier::Business));

    let same_price = PlanTerms {
        monthly_price_cents: Some(9_000),
        annual_price_per_month_cents: Some(8_000),
        ..PlanTerms::default()
    };
    assert!(same_price.on_sale(PlanTier::Business));

    let closed = PlanTerms {
        sale_closed: true,
        ..PlanTerms::default()
    };
    assert!(!closed.on_sale(PlanTier::Business));

    for changed in [
        PlanTerms {
            monthly_price_cents: Some(9_500),
            ..PlanTerms::default()
        },
        PlanTerms {
            annual_price_per_month_cents: Some(7_500),
            ..PlanTerms::default()
        },
    ] {
        assert!(!changed.on_sale(PlanTier::Business));
    }
    // Pro is not charged annually at all, so any annual price is a new one.
    let annual_pro = PlanTerms {
        annual_price_per_month_cents: Some(3_000),
        ..PlanTerms::default()
    };
    assert!(!annual_pro.on_sale(PlanTier::Premium));
}
