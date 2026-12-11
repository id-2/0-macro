//! Server module for `rox.agent-traces` (dossier B13, version 0.1.1).
//!
//! Provides the read-only `agent-traces` agent tool (`show`, `turns`, `compare`),
//! the `onTurnFinished` event handler (caching numeric totals and optionally
//! exporting scrubbed OTLP JSON when `auto-export` and `network.connect` are enabled),
//! and `delete_data` cleanup.
//!
//! Adapted from charpeni/bb-plugins `plugins/agent-traces` (MIT, Copyright (c)
//! 2026 Nicolas Charpentier) at commit 3857b64acb859ac7d4d3273a753af83d731ba1ce.
//! Notices: `extensions/rox.agent-traces/NOTICE`.

pub mod host;
pub mod otlp;
pub mod redact;
pub mod trace;

#[cfg(test)]
mod test;

pub use host::{Host, JournalEntry, SessionSnapshot, Stored};
pub use redact::{REDACTED, scrub_text};
pub use trace::{
    PhaseTotals, Span, Turn, TurnSummary, build_turns, find_slowest_call, turn_summary,
};

use serde_json::{Value, json};

/// Package id, matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.agent-traces";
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

/// One agent tool call delivered to `rox.agent-traces`.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub input: Value,
}

/// One server event delivery (`session.turn-finished`).
#[derive(Clone, Debug)]
pub struct EventDelivery {
    pub event_id: String,
    pub name: String,
    pub payload: Value,
}

/// Server entry points for `rox.agent-traces`.
pub struct AgentTraces;

impl AgentTraces {
    /// Server handler names exported for `extension_manifest::ModuleExports`.
    pub const HANDLERS: &'static [&'static str] = &["toolAgentTraces", "onTurnFinished"];

    /// Executes the read-only `agent-traces` tool over a visible session's redacted journal.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        if host.aborted() {
            return Err(PackageError::new("deactivated", "activation aborted"));
        }
        if call.contribution_id != "agent-traces" {
            return Err(PackageError::new("not_found", "unknown tool"));
        }
        let op = call
            .input
            .get("operation")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing operation"))?;
        let session_id = call
            .input
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing sessionId"))?;

        // Access check before reading journal projection.
        let session = host.session_get(session_id).await?;
        let entries = host.session_journal(session_id).await?;
        let turns = build_turns(&entries);
        let now = host.now_ms();

        match op {
            "turns" => {
                let summaries: Vec<TurnSummary> =
                    turns.iter().map(|t| turn_summary(t, now)).collect();
                Ok(json!({
                    "sessionId": session.id,
                    "turns": summaries,
                }))
            }
            "show" => {
                let idx = call
                    .input
                    .get("turnIndex")
                    .and_then(Value::as_u64)
                    .unwrap_or_else(|| turns.last().map(|t| t.index).unwrap_or(1));
                let turn = turns
                    .iter()
                    .find(|t| t.index == idx)
                    .ok_or_else(|| PackageError::new("not_found", "turn not found"))?;
                let summary = turn_summary(turn, now);
                let slowest = find_slowest_call(turn, now);
                Ok(json!({
                    "sessionId": session.id,
                    "turn": turn,
                    "summary": summary,
                    "slowest": slowest,
                }))
            }
            "compare" => {
                let idx_a = call
                    .input
                    .get("turnIndex")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| PackageError::new("invalid_input", "missing turnIndex"))?;
                let idx_b = call
                    .input
                    .get("compareTurnIndex")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        PackageError::new("invalid_input", "missing compareTurnIndex")
                    })?;
                let a = turns
                    .iter()
                    .find(|t| t.index == idx_a)
                    .ok_or_else(|| PackageError::new("not_found", "turnIndex not found"))?;
                let b = turns
                    .iter()
                    .find(|t| t.index == idx_b)
                    .ok_or_else(|| PackageError::new("not_found", "compareTurnIndex not found"))?;
                Ok(json!({
                    "sessionId": session.id,
                    "a": turn_summary(a, now),
                    "b": turn_summary(b, now),
                }))
            }
            _ => Err(PackageError::new("invalid_input", "unsupported operation")),
        }
    }

    /// Handles `session.turn-finished`: caches numeric totals and optionally posts scrubbed OTLP JSON.
    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<bool, PackageError> {
        if host.aborted() {
            return Err(PackageError::new("deactivated", "activation aborted"));
        }
        if event.name != "session.turn-finished" {
            return Ok(false);
        }
        let session_id = event
            .payload
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing sessionId"))?;

        // Idempotency by event_id.
        let marker_key = format!("events/{}", event.event_id);
        if host.storage_get(&marker_key).await?.is_some() {
            return Ok(false);
        }

        let session = host.session_get(session_id).await?;
        let entries = host.session_journal(session_id).await?;
        let turns = build_turns(&entries);
        let now = host.now_ms();

        let total_active_ms: u64 = turns.iter().map(|t| turn_summary(t, now).duration_ms).sum();
        let total_calls: usize = turns.iter().map(|t| turn_summary(t, now).tool_calls).sum();
        let total_errors: usize = turns.iter().map(|t| turn_summary(t, now).errors).sum();
        host.storage_set(
            &format!("cache/{session_id}"),
            json!({
                "sessionId": session_id,
                "turns": turns.len(),
                "activeMs": total_active_ms,
                "calls": total_calls,
                "errors": total_errors,
            }),
            None,
        )
        .await?;

        let auto_export = host
            .setting("auto-export")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let endpoint = host
            .setting("otlp-endpoint")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();

        if auto_export && !endpoint.is_empty() && host.has_network_connect() && !turns.is_empty() {
            let include_args = host
                .setting("export-includes-arguments")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let payload = otlp::to_otlp_json(&session, &turns, now, VERSION, include_args);
            host.post_otlp(&endpoint, payload).await?;
        }

        host.storage_set(&marker_key, json!({ "done": true }), None)
            .await?;
        Ok(true)
    }

    /// Removes all package-owned cache and event markers without altering any session log.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in ["cache/", "events/", "prefs/"] {
            let keys = host.storage_list(prefix, 1000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}
