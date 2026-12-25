pub use super::host::{
    DetachedProviderCliExecutor, Host, ProviderCliExecutor, ProviderCliOutcome, ProviderCliRequest,
    ProviderStreamEvent, ProviderStreamKind, SessionInfo, Stored,
};
pub use super::wire::{
    ALLOWED_EXECUTABLES, CODEX_ARGV, FailureCategory, FailureStage, MAX_STREAM_EVENTS,
    PermissionMode, WireResult, build_stdin_frames, failure_diagnostic, parse_outcome,
    parse_wire_stream_events, sanitize_env, validate_executable,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.subagent-codex";
pub const VERSION: &str = "0.1.1";
pub const MAX_TASK_CHARS: usize = 32_768;
pub const MAX_RESULT_CHARS: usize = 60_000;

/// Structured error returned by the package server module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn invalid(detail: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            detail: detail.into(),
        }
    }

    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// One agent tool invocation forwarded after broker verification.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub session_id: Option<String>,
    pub input: Value,
}

/// One diagnostic issue returned by [`SubagentCodex::diagnose`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Persisted delegation record in package storage (`delegation/<id>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegationRecord {
    pub delegation_id: String,
    pub acting_session_id: String,
    pub product: String,
    pub thread_id: Option<String>,
    pub pid: Option<u32>,
    pub stop_reason: String,
    pub answer: Option<String>,
    pub diagnostic: Option<String>,
    pub started_at_ms: u64,
    pub finished_at_ms: u64,
}

/// Entry points called by `crates/extension_packages` static table.
pub struct SubagentCodex;

impl SubagentCodex {
    /// Server and executor handler names matching `rox-extension.json`.
    pub const HANDLERS: &'static [&'static str] = &["toolSubagentCodex", "adapterCodex"];

    /// Runs `subagent-codex` one-shot delegation.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        if call.contribution_id != "subagent-codex" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {}", call.contribution_id),
            ));
        }
        if !host.has_capability("sessions.read") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read capability required",
            ));
        }
        if !host.has_capability("process.launch") {
            return Err(PackageError::new(
                "permission_denied",
                "process.launch capability required to start codex app-server",
            ));
        }

        let session_id = call
            .session_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::invalid("calling session_id is required"))?;

        // Validate task input
        let task = call
            .input
            .get("task")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if task.is_empty() || task.chars().count() > MAX_TASK_CHARS {
            return Err(PackageError::new(
                "SUBAGENT_TASK_INVALID",
                "task must be a non-empty string within 32768 characters",
            ));
        }

        // Verify caller access & machine presence (never widens session rights)
        let session = host.session_info(session_id).await?;
        if session.machine_id.is_none() {
            return Err(PackageError::new(
                "EXECUTOR_UNAVAILABLE",
                "session has no connected machine",
            ));
        }

        let executable_path = host
            .setting("executable-path")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "codex".to_owned());
        validate_executable(&executable_path)?;

        let mode_str = host
            .setting("permission-mode")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "never".to_owned());
        let mode = PermissionMode::parse(&mode_str)?;

        // Double-gate dangerous bypass mode: requires setting AND machine allow_permission_bypass
        if mode == PermissionMode::BypassApprovalsAndSandbox && !session.allow_permission_bypass {
            return Err(PackageError::new(
                "policy_denied",
                "bypass-approvals-and-sandbox requires allow_permission_bypass on the machine",
            ));
        }

        let model = host
            .setting("model")
            .and_then(|v| v.as_str().map(str::to_owned))
            .filter(|s| !s.trim().is_empty());

        let dispose_grace_ms = host
            .setting("dispose-grace-ms")
            .and_then(|v| v.as_u64())
            .map(|n| n.clamp(500, 30_000) as u32)
            .unwrap_or(3_000);

        let delegation_id = format!("codex-{}", call.call_id);
        let started_at_ms = host.now_ms();

        // Idempotent replay check: return stored record if this call_id already completed.
        let key = format!("delegation/{delegation_id}");
        if let Some(existing) = host.storage_get(&key).await? {
            return Ok(existing.value);
        }

        let env = sanitize_env(&host.base_env());
        let stdin_frames =
            build_stdin_frames(&session.working_directory, task, mode, model.as_deref());

        let req = ProviderCliRequest {
            delegation_id: delegation_id.clone(),
            acting_session_id: session.session_id.clone(),
            tool_id: "codex".to_owned(),
            executable_path,
            argv: CODEX_ARGV.iter().map(|s| (*s).to_owned()).collect(),
            cwd: session.working_directory.clone(),
            env,
            stdin_frames,
            dispose_grace_ms,
        };

        let outcome = host.run_provider_cli(req).await?;
        let finished_at_ms = host.now_ms();
        let stream_events = parse_wire_stream_events(&outcome, started_at_ms);
        for evt in &stream_events {
            host.emit_stream_event(&delegation_id, evt).await?;
        }
        if !stream_events.is_empty()
            && let Ok(stream_val) = serde_json::to_value(&stream_events)
        {
            host.storage_set(&format!("stream/{delegation_id}"), stream_val, None)
                .await?;
        }

        let (stop_reason, thread_id, answer, diagnostic, error_code) = match parse_outcome(&outcome)
        {
            WireResult::Completed { thread_id, answer } => {
                let bounded: String = answer.chars().take(MAX_RESULT_CHARS).collect();
                ("completed", Some(thread_id), Some(bounded), None, None)
            }
            WireResult::Aborted => (
                "aborted",
                None,
                None,
                Some("Delegated Codex run was cancelled.".to_owned()),
                Some("SUBAGENT_ABORTED"),
            ),
            WireResult::NotSignedIn { diagnostic } => (
                "error",
                None,
                None,
                Some(diagnostic),
                Some("SUBAGENT_NOT_SIGNED_IN"),
            ),
            WireResult::Failed { diagnostic } => (
                "error",
                None,
                None,
                Some(diagnostic),
                Some("SUBAGENT_FAILED"),
            ),
        };

        let record = DelegationRecord {
            delegation_id: delegation_id.clone(),
            acting_session_id: session.session_id.clone(),
            product: "Codex".to_owned(),
            thread_id,
            pid: Some(outcome.pid),
            stop_reason: stop_reason.to_owned(),
            answer: answer.clone(),
            diagnostic: diagnostic.clone(),
            started_at_ms,
            finished_at_ms,
        };

        let record_val = serde_json::to_value(&record)
            .map_err(|_| PackageError::invalid("failed to serialize delegation record"))?;
        host.storage_set(&key, record_val.clone(), None).await?;
        append_session_index(host, &session.session_id, &delegation_id).await?;

        if let Some(code) = error_code {
            return Err(PackageError::new(
                code,
                diagnostic.unwrap_or_else(|| code.to_owned()),
            ));
        }

        Ok(json!({
            "delegationId": record.delegation_id,
            "actingSessionId": record.acting_session_id,
            "product": record.product,
            "stopReason": record.stop_reason,
            "answer": record.answer,
            "diagnostic": record.diagnostic,
        }))
    }

    /// Cancels ONLY the named delegation without affecting any other process in the session.
    pub async fn cancel_delegation<H: Host>(
        host: &H,
        delegation_id: &str,
    ) -> Result<bool, PackageError> {
        if delegation_id.trim().is_empty() {
            return Err(PackageError::invalid("delegation_id is required"));
        }
        let stopped = host.cancel_provider_cli(delegation_id).await?;
        if stopped {
            let key = format!("delegation/{delegation_id}");
            if let Some(mut stored) = host.storage_get(&key).await?
                && let Some(obj) = stored.value.as_object_mut()
            {
                obj.insert("stopReason".to_owned(), Value::String("aborted".to_owned()));
                host.storage_set(&key, stored.value, Some(stored.revision))
                    .await?;
            }
        }
        Ok(stopped)
    }

    /// Server-side health check for the diagnostics page.
    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_capability("sessions.read") {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_sessions_read_missing".to_owned(),
            });
        }
        if !host.has_capability("process.launch") {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_process_launch_missing".to_owned(),
            });
        }
        let exe = host
            .setting("executable-path")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "codex".to_owned());
        if validate_executable(&exe).is_err() {
            issues.push(DiagnosticIssue {
                code: "invalid_setting".to_owned(),
                message_key: "diag_executable_invalid".to_owned(),
            });
        }
        issues
    }

    /// Cleanly cancels every in-flight delegation when the extension is disabled.
    /// Finished delegation records remain readable.
    pub async fn on_disable<H: Host>(host: &H) -> Result<usize, PackageError> {
        let active = host.active_delegations().await?;
        let mut cancelled = 0;
        for id in active {
            if Self::cancel_delegation(host, &id).await? {
                cancelled += 1;
            }
        }
        Ok(cancelled)
    }

    /// Removes all package storage keys on explicit delete-data.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in [
            "delegation/",
            "session/",
            "stream/",
            "approval/",
            "control/",
        ] {
            let keys = host.storage_list(prefix, 10_000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}

async fn append_session_index<H: Host>(
    host: &H,
    session_id: &str,
    delegation_id: &str,
) -> Result<(), PackageError> {
    let idx_key = format!("session/{session_id}/delegations");
    let (mut ids, rev) = match host.storage_get(&idx_key).await? {
        Some(stored) => {
            let list = stored
                .value
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            (list, Some(stored.revision))
        }
        None => (Vec::new(), None),
    };
    if !ids.iter().any(|existing| existing == delegation_id) {
        ids.push(delegation_id.to_owned());
        host.storage_set(&idx_key, json!(ids), rev).await?;
    }
    Ok(())
}
