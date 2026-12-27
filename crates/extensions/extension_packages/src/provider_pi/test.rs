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
        assert!(!request.env.contains_key("PI_SECRET"));
        Ok(ProviderCliOutcome {
            pid: 6161,
            stdout: "done".to_owned(),
            stderr_logged_bytes: 0,
            exit_code: Some(0),
            tokens_before: 1000,
            tokens_after: 400,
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
    let err = PiProvider::tool_run(
        &exec,
        "run-1",
        "sess-1",
        "pi",
        true,
        &json!({ "prompt": "Compact" }),
        &BTreeMap::new(),
    )
    .expect_err("detached executor must fail closed");
    assert_eq!(err.code, "EXECUTOR_UNAVAILABLE");
}

#[test]
fn tool_run_computes_savings_and_validates_strategy() {
    let mut env = BTreeMap::new();
    env.insert("PATH".to_owned(), "/usr/bin".to_owned());
    env.insert("PI_SECRET".to_owned(), "raw".to_owned());

    let res = PiProvider::tool_run(
        &FakeExecutor,
        "run-2",
        "sess-1",
        "pi",
        true,
        &json!({ "prompt": "Edit", "compactionStrategy": "preserve-recent" }),
        &env,
    )
    .expect("valid run");
    assert_eq!(res["scheme"], "pi-acp");
    assert_eq!(res["savingsPercent"], 60);

    let err = PiProvider::tool_run(
        &FakeExecutor,
        "run-3",
        "sess-1",
        "pi",
        true,
        &json!({ "prompt": "Edit", "compactionStrategy": "invalid" }),
        &env,
    )
    .expect_err("invalid strategy must fail");
    assert_eq!(err.code, "invalid_input");
}

#[test]
fn diagnose_and_savings_cover_edge_cases() {
    assert_eq!(compaction_savings_percent(0, 100), None);
    let issues = PiProvider::diagnose(false, false, "sh", "unknown");
    assert_eq!(issues.len(), 4);
}
