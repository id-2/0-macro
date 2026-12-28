use ai_billing_core::{PlanTerms, PlanTermsByTier, PlanTermsSource, PlanTier};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;

use super::PgPlanTerms;

const TIERS: [PlanTier; 4] = [
    PlanTier::Free,
    PlanTier::Premium,
    PlanTier::Business,
    PlanTier::Max,
];

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn plans_stay_built_in_until_the_owner_changes_one(pool: PgPool) {
    let source = PgPlanTerms::new(pool.clone());
    let untouched: PlanTermsByTier = source.plan_terms().await.unwrap();
    for tier in TIERS {
        assert_eq!(untouched.of(tier), PlanTerms::default());
    }

    sqlx::query(
        "UPDATE owner_plan_terms SET sale_closed = TRUE, benefits = ARRAY['a', 'b'],
                max_active_routines = 7 WHERE tier = 'business'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let changed = source.plan_terms().await.unwrap();
    assert_eq!(
        changed.of(PlanTier::Business),
        PlanTerms {
            sale_closed: true,
            benefits: Some(vec!["a".into(), "b".into()]),
            max_active_routines: Some(7),
            ..PlanTerms::default()
        }
    );
    assert_eq!(changed.of(PlanTier::Max), PlanTerms::default());
}
