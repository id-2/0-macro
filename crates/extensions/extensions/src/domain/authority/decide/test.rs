use super::*;
use crate::domain::authority::capability::{ObjectKind, Scope};
use crate::domain::authority::ids::{OperationId, PackageId};
use crate::domain::authority::model::{ActorKind, Audience, InstallView, PolicyEffect, TeamPolicy};
use crate::domain::authority::testing::*;
use std::collections::BTreeSet;
use uuid::Uuid;

#[tokio::test]
async fn an_active_grant_allows_one_target_with_a_proof_bound_to_the_epoch() {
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

    let decision = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    let Decision::Allow(proof) = decision else {
        panic!("expected allow, got {decision:?}");
    };
    assert_eq!(proof.install(), I1);
    assert_eq!(proof.profile(), P1);
    assert_eq!(proof.target(), &task_t1());
    assert_eq!(proof.authority_epoch(), 1);
    assert!(proof.is_current(1, start() + TimeDelta::seconds(59)));
    assert!(!proof.is_current(1, start() + TimeDelta::seconds(60)));
    assert!(!proof.is_current(2, start()));
}

#[tokio::test]
async fn a_call_without_a_grant_is_denied_and_the_deny_is_audited() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());

    let decision = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    let Decision::Deny(denial) = decision else {
        panic!("expected deny");
    };
    assert_eq!(denial.code, DenyCode::PermissionDenied);
    let audit = world.with(|state| state.audit.clone());
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].decision, Some("deny"));
    assert_eq!(audit[0].result_code, Some("permission_denied"));
    assert_eq!(audit[0].install, Some(I1));
}

#[tokio::test]
async fn a_grant_outside_the_target_scope_does_not_serve_the_call() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::Entities {
                object: ObjectKind::Task,
                ids: BTreeSet::from(["t2".to_owned()]),
            },
        ));
        // A read grant never implies write, and a write grant never implies read.
        state.grants.push(standing_grant(
            Capability::TasksRead,
            Scope::Entities {
                object: ObjectKind::Task,
                ids: BTreeSet::from(["t1".to_owned()]),
            },
        ));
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
}

#[tokio::test]
async fn a_grant_of_profile_p1_never_serves_the_same_package_run_from_team_profile_p2() {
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
        // ann joins team T1, whose profile P2 holds the same package as install I2. The team install wins.
        state.user_teams.push((ann(), T1));
        state.installs.push(InstallView {
            id: I2,
            profile: P2,
            package: package(),
            version: "1.0.0".to_owned(),
            team: Some(T1),
            owner_user: None,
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

    let Decision::Deny(denial) = decision else {
        panic!("expected deny");
    };
    assert_eq!(denial.code, DenyCode::PermissionDenied);
    assert_eq!(world.with(|state| state.audit[0].install), Some(I2));
}

#[tokio::test]
async fn a_team_policy_deny_refuses_a_granted_call() {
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
        state.user_teams.push((ann(), T1));
        state.policies.push((
            T1,
            package(),
            TeamPolicy {
                effect: PolicyEffect::Deny,
                permission_ceiling: None,
            },
        ));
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
            code: DenyCode::PolicyDenied,
            ..
        })
    ));
}

#[tokio::test]
async fn a_policy_of_another_team_or_another_package_does_not_refuse() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let other_team = crate::domain::authority::ids::TeamId(Uuid::from_u128(0x99));
    world.with(|state| {
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::Entities {
                object: ObjectKind::Task,
                ids: BTreeSet::from(["t1".to_owned()]),
            },
        ));
        state.user_teams.push((ann(), T1));
        state.policies.push((
            other_team,
            package(),
            TeamPolicy {
                effect: PolicyEffect::Deny,
                permission_ceiling: None,
            },
        ));
        state.policies.push((
            T1,
            PackageId::parse("acme.other").expect("package id"),
            TeamPolicy {
                effect: PolicyEffect::Deny,
                permission_ceiling: None,
            },
        ));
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

    assert!(matches!(decision, Decision::Allow(_)));
}

#[tokio::test]
async fn lifting_a_team_ceiling_restores_access_on_the_next_call() {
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
    let broker = broker(&world, &clock);

    let capped = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();
    world.with(|state| state.policies.clear());
    let lifted = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    assert!(matches!(
        capped,
        Decision::Deny(Denial {
            code: DenyCode::PolicyDenied,
            ..
        })
    ));
    assert!(matches!(lifted, Decision::Allow(_)));
}

#[tokio::test]
async fn secrets_use_requires_secret_op_target_and_allowlisted_host() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.available.insert(Capability::SecretsUse);
        state.grants.push(standing_grant(
            Capability::SecretsUse,
            Scope::SecretOperation {
                secret_ref: "sec:gitlab:token".to_owned(),
                allowed_hosts: BTreeSet::from(["gitlab.example.com".to_owned()]),
                ports: BTreeSet::from([443]),
                operations: BTreeSet::from(["mr-list".to_owned()]),
            },
        ));
    });

    // Wrong target kind (non-SecretOp) is refused.
    let wrong_target = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::SecretsUse,
            &task_t1(),
        )
        .await
        .unwrap();
    assert!(matches!(
        wrong_target,
        Decision::Deny(Denial {
            code: DenyCode::PermissionDenied,
            ..
        })
    ));

    // Non-allowlisted host is refused.
    let wrong_host = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::SecretsUse,
            &Target::SecretOp {
                secret_ref: "sec:gitlab:token".to_owned(),
                host: "attacker.example.com".to_owned(),
                port: 443,
                operation: "mr-list".to_owned(),
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        wrong_host,
        Decision::Deny(Denial {
            code: DenyCode::PermissionDenied,
            ..
        })
    ));

    // Allowlisted host + matching secretRef + operation is admitted for the trusted server adapter.
    let ok = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::SecretsUse,
            &Target::SecretOp {
                secret_ref: "sec:gitlab:token".to_owned(),
                host: "gitlab.example.com".to_owned(),
                port: 443,
                operation: "mr-list".to_owned(),
            },
        )
        .await
        .unwrap();
    assert!(matches!(ok, Decision::Allow(_)));
}

#[tokio::test]
async fn a_disabled_install_answers_deactivated_and_a_tombstone_answers_not_installed() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let broker = broker(&world, &clock);

    // A temporary enable that ran out reads as off before the expiry job turns it back.
    world.with(|state| state.installs[0].expires_at = Some(start()));
    let ran_out = broker
        .decide(&ann_person(), &package(), Capability::TasksRead, &task_t1())
        .await
        .unwrap();
    assert!(matches!(
        ran_out,
        Decision::Deny(Denial {
            code: DenyCode::Deactivated,
            ..
        })
    ));
    world.with(|state| {
        state.installs[0].expires_at = None;
        state.installs[0].enabled = false;
    });
    let disabled = broker
        .decide(&ann_person(), &package(), Capability::TasksRead, &task_t1())
        .await
        .unwrap();
    world.with(|state| state.installs[0].removed = true);
    let removed = broker
        .decide(&ann_person(), &package(), Capability::TasksRead, &task_t1())
        .await
        .unwrap();

    assert!(matches!(
        disabled,
        Decision::Deny(Denial {
            code: DenyCode::Deactivated,
            ..
        })
    ));
    assert!(matches!(
        removed,
        Decision::Deny(Denial {
            code: DenyCode::NotInstalled,
            ..
        })
    ));
}

#[tokio::test]
async fn safe_mode_refuses_calls_background_tasks_and_proofs_already_issued() {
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
    let broker = broker(&world, &clock);
    let Decision::Allow(proof) = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap()
    else {
        panic!("expected allow before safe mode");
    };
    assert!(broker.is_current(&proof).await.unwrap());

    world.with(|state| state.safe_mode.push(ann()));
    assert!(!broker.is_current(&proof).await.unwrap());
    let call = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();
    assert!(matches!(call, Decision::Deny(_)));
    let task = broker
        .decide_background_task(I1, Capability::TasksWrite, &task_t1())
        .await
        .unwrap();
    assert!(matches!(task, Decision::Deny(_)));

    // Leaving restores the same install and grant.
    world.with(|state| state.safe_mode.clear());
    assert!(broker.is_current(&proof).await.unwrap());
}

#[tokio::test]
async fn a_package_never_exceeds_the_callers_own_rights_on_the_object() {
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
        state.rights_missing.push((ann(), task_t1()));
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
            code: DenyCode::Forbidden,
            ..
        })
    ));
}

#[tokio::test]
async fn a_once_grant_serves_its_own_operation_exactly_once() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let operation = OperationId(Uuid::from_u128(0x71));
    let mut grant = standing_grant(
        Capability::TasksWrite,
        Scope::Entities {
            object: ObjectKind::Task,
            ids: BTreeSet::from(["t1".to_owned()]),
        },
    );
    grant.validity = Validity::Once { operation };
    world.with(|state| state.grants.push(grant));
    let broker = broker(&world, &clock);
    let mut actor = ann_person();
    actor.operation = Some(operation);
    let mut other = ann_person();
    other.operation = Some(OperationId(Uuid::from_u128(0x72)));

    let wrong_operation = broker
        .decide(&other, &package(), Capability::TasksWrite, &task_t1())
        .await
        .unwrap();
    let first = broker
        .decide(&actor, &package(), Capability::TasksWrite, &task_t1())
        .await
        .unwrap();
    let second = broker
        .decide(&actor, &package(), Capability::TasksWrite, &task_t1())
        .await
        .unwrap();

    assert!(matches!(wrong_operation, Decision::Deny(_)));
    assert!(matches!(first, Decision::Allow(_)));
    assert!(matches!(
        second,
        Decision::Deny(Denial {
            code: DenyCode::PermissionDenied,
            ..
        })
    ));
}

#[tokio::test]
async fn every_deny_is_audited_and_one_allow_per_pair_per_hour() {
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
    let broker = broker(&world, &clock);
    let t2 = Target::Entity {
        object: ObjectKind::Task,
        id: "t2".to_owned(),
        project: None,
        team: None,
    };

    for _ in 0..3 {
        broker
            .decide(
                &ann_person(),
                &package(),
                Capability::TasksWrite,
                &task_t1(),
            )
            .await
            .unwrap();
        broker
            .decide(&ann_person(), &package(), Capability::TasksWrite, &t2)
            .await
            .unwrap();
    }
    clock.advance(TimeDelta::minutes(61));
    broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();

    let decisions: Vec<Option<&'static str>> =
        world.with(|state| state.audit.iter().map(|entry| entry.decision).collect());
    assert_eq!(
        decisions,
        vec![
            Some("allow"),
            Some("deny"),
            Some("deny"),
            Some("deny"),
            Some("allow"),
        ]
    );
}

#[tokio::test]
async fn an_unwritable_audit_journal_refuses_the_call() {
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
        state.audit_down = true;
    });

    let result = broker(&world, &clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await;

    assert_eq!(result, Err(AuthorityError::HostUnavailable));
}

#[tokio::test]
async fn a_program_caller_is_decided_on_the_same_rows_as_a_person() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let mut grant = standing_grant(
        Capability::TasksWrite,
        Scope::Entities {
            object: ObjectKind::Task,
            ids: BTreeSet::from(["t1".to_owned()]),
        },
    );
    grant.audience = Audience::OnlyGranter;
    world.with(|state| state.grants.push(grant));
    let program = Actor {
        user: ann(),
        kind: ActorKind::Program,
        session: Some(S2),
        operation: None,
    };

    let decision = broker(&world, &clock)
        .decide(&program, &package(), Capability::TasksWrite, &task_t1())
        .await
        .unwrap();

    assert!(matches!(decision, Decision::Allow(_)));
}

/// R2 security check: a revocation inside the 60 second proof window kills the old proof and stops the next
/// call, without waiting for the proof to expire.
#[tokio::test]
async fn a_revocation_inside_the_proof_window_stops_the_next_call_and_the_old_proof() {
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
    let broker = broker(&world, &clock);
    let Decision::Allow(proof) = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap()
    else {
        panic!("expected allow");
    };

    clock.advance(TimeDelta::seconds(5));
    world
        .revoke(
            OperationId(Uuid::now_v7()),
            I1,
            &[Capability::TasksWrite],
            &ann(),
            clock.now(),
        )
        .await
        .unwrap();

    // 5 s into a 60 s window: the old proof fails the effect-time check.
    assert!(!broker.is_current(&proof).await.unwrap());
    // The next call is decided again and refused with the revocation code.
    let next = broker
        .decide(
            &ann_person(),
            &package(),
            Capability::TasksWrite,
            &task_t1(),
        )
        .await
        .unwrap();
    let Decision::Deny(denial) = next else {
        panic!("expected deny after revocation, got {next:?}");
    };
    assert_eq!(denial.code, DenyCode::PermissionRevoked);
}

/// The answer to `tasks.write` on a task of `owner` under the scope a catalog release asks for.
async fn installed_scope(profile_team: Option<TeamId>, owner: Option<TeamId>) -> Option<DenyCode> {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.installs[0].team = profile_team;
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::INSTALLED_TEAM,
        ));
    });
    let target = Target::Entity {
        object: ObjectKind::Task,
        id: "t1".to_owned(),
        project: None,
        team: owner,
    };
    match broker(&world, &clock)
        .decide(&ann_person(), &package(), Capability::TasksWrite, &target)
        .await
        .unwrap()
    {
        Decision::Allow(_) => None,
        Decision::Deny(denial) => Some(denial.code),
    }
}

#[tokio::test]
async fn a_catalog_grant_covers_the_team_of_the_profile_it_is_installed_in() {
    let other = TeamId(Uuid::from_u128(0x32));
    assert_eq!(installed_scope(Some(T1), Some(T1)).await, None);
    assert_eq!(
        installed_scope(Some(T1), Some(other)).await,
        Some(DenyCode::PermissionDenied)
    );
    assert_eq!(
        installed_scope(Some(T1), None).await,
        Some(DenyCode::PermissionDenied)
    );
}

#[tokio::test]
async fn a_catalog_grant_in_a_personal_profile_covers_what_the_person_can_open() {
    assert_eq!(installed_scope(None, None).await, None);
    assert_eq!(installed_scope(None, Some(T1)).await, None);
}

#[tokio::test]
async fn a_catalog_grant_never_goes_beyond_the_callers_own_rights() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    world.with(|state| {
        state.grants.push(standing_grant(
            Capability::TasksWrite,
            Scope::INSTALLED_TEAM,
        ));
        state.rights_missing.push((ann(), task_t1()));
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
            code: DenyCode::Forbidden,
            ..
        })
    ));
}
