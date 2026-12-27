use super::*;
use crate::provider_cli::ExecutionMode;
use serde_json::json;

struct FakeExecutor;

impl ModalSandboxExecutor for FakeExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::Simulated
    }

    fn create(&self, req: CreateSandboxRequest) -> Result<ModalSandboxRecord, PackageError> {
        assert_eq!(req.secret_ref.as_str(), "secret_ref:modal-prod");
        Ok(ModalSandboxRecord {
            sandbox_id: "sb-101".to_owned(),
            label: req.label,
            image: req.image,
            status: SandboxStatus::Running,
            idle_timeout_secs: req.idle_timeout_secs,
            snapshots: Vec::new(),
        })
    }

    fn start(
        &self,
        _sandbox_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Ok(SandboxStatus::Running)
    }

    fn stop(
        &self,
        _sandbox_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Ok(SandboxStatus::Stopped)
    }

    fn snapshot(&self, req: SnapshotSandboxRequest) -> Result<SandboxSnapshot, PackageError> {
        assert_eq!(req.secret_ref.as_str(), "secret_ref:modal-prod");
        Ok(SandboxSnapshot {
            snapshot_id: "snap-101".to_owned(),
            label: req.snapshot_label,
            created_at: "2026-12-21T12:00:00Z".to_owned(),
        })
    }

    fn restore(
        &self,
        _sandbox_id: &str,
        _snapshot_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Ok(SandboxStatus::Running)
    }

    fn destroy(
        &self,
        _sandbox_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Ok(SandboxStatus::Destroyed)
    }
}

#[test]
fn detached_executor_fails_closed() {
    let exec = DetachedModalSandboxExecutor;
    let create_err = ModalSandboxManager::tool_create(
        &exec,
        &json!({
            "label": "build-box",
            "secretRef": "secret_ref:modal-prod"
        }),
    )
    .expect_err("detached create must fail closed");
    assert_eq!(create_err.code, "EXECUTOR_UNAVAILABLE");

    let snap_err = ModalSandboxManager::tool_snapshot(
        &exec,
        &json!({
            "sandboxId": "sb-101",
            "snapshotLabel": "checkpoint",
            "secretRef": "secret_ref:modal-prod"
        }),
    )
    .expect_err("detached snapshot must fail closed");
    assert_eq!(snap_err.code, "EXECUTOR_UNAVAILABLE");
}

#[test]
fn rejects_raw_api_keys_without_echoing_them() {
    for raw in [
        "ak-live-1234567890",
        "as-secret-1234567890",
        "sk-openai-1234567890",
        "Bearer my-raw-token",
        "secret_ref:",
        "secret_ref:ak-bad",
        "secret_ref:has space",
    ] {
        let err = ModalSandboxManager::tool_create(
            &FakeExecutor,
            &json!({
                "label": "test",
                "secretRef": raw
            }),
        )
        .expect_err("raw credential must be rejected");
        assert_eq!(err.code, "invalid_input");
        assert!(!err.detail.contains(raw));
    }
}

#[test]
fn create_snapshot_and_diagnose_work_with_opaque_ref() {
    let created = ModalSandboxManager::tool_create(
        &FakeExecutor,
        &json!({
            "label": "ci-runner",
            "image": "python-312",
            "secretRef": "secret_ref:modal-prod",
            "idleTimeoutSecs": 900
        }),
    )
    .expect("valid create");
    assert_eq!(created["scheme"], "modal-sandbox");
    assert_eq!(created["sandbox"]["sandboxId"], "sb-101");

    let snapped = ModalSandboxManager::tool_snapshot(
        &FakeExecutor,
        &json!({
            "sandboxId": "sb-101",
            "snapshotLabel": "after-deps",
            "secretRef": "secret_ref:modal-prod"
        }),
    )
    .expect("valid snapshot");
    assert_eq!(snapped["snapshot"]["snapshotId"], "snap-101");

    let issues = ModalSandboxManager::diagnose(false, false, true, "ak-leaked");
    assert_eq!(issues.len(), 3);
}
