//! The host decision function of package tool calls (`inbound::agent_tools::ports::HostToolDecision`).
//!
//! A tool call names no target before its handler runs, so this gate checks what a call can be checked against
//! up front: the install is the caller's effective install of the package, enabled, at the listed generation and
//! authority epoch, and every capability the tool requires has an adapter, passes team policy and has a live
//! grant. The handler's own host effects still go through `Broker::decide` per target. Every deny is journaled;
//! the first allow per install and capability per hour is journaled. Any storage failure refuses.
//!
//! An allowed call of a `destructive` tool is held for the person's approval. Registered `beforeToolCallAdvisor`
//! contributions then run through `decide_tool_call` and can only narrow the decision.

use std::pin::Pin;
use std::sync::Arc;

use chrono::{TimeDelta, Utc};

use super::Platform;
use crate::domain::authority::capability::{Capability, CapabilityStatus};
use crate::domain::authority::ids::{InstallId, PackageId, ProfileId};
use crate::domain::authority::model::{AuditAction, AuditEntry};
use crate::domain::authority::ports::{AuthorityAudit, AuthorityStore, EffectiveInstalls};
use crate::domain::authority::tool_call::{
    AdvisoryRiskLevel, BeforeToolCallAdvisor, HoldReason, HostToolPolicyEvaluator, RuntimeKind,
    ToolCallContext, ToolCallDecision, ToolRef, decide_tool_call,
};
use crate::domain::models::ErrorCode;
use crate::inbound::agent_tools::ports::{
    HostToolDecision, PackageToolFacts, ToolClass, ToolDecision,
};

/// Hold code of a `destructive` package tool call.
pub const DESTRUCTIVE_HOLD: &str = "destructive_tool";

/// Supplies enabled `beforeToolCallAdvisor` handlers dynamically per caller profile.
pub trait AdvisorSource: Send + Sync {
    /// Returns enabled advisors for `profile_id` and `user_id`.
    fn advisors_for<'a>(
        &'a self,
        profile_id: ProfileId,
        user_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Vec<Arc<dyn BeforeToolCallAdvisor>>> + Send + 'a>>;
}

/// Optional admission hook for [`CapabilityStatus::Executor`] capabilities.
///
/// When unset on [`ToolGate`], executor capabilities remain fail-closed with
/// [`ErrorCode::CapabilityUnavailable`].
pub trait ExecutorCapabilityGuard: Send + Sync {
    /// Checks whether `capability` may be admitted for the tool call described by `facts`.
    fn admit<'a>(
        &'a self,
        facts: &'a PackageToolFacts,
        capability: Capability,
    ) -> Pin<Box<dyn Future<Output = Result<(), ErrorCode>> + Send + 'a>>;
}

/// `HostToolDecision` over the platform.
pub struct ToolGate {
    platform: Arc<Platform>,
    advisors: Vec<Arc<dyn BeforeToolCallAdvisor>>,
    advisor_source: Option<Arc<dyn AdvisorSource>>,
    executor_guard: Option<Arc<dyn ExecutorCapabilityGuard>>,
}

impl ToolGate {
    /// Over `platform`, with no advisor and fail-closed executor capability handling.
    #[must_use]
    pub fn new(platform: Arc<Platform>) -> Self {
        Self {
            platform,
            advisors: Vec::new(),
            advisor_source: None,
            executor_guard: None,
        }
    }

    /// Run `advisors` after the host allows a call.
    #[must_use]
    pub fn with_advisors(mut self, advisors: Vec<Arc<dyn BeforeToolCallAdvisor>>) -> Self {
        self.advisors = advisors;
        self
    }

    /// Load enabled `beforeToolCallAdvisor` handlers dynamically from `source`.
    #[must_use]
    pub fn with_advisor_source(mut self, source: Arc<dyn AdvisorSource>) -> Self {
        self.advisor_source = Some(source);
        self
    }

    /// Admit [`CapabilityStatus::Executor`] capabilities through `guard`.
    /// Without a guard, executor capabilities remain refused with `capability_unavailable`.
    #[must_use]
    pub fn with_executor_guard(mut self, guard: Arc<dyn ExecutorCapabilityGuard>) -> Self {
        self.executor_guard = Some(guard);
        self
    }

    async fn evaluate(&self, facts: &PackageToolFacts) -> Result<Allowed, Refusal> {
        let row = sqlx::query!(
            r#"SELECT i.package_id, i.profile_id, i.enabled, i.generation, i.authority_epoch,
                      (i.removed_at IS NOT NULL) AS "removed!",
                      (SELECT t.expires_at FROM extension_temporary_enables t
                       WHERE t.install_id = i.id AND t.closed_at IS NULL
                         AND t.armed_generation = i.generation) AS expires_at
               FROM extension_installs i WHERE i.id = $1"#,
            facts.install_id
        )
        .fetch_optional(self.platform.pool())
        .await
        .map_err(|_| Refusal::unavailable())?
        .ok_or(Refusal::of(ErrorCode::NotInstalled))?;
        let package = PackageId::parse(&row.package_id).map_err(|_| Refusal::unavailable())?;
        let mut refusal = Refusal::of(ErrorCode::NotInstalled);
        refusal.install = Some(InstallId(facts.install_id));
        refusal.profile = Some(ProfileId(row.profile_id));
        refusal.package = Some(package.clone());

        if row.removed || row.profile_id != facts.profile_id {
            return Err(refusal);
        }
        // The listed install must still be the one that runs for this caller (team install first).
        let effective = self
            .platform
            .store()
            .effective_install(&facts.user_id, &package)
            .await
            .map_err(|_| Refusal::unavailable())?;
        if effective.as_ref().map(|view| view.id.0) != Some(facts.install_id) {
            return Err(refusal);
        }
        // A temporary enable that ran out reads as off before the expiry job turns it back.
        let expired = row.expires_at.is_some_and(|at| at <= Utc::now());
        if !row.enabled || expired || row.generation != facts.generation {
            refusal.code = ErrorCode::Deactivated;
            return Err(refusal);
        }
        if row.authority_epoch != facts.authority_epoch {
            refusal.code = ErrorCode::PermissionRevoked;
            return Err(refusal);
        }

        let mut capabilities = Vec::with_capacity(facts.requires.len());
        for name in &facts.requires {
            let Some(capability) = Capability::parse(name) else {
                refusal.code = ErrorCode::CapabilityUnknown;
                return Err(refusal);
            };
            match capability.status() {
                CapabilityStatus::Enforced => {}
                CapabilityStatus::Executor => {
                    let Some(guard) = &self.executor_guard else {
                        refusal.code = ErrorCode::CapabilityUnavailable;
                        return Err(refusal);
                    };
                    if let Err(code) = guard.admit(facts, capability).await {
                        refusal.code = code;
                        refusal.capability = Some(capability);
                        return Err(refusal);
                    }
                }
                CapabilityStatus::Reserved => {
                    refusal.code = ErrorCode::CapabilityUnavailable;
                    return Err(refusal);
                }
            }
            capabilities.push(capability);
        }

        // Grants and policy under the listed epoch, in one snapshot.
        let snapshot = self
            .platform
            .authority()
            .snapshot(
                InstallId(facts.install_id),
                facts.authority_epoch,
                &facts.user_id,
                &package,
            )
            .await
            .map_err(|_| Refusal::unavailable())?;
        let Some(snapshot) = snapshot else {
            refusal.code = ErrorCode::PermissionRevoked;
            return Err(refusal);
        };
        let now = Utc::now();
        for capability in &capabilities {
            if snapshot
                .policy
                .as_ref()
                .is_some_and(|policy| !policy.admits(*capability))
            {
                refusal.code = ErrorCode::PolicyDenied;
                refusal.capability = Some(*capability);
                return Err(refusal);
            }
            let grants: Vec<_> = snapshot
                .grants
                .iter()
                .filter(|grant| grant.capability == *capability)
                .collect();
            if !grants.iter().any(|grant| grant.is_live(now)) {
                refusal.code = if grants.iter().any(|grant| grant.revoked_at.is_some()) {
                    ErrorCode::PermissionRevoked
                } else {
                    ErrorCode::PermissionDenied
                };
                refusal.capability = Some(*capability);
                return Err(refusal);
            }
        }
        Ok(Allowed {
            capabilities,
            package,
        })
    }

    async fn journal(&self, facts: &PackageToolFacts, outcome: &Result<Allowed, Refusal>) -> bool {
        let now = Utc::now();
        let base = |capability: Option<Capability>| {
            let mut entry = AuditEntry::new(now, AuditAction::Call);
            entry.actor = Some(facts.user_id.clone());
            entry.install = Some(InstallId(facts.install_id));
            entry.profile = Some(ProfileId(facts.profile_id));
            entry.capability = capability;
            entry
        };
        match outcome {
            Err(refusal) => {
                let mut entry = base(refusal.capability);
                entry.package = refusal.package.clone();
                entry.decision = Some("deny");
                entry.result_code = Some(refusal.code.as_str());
                self.platform.authority().record(entry).await.is_ok()
            }
            Ok(Allowed { capabilities, .. }) => {
                let Ok(hour) = chrono::DurationRound::duration_trunc(now, TimeDelta::hours(1))
                else {
                    return false;
                };
                for capability in capabilities {
                    let mut entry = base(Some(*capability));
                    entry.decision = Some("allow");
                    if self
                        .platform
                        .authority()
                        .record_first_allow(entry, hour)
                        .await
                        .is_err()
                    {
                        return false;
                    }
                }
                true
            }
        }
    }
}

/// A call the grants allow.
struct Allowed {
    capabilities: Vec<Capability>,
    package: PackageId,
}

/// A refused tool call and what the deny row records.
struct Refusal {
    code: ErrorCode,
    install: Option<InstallId>,
    profile: Option<ProfileId>,
    package: Option<PackageId>,
    capability: Option<Capability>,
}

impl Refusal {
    fn of(code: ErrorCode) -> Self {
        Self {
            code,
            install: None,
            profile: None,
            package: None,
            capability: None,
        }
    }

    fn unavailable() -> Self {
        Self::of(ErrorCode::HostUnavailable)
    }
}

impl HostToolDecision for ToolGate {
    fn decide<'a>(
        &'a self,
        facts: &'a PackageToolFacts,
    ) -> Pin<Box<dyn Future<Output = ToolDecision> + Send + 'a>> {
        Box::pin(async move {
            let outcome = self.evaluate(facts).await;
            // A decision that cannot be journaled is refused.
            if !self.journal(facts, &outcome).await {
                return ToolDecision::Refuse {
                    code: ErrorCode::HostUnavailable,
                };
            }
            match outcome {
                Ok(allowed) => {
                    let dynamic = match &self.advisor_source {
                        Some(source) => {
                            source
                                .advisors_for(ProfileId(facts.profile_id), facts.user_id.as_ref())
                                .await
                        }
                        None => Vec::new(),
                    };
                    if dynamic.is_empty() {
                        narrow(facts, allowed.package, &self.advisors).await
                    } else {
                        let mut combined =
                            Vec::with_capacity(self.advisors.len() + dynamic.len());
                        combined.extend(self.advisors.iter().cloned());
                        combined.extend(dynamic);
                        narrow(facts, allowed.package, &combined).await
                    }
                }
                Err(refusal) => ToolDecision::Refuse { code: refusal.code },
            }
        })
    }
}

/// The host decision of a call the grants allow: `destructive` holds, anything else runs.
#[must_use]
pub fn host_decision(class: ToolClass) -> ToolCallDecision {
    match class {
        ToolClass::Destructive => ToolCallDecision::Hold {
            reason: HoldReason {
                code: DESTRUCTIVE_HOLD.to_owned(),
                summary: "This extension tool overwrites or removes data.".to_owned(),
                risk_level: AdvisoryRiskLevel::High,
            },
            advisories: Vec::new(),
        },
        ToolClass::ReadOnly | ToolClass::Additive => ToolCallDecision::Allow {
            advisories: Vec::new(),
        },
    }
}

/// The fixed host decision `decide_tool_call` starts from.
struct Decided(ToolCallDecision);

#[async_trait::async_trait]
impl HostToolPolicyEvaluator for Decided {
    async fn evaluate_host_policy(&self, _: &ToolCallContext, _: &ToolRef) -> ToolCallDecision {
        self.0.clone()
    }
}

/// Apply the destructive hold and the advisors to a call the grants allow. Advisors only narrow; they never
/// see arguments.
pub async fn narrow(
    facts: &PackageToolFacts,
    package_id: PackageId,
    advisors: &[Arc<dyn BeforeToolCallAdvisor>],
) -> ToolDecision {
    let host = host_decision(facts.class);
    let decision = if advisors.is_empty() {
        host
    } else {
        let context = ToolCallContext {
            session_id: facts.session_id.unwrap_or_default(),
            acting_user: facts.user_id.clone(),
            turn_started_by_owner: true,
            runtime: RuntimeKind::InMemory,
            harness_id: None,
            profile_id: ProfileId(facts.profile_id),
            restricted: false,
        };
        let tool = ToolRef::Package {
            package_id,
            contribution_id: facts.contribution_id.clone(),
        };
        decide_tool_call(&Decided(host), advisors, &context, &tool, None).await
    };
    match decision {
        ToolCallDecision::Allow { .. } => ToolDecision::Run,
        ToolCallDecision::Hold { reason, .. } => ToolDecision::Hold {
            reason: reason.code,
        },
        ToolCallDecision::Deny { code } => ToolDecision::Refuse { code },
    }
}
