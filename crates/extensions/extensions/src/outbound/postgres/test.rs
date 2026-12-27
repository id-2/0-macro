//! Store tests on a migrated database, and one lifecycle run end to end on Postgres
//! with stand-in broker and audit adapters (P4 ships the real ones).

use std::sync::{Arc, Mutex};

use rox_db_migrator::ROX_DB_MIGRATIONS;
use serde_json::json;

use super::*;
use crate::domain::models::{
    Actor, ActorKind, Admission, Application, AuditEntry, ChangeKind, ConsentNeed, ErrorCode,
    PlanEffect, ProfileAccess, ProfileKind, ReleaseFacts,
};
use crate::domain::ports::{
    Activation, AuditSink, Catalog, ChangeReview, ChangeVerdict, ConsentRedemption, ConsentState,
    PermissionBroker, ReleaseHost, SystemClock,
};
use crate::domain::service::ExtensionLifecycle;

const ALICE: &str = "macro|alice@example.com";
const BOB: &str = "macro|bob@example.com";

async fn insert_user(pool: &PgPool, id: &str, n: u128) {
    let rox_user_id = Uuid::from_u128(0x0193_a1b2_0000_7000_8000_0000_0000_0000 + n);
    let email = id.trim_start_matches("macro|");
    sqlx::query!(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ($1, $2, $2, $3)
        "#,
        rox_user_id,
        email,
        format!("cus_{n}"),
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
        id,
        email,
        rox_user_id,
    )
    .execute(pool)
    .await
    .unwrap();
}

fn alice() -> UserId {
    UserId::new(ALICE)
}

fn personal(id: Uuid, is_default: bool) -> Profile {
    Profile {
        id: ProfileId(id),
        owner: ProfileOwner::Personal { user_id: alice() },
        name: "default".to_owned(),
        is_default,
        revision: 0,
        created_by: Some(alice()),
    }
}

fn install(profile_id: ProfileId) -> Install {
    Install {
        id: InstallId::new_v7(),
        profile_id,
        package_id: PackageId::parse("rox.team-tasks").unwrap(),
        state: InstallState::Installed,
        enabled: false,
        enabled_parts: None,
        active_version: Version::parse("1.0.0").unwrap(),
        previous_version: None,
        restart_scope: None,
        revision: 0,
        generation: 1,
        authority_epoch: 1,
        created_by: Some(alice()),
        removed_at: None,
    }
}

async fn with_profile(store: &PgLifecycleStore, pool: &PgPool) -> (PgTx, Profile) {
    insert_user(pool, ALICE, 1).await;
    let mut tx = store.begin().await.unwrap();
    let profile = store
        .insert_profile(&mut tx, &personal(Uuid::now_v7(), true))
        .await
        .unwrap();
    (tx, profile)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_profile_conflict_returns_the_existing_one(pool: PgPool) {
    let store = PgLifecycleStore::new(pool.clone());
    let (mut tx, first) = with_profile(&store, &pool).await;
    let second = store
        .insert_profile(&mut tx, &personal(Uuid::now_v7(), true))
        .await
        .unwrap();
    assert_eq!(second.id, first.id);
    assert!(
        store
            .bump_profile_revision(&mut tx, first.id, 0)
            .await
            .unwrap()
    );
    assert!(
        !store
            .bump_profile_revision(&mut tx, first.id, 0)
            .await
            .unwrap()
    );
    store.lock_profile(&mut tx, first.id).await.unwrap();
    store
        .select_profile(&mut tx, &alice(), first.id)
        .await
        .unwrap();
    assert_eq!(
        store.selected_profile(&mut tx, &alice()).await.unwrap(),
        Some(first.id)
    );
    store.commit(tx).await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn install_rows_round_trip_behind_the_revision_fence(pool: PgPool) {
    let store = PgLifecycleStore::new(pool.clone());
    let (mut tx, profile) = with_profile(&store, &pool).await;
    let row = install(profile.id);
    store.insert_install(&mut tx, &row).await.unwrap();
    let package = row.package_id.clone();
    assert_eq!(
        store
            .live_install(&mut tx, profile.id, &package)
            .await
            .unwrap(),
        Some(row.clone())
    );

    let mut enabled = row.clone();
    enabled.enabled = true;
    enabled.enabled_parts = Some([PartId::parse("board").unwrap()].into_iter().collect());
    enabled.revision = 1;
    enabled.generation = 2;
    // The broker's column is never written by the store.
    enabled.authority_epoch = 9;
    assert!(store.update_install(&mut tx, &enabled, 0).await.unwrap());
    assert!(
        !store.update_install(&mut tx, &enabled, 0).await.unwrap(),
        "stale revision"
    );
    let stored = store
        .live_install(&mut tx, profile.id, &package)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.enabled_parts, enabled.enabled_parts);
    assert_eq!(stored.authority_epoch, 1);

    // A tombstone frees the live slot for a reinstall with a new id.
    let mut removed = stored.clone();
    removed.state = InstallState::Removed;
    removed.enabled = false;
    removed.removed_at = Some(Utc::now());
    removed.revision = 2;
    assert!(store.update_install(&mut tx, &removed, 1).await.unwrap());
    assert_eq!(
        store
            .live_install(&mut tx, profile.id, &package)
            .await
            .unwrap(),
        None
    );
    store
        .insert_install(&mut tx, &install(profile.id))
        .await
        .unwrap();
    assert_eq!(
        store
            .live_installs(&mut tx, profile.id)
            .await
            .unwrap()
            .len(),
        1
    );
    store.commit(tx).await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn two_live_installs_of_one_package_are_refused(pool: PgPool) {
    let store = PgLifecycleStore::new(pool.clone());
    let (mut tx, profile) = with_profile(&store, &pool).await;
    store
        .insert_install(&mut tx, &install(profile.id))
        .await
        .unwrap();
    assert!(
        store
            .insert_install(&mut tx, &install(profile.id))
            .await
            .is_err()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn data_and_data_snapshots_round_trip(pool: PgPool) {
    let store = PgLifecycleStore::new(pool.clone());
    let (mut tx, profile) = with_profile(&store, &pool).await;
    let row = install(profile.id);
    store.insert_install(&mut tx, &row).await.unwrap();
    let rows = vec![
        DataRow {
            audience: DataAudience::Shared,
            key: "board:layout".to_owned(),
            value: json!({ "lanes": 2 }),
            revision: 3,
        },
        DataRow {
            audience: DataAudience::User { user_id: alice() },
            key: "draft".to_owned(),
            value: json!("x"),
            revision: 1,
        },
    ];
    store
        .replace_data(&mut tx, profile.id, &row.package_id, &rows)
        .await
        .unwrap();
    assert_eq!(
        store
            .data_rows(&mut tx, profile.id, &row.package_id)
            .await
            .unwrap(),
        rows
    );

    store
        .replace_data_snapshot(&mut tx, row.id, &rows)
        .await
        .unwrap();
    store
        .replace_data(&mut tx, profile.id, &row.package_id, &[])
        .await
        .unwrap();
    assert!(
        store
            .data_rows(&mut tx, profile.id, &row.package_id)
            .await
            .unwrap()
            .is_empty()
    );
    let saved = store.data_snapshot(&mut tx, row.id).await.unwrap();
    store
        .replace_data(&mut tx, profile.id, &row.package_id, &saved)
        .await
        .unwrap();
    assert_eq!(
        store
            .data_rows(&mut tx, profile.id, &row.package_id)
            .await
            .unwrap(),
        rows
    );
    store.delete_data_snapshot(&mut tx, row.id).await.unwrap();
    assert!(
        store
            .data_snapshot(&mut tx, row.id)
            .await
            .unwrap()
            .is_empty()
    );

    // A user row of an unknown account is dropped on restore, not an error.
    let ghost = vec![DataRow {
        audience: DataAudience::User {
            user_id: UserId::new(BOB),
        },
        key: "draft".to_owned(),
        value: json!(1),
        revision: 0,
    }];
    store
        .replace_data(&mut tx, profile.id, &row.package_id, &ghost)
        .await
        .unwrap();
    assert!(
        store
            .data_rows(&mut tx, profile.id, &row.package_id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn snapshots_and_operations_round_trip(pool: PgPool) {
    let store = PgLifecycleStore::new(pool.clone());
    let (mut tx, profile) = with_profile(&store, &pool).await;
    let row = install(profile.id);
    store.insert_install(&mut tx, &row).await.unwrap();
    let snapshot = InstallSnapshot {
        id: Uuid::now_v7(),
        install_id: row.id,
        operation_id: OperationId::new_v7(),
        version: row.active_version.clone(),
        enabled: true,
        enabled_parts: None,
        settings: Some(Settings {
            value: json!({ "columns": 3 }),
            schema_version: 1,
            revision: 4,
        }),
        data_version: 1,
        grants: GrantSnapshot(json!(["tasks.read"])),
        data_copied: true,
        created_at: Utc::now(),
    };
    store.insert_snapshot(&mut tx, &snapshot).await.unwrap();
    let latest = store
        .latest_snapshot(&mut tx, row.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(latest.grants, snapshot.grants);
    assert_eq!(latest.settings, snapshot.settings);

    let now = Utc::now();
    let plan = Plan::new(
        OperationId::new_v7(),
        profile.id,
        0,
        1,
        vec![crate::domain::models::Change {
            kind: ChangeKind::Install,
            package_id: row.package_id.clone(),
            version: None,
            parts: None,
            capabilities: None,
            settings: None,
            ttl: None,
            bot: None,
        }],
        PlanEffect {
            profile_kind: ProfileKind::Personal,
            steps: Vec::new(),
            permission_diff: Vec::new(),
            blocked_by: Vec::new(),
            bot: None,
        },
        ConsentNeed::NotRequired,
        now,
    );
    let mut operation = Operation {
        id: plan.plan_id,
        profile_id: profile.id,
        user_id: alice(),
        correlation_id: Uuid::now_v7(),
        phase: OperationPhase::Planned,
        plan: plan.clone(),
        outcome: None,
        claimed_at: None,
        created_at: now,
        settled_at: None,
    };
    store.insert_operation(&mut tx, &operation).await.unwrap();
    let stored = store
        .operation(&mut tx, plan.plan_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored.plan.recompute_digest(),
        plan.digest,
        "the digest survives JSONB"
    );

    operation.phase = OperationPhase::Confirmed;
    operation.claimed_at = Some(now - chrono::Duration::minutes(10));
    store.update_operation(&mut tx, &operation).await.unwrap();
    let stale = store
        .stale_confirmed(&mut tx, now - chrono::Duration::minutes(5), 10)
        .await
        .unwrap();
    assert_eq!(stale.len(), 1);
    operation.phase = OperationPhase::Restored;
    operation.outcome = Some(ApplyOutcome::refused(
        operation.id,
        ErrorCode::HostUnavailable,
    ));
    operation.settled_at = Some(now);
    store.update_operation(&mut tx, &operation).await.unwrap();
    assert_eq!(
        store
            .operation(&mut tx, plan.plan_id)
            .await
            .unwrap()
            .unwrap()
            .outcome,
        operation.outcome
    );
}

// ---------------------------------------------------------------- end to end

/// Stand-in for P4's broker: personal access only, no policy, no grants.
struct NoGrants;

impl PermissionBroker<PgTx> for NoGrants {
    async fn profile_access(
        &self,
        _: &mut PgTx,
        actor: &Actor,
        owner: &ProfileOwner,
    ) -> Result<ProfileAccess, PortError> {
        Ok(match owner {
            ProfileOwner::Personal { user_id } if *user_id == actor.user_id => {
                ProfileAccess::Manage
            }
            _ => ProfileAccess::None,
        })
    }

    async fn review_change(
        &self,
        _: &mut PgTx,
        _: ChangeReview<'_>,
    ) -> Result<ChangeVerdict, PortError> {
        Ok(ChangeVerdict {
            denied: None,
            consent_required: false,
            permission_diff: json!({}),
        })
    }

    async fn redeem_consent(
        &self,
        _: &mut PgTx,
        _: ConsentRedemption<'_>,
    ) -> Result<ConsentState, PortError> {
        Ok(ConsentState::Missing { review_id: None })
    }

    async fn grant_snapshot(&self, _: &mut PgTx, _: InstallId) -> Result<GrantSnapshot, PortError> {
        Ok(GrantSnapshot(json!([])))
    }

    async fn restore_grants(
        &self,
        _: &mut PgTx,
        _: InstallId,
        _: &GrantSnapshot,
        _: OperationId,
    ) -> Result<(), PortError> {
        Ok(())
    }

    async fn revoke_install(
        &self,
        _: &mut PgTx,
        _: InstallId,
        _: OperationId,
    ) -> Result<(), PortError> {
        Ok(())
    }
}

/// Stand-in for P4's audit sink: counts rows written in committed transactions only
/// is not observable here, so it counts calls.
#[derive(Clone, Default)]
struct CountingAudit(Arc<Mutex<usize>>);

impl AuditSink<PgTx> for CountingAudit {
    async fn record(&self, _: &mut PgTx, _: &AuditEntry) -> Result<(), PortError> {
        *self.0.lock().unwrap() += 1;
        Ok(())
    }
}

#[derive(Clone, Default)]
struct TwoReleases(Arc<Mutex<Option<Version>>>);

fn facts(raw: &str, data_version: u32) -> ReleaseFacts {
    ReleaseFacts {
        package_id: PackageId::parse("rox.team-tasks").unwrap(),
        version: Version::parse(raw).unwrap(),
        admission: Admission::Allowed,
        data_version,
        settings_schema_version: data_version,
        default_settings: json!({ "columns": 3 }),
        parts: BTreeSet::new(),
        restart: None,
        requested_permissions: Vec::new(),
        published_at: None,
        content_hash: String::new(),
        revocation_reason: None,
    }
}

impl Catalog for TwoReleases {
    async fn sequence(&self) -> Result<u64, PortError> {
        Ok(1)
    }

    async fn current(&self, _: &PackageId) -> Result<Option<ReleaseFacts>, PortError> {
        let current = self
            .0
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| Version::parse("1.0.0").unwrap());
        Ok(Some(facts(
            current.as_str(),
            if current.as_str() == "1.0.0" { 1 } else { 2 },
        )))
    }

    async fn release(
        &self,
        _: &PackageId,
        version: &Version,
    ) -> Result<Option<ReleaseFacts>, PortError> {
        Ok(Some(facts(
            version.as_str(),
            if version.as_str() == "1.0.0" { 1 } else { 2 },
        )))
    }

    async fn bot_template(
        &self,
        _: &PackageId,
        _: &Version,
    ) -> Result<Option<extension_manifest::BotTemplate>, PortError> {
        Ok(None)
    }
}

struct Host;

impl ReleaseHost for Host {
    async fn activate(&self, _: &Activation) -> Result<(), ErrorCode> {
        Ok(())
    }

    async fn deactivate(&self, _: InstallId, _: u64) {}

    fn validate_settings(&self, _: &ReleaseFacts, _: &serde_json::Value) -> Result<(), ErrorCode> {
        Ok(())
    }

    fn migrate_settings(
        &self,
        _: &ReleaseFacts,
        _: &ReleaseFacts,
        settings: &Settings,
    ) -> Result<serde_json::Value, ErrorCode> {
        Ok(settings.value.clone())
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn lifecycle_runs_on_postgres(pool: PgPool) {
    insert_user(&pool, ALICE, 1).await;
    let catalog = TwoReleases::default();
    let audit = CountingAudit::default();
    let service = ExtensionLifecycle::new(
        PgLifecycleStore::new(pool.clone()),
        catalog.clone(),
        NoGrants,
        audit.clone(),
        Host,
        SystemClock,
    );
    let actor = Actor {
        user_id: alice(),
        kind: ActorKind::Person,
        correlation_id: Uuid::now_v7(),
    };
    let run = |kind: ChangeKind| {
        let service = &service;
        let actor = &actor;
        async move {
            let plan = service
                .plan(
                    actor,
                    None,
                    vec![crate::domain::models::Change {
                        kind,
                        package_id: PackageId::parse("rox.team-tasks").unwrap(),
                        version: None,
                        parts: None,
                        capabilities: None,
                        settings: None,
                        ttl: None,
                        bot: None,
                    }],
                )
                .await
                .unwrap();
            service
                .apply(actor, plan.plan_id, &plan.digest)
                .await
                .unwrap()
        }
    };

    assert_eq!(
        run(ChangeKind::Install).await.application,
        Application::Applied
    );
    assert_eq!(
        run(ChangeKind::Enable).await.application,
        Application::Applied
    );
    let profile = service.list(&actor, None).await.unwrap();
    let id = profile.installs[0].install.id;
    sqlx::query!(
        r#"INSERT INTO extension_shared_data (profile_id, package_id, key, value) VALUES ($1, 'rox.team-tasks', 'k', '"v1"')"#,
        profile.profile.id.0,
    )
    .execute(&pool)
    .await
    .unwrap();

    *catalog.0.lock().unwrap() = Some(Version::parse("2.0.0").unwrap());
    assert_eq!(
        run(ChangeKind::Update).await.application,
        Application::Applied
    );
    sqlx::query!(r#"UPDATE extension_shared_data SET value = '"v2"' WHERE key = 'k'"#)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        run(ChangeKind::Rollback).await.application,
        Application::Applied
    );
    let value = sqlx::query_scalar!(r#"SELECT value FROM extension_shared_data WHERE key = 'k'"#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(value, json!("v1"), "rollback restored the data snapshot");

    assert_eq!(
        run(ChangeKind::Disable).await.application,
        Application::Applied
    );
    let after = service.list(&actor, None).await.unwrap();
    let install = &after.installs[0].install;
    assert_eq!(install.id, id);
    assert!(!install.enabled);
    assert_eq!(install.active_version.as_str(), "1.0.0");
    assert_eq!(after.profile.revision, 5);
    assert!(*audit.0.lock().unwrap() >= 5);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_temporary_enable_row_is_armed_claimed_and_read_as_off_once_due(pool: PgPool) {
    use crate::domain::authority::ports::EffectiveInstalls;
    use crate::domain::ports::TemporaryEnable;

    let store = PgLifecycleStore::new(pool.clone());
    let (mut tx, profile) = with_profile(&store, &pool).await;
    let mut row_install = install(profile.id);
    row_install.enabled = true;
    store.insert_install(&mut tx, &row_install).await.unwrap();
    let now = Utc::now();
    let row = TemporaryEnable {
        id: Uuid::now_v7(),
        install_id: row_install.id,
        profile_id: profile.id,
        package_id: row_install.package_id.clone(),
        expires_at: now + chrono::Duration::seconds(60),
        revert_enabled: false,
        revert_parts: Some([PartId::parse("board").unwrap()].into_iter().collect()),
        armed_generation: row_install.generation,
        operation_id: OperationId::new_v7(),
        armed_by: alice(),
        actor_kind: ActorKind::Program,
        consent_required: false,
        created_at: now,
        closed_at: None,
    };
    store.arm_temporary(&mut tx, &row).await.unwrap();
    assert_eq!(
        store.open_temporary(&mut tx, row_install.id).await.unwrap(),
        Some(row.clone())
    );
    assert!(
        store
            .due_temporary(&mut tx, now, 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store.claim_temporary(&mut tx, row.id, now).await.unwrap(),
        None
    );
    let later = row.expires_at;
    assert_eq!(
        store.due_temporary(&mut tx, later, 10).await.unwrap(),
        std::slice::from_ref(&row)
    );
    assert_eq!(
        store.claim_temporary(&mut tx, row.id, later).await.unwrap(),
        Some(row.clone())
    );

    // Re-arming closes the open row: one open row per install.
    let again = TemporaryEnable {
        id: Uuid::now_v7(),
        created_at: now + chrono::Duration::seconds(1),
        ..row.clone()
    };
    store.arm_temporary(&mut tx, &again).await.unwrap();
    assert_eq!(
        store
            .open_temporary(&mut tx, row_install.id)
            .await
            .unwrap()
            .map(|r| r.id),
        Some(again.id)
    );
    store.commit(tx).await.unwrap();

    // The authority reads the end of the governing row.
    let view = store
        .install(crate::domain::authority::ids::InstallId(row_install.id.0))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        view.expires_at.map(|at| at.timestamp_micros()),
        Some(again.expires_at.timestamp_micros())
    );
    assert!(view.runs_at(now));
    assert!(!view.runs_at(again.expires_at));

    let mut tx = store.begin().await.unwrap();
    store.close_temporary(&mut tx, again.id, now).await.unwrap();
    assert_eq!(
        store.open_temporary(&mut tx, row_install.id).await.unwrap(),
        None
    );
    store.commit(tx).await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn safe_mode_record_survives_a_new_store_and_gates_the_authority_reads(pool: PgPool) {
    use crate::domain::authority::ports::EffectiveInstalls;
    use crate::domain::safe_mode::{SafeModeReason, SafeModeRecord, SafeModeStore};

    let store = PgLifecycleStore::new(pool.clone());
    let alice_id = rox_user_id::user_id::RoxUserIdStr::try_from(ALICE.to_owned()).unwrap();
    assert!(!store.in_safe_mode(&alice_id).await.unwrap());
    let record = SafeModeRecord {
        user_id: alice(),
        reason: SafeModeReason::CrashLoop,
        device_id: Some("device-1".to_owned()),
        suspects: vec!["rox.team-tasks".to_owned()],
        entered_by: ActorKind::Person,
        entered_at: chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
    };
    store.put(&record).await.unwrap();

    // A restart builds a new store on the same database.
    let restarted = PgLifecycleStore::new(pool.clone());
    assert_eq!(restarted.active(&alice()).await.unwrap(), Some(record));
    assert!(restarted.in_safe_mode(&alice_id).await.unwrap());
    let package = crate::domain::authority::ids::PackageId::parse("rox.team-tasks").unwrap();
    assert!(
        restarted
            .effective_install(&alice_id, &package)
            .await
            .unwrap()
            .is_none()
    );

    assert!(restarted.clear(&alice()).await.unwrap());
    assert!(!restarted.clear(&alice()).await.unwrap());
    assert!(!restarted.in_safe_mode(&alice_id).await.unwrap());
}
