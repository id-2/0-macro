use sqlx::PgPool;
use uuid::Uuid;

use super::populate_jwt_for_email;

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn populate_jwt_confirms_unconfirmed_signup_on_first_login(db: PgPool) {
    let rox_user_id = Uuid::now_v7();
    let email = "first-login-confirm@example.com";
    let user_id = format!("macro|{email}");

    sqlx::query!(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id, has_trialed, signup_confirmed)
           VALUES ($1, $2, $3, 'cus_jwt_confirm', false, false)"#,
        rox_user_id,
        email,
        email,
    )
    .execute(&db)
    .await
    .unwrap();

    sqlx::query!(
        r#"INSERT INTO "User" (id, email, "stripeCustomerId", rox_user_id)
           VALUES ($1, $2, 'cus_jwt_confirm', $3)"#,
        &user_id,
        email,
        rox_user_id,
    )
    .execute(&db)
    .await
    .unwrap();

    let response = populate_jwt_for_email(&db, email).await.unwrap();
    assert_eq!(response.user_id, user_id);
    assert_eq!(response.root_rox_id, Some(rox_user_id));
    assert_eq!(
        response.access_generation, None,
        "unlinked profiles mint tokens without a generation claim"
    );

    let confirmed = sqlx::query_scalar!(
        r#"SELECT signup_confirmed FROM rox_user WHERE id = $1"#,
        rox_user_id,
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(
        confirmed,
        "populate_jwt should confirm signup_confirmed as fallback when user.create.complete did not run"
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn populate_jwt_returns_the_linked_account_generation(db: PgPool) {
    let rox_user_id = Uuid::now_v7();
    let account_id = Uuid::now_v7();
    let email = "linked-generation@example.com";
    let user_id = format!("macro|{email}");

    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id, has_trialed, signup_confirmed)
           VALUES ($1, $2, $3, 'cus_jwt_generation', false, true)"#,
    )
    .bind(rox_user_id)
    .bind(email)
    .bind(email)
    .execute(&db)
    .await
    .unwrap();

    sqlx::query(
        r#"INSERT INTO "User" (id, email, "stripeCustomerId", rox_user_id)
           VALUES ($1, $2, 'cus_jwt_generation', $3)"#,
    )
    .bind(&user_id)
    .bind(email)
    .bind(rox_user_id)
    .execute(&db)
    .await
    .unwrap();

    sqlx::query(
        r#"INSERT INTO accounts (id, status, access_generation)
           VALUES ($1, 'active', 2)"#,
    )
    .bind(account_id)
    .execute(&db)
    .await
    .unwrap();

    sqlx::query(
        r#"INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
           VALUES ($1, $2, $3, TRUE)"#,
    )
    .bind(account_id)
    .bind(rox_user_id)
    .bind(&user_id)
    .execute(&db)
    .await
    .unwrap();

    let response = populate_jwt_for_email(&db, email).await.unwrap();
    assert_eq!(response.user_id, user_id);
    assert_eq!(
        response.access_generation,
        Some(2),
        "the minted token must carry the account's current generation"
    );
}
