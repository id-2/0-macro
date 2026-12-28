use super::*;
use std::sync::Mutex;

use rox_db_migrator::ROX_DB_MIGRATIONS;

use crate::service::{
    account_lifecycle::{LastAdmin, close_account, restore_account, restore_account_in_tx},
    owner_admins::sources::AdminSources,
};

const PROFILE: &str = "macro|person@example.com";
const SECOND_PROFILE: &str = "macro|person.second@example.com";

/// Records what it was asked to end, and fails the calls named in `failing`.
#[derive(Default)]
struct Owners {
    calls: Mutex<Vec<String>>,
    failing: Mutex<Vec<&'static str>>,
}

impl Owners {
    fn failing(names: &[&'static str]) -> Self {
        Self {
            failing: Mutex::new(names.to_vec()),
            ..Self::default()
        }
    }

    fn recover(&self) {
        self.failing.lock().unwrap().clear();
    }

    fn call(&self, name: &str, of: &str) -> Result<(), Report> {
        self.calls.lock().unwrap().push(format!("{name} {of}"));
        if self.failing.lock().unwrap().contains(&name) {
            return Err(rootcause::report!("injected failure"));
        }
        Ok(())
    }

    fn take_calls(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }
}

impl InferenceKeyRevoker for Owners {
    async fn revoke_all(&self, _: Uuid) -> Result<KeysRevoked, Report> {
        self.call("keys", "account").map(|()| KeysRevoked::All)
    }
}

impl UserDeletionGateway for Owners {
    async fn delete_scheduled_actions(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("routines", user.as_ref())
    }
    async fn delete_agent_sessions(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("sessions", user.as_ref())
    }
    async fn delete_agent_mailbox(&self, _: &RoxUserIdStr<'static>) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn leave_teams(&self, _: &RoxUserIdStr<'static>) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn delete_items(&self, _: &RoxUserIdStr<'static>) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn delete_onboarding(&self, _: &RoxUserIdStr<'static>) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn delete_contacts(&self, _: &RoxUserIdStr<'static>) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn delete_profile(&self, _: &RoxUserIdStr<'static>, _: &Uuid) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn delete_billing_customer(&self, _: &Uuid) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
    async fn delete_account(&self, _: &Uuid) -> Result<(), Report> {
        unreachable!("closing keeps the account's data")
    }
}

/// A closed account whose sign-in has a second profile without a link.
async fn closed_account(db: &PgPool) -> (Uuid, i64) {
    let (account, subject) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query("INSERT INTO accounts (id, status) VALUES ($1, 'active')")
        .bind(account)
        .execute(db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id)
         VALUES ($1, 'person', 'person@example.com', $1::text)",
    )
    .bind(subject)
    .execute(db)
    .await
    .unwrap();
    for profile in [PROFILE, SECOND_PROFILE] {
        sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#)
            .bind(profile)
            .bind(profile.trim_start_matches("macro|"))
            .bind(subject)
            .execute(db)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO account_user_links (account_id, user_profile_id, rox_user_id, is_primary)
         VALUES ($1, $2, $3, true)",
    )
    .bind(account)
    .bind(PROFILE)
    .bind(subject)
    .execute(db)
    .await
    .unwrap();
    let closed = close_account(
        db,
        &AdminSources::default(),
        account,
        "self_delete",
        Some(account),
        LastAdmin::Refuse,
    )
    .await
    .unwrap();
    (account, closed.closure.generation)
}

fn sorted(mut calls: Vec<String>) -> Vec<String> {
    calls.sort();
    calls
}

fn later() -> DateTime<Utc> {
    Utc::now() + RETRY_AFTER + Duration::minutes(1)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_failed_step_is_repeated_until_it_succeeds_and_no_other_is(db: PgPool) {
    let (account, generation) = closed_account(&db).await;
    let owners = Owners::failing(&["routines"]);

    let work = finish_closure(&db, &owners, &owners, account, generation)
        .await
        .unwrap();
    assert_eq!(work, ClosureWork::Unfinished);
    assert_eq!(
        sorted(owners.take_calls()),
        [
            "keys account".to_owned(),
            format!("routines {SECOND_PROFILE}"),
            format!("routines {PROFILE}"),
            format!("sessions {SECOND_PROFILE}"),
            format!("sessions {PROFILE}"),
        ]
    );

    // Too soon after the last attempt.
    let sweep = finish_due_closures(&db, &owners, &owners, Utc::now()).await;
    assert_eq!(sweep.unwrap(), 0);
    assert!(owners.take_calls().is_empty());

    let still_failing = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(still_failing.unwrap(), 0);
    assert_eq!(owners.take_calls().len(), 2);

    owners.recover();
    let recovered = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(recovered.unwrap(), 1);
    assert_eq!(
        sorted(owners.take_calls()),
        [
            format!("routines {SECOND_PROFILE}"),
            format!("routines {PROFILE}"),
        ]
    );

    let done = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(done.unwrap(), 0);
    assert!(owners.take_calls().is_empty());
}

/// The service stopped between the closure's commit and any of its work.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_closure_cut_off_before_its_work_is_finished_by_the_sweep(db: PgPool) {
    closed_account(&db).await;
    let owners = Owners::default();

    let sweep = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(sweep.unwrap(), 1);
    assert_eq!(owners.take_calls().len(), 5);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_restored_account_keeps_its_work(db: PgPool) {
    let (account, generation) = closed_account(&db).await;
    let mut tx = db.begin().await.unwrap();
    restore_account_in_tx(&mut tx, account, Some(account))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let owners = Owners::default();

    let work = finish_closure(&db, &owners, &owners, account, generation).await;
    assert_eq!(work.unwrap(), ClosureWork::Superseded);
    let sweep = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(sweep.unwrap(), 0);
    assert!(owners.take_calls().is_empty());
}

/// Accounts closed before the sweep existed have no receipts for its steps.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_unmarked_closure_keeps_its_work_until_it_is_marked(db: PgPool) {
    let (account, generation) = closed_account(&db).await;
    sqlx::query("DELETE FROM account_erasure_receipt")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE account_closure SET closed_at = now() - interval '20 days'")
        .execute(&db)
        .await
        .unwrap();
    let owners = Owners::default();

    let sweep = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(sweep.unwrap(), 0);
    assert!(owners.take_calls().is_empty());

    expect_work(&mut db.acquire().await.unwrap(), account, generation)
        .await
        .unwrap();
    let marked = finish_due_closures(&db, &owners, &owners, later()).await;
    assert_eq!(marked.unwrap(), 1);
    assert_eq!(owners.take_calls().len(), 5);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_restore_waits_for_the_running_step(db: PgPool) {
    let (account, generation) = closed_account(&db).await;
    let mut step = db.begin().await.unwrap();
    assert!(hold_closure(&mut step, account, generation).await.unwrap());

    let during = restore_account(&db, account, Some(account)).await;
    assert!(matches!(during, Err(LifecycleError::Database(_))));
    assert!(hold_closure(&mut step, account, generation).await.unwrap());
    step.commit().await.unwrap();

    restore_account(&db, account, Some(account)).await.unwrap();
    let mut next = db.begin().await.unwrap();
    assert!(!hold_closure(&mut next, account, generation).await.unwrap());
}
