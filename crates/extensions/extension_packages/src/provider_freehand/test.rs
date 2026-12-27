use super::*;
use crate::provider_cli::ExecutionMode;
use serde_json::json;
use std::collections::BTreeMap;

struct FakeExecutor;

impl ProviderCliExecutor for FakeExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::Simulated
    }

    fn run(&self, request: ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError> {
        assert!(!request.env.contains_key("FREEHAND_TOKEN"));
        Ok(ProviderCliOutcome {
            pid: 5151,
            stdout: format!("ok:{}", request.protocol_version),
            stderr_logged_bytes: 0,
            exit_code: Some(0),
            events: vec![FreehandStreamEvent {
                seq: 1,
                phase: FreehandStreamPhase::Done,
                summary: "finished".to_owned(),
                at_ms: 10,
            }],
            mode: ExecutionMode::Simulated,
        })
    }

    fn cancel(&self, _run_id: &str) -> Result<bool, PackageError> {
        Ok(true)
    }
}

#[test]
fn detached_executor_fails_closed() {
    let exec = DetachedProviderCliExecutor;
    let err = FreehandProvider::tool_run(
        &exec,
        "run-1",
        "sess-1",
        "freehand",
        &json!({ "prompt": "Probe" }),
        &BTreeMap::new(),
    )
    .expect_err("detached executor must fail closed");
    assert_eq!(err.code, "EXECUTOR_UNAVAILABLE");
}

#[test]
fn tool_run_validates_protocol_and_strips_tokens() {
    let mut env = BTreeMap::new();
    env.insert("PATH".to_owned(), "/usr/bin".to_owned());
    env.insert("FREEHAND_TOKEN".to_owned(), "secret".to_owned());

    let res = FreehandProvider::tool_run(
        &FakeExecutor,
        "run-2",
        "sess-1",
        "freehand",
        &json!({ "prompt": "Run", "protocolVersion": "1.2" }),
        &env,
    )
    .expect("valid run");
    assert_eq!(res["scheme"], "freehand-acp");
    assert_eq!(res["eventCount"], 1);

    let err = FreehandProvider::tool_run(
        &FakeExecutor,
        "run-3",
        "sess-1",
        "freehand",
        &json!({ "prompt": "Run", "protocolVersion": "abc" }),
        &env,
    )
    .expect_err("invalid protocol must fail");
    assert_eq!(err.code, "invalid_input");
}

#[test]
fn diagnose_reports_missing_permissions_and_bad_settings() {
    let issues = FreehandProvider::diagnose(false, false, "sh", "invalid");
    assert_eq!(issues.len(), 4);
}
