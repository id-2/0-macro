use rox_user_id::handle::MailboxHandle;
use uuid::Uuid;

use crate::user::handles::{HandleError, claim_handle_for_account_in_tx};

#[cfg(test)]
mod test;

/// Why an authenticated handle claim could not be completed.
#[derive(Debug, thiserror::Error)]
pub enum ClaimHandleError {
    /// Another account, Team, reservation, or retired tombstone already owns this handle.
    #[error("mailbox handle is already taken")]
    Taken,
    /// This account already claimed a different handle.
    #[error("account already claimed a different mailbox handle")]
    AlreadyClaimed,
    /// The authenticated FusionAuth id was not a UUID.
    #[error("invalid account identity")]
    InvalidIdentity,
    /// The claim could not be persisted.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

async fn resolve_or_create_account_id_in_tx(
    conn: &mut sqlx::PgConnection,
    rox_user_id: Uuid,
    email: &str,
) -> Result<Uuid, sqlx::Error> {
    let user_profile_id = format!("macro|{}", email.trim().to_ascii_lowercase());

    if let Some(existing_account_id) = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE rox_user_id = $1 OR user_profile_id = $2
        LIMIT 1
        "#,
    )
    .bind(rox_user_id)
    .bind(&user_profile_id)
    .fetch_optional(&mut *conn)
    .await?
    {
        return Ok(existing_account_id);
    }

    let account_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO accounts (id, status, plan_tier)
        VALUES ($1, 'active', 'rox_pilot')
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
        VALUES ($1, $2, $3, TRUE)
        ON CONFLICT (account_id, user_profile_id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .bind(rox_user_id)
    .bind(&user_profile_id)
    .execute(&mut *conn)
    .await?;

    Ok(account_id)
}

/// Claims `handle` for the FusionAuth user inside one transaction across both
/// `rox_user` and the unified `handles` registry, or returns success when
/// they already own that exact handle. Existing usernames remain untouched
/// until this one-time transition.
pub async fn claim_handle(
    db: &sqlx::PgPool,
    fusionauth_user_id: &str,
    handle: &MailboxHandle,
) -> Result<(), ClaimHandleError> {
    let fusionauth_user_id = rox_uuid::string_to_uuid(fusionauth_user_id)
        .map_err(|_| ClaimHandleError::InvalidIdentity)?;

    let mut tx = db.begin().await?;
    if handle.reserved_for_claim()
        && !crate::user::handles::owns_protected_handle_in_tx(&mut tx, fusionauth_user_id, handle)
            .await?
    {
        return Err(ClaimHandleError::Taken);
    }

    let email = match sqlx::query_scalar::<_, String>(
        r#"
        UPDATE rox_user
        SET username = $2,
            mailbox_handle_claimed_at = COALESCE(mailbox_handle_claimed_at, now())
        WHERE id = $1
          AND (mailbox_handle_claimed_at IS NULL OR lower(username) = lower($2))
        RETURNING email
        "#,
    )
    .bind(fusionauth_user_id)
    .bind(handle.as_str())
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(email)) => email,
        Ok(None) => return Err(ClaimHandleError::AlreadyClaimed),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(ClaimHandleError::Taken);
        }
        Err(error) => return Err(ClaimHandleError::Database(error)),
    };

    let account_id =
        resolve_or_create_account_id_in_tx(&mut tx, fusionauth_user_id, &email).await?;

    match claim_handle_for_account_in_tx(&mut tx, account_id, handle, None).await {
        Ok(_) => {
            tx.commit().await?;
            Ok(())
        }
        Err(
            HandleError::AlreadyTaken
            | HandleError::ReservationExpired
            | HandleError::InvalidOrReserved
            | HandleError::RateLimited,
        ) => Err(ClaimHandleError::Taken),
        Err(HandleError::AlreadyHasActiveHandle | HandleError::HandleChangeDisabled) => {
            Err(ClaimHandleError::AlreadyClaimed)
        }
        Err(HandleError::Database(error)) => Err(ClaimHandleError::Database(error)),
    }
}
