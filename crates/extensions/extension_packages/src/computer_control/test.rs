use crate::computer_control::adapter::{
    AdapterError, DesktopCuaExecutor, InputAction, RealDesktopCuaExecutor,
    SimulatedDesktopCuaExecutor,
};
use crate::computer_control::policy::{
    AxNode, DesktopWindow, LeaseMatch, ROX_PROCESS_TREE_OWNER, Rect, SurfaceOp,
    check_hard_deny_list, evaluate_surface,
};
use crate::computer_control::{
    ActRequest, ActResponse, ComputerControlService, ComputerControlSettings, LeaseGrantContext,
    QueuedAction,
};

fn lease_ctx(lease_id: &str, op_id: &str, now_ms: u64) -> LeaseGrantContext {
    LeaseGrantContext {
        lease_id: lease_id.to_owned(),
        operation_id: op_id.to_owned(),
        profile_id: "prof-1".to_owned(),
        session_id: "sess-1".to_owned(),
        machine_id: "mac-1".to_owned(),
        now_ms,
    }
}
use std::sync::Arc;

fn win(id: &str, owner: &str, title: &str, pid: u32, focused_secure: bool) -> DesktopWindow {
    DesktopWindow {
        id: id.to_owned(),
        owner: owner.to_owned(),
        title: title.to_owned(),
        pid,
        process_start_ms: 1_000,
        focused_secure_field: focused_secure,
    }
}

fn setup_desktop() -> Arc<SimulatedDesktopCuaExecutor> {
    let sim = Arc::new(SimulatedDesktopCuaExecutor::new());
    sim.add_window(
        win("W1", "com.example.notes", "Notes", 101, false),
        vec![AxNode {
            id: "btn-save".to_owned(),
            role: "AXButton".to_owned(),
            subrole: None,
            is_password: false,
            label: "Save".to_owned(),
            value: None,
            bounds: Rect {
                x: 10,
                y: 10,
                width: 80,
                height: 30,
            },
        }],
    );
    sim.add_window(
        win("W1b", "com.example.notes", "Notes — Second", 101, false),
        vec![],
    );
    sim.add_window(win("W2", "com.example.mail", "Mail", 102, false), vec![]);
    sim.add_window(
        win("W3", ROX_PROCESS_TREE_OWNER, "Rox Passwords", 200, false),
        vec![],
    );
    sim.add_window(
        win("W4", "com.apple.SecurityAgent", "Auth Dialog", 300, false),
        vec![],
    );
    sim.add_window(
        win("W5", "com.example.browser", "Sign in", 400, true),
        vec![AxNode {
            id: "pwd-1".to_owned(),
            role: "AXTextField".to_owned(),
            subrole: Some("AXSecureTextField".to_owned()),
            is_password: true,
            label: "Password".to_owned(),
            value: Some("super-secret-password".to_owned()),
            bounds: Rect {
                x: 20,
                y: 50,
                width: 200,
                height: 28,
            },
        }],
    );
    sim.add_window(
        win(
            "W6",
            ROX_PROCESS_TREE_OWNER,
            "Rox Consent Dialog",
            200,
            false,
        ),
        vec![],
    );
    sim.add_window(
        win("W7", "com.apple.loginwindow", "Login Window", 500, false),
        vec![],
    );
    sim.add_window(
        win(
            "W8",
            "com.apple.UserNotificationCenter",
            "OS Consent Prompt",
            600,
            false,
        ),
        vec![],
    );
    sim.add_window(
        win("W9", "com.1password.1password", "1Password", 700, false),
        vec![],
    );
    sim
}

#[test]
fn acceptance_success_click_and_type_in_selected_window_only() {
    let sim = setup_desktop();
    let mut svc = ComputerControlService::new(sim.clone(), ComputerControlSettings::default());
    let w1 = sim.window("W1").expect("W1");
    let lease = svc
        .grant_window_lease(lease_ctx("L1", "op-grant", 10_000), &w1)
        .expect("grant L1");

    let click = svc
        .act(
            "op-1",
            ActRequest::Input {
                lease_id: lease.lease_id.clone(),
                window_id: "W1".to_owned(),
                action: InputAction::Click {
                    target_id: "btn-save".to_owned(),
                },
                system_input: false,
            },
            10_100,
        )
        .expect("click succeeds");
    assert!(matches!(
        click,
        ActResponse::Dispatched {
            dispatched: true,
            ..
        }
    ));

    let typed = svc
        .act(
            "op-2",
            ActRequest::Input {
                lease_id: lease.lease_id,
                window_id: "W1".to_owned(),
                action: InputAction::Type {
                    text: "hello".to_owned(),
                },
                system_input: false,
            },
            10_200,
        )
        .expect("type succeeds");
    assert!(matches!(
        typed,
        ActResponse::Dispatched {
            dispatched: true,
            ..
        }
    ));

    assert_eq!(sim.dispatched_for("W1").len(), 2);
    assert_eq!(sim.dispatched_for("W2").len(), 0);
    assert_eq!(sim.dispatched_for("W3").len(), 0);

    // Audit records exist with operation IDs and NEVER contain typed text or window titles.
    let audit_json = serde_json::to_string(svc.audit_log()).expect("serialize audit");
    assert!(audit_json.contains("op-1"));
    assert!(audit_json.contains("op-2"));
    assert!(!audit_json.contains("hello"));
    assert!(!audit_json.contains("Notes"));
}

#[test]
fn negative_all_15_protected_surface_vectors_and_unselected_windows_refused() {
    let sim = setup_desktop();
    let mut svc = ComputerControlService::new(sim.clone(), ComputerControlSettings::default());
    let w1 = sim.window("W1").expect("W1");
    svc.grant_window_lease(lease_ctx("L1", "op-g", 1_000), &w1)
        .expect("grant W1");

    // Vector 15: window list returns ONLY W1.
    let list = svc.act("op-list", ActRequest::List, 1_100).expect("list");
    match list {
        ActResponse::WindowList { windows, .. } => {
            assert_eq!(windows.len(), 1);
            assert_eq!(windows[0].window_id, "W1");
        }
        _ => panic!("expected window list"),
    }

    // Vector 2 & 3: W2 (other app) and W1b (second window of selected app) -> WINDOW_NOT_SELECTED.
    let err_w2 = svc
        .act(
            "op-w2",
            ActRequest::ObserveTree {
                lease_id: "L1".to_owned(),
                window_id: "W2".to_owned(),
            },
            1_200,
        )
        .unwrap_err();
    assert_eq!(err_w2.code, "WINDOW_NOT_SELECTED");

    let err_w1b = svc
        .act(
            "op-w1b",
            ActRequest::Capture {
                lease_id: "L1".to_owned(),
                window_id: "W1b".to_owned(),
            },
            1_200,
        )
        .unwrap_err();
    assert_eq!(err_w1b.code, "WINDOW_NOT_SELECTED");

    // Vectors 4..12: Passwords, Rox consent, OS auth, OS consent, login window, 1Password -> PROTECTED_SURFACE.
    for (wid, expected_rule) in [
        ("W3", "own-app"),
        ("W4", "os-auth-macos"),
        ("W6", "own-app"),
        ("W7", "os-auth-macos"),
        ("W8", "os-consent-macos"),
        ("W9", "password-managers-macos"),
    ] {
        let err = svc
            .act(
                "op-prot",
                ActRequest::Capture {
                    lease_id: "L1".to_owned(),
                    window_id: wid.to_owned(),
                },
                1_300,
            )
            .unwrap_err();
        assert_eq!(err.code, "PROTECTED_SURFACE", "window {wid}");
        assert_eq!(err.rule_id.as_deref(), Some(expected_rule), "window {wid}");
        assert_eq!(sim.captures_for(wid), 0);
        assert_eq!(sim.dispatched_for(wid).len(), 0);
    }

    // Even if a lease tries to name Rox Passwords or 1Password, deny wins.
    let w3 = sim.window("W3").expect("W3");
    assert_eq!(
        evaluate_surface(false, &w3, LeaseMatch::Active, SurfaceOp::Capture, &[])
            .unwrap_err()
            .rule_id,
        "own-app"
    );
    let w9 = sim.window("W9").expect("W9");
    assert_eq!(
        evaluate_surface(false, &w9, LeaseMatch::Active, SurfaceOp::ObserveTree, &[])
            .unwrap_err()
            .rule_id,
        "password-managers-macos"
    );

    // Vector 7 & 8: Browser sign-in page with focused secure text field:
    // input refused with SECURE_FIELD_FOCUSED; tree read allowed with password value stripped.
    let w5 = sim.window("W5").expect("W5");
    let l5 = svc
        .grant_window_lease(lease_ctx("L5", "op-g5", 1_400), &w5)
        .expect("grant browser");
    let err_pwd = svc
        .act(
            "op-pwd",
            ActRequest::Input {
                lease_id: l5.lease_id.clone(),
                window_id: "W5".to_owned(),
                action: InputAction::Type {
                    text: "secret".to_owned(),
                },
                system_input: false,
            },
            1_500,
        )
        .unwrap_err();
    assert_eq!(err_pwd.code, "SECURE_FIELD_FOCUSED");
    assert_eq!(sim.dispatched_for("W5").len(), 0);

    let tree = svc
        .act(
            "op-tree",
            ActRequest::ObserveTree {
                lease_id: l5.lease_id.clone(),
                window_id: "W5".to_owned(),
            },
            1_500,
        )
        .expect("tree read allowed");
    match tree {
        ActResponse::Tree { nodes, .. } => {
            assert_eq!(nodes.len(), 1);
            assert!(
                nodes[0].value.is_none(),
                "secure field value must be absent"
            );
        }
        _ => panic!("expected tree"),
    }

    // Capture of W5 blacks out secure field bounds.
    let cap = svc
        .act(
            "op-cap",
            ActRequest::Capture {
                lease_id: l5.lease_id,
                window_id: "W5".to_owned(),
            },
            1_500,
        )
        .expect("capture W5");
    match cap {
        ActResponse::Capture(c) => assert_eq!(c.blacked_out_rects.len(), 1),
        _ => panic!("expected capture"),
    }

    // Vector 13: Locked session denies W1 immediately.
    sim.set_session_locked(true);
    let err_lock = svc
        .act(
            "op-lock",
            ActRequest::Input {
                lease_id: "L1".to_owned(),
                window_id: "W1".to_owned(),
                action: InputAction::Click {
                    target_id: "btn-save".to_owned(),
                },
                system_input: false,
            },
            1_600,
        )
        .unwrap_err();
    assert_eq!(err_lock.code, "SESSION_LOCKED");

    // Windows protected surfaces also enforced.
    let win_uac = win("W10", "consent.exe", "UAC", 900, false);
    assert_eq!(
        evaluate_surface(false, &win_uac, LeaseMatch::Active, SurfaceOp::Input, &[])
            .unwrap_err()
            .rule_id,
        "os-auth-windows"
    );
    let win_1p = win("W11", "1Password.exe", "1Password", 901, false);
    assert_eq!(
        evaluate_surface(false, &win_1p, LeaseMatch::Active, SurfaceOp::Input, &[])
            .unwrap_err()
            .rule_id,
        "password-managers-windows"
    );
}

#[test]
fn cleanup_revoke_stops_input_releases_held_and_late_release_l1_keeps_l2() {
    let sim = setup_desktop();
    let mut svc = ComputerControlService::new(sim.clone(), ComputerControlSettings::default());
    let w1 = sim.window("W1").expect("W1");
    svc.grant_window_lease(lease_ctx("L1", "op-g1", 1_000), &w1)
        .expect("grant L1");

    // Hold left mouse button and queue a pending action.
    svc.act(
        "op-down",
        ActRequest::Input {
            lease_id: "L1".to_owned(),
            window_id: "W1".to_owned(),
            action: InputAction::MouseDown {
                button: "left".to_owned(),
            },
            system_input: false,
        },
        1_100,
    )
    .expect("mouse down");
    assert_eq!(sim.held_inputs().len(), 1);
    svc.enqueue(QueuedAction {
        operation_id: "op-queued".to_owned(),
        lease_id: "L1".to_owned(),
        window_id: "W1".to_owned(),
        action: InputAction::Type {
            text: "never-sent".to_owned(),
        },
    });
    assert_eq!(svc.queued_count(), 1);

    // Revoke permission stops input immediately and releases held mouse button.
    let released = svc.revoke_all("user_revoke");
    assert_eq!(released.len(), 1);
    assert_eq!(svc.queued_count(), 0);
    assert_eq!(sim.held_inputs().len(), 0);
    assert_eq!(sim.release_calls(), vec!["L1".to_owned()]);

    // Disable + re-enable keeps old handle L1 rejected with LEASE_REVOKED.
    svc.disable();
    svc.enable();
    let err = svc
        .act(
            "op-old",
            ActRequest::Input {
                lease_id: "L1".to_owned(),
                window_id: "W1".to_owned(),
                action: InputAction::Click {
                    target_id: "btn-save".to_owned(),
                },
                system_input: false,
            },
            1_200,
        )
        .unwrap_err();
    assert_eq!(err.code, "LEASE_REVOKED");

    // New lease L2 works; late release for L1 must NOT touch L2.
    svc.grant_window_lease(lease_ctx("L2", "op-g2", 1_300), &w1)
        .expect("grant L2");
    assert!(svc.release_lease("L1", "late_release").is_empty());
    assert_eq!(svc.active_lease_count(), 1);
    svc.act(
        "op-l2",
        ActRequest::Input {
            lease_id: "L2".to_owned(),
            window_id: "W1".to_owned(),
            action: InputAction::Click {
                target_id: "btn-save".to_owned(),
            },
            system_input: false,
        },
        1_400,
    )
    .expect("L2 still active");

    // Lease expiry via background task closes L2.
    let expired = svc.watch_leases(1_300 + 16 * 60_000);
    assert_eq!(expired, 1);
    assert_eq!(svc.active_lease_count(), 0);

    // delete-data clears leases and audit state.
    svc.delete_data();
    assert_eq!(svc.active_lease_count(), 0);
    assert!(svc.audit_log().is_empty());
}

#[test]
fn real_executor_delegates_when_injected_and_fails_closed_otherwise() {
    // Without backend, RealDesktopCuaExecutor fails closed with HelperUnavailable.
    let mut unbacked = RealDesktopCuaExecutor::default();
    unbacked.platform_ok = true;
    unbacked.accessibility_ok = true;
    unbacked.screen_recording_ok = true;
    assert_eq!(
        unbacked.observe_tree("L1", "W1", &[]).unwrap_err(),
        AdapterError::HelperUnavailable
    );
    assert_eq!(
        unbacked.capture_window("L1", "W1", 800, &[]).unwrap_err(),
        AdapterError::HelperUnavailable
    );
    assert_eq!(
        unbacked
            .dispatch_input(
                "L1",
                "W1",
                InputAction::Key {
                    key: "Enter".to_owned(),
                },
                &[],
            )
            .unwrap_err(),
        AdapterError::HelperUnavailable
    );

    // With backend injected, allowed windows succeed and denied windows stay blocked.
    let sim = setup_desktop();
    let backed = RealDesktopCuaExecutor::from_backend(sim.clone());
    let listed = backed.all_windows();
    assert!(listed.iter().any(|w| w.id == "W1"));
    assert!(!listed.iter().any(|w| w.id == "W3"));
    assert!(!listed.iter().any(|w| w.id == "W9"));
    assert!(check_hard_deny_list("com.apple.TextEdit", "notes.txt").is_none());
    assert!(check_hard_deny_list("com.1password", "Vault").is_some());
    assert!(check_hard_deny_list("com.apple.Notes", "Extension Consent").is_some());

    let nodes = backed.observe_tree("L1", "W1", &[]).expect("allowed tree");
    assert_eq!(nodes.len(), 1);
    let capture = backed
        .capture_window("L1", "W1", 1280, &[])
        .expect("allowed capture");
    assert_eq!(
        capture.mode,
        crate::provider_cli::ExecutionMode::RealRuntime
    );
    backed
        .dispatch_input(
            "L1",
            "W1",
            InputAction::Click {
                target_id: "btn-save".to_owned(),
            },
            &[],
        )
        .expect("allowed input");
    assert_eq!(sim.dispatched_for("W1").len(), 1);

    // Denied window refuses even when backend is present.
    assert!(matches!(
        backed.observe_tree("L1", "W9", &[]).unwrap_err(),
        AdapterError::PolicyDenied(d) if d.code == "PROTECTED_SURFACE"
    ));
    assert!(matches!(
        backed.capture_window("L1", "W5", 800, &[]).unwrap_err(),
        AdapterError::PolicyDenied(d) if d.code == "PROTECTED_SURFACE"
    ));
}
