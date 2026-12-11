//! Postgres twin of the fake rules the domain tests rely on. These tests touch only tables of this module, so
//! they do not depend on the lifecycle module's rows.

use super::PgAuthority;
use crate::domain::authority::capability::Capability;
use crate::domain::authority::ids::{InstallId, LeaseId, OperationId, PackageId, ProfileId};
use crate::domain::authority::lease::{LeaseLimits, LeaseOrigin, LeaseRow, LeaseState, StopReason};
use crate::domain::authority::model::{AuditAction, AuditEntry, AuthorityError};
use crate::domain::authority::ports::{AuthorityAudit, LeaseStore};
use chrono::{TimeDelta, TimeZone, Utc};
use harness_id::HarnessId;
use macro_db_migrator::MACRO_DB_MIGRATIONS;
use macro_user_id::user_id::MacroUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

fn lease(operation: u128, session: u128) -> LeaseRow {
    let start = Utc
        .with_ymd_and_hms(2027, 1, 1, 0, 0, 0)
        .single()
        .expect("valid time");
    LeaseRow {
        id: LeaseId::generate(),
        operation: OperationId(Uuid::from_u128(operation)),
        install: InstallId(Uuid::from_u128(0x11)),
        package: PackageId::parse("acme.share").expect("package id"),
        package_version: "1.0.0".to_owned(),
        profile: ProfileId(Uuid::from_u128(0x21)),
        user: MacroUserIdStr::try_from_email("ann@example.com").expect("valid email"),
        team: None,
        origin: LeaseOrigin {
            session: Some(Uuid::from_u128(session)),
            task: None,
        },
        machine: HarnessId::new_from_uuid(Uuid::from_u128(0x41)),
        resource_kind: "network_publish".to_owned(),
        resource_key: "serve:https:8443".to_owned(),
        capability: Capability::NetworkPublish,
        exclusive: true,
        instance_hash: [1; 32],
        authority_epoch: 1,
        state: LeaseState::Intent,
        stop_reason: None,
        cleanup: serde_json::json!({ "method": "serve_off", "port": 8443 }),
        expires_at: start + TimeDelta::minutes(10),
        created_at: start,
    }
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn two_threads_cannot_hold_one_resource_key(pool: PgPool) {
    let store = PgAuthority::new(pool.clone());
    let first = lease(0x301, 0x51);
    let second = lease(0x302, 0x52);

    let created = store
        .create_intent(first.clone(), LeaseLimits::DEFAULT)
        .await
        .unwrap();
    let repeat = store
        .create_intent(lease(0x301, 0x51), LeaseLimits::DEFAULT)
        .await
        .unwrap();
    let busy = store.create_intent(second, LeaseLimits::DEFAULT).await;

    assert_eq!(created.id, first.id);
    assert_eq!(repeat.id, first.id);
    assert_eq!(
        busy,
        Err(AuthorityError::ResourceBusy { owner_is_you: true })
    );
    let rows = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM extension_leases"#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn a_late_update_for_l1_matches_no_row_of_l2_on_the_same_key(pool: PgPool) {
    let store = PgAuthority::new(pool);
    let first = lease(0x201, 0x51);
    let second = lease(0x202, 0x51);
    let at = first.created_at;
    store
        .create_intent(first.clone(), LeaseLimits::DEFAULT)
        .await
        .unwrap();
    store
        .advance(
            first.id,
            LeaseState::Intent,
            LeaseState::Released,
            Some(StopReason::Requested),
            at,
        )
        .await
        .unwrap();
    store
        .create_intent(second.clone(), LeaseLimits::DEFAULT)
        .await
        .unwrap();
    for (from, to) in [
        (LeaseState::Intent, LeaseState::Applying),
        (LeaseState::Applying, LeaseState::Unverified),
        (LeaseState::Unverified, LeaseState::Active),
    ] {
        assert!(store.advance(second.id, from, to, None, at).await.unwrap());
    }

    let late = store
        .advance(
            first.id,
            LeaseState::Stopping,
            LeaseState::Released,
            None,
            at,
        )
        .await
        .unwrap();

    assert!(!late);
    assert_eq!(
        store.get(second.id).await.unwrap().unwrap().state,
        LeaseState::Active
    );
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn the_live_lease_limit_holds_per_install(pool: PgPool) {
    let store = PgAuthority::new(pool);
    let mut first = lease(0x401, 0x51);
    first.resource_key = "serve:https:9001".to_owned();
    let mut second = lease(0x402, 0x51);
    second.resource_key = "serve:https:9002".to_owned();
    let limits = LeaseLimits {
        live_per_install: 1,
    };

    store.create_intent(first, limits).await.unwrap();
    let refused = store.create_intent(second, limits).await;

    assert_eq!(refused, Err(AuthorityError::QuotaExceeded));
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn terminal_rows_are_purged_only_after_retention(pool: PgPool) {
    let store = PgAuthority::new(pool);
    let row = lease(0x501, 0x51);
    let at = row.created_at;
    store
        .create_intent(row.clone(), LeaseLimits::DEFAULT)
        .await
        .unwrap();
    store
        .advance(row.id, LeaseState::Intent, LeaseState::Failed, None, at)
        .await
        .unwrap();

    let early = store.purge_terminal(at).await.unwrap();
    let late = store
        .purge_terminal(at + TimeDelta::seconds(1))
        .await
        .unwrap();

    assert_eq!(early, 0);
    assert_eq!(late, 1);
    assert_eq!(store.get(row.id).await.unwrap(), None);
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn one_allow_row_per_install_and_capability_per_hour(pool: PgPool) {
    let store = PgAuthority::new(pool.clone());
    let hour = Utc
        .with_ymd_and_hms(2027, 1, 1, 0, 0, 0)
        .single()
        .expect("valid time");
    let mut entry = AuditEntry::new(hour + TimeDelta::minutes(5), AuditAction::Call);
    entry.install = Some(InstallId(Uuid::from_u128(0x11)));
    entry.capability = Some(Capability::TasksWrite);
    entry.decision = Some("allow");

    let first = store.record_first_allow(entry.clone(), hour).await.unwrap();
    let second = store.record_first_allow(entry.clone(), hour).await.unwrap();
    let next_hour = store
        .record_first_allow(entry, hour + TimeDelta::hours(1))
        .await
        .unwrap();

    assert!(first);
    assert!(!second);
    assert!(next_hour);
    let rows = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM extension_audit WHERE action = 'call' AND decision = 'allow'"#
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rows, 2);
}
