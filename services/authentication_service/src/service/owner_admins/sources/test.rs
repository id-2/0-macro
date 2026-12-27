use super::*;
use crate::service::{
    account_lifecycle::{LastAdmin, LifecycleError, close_account},
    owner_admins::test::{account, set_agent},
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::handle::MailboxHandle;
use sqlx::PgPool;

/// What a deployment that configures nothing gets.
fn default_sources() -> AdminSources {
    AdminSources {
        account: None,
        emails: vec![DEFAULT_BOOTSTRAP_OWNER_EMAIL.to_owned()],
        grants: true,
    }
}

async fn sign_up(db: &PgPool, email: &str) -> Uuid {
    account(&mut db.acquire().await.unwrap(), email, true).await
}

async fn grant(db: &PgPool, email: &str, account: Option<Uuid>, role: &str) {
    sqlx::query("INSERT INTO owner_platform_admins (email, account_id, role) VALUES ($1, $2, $3)")
        .bind(email)
        .bind(account)
        .bind(role)
        .execute(db)
        .await
        .unwrap();
}

async fn close(db: &PgPool, sources: &AdminSources, account: Uuid) -> Result<(), LifecycleError> {
    close_account(
        db,
        sources,
        account,
        "self_delete",
        Some(account),
        LastAdmin::Refuse,
    )
    .await
    .map(|_| ())
}

async fn status(db: &PgPool, account: Uuid) -> String {
    sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn assert_last(db: &PgPool, sources: &AdminSources, account: Uuid) {
    assert!(matches!(
        close(db, sources, account).await,
        Err(LifecycleError::LastAdmin)
    ));
    assert_eq!(status(db, account).await, "active");
}

/// The grants table is empty on a new deployment, so a rule that reads only the
/// table misses its one administrator.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_only_admin_by_configured_address_cannot_close(db: PgPool) {
    let sources = default_sources();
    let last = sign_up(&db, DEFAULT_BOOTSTRAP_OWNER_EMAIL).await;
    let member = sign_up(&db, "member@example.com").await;

    assert_last(&db, &sources, last).await;
    close(&db, &sources, member).await.unwrap();

    let other = sign_up(&db, "other@example.com").await;
    grant(&db, "other@example.com", Some(other), "admin").await;
    close(&db, &sources, last).await.unwrap();
    assert_last(&db, &sources, other).await;
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn every_source_counts_as_a_way_in(db: PgPool) {
    let by_account = sign_up(&db, "configured@example.com").await;
    let by_handle = sign_up(&db, "handle@example.com").await;
    let by_link = sign_up(&db, "linked@example.com").await;
    let by_address = sign_up(&db, "address@example.com").await;
    rox_db_client::user::handles::claim_handle_for_account_in_tx(
        &mut db.acquire().await.unwrap(),
        by_handle,
        &MailboxHandle::parse("console.owner").unwrap(),
        None,
    )
    .await
    .unwrap();
    grant(&db, "old-address@example.com", Some(by_link), "owner").await;
    grant(&db, "Address@example.com", None, "admin").await;
    sqlx::query("UPDATE rox_user SET email = 'ADDRESS@example.com' WHERE email = $1")
        .bind("address@example.com")
        .execute(&db)
        .await
        .unwrap();
    let sources = AdminSources {
        account: Some(by_account),
        emails: vec!["console.owner@rox.one".to_owned()],
        grants: true,
    };

    let mut conn = db.acquire().await.unwrap();
    let all = [by_account, by_handle, by_link, by_address];
    for account in all {
        assert!(sources.admits(&mut conn, account).await.unwrap());
        assert!(!sources.is_last_admin(&mut conn, account).await.unwrap());
    }
    drop(conn);
    for account in &all[..3] {
        close(&db, &sources, *account).await.unwrap();
    }
    assert_last(&db, &sources, by_address).await;
    let mut conn = db.acquire().await.unwrap();
    assert!(
        sources
            .anyone_can_administer(&mut conn, None)
            .await
            .unwrap()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn closing_gives_up_when_the_console_keeps_its_lock(db: PgPool) {
    let member = sign_up(&db, "member@example.com").await;
    let mut console = db.begin().await.unwrap();
    lock_admins(&mut console).await.unwrap();

    let refused = close(&db, &default_sources(), member).await;

    assert!(matches!(refused, Err(LifecycleError::Database(_))));
    assert_eq!(status(&db, member).await, "active");
}

/// Access on paper that nobody can sign in with keeps no console reachable.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_admin_who_cannot_sign_in_is_no_replacement(db: PgPool) {
    let sources = default_sources();
    let last = sign_up(&db, DEFAULT_BOOTSTRAP_OWNER_EMAIL).await;
    let mut conn = db.acquire().await.unwrap();
    let unconfirmed = account(&mut conn, "unconfirmed@example.com", false).await;
    grant(&db, "unconfirmed@example.com", Some(unconfirmed), "owner").await;
    let agent = account(&mut conn, "agent@example.com", true).await;
    set_agent(&mut conn, "agent@example.com", true).await;
    grant(&db, "agent@example.com", Some(agent), "owner").await;
    let suspended = account(&mut conn, "suspended@example.com", true).await;
    sqlx::query("UPDATE accounts SET status = 'suspended' WHERE id = $1")
        .bind(suspended)
        .execute(&mut *conn)
        .await
        .unwrap();
    grant(&db, "suspended@example.com", Some(suspended), "owner").await;
    let revoked = account(&mut conn, "revoked@example.com", true).await;
    grant(&db, "revoked@example.com", Some(revoked), "owner").await;
    sqlx::query("UPDATE owner_platform_admins SET revoked_at = now() WHERE account_id = $1")
        .bind(revoked)
        .execute(&mut *conn)
        .await
        .unwrap();
    grant(&db, "nobody@example.com", None, "owner").await;
    drop(conn);

    assert_last(&db, &sources, last).await;
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn two_admins_who_close_at_once_leave_one(db: PgPool) {
    let sources = default_sources();
    let first = sign_up(&db, DEFAULT_BOOTSTRAP_OWNER_EMAIL).await;
    let second = sign_up(&db, "second@example.com").await;
    grant(&db, "second@example.com", Some(second), "owner").await;

    let (a, b) = tokio::join!(close(&db, &sources, first), close(&db, &sources, second));

    assert_eq!([a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(), 1);
    let refused = if a.is_err() { a } else { b };
    assert!(matches!(refused, Err(LifecycleError::LastAdmin)));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_deleted_sign_in_closes_even_the_last_admin(db: PgPool) {
    let sources = default_sources();
    let last = sign_up(&db, DEFAULT_BOOTSTRAP_OWNER_EMAIL).await;

    let closed = close_account(
        &db,
        &sources,
        last,
        "fusionauth_delete_webhook",
        None,
        LastAdmin::Report,
    )
    .await
    .unwrap();
    assert!(!closed.already_closed);

    // A repeat finds it closed, whatever the rule.
    let again = close_account(&db, &sources, last, "self_delete", None, LastAdmin::Refuse)
        .await
        .unwrap();
    assert!(again.already_closed);
}

#[test]
fn configured_addresses_are_normalized() {
    assert_eq!(
        parse_emails(" Hi@Rox.One , not-an-address, b@example.com"),
        ["hi@rox.one", "b@example.com"]
    );
    assert!(parse_emails("").is_empty());
}
