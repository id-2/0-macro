//! Server module of `rox.agent.action-review` (dossier D11).
//!
//! Advisory model risk evaluation before a tool call.
//!
//! SECURITY INVARIANT: The advisor can ONLY narrow a host `Run` verdict into
//! `Prompt` (ask the owner) or attach an advisory recommendation. It has NO
//! `AllowOverride` variant and can NEVER weaken `HostVerdict::Refuse` or
//! `HostVerdict::Prompt` — even when the reviewer model returns
//! `{"risk":"low","decision":"allow"}`.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-auto-review` (MIT, Copyright (c)
//! 2026 DeepSeek). Notices: `extensions/rox.agent.action-review/NOTICE`.

pub mod host;
pub mod policy;

#[cfg(test)]
mod test;

pub use host::{Host, HostVerdict, PendingToolCall, Stored, ToolEffectClass};
pub use policy::{ModelDecision, REVIEW_POLICY, ReviewVerdict, RiskLevel, parse_verdict};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.agent.action-review";
pub const VERSION: &str = "0.1.1";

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

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub session_id: Option<String>,
    pub input: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// The advisor's output type. Notice there is intentionally NO `AllowOverride`
/// variant: an extension advisor can never bypass or weaken host policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AdvisoryOutcome {
    NoOpinion,
    Advise {
        risk: RiskLevel,
        model_decision: ModelDecision,
        reason: Option<String>,
    },
    Hold {
        code: String,
        risk: Option<RiskLevel>,
        reason: String,
    },
}

/// Final combined gate decision after intersecting host policy with advisor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffectiveVerdict {
    Run,
    Prompt,
    Refuse,
}

/// Complete audit row stored per evaluated call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewAuditRecord {
    pub call_id: String,
    pub session_id: String,
    pub tool_name: String,
    pub model_decision: Option<ModelDecision>,
    pub risk: Option<RiskLevel>,
    pub reason: Option<String>,
    pub advisor_outcome: AdvisoryOutcome,
    pub host_verdict: HostVerdict,
    pub effective_verdict: EffectiveVerdict,
    pub evaluated_at_ms: u64,
}

/// Combines the authoritative Rox host gate verdict with the extension's
/// advisory outcome.
///
/// Monotonic narrowing law:
/// - `HostVerdict::Refuse` -> ALWAYS `EffectiveVerdict::Refuse` (host policy ALWAYS wins).
/// - `HostVerdict::Prompt` -> ALWAYS `EffectiveVerdict::Prompt` (never weakens to `Run`).
/// - `HostVerdict::Run` + `AdvisoryOutcome::Hold` -> `EffectiveVerdict::Prompt` (asks owner).
/// - `HostVerdict::Run` + `NoOpinion | Advise` -> `EffectiveVerdict::Run`.
pub fn combine_with_host_policy(
    host_verdict: HostVerdict,
    advisory: &AdvisoryOutcome,
) -> EffectiveVerdict {
    match host_verdict {
        HostVerdict::Refuse => EffectiveVerdict::Refuse,
        HostVerdict::Prompt => EffectiveVerdict::Prompt,
        HostVerdict::Run => match advisory {
            AdvisoryOutcome::Hold { .. } => EffectiveVerdict::Prompt,
            AdvisoryOutcome::NoOpinion | AdvisoryOutcome::Advise { .. } => EffectiveVerdict::Run,
        },
    }
}

pub struct ActionReview;

impl ActionReview {
    pub const HANDLERS: &'static [&'static str] = &["onBeforeToolCall", "toolReviewStatus"];

    /// Advisory before-tool-call evaluation combined with the authoritative
    /// `host_verdict`. Never weakens `HostVerdict::Refuse` or `HostVerdict::Prompt`.
    pub async fn review_before_tool_call<H: Host>(
        host: &H,
        pending: &PendingToolCall,
        host_verdict: HostVerdict,
    ) -> Result<ReviewAuditRecord, PackageError> {
        if !host.has_capability("sessions.read") || !host.has_capability("model.call") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read and model.call capabilities are required",
            ));
        }

        let reviewed_tools = host
            .setting("reviewed-tools")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "write-and-external".to_owned());

        let should_review = match reviewed_tools.as_str() {
            "all" => true,
            _ => !matches!(pending.effect_class, ToolEffectClass::ReadOnly),
        };

        let mode = host
            .setting("mode")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "recommend".to_owned());
        let fail_closed = host
            .setting("fail-closed")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let (model_decision, risk, reason, advisory) = if !should_review {
            (None, None, None, AdvisoryOutcome::NoOpinion)
        } else {
            let user_prompt = json!({
                "userRequest": pending.user_request,
                "pendingToolCall": {
                    "name": pending.tool_name,
                    "effectClass": pending.effect_class,
                    "arguments": pending.arguments,
                }
            })
            .to_string();

            match host
                .model_complete(&pending.session_id, REVIEW_POLICY, &user_prompt)
                .await
                .and_then(|raw| parse_verdict(&raw))
            {
                Ok(verdict) => {
                    let outcome = match (verdict.decision, mode.as_str()) {
                        (ModelDecision::Deny, "recommend-and-hold") => AdvisoryOutcome::Hold {
                            code: "action_review/denied".to_owned(),
                            risk: Some(verdict.risk),
                            reason: verdict
                                .reason
                                .clone()
                                .unwrap_or_else(|| "reviewer advised against this call".to_owned()),
                        },
                        _ => AdvisoryOutcome::Advise {
                            risk: verdict.risk,
                            model_decision: verdict.decision,
                            reason: verdict.reason.clone(),
                        },
                    };
                    (
                        Some(verdict.decision),
                        Some(verdict.risk),
                        verdict.reason,
                        outcome,
                    )
                }
                Err(err) => {
                    let outcome = if fail_closed {
                        AdvisoryOutcome::Hold {
                            code: "action_review/failed".to_owned(),
                            risk: None,
                            reason: err.detail.clone(),
                        }
                    } else {
                        AdvisoryOutcome::NoOpinion
                    };
                    (None, None, Some(err.detail), outcome)
                }
            }
        };

        // CRITICAL: intersect with authoritative host policy. Refuse ALWAYS stays Refuse.
        let effective_verdict = combine_with_host_policy(host_verdict, &advisory);

        let record = ReviewAuditRecord {
            call_id: pending.call_id.clone(),
            session_id: pending.session_id.clone(),
            tool_name: pending.tool_name.clone(),
            model_decision,
            risk,
            reason,
            advisor_outcome: advisory,
            host_verdict,
            effective_verdict,
            evaluated_at_ms: host.now_ms(),
        };

        let val = serde_json::to_value(&record)
            .map_err(|_| PackageError::invalid("failed to serialize review audit record"))?;
        let key = format!("review/{}/{}", pending.session_id, pending.call_id);
        host.storage_set(&key, val, None).await?;
        append_session_review(host, &pending.session_id, &pending.call_id).await?;

        Ok(record)
    }

    /// Readonly agent tool `review-status` returning stored review verdicts for a session.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        if call.contribution_id != "review-status" {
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
        let target_session = call
            .input
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or(call.session_id.as_deref())
            .ok_or_else(|| PackageError::invalid("sessionId is required"))?;

        if !host.session_exists(target_session).await? {
            return Err(PackageError::new(
                "not_found",
                "session not found or inaccessible",
            ));
        }

        let idx_key = format!("session/{target_session}/reviews");
        let ids: Vec<String> = match host.storage_get(&idx_key).await? {
            Some(stored) => stored
                .value
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            None => Vec::new(),
        };

        let mut items = Vec::new();
        for cid in ids {
            if let Some(rec) = host
                .storage_get(&format!("review/{target_session}/{cid}"))
                .await?
            {
                items.push(rec.value);
            }
        }
        Ok(json!({ "sessionId": target_session, "reviews": items }))
    }

    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_capability("sessions.read") {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_sessions_read_missing".to_owned(),
            });
        }
        if !host.has_capability("model.call") {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_model_call_missing".to_owned(),
            });
        }
        issues
    }

    /// Cancels in-flight review requests on disable; preserves audit rows.
    pub async fn on_disable<H: Host>(host: &H) -> Result<usize, PackageError> {
        host.cancel_inflight_reviews().await
    }

    /// Wipes all review audit rows on explicit delete-data.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in ["review/", "session/"] {
            let keys = host.storage_list(prefix, 10_000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}

async fn append_session_review<H: Host>(
    host: &H,
    session_id: &str,
    call_id: &str,
) -> Result<(), PackageError> {
    let idx_key = format!("session/{session_id}/reviews");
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
    if !ids.iter().any(|existing| existing == call_id) {
        ids.push(call_id.to_owned());
        host.storage_set(&idx_key, json!(ids), rev).await?;
    }
    Ok(())
}
