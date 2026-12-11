//! The host decision function of package tool calls (`inbound::agent_tools::ports::HostToolDecision`).
//!
//! A tool call names no target before its handler runs, so this gate checks what a call can be checked against
//! up front: the install is the caller's effective install of the package, enabled, at the listed generation and
//! authority epoch, and every capability the tool requires has an adapter, passes team policy and has a live
//! grant. The handler's own host effects still go through `Broker::decide` per target. Every deny is journaled;
//! the first allow per install and capability per hour is journaled. Any storage failure refuses.

use std::pin::Pin;
use std::sync::Arc;

use chrono::{TimeDelta, Utc};

use super::Platform;
use crate::domain::authority::capability::{Capability, CapabilityStatus};
use crate::domain::authority::ids::{InstallId, PackageId, ProfileId};
use crate::domain::authority::model::{AuditAction, AuditEntry};
use crate::domain::authority::ports::{AuthorityAudit, AuthorityStore, EffectiveInstalls};
use crate::domain::models::ErrorCode;
use crate::inbound::agent_tools::ports::{HostToolDecision, PackageToolFacts, ToolDecision};

/// `HostToolDecision` over the platform.
pub struct ToolGate {
    platform: Arc<Platform>,
}

impl ToolGate {
    /// Over `platform`.
    #[must_use]
    pub fn new(platform: Arc<Platform>) -> Self {
        Self { platform }
    }

    async fn evaluate(&self, facts: &PackageToolFacts) -> Result<Vec<Capability>, Refusal> {
        let row = sqlx::query!(
            r#"SELECT package_id, profile_id, enabled, generation, authority_epoch,
                      (removed_at IS NOT NULL) AS "removed!"
               FROM extension_installs WHERE id = $1"#,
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
        if !row.enabled || row.generation != facts.generation {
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
            if capability.status() != CapabilityStatus::Enforced {
                refusal.code = ErrorCode::CapabilityUnavailable;
                return Err(refusal);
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
        refusal.code = ErrorCode::HostUnavailable;
        Ok(capabilities)
    }

    async fn journal(
        &self,
        facts: &PackageToolFacts,
        outcome: &Result<Vec<Capability>, Refusal>,
    ) -> bool {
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
            Ok(capabilities) => {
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
                Ok(_) => ToolDecision::Run,
                Err(refusal) => ToolDecision::Refuse { code: refusal.code },
            }
        })
    }
}
