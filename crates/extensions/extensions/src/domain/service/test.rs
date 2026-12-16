//! Lifecycle service tests against the port fakes: success, refusal and cleanup
//! for every operation.

use chrono::Duration;

use super::Clock as _;

use super::fakes::{
    Harness, REVIEW, change, package, part, person, program, release, release_with_restart, version,
};
use crate::domain::models::{
    Actor, ActorKind, Admission, Application, ApplyOutcome, AuditAction, AuditDecision, ChangeKind,
    ConsentNeed, DataAudience, DataRow, ErrorCode, Install, LifecycleError, OperationPhase, Plan,
    ProfileAccess, ProfileId, ProfileOwner, RestartScope, TeamId, UserId,
};

const TASKS: &str = "rox.team-tasks";
const ANSWERS: &str = "rox.interactive-answers";
const ALICE: &str = "macro|alice@example.com";
const BOB: &str = "macro|bob@example.com";
const TEAM: TeamId = TeamId(uuid::Uuid::from_u128(
    0x0193_a1b2_0000_7000_8000_0000_0000_00aa,
));

fn refused(result: Result<impl std::fmt::Debug, LifecycleError>) -> ErrorCode {
    match result {
        Err(LifecycleError::Refused(code)) => code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

impl Harness {
    async fn plan_one(&self, actor: &Actor, kind: ChangeKind, package_id: &str) -> Plan {
        self.service
            .plan(actor, None, vec![change(kind, package_id)])
            .await
            .unwrap()
    }

    async fn apply_plan(&self, actor: &Actor, plan: &Plan) -> ApplyOutcome {
        self.service
            .apply(actor, plan.plan_id, &plan.digest)
            .await
            .unwrap()
    }

    async fn run(&self, actor: &Actor, kind: ChangeKind, package_id: &str) -> ApplyOutcome {
        let plan = self.plan_one(actor, kind, package_id).await;
        self.apply_plan(actor, &plan).await
    }

    /// Plan, consent, apply: the path of a person who confirmed in the app.
    async fn run_with_consent(
        &self,
        actor: &Actor,
        kind: ChangeKind,
        package_id: &str,
    ) -> ApplyOutcome {
        let plan = self.plan_one(actor, kind, package_id).await;
        self.consent(plan.plan_id, &plan.digest);
        self.apply_plan(actor, &plan).await
    }

    fn install_of(&self, package_id: &str) -> Install {
        self.store
            .snapshot()
            .installs
            .values()
            .find(|install| {
                install.package_id == package(package_id) && install.removed_at.is_none()
            })
            .cloned()
            .expect("live install")
    }

    /// Revoke every live grant of an install, as `RevokeExtensionPermissions` does outside the lifecycle.
    fn revoke_grants(&self, package_id: &str) {
        let install = self.install_of(package_id);
        let mut state = self.store.state.lock().unwrap();
        for grant in state.grants.entry(install.id).or_default() {
            grant.revoked = true;
        }
    }

    async fn profile_id(&self, actor: &Actor) -> ProfileId {
        self.service.ensure_default_profile(actor).await.unwrap().id
    }
}

fn shared(key: &str, value: serde_json::Value) -> DataRow {
    DataRow {
        audience: DataAudience::Shared,
        key: key.to_owned(),
        value,
        revision: 0,
    }
}

fn applied(outcome: &ApplyOutcome) {
    assert_eq!(outcome.application, Application::Applied, "{outcome:?}");
    assert!(outcome.changed);
    assert_eq!(outcome.code, None);
}

// ---------------------------------------------------------------- profiles

#[tokio::test]
async fn default_profile_is_created_once() {
    let h = Harness::new();
    let alice = person(ALICE);
    let first = h.service.ensure_default_profile(&alice).await.unwrap();
    let second = h.service.ensure_default_profile(&alice).await.unwrap();
    assert_eq!(first.id, second.id);
    assert!(first.is_default);
    assert_eq!(h.store.snapshot().profiles.len(), 1);
    assert_eq!(
        h.store
            .snapshot()
            .audit
            .iter()
            .filter(|entry| entry.action == AuditAction::ProfileCreate)
            .count(),
        1
    );
}

#[tokio::test]
async fn team_profile_needs_an_admin() {
    let h = Harness::new();
    let alice = person(ALICE);
    let bob = person(BOB);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    {
        let mut config = h.broker.config.lock().unwrap();
        config
            .team_access
            .insert((TEAM, UserId::new(ALICE)), ProfileAccess::Manage);
        config
            .team_access
            .insert((TEAM, UserId::new(BOB)), ProfileAccess::Read);
    }
    let owner = ProfileOwner::Team { team_id: TEAM };

    // A member cannot create a team profile.
    assert_eq!(
        refused(h.service.create_profile(&bob, owner.clone(), "Team").await),
        ErrorCode::Forbidden
    );
    let team = h
        .service
        .create_profile(&alice, owner, "Team")
        .await
        .unwrap();

    // The admin installs; the member reads but cannot plan; an outsider sees nothing.
    let plan = h
        .service
        .plan(
            &alice,
            Some(team.id),
            vec![change(ChangeKind::Install, TASKS)],
        )
        .await
        .unwrap();
    applied(&h.apply_plan(&alice, &plan).await);
    assert_eq!(
        h.service
            .list(&bob, Some(team.id))
            .await
            .unwrap()
            .installs
            .len(),
        1
    );
    assert_eq!(
        refused(
            h.service
                .plan(&bob, Some(team.id), vec![change(ChangeKind::Enable, TASKS)])
                .await
        ),
        ErrorCode::Forbidden
    );
    assert_eq!(
        refused(
            h.service
                .list(&person("macro|eve@example.com"), Some(team.id))
                .await
        ),
        ErrorCode::NotFound
    );
}

#[tokio::test]
async fn foreign_personal_profile_is_not_found() {
    let h = Harness::new();
    let alice = person(ALICE);
    let bob = person(BOB);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    let alice_profile = h.profile_id(&alice).await;
    assert_eq!(
        refused(
            h.service
                .plan(
                    &bob,
                    Some(alice_profile),
                    vec![change(ChangeKind::Install, TASKS)]
                )
                .await
        ),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(h.service.select_profile(&bob, alice_profile).await),
        ErrorCode::NotFound
    );

    // Bob cannot apply or read Alice's plan either.
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    assert_eq!(
        refused(h.service.apply(&bob, plan.plan_id, &plan.digest).await),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(h.service.get_operation(&bob, plan.plan_id).await),
        ErrorCode::NotFound
    );
}

// ---------------------------------------------------------------- install

#[tokio::test]
async fn install_pins_current_release_disabled_without_grants() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));

    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    let before_apply = h.store.snapshot();
    assert!(
        before_apply.installs.is_empty(),
        "plan writes no profile row"
    );
    assert_eq!(
        before_apply.operations[&plan.plan_id].phase,
        OperationPhase::Planned
    );

    let outcome = h.apply_plan(&alice, &plan).await;
    applied(&outcome);
    let install = h.install_of(TASKS);
    assert_eq!(install.active_version, version("1.0.0"));
    assert!(!install.enabled);
    assert_eq!(install.generation, 1);
    assert_eq!(install.authority_epoch, 1);
    let state = h.store.snapshot();
    assert!(
        state.active_grants(install.id).is_empty(),
        "install creates no grant"
    );
    assert_eq!(
        state.settings[&install.id].value,
        serde_json::json!({ "columns": 3 })
    );
    assert_eq!(
        state.operations[&plan.plan_id].phase,
        OperationPhase::Committed
    );
    assert_eq!(state.profiles.values().next().unwrap().revision, 1);
    assert!(
        h.host.calls().is_empty(),
        "a disabled install loads no code"
    );
    assert!(
        state
            .audit
            .iter()
            .any(|entry| entry.action == AuditAction::Install
                && entry.decision == Some(AuditDecision::Allow))
    );
}

#[tokio::test]
async fn apply_is_idempotent_on_plan_id() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    let first = h.apply_plan(&alice, &plan).await;
    let after_first = h.store.snapshot();
    let second = h.apply_plan(&alice, &plan).await;
    assert_eq!(first, second);
    assert_eq!(h.store.snapshot(), after_first, "a repeat writes nothing");
}

#[tokio::test]
async fn reinstalling_an_installed_package_is_unchanged() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    applied(&h.run(&alice, ChangeKind::Install, TASKS).await);
    let before = h.store.snapshot().profile_facts();
    let outcome = h.run(&alice, ChangeKind::Install, TASKS).await;
    assert_eq!(outcome.application, Application::Applied);
    assert!(!outcome.changed);
    assert_eq!(h.store.snapshot().profile_facts(), before);
}

#[tokio::test]
async fn install_of_revoked_release_is_refused_and_changes_nothing() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.catalog
        .set_admission(&package(TASKS), &version("1.0.0"), Admission::Revoked);
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::ReleaseRevoked);

    let before = h.store.snapshot().profile_facts();
    let outcome = h.apply_plan(&alice, &plan).await;
    assert_eq!(outcome.application, Application::Refused);
    assert_eq!(outcome.code, Some(ErrorCode::ReleaseRevoked));
    assert!(!outcome.changed);
    let state = h.store.snapshot();
    assert_eq!(state.profile_facts(), before);
    assert_eq!(
        state.operations[&plan.plan_id].phase,
        OperationPhase::Refused
    );
    assert!(
        state
            .audit
            .iter()
            .any(|entry| entry.decision == Some(AuditDecision::Deny)
                && entry.result_code == "release_revoked")
    );
}

#[tokio::test]
async fn install_of_unknown_package_or_version_is_blocked() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.1.0", 1));
    let plan = h.plan_one(&alice, ChangeKind::Install, ANSWERS).await;
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::UnknownPackage);

    let mut old = change(ChangeKind::Install, TASKS);
    old.version = Some(version("1.0.0"));
    let plan = h.service.plan(&alice, None, vec![old]).await.unwrap();
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::ReleaseNotBundled);
}

#[tokio::test]
async fn install_explicit_bundled_version_then_update_and_rollback() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "0.1.0", 1));
    h.catalog.publish(release(TASKS, "0.1.1", 1));
    h.catalog.publish(release(ANSWERS, "0.1.0", 1));
    h.catalog.publish(release(ANSWERS, "0.1.1", 1));

    // Default install without explicit version still pins `current` (`0.1.1`).
    applied(&h.run(&alice, ChangeKind::Install, ANSWERS).await);
    assert_eq!(h.install_of(ANSWERS).active_version, version("0.1.1"));

    // Explicit bundled version `0.1.0` installs `0.1.0`, updates to `0.1.1`, and rolls back to `0.1.0`.
    let mut install_prev = change(ChangeKind::Install, TASKS);
    install_prev.version = Some(version("0.1.0"));
    let plan = h
        .service
        .plan(&alice, None, vec![install_prev])
        .await
        .unwrap();
    assert!(plan.effect.blocked_by.is_empty());
    assert_eq!(plan.effect.steps[0].to_version, Some(version("0.1.0")));
    applied(&h.apply_plan(&alice, &plan).await);
    assert_eq!(h.install_of(TASKS).active_version, version("0.1.0"));

    applied(&h.run(&alice, ChangeKind::Update, TASKS).await);
    let updated = h.install_of(TASKS);
    assert_eq!(updated.active_version, version("0.1.1"));
    assert_eq!(updated.previous_version, Some(version("0.1.0")));

    applied(&h.run(&alice, ChangeKind::Rollback, TASKS).await);
    let rolled = h.install_of(TASKS);
    assert_eq!(rolled.active_version, version("0.1.0"));
    assert_eq!(rolled.previous_version, None);
}

#[tokio::test]
async fn cancelled_plan_leaves_no_install() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    let cancelled = h.service.cancel(&alice, plan.plan_id).await.unwrap();
    assert_eq!(cancelled.application, Application::Cancelled);
    // Apply after cancel returns the stored cancel outcome and installs nothing.
    assert_eq!(h.apply_plan(&alice, &plan).await, cancelled);
    assert!(h.store.snapshot().installs.is_empty());
    // A second cancel repeats the outcome; cancelling a committed plan is too late.
    assert_eq!(
        h.service.cancel(&alice, plan.plan_id).await.unwrap(),
        cancelled
    );
    let done = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    applied(&h.apply_plan(&alice, &done).await);
    assert_eq!(
        refused(h.service.cancel(&alice, done.plan_id).await),
        ErrorCode::TooLate
    );
}

// ---------------------------------------------------------------- plan checks

#[tokio::test]
async fn stale_plan_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.catalog.publish(release(ANSWERS, "1.0.0", 1));
    let stale = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    applied(&h.run(&alice, ChangeKind::Install, ANSWERS).await);
    let outcome = h.apply_plan(&alice, &stale).await;
    assert_eq!(outcome.code, Some(ErrorCode::PlanStale));
    assert!(
        h.store
            .snapshot()
            .installs
            .values()
            .all(|i| i.package_id != package(TASKS))
    );

    // A new index sequence makes a plan stale too.
    let stale = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    h.catalog.bump_sequence();
    assert_eq!(
        h.apply_plan(&alice, &stale).await.code,
        Some(ErrorCode::PlanStale)
    );
}

#[tokio::test]
async fn expired_plan_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    h.clock.advance(Duration::minutes(11));
    assert_eq!(
        h.apply_plan(&alice, &plan).await.code,
        Some(ErrorCode::PlanExpired)
    );
    assert!(h.store.snapshot().installs.is_empty());
}

#[tokio::test]
async fn another_digest_for_the_same_plan_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    let wrong = crate::domain::models::PlanDigest::from_hex("00");
    assert_eq!(
        refused(h.service.apply(&alice, plan.plan_id, &wrong).await),
        ErrorCode::IdempotencyKeyReused
    );
    // The plan is still usable with its own digest.
    applied(&h.apply_plan(&alice, &plan).await);
}

#[tokio::test]
async fn plan_rejects_malformed_requests() {
    let h = Harness::new();
    let alice = person(ALICE);
    assert_eq!(
        refused(h.service.plan(&alice, None, vec![]).await),
        ErrorCode::InvalidInput
    );
    let twice = vec![
        change(ChangeKind::Install, TASKS),
        change(ChangeKind::Enable, TASKS),
    ];
    assert_eq!(
        refused(h.service.plan(&alice, None, twice).await),
        ErrorCode::InvalidInput
    );
}

#[tokio::test]
async fn team_policy_deny_refuses_install() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .denied
        .insert(package(TASKS));
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    let outcome = h.apply_plan(&alice, &plan).await;
    assert_eq!(outcome.code, Some(ErrorCode::PolicyDenied));
    let state = h.store.snapshot();
    assert!(state.installs.is_empty());
    assert!(
        state
            .audit
            .iter()
            .any(|entry| entry.action == AuditAction::PolicyDecision
                && entry.decision == Some(AuditDecision::Deny))
    );
}

// ---------------------------------------------------------------- enable

#[tokio::test]
async fn enable_activates_a_new_generation() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    applied(&h.run(&alice, ChangeKind::Install, TASKS).await);
    applied(&h.run(&alice, ChangeKind::Enable, TASKS).await);
    let install = h.install_of(TASKS);
    assert!(install.enabled);
    assert_eq!(install.enabled_parts, None);
    assert_eq!(install.generation, 2);
    assert_eq!(h.host.live_for(install.id), vec![2]);
}

#[tokio::test]
async fn enable_twice_is_unchanged_and_loads_nothing() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    h.run(&alice, ChangeKind::Enable, TASKS).await;
    let calls = h.host.calls().len();
    let audit = h.store.snapshot().audit.len();
    let outcome = h.run(&alice, ChangeKind::Enable, TASKS).await;
    assert_eq!(outcome.application, Application::Applied);
    assert!(!outcome.changed);
    assert_eq!(h.host.calls().len(), calls, "no hook call");
    assert_eq!(
        h.store.snapshot().audit.len(),
        audit,
        "no audit 'changed' row"
    );
}

#[tokio::test]
async fn install_asking_for_grants_waits_for_consent_and_writes_them() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .required
        .insert(package(TASKS), vec!["tasks.read".to_owned()]);

    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    assert_eq!(plan.consent, crate::domain::models::ConsentNeed::Required);
    assert_eq!(
        h.apply_plan(&alice, &plan).await.code,
        Some(ErrorCode::ConsentMissing)
    );

    h.consent(plan.plan_id, &plan.digest);
    applied(&h.apply_plan(&alice, &plan).await);
    let install = h.install_of(TASKS);
    assert!(
        h.store
            .snapshot()
            .active_grants(install.id)
            .contains("tasks.read")
    );
}

#[tokio::test]
async fn enable_with_live_grants_needs_no_consent() {
    let h = Harness::new();
    let agent = program(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .required
        .insert(package(TASKS), vec!["tasks.read".to_owned()]);
    applied(
        &h.run_with_consent(&person(ALICE), ChangeKind::Install, TASKS)
            .await,
    );

    let plan = h.plan_one(&agent, ChangeKind::Enable, TASKS).await;
    assert_eq!(
        plan.consent,
        crate::domain::models::ConsentNeed::NotRequired
    );
    applied(&h.apply_plan(&agent, &plan).await);
    assert!(h.install_of(TASKS).enabled);
}

#[tokio::test]
async fn enable_after_revoked_grants_waits_for_a_persons_consent() {
    let h = Harness::new();
    let alice = person(ALICE);
    let agent = program(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .required
        .insert(package(TASKS), vec!["tasks.read".to_owned()]);
    applied(&h.run_with_consent(&alice, ChangeKind::Install, TASKS).await);
    h.revoke_grants(TASKS);

    // A program gets confirmation_required with the review id; nothing changes.
    let plan = h.plan_one(&agent, ChangeKind::Enable, TASKS).await;
    assert_eq!(plan.consent, crate::domain::models::ConsentNeed::Required);
    let before = h.store.snapshot().profile_facts();
    let outcome = h.apply_plan(&agent, &plan).await;
    assert_eq!(outcome.application, Application::ConfirmationRequired);
    assert_eq!(outcome.review_id, Some(REVIEW));
    assert_eq!(h.store.snapshot().profile_facts(), before);
    assert_eq!(
        h.store.snapshot().operations[&plan.plan_id].phase,
        OperationPhase::Planned
    );

    // A person without a consent row gets consent_missing; still nothing changes.
    let plan = h.plan_one(&alice, ChangeKind::Enable, TASKS).await;
    let outcome = h.apply_plan(&alice, &plan).await;
    assert_eq!(outcome.code, Some(ErrorCode::ConsentMissing));
    assert_eq!(h.store.snapshot().profile_facts(), before);

    // After consent the same plan applies and the grant is written with it.
    h.consent(plan.plan_id, &plan.digest);
    applied(&h.apply_plan(&alice, &plan).await);
    let install = h.install_of(TASKS);
    assert!(install.enabled);
    assert!(
        h.store
            .snapshot()
            .active_grants(install.id)
            .contains("tasks.read")
    );
}

#[tokio::test]
async fn enable_failing_health_check_restores_and_unloads() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    h.host_fails(
        &package(TASKS),
        &version("1.0.0"),
        ErrorCode::HealthCheckFailed,
    );
    let before = h.store.snapshot().profile_facts();

    let plan = h.plan_one(&alice, ChangeKind::Enable, TASKS).await;
    let outcome = h.apply_plan(&alice, &plan).await;
    assert_eq!(outcome.application, Application::Failed);
    assert_eq!(outcome.code, Some(ErrorCode::HealthCheckFailed));
    assert_eq!(outcome.restored, Some(true));
    let state = h.store.snapshot();
    assert_eq!(
        state.profile_facts(),
        before,
        "the rollback restored every row"
    );
    assert_eq!(
        state.operations[&plan.plan_id].phase,
        OperationPhase::Restored
    );
    assert!(
        h.host.live_for(h.install_of(TASKS).id).is_empty(),
        "provisional registrations removed"
    );
    assert!(
        state
            .audit
            .iter()
            .any(|entry| entry.action == AuditAction::Error
                && entry.result_code == "health_check_failed")
    );
}

#[tokio::test]
async fn enable_of_unknown_part_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    let mut enable = change(ChangeKind::Enable, TASKS);
    enable.parts = Some([part("nope")].into_iter().collect());
    let plan = h.service.plan(&alice, None, vec![enable]).await.unwrap();
    assert_eq!(
        plan.effect.blocked_by[0].code,
        ErrorCode::RegistrationUnknownPart
    );
    assert_eq!(
        h.apply_plan(&alice, &plan).await.code,
        Some(ErrorCode::RegistrationUnknownPart)
    );
    assert!(!h.install_of(TASKS).enabled);
}

const RAIL: [&str; 6] = [
    "rox.rail-a",
    "rox.rail-b",
    "rox.rail-c",
    "rox.rail-d",
    "rox.rail-e",
    "rox.rail-f",
];

/// Installs every rail package; each declares one rail panel.
async fn rail_harness(alice: &Actor) -> Harness {
    let h = Harness::new();
    for id in RAIL {
        h.catalog.publish(release(id, "1.0.0", 1));
        h.catalog.set_rail_panels(&package(id), 1);
        applied(&h.run(alice, ChangeKind::Install, id).await);
    }
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    applied(&h.run(alice, ChangeKind::Install, TASKS).await);
    h
}

#[tokio::test]
async fn enable_past_the_rail_limit_is_refused_and_changes_nothing() {
    let alice = person(ALICE);
    let h = rail_harness(&alice).await;
    for id in &RAIL[..4] {
        applied(&h.run(&alice, ChangeKind::Enable, id).await);
    }

    let plan = h.plan_one(&alice, ChangeKind::Enable, RAIL[4]).await;
    assert_eq!(
        plan.effect.blocked_by[0].code,
        ErrorCode::RegistrationSlotTaken
    );
    assert_eq!(
        h.apply_plan(&alice, &plan).await.code,
        Some(ErrorCode::RegistrationSlotTaken)
    );
    assert!(!h.install_of(RAIL[4]).enabled);
    for id in &RAIL[..4] {
        assert!(h.install_of(id).enabled, "{id} stays on");
    }

    // A package without rail panels still enables, and so does a re-enable.
    applied(&h.run(&alice, ChangeKind::Enable, TASKS).await);
    let again = h.run(&alice, ChangeKind::Enable, RAIL[0]).await;
    assert_eq!(again.application, Application::Applied);

    // Disabling one frees its place.
    applied(&h.run(&alice, ChangeKind::Disable, RAIL[0]).await);
    applied(&h.run(&alice, ChangeKind::Enable, RAIL[4]).await);
}

#[tokio::test]
async fn one_plan_counts_its_own_enables_against_the_rail_limit() {
    let alice = person(ALICE);
    let h = rail_harness(&alice).await;
    for id in &RAIL[..3] {
        applied(&h.run(&alice, ChangeKind::Enable, id).await);
    }
    let plan = h
        .service
        .plan(
            &alice,
            None,
            vec![
                change(ChangeKind::Enable, RAIL[3]),
                change(ChangeKind::Enable, RAIL[4]),
            ],
        )
        .await
        .unwrap();
    assert_eq!(plan.effect.blocked_by.len(), 1);
    assert_eq!(plan.effect.blocked_by[0].package_id, package(RAIL[4]));
    assert_eq!(
        plan.effect.blocked_by[0].code,
        ErrorCode::RegistrationSlotTaken
    );
}

#[tokio::test]
async fn a_profile_over_the_rail_limit_keeps_every_package_and_refuses_new_ones() {
    let alice = person(ALICE);
    let h = rail_harness(&alice).await;
    // Enabled before the releases declared rail panels.
    for id in RAIL {
        h.catalog.set_rail_panels(&package(id), 0);
        applied(&h.run(&alice, ChangeKind::Enable, id).await);
        h.catalog.set_rail_panels(&package(id), 1);
    }
    for id in RAIL {
        assert!(h.install_of(id).enabled, "{id} stays on");
    }
    applied(&h.run(&alice, ChangeKind::Disable, RAIL[5]).await);
    let plan = h.plan_one(&alice, ChangeKind::Enable, RAIL[5]).await;
    assert_eq!(
        plan.effect.blocked_by[0].code,
        ErrorCode::RegistrationSlotTaken
    );
}

#[tokio::test]
async fn enable_of_a_release_that_needs_a_reload_reports_restart_pending() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release_with_restart(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    let outcome = h.run(&alice, ChangeKind::Enable, TASKS).await;
    assert_eq!(outcome.application, Application::RestartPending);
    assert_eq!(outcome.restart_scope, Some(RestartScope::ClientReload));
    assert_eq!(
        h.install_of(TASKS).restart_scope,
        Some(RestartScope::ClientReload)
    );
}

// ---------------------------------------------------------------- disable

#[tokio::test]
async fn disable_keeps_data_settings_and_grants_and_stops_listening() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .required
        .insert(package(TASKS), vec!["tasks.read".to_owned()]);
    applied(&h.run_with_consent(&alice, ChangeKind::Install, TASKS).await);
    applied(&h.run(&alice, ChangeKind::Enable, TASKS).await);
    let install = h.install_of(TASKS);
    let profile_id = install.profile_id;
    h.store.put_data(
        profile_id,
        &package(TASKS),
        vec![shared(
            "board:layout",
            serde_json::json!({ "lanes": ["todo", "done"] }),
        )],
    );
    let before = h.store.snapshot();
    assert_eq!(h.host.live_for(install.id), vec![2]);

    applied(&h.run(&alice, ChangeKind::Disable, TASKS).await);
    let after = h.store.snapshot();
    let disabled = h.install_of(TASKS);
    assert!(!disabled.enabled);
    assert_eq!(disabled.generation, 3);
    assert_eq!(after.data, before.data, "documents and layout untouched");
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.grants, before.grants);
    assert!(
        h.host.live_for(install.id).is_empty(),
        "a disabled extension stops listening"
    );

    // Disabling again changes nothing.
    assert!(!h.run(&alice, ChangeKind::Disable, TASKS).await.changed);
}

#[tokio::test]
async fn disabling_one_part_keeps_the_other() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    h.run(&alice, ChangeKind::Enable, TASKS).await;
    let mut disable = change(ChangeKind::Disable, TASKS);
    disable.parts = Some([part("digest")].into_iter().collect());
    let plan = h.service.plan(&alice, None, vec![disable]).await.unwrap();
    applied(&h.apply_plan(&alice, &plan).await);
    let install = h.install_of(TASKS);
    assert!(install.enabled);
    assert!(install.part_enabled(&part("board")));
    assert!(!install.part_enabled(&part("digest")));
    assert_eq!(
        h.host.live_for(install.id),
        vec![3],
        "old generation replaced"
    );
}

#[tokio::test]
async fn disable_of_a_package_not_installed_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    let plan = h.plan_one(&alice, ChangeKind::Disable, TASKS).await;
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::NotInstalled);
    assert_eq!(
        h.apply_plan(&alice, &plan).await.code,
        Some(ErrorCode::NotInstalled)
    );
}

// ---------------------------------------------------------------- configure

#[tokio::test]
async fn configure_writes_settings_and_refuses_invalid_ones() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    let mut configure = change(ChangeKind::Configure, TASKS);
    configure.settings = Some(serde_json::json!({ "columns": 5 }));
    let plan = h
        .service
        .plan(&alice, None, vec![configure.clone()])
        .await
        .unwrap();
    applied(&h.apply_plan(&alice, &plan).await);
    let id = h.install_of(TASKS).id;
    assert_eq!(
        h.store.snapshot().settings[&id].value,
        serde_json::json!({ "columns": 5 })
    );
    assert_eq!(h.store.snapshot().settings[&id].revision, 1);

    configure.settings = Some(serde_json::json!({ "invalid": true }));
    let before = h.store.snapshot().profile_facts();
    let plan = h.service.plan(&alice, None, vec![configure]).await.unwrap();
    assert_eq!(
        h.apply_plan(&alice, &plan).await.code,
        Some(ErrorCode::SchemaInvalid)
    );
    assert_eq!(h.store.snapshot().profile_facts(), before);
}

// ---------------------------------------------------------------- update

#[tokio::test]
async fn update_snapshots_state_and_copies_data_when_data_version_changes() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    h.run(&alice, ChangeKind::Enable, TASKS).await;
    let install = h.install_of(TASKS);
    let rows = vec![shared("task:1", serde_json::json!({ "title": "A" }))];
    h.store
        .put_data(install.profile_id, &package(TASKS), rows.clone());

    h.catalog.publish(release(TASKS, "1.1.0", 2));
    applied(&h.run(&alice, ChangeKind::Update, TASKS).await);
    let updated = h.install_of(TASKS);
    assert_eq!(updated.active_version, version("1.1.0"));
    assert_eq!(updated.previous_version, Some(version("1.0.0")));
    assert_eq!(updated.generation, install.generation + 1);
    let state = h.store.snapshot();
    let snapshot = state.snapshots.last().unwrap();
    assert_eq!(snapshot.version, version("1.0.0"));
    assert!(snapshot.enabled);
    assert!(snapshot.data_copied);
    assert_eq!(state.data_snapshots[&install.id], rows);
    assert_eq!(
        state.settings[&install.id].value["migrated_to"],
        serde_json::json!("1.1.0")
    );
    assert_eq!(
        h.host.live_for(install.id),
        vec![updated.generation],
        "old code unloaded"
    );
}

#[tokio::test]
async fn update_to_the_pinned_release_is_unchanged() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    let outcome = h.run(&alice, ChangeKind::Update, TASKS).await;
    assert!(!outcome.changed);
    assert!(h.store.snapshot().snapshots.is_empty());
}

#[tokio::test]
async fn failed_update_keeps_the_old_release_and_writes_no_snapshot() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    h.run(&alice, ChangeKind::Enable, TASKS).await;
    let install = h.install_of(TASKS);
    h.catalog.publish(release(TASKS, "1.1.0", 2));
    h.host_fails(
        &package(TASKS),
        &version("1.1.0"),
        ErrorCode::ActivationFailed,
    );
    let before = h.store.snapshot().profile_facts();

    let outcome = h.run(&alice, ChangeKind::Update, TASKS).await;
    assert_eq!(outcome.code, Some(ErrorCode::ActivationFailed));
    assert_eq!(outcome.restored, Some(true));
    assert_eq!(h.store.snapshot().profile_facts(), before);
    assert_eq!(h.install_of(TASKS).active_version, version("1.0.0"));
    assert_eq!(
        h.host.live_for(install.id),
        vec![install.generation],
        "old generation still live"
    );
}

// ---------------------------------------------------------------- rollback

#[tokio::test]
async fn rollback_restores_the_snapshot() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .required
        .insert(package(TASKS), vec!["tasks.read".to_owned()]);
    applied(&h.run_with_consent(&alice, ChangeKind::Install, TASKS).await);
    let mut enable = change(ChangeKind::Enable, TASKS);
    enable.parts = Some([part("board")].into_iter().collect());
    let plan = h.service.plan(&alice, None, vec![enable]).await.unwrap();
    applied(&h.apply_plan(&alice, &plan).await);
    let install = h.install_of(TASKS);
    let original_rows = vec![shared("task:1", serde_json::json!({ "title": "A" }))];
    h.store
        .put_data(install.profile_id, &package(TASKS), original_rows.clone());
    let before_update = h.store.snapshot();

    // Update, then change data, settings, parts and grants under the new release.
    h.catalog.publish(release(TASKS, "2.0.0", 2));
    applied(&h.run(&alice, ChangeKind::Update, TASKS).await);
    h.store.put_data(
        install.profile_id,
        &package(TASKS),
        vec![shared(
            "task:1",
            serde_json::json!({ "title": "B", "v": 2 }),
        )],
    );
    let mut grant = change(ChangeKind::Grant, TASKS);
    grant.capabilities = Some(vec!["tasks.write".to_owned()]);
    let plan = h.service.plan(&alice, None, vec![grant]).await.unwrap();
    h.consent(plan.plan_id, &plan.digest);
    applied(&h.apply_plan(&alice, &plan).await);
    h.run(&alice, ChangeKind::Enable, TASKS).await;
    assert!(
        h.store
            .snapshot()
            .active_grants(install.id)
            .contains("tasks.write")
    );

    let plan = h.plan_one(&alice, ChangeKind::Rollback, TASKS).await;
    assert!(
        plan.effect.steps[0]
            .consequences
            .contains(&crate::domain::models::Consequence::DataReverted)
    );
    applied(&h.apply_plan(&alice, &plan).await);

    let rolled = h.install_of(TASKS);
    let state = h.store.snapshot();
    assert_eq!(rolled.id, install.id);
    assert_eq!(rolled.active_version, version("1.0.0"));
    assert_eq!(rolled.previous_version, None);
    assert_eq!(
        rolled.enabled_parts, install.enabled_parts,
        "parts restored"
    );
    assert_eq!(
        state.data[&(install.profile_id, package(TASKS))],
        original_rows,
        "data restored"
    );
    assert!(
        !state.data_snapshots.contains_key(&install.id),
        "data snapshot consumed"
    );
    assert_eq!(
        state.settings[&install.id].value, before_update.settings[&install.id].value,
        "settings restored"
    );
    assert_eq!(
        state.active_grants(install.id),
        before_update.active_grants(install.id),
        "grant set restored"
    );
    assert!(
        rolled.authority_epoch > install.authority_epoch,
        "revoked grant raised the epoch"
    );
    assert_eq!(h.host.live_for(install.id), vec![rolled.generation]);

    // A second rollback has no target.
    let plan = h.plan_one(&alice, ChangeKind::Rollback, TASKS).await;
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::NoPreviousVersion);
}

#[tokio::test]
async fn rollback_without_previous_release_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    let outcome = h.run(&alice, ChangeKind::Rollback, TASKS).await;
    assert_eq!(outcome.code, Some(ErrorCode::NoPreviousVersion));
}

#[tokio::test]
async fn rollback_to_a_revoked_or_unbundled_release_is_refused() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    h.catalog.publish(release(TASKS, "1.1.0", 1));
    h.run(&alice, ChangeKind::Update, TASKS).await;
    let before = h.store.snapshot().profile_facts();

    h.catalog
        .set_admission(&package(TASKS), &version("1.0.0"), Admission::Revoked);
    assert_eq!(
        h.run(&alice, ChangeKind::Rollback, TASKS).await.code,
        Some(ErrorCode::ReleaseRevoked)
    );
    h.catalog
        .set_admission(&package(TASKS), &version("1.0.0"), Admission::NotBundled);
    assert_eq!(
        h.run(&alice, ChangeKind::Rollback, TASKS).await.code,
        Some(ErrorCode::ReleaseNotBundled)
    );
    assert_eq!(h.store.snapshot().profile_facts(), before);
}

// ---------------------------------------------------------------- remove

#[tokio::test]
async fn remove_tombstones_revokes_grants_and_keeps_data() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.broker
        .config
        .lock()
        .unwrap()
        .required
        .insert(package(TASKS), vec!["tasks.read".to_owned()]);
    applied(&h.run_with_consent(&alice, ChangeKind::Install, TASKS).await);
    applied(&h.run(&alice, ChangeKind::Enable, TASKS).await);
    let install = h.install_of(TASKS);
    let rows = vec![shared("task:1", serde_json::json!({ "title": "A" }))];
    h.store
        .put_data(install.profile_id, &package(TASKS), rows.clone());

    applied(&h.run(&alice, ChangeKind::Remove, TASKS).await);
    let state = h.store.snapshot();
    let tombstone = &state.installs[&install.id];
    assert!(tombstone.removed_at.is_some());
    assert!(!tombstone.enabled);
    assert!(state.active_grants(install.id).is_empty());
    assert_eq!(tombstone.authority_epoch, install.authority_epoch + 1);
    assert_eq!(
        state.data[&(install.profile_id, package(TASKS))],
        rows,
        "data kept"
    );
    assert!(h.host.live_for(install.id).is_empty());
    assert!(
        h.service
            .list(&alice, None)
            .await
            .unwrap()
            .installs
            .is_empty()
    );

    // Reinstall: a new install id, no grant revives so the plan asks again, the data is still there.
    let plan = h.plan_one(&alice, ChangeKind::Install, TASKS).await;
    assert_eq!(plan.consent, crate::domain::models::ConsentNeed::Required);
    h.consent(plan.plan_id, &plan.digest);
    applied(&h.apply_plan(&alice, &plan).await);
    let again = h.install_of(TASKS);
    assert_ne!(again.id, install.id);
    assert_eq!(
        h.store.snapshot().data[&(install.profile_id, package(TASKS))],
        rows
    );

    // Removing twice: the second plan finds nothing installed.
    applied(&h.run(&alice, ChangeKind::Remove, TASKS).await);
    assert_eq!(
        h.run(&alice, ChangeKind::Remove, TASKS).await.code,
        Some(ErrorCode::NotInstalled)
    );
}

// ---------------------------------------------------------------- recovery

#[tokio::test]
async fn lost_commit_is_recovered_as_restored() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.catalog.publish(release(TASKS, "1.0.0", 1));
    h.run(&alice, ChangeKind::Install, TASKS).await;
    let plan = h.plan_one(&alice, ChangeKind::Enable, TASKS).await;
    let before = h.store.snapshot().profile_facts();

    // Commit 1 is the claim, commit 2 the run: the run's commit is lost.
    h.store.fail_commit_in(2);
    let result = h.service.apply(&alice, plan.plan_id, &plan.digest).await;
    assert!(matches!(result, Err(LifecycleError::Port(_))));
    assert_eq!(h.store.snapshot().profile_facts(), before);
    assert_eq!(
        h.store.snapshot().operations[&plan.plan_id].phase,
        OperationPhase::Confirmed
    );
    let install = h.install_of(TASKS);
    assert!(
        h.host.live_for(install.id).is_empty(),
        "activation undone after the lost commit"
    );

    // A second apply sees the claim; recovery settles it.
    assert_eq!(
        refused(h.service.apply(&alice, plan.plan_id, &plan.digest).await),
        ErrorCode::OperationInProgress
    );
    assert_eq!(
        h.service.recover(Duration::minutes(2)).await.unwrap(),
        0,
        "claim is fresh"
    );
    h.clock.advance(Duration::minutes(5));
    assert_eq!(h.service.recover(Duration::minutes(2)).await.unwrap(), 1);
    let operation = h.service.get_operation(&alice, plan.plan_id).await.unwrap();
    assert_eq!(operation.phase, OperationPhase::Restored);
    assert_eq!(operation.outcome.unwrap().restored, Some(true));
    assert_eq!(h.store.snapshot().profile_facts(), before);
}

// ---------------------------------------------------------------- temporary enable

impl Harness {
    /// Install TASKS with its grant written by a person, so a later enable needs no consent.
    async fn installed_with_grants(&self) {
        self.catalog.publish(release(TASKS, "1.0.0", 1));
        self.broker
            .config
            .lock()
            .unwrap()
            .required
            .insert(package(TASKS), vec!["tasks.read".to_owned()]);
        applied(
            &self
                .run_with_consent(&person(ALICE), ChangeKind::Install, TASKS)
                .await,
        );
    }

    async fn plan_enable_for(&self, actor: &Actor, ttl: Option<u32>) -> Plan {
        let mut enable = change(ChangeKind::Enable, TASKS);
        enable.ttl = ttl;
        self.service.plan(actor, None, vec![enable]).await.unwrap()
    }

    fn temporaries(&self) -> Vec<super::temporary::TemporaryEnable> {
        self.store.snapshot().temporaries
    }
}

#[tokio::test]
async fn an_agent_enables_for_a_time_and_the_expiry_turns_it_back() {
    let h = Harness::new();
    let agent = program(ALICE);
    h.installed_with_grants().await;
    let before = h.install_of(TASKS);
    let armed_at = h.clock.now();

    let plan = h.plan_enable_for(&agent, Some(900)).await;
    assert_eq!(plan.consent, ConsentNeed::NotRequired);
    applied(&h.apply_plan(&agent, &plan).await);
    let enabled = h.install_of(TASKS);
    assert!(enabled.enabled);
    let [row] = h.temporaries().try_into().unwrap();
    assert_eq!(row.expires_at, armed_at + Duration::seconds(900));
    assert_eq!(row.actor_kind, ActorKind::Program);
    assert_eq!(row.operation_id, plan.plan_id);
    assert_eq!(row.armed_generation, enabled.generation);

    // Not due yet: nothing changes.
    h.clock.advance(Duration::seconds(899));
    assert_eq!(h.service.expire_due().await.unwrap(), 0);
    assert!(h.install_of(TASKS).enabled);

    h.clock.advance(Duration::seconds(2));
    assert_eq!(h.service.expire_due().await.unwrap(), 1);
    let after = h.install_of(TASKS);
    assert!(!after.enabled);
    assert_eq!(after.enabled_parts, before.enabled_parts);
    assert_eq!(after.generation, enabled.generation + 1);
    assert!(
        h.host.live_for(after.id).is_empty(),
        "the generation is unloaded"
    );
    let audit = h.store.snapshot().audit;
    let expire = audit
        .iter()
        .find(|entry| entry.action == AuditAction::Expire)
        .expect("expire row");
    assert_eq!(expire.operation_id, Some(plan.plan_id));
    assert_eq!(expire.actor_kind, ActorKind::Program);
    assert!(h.temporaries()[0].closed_at.is_some());

    // A second pass finds nothing to do.
    assert_eq!(h.service.expire_due().await.unwrap(), 0);
    assert_eq!(h.install_of(TASKS).generation, after.generation);
}

#[tokio::test]
async fn a_toggle_by_hand_outlives_the_temporary_enable() {
    let h = Harness::new();
    let alice = person(ALICE);
    let agent = program(ALICE);
    h.installed_with_grants().await;
    let plan = h.plan_enable_for(&agent, Some(600)).await;
    applied(&h.apply_plan(&agent, &plan).await);

    applied(&h.run(&alice, ChangeKind::Disable, TASKS).await);
    applied(&h.run(&alice, ChangeKind::Enable, TASKS).await);
    let kept = h.install_of(TASKS);

    h.clock.advance(Duration::seconds(601));
    assert_eq!(h.service.expire_due().await.unwrap(), 0);
    assert!(h.install_of(TASKS).enabled);
    assert_eq!(h.install_of(TASKS).generation, kept.generation);
    assert!(h.temporaries().iter().all(|row| row.closed_at.is_some()));
}

#[tokio::test]
async fn ttl_is_for_enable_only_and_at_most_an_hour() {
    let h = Harness::new();
    let alice = person(ALICE);
    h.installed_with_grants().await;

    let plan = h.plan_enable_for(&alice, Some(7200)).await;
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::InvalidInput);
    let plan = h.plan_enable_for(&alice, Some(0)).await;
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::InvalidInput);

    let mut configure = change(ChangeKind::Configure, TASKS);
    configure.settings = Some(serde_json::json!({ "columns": 4 }));
    configure.ttl = Some(60);
    let plan = h.service.plan(&alice, None, vec![configure]).await.unwrap();
    assert_eq!(plan.effect.blocked_by[0].code, ErrorCode::InvalidInput);

    // The time to live is part of the digest.
    let short = h.plan_enable_for(&alice, Some(60)).await;
    let long = h.plan_enable_for(&alice, Some(61)).await;
    assert_ne!(short.changes, long.changes);
}

#[tokio::test]
async fn extending_a_consented_temporary_enable_needs_consent_again() {
    let h = Harness::new();
    let alice = person(ALICE);
    let agent = program(ALICE);
    h.installed_with_grants().await;
    h.revoke_grants(TASKS);

    // The person consents to a temporary enable that writes the grant again.
    let plan = h.plan_enable_for(&alice, Some(300)).await;
    assert_eq!(plan.consent, ConsentNeed::Required);
    h.consent(plan.plan_id, &plan.digest);
    applied(&h.apply_plan(&alice, &plan).await);
    assert!(h.temporaries()[0].consent_required);

    // The grant is live now, but extending still asks a person.
    let extend = h.plan_enable_for(&agent, Some(300)).await;
    assert_eq!(extend.consent, ConsentNeed::Required);
    let outcome = h.apply_plan(&agent, &extend).await;
    assert_eq!(outcome.application, Application::ConfirmationRequired);
}

#[tokio::test]
async fn keep_enabled_closes_the_row_for_a_person_and_asks_for_an_agent() {
    let h = Harness::new();
    let alice = person(ALICE);
    let agent = program(ALICE);
    h.installed_with_grants().await;
    let plan = h.plan_enable_for(&agent, Some(300)).await;
    applied(&h.apply_plan(&agent, &plan).await);

    let keep = h.plan_enable_for(&agent, None).await;
    assert_eq!(keep.consent, ConsentNeed::Required);
    let outcome = h.apply_plan(&agent, &keep).await;
    assert_eq!(outcome.application, Application::ConfirmationRequired);
    assert!(h.temporaries()[0].closed_at.is_none());

    let keep = h.plan_enable_for(&alice, None).await;
    assert_eq!(keep.consent, ConsentNeed::NotRequired);
    h.apply_plan(&alice, &keep).await;
    assert!(h.temporaries()[0].closed_at.is_some());

    h.clock.advance(Duration::seconds(301));
    assert_eq!(h.service.expire_due().await.unwrap(), 0);
    assert!(h.install_of(TASKS).enabled);
}

mod safe_mode_rules {
    use std::sync::Mutex;

    use chrono::Utc;

    use crate::domain::models::{ActorKind, PortError, UserId};
    use crate::domain::safe_mode::{
        self, EnterSafeMode, ExitRefusal, MAX_SUSPECTS, SafeModeReason, SafeModeRecord,
        SafeModeStore,
    };

    #[derive(Default)]
    struct Store(Mutex<Option<SafeModeRecord>>);

    impl SafeModeStore for Store {
        async fn active(&self, _: &UserId) -> Result<Option<SafeModeRecord>, PortError> {
            Ok(self.0.lock().unwrap().clone())
        }
        async fn put(&self, record: &SafeModeRecord) -> Result<(), PortError> {
            *self.0.lock().unwrap() = Some(record.clone());
            Ok(())
        }
        async fn clear(&self, _: &UserId) -> Result<bool, PortError> {
            Ok(self.0.lock().unwrap().take().is_some())
        }
    }

    fn request(reason: SafeModeReason, suspects: &[&str]) -> EnterSafeMode {
        EnterSafeMode {
            reason,
            device_id: Some("device-1".to_owned()),
            suspects: suspects.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    #[tokio::test]
    async fn an_agent_enters_as_agent_and_only_a_person_leaves() {
        let store = Store::default();
        let user = UserId::new(super::ALICE);
        let record = safe_mode::enter(
            &store,
            &user,
            ActorKind::Program,
            request(SafeModeReason::Manual, &[]),
            Utc::now(),
        )
        .await
        .unwrap();
        assert_eq!(record.reason, SafeModeReason::Agent);

        let refused = safe_mode::exit(&store, &user, ActorKind::Program).await;
        assert!(matches!(
            refused,
            Err(Ok(ExitRefusal::ConfirmationRequired))
        ));
        assert!(store.0.lock().unwrap().is_some());

        assert!(matches!(
            safe_mode::exit(&store, &user, ActorKind::Person).await,
            Ok(true)
        ));
        assert!(matches!(
            safe_mode::exit(&store, &user, ActorKind::Person).await,
            Ok(false)
        ));
    }

    #[tokio::test]
    async fn a_repeat_keeps_the_first_reason_and_merges_valid_suspects() {
        let store = Store::default();
        let user = UserId::new(super::ALICE);
        let first = safe_mode::enter(
            &store,
            &user,
            ActorKind::Person,
            request(SafeModeReason::CrashLoop, &["p.a", "not a package id"]),
            Utc::now(),
        )
        .await
        .unwrap();
        assert_eq!(first.suspects, vec!["p.a".to_owned()]);

        let second = safe_mode::enter(
            &store,
            &user,
            ActorKind::Person,
            request(SafeModeReason::Launch, &["p.b", "p.a"]),
            Utc::now(),
        )
        .await
        .unwrap();
        assert_eq!(second.reason, SafeModeReason::CrashLoop);
        assert_eq!(second.entered_at, first.entered_at);
        assert_eq!(second.suspects, vec!["p.a".to_owned(), "p.b".to_owned()]);

        let many: Vec<String> = (0..20).map(|n| format!("p.x{n}")).collect();
        let capped = safe_mode::entered(
            &user,
            ActorKind::Person,
            EnterSafeMode {
                reason: SafeModeReason::CrashLoop,
                device_id: Some("d".repeat(500)),
                suspects: many,
            },
            None,
            Utc::now(),
        )
        .unwrap();
        assert_eq!(capped.suspects.len(), MAX_SUSPECTS);
        assert_eq!(capped.device_id, None);
    }
}
