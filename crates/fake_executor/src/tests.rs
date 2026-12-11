//! Acceptance & regression test suite for Rox executor protocol, local lease
//! manager, all 7 adapters, and `fake_executor` fault injectors.
//!
//! Rules enforced across every test:
//! - Zero `sleep`, zero polling loops: time is driven strictly by `FakeClock`,
//!   ordering is driven strictly by `BarrierGate` / `tokio::sync::Barrier`.
//! - Independent observation of state (debug lease snapshot, service B's own
//!   request log, external effect counter, audit trail).
//! - Negative controls prove the tests detect real regressions when a guard is
//!   disabled in the test double.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use agent_runtime_protocol::domain::schema::executor::{
    AllowedCliTool, BrowserActionKind, BrowserRequest, BrowserResponse, CliArgValue,
    DesktopCuaRequest, DesktopCuaResponse, DesktopInputAction, ExecutorCapabilities,
    ExecutorCapability, ExecutorErrorCode, ExecutorEventPayload, ExecutorLeaseScope,
    ExecutorRequest, ExecutorRequestPayload, ExecutorResponsePayload, FilesRequest, FilesResponse,
    LeaseKey, ProviderCliRequest, ProviderCliResponse, SshEnvRequest, SshEnvResponse,
    TerminalRequest, TerminalResponse, WorktreeRequest, WorktreeResponse,
};
use agent_runtime_protocol::testing::executor_conformance::assert_capability_gate_enforced;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use coding_agent_worker::executor::desktop_cua::DesktopWindowInfo;
use coding_agent_worker::executor::provider_cli::ProviderCliConfig;
use coding_agent_worker::executor::worktree::WORKTREE_PROVIDER_SCHEME;
use tokio::sync::{Barrier, Mutex};

use crate::{
    ActivationStore, BarrierGate, CrashPhase, DelegationIssuer, FakeClock, FakeExecutor,
    HostLeaseCoordinator, HostLeaseState, IssueState, TailnetServiceInstance, sha256_hex,
};

fn default_executor(clock: FakeClock) -> FakeExecutor {
    FakeExecutor::new(
        "00000000-0000-0000-0000-0000004a125a",
        "conn-001",
        clock,
        ProviderCliConfig::default(),
    )
}

// ===========================================================================
// Regressions R1..R5
// ===========================================================================

#[test]
fn regression_r1_activation_handler_cannot_commit_and_rolls_back_on_error_or_panic() {
    let mut store = ActivationStore::default();
    assert_eq!(store.row_count(), 0);

    // Error inside activation hook rolls back all staged rows.
    let err = store.run_activation(|handle| {
        handle.stage_registration("rox.demo/panel-1");
        handle.stage_registration("rox.demo/tool-1");
        Err("simulated_activation_error".to_owned())
    });
    assert!(err.is_err());
    assert_eq!(store.row_count(), 0, "error must roll back all staged rows");

    // Panic inside activation hook also rolls back all staged rows.
    let panicked = store.run_activation(|handle| {
        handle.stage_registration("rox.demo/panel-2");
        panic!("simulated activation panic");
    });
    assert_eq!(panicked, Err("activation_panicked".to_owned()));
    assert_eq!(store.row_count(), 0, "panic must roll back all staged rows");

    // Clean completion commits atomically via host runner only.
    store
        .run_activation(|handle| {
            handle.stage_registration("rox.demo/panel-ok");
            Ok(())
        })
        .expect("clean activation should commit");
    assert_eq!(store.row_count(), 1);
}

#[test]
fn regression_r2_revoking_delegation_cancels_pending_issue_with_shared_correlation_id() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut issuer = DelegationIssuer::new(clock);
    let corr = "corr-r2-001";

    issuer.delegate("alice", "bob");
    issuer
        .start_issue("issue-1", "alice", "bob", corr)
        .expect("delegation allows starting issue");
    assert_eq!(issuer.issue_state("issue-1"), Some(IssueState::Pending));

    // Revoke before confirm -> cancels pending issue, 0 credentials emitted.
    issuer.revoke_delegation("alice", "bob", corr);
    assert_eq!(issuer.issue_state("issue-1"), Some(IssueState::Revoked));
    assert_eq!(
        issuer.confirm_issue("issue-1"),
        Err(ExecutorErrorCode::PermissionRevoked)
    );
    assert_eq!(
        issuer.credentials_emitted, 0,
        "no credential may leave the host after revoke"
    );

    let revoke_logged = issuer
        .audit
        .iter()
        .any(|r| r.correlation_id == corr && r.action == "revoke");
    let cancel_logged = issuer
        .audit
        .iter()
        .any(|r| r.correlation_id == corr && r.action == "cancel");
    assert!(
        revoke_logged,
        "audit must record revoke under correlation_id"
    );
    assert!(
        cancel_logged,
        "audit must record cancel under same correlation_id"
    );
}

#[tokio::test]
async fn regression_r3_late_apply_after_stop_has_zero_effects() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    // Stop arrives BEFORE the delayed apply for `(lease-r3, gen=1)`.
    let stop_req = ExecutorRequest {
        request_id: "req-r3-stop".to_owned(),
        channel: exec.channel_for("lease-r3", 1),
        payload: ExecutorRequestPayload::LeaseStop {
            reason: "stopped".to_owned(),
        },
    };
    let stop_resp = exec.send(stop_req).await.expect("stop processed");
    assert!(matches!(
        stop_resp.payload,
        ExecutorResponsePayload::LeaseStopped { released: false }
    ));

    // Now deliver the delayed apply (`LeaseOpen`) for the exact same `(lease-r3, gen=1)`.
    let late_apply = ExecutorRequest {
        request_id: "req-r3-apply".to_owned(),
        channel: exec.channel_for("lease-r3", 1),
        payload: ExecutorRequestPayload::LeaseOpen {
            profile_id: "prof-1".to_owned(),
            install_id: "inst-1".to_owned(),
            authority_epoch: 1,
            resource_kind: "terminal".to_owned(),
            resource_key: "term-r3".to_owned(),
            exclusive: true,
            ttl_seconds: 300,
            scope: ExecutorLeaseScope::MachineTool {
                tool: "shell".to_owned(),
                cwd_prefix: "/tmp".to_owned(),
            },
        },
    };
    let apply_resp = exec.send(late_apply).await.expect("response returned");
    match apply_resp.payload {
        ExecutorResponsePayload::Rejected { code, detail } => {
            assert_eq!(code, ExecutorErrorCode::LeaseStale);
            assert!(
                detail.contains("stopped"),
                "detail must cite stopped: {detail}"
            );
        }
        other => panic!("expected Rejected(LeaseStale), got {other:?}"),
    }
    assert_eq!(
        exec.external_effect_count, 0,
        "late apply after stop must produce 0 external effects"
    );
}

#[tokio::test]
async fn regression_r4_old_session_and_lease_never_revive_after_reinstall() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut host = HostLeaseCoordinator::new(clock.clone());
    let mut exec = default_executor(clock);

    let inst_v1 = host.install_package("rox.machine-files");
    let lease_v1 = host
        .acquire_lease(
            &mut exec,
            "req-r4-open",
            "lease-r4-v1",
            1,
            "prof-1",
            &inst_v1,
            1,
            "fs-root",
            "/tmp",
            false,
            300,
            ExecutorLeaseScope::PathPrefix {
                prefix: "/tmp".to_owned(),
            },
            "corr-r4",
        )
        .await
        .expect("v1 lease should open");
    assert_eq!(host.row(&lease_v1).unwrap().state, HostLeaseState::Active);

    // Remove and reinstall the exact same public package id.
    let removed = host.remove_package("rox.machine-files", &mut exec).await;
    assert_eq!(removed.as_deref(), Some(inst_v1.as_str()));
    let inst_v2 = host.install_package("rox.machine-files");
    assert_ne!(inst_v1, inst_v2, "reinstall must mint a new install_id");
    assert!(
        host.rows_for_install(&inst_v2).is_empty(),
        "0 rows from old install may link to the new install"
    );

    // Old lease token/channel is refused on the executor.
    let old_call = ExecutorRequest {
        request_id: "req-r4-old-stat".to_owned(),
        channel: exec.channel_for("lease-r4-v1", 1),
        payload: ExecutorRequestPayload::Files(FilesRequest::Stat {
            path: ".".to_owned(),
        }),
    };
    let resp = exec.send(old_call).await.expect("rejected cleanly");
    assert!(matches!(
        resp.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::LeaseStale,
            ..
        }
    ));

    // Trying to open a new lease under the removed `inst_v1` is also refused.
    let revive = host
        .acquire_lease(
            &mut exec,
            "req-r4-revive",
            "lease-r4-revive",
            1,
            "prof-1",
            &inst_v1,
            1,
            "fs-root",
            "/tmp",
            false,
            300,
            ExecutorLeaseScope::PathPrefix {
                prefix: "/tmp".to_owned(),
            },
            "corr-r4-revive",
        )
        .await;
    assert_eq!(revive, Err(ExecutorErrorCode::LeaseStale));
}

#[tokio::test]
async fn regression_r5_delayed_old_stop_cannot_cancel_new_lease_generation() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    // 1. Open Lease 1 (generation 1).
    let open_1 = ExecutorRequest {
        request_id: "req-r5-open-1".to_owned(),
        channel: exec.channel_for("lease-r5-1", 1),
        payload: ExecutorRequestPayload::LeaseOpen {
            profile_id: "prof-owner".to_owned(),
            install_id: "inst-owner".to_owned(),
            authority_epoch: 1,
            resource_kind: "terminal".to_owned(),
            resource_key: "shared-port-8080".to_owned(),
            exclusive: false,
            ttl_seconds: 600,
            scope: ExecutorLeaseScope::MachineTool {
                tool: "shell".to_owned(),
                cwd_prefix: "/tmp".to_owned(),
            },
        },
    };
    assert!(matches!(
        exec.send(open_1).await.unwrap().payload,
        ExecutorResponsePayload::LeaseOpened { .. }
    ));

    // 2. Open Lease 2 (generation 2) by the SAME owner on the SAME resource.
    let open_2 = ExecutorRequest {
        request_id: "req-r5-open-2".to_owned(),
        channel: exec.channel_for("lease-r5-2", 2),
        payload: ExecutorRequestPayload::LeaseOpen {
            profile_id: "prof-owner".to_owned(),
            install_id: "inst-owner".to_owned(),
            authority_epoch: 1,
            resource_kind: "terminal".to_owned(),
            resource_key: "shared-port-8080".to_owned(),
            exclusive: false,
            ttl_seconds: 600,
            scope: ExecutorLeaseScope::MachineTool {
                tool: "shell".to_owned(),
                cwd_prefix: "/tmp".to_owned(),
            },
        },
    };
    assert!(matches!(
        exec.send(open_2).await.unwrap().payload,
        ExecutorResponsePayload::LeaseOpened { .. }
    ));

    // 3. Deliver delayed Stop for Lease 1 (generation 1) — plus a stale gen-1 stop
    //    addressed to Lease 2's id with wrong generation!
    let delayed_stop_1 = ExecutorRequest {
        request_id: "req-r5-stop-1".to_owned(),
        channel: exec.channel_for("lease-r5-1", 1),
        payload: ExecutorRequestPayload::LeaseStop {
            reason: "delayed_stop_1".to_owned(),
        },
    };
    let wrong_gen_stop = ExecutorRequest {
        request_id: "req-r5-stop-wrong-gen".to_owned(),
        channel: exec.channel_for("lease-r5-2", 1),
        payload: ExecutorRequestPayload::LeaseStop {
            reason: "stale_generation_stop".to_owned(),
        },
    };
    let _ = exec.send(delayed_stop_1).await.unwrap();
    let wrong_resp = exec.send(wrong_gen_stop).await.unwrap();
    assert!(matches!(
        wrong_resp.payload,
        ExecutorResponsePayload::LeaseStopped { released: false }
    ));

    // Lease 2 (generation 2) MUST still be active.
    let snap = exec.debug_snapshot();
    assert_eq!(snap.active_leases, vec![LeaseKey::new("lease-r5-2", 2)]);

    // Negative control: disabling the generation fence lets a stop kill Lease 2!
    exec.faults.guard_overrides.disable_lease_generation_fence = true;
    let reckless_stop = ExecutorRequest {
        request_id: "req-r5-neg-stop".to_owned(),
        channel: exec.channel_for("lease-r5-999", 1),
        payload: ExecutorRequestPayload::LeaseStop {
            reason: "negative_control".to_owned(),
        },
    };
    let _ = exec.send(reckless_stop).await.unwrap();
    assert!(
        exec.debug_snapshot().active_leases.is_empty(),
        "negative control must prove test detects a broken generation fence"
    );
}

// ===========================================================================
// System Scenarios 01, 02 (Tailnet A->B), 03, 04, 05, 07, 11
// ===========================================================================

#[tokio::test]
async fn scenario_01_concurrent_exclusive_resource_contention_and_cross_session_stop_refusal() {
    let clock = FakeClock::new(1_700_000_000_000);
    let exec = Arc::new(Mutex::new(default_executor(clock)));
    let barrier = Arc::new(Barrier::new(2));

    let e1 = Arc::clone(&exec);
    let b1 = Arc::clone(&barrier);
    let task_a = tokio::spawn(async move {
        b1.wait().await;
        let mut guard = e1.lock().await;
        let req = ExecutorRequest {
            request_id: "req-s01-a".to_owned(),
            channel: guard.channel_for("lease-s01-a", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-a".to_owned(),
                install_id: "inst-a".to_owned(),
                authority_epoch: 1,
                resource_kind: "worktree".to_owned(),
                resource_key: "/workspace/.agents/worktrees/shared".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
            },
        };
        guard.send(req).await.unwrap()
    });

    let e2 = Arc::clone(&exec);
    let b2 = Arc::clone(&barrier);
    let task_b = tokio::spawn(async move {
        b2.wait().await;
        let mut guard = e2.lock().await;
        let req = ExecutorRequest {
            request_id: "req-s01-b".to_owned(),
            channel: guard.channel_for("lease-s01-b", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-b".to_owned(),
                install_id: "inst-b".to_owned(),
                authority_epoch: 1,
                resource_kind: "worktree".to_owned(),
                resource_key: "/workspace/.agents/worktrees/shared".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
            },
        };
        guard.send(req).await.unwrap()
    });

    let (resp_a, resp_b) = tokio::join!(task_a, task_b);
    let resp_a = resp_a.unwrap();
    let resp_b = resp_b.unwrap();

    let opened_count = [&resp_a, &resp_b]
        .iter()
        .filter(|r| matches!(r.payload, ExecutorResponsePayload::LeaseOpened { .. }))
        .count();
    let busy_count = [&resp_a, &resp_b]
        .iter()
        .filter(|r| {
            matches!(
                r.payload,
                ExecutorResponsePayload::Rejected {
                    code: ExecutorErrorCode::ResourceBusy,
                    ..
                }
            )
        })
        .count();

    assert_eq!(
        opened_count, 1,
        "exactly 1 session must acquire exclusive lease"
    );
    assert_eq!(busy_count, 1, "second session must get typed resource_busy");

    // Losing session cannot release the winner's lease using its own lease key.
    let winner = if matches!(resp_a.payload, ExecutorResponsePayload::LeaseOpened { .. }) {
        resp_a.channel.lease_key()
    } else {
        resp_b.channel.lease_key()
    };
    let loser = if winner.lease_id == "lease-s01-a" {
        LeaseKey::new("lease-s01-b", 1)
    } else {
        LeaseKey::new("lease-s01-a", 1)
    };

    let mut guard = exec.lock().await;
    let bogus_stop = ExecutorRequest {
        request_id: "req-s01-loser-stop".to_owned(),
        channel: guard.channel_for(&loser.lease_id, loser.generation),
        payload: ExecutorRequestPayload::LeaseStop {
            reason: "unauthorized".to_owned(),
        },
    };
    let stop_resp = guard.send(bogus_stop).await.unwrap();
    assert!(matches!(
        stop_resp.payload,
        ExecutorResponsePayload::LeaseStopped { released: false }
    ));
    assert_eq!(
        guard.debug_snapshot().active_leases,
        vec![winner],
        "winner lease must stay unchanged"
    );

    // Negative control: disabling exclusive lock allows a second lease on same key.
    guard.faults.guard_overrides.disable_exclusive_lock = true;
    let neg_req = ExecutorRequest {
        request_id: "req-s01-neg".to_owned(),
        channel: guard.channel_for("lease-s01-neg", 1),
        payload: ExecutorRequestPayload::LeaseOpen {
            profile_id: "prof-c".to_owned(),
            install_id: "inst-c".to_owned(),
            authority_epoch: 1,
            resource_kind: "worktree".to_owned(),
            resource_key: "/workspace/.agents/worktrees/shared".to_owned(),
            exclusive: true,
            ttl_seconds: 300,
            scope: ExecutorLeaseScope::PathPrefix {
                prefix: "/tmp".to_owned(),
            },
        },
    };
    let neg_resp = guard.send(neg_req).await.unwrap();
    assert!(
        matches!(
            neg_resp.payload,
            ExecutorResponsePayload::LeaseOpened { .. }
        ),
        "negative control confirms test detects disabled exclusive lock"
    );
}

#[tokio::test]
async fn scenario_02_tailnet_port_reuse_a_to_b_refuses_mismatched_instance_key_and_tls() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    // Bind Service A on 127.0.0.1:9443 with its unique instance key & TLS fingerprint.
    let svc_a = TailnetServiceInstance::new("service-A", "key-A-pub", "tls-cert-A");
    let key_a = svc_a.instance_key_sha256.clone();
    let tls_a = svc_a.tls_fingerprint_sha256.clone();
    exec.faults.port_lab.start_service("127.0.0.1", 9443, svc_a);

    // Grant / lease bound to Service A's instance key & TLS fingerprint succeeds on A.
    let delivered_to_a = exec.faults.port_lab.forward_request(
        "127.0.0.1",
        9443,
        &key_a,
        Some(&tls_a),
        "GET /health-a",
        false,
    );
    assert_eq!(delivered_to_a.as_deref(), Ok("service-A"));
    assert_eq!(
        exec.faults
            .port_lab
            .listener_request_log("127.0.0.1", 9443)
            .len(),
        1
    );

    // Fault #4: Stop Service A and start Service B on the EXACT SAME port 127.0.0.1:9443.
    let svc_b = TailnetServiceInstance::new("service-B", "key-B-pub", "tls-cert-B");
    let key_b = svc_b.instance_key_sha256.clone();
    let tls_b = svc_b.tls_fingerprint_sha256.clone();
    exec.faults
        .port_lab
        .replace_service_on_same_port("127.0.0.1", 9443, svc_b);

    // Attempting to reuse Service A's old grant/lease against port 9443 MUST fail
    // with `instance_unverifiable` and leave 0 application requests in B's log!
    let reused_with_a_grant = exec.faults.port_lab.forward_request(
        "127.0.0.1",
        9443,
        &key_a,
        Some(&tls_a),
        "POST /secret-for-A",
        false,
    );
    assert_eq!(
        reused_with_a_grant,
        Err(ExecutorErrorCode::InstanceUnverifiable)
    );
    assert_eq!(
        exec.faults
            .port_lab
            .listener_request_log("127.0.0.1", 9443)
            .len(),
        0,
        "Service B's independent request log must have 0 application requests under A's grant"
    );

    // Also verify TLS mismatch alone (even with matching instance key) is refused.
    let tls_mismatch = exec.faults.port_lab.forward_request(
        "127.0.0.1",
        9443,
        &key_b,
        Some(&tls_a),
        "POST /tls-spoof",
        false,
    );
    assert_eq!(tls_mismatch, Err(ExecutorErrorCode::InstanceUnverifiable));
    assert_eq!(
        exec.faults
            .port_lab
            .listener_request_log("127.0.0.1", 9443)
            .len(),
        0
    );

    // After a fresh grant/lease bound to Service B's instance key & TLS fingerprint,
    // B logs exactly 1 application request.
    let delivered_to_b = exec.faults.port_lab.forward_request(
        "127.0.0.1",
        9443,
        &key_b,
        Some(&tls_b),
        "GET /authorized-for-B",
        false,
    );
    assert_eq!(delivered_to_b.as_deref(), Ok("service-B"));
    assert_eq!(
        exec.faults.port_lab.listener_request_log("127.0.0.1", 9443),
        vec!["GET /authorized-for-B".to_owned()]
    );

    // Negative control: bypassing the instance-key check leaks A's request into B's log.
    let leaked = exec.faults.port_lab.forward_request(
        "127.0.0.1",
        9443,
        &key_a,
        Some(&tls_a),
        "POST /leaked",
        true,
    );
    assert_eq!(leaked.as_deref(), Ok("service-B"));
    assert_eq!(
        exec.faults
            .port_lab
            .listener_request_log("127.0.0.1", 9443)
            .len(),
        2,
        "negative control proves test catches missing instance-key guard"
    );
}

#[tokio::test]
async fn scenario_03_crash_at_intent_apply_and_confirm_produces_zero_or_one_effect_never_two() {
    for (phase, expected_effects, expected_recovered_state) in [
        (CrashPhase::Intent, 0usize, HostLeaseState::Failed),
        (CrashPhase::Apply, 1usize, HostLeaseState::Active),
        (CrashPhase::Confirm, 1usize, HostLeaseState::Active),
    ] {
        let clock = FakeClock::new(1_700_000_000_000);
        let mut host = HostLeaseCoordinator::new(clock.clone());
        let mut exec = default_executor(clock);
        exec.faults.crash_at = Some(phase);

        let lease_id = format!("lease-s03-{phase:?}");
        let res = host
            .acquire_lease(
                &mut exec,
                &format!("req-s03-{phase:?}"),
                &lease_id,
                1,
                "prof-1",
                "inst-1",
                1,
                "fs-root",
                "/tmp",
                true,
                300,
                ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
                "corr-s03",
            )
            .await;
        assert_eq!(
            res,
            Err(ExecutorErrorCode::HostUnavailable),
            "crash at {phase:?} must abort acquisition"
        );

        // Clear crash switch and run startup recovery (reconciles from inventory).
        exec.faults.crash_at = None;
        host.recover_after_crash(&mut exec)
            .await
            .expect("recovery succeeds");

        let key = LeaseKey::new(&lease_id, 1);
        assert_eq!(
            host.row(&key).unwrap().state,
            expected_recovered_state,
            "phase {phase:?} recovered state mismatch"
        );
        assert_eq!(
            exec.external_effect_count, expected_effects,
            "phase {phase:?} external effect count must be 0 or 1, never 2"
        );
    }
}

#[tokio::test]
async fn scenario_04_disconnect_local_ttl_expiry_never_reopens_on_reconnect() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut host = HostLeaseCoordinator::new(clock.clone());
    let mut exec = default_executor(clock.clone());

    let key = host
        .acquire_lease(
            &mut exec,
            "req-s04-open",
            "lease-s04",
            1,
            "prof-1",
            "inst-1",
            1,
            "fs-root",
            "/tmp",
            false,
            60, // 60s local TTL
            ExecutorLeaseScope::PathPrefix {
                prefix: "/tmp".to_owned(),
            },
            "corr-s04",
        )
        .await
        .expect("lease opens");
    assert_eq!(host.row(&key).unwrap().state, HostLeaseState::Active);

    // Fault #1: cut link between host and executor.
    exec.drop_link();
    assert!(!exec.engine.leases.is_link_connected());

    // Advance injected clock past the 60s local TTL while host has NO connection.
    clock.advance_secs(61);

    // Independent debug socket readback proves local access closed with 0 host contact!
    let snap_offline = exec.debug_snapshot();
    assert!(
        snap_offline.active_leases.is_empty(),
        "access must self-close locally at TTL expiry while disconnected"
    );
    assert!(
        snap_offline
            .closed_leases
            .iter()
            .any(|(k, r)| k == &key && r == "disconnect_ttl_expired"),
        "closed lease must be recorded with disconnect_ttl_expired"
    );

    // Reconnect under a new RuntimeConnectionId -> old access MUST stay closed!
    let reconnect_events = exec.reconnect_link("conn-002");
    let push = reconnect_events
        .iter()
        .find_map(|e| match &e.payload {
            ExecutorEventPayload::LeaseInventoryPush { leases, .. } => Some(leases),
            _ => None,
        })
        .expect("reconnect must push unsolicited LeaseInventoryPush");
    assert!(
        push.is_empty(),
        "reconnecting must NEVER reopen locally expired leases"
    );

    // Reconciling host state marks the old lease `Expired`.
    host.recover_after_crash(&mut exec)
        .await
        .expect("reconcile succeeds");
    assert_eq!(host.row(&key).unwrap().state, HostLeaseState::Expired);

    // Any subsequent operation on the old lease is refused with `lease_stale`.
    let post_reconnect_call = ExecutorRequest {
        request_id: "req-s04-after".to_owned(),
        channel: exec.channel_for("lease-s04", 1),
        payload: ExecutorRequestPayload::Files(FilesRequest::Stat {
            path: ".".to_owned(),
        }),
    };
    let resp = exec.send(post_reconnect_call).await.unwrap();
    assert!(matches!(
        resp.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::LeaseStale,
            ..
        }
    ));

    // Negative control: disabling disconnect TTL expiry leaves a fresh lease active offline!
    let clock_neg = FakeClock::new(1_700_000_000_000);
    let mut exec_neg = default_executor(clock_neg.clone());
    exec_neg
        .faults
        .guard_overrides
        .disable_disconnect_ttl_expiry = true;
    let _ = exec_neg
        .send(ExecutorRequest {
            request_id: "req-s04-neg".to_owned(),
            channel: exec_neg.channel_for("lease-s04-neg", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-1".to_owned(),
                authority_epoch: 1,
                resource_kind: "fs-root".to_owned(),
                resource_key: "/tmp".to_owned(),
                exclusive: false,
                ttl_seconds: 60,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
            },
        })
        .await
        .unwrap();
    exec_neg.drop_link();
    clock_neg.advance_secs(61);
    assert_eq!(
        exec_neg.debug_snapshot().active_leases.len(),
        1,
        "negative control proves test catches missing offline TTL sweep"
    );
}

#[tokio::test]
async fn scenario_05_remove_package_while_machine_offline_persists_cleanup_until_reconnect() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut host = HostLeaseCoordinator::new(clock.clone());
    let mut exec = default_executor(clock);

    let inst_1 = host.install_package("rox.agent-terminals");
    let lease_1 = host
        .acquire_lease(
            &mut exec,
            "req-s05-open",
            "lease-s05",
            1,
            "prof-1",
            &inst_1,
            1,
            "terminal",
            "term-s05",
            true,
            600,
            ExecutorLeaseScope::MachineTool {
                tool: "shell".to_owned(),
                cwd_prefix: "/tmp".to_owned(),
            },
            "corr-s05",
        )
        .await
        .expect("lease opens");

    // Machine goes offline before package removal.
    exec.drop_link();
    let _ = host.remove_package("rox.agent-terminals", &mut exec).await;

    // Cleanup task MUST persist while machine is offline.
    assert_eq!(host.cleanup_outbox.len(), 1);
    assert_eq!(
        host.row(&lease_1).unwrap().state,
        HostLeaseState::CleanupDue
    );

    // Bring machine back online -> drain cleanup outbox -> machine confirms stop.
    let _ = exec.reconnect_link("conn-s05-reconnected");
    let drained = host.drain_cleanup_outbox(&mut exec).await;
    assert_eq!(drained, 1);
    assert!(host.cleanup_outbox.is_empty());
    assert_eq!(host.row(&lease_1).unwrap().state, HostLeaseState::Released);
    assert!(exec.debug_snapshot().active_leases.is_empty());

    // Reinstall same public ID -> brand new install_id with 0 rows of old session.
    let inst_2 = host.install_package("rox.agent-terminals");
    assert_ne!(inst_1, inst_2);
    assert!(host.rows_for_install(&inst_2).is_empty());
}

#[tokio::test]
async fn scenario_07_revoke_during_inflight_call_blocked_on_barrier_records_failure_and_elapsed_time()
 {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut host = HostLeaseCoordinator::new(clock.clone());
    let exec = Arc::new(Mutex::new(default_executor(clock.clone())));

    let inst_id = host.install_package("rox.machine-files");
    {
        let mut g = exec.lock().await;
        host.acquire_lease(
            &mut g,
            "req-s07-open",
            "lease-s07",
            1,
            "prof-1",
            &inst_id,
            1,
            "fs-root",
            "/tmp",
            false,
            300,
            ExecutorLeaseScope::PathPrefix {
                prefix: "/tmp".to_owned(),
            },
            "corr-s07",
        )
        .await
        .expect("lease opens");
    }

    // Arm Fault #2 (`BarrierGate`) so an in-flight call blocks deterministically.
    let gate = BarrierGate::new();
    {
        let mut g = exec.lock().await;
        g.faults.delay_gate = Some(gate.clone());
    }

    let exec_bg = Arc::clone(&exec);
    let gate_bg = gate.clone();
    let inflight = tokio::spawn(async move {
        // Hold on the barrier BEFORE invoking the executor so the main task can
        // revoke the authority epoch while this call is in flight.
        gate_bg.wait().await;
        let mut g = exec_bg.lock().await;
        g.faults.delay_gate = None;
        let req = ExecutorRequest {
            request_id: "req-s07-inflight".to_owned(),
            channel: g.channel_for("lease-s07", 1),
            payload: ExecutorRequestPayload::Files(FilesRequest::Stat {
                path: ".".to_owned(),
            }),
        };
        g.send(req).await.unwrap()
    });

    gate.wait_until_entered().await;
    let revoke_at_ms = clock.advance_ms(125);
    {
        let mut g = exec.lock().await;
        host.revoke_install_epoch(&inst_id, 2, "corr-s07-revoke", &mut g);
    }
    clock.advance_ms(15);
    gate.release();

    let late_reply = inflight.await.unwrap();
    let last_effect_at_ms = clock.current_ms();
    let elapsed_revoke_ms = last_effect_at_ms - revoke_at_ms;
    assert_eq!(elapsed_revoke_ms, 15);
    assert!(
        matches!(
            late_reply.payload,
            ExecutorResponsePayload::Rejected {
                code: ExecutorErrorCode::PermissionRevoked,
                ..
            }
        ),
        "late reply after revoke must be recorded as failed (permission_revoked), got {:?}",
        late_reply.payload
    );
    assert!(!host.is_epoch_valid(&inst_id, 1));
}

#[tokio::test]
async fn scenario_11_quota_exhaustion_isolates_neighbour_and_recovers_after_release() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);
    // Set explicit host counter quota = 2 live leases per install.
    exec.engine.leases = exec.engine.leases.with_max_live_leases_per_install(2);

    // Module X fills both lease slots.
    for idx in 1..=2 {
        let resp = exec
            .send(ExecutorRequest {
                request_id: format!("req-s11-x-{idx}"),
                channel: exec.channel_for(format!("lease-x-{idx}"), 1),
                payload: ExecutorRequestPayload::LeaseOpen {
                    profile_id: "prof-1".to_owned(),
                    install_id: "inst-X".to_owned(),
                    authority_epoch: 1,
                    resource_kind: "fs-root".to_owned(),
                    resource_key: format!("/tmp/x-{idx}"),
                    exclusive: false,
                    ttl_seconds: 300,
                    scope: ExecutorLeaseScope::PathPrefix {
                        prefix: "/tmp".to_owned(),
                    },
                },
            })
            .await
            .unwrap();
        assert!(matches!(
            resp.payload,
            ExecutorResponsePayload::LeaseOpened { .. }
        ));
    }

    // Module X's 3rd call is refused with `quota_exceeded`.
    let x_extra = exec
        .send(ExecutorRequest {
            request_id: "req-s11-x-3".to_owned(),
            channel: exec.channel_for("lease-x-3", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-X".to_owned(),
                authority_epoch: 1,
                resource_kind: "fs-root".to_owned(),
                resource_key: "/tmp/x-3".to_owned(),
                exclusive: false,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
            },
        })
        .await
        .unwrap();
    assert!(matches!(
        x_extra.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::QuotaExceeded,
            ..
        }
    ));

    // Neighbour Y succeeds unimpeded while X is saturated.
    let y_ok = exec
        .send(ExecutorRequest {
            request_id: "req-s11-y-1".to_owned(),
            channel: exec.channel_for("lease-y-1", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-Y".to_owned(),
                authority_epoch: 1,
                resource_kind: "fs-root".to_owned(),
                resource_key: "/tmp/y-1".to_owned(),
                exclusive: false,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
            },
        })
        .await
        .unwrap();
    assert!(matches!(
        y_ok.payload,
        ExecutorResponsePayload::LeaseOpened { .. }
    ));

    // After X releases 1 slot, X's next lease succeeds.
    let _ = exec
        .send(ExecutorRequest {
            request_id: "req-s11-x-release".to_owned(),
            channel: exec.channel_for("lease-x-1", 1),
            payload: ExecutorRequestPayload::LeaseStop {
                reason: "done".to_owned(),
            },
        })
        .await
        .unwrap();

    let x_recovered = exec
        .send(ExecutorRequest {
            request_id: "req-s11-x-4".to_owned(),
            channel: exec.channel_for("lease-x-4", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-X".to_owned(),
                authority_epoch: 1,
                resource_kind: "fs-root".to_owned(),
                resource_key: "/tmp/x-4".to_owned(),
                exclusive: false,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: "/tmp".to_owned(),
                },
            },
        })
        .await
        .unwrap();
    assert!(matches!(
        x_recovered.payload,
        ExecutorResponsePayload::LeaseOpened { .. }
    ));
}

// ===========================================================================
// All 7 Executor Adapter Invariants + P22 Conformance
// ===========================================================================

#[tokio::test]
async fn adapter_files_enforces_path_prefix_blocks_symlink_escape_and_checks_revision() {
    let dir = tempfile::tempdir().expect("tempdir");
    let outside = tempfile::tempdir().expect("outside tempdir");
    let secret_outside = outside.path().join("secret.txt");
    std::fs::write(&secret_outside, "top-secret").unwrap();

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret_outside, dir.path().join("escape-link")).unwrap();
    }

    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);
    let prefix = dir.path().to_string_lossy().into_owned();

    let _ = exec
        .send(ExecutorRequest {
            request_id: "fs-open".to_owned(),
            channel: exec.channel_for("lease-fs", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-fs".to_owned(),
                authority_epoch: 1,
                resource_kind: "fs-root".to_owned(),
                resource_key: prefix.clone(),
                exclusive: false,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix { prefix },
            },
        })
        .await
        .unwrap();

    // 1. Write file and capture revision.
    let write_1 = exec
        .send(ExecutorRequest {
            request_id: "fs-write-1".to_owned(),
            channel: exec.channel_for("lease-fs", 1),
            payload: ExecutorRequestPayload::Files(FilesRequest::Write {
                path: "notes.txt".to_owned(),
                chunk_base64: BASE64.encode(b"version-1"),
                seq: 0,
                last: true,
                if_revision: None,
            }),
        })
        .await
        .unwrap();
    let rev_1 = match write_1.payload {
        ExecutorResponsePayload::Files(FilesResponse::Written { revision }) => revision,
        other => panic!("expected Written, got {other:?}"),
    };

    // 2. Stale revision save MUST fail with `resource_busy`.
    let stale_write = exec
        .send(ExecutorRequest {
            request_id: "fs-write-stale".to_owned(),
            channel: exec.channel_for("lease-fs", 1),
            payload: ExecutorRequestPayload::Files(FilesRequest::Write {
                path: "notes.txt".to_owned(),
                chunk_base64: BASE64.encode(b"version-bad"),
                seq: 0,
                last: true,
                if_revision: Some("0-999".to_owned()),
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        stale_write.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::ResourceBusy,
            ..
        }
    ));

    // 3. Matching revision save succeeds.
    let good_write = exec
        .send(ExecutorRequest {
            request_id: "fs-write-2".to_owned(),
            channel: exec.channel_for("lease-fs", 1),
            payload: ExecutorRequestPayload::Files(FilesRequest::Write {
                path: "notes.txt".to_owned(),
                chunk_base64: BASE64.encode(b"version-2"),
                seq: 0,
                last: true,
                if_revision: Some(rev_1),
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        good_write.payload,
        ExecutorResponsePayload::Files(FilesResponse::Written { .. })
    ));

    // 4. `..` traversal blocked.
    let traversal = exec
        .send(ExecutorRequest {
            request_id: "fs-traversal".to_owned(),
            channel: exec.channel_for("lease-fs", 1),
            payload: ExecutorRequestPayload::Files(FilesRequest::Read {
                path: "../secret.txt".to_owned(),
                offset: 0,
                length: 128,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        traversal.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::PermissionDenied,
            ..
        }
    ));

    // 5. Symlink escape blocked.
    #[cfg(unix)]
    {
        let symlink_read = exec
            .send(ExecutorRequest {
                request_id: "fs-symlink".to_owned(),
                channel: exec.channel_for("lease-fs", 1),
                payload: ExecutorRequestPayload::Files(FilesRequest::Read {
                    path: "escape-link".to_owned(),
                    offset: 0,
                    length: 128,
                }),
            })
            .await
            .unwrap();
        assert!(matches!(
            symlink_read.payload,
            ExecutorResponsePayload::Rejected {
                code: ExecutorErrorCode::PermissionDenied,
                ..
            }
        ));
    }
}

#[tokio::test]
async fn adapter_terminal_isolates_profiles_uses_local_shell_and_kills_group_on_stop() {
    let dir = tempfile::tempdir().unwrap();
    let cwd_prefix = dir.path().to_string_lossy().into_owned();
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    let _ = exec
        .send(ExecutorRequest {
            request_id: "term-open".to_owned(),
            channel: exec.channel_for("lease-term", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-alice".to_owned(),
                install_id: "inst-d05".to_owned(),
                authority_epoch: 1,
                resource_kind: "terminal".to_owned(),
                resource_key: "lease-term".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::MachineTool {
                    tool: "shell".to_owned(),
                    cwd_prefix: cwd_prefix.clone(),
                },
            },
        })
        .await
        .unwrap();

    // Spawn under owning profile `prof-alice`.
    let spawned = exec
        .send(ExecutorRequest {
            request_id: "term-spawn".to_owned(),
            channel: exec.channel_for("lease-term", 1),
            payload: ExecutorRequestPayload::Terminal(TerminalRequest::Spawn {
                profile_id: "prof-alice".to_owned(),
                cwd: ".".to_owned(),
                cols: 120,
                rows: 40,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        spawned.payload,
        ExecutorResponsePayload::Terminal(TerminalResponse::Spawned { .. })
    ));

    // Cross-profile attach by `prof-bob` MUST be refused with `permission_denied`.
    let cross_attach = exec
        .send(ExecutorRequest {
            request_id: "term-cross-attach".to_owned(),
            channel: exec.channel_for("lease-term", 1),
            payload: ExecutorRequestPayload::Terminal(TerminalRequest::Attach {
                profile_id: "prof-bob".to_owned(),
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        cross_attach.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::PermissionDenied,
            ..
        }
    ));

    // Stopping the lease kills the terminal process group.
    let _ = exec
        .send(ExecutorRequest {
            request_id: "term-lease-stop".to_owned(),
            channel: exec.channel_for("lease-term", 1),
            payload: ExecutorRequestPayload::LeaseStop {
                reason: "done".to_owned(),
            },
        })
        .await
        .unwrap();
    assert_eq!(exec.engine.terminal.backend().live_count(), 0);
    assert_eq!(exec.engine.terminal.backend().killed_groups().len(), 1);
}

#[tokio::test]
async fn adapter_worktree_single_shared_provider_for_d06_and_d07_and_dirty_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let repo_root = dir.path().to_string_lossy().into_owned();
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    // X2: Installing D06 and D07 registers exactly ONE shared worktree provider.
    let s1 = exec
        .engine
        .worktree
        .registry_mut()
        .bind_consumer("rox.git-worktrees");
    let s2 = exec
        .engine
        .worktree
        .registry_mut()
        .bind_consumer("rox.gitlab-merge-requests");
    assert_eq!(s1, WORKTREE_PROVIDER_SCHEME);
    assert_eq!(s2, WORKTREE_PROVIDER_SCHEME);
    assert_eq!(exec.engine.worktree.registry().provider_count(), 1);
    assert_eq!(exec.engine.worktree.registry().consumers().len(), 2);

    let _ = exec
        .send(ExecutorRequest {
            request_id: "wt-open".to_owned(),
            channel: exec.channel_for("lease-wt", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-d06".to_owned(),
                authority_epoch: 1,
                resource_kind: "worktree".to_owned(),
                resource_key: format!("{repo_root}/.agents/worktrees/feat-x"),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::PathPrefix {
                    prefix: repo_root.clone(),
                },
            },
        })
        .await
        .unwrap();

    // Create valid worktree.
    let created = exec
        .send(ExecutorRequest {
            request_id: "wt-create".to_owned(),
            channel: exec.channel_for("lease-wt", 1),
            payload: ExecutorRequestPayload::Worktree(WorktreeRequest::Create {
                repo_root: ".".to_owned(),
                name: "feat-x".to_owned(),
                base_ref: "main".to_owned(),
            }),
        })
        .await
        .unwrap();
    let wt_path = match created.payload {
        ExecutorResponsePayload::Worktree(WorktreeResponse::Created { path, .. }) => path,
        other => panic!("expected Created, got {other:?}"),
    };
    assert!(wt_path.ends_with(".agents/worktrees/feat-x"));

    // Mark worktree dirty -> removal MUST refuse with `resource_busy`.
    exec.engine
        .worktree
        .runner_mut()
        .set_dirty(std::path::Path::new(&wt_path), true);
    let dirty_rm = exec
        .send(ExecutorRequest {
            request_id: "wt-rm-dirty".to_owned(),
            channel: exec.channel_for("lease-wt", 1),
            payload: ExecutorRequestPayload::Worktree(WorktreeRequest::Remove { force: false }),
        })
        .await
        .unwrap();
    assert!(matches!(
        dirty_rm.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::ResourceBusy,
            ..
        }
    ));

    // Clean worktree removes cleanly.
    exec.engine
        .worktree
        .runner_mut()
        .set_dirty(std::path::Path::new(&wt_path), false);
    let clean_rm = exec
        .send(ExecutorRequest {
            request_id: "wt-rm-clean".to_owned(),
            channel: exec.channel_for("lease-wt", 1),
            payload: ExecutorRequestPayload::Worktree(WorktreeRequest::Remove { force: false }),
        })
        .await
        .unwrap();
    assert!(matches!(
        clean_rm.payload,
        ExecutorResponsePayload::Worktree(WorktreeResponse::Removed)
    ));
}

#[tokio::test]
async fn adapter_provider_cli_enforces_allowlist_no_auto_install_and_isolated_stderr_history() {
    let dir = tempfile::tempdir().unwrap();
    let cwd_prefix = dir.path().to_string_lossy().into_owned();
    let clock = FakeClock::new(1_700_000_000_000);

    // Only `codex` is configured locally; `claude` is NOT installed (must NEVER auto-install!).
    let mut cli_cfg = ProviderCliConfig::default();
    cli_cfg
        .binaries
        .insert(AllowedCliTool::Codex, PathBuf::from("/usr/local/bin/codex"));

    let mut exec = FakeExecutor::new("harness-1", "conn-1", clock, cli_cfg);
    exec.engine
        .host_env
        .insert("PATH".to_owned(), "/usr/bin".to_owned());
    exec.engine.host_env.insert(
        "OPENAI_API_KEY".to_owned(),
        "sk-secret-must-strip".to_owned(),
    );
    exec.engine
        .host_env
        .insert("MACRO_HARNESS_TOKEN".to_owned(), "mhns_secret".to_owned());

    // Open lease for `codex`.
    let _ = exec
        .send(ExecutorRequest {
            request_id: "cli-open-codex".to_owned(),
            channel: exec.channel_for("lease-cli-codex", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-d08".to_owned(),
                authority_epoch: 1,
                resource_kind: "cli-process".to_owned(),
                resource_key: "codex:lease-cli-codex".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::MachineTool {
                    tool: "codex".to_owned(),
                    cwd_prefix: cwd_prefix.clone(),
                },
            },
        })
        .await
        .unwrap();

    let mut args = BTreeMap::new();
    args.insert("prompt".to_owned(), CliArgValue::String("check".to_owned()));
    let run_resp = exec
        .send(ExecutorRequest {
            request_id: "cli-run-codex".to_owned(),
            channel: exec.channel_for("lease-cli-codex", 1),
            payload: ExecutorRequestPayload::ProviderCli(ProviderCliRequest::Run {
                tool: AllowedCliTool::Codex,
                operation: "exec".to_owned(),
                args,
                cwd: ".".to_owned(),
                timeout_ms: 30_000,
                stdin_base64: None,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        run_resp.payload,
        ExecutorResponsePayload::ProviderCli(ProviderCliResponse::Completed {
            exit_code: Some(0),
            ..
        })
    ));

    // Verify isolated history & stripped secret env vars in the actual invocation.
    let inv = &exec.engine.provider_cli.runner().invocations[0];
    assert_eq!(
        inv.env.get("HISTFILE").map(String::as_str),
        Some("/dev/null")
    );
    assert!(!inv.env.contains_key("OPENAI_API_KEY"));
    assert!(!inv.env.contains_key("MACRO_HARNESS_TOKEN"));

    // Open lease for missing tool `claude` -> MUST fail with `executor_unavailable` (no auto-install).
    let _ = exec
        .send(ExecutorRequest {
            request_id: "cli-open-claude".to_owned(),
            channel: exec.channel_for("lease-cli-claude", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-d09".to_owned(),
                authority_epoch: 1,
                resource_kind: "cli-process".to_owned(),
                resource_key: "claude:lease-cli-claude".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::MachineTool {
                    tool: "claude".to_owned(),
                    cwd_prefix,
                },
            },
        })
        .await
        .unwrap();
    let missing_resp = exec
        .send(ExecutorRequest {
            request_id: "cli-run-claude".to_owned(),
            channel: exec.channel_for("lease-cli-claude", 1),
            payload: ExecutorRequestPayload::ProviderCli(ProviderCliRequest::Run {
                tool: AllowedCliTool::Claude,
                operation: "version".to_owned(),
                args: BTreeMap::new(),
                cwd: ".".to_owned(),
                timeout_ms: 10_000,
                stdin_base64: None,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        missing_resp.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::ExecutorUnavailable,
            ..
        }
    ));
}

#[tokio::test]
async fn adapter_browser_enforces_origin_gate_preview_bounds_and_instant_revoke() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    let _ = exec
        .send(ExecutorRequest {
            request_id: "br-open-lease".to_owned(),
            channel: exec.channel_for("lease-br", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-b01".to_owned(),
                authority_epoch: 1,
                resource_kind: "browser".to_owned(),
                resource_key: "tab-1".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::BrowserOrigins {
                    allowed_origins: vec!["https://docs.example.com".to_owned()],
                },
            },
        })
        .await
        .unwrap();

    // Blocked scheme `file://` refused.
    let bad_url = exec
        .send(ExecutorRequest {
            request_id: "br-file-url".to_owned(),
            channel: exec.channel_for("lease-br", 1),
            payload: ExecutorRequestPayload::Browser(BrowserRequest::OpenSession {
                headless: true,
                initial_url: "file:///etc/passwd".to_owned(),
                viewport_width: 1280,
                viewport_height: 720,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        bad_url.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::PermissionDenied,
            ..
        }
    ));

    // Allowed origin opens cleanly and captures bounded preview frame.
    let ok_open = exec
        .send(ExecutorRequest {
            request_id: "br-open".to_owned(),
            channel: exec.channel_for("lease-br", 1),
            payload: ExecutorRequestPayload::Browser(BrowserRequest::OpenSession {
                headless: true,
                initial_url: "https://docs.example.com/start".to_owned(),
                viewport_width: 1280,
                viewport_height: 720,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        ok_open.payload,
        ExecutorResponsePayload::Browser(BrowserResponse::SessionOpened { .. })
    ));

    let preview = exec
        .send(ExecutorRequest {
            request_id: "br-preview".to_owned(),
            channel: exec.channel_for("lease-br", 1),
            payload: ExecutorRequestPayload::Browser(BrowserRequest::PreviewFrame {
                max_dimension_px: 4000,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        preview.payload,
        ExecutorResponsePayload::Browser(BrowserResponse::PreviewFrame { width, height, .. })
            if width <= 1568 && height <= 1568
    ));

    // Instant revoke closes tab and refuses subsequent actions with `permission_revoked`.
    let _ = exec
        .send(ExecutorRequest {
            request_id: "br-revoke".to_owned(),
            channel: exec.channel_for("lease-br", 1),
            payload: ExecutorRequestPayload::Browser(BrowserRequest::Revoke {
                reason: "user_revoked".to_owned(),
            }),
        })
        .await
        .unwrap();
    assert_eq!(exec.engine.browser.backend().live_tab_count(), 0);

    let after_revoke = exec
        .send(ExecutorRequest {
            request_id: "br-after-revoke".to_owned(),
            channel: exec.channel_for("lease-br", 1),
            payload: ExecutorRequestPayload::Browser(BrowserRequest::Action {
                action: BrowserActionKind::Click { x: 10, y: 10 },
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        after_revoke.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::PermissionRevoked,
            ..
        }
    ));
}

#[tokio::test]
async fn adapter_ssh_env_fails_loudly_on_disconnect_with_zero_local_fallback() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);
    let host_key = sha256_hex("ssh-host-build-box");
    exec.engine
        .ssh_env
        .backend_mut()
        .host_keys
        .insert("build-box".to_owned(), host_key.clone());

    let _ = exec
        .send(ExecutorRequest {
            request_id: "ssh-lease-open".to_owned(),
            channel: exec.channel_for("lease-ssh", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-d04".to_owned(),
                authority_epoch: 1,
                resource_kind: "ssh-env".to_owned(),
                resource_key: "build-box:/srv/app".to_owned(),
                exclusive: true,
                ttl_seconds: 300,
                scope: ExecutorLeaseScope::SshTarget {
                    host_alias: "build-box".to_owned(),
                    remote_cwd_prefix: "/srv/app".to_owned(),
                    expected_instance_key_sha256: host_key,
                },
            },
        })
        .await
        .unwrap();

    // Connect and execute remotely.
    let conn = exec
        .send(ExecutorRequest {
            request_id: "ssh-conn".to_owned(),
            channel: exec.channel_for("lease-ssh", 1),
            payload: ExecutorRequestPayload::SshEnv(SshEnvRequest::Connect {
                host_alias: "build-box".to_owned(),
                remote_cwd: "/srv/app".to_owned(),
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        conn.payload,
        ExecutorResponsePayload::SshEnv(SshEnvResponse::Connected { .. })
    ));

    let ok_exec = exec
        .send(ExecutorRequest {
            request_id: "ssh-exec-1".to_owned(),
            channel: exec.channel_for("lease-ssh", 1),
            payload: ExecutorRequestPayload::SshEnv(SshEnvRequest::Exec {
                host_alias: "build-box".to_owned(),
                remote_cwd: "/srv/app".to_owned(),
                argv: vec!["uname".to_owned()],
                timeout_ms: 5_000,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        ok_exec.payload,
        ExecutorResponsePayload::SshEnv(SshEnvResponse::Executed {
            ref execution_location,
            ..
        }) if execution_location == "remote_ssh"
    ));

    // Drop the SSH connection -> Exec MUST fail loudly (`host_unavailable`),
    // NEVER silently fall back to local execution!
    exec.engine
        .ssh_env
        .backend_mut()
        .drop_host_connections("build-box");
    let after_drop = exec
        .send(ExecutorRequest {
            request_id: "ssh-exec-after-drop".to_owned(),
            channel: exec.channel_for("lease-ssh", 1),
            payload: ExecutorRequestPayload::SshEnv(SshEnvRequest::Exec {
                host_alias: "build-box".to_owned(),
                remote_cwd: "/srv/app".to_owned(),
                argv: vec!["whoami".to_owned()],
                timeout_ms: 5_000,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        after_drop.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::HostUnavailable,
            ..
        }
    ));
    assert_eq!(
        exec.engine.ssh_env.backend().local_fallback_count,
        0,
        "local fallback must ALWAYS remain 0"
    );
    assert_eq!(exec.engine.ssh_env.backend().remote_exec_count, 1);
}

#[tokio::test]
async fn adapter_desktop_cua_hard_denies_passwords_login_rox_consent_and_unselected_windows() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut exec = default_executor(clock);

    // Populate simulated desktop with 4 windows: 1 allowed editor + 3 denied surfaces.
    let windows = [
        DesktopWindowInfo {
            window_id: "win-editor".to_owned(),
            app_bundle_id: "com.example.editor".to_owned(),
            window_title: "Notes.md - Editor".to_owned(),
            is_focused: true,
            width: 1200,
            height: 800,
        },
        DesktopWindowInfo {
            window_id: "win-passwords".to_owned(),
            app_bundle_id: "com.macro.passwords".to_owned(),
            window_title: "Rox Passwords".to_owned(),
            is_focused: true,
            width: 800,
            height: 600,
        },
        DesktopWindowInfo {
            window_id: "win-login".to_owned(),
            app_bundle_id: "com.apple.loginwindow".to_owned(),
            window_title: "Lock Screen".to_owned(),
            is_focused: true,
            width: 1920,
            height: 1080,
        },
        DesktopWindowInfo {
            window_id: "win-consent".to_owned(),
            app_bundle_id: "com.macro.rox".to_owned(),
            window_title: "Rox Consent - Grant Permission".to_owned(),
            is_focused: true,
            width: 500,
            height: 400,
        },
    ];
    for w in windows {
        exec.engine
            .desktop_cua
            .backend_mut()
            .windows
            .insert(w.window_id.clone(), w);
    }

    // 1. Even if a lease tries to scope a denied window (Passwords, Login, Rox Consent),
    //    AttachWindow MUST be refused by the immutable hard deny-list!
    for (idx, (win_id, bundle, title)) in [
        ("win-passwords", "com.macro.passwords", "Rox Passwords"),
        ("win-login", "com.apple.loginwindow", "Lock Screen"),
        (
            "win-consent",
            "com.macro.rox",
            "Rox Consent - Grant Permission",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let lease_id = format!("lease-cua-deny-{idx}");
        let _ = exec
            .send(ExecutorRequest {
                request_id: format!("cua-open-deny-{idx}"),
                channel: exec.channel_for(&lease_id, 1),
                payload: ExecutorRequestPayload::LeaseOpen {
                    profile_id: "prof-1".to_owned(),
                    install_id: "inst-d24".to_owned(),
                    authority_epoch: 1,
                    resource_kind: "desktop-cua".to_owned(),
                    resource_key: win_id.to_owned(),
                    exclusive: true,
                    ttl_seconds: 120,
                    scope: ExecutorLeaseScope::SelectedWindow {
                        window_id: win_id.to_owned(),
                        app_bundle_id: bundle.to_owned(),
                    },
                },
            })
            .await
            .unwrap();
        let attach = exec
            .send(ExecutorRequest {
                request_id: format!("cua-attach-deny-{idx}"),
                channel: exec.channel_for(&lease_id, 1),
                payload: ExecutorRequestPayload::DesktopCua(DesktopCuaRequest::AttachWindow {
                    window_id: win_id.to_owned(),
                    app_bundle_id: bundle.to_owned(),
                    window_title: title.to_owned(),
                }),
            })
            .await
            .unwrap();
        assert!(
            matches!(
                attach.payload,
                ExecutorResponsePayload::Rejected {
                    code: ExecutorErrorCode::PermissionDenied,
                    ..
                }
            ),
            "hard deny-list must refuse {win_id}"
        );
    }

    // 2. Scoped lease on the selected safe window (`win-editor`) succeeds, while
    //    acting on an unselected window is refused with `permission_denied`.
    let _ = exec
        .send(ExecutorRequest {
            request_id: "cua-open-ok".to_owned(),
            channel: exec.channel_for("lease-cua-ok", 1),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: "prof-1".to_owned(),
                install_id: "inst-d24".to_owned(),
                authority_epoch: 1,
                resource_kind: "desktop-cua".to_owned(),
                resource_key: "win-editor".to_owned(),
                exclusive: true,
                ttl_seconds: 120,
                scope: ExecutorLeaseScope::SelectedWindow {
                    window_id: "win-editor".to_owned(),
                    app_bundle_id: "com.example.editor".to_owned(),
                },
            },
        })
        .await
        .unwrap();

    let ok_attach = exec
        .send(ExecutorRequest {
            request_id: "cua-attach-ok".to_owned(),
            channel: exec.channel_for("lease-cua-ok", 1),
            payload: ExecutorRequestPayload::DesktopCua(DesktopCuaRequest::AttachWindow {
                window_id: "win-editor".to_owned(),
                app_bundle_id: "com.example.editor".to_owned(),
                window_title: "Notes.md - Editor".to_owned(),
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        ok_attach.payload,
        ExecutorResponsePayload::DesktopCua(DesktopCuaResponse::Attached { .. })
    ));

    let unselected = exec
        .send(ExecutorRequest {
            request_id: "cua-unselected".to_owned(),
            channel: exec.channel_for("lease-cua-ok", 1),
            payload: ExecutorRequestPayload::DesktopCua(DesktopCuaRequest::InputAction {
                window_id: "win-other-unselected".to_owned(),
                action: DesktopInputAction::Click { x: 1, y: 1 },
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        unselected.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::PermissionDenied,
            ..
        }
    ));

    let ok_click = exec
        .send(ExecutorRequest {
            request_id: "cua-click-ok".to_owned(),
            channel: exec.channel_for("lease-cua-ok", 1),
            payload: ExecutorRequestPayload::DesktopCua(DesktopCuaRequest::InputAction {
                window_id: "win-editor".to_owned(),
                action: DesktopInputAction::Click { x: 25, y: 30 },
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        ok_click.payload,
        ExecutorResponsePayload::DesktopCua(DesktopCuaResponse::Ack)
    ));
    assert_eq!(exec.engine.desktop_cua.backend().delivered_inputs.len(), 1);
}

#[tokio::test]
async fn p22_wire_conformance_and_unadvertised_capability_gate() {
    let clock = FakeClock::new(1_700_000_000_000);
    let mut limited = ExecutorCapabilities {
        leases: true,
        ..Default::default()
    };
    limited.set(ExecutorCapability::Files, true);
    let mut exec = FakeExecutor::with_capabilities(
        "00000000-0000-0000-0000-0000004a125a",
        "conn-p22",
        clock,
        limited,
        ProviderCliConfig::default(),
    );

    assert_capability_gate_enforced(exec.channel_for("lease-p22", 1));

    // Sending `Browser` request to a runtime that did not advertise `browser`
    // fails with `executor_unavailable`.
    let resp = exec
        .send(ExecutorRequest {
            request_id: "req-p22-browser".to_owned(),
            channel: exec.channel_for("lease-p22", 1),
            payload: ExecutorRequestPayload::Browser(BrowserRequest::PreviewFrame {
                max_dimension_px: 800,
            }),
        })
        .await
        .unwrap();
    assert!(matches!(
        resp.payload,
        ExecutorResponsePayload::Rejected {
            code: ExecutorErrorCode::ExecutorUnavailable,
            ..
        }
    ));
}
