//! Server module for `rox.agent-session-inspector` (dossier D13, version 0.1.1).
//!
//! Provides the read-only `inspect-session` tool over Rox's redacted journal
//! projection with strict `entity_access` checking (foreign sessions return an
//! access refusal and zero events), deep structural secret stripping, failure
//! location by event, and per-turn statistics.
//!
//! Package ID normalized from dossier `rox.agent.session-inspector` to
//! `rox.agent-session-inspector` per P2 `PackageId` single-dot rule.
//! Rewritten from the design of @deepseek-ai/dsh-experimental-inspector-profile
//! (MIT, Copyright (c) 2026 DeepSeek) at commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8.
//! Notices: `extensions/rox.agent-session-inspector/NOTICE`.

pub mod host;
pub mod model;
pub mod redact;

#[cfg(test)]
mod test;

pub use host::{Host, RawEvent, SessionSnapshot};
pub use model::{
    FailureLocation, InspectedEvent, SessionInspection, TurnStatistics, inspect_events,
};
pub use redact::{HIDDEN, redact_text, strip_forbidden_fields};

use serde_json::{Value, json};

/// Package id, matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.agent-session-inspector";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous release version for rollback.
pub const PREVIOUS_VERSION: &str = "0.1.0";

/// Typed refusal with a contract section 6.6 error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// One agent tool call delivered to `rox.agent-session-inspector`.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub input: Value,
}

/// Entry points for `rox.agent-session-inspector`.
pub struct AgentSessionInspector;

impl AgentSessionInspector {
    /// Server handler names exported for `extension_manifest::ModuleExports`.
    pub const HANDLERS: &'static [&'static str] = &["toolInspectSession"];

    /// Runs `inspect-session`: checks session access first, then returns redacted
    /// events, failure ancestry, and per-turn statistics.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        if host.aborted() {
            return Err(PackageError::new("deactivated", "activation aborted"));
        }
        if call.contribution_id != "inspect-session" {
            return Err(PackageError::new("not_found", "unknown tool"));
        }
        let session_id = call
            .input
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing sessionId"))?;
        let type_filter = call
            .input
            .get("typeFilter")
            .and_then(Value::as_str)
            .unwrap_or("");
        let failures_only = call
            .input
            .get("failuresOnly")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        // Enforce host `entity_access` BEFORE touching any log rows.
        let session = host.session_get(session_id).await?;
        let raw_events = host.session_events(session_id).await?;
        let inspection = inspect_events(&session.id, &raw_events, type_filter, failures_only);
        serde_json::to_value(&inspection)
            .map_err(|_| PackageError::new("invalid_input", "failed to encode inspection"))
    }

    /// Removes all package-owned UI preferences on explicit `delete-data`.
    /// Never modifies session logs (none are stored by this package).
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let keys = host.storage_list("prefs/", 1000).await?;
        for key in &keys {
            host.storage_delete(key).await?;
        }
        Ok(keys.len())
    }

    /// Exports a double-redacted JSON payload for an accessible session.
    pub async fn export_json<H: Host>(host: &H, session_id: &str) -> Result<String, PackageError> {
        if host.aborted() {
            return Err(PackageError::new("deactivated", "activation aborted"));
        }
        let session = host.session_get(session_id).await?;
        let raw_events = host.session_events(session_id).await?;
        let inspection = inspect_events(&session.id, &raw_events, "", false);
        let payload = json!({
            "schemaVersion": "1",
            "packageId": PACKAGE_ID,
            "sessionId": session.id,
            "inspection": inspection,
        });
        let raw_json = serde_json::to_string_pretty(&payload)
            .map_err(|_| PackageError::new("invalid_input", "failed to encode export"))?;
        Ok(redact_text(&raw_json).0)
    }
}
