use crate::provider_cli::{ExecutionMode, is_safe_arg};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.environment-modal-sandbox";
pub const VERSION: &str = "0.1.0";
pub const ADAPTER_SCHEME: &str = "modal-sandbox";
pub const ALLOWED_HOST: &str = "api.modal.com";
pub const HANDLERS: &[&str] = &["adapterModal", "toolCreate", "toolSnapshot"];
pub const SECRET_REF_PREFIX: &str = "secret_ref:";
const RAW_TOKEN_MARKERS: &[&str] = &["sk-", "ak-", "as-", "pk-", "ghp_", "xoxb-"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageError {
    pub code: String,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }

    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::new("invalid_input", detail)
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

/// Opaque host-managed credential reference. Never holds, logs, or echoes raw secrets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRef(String);

impl SecretRef {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        let trimmed = raw.trim();
        let Some(suffix) = trimmed.strip_prefix(SECRET_REF_PREFIX) else {
            return Err(PackageError::invalid(
                "secretRef must use opaque 'secret_ref:<id>' form without raw key material",
            ));
        };
        if suffix.is_empty() || suffix.len() > 112 {
            return Err(PackageError::invalid(
                "secretRef identifier must be 1 to 112 characters",
            ));
        }
        let mut chars = suffix.chars();
        let Some(first) = chars.next() else {
            return Err(PackageError::invalid("secretRef identifier is empty"));
        };
        if !first.is_ascii_alphanumeric()
            || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            return Err(PackageError::invalid(
                "secretRef identifier contains unsupported characters",
            ));
        }
        let lower = trimmed.to_ascii_lowercase();
        if RAW_TOKEN_MARKERS
            .iter()
            .any(|marker| lower.contains(marker))
        {
            return Err(PackageError::invalid(
                "raw credential material is forbidden in secretRef",
            ));
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxStatus {
    Creating,
    Running,
    Stopped,
    Snapshotting,
    Destroyed,
    Detached,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxSnapshot {
    pub snapshot_id: String,
    pub label: String,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSandboxRequest {
    pub label: String,
    pub image: String,
    pub secret_ref: SecretRef,
    pub idle_timeout_secs: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSandboxRequest {
    pub sandbox_id: String,
    pub snapshot_label: String,
    pub secret_ref: SecretRef,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModalSandboxRecord {
    pub sandbox_id: String,
    pub label: String,
    pub image: String,
    pub status: SandboxStatus,
    pub idle_timeout_secs: u32,
    pub snapshots: Vec<SandboxSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Fail-closed executor contract for `modal-sandbox`.
pub trait ModalSandboxExecutor: Send + Sync {
    fn mode(&self) -> ExecutionMode;
    fn create(&self, req: CreateSandboxRequest) -> Result<ModalSandboxRecord, PackageError>;
    fn start(
        &self,
        sandbox_id: &str,
        secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError>;
    fn stop(&self, sandbox_id: &str, secret_ref: &SecretRef)
    -> Result<SandboxStatus, PackageError>;
    fn snapshot(&self, req: SnapshotSandboxRequest) -> Result<SandboxSnapshot, PackageError>;
    fn restore(
        &self,
        sandbox_id: &str,
        snapshot_id: &str,
        secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError>;
    fn destroy(
        &self,
        sandbox_id: &str,
        secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError>;
}

/// Detached executor returned when no runtime bridge is paired. Always fails closed.
#[derive(Clone, Copy, Debug, Default)]
pub struct DetachedModalSandboxExecutor;

impl DetachedModalSandboxExecutor {
    fn unavailable() -> PackageError {
        PackageError::new(
            "EXECUTOR_UNAVAILABLE",
            "no runtime executor attached for modal-sandbox",
        )
    }
}

impl ModalSandboxExecutor for DetachedModalSandboxExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::RealRuntime
    }

    fn create(&self, _req: CreateSandboxRequest) -> Result<ModalSandboxRecord, PackageError> {
        Err(Self::unavailable())
    }

    fn start(
        &self,
        _sandbox_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Err(Self::unavailable())
    }

    fn stop(
        &self,
        _sandbox_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Err(Self::unavailable())
    }

    fn snapshot(&self, _req: SnapshotSandboxRequest) -> Result<SandboxSnapshot, PackageError> {
        Err(Self::unavailable())
    }

    fn restore(
        &self,
        _sandbox_id: &str,
        _snapshot_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Err(Self::unavailable())
    }

    fn destroy(
        &self,
        _sandbox_id: &str,
        _secret_ref: &SecretRef,
    ) -> Result<SandboxStatus, PackageError> {
        Err(Self::unavailable())
    }
}

pub struct ModalSandboxManager;

impl ModalSandboxManager {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn tool_create<E: ModalSandboxExecutor>(
        executor: &E,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let label = input
            .get("label")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if !is_safe_arg(label, 80) {
            return Err(PackageError::invalid(
                "label must be 1 to 80 safe characters",
            ));
        }
        let image = input
            .get("image")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("debian-slim");
        if !is_safe_arg(image, 128) {
            return Err(PackageError::invalid(
                "image must be 1 to 128 safe characters",
            ));
        }
        let raw_ref = input.get("secretRef").and_then(Value::as_str).unwrap_or("");
        let secret_ref = SecretRef::parse(raw_ref)?;
        let idle_timeout_secs = input
            .get("idleTimeoutSecs")
            .and_then(Value::as_u64)
            .map(|n| n.clamp(60, 3600) as u32)
            .unwrap_or(600);

        let record = executor.create(CreateSandboxRequest {
            label: label.to_owned(),
            image: image.to_owned(),
            secret_ref,
            idle_timeout_secs,
        })?;
        Ok(json!({
            "scheme": ADAPTER_SCHEME,
            "allowedHost": ALLOWED_HOST,
            "sandbox": record,
            "mode": executor.mode(),
        }))
    }

    pub fn tool_snapshot<E: ModalSandboxExecutor>(
        executor: &E,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let sandbox_id = input
            .get("sandboxId")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if !is_safe_arg(sandbox_id, 80) {
            return Err(PackageError::invalid(
                "sandboxId must be 1 to 80 safe characters",
            ));
        }
        let snapshot_label = input
            .get("snapshotLabel")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if !is_safe_arg(snapshot_label, 80) {
            return Err(PackageError::invalid(
                "snapshotLabel must be 1 to 80 safe characters",
            ));
        }
        let raw_ref = input.get("secretRef").and_then(Value::as_str).unwrap_or("");
        let secret_ref = SecretRef::parse(raw_ref)?;

        let snapshot = executor.snapshot(SnapshotSandboxRequest {
            sandbox_id: sandbox_id.to_owned(),
            snapshot_label: snapshot_label.to_owned(),
            secret_ref,
        })?;
        Ok(json!({
            "scheme": ADAPTER_SCHEME,
            "allowedHost": ALLOWED_HOST,
            "sandboxId": sandbox_id,
            "snapshot": snapshot,
            "mode": executor.mode(),
        }))
    }

    pub fn diagnose(
        has_sessions_read: bool,
        has_network_connect: bool,
        has_secrets_use: bool,
        configured_secret_ref: &str,
    ) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !has_sessions_read {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_sessions_read_missing".to_owned(),
            });
        }
        if !has_network_connect || !has_secrets_use {
            issues.push(DiagnosticIssue {
                code: "permission_missing".to_owned(),
                message_key: "diag_modal_permissions_missing".to_owned(),
            });
        }
        if !configured_secret_ref.trim().is_empty()
            && SecretRef::parse(configured_secret_ref).is_err()
        {
            issues.push(DiagnosticIssue {
                code: "invalid_secret_ref".to_owned(),
                message_key: "diag_raw_secret_rejected".to_owned(),
            });
        }
        issues
    }
}
