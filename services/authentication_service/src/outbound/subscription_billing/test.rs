use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(
        path = "../../../../../crates/accounts/teams/outbound/fixtures",
        scripts("teams")
    )
)]
async fn archived_team_owner_cannot_read_subscription_billing(
    pool: sqlx::PgPool,
) -> anyhow::Result<()> {
    let reader = StripeBillingReader::new(
        teams_outbound::team_repo::TeamRepositoryImpl::new(pool.clone()),
        SeatPrices {
            premium: Default::default(),
            business: Default::default(),
            max: Default::default(),
        },
    );
    let owner = RoxUserIdStr::parse_from_str("macro|user@user.com")?;
    let team_id = uuid::Uuid::parse_str("11111111-1111-1111-1111-111111111111")?;
    let scope = SubscriptionScope::Team { team_id };
    assert!(reader.access(scope, &owner).await?.can_view());
    sqlx::query!("UPDATE team SET archived_at = now() WHERE id = $1", team_id)
        .execute(&pool)
        .await?;
    assert!(!reader.access(scope, &owner).await?.can_view());
    let (access, seats) = reader.directory(scope, &owner).await?;
    assert!(!access.can_view());
    assert!(seats.is_empty());
    Ok(())
}

#[test]
fn transformed_and_tiered_provider_prices_are_not_flat_recurring_amounts() {
    let mut price = stripe::Price {
        currency: Some(stripe::Currency::USD),
        unit_amount: Some(2500),
        billing_scheme: Some(stripe::PriceBillingScheme::PerUnit),
        recurring: Some(stripe::Recurring {
            interval: stripe::RecurringInterval::Month,
            interval_count: 1,
            usage_type: stripe::RecurringUsageType::Licensed,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(fixed_price(&price).unwrap().unit_amount, 2500);
    price.transform_quantity = Some(stripe::TransformQuantity {
        divide_by: 5,
        round: stripe::TransformQuantityRound::Up,
    });
    assert!(fixed_price(&price).is_none());
    price.transform_quantity = None;
    price.billing_scheme = Some(stripe::PriceBillingScheme::Tiered);
    assert!(fixed_price(&price).is_none());
    price.billing_scheme = Some(stripe::PriceBillingScheme::PerUnit);
    price.unit_amount_decimal = Some("2500.5".to_owned());
    assert!(fixed_price(&price).is_none());
}
