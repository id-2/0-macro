use super::*;
use std::sync::Mutex;

use chrono::Utc;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;

use crate::service::account_lifecycle::{close_account, erasure_receipts};

#[derive(Default)]
struct FakeGateway {
    calls: Mutex<Vec<String>>,
    fail_at: Option<usize>,
}

impl FakeGateway {
    fn call(&self, name: &str, user: &str) -> Result<(), Report> {
        let mut calls = self.calls.lock().unwrap();
        calls.push(format!("{name}:{user}"));
        if self.fail_at == Some(calls.len()) {
            return Err(rootcause::report!("injected cleanup failure"));
        }
        Ok(())
    }
}

impl UserDeletionGateway for FakeGateway {
    async fn delete_scheduled_actions(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("actions", user.as_ref())
    }
    async fn delete_agent_sessions(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("sessions", user.as_ref())
    }
    async fn delete_agent_mailbox(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("mailbox", user.as_ref())
    }
    async fn leave_teams(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("teams", user.as_ref())
    }
    async fn delete_items(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("items", user.as_ref())
    }
    async fn delete_onboarding(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("onboarding", user.as_ref())
    }
    async fn delete_contacts(&self, user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.call("contacts", user.as_ref())
    }
    async fn delete_profile(&self, user: &RoxUserIdStr<'static>, _: &Uuid) -> Result<(), Report> {
        self.call("profile", user.as_ref())
    }
    async fn delete_billing_customer(&self, _: &Uuid) -> Result<(), Report> {
        self.call("customer", "")
    }
    async fn delete_account(&self, _: &Uuid) -> Result<(), Report> {
        self.call("account", "")
    }
}

fn users() -> Vec<RoxUserIdStr<'static>> {
    ["a@example.com", "b@example.com"]
        .into_iter()
        .map(|email| RoxUserIdStr::try_from_email(email).unwrap())
        .collect()
}

fn expected_calls() -> Vec<String> {
    let mut expected = Vec::new();
    for user in users() {
        for step in [
            "actions",
            "sessions",
            "mailbox",
            "teams",
            "items",
            "onboarding",
            "contacts",
            "profile",
        ] {
            expected.push(format!("{step}:{user}"));
        }
    }
    expected.push("customer:".into());
    expected.push("account:".into());
    expected
}

#[tokio::test]
async fn all_profiles_are_cleaned_before_the_account_is_deleted() {
    let gateway = FakeGateway::default();
    delete_user_data(&gateway, &Uuid::now_v7(), &users())
        .await
        .unwrap();
    assert_eq!(*gateway.calls.lock().unwrap(), expected_calls());
}

#[tokio::test]
async fn every_failure_stops_deletion_without_erasing_retry_state() {
    let expected = expected_calls();
    for fail_at in 1..=expected.len() {
        let gateway = FakeGateway {
            fail_at: Some(fail_at),
            ..Default::default()
        };
        assert!(
            delete_user_data(&gateway, &Uuid::now_v7(), &users())
                .await
                .is_err()
        );
        assert_eq!(*gateway.calls.lock().unwrap(), expected[..fail_at]);
    }
}

#[tokio::test]
async fn retry_after_profiles_are_gone_still_deletes_the_account() {
    let gateway = FakeGateway::default();
    delete_user_data(&gateway, &Uuid::now_v7(), &[])
        .await
        .unwrap();
    assert_eq!(*gateway.calls.lock().unwrap(), ["customer:", "account:"]);
}

#[derive(Default)]
struct StepFakeGateway {
    calls: Mutex<Vec<&'static str>>,
    fail_step: Option<&'static str>,
}

impl StepFakeGateway {
    fn step(&self, name: &'static str) -> Result<(), Report> {
        self.calls.lock().unwrap().push(name);
        if self.fail_step == Some(name) {
            return Err(rootcause::report!("{name} step failed"));
        }
        Ok(())
    }
}

impl UserDeletionGateway for StepFakeGateway {
    async fn delete_scheduled_actions(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_SCHEDULED_ACTIONS)
    }
    async fn delete_agent_sessions(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_AGENT_SESSIONS)
    }
    async fn delete_agent_mailbox(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_AGENT_MAILBOX)
    }
    async fn leave_teams(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_TEAMS)
    }
    async fn delete_items(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_ITEMS)
    }
    async fn delete_onboarding(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_ONBOARDING)
    }
    async fn delete_contacts(&self, _user: &RoxUserIdStr<'static>) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_CONTACTS)
    }
    async fn delete_profile(
        &self,
        _user: &RoxUserIdStr<'static>,
        _account: &Uuid,
    ) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_PROFILE)
    }
    async fn delete_billing_customer(&self, _account: &Uuid) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_BILLING_CUSTOMER)
    }
    async fn delete_account(&self, _account: &Uuid) -> Result<(), Report> {
        self.step(ERASURE_SERVICE_ACCOUNT)
    }
}

#[tokio::test]
async fn receipted_run_erases_every_service_in_order() {
    let gateway = StepFakeGateway::default();
    let account = Uuid::now_v7();
    let (outcomes, outcome) = run_erasure_steps(&gateway, &account, &users()).await;
    assert_eq!(outcome, ErasureRunOutcome::Complete);
    // 8 per-user steps x 2 users + billing customer + account.
    assert_eq!(outcomes.len(), 18);
    assert!(
        outcomes
            .iter()
            .all(|step| step.outcome == ERASURE_OUTCOME_ERASED)
    );
    let calls = gateway.calls.lock().unwrap();
    assert_eq!(calls.len(), 18);
    assert_eq!(
        calls[0..8],
        [
            ERASURE_SERVICE_SCHEDULED_ACTIONS,
            ERASURE_SERVICE_AGENT_SESSIONS,
            ERASURE_SERVICE_AGENT_MAILBOX,
            ERASURE_SERVICE_TEAMS,
            ERASURE_SERVICE_ITEMS,
            ERASURE_SERVICE_ONBOARDING,
            ERASURE_SERVICE_CONTACTS,
            ERASURE_SERVICE_PROFILE,
        ]
    );
    assert_eq!(calls[16], ERASURE_SERVICE_BILLING_CUSTOMER);
    assert_eq!(calls[17], ERASURE_SERVICE_ACCOUNT);
}

#[tokio::test]
async fn teams_failure_blocks_erasure_before_touching_items() {
    let gateway = StepFakeGateway {
        fail_step: Some(ERASURE_SERVICE_TEAMS),
        ..Default::default()
    };
    let account = Uuid::now_v7();
    let (outcomes, outcome) = run_erasure_steps(&gateway, &account, &users()).await;
    assert!(matches!(
        outcome,
        ErasureRunOutcome::Blocked { service, .. } if service == ERASURE_SERVICE_TEAMS
    ));
    assert_eq!(outcomes.len(), 4);
    assert_eq!(outcomes[3].outcome, ERASURE_OUTCOME_BLOCKED);
    // Nothing past the blocked teams step ran.
    assert_eq!(gateway.calls.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn items_failure_fails_the_run_and_stops() {
    let gateway = StepFakeGateway {
        fail_step: Some(ERASURE_SERVICE_ITEMS),
        ..Default::default()
    };
    let account = Uuid::now_v7();
    let (outcomes, outcome) = run_erasure_steps(&gateway, &account, &users()).await;
    assert!(matches!(
        outcome,
        ErasureRunOutcome::Failed { service } if service == ERASURE_SERVICE_ITEMS
    ));
    assert_eq!(outcomes.len(), 5);
    assert_eq!(outcomes[4].outcome, ERASURE_OUTCOME_FAILED);
    assert_eq!(gateway.calls.lock().unwrap().len(), 5);
}

#[test]
fn receipts_cover_required_needs_every_successful_service() {
    let account_id = Uuid::now_v7();
    let receipt = |service: &str, outcome: &str| ErasureReceipt {
        account_id,
        generation: 3,
        service: service.to_owned(),
        outcome: outcome.to_owned(),
        detail: None,
        recorded_at: Utc::now(),
    };

    assert!(!receipts_cover_required(&[]));

    let failed: Vec<ErasureReceipt> = REQUIRED_ERASURE_SERVICES
        .iter()
        .map(|service| {
            receipt(
                service,
                if *service == ERASURE_SERVICE_ITEMS {
                    ERASURE_OUTCOME_FAILED
                } else {
                    ERASURE_OUTCOME_ERASED
                },
            )
        })
        .collect();
    assert!(!receipts_cover_required(&failed));

    let erased: Vec<ErasureReceipt> = REQUIRED_ERASURE_SERVICES
        .iter()
        .map(|service| receipt(service, ERASURE_OUTCOME_ERASED))
        .collect();
    assert!(receipts_cover_required(&erased));

    // Retained counts as successful (e.g. deliberately kept audit rows).
    let mut retained = erased.clone();
    retained[0].outcome = ERASURE_OUTCOME_RETAINED.to_owned();
    assert!(receipts_cover_required(&retained));
}

#[tokio::test]
async fn receipted_run_persists_receipts_for_a_closed_generation() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let pool = PgPool::connect(&database_url)
        .await
        .expect("connect to test PostgreSQL");

    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let closed = close_account(&pool, id, "test_erasure", None)
        .await
        .unwrap();

    let gateway = StepFakeGateway::default();
    let mut conn = pool.acquire().await.unwrap();
    let outcome =
        erase_user_data_with_receipts(&gateway, &mut conn, &id, &users(), closed.access_generation)
            .await
            .expect("receipted run");
    assert_eq!(outcome, ErasureRunOutcome::Complete);

    let receipts = erasure_receipts(&pool, id, closed.access_generation)
        .await
        .unwrap();
    // 10 gateway services + the retained closure_audit receipt.
    assert_eq!(receipts.len(), 11);
    assert!(receipts_cover_required(&receipts));

    for table in [
        "account_lifecycle_audit",
        "account_erasure_receipt",
        "account_closure",
    ] {
        let sql = format!("DELETE FROM {table} WHERE account_id = $1");
        sqlx::query(&sql).bind(id).execute(&pool).await.unwrap();
    }
    sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn profiles_sharing_a_canonical_id_are_deleted_once() {
    let gateway = FakeGateway::default();
    let user = RoxUserIdStr::try_from("macro|E@example.com".to_owned()).unwrap();
    let same_user = RoxUserIdStr::try_from("macro|e@example.com".to_owned()).unwrap();

    delete_user_data(&gateway, &Uuid::now_v7(), &[user, same_user])
        .await
        .unwrap();

    let calls = gateway.calls.lock().unwrap();
    assert_eq!(
        *calls,
        [
            "actions:macro|e@example.com",
            "sessions:macro|e@example.com",
            "mailbox:macro|e@example.com",
            "teams:macro|e@example.com",
            "items:macro|e@example.com",
            "onboarding:macro|e@example.com",
            "contacts:macro|e@example.com",
            "profile:macro|e@example.com",
            "customer:",
            "account:",
        ]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_stop_that_fails_does_not_skip_the_others(db: PgPool) {
    let account = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(account)
        .execute(&db)
        .await
        .unwrap();
    let closed = close_account(&db, account, "self_delete", Some(account))
        .await
        .unwrap();
    let gateway = FakeGateway {
        fail_at: Some(1),
        ..Default::default()
    };
    stop_closed_account_work(&gateway, &closed, &users()).await;

    let expected: Vec<String> = users()
        .iter()
        .flat_map(|user| [format!("actions:{user}"), format!("sessions:{user}")])
        .collect();
    assert_eq!(*gateway.calls.lock().unwrap(), expected);
}
