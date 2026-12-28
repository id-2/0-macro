//! The single host decision function.
//!
//! `Broker::decide(actor, package, capability, target)` is the only function that admits a package call. The SDK
//! route, the HTTP route, the `ExtensionToolSet` adapter, every one of the six agent tool gates and every harness
//! tool hook call it. It returns [`Decision::Allow`] with an [`Authorized`] proof that only this module can build,
//! or [`Decision::Deny`] with one code.
//!
//! Evaluation order is fixed and the first failing factor is the recorded reason:
//! install, capability availability, team policy, grant, caller rights. A missing fact is a deny.
//! Every deny is audited. The first allow per `(install, capability)` per hour is audited.

use super::capability::{Capability, ObjectKind, Target, Validity};
use super::ids::{DecisionId, InstallId, PackageId, ProfileId, TeamId};
use super::model::{Actor, ActorKind, AuditAction, AuditEntry, AuthorityError, Grant, InstallView};
use super::ports::{
    AdapterAvailability, AuthorityAudit, AuthorityStore, CallerRights, Clock, EffectiveInstalls,
};
use chrono::{DateTime, DurationRound, TimeDelta, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;

/// Lifetime of one [`Authorized`] proof. A longer action asks again at each host effect.
pub const PROOF_TTL: TimeDelta = TimeDelta::seconds(60);

/// Outcome of one decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The call may run once against the named target.
    Allow(Box<Authorized>),
    /// The call is refused.
    Deny(Denial),
}

/// A refusal. It names a code and nothing about the object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Denial {
    /// Contract error code.
    pub code: DenyCode,
    /// Audit correlation.
    pub decision: DecisionId,
}

/// Call-time refusal codes, in evaluation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenyCode {
    /// No install of the package runs for the caller, or it is a tombstone.
    NotInstalled,
    /// The install exists and is disabled.
    Deactivated,
    /// No adapter exists for the capability in this build, or it is `secrets.use`.
    CapabilityUnavailable,
    /// A team policy denies the package or caps the capability.
    PolicyDenied,
    /// No live grant covers the target.
    PermissionDenied,
    /// The covering grant was revoked, or the install epoch moved during the decision.
    PermissionRevoked,
    /// The caller has no right on the object without the extension.
    Forbidden,
}

impl DenyCode {
    /// Contract error code.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotInstalled => "not_installed",
            Self::Deactivated => "deactivated",
            Self::CapabilityUnavailable => "capability_unavailable",
            Self::PolicyDenied => "policy_denied",
            Self::PermissionDenied => "permission_denied",
            Self::PermissionRevoked => "permission_revoked",
            Self::Forbidden => "forbidden",
        }
    }
}

/// Proof that one call on one target was allowed under one authority epoch.
///
/// Fields are private and there is no public constructor: only [`Broker::decide`] builds it. Adapters take it by
/// reference and check [`Authorized::is_current`] before each host effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authorized {
    decision: DecisionId,
    install: InstallId,
    profile: ProfileId,
    package: PackageId,
    user: RoxUserIdStr<'static>,
    capability: Capability,
    target: Target,
    authority_epoch: i64,
    decided_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl Authorized {
    /// Decision id.
    #[must_use]
    pub fn decision(&self) -> DecisionId {
        self.decision
    }

    /// Install the call runs under.
    #[must_use]
    pub fn install(&self) -> InstallId {
        self.install
    }

    /// Profile of the install.
    #[must_use]
    pub fn profile(&self) -> ProfileId {
        self.profile
    }

    /// Package.
    #[must_use]
    pub fn package(&self) -> &PackageId {
        &self.package
    }

    /// User whose rights the call uses.
    #[must_use]
    pub fn user(&self) -> &RoxUserIdStr<'static> {
        &self.user
    }

    /// Capability.
    #[must_use]
    pub fn capability(&self) -> Capability {
        self.capability
    }

    /// The one target the proof covers.
    #[must_use]
    pub fn target(&self) -> &Target {
        &self.target
    }

    /// Authority epoch at decision time.
    #[must_use]
    pub fn authority_epoch(&self) -> i64 {
        self.authority_epoch
    }

    /// Whether the proof still holds: same epoch as the install now, and not expired.
    /// A revocation adds 1 to the epoch, so every proof minted before it fails here on the next effect.
    #[must_use]
    pub fn is_current(&self, install_epoch: i64, now: DateTime<Utc>) -> bool {
        self.authority_epoch == install_epoch && now < self.expires_at
    }
}

/// The permission broker.
pub struct Broker {
    installs: Arc<dyn EffectiveInstalls>,
    store: Arc<dyn AuthorityStore>,
    rights: Arc<dyn CallerRights>,
    adapters: Arc<dyn AdapterAvailability>,
    audit: Arc<dyn AuthorityAudit>,
    clock: Arc<dyn Clock>,
}

impl Broker {
    /// Compose a broker.
    #[must_use]
    pub fn new(
        installs: Arc<dyn EffectiveInstalls>,
        store: Arc<dyn AuthorityStore>,
        rights: Arc<dyn CallerRights>,
        adapters: Arc<dyn AdapterAvailability>,
        audit: Arc<dyn AuthorityAudit>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            installs,
            store,
            rights,
            adapters,
            audit,
            clock,
        }
    }

    /// Decide one call. The only entry point for package calls.
    ///
    /// # Errors
    ///
    /// [`AuthorityError::HostUnavailable`] when a port or the audit journal fails. The call is refused then too.
    #[tracing::instrument(skip_all, fields(package = %package, capability = capability.as_str()), err)]
    pub async fn decide(
        &self,
        actor: &Actor,
        package: &PackageId,
        capability: Capability,
        target: &Target,
    ) -> Result<Decision, AuthorityError> {
        let decision = DecisionId::generate();
        let now = self.clock.now();
        let outcome = self
            .evaluate(actor, package, capability, target, now)
            .await?;
        self.finalize_decision(actor, package, capability, target, decision, now, outcome)
            .await
    }

    /// Decide one call initiated by a scheduled `backgroundTask` of `install_id` (contract 8.1, C1).
    ///
    /// A `backgroundTask` has no interactive caller: it acts with the rights of the personal profile owner
    /// (`extension_profiles.user_id`). For a team profile, `model.call` is refused with `permission_denied` until a
    /// user-selection rule exists. Every refusal and first-allow-per-hour is audited.
    ///
    /// # Errors
    ///
    /// [`AuthorityError::HostUnavailable`] when a port or the audit journal fails.
    #[tracing::instrument(skip_all, fields(install = %install_id.0, capability = capability.as_str()), err)]
    pub async fn decide_background_task(
        &self,
        install_id: InstallId,
        capability: Capability,
        target: &Target,
    ) -> Result<Decision, AuthorityError> {
        let decision = DecisionId::generate();
        let now = self.clock.now();
        let Some(install) = self.installs.install(install_id).await? else {
            let mut entry = AuditEntry::new(now, AuditAction::Call);
            entry.install = Some(install_id);
            entry.capability = Some(capability);
            entry.decision_id = Some(decision);
            entry.decision = Some("deny");
            entry.result_code = Some(DenyCode::NotInstalled.as_str());
            self.audit
                .record(entry)
                .await
                .map_err(|_| AuthorityError::HostUnavailable)?;
            return Ok(Decision::Deny(Denial {
                code: DenyCode::NotInstalled,
                decision,
            }));
        };
        let package = install.package.clone();
        // C1: a team profile has no personal owner user; `model.call` from a background task is refused with
        // `permission_denied`, and any background call without a personal owner fails closed too.
        let Some(owner) = install.owner_user.clone() else {
            let mut entry = AuditEntry::new(now, AuditAction::Call);
            entry.install = Some(install.id);
            entry.profile = Some(install.profile);
            entry.package = Some(package);
            entry.capability = Some(capability);
            entry.decision_id = Some(decision);
            entry.decision = Some("deny");
            entry.result_code = Some(DenyCode::PermissionDenied.as_str());
            self.audit
                .record(entry)
                .await
                .map_err(|_| AuthorityError::HostUnavailable)?;
            return Ok(Decision::Deny(Denial {
                code: DenyCode::PermissionDenied,
                decision,
            }));
        };
        let actor = Actor {
            user: owner,
            kind: ActorKind::BackgroundTask,
            session: None,
            operation: None,
        };
        let outcome = self
            .evaluate_install(&actor, &install, &package, capability, target, now)
            .await?;
        self.finalize_decision(&actor, &package, capability, target, decision, now, outcome)
            .await
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "shared audit and proof-minting tail of decide and decide_background_task"
    )]
    async fn finalize_decision(
        &self,
        actor: &Actor,
        package: &PackageId,
        capability: Capability,
        target: &Target,
        decision: DecisionId,
        now: DateTime<Utc>,
        outcome: Evaluated,
    ) -> Result<Decision, AuthorityError> {
        let mut entry = AuditEntry::new(now, AuditAction::Call);
        entry.actor = Some(actor.user.clone());
        entry.package = Some(package.clone());
        entry.capability = Some(capability);
        entry.decision_id = Some(decision);

        match outcome {
            Evaluated::Deny { code, install } => {
                entry.install = install.as_ref().map(|view| view.0);
                entry.profile = install.as_ref().map(|view| view.1);
                entry.decision = Some("deny");
                entry.result_code = Some(code.as_str());

                // Every deny is journaled. A deny that cannot be journaled is still a refusal.
                self.audit
                    .record(entry)
                    .await
                    .map_err(|_| AuthorityError::HostUnavailable)?;
                Ok(Decision::Deny(Denial { code, decision }))
            }
            Evaluated::Allow {
                install,
                profile,
                authority_epoch,
            } => {
                entry.install = Some(install);
                entry.profile = Some(profile);
                entry.decision = Some("allow");

                // One allow row per (install, capability) per hour. The store makes the check and the write one
                // statement, so replicas do not double-write. An allow that cannot be journaled is refused.
                let hour = now
                    .duration_trunc(TimeDelta::hours(1))
                    .map_err(|_| AuthorityError::HostUnavailable)?;
                self.audit
                    .record_first_allow(entry, hour)
                    .await
                    .map_err(|_| AuthorityError::HostUnavailable)?;

                Ok(Decision::Allow(Box::new(Authorized {
                    decision,
                    install,
                    profile,
                    package: package.clone(),
                    user: actor.user.clone(),
                    capability,
                    target: target.clone(),
                    authority_epoch,
                    decided_at: now,
                    expires_at: now + PROOF_TTL,
                })))
            }
        }
    }

    /// Re-check a proof against the install's current epoch. Adapters call this before each host effect of a long
    /// action. `false` after a revocation, after removal and after the proof expired.
    ///
    /// # Errors
    ///
    /// [`AuthorityError::HostUnavailable`] when the install read fails.
    pub async fn is_current(&self, proof: &Authorized) -> Result<bool, AuthorityError> {
        let Some(install) = self.installs.install(proof.install).await? else {
            return Ok(false);
        };
        let now = self.clock.now();
        if !install.runs_at(now) || self.installs.in_safe_mode(&proof.user).await? {
            return Ok(false);
        }
        Ok(proof.is_current(install.authority_epoch, now))
    }

    async fn evaluate(
        &self,
        actor: &Actor,
        package: &PackageId,
        capability: Capability,
        target: &Target,
        now: DateTime<Utc>,
    ) -> Result<Evaluated, AuthorityError> {
        // 1. Install. The install comes from the caller's effective set, never from a request field.
        let Some(install) = self
            .installs
            .effective_install(&actor.user, package)
            .await?
        else {
            return Ok(Evaluated::deny(DenyCode::NotInstalled, None));
        };
        self.evaluate_install(actor, &install, package, capability, target, now)
            .await
    }

    async fn evaluate_install(
        &self,
        actor: &Actor,
        install: &InstallView,
        package: &PackageId,
        capability: Capability,
        target: &Target,
        now: DateTime<Utc>,
    ) -> Result<Evaluated, AuthorityError> {
        let ids = Some((install.id, install.profile));
        if install.removed {
            return Ok(Evaluated::deny(DenyCode::NotInstalled, ids));
        }
        // Safe mode of the acting user (the profile owner for a background task) switches every package off.
        if !install.runs_at(now) || self.installs.in_safe_mode(&actor.user).await? {
            return Ok(Evaluated::deny(DenyCode::Deactivated, ids));
        }

        // C1: a `backgroundTask` runs with the personal profile owner's rights; on a team profile `model.call` is
        // refused with `permission_denied`, and on a personal profile the actor must match `owner_user`.
        if actor.kind == ActorKind::BackgroundTask {
            if install.team.is_some() {
                return Ok(Evaluated::deny(DenyCode::PermissionDenied, ids));
            }
            if install.owner_user.as_ref() != Some(&actor.user) {
                return Ok(Evaluated::deny(DenyCode::PermissionDenied, ids));
            }
        }

        // 2. Capability availability. In v0.2 `secrets.use` is served strictly by the trusted server-side
        //    opaque-reference adapter (`domain::secrets`) and must carry `Target::SecretOp` on an allowlisted host.
        if !self.adapters.available(capability) {
            return Ok(Evaluated::deny(DenyCode::CapabilityUnavailable, ids));
        }
        if capability == Capability::SecretsUse && !matches!(target, Target::SecretOp { .. }) {
            return Ok(Evaluated::deny(DenyCode::PermissionDenied, ids));
        }

        // Contract 21.1 + C2: `model.call` always targets an agent session (`sessionId` required).
        if capability == Capability::ModelCall
            && !matches!(
                target,
                Target::Entity {
                    object: ObjectKind::AgentSession,
                    ..
                }
            )
        {
            return Ok(Evaluated::deny(DenyCode::PermissionDenied, ids));
        }

        // 3 and 4. Policy and grants come from one read under the install's epoch.
        let Some(snapshot) = self
            .store
            .snapshot(install.id, install.authority_epoch, &actor.user, package)
            .await?
        else {
            return Ok(Evaluated::deny(DenyCode::PermissionRevoked, ids));
        };
        if let Some(policy) = &snapshot.policy
            && !policy.admits(capability)
        {
            return Ok(Evaluated::deny(DenyCode::PolicyDenied, ids));
        }

        let grant_code = self
            .use_grant(
                &snapshot.grants,
                install.team,
                actor,
                capability,
                target,
                now,
            )
            .await?;
        if let Some(code) = grant_code {
            return Ok(Evaluated::deny(code, ids));
        }

        // 5. Caller rights. A package acts with the caller's own rights and no more.
        if !self.rights.holds(&actor.user, capability, target).await? {
            return Ok(Evaluated::deny(DenyCode::Forbidden, ids));
        }

        Ok(Evaluated::Allow {
            install: install.id,
            profile: install.profile,
            authority_epoch: install.authority_epoch,
        })
    }

    /// Find a live grant that covers the call and fits its session or operation. A `once` grant is consumed here.
    /// `None` when a grant serves the call, else the refusal code.
    async fn use_grant(
        &self,
        grants: &[Grant],
        team: Option<TeamId>,
        actor: &Actor,
        capability: Capability,
        target: &Target,
        now: DateTime<Utc>,
    ) -> Result<Option<DenyCode>, AuthorityError> {
        let covering = grants.iter().filter(|grant| {
            grant.capability == capability && grant.scope.covers_from(team, target)
        });

        let mut revoked = false;
        for grant in covering {
            if grant.revoked_at.is_some() {
                revoked = true;
                continue;
            }
            if !grant.is_live(now) {
                continue;
            }

            match grant.validity {
                Validity::Standing | Validity::Until { .. } => return Ok(None),
                Validity::Session { session } => {
                    if actor.session == Some(session) {
                        return Ok(None);
                    }
                }
                Validity::Once { operation } => {
                    // Consumed by exactly one operation: the store's compare-and-set decides between racers.
                    if actor.operation == Some(operation)
                        && self.store.consume_once(grant.id, operation, now).await?
                    {
                        return Ok(None);
                    }
                }
            }
        }

        if revoked {
            Ok(Some(DenyCode::PermissionRevoked))
        } else {
            Ok(Some(DenyCode::PermissionDenied))
        }
    }
}

enum Evaluated {
    Deny {
        code: DenyCode,
        install: Option<(InstallId, ProfileId)>,
    },
    Allow {
        install: InstallId,
        profile: ProfileId,
        authority_epoch: i64,
    },
}

impl Evaluated {
    fn deny(code: DenyCode, install: Option<(InstallId, ProfileId)>) -> Self {
        Self::Deny { code, install }
    }
}

#[cfg(test)]
mod test;
