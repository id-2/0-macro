use crate::connector_feishu::{
    FeishuAccountState, FeishuAction, FeishuConnectorService, FeishuSettings,
    validate_feishu_auth_url,
};
use crate::provider_cli::{CliBinaryStatus, CliExecutor, CliToolKind, SimulatedCliExecutor};
use std::sync::Arc;

#[test]
fn acceptance_success_opens_permitted_test_document_via_allowlisted_argv() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::LarkCli, "/usr/local/bin/lark-cli");
    sim.push_ok(
        CliToolKind::LarkCli,
        vec![
            "auth".into(),
            "status".into(),
            "--verify".into(),
            "--json".into(),
        ],
        r#"{"appId":"cli_test_app","identities":{"user":{"status":"ok","available":true,"verified":true,"userName":"Alice","openId":"ou_1"}}}"#,
    );
    sim.push_ok(
        CliToolKind::LarkCli,
        vec![
            "doc".into(),
            "read".into(),
            "--token".into(),
            "DOC_OK".into(),
            "--json".into(),
        ],
        r#"{"title":"Q4 Roadmap","content":"Milestone 1: Extensions"}"#,
    );

    let mut svc = FeishuConnectorService::new(sim.clone(), FeishuSettings::default());
    let doc = svc
        .run_action(
            "op-doc-1",
            Some("sess-1".into()),
            FeishuAction::DocRead {
                target: "DOC_OK".into(),
            },
        )
        .expect("doc read succeeds");

    assert_eq!(doc.title, "Q4 Roadmap");
    assert_eq!(doc.content, "Milestone 1: Extensions");
    assert_eq!(
        sim.launches()[1].argv,
        vec!["doc", "read", "--token", "DOC_OK", "--json"]
    );
    assert!(
        svc.audit_log()
            .iter()
            .any(|a| a.action == "doc.read" && a.outcome == "ok")
    );
}

#[test]
fn negative_missing_cli_shows_clear_diagnostics_with_zero_auto_install() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.set_status(CliToolKind::LarkCli, CliBinaryStatus::NotInstalled);

    let mut svc = FeishuConnectorService::new(sim.clone(), FeishuSettings::default());
    let check_err = svc.check_account("op-chk", None).unwrap_err();
    assert_eq!(check_err.message_key, "error_cli_missing");
    assert_eq!(*svc.account(), FeishuAccountState::NotInstalled);

    let run_err = svc
        .run_action(
            "op-run",
            None,
            FeishuAction::DocRead {
                target: "DOC_OK".into(),
            },
        )
        .unwrap_err();
    assert_eq!(run_err.message_key, "error_cli_missing");

    // Zero launches, zero network calls, zero files written — strictly NO auto-install!
    assert_eq!(sim.launch_count(), 0);
    assert_eq!(sim.network_calls(), 0);
    assert_eq!(sim.files_written(), 0);

    // Diagnose reports cli_missing cleanly.
    let diag = svc.diagnose();
    assert_eq!(
        diag,
        vec![("cli_missing".into(), "error_cli_missing".into())]
    );

    // Write refused when allow_changes == false.
    let write_err = svc
        .run_action(
            "op-w",
            None,
            FeishuAction::DocWrite {
                target: "DOC_OK".into(),
                content: "edit".into(),
            },
        )
        .unwrap_err();
    assert_eq!(write_err.message_key, "error_change_not_allowed");

    // Host allowlist check for authorization URLs.
    assert!(validate_feishu_auth_url("https://open.feishu.cn/device"));
    assert!(validate_feishu_auth_url(
        "https://open.larksuite.com/device"
    ));
    assert!(!validate_feishu_auth_url("https://evil.example/device"));
    assert!(!validate_feishu_auth_url("http://open.feishu.cn/device"));
}

#[test]
fn cleanup_disable_aborts_inflight_and_delete_data_clears_host_state() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::LarkCli, "/usr/local/bin/lark-cli");
    sim.start_inflight(Some("sess-1".into()), "auth-status");

    let mut svc = FeishuConnectorService::new(sim.clone(), FeishuSettings::default());
    let aborted = svc.disable();
    assert_eq!(aborted, 1);
    assert_eq!(sim.active_count(), 0);
    assert_eq!(
        svc.check_account("op-after-disable", None)
            .unwrap_err()
            .code,
        "deactivated"
    );

    svc.delete_data();
    assert_eq!(*svc.account(), FeishuAccountState::Unchecked);
    assert!(svc.audit_log().is_empty());
}
