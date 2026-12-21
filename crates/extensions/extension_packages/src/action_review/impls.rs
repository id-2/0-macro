pub use super::host::{Host, HostVerdict, PendingToolCall, Stored, ToolEffectClass};
pub use super::policy::{ModelDecision, REVIEW_POLICY, ReviewVerdict, RiskLevel, parse_verdict};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.agent.action-review";
pub const VERSION: &str = "0.1.1";
pub const ADVISOR_RULES_STORAGE_KEY: &str = "advisor/rules";
pub const DEFAULT_ADVISOR_TIMEOUT_MS: u64 = 500;
const MAX_RULE_PATTERN_BYTES: usize = 128;

/// Monotonic narrowing rule action. Intentionally has NO allow or override
/// variant so rules can never weaken host policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdvisorRuleAction {
    Warn,
    Hold,
}

/// User-configured monotonic narrowing rule evaluated before tool execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvisorRule {
    pub id: String,
    pub tool_pattern: String,
    pub risk_level: RiskLevel,
    pub action: AdvisorRuleAction,
    pub enabled: bool,
    pub reason: String,
}

pub fn is_valid_rule(rule: &AdvisorRule) -> bool {
    let pattern = rule.tool_pattern.trim();
    if pattern.is_empty()
        || pattern.len() > MAX_RULE_PATTERN_BYTES
        || pattern.chars().any(char::is_control)
    {
        return false;
    }
    if rule.action == AdvisorRuleAction::Hold && rule.reason.trim().is_empty() {
        return false;
    }
    true
}

pub fn matches_tool_pattern(pattern: &str, tool_name: &str) -> bool {
    let p = pattern.trim().to_ascii_lowercase();
    let t = tool_name.trim().to_ascii_lowercase();
    if p.is_empty() || t.is_empty() {
        return false;
    }
    if p == "*" {
        return true;
    }
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return t == p;
    }
    let mut remainder = t.as_str();
    if !parts[0].is_empty() {
        let Some(rest) = remainder.strip_prefix(parts[0]) else {
            return false;
        };
        remainder = rest;
    }
    let last_idx = parts.len() - 1;
    for part in &parts[1..last_idx] {
        if part.is_empty() {
            continue;
        }
        let Some(pos) = remainder.find(part) else {
            return false;
        };
        remainder = &remainder[pos + part.len()..];
    }
    if !parts[last_idx].is_empty() {
        return remainder.ends_with(parts[last_idx]);
    }
    true
}

fn risk_rank(level: RiskLevel) -> u8 {
    match level {
        RiskLevel::Low => 1,
        RiskLevel::Medium => 2,
        RiskLevel::High => 3,
    }
}

/// Evaluates enabled advisor rules against `tool_name` (monotonic narrowing only).
pub fn evaluate_rules(rules: &[AdvisorRule], tool_name: &str) -> Option<AdvisoryOutcome> {
    let mut highest_warn: Option<(RiskLevel, String)> = None;
    for rule in rules {
        if !rule.enabled || !is_valid_rule(rule) {
            continue;
        }
        if !matches_tool_pattern(&rule.tool_pattern, tool_name) {
            continue;
        }
        if rule.action == AdvisorRuleAction::Hold {
            return Some(AdvisoryOutcome::Hold {
                code: "action_review/rule-hold".to_owned(),
                risk: Some(rule.risk_level),
                reason: rule.reason.trim().to_owned(),
            });
        }
        let replace = match &highest_warn {
            None => true,
            Some((prev, _)) => risk_rank(rule.risk_level) > risk_rank(*prev),
        };
        if replace {
            highest_warn = Some((rule.risk_level, rule.reason.trim().to_owned()));
        }
    }
    highest_warn.map(|(risk, reason)| AdvisoryOutcome::Advise {
        risk,
        model_decision: ModelDecision::Deny,
        reason: if reason.is_empty() {
            None
        } else {
            Some(reason)
        },
    })
}

/// Fail-closed advisory outcome used when evaluation times out or errors.
pub fn fail_closed_outcome(detail: impl Into<String>) -> AdvisoryOutcome {
    AdvisoryOutcome::Hold {
        code: "action_review/failed".to_owned(),
        risk: None,
        reason: detail.into(),
    }
}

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

        let rules = Self::load_rules(host).await.unwrap_or_default();
        let rule_advisory = evaluate_rules(&rules, &pending.tool_name);

        let (mut model_decision, mut risk, mut reason, mut advisory) = if !should_review {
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
                        fail_closed_outcome(err.detail.clone())
                    } else {
                        AdvisoryOutcome::NoOpinion
                    };
                    (None, None, Some(err.detail), outcome)
                }
            }
        };

        // Monotonic rule narrowing: a matching Hold rule always holds Run -> Prompt,
        // even if the reviewer model allowed the call or failed open.
        if let Some(rule_outcome) = rule_advisory {
            let already_held = matches!(advisory, AdvisoryOutcome::Hold { .. });
            let no_opinion = matches!(advisory, AdvisoryOutcome::NoOpinion);
            match rule_outcome {
                AdvisoryOutcome::Hold {
                    code,
                    risk: rule_risk,
                    reason: rule_reason,
                } if !already_held => {
                    model_decision = Some(ModelDecision::Deny);
                    risk = rule_risk.or(risk);
                    reason = Some(rule_reason.clone());
                    advisory = AdvisoryOutcome::Hold {
                        code,
                        risk: rule_risk,
                        reason: rule_reason,
                    };
                }
                AdvisoryOutcome::Advise {
                    risk: rule_risk,
                    model_decision: rule_decision,
                    reason: rule_reason,
                } if no_opinion => {
                    risk = Some(rule_risk);
                    reason = rule_reason.clone();
                    advisory = AdvisoryOutcome::Advise {
                        risk: rule_risk,
                        model_decision: rule_decision,
                        reason: rule_reason,
                    };
                }
                _ => {}
            }
        }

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

    /// Loads validated monotonic narrowing advisor rules.
    pub async fn load_rules<H: Host>(host: &H) -> Result<Vec<AdvisorRule>, PackageError> {
        let Some(stored) = host.storage_get(ADVISOR_RULES_STORAGE_KEY).await? else {
            return Ok(Vec::new());
        };
        let rules: Vec<AdvisorRule> = serde_json::from_value(stored.value).unwrap_or_default();
        Ok(rules.into_iter().filter(is_valid_rule).collect())
    }

    /// Saves validated monotonic narrowing advisor rules.
    pub async fn save_rules<H: Host>(
        host: &H,
        rules: &[AdvisorRule],
    ) -> Result<u64, PackageError> {
        let mut sanitized = Vec::with_capacity(rules.len());
        for rule in rules {
            if !is_valid_rule(rule) {
                return Err(PackageError::invalid("invalid advisor rule"));
            }
            sanitized.push(AdvisorRule {
                id: rule.id.clone(),
                tool_pattern: rule.tool_pattern.trim().to_owned(),
                risk_level: rule.risk_level,
                action: rule.action,
                enabled: rule.enabled,
                reason: rule.reason.trim().to_owned(),
            });
        }
        let val = serde_json::to_value(&sanitized)
            .map_err(|_| PackageError::invalid("failed to serialize advisor rules"))?;
        host.storage_set(ADVISOR_RULES_STORAGE_KEY, val, None).await
    }

    /// Wipes all review audit rows on explicit delete-data.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in ["review/", "session/", "advisor/"] {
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
