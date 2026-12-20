use super::*;
use crate::domain::authority::capability::{Scope, Validity};
use crate::domain::authority::decide::Decision;
use crate::domain::authority::testing::*;
use uuid::Uuid;

const KEY: &str = "serve:https:8443";

async fn publish_proof(world: &Arc<World>, clock: &Arc<FakeClock>) -> Authorized {
    let mut grant = standing_grant(Capability::NetworkPublish, Scope::Machine { id: M1 });
    grant.validity = Validity::Until {
        at: start() + TimeDelta::hours(2),
    };
    world.with(|state| state.grants.push(grant));
    let decision = broker(world, clock)
        .decide(
            &ann_person(),
            &package(),
            Capability::NetworkPublish,
            &Target::Machine { id: M1 },
        )
        .await
        .unwrap();
    let Decision::Allow(proof) = decision else {
        panic!("expected allow, got {decision:?}");
    };
    *proof
}

fn request(operation: u128, session: Uuid) -> LeaseRequest {
    LeaseRequest {
        operation: OperationId(Uuid::from_u128(operation)),
        origin: LeaseOrigin {
            session: Some(session),
            task: None,
        },
        machine: M1,
        resource_kind: "network_publish".to_owned(),
        resource_key: KEY.to_owned(),
        cleanup: serde_json::json!({ "method": "serve_off", "port": 8443 }),
        lifetime: TimeDelta::minutes(10),
    }
}

fn ann_actor() -> Actor {
    ann_person()
}

#[test]
fn only_a_verified_event_reaches_active_and_terminal_states_have_no_exit() {
    let states = [
        LeaseState::Intent,
        LeaseState::Applying,
        LeaseState::Unverified,
        LeaseState::Active,
        LeaseState::Unknown,
        LeaseState::Stopping,
        LeaseState::Released,
        LeaseState::Expired,
        LeaseState::CleanupDue,
        LeaseState::Failed,
    ];
    let events = [
        LeaseEvent::ApplySent,
        LeaseEvent::ApplyRefused,
        LeaseEvent::Acked,
        LeaseEvent::AckDeadlinePassed,
        LeaseEvent::VerifyFailed,
        LeaseEvent::StopRequested,
        LeaseEvent::ExecutorUnreachable,
        LeaseEvent::CleanupVerified { deadline: true },
        LeaseEvent::CleanupVerified { deadline: false },
        LeaseEvent::InventoryPresent,
        LeaseEvent::InventoryAbsent,
    ];

    for state in states {
        for event in &events {
            let next = transition(state, event);
            if state != LeaseState::Active {
                assert_ne!(next, Some(LeaseState::Active), "{state:?} + {event:?}");
            }
            if state.is_terminal() {
                assert_eq!(next, None, "{state:?} + {event:?}");
            }
        }
        if state.is_terminal() {
            assert_eq!(transition(state, &LeaseEvent::Verified(Verified(()))), None);
        }
    }
}

#[tokio::test]
async fn a_lease_becomes_active_only_after_the_second_path_sees_its_instance() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);

    let opened = service.open(&proof, request(0x101, S1)).await.unwrap();
    let id = opened.row.id;
    service.apply_sent(id).await.unwrap();
    service.acknowledged(id).await.unwrap();
    let before_observed = world.lease(id).state;
    executor.publish(M1, KEY, id, opened.instance_key.unwrap());
    let verified = service.verify(id).await.unwrap();

    assert_eq!(opened.row.state, LeaseState::Intent);
    assert_eq!(opened.row.machine, M1);
    assert_eq!(before_observed, LeaseState::Unverified);
    assert_eq!(verified, LeaseState::Active);
    assert_eq!(
        world.audit_actions()[1..],
        ["lease_create", "lease_confirm"]
    );
}

#[tokio::test]
async fn a_proof_for_another_machine_or_lifetime_over_an_hour_or_a_revoked_epoch_opens_nothing() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);

    let mut other_machine = request(0x102, S1);
    other_machine.machine = HarnessId::new_from_uuid(Uuid::from_u128(0x42));
    let mut too_long = request(0x103, S1);
    too_long.lifetime = TimeDelta::seconds(3601);

    let wrong_machine = service.open(&proof, other_machine).await;
    let long = service.open(&proof, too_long).await;
    world.with(|state| state.installs[0].authority_epoch = 2);
    let after_revoke = service.open(&proof, request(0x104, S1)).await;

    assert_eq!(wrong_machine, Err(AuthorityError::PermissionDenied));
    assert_eq!(long, Err(AuthorityError::InvalidInput));
    assert_eq!(after_revoke, Err(AuthorityError::PermissionDenied));
    assert_eq!(world.with(|state| state.leases.len()), 0);
}

#[tokio::test]
async fn stopping_a_lease_releases_the_resource_and_frees_its_key() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);
    let opened = service.open(&proof, request(0x105, S1)).await.unwrap();
    let id = opened.row.id;
    service.apply_sent(id).await.unwrap();
    service.acknowledged(id).await.unwrap();
    executor.publish(M1, KEY, id, opened.instance_key.unwrap());
    service.verify(id).await.unwrap();

    let stopped = service.stop(&ann_actor(), id).await.unwrap();
    let reopened = service.open(&proof, request(0x106, S1)).await.unwrap();

    assert_eq!(stopped, LeaseState::Released);
    assert_eq!(executor.holder(M1, KEY), None);
    assert_ne!(reopened.row.id, id);
    assert_eq!(reopened.row.state, LeaseState::Intent);
}

#[tokio::test]
async fn the_sweep_expires_a_lease_at_its_deadline_and_not_before() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);
    let opened = service.open(&proof, request(0x107, S1)).await.unwrap();
    let id = opened.row.id;
    service.apply_sent(id).await.unwrap();
    service.acknowledged(id).await.unwrap();
    executor.publish(M1, KEY, id, opened.instance_key.unwrap());
    service.verify(id).await.unwrap();

    clock.advance(TimeDelta::seconds(599));
    service.sweep().await.unwrap();
    let before = world.lease(id).state;
    clock.advance(TimeDelta::seconds(1));
    service.sweep().await.unwrap();
    let after = world.lease(id);

    assert_eq!(before, LeaseState::Active);
    assert_eq!(after.state, LeaseState::Expired);
    assert_eq!(after.stop_reason, Some(StopReason::Deadline));
    assert_eq!(executor.holder(M1, KEY), None);
}

#[tokio::test]
async fn an_unreachable_executor_keeps_the_cleanup_obligation_until_it_returns_then_the_row_is_purged()
 {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);
    let opened = service.open(&proof, request(0x108, S1)).await.unwrap();
    let id = opened.row.id;
    service.apply_sent(id).await.unwrap();
    service.acknowledged(id).await.unwrap();
    executor.publish(M1, KEY, id, opened.instance_key.unwrap());
    service.verify(id).await.unwrap();

    *executor.partitioned.lock().unwrap() = true;
    clock.advance(TimeDelta::minutes(10));
    service.sweep().await.unwrap();
    let partitioned = world.lease(id).state;
    let fresh_proof = publish_proof(&world, &clock).await;
    let blocked = service.open(&fresh_proof, request(0x109, S2)).await;
    *executor.partitioned.lock().unwrap() = false;
    service.sweep().await.unwrap();
    let healed = world.lease(id).state;
    clock.advance(TimeDelta::days(30) + TimeDelta::seconds(1));
    service.sweep().await.unwrap();

    assert_eq!(partitioned, LeaseState::CleanupDue);
    assert_eq!(
        blocked,
        Err(AuthorityError::ResourceBusy { owner_is_you: true })
    );
    assert_eq!(healed, LeaseState::Expired);
    assert_eq!(executor.holder(M1, KEY), None);
    assert_eq!(world.with(|state| state.leases.len()), 0);
}

#[tokio::test]
async fn a_replaced_listener_on_the_same_port_moves_the_lease_to_unknown() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);
    let opened = service.open(&proof, request(0x10a, S1)).await.unwrap();
    let id = opened.row.id;
    service.apply_sent(id).await.unwrap();
    service.acknowledged(id).await.unwrap();
    executor.publish(M1, KEY, id, opened.instance_key.unwrap());
    service.verify(id).await.unwrap();

    // Another program now answers on 8443 with another instance key. "The port answers" proves nothing.
    executor.publish(M1, KEY, id, [9; 32]);
    let reverified = service.verify(id).await.unwrap();

    assert_eq!(reverified, LeaseState::Unknown);
}

#[tokio::test]
async fn removing_the_install_stops_its_leases_with_the_stored_cleanup_method() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);
    let opened = service.open(&proof, request(0x10b, S1)).await.unwrap();
    let id = opened.row.id;
    service.apply_sent(id).await.unwrap();
    service.acknowledged(id).await.unwrap();
    executor.publish(M1, KEY, id, opened.instance_key.unwrap());
    service.verify(id).await.unwrap();

    world.with(|state| state.installs[0].removed = true);
    let stopped = service.stop_install(I1).await.unwrap();

    assert_eq!(stopped, vec![id]);
    assert_eq!(world.lease(id).state, LeaseState::Released);
    assert_eq!(world.lease(id).stop_reason, Some(StopReason::Removed));
    assert_eq!(*executor.stops.lock().unwrap(), vec![id]);
}

/// Regression (A08 R5): `agent_preview` stops by session, so a delayed stop lands on whatever lease the session
/// holds now. Here stop is addressed by lease id: a late stop of L1 leaves L2 of the same owner and port active.
#[tokio::test]
async fn a_late_stop_of_l1_does_not_close_l2_of_the_same_owner_and_port() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);

    let first = service.open(&proof, request(0x201, S1)).await.unwrap();
    let l1 = first.row.id;
    service.apply_sent(l1).await.unwrap();
    service.acknowledged(l1).await.unwrap();
    executor.publish(M1, KEY, l1, first.instance_key.unwrap());
    service.verify(l1).await.unwrap();
    service.stop(&ann_actor(), l1).await.unwrap();

    let second = service.open(&proof, request(0x202, S1)).await.unwrap();
    let l2 = second.row.id;
    service.apply_sent(l2).await.unwrap();
    service.acknowledged(l2).await.unwrap();
    executor.publish(M1, KEY, l2, second.instance_key.unwrap());
    service.verify(l2).await.unwrap();

    // The delayed stop arrives at the host, at the store and at the executor.
    let host = service.stop(&ann_actor(), l1).await;
    let store = world
        .advance(
            l1,
            LeaseState::Stopping,
            LeaseState::Released,
            None,
            clock.now(),
        )
        .await
        .unwrap();
    let executor_answer = ExecutorChannel::stop(
        executor.as_ref(),
        M1,
        l1,
        &serde_json::json!({ "method": "serve_off", "port": 8443 }),
    )
    .await;

    assert_eq!(host, Err(AuthorityError::LeaseStale));
    assert!(!store);
    assert_eq!(executor_answer, ExecutorAnswer::Stale);
    assert_eq!(world.lease(l2).state, LeaseState::Active);
    assert_eq!(executor.holder(M1, KEY), Some(l2));
}

/// Regression (tailnet `share:${hostId}:${port}`): a second thread that exposes a port the first thread shares
/// must not receive the first thread's share. It gets `resource_busy`, no lease id, and keeps nothing that dies
/// with the first thread.
#[tokio::test]
async fn a_second_thread_cannot_share_the_first_threads_resource_key() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);

    let first = service.open(&proof, request(0x301, S1)).await.unwrap();
    let repeat = service.open(&proof, request(0x301, S1)).await.unwrap();
    let second_thread = service.open(&proof, request(0x302, S2)).await;
    let borrowed_operation = service.open(&proof, request(0x301, S2)).await;

    assert_eq!(repeat.row.id, first.row.id);
    assert_eq!(repeat.instance_key, None);
    assert_eq!(
        second_thread,
        Err(AuthorityError::ResourceBusy { owner_is_you: true })
    );
    assert_eq!(
        borrowed_operation,
        Err(AuthorityError::IdempotencyKeyReused)
    );
    assert_eq!(world.with(|state| state.leases.len()), 1);

    // When the first thread ends, the second opens its own lease with a new id.
    service.stop(&ann_actor(), first.row.id).await.unwrap();
    let own = service.open(&proof, request(0x303, S2)).await.unwrap();
    assert_ne!(own.row.id, first.row.id);
    assert_eq!(own.row.origin.session, Some(S2));
}

#[tokio::test]
async fn a_temporary_enable_caps_the_lease_and_refuses_one_after_it_ran_out() {
    let world = base_world();
    let clock = Arc::new(FakeClock::new());
    let executor = Arc::new(FakeExecutor::default());
    let proof = publish_proof(&world, &clock).await;
    let service = lease_service(&world, &executor, &clock);
    let ends = start() + TimeDelta::seconds(60);
    world.with(|state| state.installs[0].expires_at = Some(ends));

    let mut hour = request(0x120, S1);
    hour.lifetime = TimeDelta::seconds(3600);
    let opened = service.open(&proof, hour).await.unwrap();
    assert_eq!(opened.row.expires_at, ends);

    world.with(|state| state.installs[0].expires_at = Some(start()));
    let after = service.open(&proof, request(0x121, S2)).await;
    assert_eq!(after.err(), Some(AuthorityError::PermissionDenied));
}
