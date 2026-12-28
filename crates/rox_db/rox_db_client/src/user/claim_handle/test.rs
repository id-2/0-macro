use super::*;
use crate::user::create_user::create_user;
use std::collections::HashSet;

async fn insert_user(pool: &sqlx::PgPool, fusionauth_user_id: &str, username: &str, email: &str) {
    create_user(
        pool,
        fusionauth_user_id,
        username,
        email,
        true,
        &format!("customer-{fusionauth_user_id}"),
        None,
        None,
        HashSet::new(),
        false,
    )
    .await
    .unwrap();
}

#[sqlx::test]
async fn claimed_handles_are_unique_without_silent_suffixes(pool: sqlx::PgPool) {
    let first = uuid::Uuid::new_v4().to_string();
    let second = uuid::Uuid::new_v4().to_string();
    insert_user(&pool, &first, "ada@example.com", "ada@example.com").await;
    insert_user(&pool, &second, "ada", "second@example.com").await;

    let handle = MailboxHandle::parse("ada").unwrap();
    assert!(matches!(
        claim_handle(&pool, &first, &handle).await,
        Err(ClaimHandleError::Taken)
    ));

    let username = sqlx::query_scalar!(
        "SELECT username FROM rox_user WHERE id = $1",
        uuid::Uuid::parse_str(&first).unwrap()
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(username, "ada@example.com");
}

#[sqlx::test]
async fn case_variant_claimed_handle_is_taken_without_a_suffix(pool: sqlx::PgPool) {
    let first = uuid::Uuid::new_v4().to_string();
    let second = uuid::Uuid::new_v4().to_string();
    insert_user(&pool, &first, "first@example.com", "first@example.com").await;
    insert_user(&pool, &second, "second@example.com", "second@example.com").await;
    sqlx::query!(
        "UPDATE rox_user SET username = 'ADA', mailbox_handle_claimed_at = now() WHERE id = $1",
        uuid::Uuid::parse_str(&first).unwrap()
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(matches!(
        claim_handle(&pool, &second, &MailboxHandle::parse("ada").unwrap()).await,
        Err(ClaimHandleError::Taken)
    ));
    let username = sqlx::query_scalar!(
        "SELECT username FROM rox_user WHERE id = $1",
        uuid::Uuid::parse_str(&second).unwrap()
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(username, "second@example.com");
}

#[sqlx::test]
async fn second_claim_of_the_same_handle_fails_without_renaming_the_owner(pool: sqlx::PgPool) {
    let owner = uuid::Uuid::new_v4().to_string();
    let second = uuid::Uuid::new_v4().to_string();
    insert_user(&pool, &owner, "owner@example.com", "owner@example.com").await;
    insert_user(&pool, &second, "second@example.com", "second@example.com").await;

    let handle = MailboxHandle::parse("ada").unwrap();
    claim_handle(&pool, &owner, &handle).await.unwrap();

    assert!(matches!(
        claim_handle(&pool, &second, &handle).await,
        Err(ClaimHandleError::Taken)
    ));

    let owner_username = sqlx::query_scalar!(
        "SELECT username FROM rox_user WHERE id = $1",
        uuid::Uuid::parse_str(&owner).unwrap()
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(owner_username, "ada");

    let second_username = sqlx::query_scalar!(
        "SELECT username FROM rox_user WHERE id = $1",
        uuid::Uuid::parse_str(&second).unwrap()
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(second_username, "second@example.com");
}

#[sqlx::test]
async fn legacy_username_is_preserved_until_claimed(pool: sqlx::PgPool) {
    let user = uuid::Uuid::new_v4().to_string();
    insert_user(&pool, &user, "ada@example.com", "ada@example.com").await;

    claim_handle(&pool, &user, &MailboxHandle::parse("ada").unwrap())
        .await
        .unwrap();
    claim_handle(&pool, &user, &MailboxHandle::parse("ada").unwrap())
        .await
        .unwrap();

    let username = sqlx::query_scalar!(
        "SELECT username FROM rox_user WHERE id = $1",
        uuid::Uuid::parse_str(&user).unwrap()
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(username, "ada");
}

#[sqlx::test]
async fn a_protected_handle_requires_evidence_before_the_first_write(pool: sqlx::PgPool) {
    let id = uuid::Uuid::new_v4();
    let email = "fresh@example.org";
    insert_user(&pool, &id.to_string(), "stats", email).await;
    let handle = MailboxHandle::parse("stats").unwrap();
    assert!(matches!(
        claim_handle(&pool, &id.to_string(), &handle).await,
        Err(ClaimHandleError::Taken)
    ));
    let row = crate::rox_user::get_rox_user(&pool, &id.to_string())
        .await
        .unwrap();
    assert_eq!(row.username, email);

    sqlx::query!(
        "UPDATE rox_user SET username = 'stats', mailbox_handle_claimed_at = now() WHERE id = $1",
        id
    )
    .execute(&pool)
    .await
    .unwrap();
    claim_handle(&pool, &id.to_string(), &handle).await.unwrap();
    claim_handle(&pool, &id.to_string(), &handle).await.unwrap();
}
