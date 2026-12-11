//! Consent bound to a plan digest, grants written from a consent, and revocation.
//!
//! A consent is a stored row in which a person in a signed-in session approved one plan digest. A model argument,
//! a tool argument or an MCP client prompt never creates one: a program gets `program_cannot_consent`.
//! `apply` turns an unused consent into grants in one transaction. Revocation needs no consent, adds 1 to the
//! install's authority epoch in the same transaction, then cancels in-flight calls, stops listeners and leaves the
//! affected leases in `stopping` for the lease engine.

use super::capability::{Capability, Validity};
use super::ids::{ConsentId, InstallId, LeaseId, OperationId, PlanDigest};
use super::model::{
    Actor, ActorKind, Audience, AuditAction, AuditEntry, AuthorityError, Grant, PlanForConsent,
};
use super::ports::{
    AuthorityAudit, AuthorityStore, Clock, EffectiveInstalls, InFlightCalls, ListenerRegistry,
    PlanReader, ProfileAccess,
};
use chrono::TimeDelta;
use std::sync::Arc;

/// Longest `until` validity for a capability that never takes a standing grant.
pub const MAX_NON_STANDING_UNTIL: TimeDelta = TimeDelta::hours(24);

/// What a revocation did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokeOutcome {
    /// Capabilities the request named.
    pub capabilities: Vec<Capability>,
    /// Number of grant rows revoked by this call. 0 on a repeat.
    pub revoked_grants: usize,
    /// Install epoch after the revocation.
    pub authority_epoch: i64,
    /// Leases moved to `stopping`. The lease engine closes them.
    pub stopping_leases: Vec<LeaseId>,
    /// In-flight calls cancelled.
    pub calls_cancelled: usize,
    /// Listeners unregistered.
    pub listeners_stopped: usize,
    /// Milliseconds from commit to the last cancelled call and stopped listener.
    pub stop_ms: i64,
}

/// Ports the consent service needs, supplied by the composition root.
pub struct ConsentPorts {
    /// Plan rows (lifecycle).
    pub plans: Arc<dyn PlanReader>,
    /// Profile rights (lifecycle).
    pub profiles: Arc<dyn ProfileAccess>,
    /// Install rows (lifecycle).
    pub installs: Arc<dyn EffectiveInstalls>,
    /// Grants, consents, policies, revocations.
    pub store: Arc<dyn AuthorityStore>,
    /// The mediator's in-flight calls.
    pub calls: Arc<dyn InFlightCalls>,
    /// Event and timer registrations (lifecycle).
    pub listeners: Arc<dyn ListenerRegistry>,
    /// Audit journal.
    pub audit: Arc<dyn AuthorityAudit>,
    /// Wall time.
    pub clock: Arc<dyn Clock>,
}

/// Consent, grant and revocation.
pub struct ConsentService {
    plans: Arc<dyn PlanReader>,
    profiles: Arc<dyn ProfileAccess>,
    installs: Arc<dyn EffectiveInstalls>,
    store: Arc<dyn AuthorityStore>,
    calls: Arc<dyn InFlightCalls>,
    listeners: Arc<dyn ListenerRegistry>,
    audit: Arc<dyn AuthorityAudit>,
    clock: Arc<dyn Clock>,
}

impl ConsentService {
    /// Compose the service.
    #[must_use]
    pub fn new(ports: ConsentPorts) -> Self {
        Self {
            plans: ports.plans,
            profiles: ports.profiles,
            installs: ports.installs,
            store: ports.store,
            calls: ports.calls,
            listeners: ports.listeners,
            audit: ports.audit,
            clock: ports.clock,
        }
    }

    /// Record that a person approved the plan `operation` with exactly `digest`.
    ///
    /// # Errors
    ///
    /// `program_cannot_consent`, `not_found` (missing or foreign plan), `plan_expired`, `plan_stale`,
    /// `invalid_input` (a grant breaks a vocabulary rule), `forbidden` (a team grant by a non-admin),
    /// `policy_denied`, `host_unavailable`.
    pub async fn consent(
        &self,
        actor: &Actor,
        operation: OperationId,
        digest: PlanDigest,
    ) -> Result<ConsentId, AuthorityError> {
        if actor.kind != ActorKind::PersonInSession {
            return Err(AuthorityError::ProgramCannotConsent);
        }

        let plan = self.readable_plan(actor, operation).await?;
        let now = self.clock.now();
        if plan.expires_at <= now {
            return Err(AuthorityError::PlanExpired);
        }
        if plan.digest != digest {
            return Err(AuthorityError::PlanStale);
        }

        self.check_grant_requests(actor, &plan, now).await?;

        let consent = self
            .store
            .record_consent(
                operation,
                digest,
                plan.profile,
                &plan.package,
                &plan.grants,
                &actor.user,
                now,
                plan.expires_at,
            )
            .await?;

        let mut entry = AuditEntry::new(now, AuditAction::Consent);
        entry.actor = Some(actor.user.clone());
        entry.profile = Some(plan.profile);
        entry.package = Some(plan.package.clone());
        entry.operation = Some(operation);
        self.audit
            .record(entry)
            .await
            .map_err(|_| AuthorityError::HostUnavailable)?;

        Ok(consent)
    }

    /// Write the grants of plan `operation` for `install` from its consent. Called by the lifecycle `apply`.
    /// A program may call it: the consent row, not the caller, carries the person's approval.
    ///
    /// # Errors
    ///
    /// `consent_missing` when no unused, unexpired consent matches `digest` (a changed digest included),
    /// `not_found`, `host_unavailable`.
    pub async fn apply_grants(
        &self,
        actor: &Actor,
        operation: OperationId,
        digest: PlanDigest,
        install: InstallId,
    ) -> Result<Vec<Grant>, AuthorityError> {
        let plan = self.readable_plan(actor, operation).await?;
        if plan.digest != digest {
            return Err(AuthorityError::ConsentMissing);
        }

        let now = self.clock.now();
        let grants = self
            .store
            .consume_consent_and_grant(operation, digest, install, &plan.grants, now)
            .await?;

        for grant in &grants {
            let mut entry = AuditEntry::new(now, AuditAction::Grant);
            entry.actor = Some(actor.user.clone());
            entry.install = Some(install);
            entry.profile = Some(plan.profile);
            entry.package = Some(plan.package.clone());
            entry.capability = Some(grant.capability);
            entry.operation = Some(operation);
            self.audit
                .record(entry)
                .await
                .map_err(|_| AuthorityError::HostUnavailable)?;
        }

        Ok(grants)
    }

    /// Revoke `capabilities` of `install`. Takes effect on the next call: the epoch moves in the same transaction.
    ///
    /// # Errors
    ///
    /// `not_found` (missing or foreign install), `not_installed` (a tombstone), `invalid_input` (no capability),
    /// `idempotency_key_reused`, `host_unavailable`.
    pub async fn revoke(
        &self,
        actor: &Actor,
        operation: OperationId,
        install: InstallId,
        capabilities: &[Capability],
    ) -> Result<RevokeOutcome, AuthorityError> {
        if capabilities.is_empty() {
            return Err(AuthorityError::InvalidInput);
        }
        let Some(view) = self.installs.install(install).await? else {
            return Err(AuthorityError::NotFound);
        };
        if !self.profiles.can_manage(&actor.user, view.profile).await? {
            return Err(AuthorityError::NotFound);
        }
        if view.removed {
            return Err(AuthorityError::NotInstalled);
        }

        let commit = self
            .store
            .revoke(
                operation,
                install,
                capabilities,
                &actor.user,
                self.clock.now(),
            )
            .await?;

        if !commit.repeated {
            let mut entry = AuditEntry::new(commit.committed_at, AuditAction::Revoke);
            entry.actor = Some(actor.user.clone());
            entry.install = Some(install);
            entry.profile = Some(view.profile);
            entry.package = Some(view.package.clone());
            entry.operation = Some(operation);
            entry.detail = vec![("grants_revoked", count(commit.revoked.len()))];
            self.audit
                .record(entry)
                .await
                .map_err(|_| AuthorityError::HostUnavailable)?;
        }

        // Effects after commit. New calls already fail on the epoch; these stop work that started before it.
        // Both ports return only when the work has stopped, so the clock reading after them bounds the delay.
        let calls_cancelled = self
            .calls
            .cancel_below(install, commit.authority_epoch)
            .await;
        let listeners_stopped = self.listeners.stop_requiring(install, capabilities).await;
        let finished = self.clock.now();
        let stop_ms = (finished - commit.committed_at).num_milliseconds();

        let mut applied = AuditEntry::new(finished, AuditAction::RevocationApplied);
        applied.actor = Some(actor.user.clone());
        applied.install = Some(install);
        applied.profile = Some(view.profile);
        applied.package = Some(view.package.clone());
        applied.operation = Some(operation);
        applied.detail = vec![
            ("stop_ms", stop_ms),
            ("calls_cancelled", count(calls_cancelled)),
            ("listeners_stopped", count(listeners_stopped)),
            ("leases_stopping", count(commit.stopping.len())),
        ];
        self.audit
            .record(applied)
            .await
            .map_err(|_| AuthorityError::HostUnavailable)?;

        Ok(RevokeOutcome {
            capabilities: capabilities.to_vec(),
            revoked_grants: commit.revoked.len(),
            authority_epoch: commit.authority_epoch,
            stopping_leases: commit.stopping,
            calls_cancelled,
            listeners_stopped,
            stop_ms,
        })
    }

    /// The plan, if it exists and the caller may manage its profile. A foreign plan reads as missing.
    async fn readable_plan(
        &self,
        actor: &Actor,
        operation: OperationId,
    ) -> Result<PlanForConsent, AuthorityError> {
        let Some(plan) = self.plans.plan(operation).await? else {
            return Err(AuthorityError::NotFound);
        };
        if !self.profiles.can_manage(&actor.user, plan.profile).await? {
            return Err(AuthorityError::NotFound);
        }
        Ok(plan)
    }

    /// Vocabulary, audience and policy rules for every grant a plan would write.
    async fn check_grant_requests(
        &self,
        actor: &Actor,
        plan: &PlanForConsent,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), AuthorityError> {
        for request in &plan.grants {
            // Every capability must carry a scope form that it permits (e.g. `secrets.use` requires
            // `Scope::SecretOperation` with non-empty `secret_ref` and `allowed_hosts`).
            if !request.capability.allows_scope(&request.scope) {
                return Err(AuthorityError::InvalidInput);
            }

            if !request.capability.allows_standing() {
                match request.validity {
                    Validity::Standing => return Err(AuthorityError::InvalidInput),
                    Validity::Until { at } if at > now + MAX_NON_STANDING_UNTIL => {
                        return Err(AuthorityError::InvalidInput);
                    }
                    _ => {}
                }
            }

            if request.audience == Audience::Team {
                let Some(team) = plan.team else {
                    return Err(AuthorityError::InvalidInput);
                };
                if !self.profiles.is_team_admin(&actor.user, team).await? {
                    return Err(AuthorityError::Forbidden);
                }
            }
        }

        let policy = self
            .store
            .policy(&actor.user, plan.team, &plan.package)
            .await?;
        if let Some(policy) = policy {
            let refused = plan
                .grants
                .iter()
                .any(|request| !policy.admits(request.capability));
            if refused {
                return Err(AuthorityError::PolicyDenied);
            }
        }

        Ok(())
    }
}

/// An audit detail number. Counts here are small; a count past `i64::MAX` saturates.
fn count(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod test;
