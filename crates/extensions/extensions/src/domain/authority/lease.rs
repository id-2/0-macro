//! Registry rows for host-created resources (published addresses, processes, computer control).
//!
//! The lease id is the only fence. A lease is opened for one `(machine, resource_key)`, where the machine is the
//! [`HarnessId`] the runtime registers with at the runtime gateway (`agent_harness::outbound::runtime_registry`
//! keys live connections by it). Every command and every store update names the lease id and the state it
//! expects, so a delayed stop of an old lease never touches a newer lease of the same owner and port, and two
//! threads never share one resource key: the second gets `resource_busy` and no lease id.
//!
//! v0.1 implements the row, the pure [`transition`], verification through a second path, stop, the sweep and the
//! removal rule. The executor messages (`Apply`, `Observe`, `Stop`, `Inventory`) arrive with a new
//! `ToRuntimeMessage` variant; until then [`ExecutorChannel`] and [`ResourceObserver`] have no production adapter.

use super::capability::{Capability, Target};
use super::decide::Authorized;
use super::ids::{InstallId, LeaseId, OperationId, PackageId, ProfileId, TeamId};
use super::model::{Actor, AuditAction, AuditEntry, AuthorityError};
use super::ports::{
    AuthorityAudit, Clock, EffectiveInstalls, ExecutorAnswer, ExecutorChannel, LeaseStore,
    ResourceObserver,
};
use chrono::{DateTime, TimeDelta, Utc};
use harness_id::HarnessId;
use rox_user_id::user_id::RoxUserIdStr;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

/// Longest lease.
pub const MAX_LEASE: TimeDelta = TimeDelta::seconds(3600);
/// Terminal rows and their revocation marks are kept this long.
pub const TERMINAL_RETENTION: TimeDelta = TimeDelta::days(30);
/// Rows one sweep pass handles per query.
pub const SWEEP_BATCH: i64 = 100;

/// Lease state. `released`, `expired` and `failed` are terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseState {
    /// Row committed, nothing sent.
    Intent,
    /// Apply sent to the executor.
    Applying,
    /// The executor acknowledged; not yet observed.
    Unverified,
    /// Observed through a second path with a matching instance. Data flows only here.
    Active,
    /// Outcome unknown. Blocks the resource key until reconciled.
    Unknown,
    /// Stop recorded; cleanup not yet verified.
    Stopping,
    /// Cleaned up.
    Released,
    /// Cleaned up after its deadline.
    Expired,
    /// The executor was unreachable for cleanup. The obligation stays with the host.
    CleanupDue,
    /// Apply refused.
    Failed,
}

impl LeaseState {
    /// Stored value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Intent => "intent",
            Self::Applying => "applying",
            Self::Unverified => "unverified",
            Self::Active => "active",
            Self::Unknown => "unknown",
            Self::Stopping => "stopping",
            Self::Released => "released",
            Self::Expired => "expired",
            Self::CleanupDue => "cleanup_due",
            Self::Failed => "failed",
        }
    }

    /// Parse a stored value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Intent,
            Self::Applying,
            Self::Unverified,
            Self::Active,
            Self::Unknown,
            Self::Stopping,
            Self::Released,
            Self::Expired,
            Self::CleanupDue,
            Self::Failed,
        ]
        .into_iter()
        .find(|state| state.as_str() == value)
    }

    /// Whether the state has no outgoing transition.
    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Released | Self::Expired | Self::Failed)
    }
}

/// Why a lease is stopping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// The owner asked.
    Requested,
    /// A grant was revoked.
    Revoked,
    /// The deadline passed.
    Deadline,
    /// The package was removed.
    Removed,
}

impl StopReason {
    /// Stored value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Revoked => "revoked",
            Self::Deadline => "deadline",
            Self::Removed => "removed",
        }
    }

    /// Parse a stored value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Requested,
            Self::Revoked,
            Self::Deadline,
            Self::Removed,
        ]
        .into_iter()
        .find(|reason| reason.as_str() == value)
    }
}

/// Proof that a second path observed the resource with the lease's instance. Only [`LeaseService::verify`] builds
/// it, so no activation handler or package callback can set a lease `active`.
#[derive(Debug, PartialEq, Eq)]
pub struct Verified(());

/// Inputs of [`transition`].
#[derive(Debug, PartialEq, Eq)]
pub enum LeaseEvent {
    /// Apply left the host.
    ApplySent,
    /// The executor refused apply.
    ApplyRefused,
    /// The executor acknowledged apply.
    Acked,
    /// No ack before the deadline.
    AckDeadlinePassed,
    /// The second path confirmed the instance.
    Verified(Verified),
    /// The second path saw no resource or another instance.
    VerifyFailed,
    /// Stop recorded for any reason.
    StopRequested,
    /// The executor was unreachable for a stop.
    ExecutorUnreachable,
    /// The resource is gone. `deadline` marks a stop that the deadline caused.
    CleanupVerified {
        /// Whether the deadline caused the stop.
        deadline: bool,
    },
    /// Reconnect inventory lists the lease.
    InventoryPresent,
    /// Reconnect inventory does not list the lease.
    InventoryAbsent,
}

/// The lease state machine. `None` means the event does not apply and changes nothing.
#[must_use]
pub fn transition(state: LeaseState, event: &LeaseEvent) -> Option<LeaseState> {
    use LeaseEvent as E;
    use LeaseState as S;

    match (state, event) {
        (S::Intent, E::ApplySent) => Some(S::Applying),
        (S::Intent | S::Applying, E::ApplyRefused) => Some(S::Failed),
        // Nothing left the host, so there is nothing to clean up.
        (S::Intent, E::StopRequested) => Some(S::Released),
        (S::Applying, E::Acked) => Some(S::Unverified),
        (S::Applying, E::AckDeadlinePassed) => Some(S::Unknown),
        (S::Unverified | S::Active, E::Verified(_)) => Some(S::Active),
        (S::Unverified | S::Active, E::VerifyFailed) => Some(S::Unknown),
        (S::Unknown, E::InventoryPresent) => Some(S::Unverified),
        (S::Unknown, E::InventoryAbsent) => Some(S::Released),
        (S::Applying | S::Unverified | S::Active | S::Unknown, E::StopRequested) => {
            Some(S::Stopping)
        }
        (S::Stopping, E::ExecutorUnreachable) => Some(S::CleanupDue),
        (S::Stopping | S::CleanupDue, E::CleanupVerified { deadline: true }) => Some(S::Expired),
        (S::Stopping | S::CleanupDue, E::CleanupVerified { deadline: false }) => Some(S::Released),
        _ => None,
    }
}

/// What started the work that holds the lease. Two threads of one user are two origins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaseOrigin {
    /// Agent session.
    pub session: Option<Uuid>,
    /// Task document id.
    pub task: Option<String>,
}

/// Per-install limits checked inside the create transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaseLimits {
    /// Non-terminal leases one install may hold.
    pub live_per_install: i64,
}

impl LeaseLimits {
    /// v0.1 default.
    pub const DEFAULT: Self = Self {
        live_per_install: 5,
    };
}

/// One `extension_leases` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseRow {
    /// Lease id: the fence.
    pub id: LeaseId,
    /// Caller idempotency key. A retry returns the same row.
    pub operation: OperationId,
    /// Install, never the package id alone.
    pub install: InstallId,
    /// Package.
    pub package: PackageId,
    /// Package version.
    pub package_version: String,
    /// Profile.
    pub profile: ProfileId,
    /// Owner.
    pub user: RoxUserIdStr<'static>,
    /// Team of the profile.
    pub team: Option<TeamId>,
    /// Session or task that holds it.
    pub origin: LeaseOrigin,
    /// The runtime's harness id.
    pub machine: HarnessId,
    /// For example `network_publish`.
    pub resource_kind: String,
    /// Canonical key, for example `serve:https:8443`.
    pub resource_key: String,
    /// Capability the lease serves. Revoking it stops the lease.
    pub capability: Capability,
    /// Always `true` in v0.1.
    pub exclusive: bool,
    /// SHA-256 of the instance key. The key itself is never stored.
    pub instance_hash: [u8; 32],
    /// Install epoch at creation.
    pub authority_epoch: i64,
    /// State.
    pub state: LeaseState,
    /// Why it is stopping, once it is.
    pub stop_reason: Option<StopReason>,
    /// First-party cleanup method and its arguments. Never package code.
    pub cleanup: serde_json::Value,
    /// Deadline.
    pub expires_at: DateTime<Utc>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// A request to open a lease. The host builds it; the machine and key come from the routed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseRequest {
    /// Caller idempotency key.
    pub operation: OperationId,
    /// Session or task.
    pub origin: LeaseOrigin,
    /// Runtime harness id.
    pub machine: HarnessId,
    /// Resource kind.
    pub resource_kind: String,
    /// Canonical resource key.
    pub resource_key: String,
    /// First-party cleanup method.
    pub cleanup: serde_json::Value,
    /// Requested lifetime, at most [`MAX_LEASE`].
    pub lifetime: TimeDelta,
}

/// Result of [`LeaseService::open`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedLease {
    /// The row.
    pub row: LeaseRow,
    /// The instance key to send to the executor with apply. `None` on an idempotent repeat: the key was minted
    /// once and only its hash is stored.
    pub instance_key: Option<[u8; 32]>,
}

/// Ports of the lease service.
pub struct LeasePorts {
    /// Lease rows.
    pub store: Arc<dyn LeaseStore>,
    /// Install rows (lifecycle).
    pub installs: Arc<dyn EffectiveInstalls>,
    /// Executor commands.
    pub executor: Arc<dyn ExecutorChannel>,
    /// Second observation path.
    pub observer: Arc<dyn ResourceObserver>,
    /// Audit journal.
    pub audit: Arc<dyn AuthorityAudit>,
    /// Wall time.
    pub clock: Arc<dyn Clock>,
}

/// The lease engine. Only it sets `active`.
pub struct LeaseService {
    store: Arc<dyn LeaseStore>,
    installs: Arc<dyn EffectiveInstalls>,
    executor: Arc<dyn ExecutorChannel>,
    observer: Arc<dyn ResourceObserver>,
    audit: Arc<dyn AuthorityAudit>,
    clock: Arc<dyn Clock>,
}

impl LeaseService {
    /// Compose the service.
    #[must_use]
    pub fn new(ports: LeasePorts) -> Self {
        Self {
            store: ports.store,
            installs: ports.installs,
            executor: ports.executor,
            observer: ports.observer,
            audit: ports.audit,
            clock: ports.clock,
        }
    }

    /// Open a lease in `intent` under a current proof for the machine.
    ///
    /// # Errors
    ///
    /// `invalid_input` (capability without a resource, bad lifetime), `permission_denied` (proof for another
    /// machine, another install epoch, or expired), `resource_busy`, `quota_exceeded`, `idempotency_key_reused`,
    /// `host_unavailable`.
    pub async fn open(
        &self,
        proof: &Authorized,
        request: LeaseRequest,
    ) -> Result<OpenedLease, AuthorityError> {
        if !proof.capability().needs_lease() {
            return Err(AuthorityError::InvalidInput);
        }
        if request.lifetime <= TimeDelta::zero() || request.lifetime > MAX_LEASE {
            return Err(AuthorityError::InvalidInput);
        }
        if proof.target()
            != (&Target::Machine {
                id: request.machine,
            })
        {
            return Err(AuthorityError::PermissionDenied);
        }

        let now = self.clock.now();
        let Some(install) = self.installs.install(proof.install()).await? else {
            return Err(AuthorityError::PermissionDenied);
        };
        if install.removed || !proof.is_current(install.authority_epoch, now) {
            return Err(AuthorityError::PermissionDenied);
        }
        // No lease for a user in safe mode, whatever proof they hold.
        if self.installs.in_safe_mode(proof.user()).await? {
            return Err(AuthorityError::PermissionDenied);
        }
        // A temporary enable bounds the lease: none after it ran out, none that outlives it.
        if install.expires_at.is_some_and(|at| at <= now) {
            return Err(AuthorityError::PermissionDenied);
        }
        let expires_at = install
            .expires_at
            .map_or(now + request.lifetime, |at| at.min(now + request.lifetime));

        let mut instance_key = [0_u8; 32];
        rand::rng().fill_bytes(&mut instance_key);
        let instance_hash: [u8; 32] = Sha256::digest(instance_key).into();

        let candidate = LeaseRow {
            id: LeaseId::generate(),
            operation: request.operation,
            install: install.id,
            package: install.package.clone(),
            package_version: install.version.clone(),
            profile: install.profile,
            user: proof.user().clone(),
            team: install.team,
            origin: request.origin,
            machine: request.machine,
            resource_kind: request.resource_kind,
            resource_key: request.resource_key,
            capability: proof.capability(),
            exclusive: true,
            instance_hash,
            authority_epoch: install.authority_epoch,
            state: LeaseState::Intent,
            stop_reason: None,
            cleanup: request.cleanup,
            expires_at,
            created_at: now,
        };

        let stored = self
            .store
            .create_intent(candidate.clone(), LeaseLimits::DEFAULT)
            .await?;

        // A repeat of the same operation returns the stored row only for the same holder and resource. Another
        // thread that presents the operation id of this one does not receive its lease.
        if stored.id != candidate.id {
            let same_request = stored.install == candidate.install
                && stored.origin == candidate.origin
                && stored.machine == candidate.machine
                && stored.resource_key == candidate.resource_key;
            if !same_request {
                return Err(AuthorityError::IdempotencyKeyReused);
            }
            return Ok(OpenedLease {
                row: stored,
                instance_key: None,
            });
        }

        let mut entry = AuditEntry::new(now, AuditAction::LeaseCreate);
        entry.actor = Some(stored.user.clone());
        entry.install = Some(stored.install);
        entry.profile = Some(stored.profile);
        entry.package = Some(stored.package.clone());
        entry.capability = Some(stored.capability);
        entry.lease = Some(stored.id);
        entry.operation = Some(stored.operation);
        self.audit
            .record(entry)
            .await
            .map_err(|_| AuthorityError::HostUnavailable)?;

        Ok(OpenedLease {
            row: stored,
            instance_key: Some(instance_key),
        })
    }

    /// Record that apply left the host (`intent -> applying`).
    ///
    /// # Errors
    ///
    /// `lease_stale` when the row is not in `intent`.
    pub async fn apply_sent(&self, lease: LeaseId) -> Result<(), AuthorityError> {
        self.step(lease, &LeaseEvent::ApplySent, None)
            .await
            .map(|_| ())
    }

    /// Record the executor's ack (`applying -> unverified`). The ack does not make the lease active.
    ///
    /// # Errors
    ///
    /// `lease_stale` when the row is not in `applying`.
    pub async fn acknowledged(&self, lease: LeaseId) -> Result<(), AuthorityError> {
        self.step(lease, &LeaseEvent::Acked, None).await.map(|_| ())
    }

    /// Observe the resource through the second path and set `active` only when it is present with this lease's
    /// instance. Otherwise the lease goes to `unknown` and the mediator stops traffic.
    ///
    /// # Errors
    ///
    /// `lease_stale` when the row is not `unverified` or `active`, `host_unavailable`.
    pub async fn verify(&self, lease: LeaseId) -> Result<LeaseState, AuthorityError> {
        let Some(row) = self.store.get(lease).await? else {
            return Err(AuthorityError::LeaseStale);
        };
        let observation = self
            .observer
            .observe(row.machine, row.id, &row.resource_key)
            .await?;

        let matches = observation.present && observation.instance_hash == Some(row.instance_hash);
        let event = if matches {
            LeaseEvent::Verified(Verified(()))
        } else {
            LeaseEvent::VerifyFailed
        };
        let next = self.step(lease, &event, None).await?;

        if next == LeaseState::Active && row.state != LeaseState::Active {
            let mut entry = AuditEntry::new(self.clock.now(), AuditAction::LeaseConfirm);
            entry.install = Some(row.install);
            entry.lease = Some(row.id);
            self.audit
                .record(entry)
                .await
                .map_err(|_| AuthorityError::HostUnavailable)?;
        }
        Ok(next)
    }

    /// Stop one lease of the caller, addressed by its id only, then drive its cleanup.
    ///
    /// # Errors
    ///
    /// `not_found` for a lease of another user, `lease_stale` for a terminal or already stopping lease.
    pub async fn stop(&self, actor: &Actor, lease: LeaseId) -> Result<LeaseState, AuthorityError> {
        let Some(row) = self.store.get(lease).await? else {
            return Err(AuthorityError::NotFound);
        };
        if row.user != actor.user {
            return Err(AuthorityError::NotFound);
        }
        let next = self
            .step(
                lease,
                &LeaseEvent::StopRequested,
                Some(StopReason::Requested),
            )
            .await?;
        if next == LeaseState::Stopping {
            return self.drive_cleanup(lease).await;
        }
        Ok(next)
    }

    /// Move every non-terminal lease of a removed install to `stopping` and drive each cleanup with the stored
    /// first-party method. No package code runs.
    ///
    /// # Errors
    ///
    /// `host_unavailable`.
    pub async fn stop_install(&self, install: InstallId) -> Result<Vec<LeaseId>, AuthorityError> {
        let stopping = self
            .store
            .stop_install(install, StopReason::Removed, self.clock.now())
            .await?;
        for lease in &stopping {
            self.drive_cleanup(*lease).await?;
        }
        Ok(stopping)
    }

    /// One sweep: stop rows past their deadline, retry cleanups, purge terminal rows past retention.
    /// Timers are never cancelled; an event that no longer applies changes nothing.
    ///
    /// # Errors
    ///
    /// `host_unavailable`.
    pub async fn sweep(&self) -> Result<(), AuthorityError> {
        let now = self.clock.now();

        for row in self.store.due(now, SWEEP_BATCH).await? {
            // A row that changed state since the read is skipped: its new state has its own path.
            let _ = self
                .step(
                    row.id,
                    &LeaseEvent::StopRequested,
                    Some(StopReason::Deadline),
                )
                .await;
        }

        for row in self.store.stopping(SWEEP_BATCH).await? {
            self.drive_cleanup(row.id).await?;
        }

        self.store.purge_terminal(now - TERMINAL_RETENTION).await?;
        Ok(())
    }

    /// Send stop for a `stopping` or `cleanup_due` row and record the outcome.
    async fn drive_cleanup(&self, lease: LeaseId) -> Result<LeaseState, AuthorityError> {
        let Some(row) = self.store.get(lease).await? else {
            return Err(AuthorityError::LeaseStale);
        };
        if !matches!(row.state, LeaseState::Stopping | LeaseState::CleanupDue) {
            return Ok(row.state);
        }

        let answer = self.executor.stop(row.machine, row.id, &row.cleanup).await;
        let deadline = row.stop_reason == Some(StopReason::Deadline);
        let event = match answer {
            // `Stale` means the executor holds no resource under this id: it is already gone.
            ExecutorAnswer::Done | ExecutorAnswer::Stale => {
                LeaseEvent::CleanupVerified { deadline }
            }
            ExecutorAnswer::Unreachable => LeaseEvent::ExecutorUnreachable,
        };

        if row.state == LeaseState::CleanupDue && event == LeaseEvent::ExecutorUnreachable {
            return Ok(row.state);
        }
        let next = self.step(lease, &event, None).await?;

        let action = if next == LeaseState::CleanupDue {
            AuditAction::Cleanup
        } else {
            AuditAction::LeaseRelease
        };
        let mut entry = AuditEntry::new(self.clock.now(), action);
        entry.install = Some(row.install);
        entry.lease = Some(row.id);
        entry.result_code = (next == LeaseState::CleanupDue).then_some("executor_unavailable");
        self.audit
            .record(entry)
            .await
            .map_err(|_| AuthorityError::HostUnavailable)?;
        Ok(next)
    }

    /// Apply one event to one row by id and expected state.
    async fn step(
        &self,
        lease: LeaseId,
        event: &LeaseEvent,
        reason: Option<StopReason>,
    ) -> Result<LeaseState, AuthorityError> {
        let Some(row) = self.store.get(lease).await? else {
            return Err(AuthorityError::LeaseStale);
        };
        let Some(next) = transition(row.state, event) else {
            return Err(AuthorityError::LeaseStale);
        };
        let changed = self
            .store
            .advance(lease, row.state, next, reason, self.clock.now())
            .await?;
        if !changed {
            return Err(AuthorityError::LeaseStale);
        }
        Ok(next)
    }
}

#[cfg(test)]
mod test;
