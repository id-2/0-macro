use super::*;
use crate::provider_cli::ExecutionMode;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;

struct FakeExecutor {
    seen: Mutex<Vec<ProviderCliRequest>>,
    stdout: String,
}

impl FakeExecutor {
    fn new(stdout: impl Into<String>) -> Self {
        Self {
            seen: Mutex::new(Vec::new()),
            stdout: stdout.into(),
        }
    }
}

impl ProviderCliExecutor for FakeExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::Simulated
    }

    fn run(&self, request: ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError> {
        self.seen.lock().expect("seen lock").push(request);
        Ok(ProviderCliOutcome {
            pid: 4242,
            stdout: self.stdout.clone(),
            stderr_logged_bytes: 16,
            exit_code: Some(0),
            mode: ExecutionMode::Simulated,
        })
    }

    fn cancel(&self, _run_id: &str) -> Result<bool, PackageError> {
        Ok(true)
    }
}

#[test]
fn detached_executor_fails_closed() {
    let executor = DetachedProviderCliExecutor;
    let err = AntigravityProvider::tool_run(
        &executor,
        "run-1",
        "sess-1",
        "agy",
        &json!({ "prompt": "Check status" }),
        &BTreeMap::new(),
    )
    .expect_err("detached executor must fail closed");
    assert_eq!(err.code, "EXECUTOR_UNAVAILABLE");
}

#[test]
fn tool_run_sanitizes_env_and_validates_reasoning() {
    let mut env = BTreeMap::new();
    env.insert("PATH".to_owned(), "/usr/bin".to_owned());
    env.insert("ROX_API_KEY".to_owned(), "secret-val".to_owned());
    env.insert("SESSION_TOKEN".to_owned(), "tok-val".to_owned());

    let exec = FakeExecutor::new("ok");
    let res = AntigravityProvider::tool_run(
        &exec,
        "run-2",
        "sess-2",
        "agy",
        &json!({ "prompt": "Plan", "model": "gemini-2.5-pro", "reasoning": "high" }),
        &env,
    )
    .expect("valid run");
    assert_eq!(res["scheme"], "antigravity-acp");
    assert_eq!(res["reasoning"], "high");

    let seen = exec.seen.lock().expect("seen lock");
    assert_eq!(seen.len(), 1);
    assert!(seen[0].env.contains_key("PATH"));
    assert!(!seen[0].env.contains_key("ROX_API_KEY"));
    assert!(!seen[0].env.contains_key("SESSION_TOKEN"));

    let bad_err = AntigravityProvider::tool_run(
        &exec,
        "run-3",
        "sess-2",
        "/bin/sh",
        &json!({ "prompt": "Plan" }),
        &env,
    )
    .expect_err("disallowed executable must fail");
    assert_eq!(bad_err.code, "invalid_input");
}

#[test]
fn quota_classification_and_diagnose_cover_boundaries() {
    let unknown = build_quota_window("weekly", None, None);
    assert_eq!(unknown.level, QuotaLevel::Unknown);
    let warn = build_quota_window("five-hour", Some(85), Some("12:00Z".to_owned()));
    assert_eq!(warn.level, QuotaLevel::Warn);
    let crit = build_quota_window("five-hour", Some(99), None);
    assert_eq!(crit.level, QuotaLevel::Critical);

    let issues = AntigravityProvider::diagnose(false, false, "bash", "extreme");
    assert_eq!(issues.len(), 4);
}
