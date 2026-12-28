use std::collections::HashSet;

use sqlx::{Pool, Postgres};

#[cfg(test)]
mod test;

/// Creates a new user in the database and attaches provided roles
///
/// `rox_user_customer_id` supplies the required legacy account key. Only an
/// actual Stripe customer belongs in the optional profile billing field.
#[expect(clippy::too_many_arguments, reason = "too annoying to fix")]
#[tracing::instrument(skip(db))]
pub async fn create_user(
    db: &Pool<Postgres>,
    id: &str,
    username: &str,
    email: &str,
    is_verified: bool,
    rox_user_customer_id: &str,
    stripe_customer_id: Option<&str>,
    organization_id: Option<i32>,
    roles: HashSet<String>,
    is_agent: bool,
) -> anyhow::Result<String> {
    let id = rox_uuid::string_to_uuid(id)?;

    let mut transaction = db.begin().await?;

    // Create macro user (unconfirmed until FusionAuth fires user.create.complete
    // or mints a JWT, so a retry after a timed-out user.create can adopt it).
    let username = crate::rox_user::signup_username(username, email);
    let claim_handle_now = rox_user_id::handle::MailboxHandle::parse(username).is_ok();
    let rox_user_id: uuid::Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO "rox_user" (
            "id", "username", "stripe_customer_id", "email", "has_trialed",
            "signup_confirmed", "mailbox_handle_claimed_at"
        )
        VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $7 THEN now() ELSE NULL END)
        RETURNING id
        "#,
    )
    .bind(id)
    .bind(username)
    .bind(rox_user_customer_id)
    .bind(email)
    .bind(false) // has_trialed
    .bind(false) // signup_confirmed
    .bind(claim_handle_now)
    .fetch_one(&mut *transaction)
    .await?;

    sqlx::query!(
        r#"
        INSERT INTO "rox_user_email_verification" ("rox_user_id", "email", "is_verified")
        VALUES ($1, $2, $3)
        "#,
        &id,
        email,
        is_verified
    )
    .execute(&mut *transaction)
    .await?;

    // Create user profile
    let id = format!("macro|{}", email);

    let user_id = sqlx::query!(
        r#"
        INSERT INTO "User" ("id", "email", "stripeCustomerId", "organizationId", "rox_user_id", "isAgent")
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
        &id,
        email,
        stripe_customer_id,
        organization_id,
        &rox_user_id,
        is_agent
    )
    .map(|row| row.id)
    .fetch_one(&mut *transaction)
    .await?;

    for role in roles {
        sqlx::query!(
            r#"
            INSERT INTO "RolesOnUsers" ("userId", "roleId")
            VALUES ($1, $2)
        "#,
            user_id,
            role
        )
        .execute(&mut *transaction)
        .await?;
    }

    // Bind an immutable `account_id` UUID for every profile (RX-01). Agents get
    // their own immutable account and the same account-state contract.
    crate::user::account::ensure_account_for_profile_in_tx(
        &mut *transaction,
        rox_user_id,
        &id,
        crate::user::account::AccountStatus::Pending,
        true,
        is_agent,
    )
    .await?;

    transaction.commit().await?;

    Ok(id)
}

/// Creates a new user profile in the database and attaches provided roles
#[tracing::instrument(skip(db))]
pub async fn create_user_profile(
    db: &Pool<Postgres>,
    id: &str,
    email: &str,
    organization_id: Option<i32>,
    roles: HashSet<String>,
) -> anyhow::Result<()> {
    let rox_user_id = rox_uuid::string_to_uuid(id)?;
    let user_profile_id = format!("macro|{}", email);

    let mut transaction = db.begin().await?;

    let user_id = sqlx::query!(
        r#"
        INSERT INTO "User" ("id", "email", "organizationId", "rox_user_id", "isAgent")
        VALUES (
            $1, $2, $3, $4,
            COALESCE((SELECT BOOL_OR(u."isAgent") FROM "User" u WHERE u.rox_user_id = $4), FALSE)
        )
        RETURNING id
        "#,
        &user_profile_id,
        email,
        organization_id,
        &rox_user_id
    )
    .map(|row| row.id)
    .fetch_one(&mut *transaction)
    .await?;

    let is_agent = sqlx::query_scalar::<_, bool>(r#"SELECT "isAgent" FROM "User" WHERE id = $1"#)
        .bind(&user_profile_id)
        .fetch_one(&mut *transaction)
        .await?;

    for role in roles {
        sqlx::query!(
            r#"
            INSERT INTO "RolesOnUsers" ("userId", "roleId")
            VALUES ($1, $2)
        "#,
            user_id,
            role
        )
        .execute(&mut *transaction)
        .await?;
    }

    crate::user::account::ensure_account_for_profile_in_tx(
        &mut *transaction,
        rox_user_id,
        &user_profile_id,
        crate::user::account::AccountStatus::Pending,
        false,
        is_agent,
    )
    .await?;

    transaction.commit().await?;

    Ok(())
}
