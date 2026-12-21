use super::*;
use crate::domain::authority::capability::{ObjectKind, Scope};
use crate::domain::authority::decide::{Decision, Denial, DenyCode};
use crate::domain::authority::lease::{LeaseOrigin, LeaseRow, LeaseState};
use crate::domain::authority::model::{GrantRequest, InstallView, PolicyEffect, TeamPolicy};
use crate::domain::authority::testing::*;
use chrono::TimeDelta;
use std::collections::BTreeSet;
use uuid::Uuid;

const PLAN: OperationId = OperationId(Uuid::from_u128(0x81));
fn digest() -> PlanDigest {
    PlanDigest::from_hex("0707070707070707070707070707070707070707070707070707070707070707")
}

fn write_t1() -> GrantRequest {
    GrantRequest {
        capability: Capability::TasksWrite,
        scope: Scope::Entities {
            object: ObjectKind::Task,
            ids: BTreeSet::from(["t1".to_owned()]),
        },
        validity: Validity::Standing,
        audience: Audience::OnlyGranter,
    }
}

fn world_with_plan(grants: Vec<GrantRequest>) -> Arc<World> {
    let world = base_world();
    world.with(|state| {
        state.plans.push(PlanForConsent {
            operation: PLAN,
            digest: digest(),
            profile: P1,
            team: None,
            package: package(),
            grants,
            expires_at: start() + TimeDelta::minutes(10),
        });
    });
    world
}

#[tokio::test]
async fn a_person_consents_and_apply_writes_exactly_the_planned_grants() {
    let world = world_with_plan(vec![write_t1()]);
    let clock = Arc::new(FakeClock::new());
    let service = consent_service(&world, &clock);

    let consent = service
        .consent(&ann_person(), PLAN, digest())
        .await
        .unwrap();
    let grants = service
        .apply_grants(&ann_person(), PLAN, digest(), I1)
        .await
        .unwrap();

    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].consent, consent);
    assert_eq!(world.with(|state| state.consents[0].profile), P1);
    assert_eq!(grants[0].user, ann());
    assert_eq!(grants[0].capability, Capability::TasksWrite);
    let decision = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();
    assert!(matches!(decision, Decision::Allow(_)));
    assert_eq!(world.audit_actions()[..2], ["consent", "grant"]);
}

#[tokio::test]
async fn a_program_cannot_consent_and_without_a_consent_apply_writes_no_grant() {
    let world = world_with_plan(vec![write_t1()]);
    let clock = Arc::new(FakeClock::new());
    let service = consent_service(&world, &clock);
    let program = Actor {
        user: ann(),
        kind: ActorKind::Program,
        session: Some(S1),
        operation: None,
    };

    let consent = service.consent(&program, PLAN, digest()).await;
    let apply = service.apply_grants(&program, PLAN, digest(), I1).await;

    assert_eq!(consent, Err(AuthorityError::ProgramCannotConsent));
    assert_eq!(apply, Err(AuthorityError::ConsentMissing));
    assert_eq!(world.with(|state| state.grants.len()), 0);
    assert_eq!(world.with(|state| state.consents.len()), 0);
}

#[tokio::test]
async fn a_changed_digest_is_stale_at_consent_and_missing_at_apply() {
    let world = world_with_plan(vec![write_t1()]);
    let clock = Arc::new(FakeClock::new());
    let service = consent_service(&world, &clock);
    let other =
        PlanDigest::from_hex("0808080808080808080808080808080808080808080808080808080808080808");

    service
        .consent(&ann_person(), PLAN, digest())
        .await
        .unwrap();
    let stale = service.consent(&ann_person(), PLAN, other.clone()).await;
    let apply = service.apply_grants(&ann_person(), PLAN, other, I1).await;

    assert_eq!(stale, Err(AuthorityError::PlanStale));
    assert_eq!(apply, Err(AuthorityError::ConsentMissing));
    assert_eq!(world.with(|state| state.grants.len()), 0);
}

#[tokio::test]
async fn a_consent_is_used_once_and_expires_with_its_plan() {
    let world = world_with_plan(vec![write_t1()]);
    let clock = Arc::new(FakeClock::new());
    let service = consent_service(&world, &clock);

    service
        .consent(&ann_person(), PLAN, digest())
        .await
        .unwrap();
    service
        .apply_grants(&ann_person(), PLAN, digest(), I1)
        .await
        .unwrap();
    let second = service
        .apply_grants(&ann_person(), PLAN, digest(), I1)
        .await;
    clock.advance(TimeDelta::minutes(11));
    let late = service.consent(&ann_person(), PLAN, digest()).await;

    assert_eq!(second, Err(AuthorityError::ConsentMissing));
    assert_eq!(late, Err(AuthorityError::PlanExpired));
    assert_eq!(world.with(|state| state.grants.len()), 1);
}

#[tokio::test]
async fn a_foreign_plan_reads_as_missing() {
    let world = world_with_plan(vec![write_t1()]);
    let clock = Arc::new(FakeClock::new());
    let service = consent_service(&world, &clock);
    let bob_person = Actor {
        user: bob(),
        kind: ActorKind::PersonInSession,
        session: None,
        operation: None,
    };

    let consent = service.consent(&bob_person, PLAN, digest()).await;

    assert_eq!(consent, Err(AuthorityError::NotFound));
}

#[tokio::test]
async fn vocabulary_rules_refuse_standing_publish_long_publish_and_secrets() {
    let clock = Arc::new(FakeClock::new());
    let machine = Scope::Machine { id: M1 };
    let standing_publish = GrantRequest {
        capability: Capability::NetworkPublish,
        scope: machine.clone(),
        validity: Validity::Standing,
        audience: Audience::OnlyGranter,
    };
    let long_publish = GrantRequest {
        capability: Capability::NetworkPublish,
        scope: machine.clone(),
        validity: Validity::Until {
            at: start() + TimeDelta::hours(25),
        },
        audience: Audience::OnlyGranter,
    };
    let secret = GrantRequest {
        capability: Capability::SecretsUse,
        scope: machine,
        validity: Validity::Session { session: S1 },
        audience: Audience::OnlyGranter,
    };

    for request in [standing_publish, long_publish, secret] {
        let world = world_with_plan(vec![request]);
        let result = consent_service(&world, &clock)
            .consent(&ann_person(), PLAN, digest())
            .await;
        assert_eq!(result, Err(AuthorityError::InvalidInput));
        assert_eq!(world.with(|state| state.consents.len()), 0);
    }
}

#[tokio::test]
async fn a_team_ceiling_refuses_consent_for_a_capability_above_it() {
    let world = world_with_plan(vec![write_t1()]);
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.user_teams.push((ann(), T1));
        state.policies.push((
            T1,
            package(),
            TeamPolicy {
                effect: PolicyEffect::Allow,
                permission_ceiling: Some(BTreeSet::from([Capability::TasksRead])),
            },
        ));
    });

    let result = consent_service(&world, &clock)
        .consent(&ann_person(), PLAN, digest())
        .await;

    assert_eq!(result, Err(AuthorityError::PolicyDenied));
    assert_eq!(world.with(|state| state.consents.len()), 0);
}

#[tokio::test]
async fn a_team_audience_grant_needs_a_team_admin() {
    let mut request = write_t1();
    request.audience = Audience::Team;
    let world = world_with_plan(vec![request]);
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.plans[0].team = Some(T1);
    });
    let service = consent_service(&world, &clock);

    let refused = service.consent(&ann_person(), PLAN, digest()).await;
    world.with(|state| state.team_admins.push((ann(), T1)));
    let accepted = service.consent(&ann_person(), PLAN, digest()).await;

    assert_eq!(refused, Err(AuthorityError::Forbidden));
    assert!(accepted.is_ok());
}

fn active_lease(world: &World, capability: Capability) -> crate::domain::authority::ids::LeaseId {
    let id = crate::domain::authority::ids::LeaseId::generate();
    world.with(|state| {
        state.leases.push((
            LeaseRow {
                id,
                operation: OperationId(Uuid::from_u128(0x91)),
                install: I1,
                package: package(),
                package_version: "1.0.0".to_owned(),
                profile: P1,
                user: ann(),
                team: None,
                origin: LeaseOrigin {
                    session: Some(S1),
                    task: None,
                },
                machine: M1,
                resource_kind: "network_publish".to_owned(),
                resource_key: "serve:https:8443".to_owned(),
                capability,
                exclusive: true,
                instance_hash: [1; 32],
                authority_epoch: 1,
                state: LeaseState::Active,
                stop_reason: None,
                cleanup: serde_json::json!({ "method": "serve_off", "port": 8443 }),
                expires_at: start() + TimeDelta::minutes(10),
                created_at: start(),
            },
            None,
        ));
    });
    id
}

#[tokio::test]
async fn revoke_denies_the_next_call_cancels_in_flight_calls_and_stops_listeners() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::Entities {
                object: ObjectKind::Task,
                ids: BTreeSet::from(["t1".to_owned()]),
            },
        ));
        state.calls.push(Call {
            install: I1,
            epoch: 1,
            cancelled: false,
        });
        state.listeners.push(Listener {
            install: I1,
            requires: Capability::TasksWrite,
            registered: true,
        });
        state.listeners.push(Listener {
            install: I1,
            requires: Capability::TasksRead,
            registered: true,
        });
    });
    let broker = broker(&world, &clock);
    let before = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    let outcome = consent_service(&world, &clock)
        .revoke(
            &ann_person(),
            OperationId(Uuid::from_u128(0xa1)),
            I1,
            &[Capability::TasksWrite],
        )
        .await
        .unwrap();
    let after = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    let Decision::Allow(proof) = before else {
        panic!("expected allow before revoke");
    };
    assert!(!broker.is_current(&proof).await.unwrap());
    assert!(matches!(
        after,
        Decision::Deny(Denial {
            code: DenyCode::PermissionRevoked,
            ..
        })
    ));
    assert_eq!(outcome.revoked_grants, 1);
    assert_eq!(outcome.authority_epoch, 2);
    assert_eq!(outcome.calls_cancelled, 1);
    assert_eq!(outcome.listeners_stopped, 1);
    assert_eq!(outcome.stop_ms, 0);
    let registered: Vec<bool> = world.with(|state| {
        state
            .listeners
            .iter()
            .map(|listener| listener.registered)
            .collect()
    });
    assert_eq!(registered, vec![false, true]);
    let applied = world
        .with(|state| {
            state
                .audit
                .iter()
                .find(|entry| entry.action == AuditAction::RevocationApplied)
                .cloned()
        })
        .unwrap();
    assert_eq!(applied.detail[0], ("stop_ms", 0));
    let last_decision = world.with(|state| state.audit.last().cloned()).unwrap();
    assert_eq!(last_decision.result_code, Some("permission_revoked"));
}

#[tokio::test]
async fn revoke_of_a_foreign_install_is_not_found_and_changes_nothing() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::Entities {
                object: ObjectKind::Task,
                ids: BTreeSet::from(["t1".to_owned()]),
            },
        ));
    });
    let bob_person = Actor {
        user: bob(),
        kind: ActorKind::PersonInSession,
        session: None,
        operation: None,
    };

    let result = consent_service(&world, &clock)
        .revoke(
            &bob_person,
            OperationId(Uuid::from_u128(0xa2)),
            I1,
            &[Capability::TasksWrite],
        )
        .await;

    assert_eq!(result, Err(AuthorityError::NotFound));
    assert_eq!(world.with(|state| state.installs[0].authority_epoch), 1);
    assert!(world.with(|state| state.grants[0].revoked_at.is_none()));
}

#[tokio::test]
async fn revoke_moves_leases_of_the_revoked_capability_to_stopping_and_the_engine_releases_them() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let publish = active_lease(&world, Capability::NetworkPublish);
    executor.publish(M1, "serve:https:8443", publish, [1; 32]);

    let outcome = consent_service(&world, &clock)
        .revoke(
            &ann_person(),
            OperationId(Uuid::from_u128(0xa3)),
            I1,
            &[Capability::NetworkPublish],
        )
        .await
        .unwrap();
    lease_service(&world, &executor, &clock)
        .sweep()
        .await
        .unwrap();

    assert_eq!(outcome.stopping_leases, vec![publish]);
    assert_eq!(world.lease(publish).state, LeaseState::Released);
    assert_eq!(executor.holder(M1, "serve:https:8443"), None);
}

#[tokio::test]
async fn repeating_a_revoke_operation_does_not_bump_the_epoch_twice_and_another_body_is_refused() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let service = consent_service(&world, &clock);
    let operation = OperationId(Uuid::from_u128(0xa4));

    let first = service
        .revoke(&ann_person(), operation, I1, &[Capability::TasksWrite])
        .await
        .unwrap();
    let repeat = service
        .revoke(&ann_person(), operation, I1, &[Capability::TasksWrite])
        .await
        .unwrap();
    let reused = service
        .revoke(&ann_person(), operation, I1, &[Capability::TasksRead])
        .await;

    assert_eq!(first.authority_epoch, 2);
    assert_eq!(repeat.authority_epoch, 2);
    assert_eq!(world.with(|state| state.installs[0].authority_epoch), 2);
    assert_eq!(reused, Err(AuthorityError::IdempotencyKeyReused));
    let revokes = world
        .audit_actions()
        .into_iter()
        .filter(|action| *action == "revoke")
        .count();
    assert_eq!(revokes, 1);
}

#[tokio::test]
async fn a_revoked_grant_never_revives_through_a_reinstall_of_the_same_package() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::Entities {
                object: ObjectKind::Task,
                ids: BTreeSet::from(["t1".to_owned()]),
            },
        ));
        // I1 is removed and the package is installed again as I2 in the same profile, with no grant.
        state.installs[0].removed = true;
        state.installs.push(InstallView {
            id: I2,
            profile: P1,
            package: package(),
            version: "1.0.0".to_owned(),
            owner_user: Some(ann()),
            team: None,
            enabled: true,
            removed: false,
            authority_epoch: 1,
            expires_at: None,
        });
    });

    let decision = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    assert!(matches!(
        decision,
        Decision::Deny(Denial {
            code: DenyCode::PermissionDenied,
            ..
        })
    ));
    assert_eq!(world.with(|state| state.audit[0].install), Some(I2));
}
