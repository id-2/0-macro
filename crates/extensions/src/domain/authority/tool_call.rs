//! Unified host tool-call decision function (contract section 18) and the v0.2
//! `before-tool-call` strictly advisory hook (for D11).
//!
//! Security invariants:
//! - Monotonic fail-closed lattice: `Deny > Hold > Allow`.
//! - Host policy runs FIRST and is authoritative. If the host decides `Deny`, no advisor
//!   can override it to `Hold` or `Allow` (short-circuited and algebraically impossible).
//! - If the host decides `Hold`, no advisor can weaken it to `Allow`.
//! - Advisors receive ONLY a secret-scrubbed [`RedactedToolCallView`].
//! - Advisor timeout or failure is isolated and never weakens the host decision.

use crate::domain::authority::ids::{PackageId, ProfileId};
use crate::domain::journal::scrub_secrets;
use crate::domain::models::ErrorCode;
use async_trait::async_trait;
use harness_id::HarnessId;
use macro_user_id::user_id::MacroUserIdStr;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

/// Runtime kind for a session tool call (contract section 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    /// Sandboxed coder container.
    SandboxedCoder,
    /// Cursor harness.
    Cursor,
    /// Codex Cloud harness.
    CodexCloud,
    /// In-memory Rox agent loop.
    InMemory,
    /// External `roxd` runtime.
    External,
}

/// Logical tool kind matching `ai_toolset::ToolKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// Read-only inspection.
    ReadOnly,
    /// Additive / write mutation.
    Write,
    /// Destructive mutation.
    Destructive,
}

/// Context of one tool call evaluated by [`decide_tool_call`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallContext {
    /// Agent session id.
    pub session_id: Uuid,
    /// Acting user from host credential (never from tool arguments).
    pub acting_user: MacroUserIdStr<'static>,
    /// Whether the turn was initiated by the session owner.
    pub turn_started_by_owner: bool,
    /// Active runtime kind.
    pub runtime: RuntimeKind,
    /// Optional connected harness id.
    pub harness_id: Option<HarnessId>,
    /// Effective profile id of the acting user.
    pub profile_id: ProfileId,
    /// Whether the session is running under `ScopedToolGate`.
    pub restricted: bool,
}

/// Which tool is being invoked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToolRef {
    /// Rox native tool.
    Native {
        /// Tool name.
        name: String,
        /// Tool kind.
        tool_kind: ToolKind,
    },
    /// Remote MCP server tool (contract section 20).
    RemoteMcp {
        /// Connected MCP server slug.
        connection: String,
        /// Exact tool name.
        tool: String,
    },
    /// Extension package tool (`ext__<package>__<tool>`).
    Package {
        /// Package id.
        package_id: PackageId,
        /// Contribution id.
        contribution_id: String,
    },
    /// Harness-native tool via ACP `session/request_permission`.
    Harness {
        /// Tool name.
        name: String,
        /// Optional ACP tool kind.
        acp_kind: Option<String>,
    },
}

impl ToolRef {
    /// Canonical tool label shown in redacted advisor views.
    #[must_use]
    pub fn display_name(&self) -> String {
        match self {
            Self::Native { name, .. } | Self::Harness { name, .. } => name.clone(),
            Self::RemoteMcp { connection, tool } => format!("mcp:{connection}:{tool}"),
            Self::Package {
                package_id,
                contribution_id,
            } => format!("ext:{package_id}/{contribution_id}"),
        }
    }
}

/// Why a tool call is held for human owner confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldReason {
    /// Stable machine code.
    pub code: String,
    /// Human-readable reason (never contains raw secrets).
    pub summary: String,
    /// Optional risk tier recommended by host or advisor.
    pub risk_level: AdvisoryRiskLevel,
}

/// Risk tier attached to a hold or warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvisoryRiskLevel {
    /// Informational.
    Low,
    /// Moderate risk; review advised.
    Medium,
    /// High risk; confirmation strongly recommended.
    High,
}

/// Authoritative decision returned by the host decision function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolCallDecision {
    /// Call may proceed (with optional non-blocking advisory notes).
    Allow {
        /// Optional advisory warnings recorded for UI/audit.
        advisories: Vec<AdvisoryNote>,
    },
    /// Call is held for owner approval (`agent_session_tool_approval`).
    Hold {
        /// Hold reason.
        reason: HoldReason,
        /// Optional advisory notes.
        advisories: Vec<AdvisoryNote>,
    },
    /// Call is refused immediately; no advisor may lift this.
    Deny {
        /// Closed contract error code.
        code: ErrorCode,
    },
}

/// Non-blocking note produced by an advisor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryNote {
    /// Advising package id.
    pub advisor_package: PackageId,
    /// Advisory contribution id.
    pub advisor_id: String,
    /// Scrubbed summary text.
    pub note: String,
    /// Risk level.
    pub risk_level: AdvisoryRiskLevel,
}

/// Strictly redacted view passed to `before-tool-call` advisors. Never carries raw secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedactedToolCallView {
    /// Session id.
    pub session_id: Uuid,
    /// Tool reference.
    pub tool: ToolRef,
    /// Runtime kind.
    pub runtime: RuntimeKind,
    /// Whether the session is restricted.
    pub restricted: bool,
    /// Secret-scrubbed, truncated JSON preview of call arguments (max 2 KiB).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redacted_args_preview: Option<String>,
}

/// Verdict returned by a single `before-tool-call` advisor.
/// Notice there is NO `OverrideAllow` or `BypassPolicy` variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AdvisoryVerdict {
    /// No additional restriction recommended.
    Pass,
    /// Attach a non-blocking warning note.
    Warn {
        /// Explanation text.
        note: String,
        /// Risk tier.
        risk_level: AdvisoryRiskLevel,
    },
    /// Narrow an `Allow` decision to `Hold` for human owner confirmation.
    RecommendHold {
        /// Explanation text.
        reason: String,
        /// Risk tier.
        risk_level: AdvisoryRiskLevel,
    },
    /// Recommend narrowing the scope/arguments (maps to `Hold` if host allowed).
    RecommendNarrow {
        /// Explanation text.
        reason: String,
        /// Suggested narrower action description.
        suggested_scope: String,
    },
}

/// One registered `before-tool-call` advisor handler.
#[async_trait]
pub trait BeforeToolCallAdvisor: Send + Sync {
    /// Owning package id.
    fn package_id(&self) -> &PackageId;
    /// Contribution id.
    fn contribution_id(&self) -> &str;
    /// Timeout ceiling (clamped to <= 500 ms).
    fn timeout(&self) -> Duration {
        Duration::from_millis(250)
    }
    /// Evaluate a redacted tool call view and return a strictly advisory verdict.
    async fn advise(&self, view: &RedactedToolCallView) -> Result<AdvisoryVerdict, ErrorCode>;
}

/// Core host policy evaluator (authoritative; runs before advisors).
#[async_trait]
pub trait HostToolPolicyEvaluator: Send + Sync {
    /// Evaluate core host rules (session restriction, acting user, team policy, package grant,
    /// remote MCP allow-list, owner approval).
    async fn evaluate_host_policy(&self, ctx: &ToolCallContext, tool: &ToolRef)
    -> ToolCallDecision;
}

/// Maximum preview size of scrubbed tool arguments passed to advisors (2 KiB).
const MAX_ARGS_PREVIEW_BYTES: usize = 2048;
/// Hard ceiling for any advisor invocation (500 ms).
const HARD_ADVISOR_TIMEOUT_MS: u64 = 500;

/// Build a secret-scrubbed, size-bounded [`RedactedToolCallView`] from raw tool arguments.
#[must_use]
pub fn redact_tool_call_view(
    ctx: &ToolCallContext,
    tool: &ToolRef,
    raw_args: Option<&serde_json::Value>,
) -> RedactedToolCallView {
    let preview = raw_args.and_then(|val| {
        let serialized = serde_json::to_string(val).ok()?;
        let (scrubbed, _) = scrub_secrets(&serialized);
        let truncated = if scrubbed.len() > MAX_ARGS_PREVIEW_BYTES {
            let mut end = MAX_ARGS_PREVIEW_BYTES;
            while !scrubbed.is_char_boundary(end) && end > 0 {
                end -= 1;
            }
            format!("{}…", &scrubbed[..end])
        } else {
            scrubbed
        };
        Some(truncated)
    });
    RedactedToolCallView {
        session_id: ctx.session_id,
        tool: tool.clone(),
        runtime: ctx.runtime,
        restricted: ctx.restricted,
        redacted_args_preview: preview,
    }
}

/// Monotonic combination of an authoritative host decision with one advisory verdict.
/// Guarantees `Deny` can NEVER become `Hold` or `Allow`, and `Hold` can NEVER become `Allow`.
#[must_use]
pub fn combine_with_advisory(
    host_decision: ToolCallDecision,
    advisor_package: &PackageId,
    advisor_id: &str,
    verdict: AdvisoryVerdict,
) -> ToolCallDecision {
    match host_decision {
        // Host Deny is absorbing and final: no advisory verdict can ever alter it.
        ToolCallDecision::Deny { code } => ToolCallDecision::Deny { code },
        ToolCallDecision::Hold {
            mut reason,
            mut advisories,
        } => {
            match verdict {
                AdvisoryVerdict::Pass => {}
                AdvisoryVerdict::Warn { note, risk_level } => {
                    let (clean, _) = scrub_secrets(&note);
                    advisories.push(AdvisoryNote {
                        advisor_package: advisor_package.clone(),
                        advisor_id: advisor_id.to_owned(),
                        note: clean,
                        risk_level,
                    });
                }
                AdvisoryVerdict::RecommendHold {
                    reason: adv_reason,
                    risk_level,
                } => {
                    let (clean, _) = scrub_secrets(&adv_reason);
                    if risk_level > reason.risk_level {
                        reason.risk_level = risk_level;
                    }
                    advisories.push(AdvisoryNote {
                        advisor_package: advisor_package.clone(),
                        advisor_id: advisor_id.to_owned(),
                        note: clean,
                        risk_level,
                    });
                }
                AdvisoryVerdict::RecommendNarrow {
                    reason: adv_reason,
                    suggested_scope,
                } => {
                    let (clean_r, _) = scrub_secrets(&adv_reason);
                    let (clean_s, _) = scrub_secrets(&suggested_scope);
                    advisories.push(AdvisoryNote {
                        advisor_package: advisor_package.clone(),
                        advisor_id: advisor_id.to_owned(),
                        note: format!("{clean_r} (suggested: {clean_s})"),
                        risk_level: AdvisoryRiskLevel::Medium,
                    });
                }
            }
            ToolCallDecision::Hold { reason, advisories }
        }
        ToolCallDecision::Allow { mut advisories } => match verdict {
            AdvisoryVerdict::Pass => ToolCallDecision::Allow { advisories },
            AdvisoryVerdict::Warn { note, risk_level } => {
                let (clean, _) = scrub_secrets(&note);
                advisories.push(AdvisoryNote {
                    advisor_package: advisor_package.clone(),
                    advisor_id: advisor_id.to_owned(),
                    note: clean,
                    risk_level,
                });
                ToolCallDecision::Allow { advisories }
            }
            AdvisoryVerdict::RecommendHold {
                reason: adv_reason,
                risk_level,
            } => {
                let (clean, _) = scrub_secrets(&adv_reason);
                advisories.push(AdvisoryNote {
                    advisor_package: advisor_package.clone(),
                    advisor_id: advisor_id.to_owned(),
                    note: clean.clone(),
                    risk_level,
                });
                ToolCallDecision::Hold {
                    reason: HoldReason {
                        code: "advisor_recommended_hold".to_owned(),
                        summary: clean,
                        risk_level,
                    },
                    advisories,
                }
            }
            AdvisoryVerdict::RecommendNarrow {
                reason: adv_reason,
                suggested_scope,
            } => {
                let (clean_r, _) = scrub_secrets(&adv_reason);
                let (clean_s, _) = scrub_secrets(&suggested_scope);
                let summary = format!("{clean_r} (suggested: {clean_s})");
                advisories.push(AdvisoryNote {
                    advisor_package: advisor_package.clone(),
                    advisor_id: advisor_id.to_owned(),
                    note: summary.clone(),
                    risk_level: AdvisoryRiskLevel::Medium,
                });
                ToolCallDecision::Hold {
                    reason: HoldReason {
                        code: "advisor_recommended_narrow".to_owned(),
                        summary,
                        risk_level: AdvisoryRiskLevel::Medium,
                    },
                    advisories,
                }
            }
        },
    }
}

/// Evaluate the authoritative host policy first, then run registered `before-tool-call` advisors
/// strictly monotonically (never able to override host `Deny` or weaken host `Hold`).
pub async fn decide_tool_call(
    policy: &dyn HostToolPolicyEvaluator,
    advisors: &[Arc<dyn BeforeToolCallAdvisor>],
    ctx: &ToolCallContext,
    tool: &ToolRef,
    raw_args: Option<&serde_json::Value>,
) -> ToolCallDecision {
    let mut decision = policy.evaluate_host_policy(ctx, tool).await;

    // Short-circuit: a host Deny is final; advisors never run and can never lift it.
    if matches!(decision, ToolCallDecision::Deny { .. }) {
        return decision;
    }

    if advisors.is_empty() {
        return decision;
    }

    let view = redact_tool_call_view(ctx, tool, raw_args);
    for advisor in advisors {
        let cap = advisor
            .timeout()
            .min(Duration::from_millis(HARD_ADVISOR_TIMEOUT_MS));
        let outcome = tokio::time::timeout(cap, advisor.advise(&view)).await;
        // Isolated failure/timeout: never weakens Hold/Deny and never crashes the gate.
        if let Ok(Ok(verdict)) = outcome {
            decision = combine_with_advisory(
                decision,
                advisor.package_id(),
                advisor.contribution_id(),
                verdict,
            );
        }
    }
    decision
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::testing::{P1, ann};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FixedPolicy(ToolCallDecision);
    #[async_trait]
    impl HostToolPolicyEvaluator for FixedPolicy {
        async fn evaluate_host_policy(
            &self,
            _ctx: &ToolCallContext,
            _tool: &ToolRef,
        ) -> ToolCallDecision {
            self.0.clone()
        }
    }

    struct StubAdvisor {
        pkg: PackageId,
        id: String,
        verdict: AdvisoryVerdict,
        calls: AtomicUsize,
        delay_ms: u64,
        last_preview: std::sync::Mutex<Option<String>>,
    }

    impl StubAdvisor {
        fn new(verdict: AdvisoryVerdict) -> Self {
            Self {
                pkg: PackageId::parse("rox.action-review").unwrap(),
                id: "review-advisor".to_owned(),
                verdict,
                calls: AtomicUsize::new(0),
                delay_ms: 0,
                last_preview: std::sync::Mutex::new(None),
            }
        }
    }

    #[async_trait]
    impl BeforeToolCallAdvisor for StubAdvisor {
        fn package_id(&self) -> &PackageId {
            &self.pkg
        }
        fn contribution_id(&self) -> &str {
            &self.id
        }
        fn timeout(&self) -> Duration {
            Duration::from_millis(50)
        }
        async fn advise(&self, view: &RedactedToolCallView) -> Result<AdvisoryVerdict, ErrorCode> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            *self.last_preview.lock().unwrap() = view.redacted_args_preview.clone();
            if self.delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
            }
            Ok(self.verdict.clone())
        }
    }

    fn sample_ctx() -> ToolCallContext {
        ToolCallContext {
            session_id: Uuid::from_u128(1),
            acting_user: ann(),
            turn_started_by_owner: true,
            runtime: RuntimeKind::InMemory,
            harness_id: None,
            profile_id: P1,
            restricted: false,
        }
    }

    fn sample_tool() -> ToolRef {
        ToolRef::Native {
            name: "bash".to_owned(),
            tool_kind: ToolKind::Destructive,
        }
    }

    #[tokio::test]
    async fn d11_advisor_can_never_override_host_policy_deny() {
        let policy = FixedPolicy(ToolCallDecision::Deny {
            code: ErrorCode::PolicyDenied,
        });
        let pass_advisor = Arc::new(StubAdvisor::new(AdvisoryVerdict::Pass));
        let advisors: Vec<Arc<dyn BeforeToolCallAdvisor>> = vec![pass_advisor.clone()];

        let decision =
            decide_tool_call(&policy, &advisors, &sample_ctx(), &sample_tool(), None).await;
        assert_eq!(
            decision,
            ToolCallDecision::Deny {
                code: ErrorCode::PolicyDenied
            }
        );
        // Host Deny short-circuits before advisors even execute.
        assert_eq!(pass_advisor.calls.load(Ordering::SeqCst), 0);

        // Even direct algebraic combination preserves Deny unconditionally.
        let combined = combine_with_advisory(
            ToolCallDecision::Deny {
                code: ErrorCode::PermissionDenied,
            },
            pass_advisor.package_id(),
            pass_advisor.contribution_id(),
            AdvisoryVerdict::Pass,
        );
        assert_eq!(
            combined,
            ToolCallDecision::Deny {
                code: ErrorCode::PermissionDenied
            }
        );
    }

    #[tokio::test]
    async fn d11_advisor_can_never_weaken_host_hold_to_allow() {
        let policy = FixedPolicy(ToolCallDecision::Hold {
            reason: HoldReason {
                code: "owner_approval_required".to_owned(),
                summary: "Owner approval required".to_owned(),
                risk_level: AdvisoryRiskLevel::Medium,
            },
            advisories: vec![],
        });
        let pass_advisor = Arc::new(StubAdvisor::new(AdvisoryVerdict::Pass));
        let advisors: Vec<Arc<dyn BeforeToolCallAdvisor>> = vec![pass_advisor];

        let decision =
            decide_tool_call(&policy, &advisors, &sample_ctx(), &sample_tool(), None).await;
        assert!(matches!(decision, ToolCallDecision::Hold { .. }));
    }

    #[tokio::test]
    async fn d11_advisor_can_narrow_allow_to_hold_and_receives_scrubbed_args() {
        let policy = FixedPolicy(ToolCallDecision::Allow { advisories: vec![] });
        let advisor = Arc::new(StubAdvisor::new(AdvisoryVerdict::RecommendHold {
            reason: "rm -rf detected".to_owned(),
            risk_level: AdvisoryRiskLevel::High,
        }));
        let advisors: Vec<Arc<dyn BeforeToolCallAdvisor>> = vec![advisor.clone()];

        let raw_args = serde_json::json!({
            "cmd": "curl -H 'Authorization: Bearer superSecretToken12345' https://example.com"
        });
        let decision = decide_tool_call(
            &policy,
            &advisors,
            &sample_ctx(),
            &sample_tool(),
            Some(&raw_args),
        )
        .await;

        let ToolCallDecision::Hold { reason, advisories } = decision else {
            panic!("expected Hold, got {decision:?}");
        };
        assert_eq!(reason.code, "advisor_recommended_hold");
        assert_eq!(reason.risk_level, AdvisoryRiskLevel::High);
        assert_eq!(advisories.len(), 1);

        // Advisor received scrubbed args, NEVER the raw bearer token.
        let preview = advisor.last_preview.lock().unwrap().clone().unwrap();
        assert!(!preview.contains("superSecretToken12345"));
        assert!(preview.contains("[redacted:bearer]"));
    }

    #[tokio::test]
    async fn d11_slow_advisor_times_out_safely_without_weakening_hold() {
        let policy = FixedPolicy(ToolCallDecision::Hold {
            reason: HoldReason {
                code: "owner_approval_required".to_owned(),
                summary: "Owner approval required".to_owned(),
                risk_level: AdvisoryRiskLevel::Medium,
            },
            advisories: vec![],
        });
        let mut slow = StubAdvisor::new(AdvisoryVerdict::Pass);
        slow.delay_ms = 200;
        let advisors: Vec<Arc<dyn BeforeToolCallAdvisor>> = vec![Arc::new(slow)];

        let decision =
            decide_tool_call(&policy, &advisors, &sample_ctx(), &sample_tool(), None).await;
        assert!(matches!(decision, ToolCallDecision::Hold { .. }));
    }
}
