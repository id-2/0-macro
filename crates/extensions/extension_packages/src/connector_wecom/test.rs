use crate::connector_wecom::{
    WecomAccountState, WecomAction, WecomConnectorService, WecomSettings, validate_wecom_auth_url,
};
use crate::provider_cli::{CliExecutor, CliToolKind, SimulatedCliExecutor};
use std::sync::Arc;

#[test]
fn acceptance_success_finds_permitted_contact_and_strips_internal_ids() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::WecomCli, "/usr/local/bin/wecom-cli");
    sim.push_ok(
        CliToolKind::WecomCli,
        vec!["auth".into(), "show".into()],
        "Status: authorized\nBot ID: bot_internal_999\n",
    );
    sim.push_ok(
        CliToolKind::WecomCli,
        vec![
            "contact".into(),
            "search".into(),
            "--query".into(),
            "Ivanov".into(),
            "--json".into(),
        ],
        r#"[{"name":"Ivan Ivanov","department":"Platform","title":"Staff Engineer","userid":"uid_secret_42","open_userid":"ou_secret_77","bot_id":"bot_internal_999"}]"#,
    );

    let mut svc = WecomConnectorService::new(sim.clone(), WecomSettings::default());
    let res = svc
        .run_action(
            "op-search",
            Some("sess-1".into()),
            WecomAction::ContactSearch {
                query: "Ivanov".into(),
            },
        )
        .expect("contact search succeeds");

    assert_eq!(res.contacts.len(), 1);
    assert_eq!(res.contacts[0].name, "Ivan Ivanov");
    assert_eq!(res.contacts[0].department, "Platform");
    assert_eq!(res.contacts[0].title, "Staff Engineer");

    let serialized = serde_json::to_string(&res).expect("json");
    assert!(!serialized.contains("uid_secret_42"));
    assert!(!serialized.contains("ou_secret_77"));
    assert!(!serialized.contains("bot_internal_999"));
}

#[test]
fn negative_after_disconnect_data_and_commands_become_unavailable_immediately() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::WecomCli, "/usr/local/bin/wecom-cli");
    sim.push_ok(
        CliToolKind::WecomCli,
        vec!["auth".into(), "show".into()],
        "Status: authorized\nBot ID: bot_1\n",
    );
    sim.push_ok(
        CliToolKind::WecomCli,
        vec![
            "contact".into(),
            "search".into(),
            "--query".into(),
            "Ivanov".into(),
            "--json".into(),
        ],
        r#"[{"name":"Ivan Ivanov","department":"Platform","title":"Engineer"}]"#,
    );

    let mut svc = WecomConnectorService::new(sim.clone(), WecomSettings::default());
    svc.run_action(
        "op-before",
        None,
        WecomAction::ContactSearch {
            query: "Ivanov".into(),
        },
    )
    .expect("works while connected");
    assert_eq!(svc.cached_contacts().len(), 1);
    let launches_before = sim.launch_count();

    // Disconnect account on Rox host.
    svc.disconnect("op-disc");
    assert!(svc.is_revoked());
    assert!(!svc.is_tool_available());
    assert!(svc.cached_contacts().is_empty());
    assert_eq!(*svc.account(), WecomAccountState::RevokedByHost);

    // Commands and checks are immediately refused with error_revoked and ZERO CLI launches.
    let err_search = svc
        .run_action(
            "op-after-search",
            None,
            WecomAction::ContactSearch {
                query: "Ivanov".into(),
            },
        )
        .unwrap_err();
    assert_eq!(err_search.message_key, "error_revoked");

    let err_check = svc.check_account("op-after-check", None).unwrap_err();
    assert_eq!(err_check.message_key, "error_revoked");

    assert_eq!(sim.launch_count(), launches_before);
    assert!(validate_wecom_auth_url("https://work.weixin.qq.com/qr"));
    assert!(!validate_wecom_auth_url("https://evil.example/qr"));
}

#[test]
fn cleanup_disable_aborts_waiting_qr_binding_and_delete_data_clears_state() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::WecomCli, "/usr/local/bin/wecom-cli");
    sim.start_inflight(Some("sess-qr".into()), "auth-init");

    let mut svc = WecomConnectorService::new(sim.clone(), WecomSettings::default());
    let aborted = svc.disable();
    assert_eq!(aborted, 1);
    assert_eq!(sim.active_count(), 0);

    svc.delete_data();
    assert!(svc.cached_contacts().is_empty());
    assert!(svc.audit_log().is_empty());
    assert_eq!(*svc.account(), WecomAccountState::Unchecked);
}
