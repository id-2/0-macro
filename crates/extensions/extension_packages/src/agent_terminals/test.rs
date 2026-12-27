use super::*;
use crate::executor_adapters::ExecutorErrorCode;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

fn caller(profile: &str, user: &str, agent: &str) -> TerminalCaller {
    TerminalCaller {
        profile_id: profile.to_owned(),
        user_id: user.to_owned(),
        session_id: "sess-1".to_owned(),
        agent_id: agent.to_owned(),
        is_subagent: false,
        has_process_launch: true,
    }
}

#[test]
fn open_stream_take_over_and_stop() {
    let mut svc = AgentTerminalsService::new(TerminalConfig::default());
    let p1 = caller("P1", "alice", "agent-main");

    let opened = svc.terminal_open(&p1, Some("dev-loop"), 1_000).unwrap();
    assert_eq!(opened.status, TerminalStatus::Running);
    assert_eq!(opened.controller, TerminalController::Agent);

    // Agent starts a command emitting tick-1..tick-3.
    svc.terminal_send(
        &p1,
        &opened.terminal_id,
        "for i in 1 2 3; do echo tick-$i; done",
        &["tick-1", "tick-2", "tick-3"],
    )
    .unwrap();

    // Human observes live output in the session tab.
    let stream = svc
        .subscribe_stream("P1", "alice", &opened.terminal_id, "tab-1")
        .unwrap();
    assert!(stream.iter().any(|c| c.text.contains("tick-1")));
    assert!(stream.iter().any(|c| c.text.contains("tick-3")));

    // Human clicks Take control -> controller becomes User.
    let taken = svc
        .user_take_over("P1", "alice", &opened.terminal_id)
        .unwrap();
    assert_eq!(taken.controller, TerminalController::User);

    // Agent terminal_send now returns TAKEN_OVER, while terminal_read still works.
    assert_eq!(
        svc.terminal_send(&p1, &opened.terminal_id, "echo hijack", &[])
            .unwrap_err()
            .code,
        ExecutorErrorCode::TakenOver
    );
    let read_after_takeover = svc.terminal_read(&p1, &opened.terminal_id, 0).unwrap();
    assert!(!read_after_takeover.is_empty());

    // Human clicks Stop -> process group closed, stream unsubscribed.
    let stopped = svc
        .stop_and_close("P1", "alice", &opened.terminal_id)
        .unwrap();
    assert_eq!(stopped.status, TerminalStatus::Closed);
    assert_eq!(svc.active_subscriber_count(), 0);
}

#[test]
fn another_profile_and_foreign_user_cannot_see_stream() {
    let mut svc = AgentTerminalsService::new(TerminalConfig::default());
    let p1 = caller("P1", "alice", "agent-main");
    let p2_same_user = caller("P2", "alice", "agent-main");
    let foreign_user = caller("P1", "bob", "agent-main");

    let t = svc.terminal_open(&p1, Some("secret-term"), 1_000).unwrap();
    svc.terminal_send(&p1, &t.terminal_id, "echo private", &["PRIVATE_TOKEN=xyz"])
        .unwrap();

    // Both P2 (same user, different profile) and bob (foreign user) see empty lists.
    assert!(svc.terminal_list("P2", "alice").is_empty());
    assert!(svc.terminal_list("P1", "bob").is_empty());

    // Baseline error for a nonexistent random terminal id.
    let random_err = svc
        .subscribe_stream("P2", "alice", "term-does-not-exist", "sub-x")
        .unwrap_err();

    // P2 subscribing or reading T gets the EXACT same NotFound error as random_err, 0 bytes.
    assert_eq!(
        svc.subscribe_stream("P2", "alice", &t.terminal_id, "sub-p2")
            .unwrap_err(),
        random_err
    );
    assert_eq!(
        svc.terminal_read(&p2_same_user, &t.terminal_id, 0)
            .unwrap_err(),
        random_err
    );

    // Foreign user V subscribing or reading T also gets identical NotFound, 0 bytes.
    assert_eq!(
        svc.subscribe_stream("P1", "bob", &t.terminal_id, "sub-bob")
            .unwrap_err(),
        random_err
    );
    assert_eq!(
        svc.terminal_read(&foreign_user, &t.terminal_id, 0)
            .unwrap_err(),
        random_err
    );
    assert_eq!(svc.active_subscriber_count(), 0);

    // Subagent cannot open terminals.
    let mut sub = caller("P1", "alice", "subagent-1");
    sub.is_subagent = true;
    assert_eq!(
        svc.terminal_open(&sub, Some("sub"), 2_000)
            .unwrap_err()
            .code,
        ExecutorErrorCode::SubagentForbidden
    );
}

#[test]
fn disable_and_lease_expiry_close_all_terminals_and_streams() {
    let mut svc = AgentTerminalsService::new(TerminalConfig::default());
    let p1 = caller("P1", "alice", "agent-main");

    let t1 = svc.terminal_open(&p1, Some("t1"), 1_000).unwrap();
    let t2 = svc.terminal_open(&p1, Some("t2"), 1_000).unwrap();
    svc.subscribe_stream("P1", "alice", &t1.terminal_id, "s1")
        .unwrap();
    svc.subscribe_stream("P1", "alice", &t2.terminal_id, "s2")
        .unwrap();
    svc.save_preference("last-tab", &t1.terminal_id);
    assert_eq!(svc.open_lease_count(), 2);
    assert_eq!(svc.active_subscriber_count(), 2);

    // Disable closes both process groups and clears all stream subscriptions.
    svc.disable();
    assert_eq!(svc.open_lease_count(), 0);
    assert_eq!(svc.active_subscriber_count(), 0);
    assert!(
        svc.terminal_list("P1", "alice")
            .iter()
            .all(|s| s.status == TerminalStatus::Closed)
    );

    // Separate lease expiry test: executor disconnect past lease TTL closes terminal automatically.
    svc.enable();
    let t3 = svc.terminal_open(&p1, Some("t3"), 10_000).unwrap();
    svc.subscribe_stream("P1", "alice", &t3.terminal_id, "s3")
        .unwrap();
    assert_eq!(svc.sweep_expired_leases(10_000 + 60_001), 1);
    assert_eq!(svc.open_lease_count(), 0);
    assert_eq!(svc.active_subscriber_count(), 0);

    // delete_data wipes all instances and preferences.
    svc.delete_data();
    assert!(svc.terminal_list("P1", "alice").is_empty());
    assert_eq!(svc.preference("last-tab"), None);
}

#[test]
fn pty_contract_spawn_input_attach_resize_signal_and_stop() {
    let mut svc = AgentTerminalsService::new(TerminalConfig::default());
    let p1 = caller("P1", "alice", "agent-main");

    let (spawned, events) = svc
        .execute_pty_request(
            &p1,
            None,
            TerminalPtyRequest::Spawn {
                profile_id: "P1".to_owned(),
                cwd: ".".to_owned(),
                cols: 120,
                rows: 36,
            },
            1_000,
        )
        .unwrap();
    assert!(events.is_empty());
    let tid = match spawned {
        TerminalPtyResponse::Spawned {
            terminal_id,
            pid,
            shell,
        } => {
            assert!(pid > 0);
            assert_eq!(shell, "sh");
            terminal_id
        }
        other => panic!("expected Spawned, got {other:?}"),
    };

    let (ack, out_events) = svc
        .execute_pty_request(
            &p1,
            Some(&tid),
            TerminalPtyRequest::Input {
                profile_id: "P1".to_owned(),
                seq: 0,
                data_base64: BASE64.encode(b"echo ok\n"),
            },
            1_100,
        )
        .unwrap();
    assert_eq!(ack, TerminalPtyResponse::Ack);
    assert_eq!(out_events.len(), 1);

    let (attached, _) = svc
        .execute_pty_request(
            &p1,
            Some(&tid),
            TerminalPtyRequest::Attach {
                profile_id: "P1".to_owned(),
            },
            1_200,
        )
        .unwrap();
    match attached {
        TerminalPtyResponse::Attached {
            backlog_base64,
            alive,
            ..
        } => {
            assert!(alive);
            assert_eq!(BASE64.decode(backlog_base64).unwrap(), b"echo ok\n");
        }
        other => panic!("expected Attached, got {other:?}"),
    }

    let (resized, _) = svc
        .execute_pty_request(
            &p1,
            Some(&tid),
            TerminalPtyRequest::Resize {
                profile_id: "P1".to_owned(),
                cols: 160,
                rows: 40,
            },
            1_300,
        )
        .unwrap();
    assert_eq!(resized, TerminalPtyResponse::Ack);

    let (sig_ack, sig_events) = svc
        .execute_pty_request(
            &p1,
            Some(&tid),
            TerminalPtyRequest::Signal {
                profile_id: "P1".to_owned(),
                signal: TerminalSignalKind::Kill,
            },
            1_400,
        )
        .unwrap();
    assert_eq!(sig_ack, TerminalPtyResponse::Ack);
    assert_eq!(sig_events.len(), 1);
}
