use crate::connector_dingtalk::{
    DingtalkAccountState, DingtalkAction, DingtalkConnectorService, DingtalkSettings,
    validate_dingtalk_auth_url,
};
use crate::provider_cli::{
    CliExecutor, CliRunResult, CliToolKind, ExecutionMode, SimulatedCliExecutor,
};
use std::sync::Arc;

#[test]
fn acceptance_success_reads_schedule_with_readonly_status_and_no_write_verbs() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::Dws, "/usr/local/bin/dws");
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "status".into(),
            "--readonly".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"{"authenticated":true,"user_name":"Lin","corp_name":"Acme","corp_id":"A","user_id":"U"}"#,
    );
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "calendar".into(),
            "list".into(),
            "--date".into(),
            "2027-01-15".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"[{"id":"e1","summary":"Standup","start":"2027-01-15T09:00:00+08:00","end":"2027-01-15T09:30:00+08:00"},{"id":"e2","summary":"Design Review","start":"2027-01-15T14:00:00+08:00","end":"2027-01-15T15:00:00+08:00"}]"#,
    );

    let mut svc = DingtalkConnectorService::new(sim.clone(), DingtalkSettings::default());
    let res = svc
        .run_action(
            "op-sched",
            Some("sess-1".into()),
            DingtalkAction::CalendarList {
                date: "2027-01-15".into(),
            },
        )
        .expect("schedule read succeeds");

    assert_eq!(res.events.len(), 2);
    assert_eq!(res.events[0].summary, "Standup");
    assert_eq!(sim.launch_count(), 2);
    for launch in sim.launches() {
        assert!(
            !launch
                .argv
                .iter()
                .any(|a| a == "write" || a == "update" || a == "create" || a == "delete")
        );
    }
}

#[test]
fn negative_auth_failure_does_not_retry_write_or_trigger_silent_relogin() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::Dws, "/usr/local/bin/dws");
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "status".into(),
            "--readonly".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"{"authenticated":false,"reason":"not_logged_in"}"#,
    );

    let mut svc = DingtalkConnectorService::new(sim.clone(), DingtalkSettings::default());
    let err = svc
        .run_action(
            "op-fail-1",
            None,
            DingtalkAction::CalendarList {
                date: "2027-01-15".into(),
            },
        )
        .unwrap_err();

    assert_eq!(err.message_key, "error_auth_denied");
    // Exactly 1 launch (status check), 0 `auth login`, 0 retries, 0 writes!
    assert_eq!(sim.launch_count(), 1);
    assert_eq!(sim.launches()[0].operation, "auth-status");
    assert!(
        !sim.launches()
            .iter()
            .any(|l| l.argv.contains(&"login".to_owned()))
    );

    // Also test auth denial returned directly by `calendar list`: 0 retries, 0 silent login.
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "status".into(),
            "--readonly".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"{"authenticated":true,"user_name":"Lin","corp_name":"Acme","corp_id":"A","user_id":"U"}"#,
    );
    sim.push_response(
        CliToolKind::Dws,
        vec![
            "calendar".into(),
            "list".into(),
            "--date".into(),
            "2027-01-15".into(),
            "--format".into(),
            "json".into(),
        ],
        Ok(CliRunResult {
            exit_code: 1,
            stdout: String::new(),
            stderr: "unauthorized: token denied".into(),
            timed_out: false,
            aborted: false,
            mode: ExecutionMode::Simulated,
        }),
    );

    let err2 = svc
        .run_action(
            "op-fail-2",
            None,
            DingtalkAction::CalendarList {
                date: "2027-01-15".into(),
            },
        )
        .unwrap_err();
    assert_eq!(err2.message_key, "error_auth_denied");
    // 1 prior + 1 status + 1 calendar.list = 3 total; 0 retries and 0 `auth login`.
    assert_eq!(sim.launch_count(), 3);
    assert!(
        !sim.launches()
            .iter()
            .any(|l| l.argv.contains(&"login".to_owned()))
    );
    assert!(validate_dingtalk_auth_url(
        "https://login.dingtalk.com/oauth2"
    ));
    assert!(!validate_dingtalk_auth_url("https://evil.example/oauth2"));
}

#[test]
fn cleanup_profile_scoped_sign_out_and_disable_and_delete_data() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::Dws, "/usr/local/bin/dws");

    // Without both corp_id and user_id, sign-out is refused!
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "status".into(),
            "--readonly".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"{"authenticated":true,"user_name":"Lin","corp_id":"A"}"#,
    );
    let mut svc = DingtalkConnectorService::new(sim.clone(), DingtalkSettings::default());
    svc.check_account("op-c0", None).expect("check");
    assert_eq!(
        svc.sign_out("op-out-refused", None).unwrap_err().code,
        "missing_profile"
    );

    // With both corp_id A and user_id U, sign-out passes `--profile A:U`.
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "status".into(),
            "--readonly".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"{"authenticated":true,"user_name":"Lin","corp_name":"Acme","corp_id":"A","user_id":"U"}"#,
    );
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "logout".into(),
            "--profile".into(),
            "A:U".into(),
        ],
        "",
    );
    sim.push_ok(
        CliToolKind::Dws,
        vec![
            "auth".into(),
            "status".into(),
            "--readonly".into(),
            "--format".into(),
            "json".into(),
        ],
        r#"{"authenticated":false}"#,
    );

    svc.check_account("op-c1", None).expect("check with ids");
    let after = svc.sign_out("op-out", None).expect("scoped logout");
    assert_eq!(after, DingtalkAccountState::SignedOut);
    assert!(
        sim.launches()
            .iter()
            .any(|l| l.argv == vec!["auth", "logout", "--profile", "A:U"])
    );

    sim.start_inflight(Some("sess-bg".into()), "auth-status");
    assert_eq!(svc.disable(), 1);
    assert_eq!(sim.active_count(), 0);

    svc.delete_data();
    assert_eq!(*svc.account(), DingtalkAccountState::Unchecked);
    assert!(svc.audit_log().is_empty());
}
