use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use uuid::Uuid;

/// A team with one company and one contact that belongs to no company.
async fn team_with_crm(pool: &PgPool, user: &str) -> anyhow::Result<Uuid> {
    let (rox_user, team) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query!(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)",
        rox_user,
        user
    )
    .execute(pool)
    .await?;
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2)"#,
        user,
        rox_user
    )
    .execute(pool)
    .await?;
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id) VALUES ($1, 'CRM fixture', $2)",
        team,
        user
    )
    .execute(pool)
    .await?;
    sqlx::query!(
        "INSERT INTO crm_companies (id, team_id, first_interaction, last_interaction)
         VALUES ($1, $2, now(), now())",
        Uuid::now_v7(),
        team
    )
    .execute(pool)
    .await?;
    sqlx::query!(
        "INSERT INTO crm_contacts (id, team_id, email, first_interaction, last_interaction)
         VALUES ($1, $2, 'independent@example.com', now(), now())",
        Uuid::now_v7(),
        team
    )
    .execute(pool)
    .await?;
    Ok(team)
}

async fn records(pool: &PgPool, team: Uuid) -> anyhow::Result<(i64, i64)> {
    let row = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM crm_companies WHERE team_id = $1) AS "companies!",
                  (SELECT count(*) FROM crm_contacts WHERE team_id = $1) AS "contacts!""#,
        team
    )
    .fetch_one(pool)
    .await?;
    Ok((row.companies, row.contacts))
}

/// The switch works again since migration 20261118000001 dropped its guard.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn turning_crm_off_purges_only_that_team_and_on_restores_nothing(
    pool: PgPool,
) -> anyhow::Result<()> {
    let team = team_with_crm(&pool, "macro|switch@example.com").await?;
    let other = team_with_crm(&pool, "macro|other@example.com").await?;
    let settings = TeamCrmSettingsRepositoryImpl::new(pool.clone());
    assert!(settings.get_crm_enabled(&team).await?, "no row means on");

    settings.disable_crm_and_purge_data(&team).await?;
    assert!(!settings.get_crm_enabled(&team).await?);
    assert_eq!(records(&pool, team).await?, (0, 0));
    assert!(settings.get_crm_enabled(&other).await?);
    assert_eq!(records(&pool, other).await?, (1, 1));

    assert!(settings.enable_crm(&team).await?);
    assert!(!settings.enable_crm(&team).await?, "already on");
    assert!(settings.get_crm_enabled(&team).await?);
    assert_eq!(records(&pool, team).await?, (0, 0));
    Ok(())
}
