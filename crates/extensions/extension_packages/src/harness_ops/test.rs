//! Unit tests for `rox.harness`.

use serde_json::json;

use super::{DiagStatus, EvalSuite, HANDLERS, HarnessOps, RuntimeCapability};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolStatus", "toolEval"]);
}

#[test]
fn filters_runtime_capabilities_and_scores_eval_suites() {
    let mut ops = HarnessOps::new();
    ops.add_runtime(RuntimeCapability {
        runtime_id: "codex-cli".to_owned(),
        tools: true,
        streaming: true,
        sandbox: true,
        status: DiagStatus::Ok,
    });
    ops.add_suite(EvalSuite {
        suite: "tool-routing".to_owned(),
        passed: 19,
        total: 20,
        status: DiagStatus::Ok,
    });
    ops.add_suite(EvalSuite {
        suite: "empty-suite".to_owned(),
        passed: 0,
        total: 0,
        status: DiagStatus::Warn,
    });

    let status = ops
        .tool_status(&json!({ "runtimeId": "codex-cli" }))
        .unwrap();
    assert_eq!(status["runtimes"].as_array().unwrap().len(), 1);

    let eval = ops.tool_eval(&json!({ "suite": "tool-routing" })).unwrap();
    assert_eq!(eval["suites"][0]["passRatePercent"], 95);

    let empty = ops.tool_eval(&json!({ "suite": "empty-suite" })).unwrap();
    assert_eq!(empty["suites"][0]["passRatePercent"], 0);
}
