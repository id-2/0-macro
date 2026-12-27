//! Postgres twin of the fake rules the domain tests rely on. The lease and audit tests touch only tables of this
//! module; the broker test runs the composed lifecycle, because the broker reviews changes inside its plans.

use super::PgAuthority;
use crate::domain::authority::capability::Capability;
use crate::domain::authority::ids::{InstallId, LeaseId, OperationId, PackageId, ProfileId};
use crate::domain::authority::lease::{LeaseLimits, LeaseOrigin, LeaseRow, LeaseState, StopReason};
use crate::domain::authority::model::{AuditAction, AuditEntry, AuthorityError};
use crate::domain::authority::ports::{AuthorityAudit, LeaseStore};
use chrono::{TimeDelta, TimeZone, Utc};
use harness_id::HarnessId;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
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
        user: RoxUserIdStr::try_from_email("ann@example.com").expect("valid email"),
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

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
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

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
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

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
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

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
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

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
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

const BROKER_USER: &str = "macro|alice@example.com";
const BROKER_PACKAGE: &str = "rox.team-tasks";

fn broker_actor(kind: crate::domain::models::ActorKind) -> crate::domain::models::Actor {
    crate::domain::models::Actor {
        user_id: crate::domain::models::UserId::new(BROKER_USER),
        kind,
        correlation_id: Uuid::now_v7(),
    }
}

fn broker_change(kind: crate::domain::models::ChangeKind) -> crate::domain::models::Change {
    crate::domain::models::Change {
        kind,
        package_id: PackageId::parse(BROKER_PACKAGE).expect("package id"),
        version: None,
        parts: None,
        capabilities: None,
        settings: None,
        ttl: None,
        bot: None,
    }
}

async fn live_grants(pool: &PgPool, install: InstallId) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM extension_grants WHERE install_id = $1 AND revoked_at IS NULL",
    )
    .bind(install.0)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// A platform whose one release requests `tasks.read` on task `t1`, with its user row in place.
async fn broker_platform(pool: &PgPool) -> crate::compose::Platform {
    use crate::compose::{BuiltinCatalog, BundledRelease, NoCallerRights, Platform};
    use crate::domain::authority::capability::{ObjectKind, Scope};
    use crate::domain::models::{Admission, ReleaseFacts, RequestedPermission, Version};

    let rox_user_id = Uuid::from_u128(0x0193_c000_0000_7000_8000_0000_0000_0b01);
    let email = BROKER_USER.trim_start_matches("macro|");
    sqlx::query(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $3)",
    )
    .bind(rox_user_id)
    .bind(email)
    .bind("cus_broker_1")
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#)
        .bind(BROKER_USER)
        .bind(email)
        .bind(rox_user_id)
        .execute(pool)
        .await
        .unwrap();

    let scope = serde_json::to_value(Scope::Entities {
        object: ObjectKind::Task,
        ids: std::collections::BTreeSet::from(["t1".to_owned()]),
    })
    .unwrap();
    let release = ReleaseFacts {
        package_id: PackageId::parse(BROKER_PACKAGE).expect("package id"),
        version: Version::parse("1.0.0").expect("version"),
        admission: Admission::Allowed,
        data_version: 1,
        settings_schema_version: 1,
        default_settings: serde_json::json!({}),
        parts: std::collections::BTreeSet::new(),
        restart: None,
        requested_permissions: vec![RequestedPermission {
            capability: "tasks.read".to_owned(),
            scope,
        }],
        published_at: Some(Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap()),
        content_hash: "sha256:tasks-1.0.0".to_owned(),
        revocation_reason: None,
    };
    let catalog = BuiltinCatalog::new(
        1,
        vec![BundledRelease {
            facts: release,
            current: true,
        }],
    );
    Platform::postgres(pool.clone(), catalog, std::sync::Arc::new(NoCallerRights))
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn enable_after_revocation_needs_consent(pool: PgPool) {
    use crate::domain::authority::model::{
        Actor as AuthorityActor, ActorKind as AuthorityActorKind,
    };
    use crate::domain::models::{ActorKind, Application, ChangeKind, ConsentNeed, ErrorCode};

    let platform = broker_platform(&pool).await;
    let person = broker_actor(ActorKind::Person);
    let program = broker_actor(ActorKind::Program);
    let in_session = AuthorityActor {
        user: RoxUserIdStr::try_from(BROKER_USER.to_owned()).expect("user id"),
        kind: AuthorityActorKind::PersonInSession,
        session: None,
        operation: None,
    };
    let lifecycle = platform.lifecycle();

    // Install asks for the release's grant; the person consents and the grant is written.
    let install = lifecycle
        .plan(&person, None, vec![broker_change(ChangeKind::Install)])
        .await
        .unwrap();
    assert_eq!(install.consent, ConsentNeed::Required);
    platform
        .consent()
        .consent(&in_session, install.plan_id, install.digest.clone())
        .await
        .unwrap();
    let installed = lifecycle
        .apply(&person, install.plan_id, &install.digest)
        .await
        .unwrap();
    assert_eq!(installed.application, Application::Applied);
    let install_id = installed.installs[0];
    let profile = Some(install.profile_id);

    // Enable with the grant live widens nothing.
    let enable = lifecycle
        .plan(&program, profile, vec![broker_change(ChangeKind::Enable)])
        .await
        .unwrap();
    assert_eq!(enable.consent, ConsentNeed::NotRequired);
    let enabled = lifecycle
        .apply(&program, enable.plan_id, &enable.digest)
        .await
        .unwrap();
    assert_eq!(enabled.application, Application::Applied);
    let disable = lifecycle
        .plan(&person, profile, vec![broker_change(ChangeKind::Disable)])
        .await
        .unwrap();
    let disabled = lifecycle
        .apply(&person, disable.plan_id, &disable.digest)
        .await
        .unwrap();
    assert_eq!(disabled.application, Application::Applied);

    // After the revocation, Enable asks for the grant again.
    platform
        .consent()
        .revoke(
            &in_session,
            OperationId::new_v7(),
            install_id,
            &[Capability::TasksRead],
        )
        .await
        .unwrap();
    let enable = lifecycle
        .plan(&program, profile, vec![broker_change(ChangeKind::Enable)])
        .await
        .unwrap();
    assert_eq!(enable.consent, ConsentNeed::Required);
    let refused = lifecycle
        .apply(&program, enable.plan_id, &enable.digest)
        .await
        .unwrap();
    assert_eq!(refused.application, Application::ConfirmationRequired);
    assert_eq!(refused.code, Some(ErrorCode::ConsentMissing));
    assert_eq!(
        live_grants(&pool, install_id).await,
        0,
        "a refused enable writes no grant"
    );

    // The person's consent lets the same plan apply and writes the grant again.
    platform
        .consent()
        .consent(&in_session, enable.plan_id, enable.digest.clone())
        .await
        .unwrap();
    let applied = lifecycle
        .apply(&person, enable.plan_id, &enable.digest)
        .await
        .unwrap();
    assert_eq!(applied.application, Application::Applied);
    assert_eq!(live_grants(&pool, install_id).await, 1);
}
