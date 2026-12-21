//! Ports of the authority module.
//!
//! Implemented here (`outbound/authority_pg`): [`AuthorityStore`], [`LeaseStore`], [`AuthorityAudit`].
//! Implemented by the lifecycle module (P3): [`EffectiveInstalls`], [`ProfileAccess`], [`PlanReader`],
//! [`ListenerRegistry`]. Implemented by the composition root: [`CallerRights`] (entity access),
//! [`AdapterAvailability`], [`InFlightCalls`] (the mediator), [`Clock`]. Implemented later with the executor
//! protocol: [`ExecutorChannel`], [`ResourceObserver`]. Implemented by the session journal owner:
//! [`JournalProjection`].

use super::capability::{Capability, Target};
use super::ids::{
    ConsentId, GrantId, InstallId, LeaseId, OperationId, PackageId, PlanDigest, ProfileId, TeamId,
};
use super::lease::{LeaseLimits, LeaseRow, LeaseState, StopReason};
use super::model::{
    AuditEntry, AuthorityError, Grant, GrantRequest, GrantSnapshot, InstallView, PlanForConsent,
    RevokeCommit, TeamPolicy,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use harness_id::HarnessId;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

/// Wall time: the one clock port of the crate, owned by the lifecycle (P3). Tests drive it by hand.
pub use crate::domain::ports::Clock;

/// Install resolution, owned by the lifecycle module.
#[async_trait]
pub trait EffectiveInstalls: Send + Sync {
    /// The install that runs for `user` and `package`: team profile install first, then the selected personal
    /// profile. `None` when neither holds the package.
    async fn effective_install(
        &self,
        user: &RoxUserIdStr<'_>,
        package: &PackageId,
    ) -> Result<Option<InstallView>, AuthorityError>;

    /// One install by id, tombstones included.
    async fn install(&self, id: InstallId) -> Result<Option<InstallView>, AuthorityError>;

    /// Whether `user` is in safe mode, where no package runs for them (`domain::safe_mode`).
    async fn in_safe_mode(&self, user: &RoxUserIdStr<'_>) -> Result<bool, AuthorityError>;
}

/// Profile rights, owned by the lifecycle module.
#[async_trait]
pub trait ProfileAccess: Send + Sync {
    /// Whether `user` may change `profile`: its owner, or a team `Admin` or `Owner` for a team profile.
    async fn can_manage(
        &self,
        user: &RoxUserIdStr<'_>,
        profile: ProfileId,
    ) -> Result<bool, AuthorityError>;

    /// Whether `user` is an `Admin` or `Owner` of `team`.
    async fn is_team_admin(
        &self,
        user: &RoxUserIdStr<'_>,
        team: TeamId,
    ) -> Result<bool, AuthorityError>;
}

/// Plan rows, owned by the lifecycle module.
#[async_trait]
pub trait PlanReader: Send + Sync {
    /// The plan with this operation id, or `None`.
    async fn plan(&self, operation: OperationId) -> Result<Option<PlanForConsent>, AuthorityError>;
}

/// Rights of the caller on the object, from `entity_access` and team roles. A package acts with these and no
/// more: installing a package creates no row that `entity_access` reads.
#[async_trait]
pub trait CallerRights: Send + Sync {
    /// Whether `user` may perform `capability` on `target` without any extension.
    async fn holds(
        &self,
        user: &RoxUserIdStr<'_>,
        capability: Capability,
        target: &Target,
    ) -> Result<bool, AuthorityError>;
}

/// Which capabilities have a first-party adapter in this build. v0.1 composition answers
/// `capability.status() == Enforced`. `secrets.use` is refused before this port is asked.
pub trait AdapterAvailability: Send + Sync {
    /// Whether an adapter exists.
    fn available(&self, capability: Capability) -> bool;
}

/// Grants, consents, policies and revocations. One owner: this module.
#[async_trait]
pub trait AuthorityStore: Send + Sync {
    /// Grants of `install` that serve `user`, plus the merged team policy, read in one statement that also checks
    /// the install still has `epoch`. The policy merges the rows for `package` of every team of `user` and of the
    /// team that owns the profile ([`TeamPolicy::merge`]). `None` when the epoch moved: the caller denies and
    /// never combines two reads.
    async fn snapshot(
        &self,
        install: InstallId,
        epoch: i64,
        user: &RoxUserIdStr<'_>,
        package: &PackageId,
    ) -> Result<Option<GrantSnapshot>, AuthorityError>;

    /// Merged team policy for `package` over every team of `user` and `profile_team`.
    async fn policy(
        &self,
        user: &RoxUserIdStr<'_>,
        profile_team: Option<TeamId>,
        package: &PackageId,
    ) -> Result<Option<TeamPolicy>, AuthorityError>;

    /// Mark a `once` grant consumed by `operation`. `false` when another operation consumed it first.
    async fn consume_once(
        &self,
        grant: GrantId,
        operation: OperationId,
        at: DateTime<Utc>,
    ) -> Result<bool, AuthorityError>;

    /// Store one consent with the grant set the person approved (`package`, `grants`). A repeat by the same person
    /// for the same operation and digest returns the first id.
    #[expect(
        clippy::too_many_arguments,
        reason = "each argument is one column of the consent row"
    )]
    async fn record_consent(
        &self,
        operation: OperationId,
        digest: PlanDigest,
        profile: ProfileId,
        package: &PackageId,
        grants: &[GrantRequest],
        granted_by: &RoxUserIdStr<'_>,
        at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<ConsentId, AuthorityError>;

    /// In one transaction: take the unused, unexpired consent for `(operation, digest)`, mark it used, write one
    /// grant per request for `install`, each serving the person who consented.
    /// [`AuthorityError::ConsentMissing`] when no such consent exists. The Postgres store also refuses unless the
    /// consent's grant set, the stored plan's grant set and `grants` are equal, the consent and the plan name the
    /// same profile, and `install` belongs to it.
    /// The lifecycle `apply` calls the transaction-scoped twin of this method inside its own transaction.
    async fn consume_consent_and_grant(
        &self,
        operation: OperationId,
        digest: PlanDigest,
        install: InstallId,
        grants: &[GrantRequest],
        at: DateTime<Utc>,
    ) -> Result<Vec<Grant>, AuthorityError>;

    /// In one transaction: revoke the live grants of `install` for `capabilities`, add 1 to the install's
    /// authority epoch, move the install's non-terminal leases that use one of `capabilities` to `stopping`.
    /// Idempotent on `operation`: the same body returns the stored result with `repeated: true`, another body
    /// gives [`AuthorityError::IdempotencyKeyReused`].
    async fn revoke(
        &self,
        operation: OperationId,
        install: InstallId,
        capabilities: &[Capability],
        by: &RoxUserIdStr<'_>,
        at: DateTime<Utc>,
    ) -> Result<RevokeCommit, AuthorityError>;
}

/// The audit journal as the authority module writes it: outside any lifecycle transaction, with the
/// first-allow-per-hour rule. The lifecycle's in-transaction port is [`crate::domain::ports::AuditSink`];
/// both write `extension_audit` through `PgAuthority`. Append only.
#[async_trait]
pub trait AuthorityAudit: Send + Sync {
    /// Append one row.
    async fn record(&self, entry: AuditEntry) -> Result<(), AuditWrite>;

    /// Append the row only if no allow row exists for `(install, capability)` in the hour that starts at
    /// `hour`. The check and the write are one statement, so two replicas write at most one row.
    /// `Ok(true)` when the row was written.
    async fn record_first_allow(
        &self,
        entry: AuditEntry,
        hour: DateTime<Utc>,
    ) -> Result<bool, AuditWrite>;
}

/// The audit journal could not be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("audit journal unavailable")]
pub struct AuditWrite;

/// Host-mediated calls in flight. Each carries the authority epoch of its decision.
#[async_trait]
pub trait InFlightCalls: Send + Sync {
    /// Cancel every in-flight call of `install` whose epoch is lower than `epoch`. Returns when each cancelled
    /// call has stopped, with their count.
    async fn cancel_below(&self, install: InstallId, epoch: i64) -> usize;
}

/// Server and web registrations that receive events or run on a timer. Owned by the lifecycle module.
#[async_trait]
pub trait ListenerRegistry: Send + Sync {
    /// Stop every listener of `install` whose contribution requires one of `capabilities`. Returns when they are
    /// unregistered, with their count.
    async fn stop_requiring(&self, install: InstallId, capabilities: &[Capability]) -> usize;
}

/// Lease registry. One owner: this module. Every update is addressed by lease id and an expected state.
#[async_trait]
pub trait LeaseStore: Send + Sync {
    /// In one transaction: return the row of `row.operation` if one exists; else refuse when a live row holds
    /// `(machine, resource_key)` or the install is at its live-lease limit; else insert `row` in `intent`.
    async fn create_intent(
        &self,
        row: LeaseRow,
        limits: LeaseLimits,
    ) -> Result<LeaseRow, AuthorityError>;

    /// One row by id, terminal rows included while retained.
    async fn get(&self, id: LeaseId) -> Result<Option<LeaseRow>, AuthorityError>;

    /// Set `to` only where `id` matches and the state is `from`. `false` when 0 rows matched.
    async fn advance(
        &self,
        id: LeaseId,
        from: LeaseState,
        to: LeaseState,
        reason: Option<StopReason>,
        at: DateTime<Utc>,
    ) -> Result<bool, AuthorityError>;

    /// Non-terminal rows whose `expires_at` is at or before `now`, oldest first, at most `limit`.
    async fn due(&self, now: DateTime<Utc>, limit: i64) -> Result<Vec<LeaseRow>, AuthorityError>;

    /// Rows in `stopping` or `cleanup_due`, oldest first, at most `limit`.
    async fn stopping(&self, limit: i64) -> Result<Vec<LeaseRow>, AuthorityError>;

    /// Move every non-terminal lease of `install` to `stopping` with `reason`. Used on removal.
    async fn stop_install(
        &self,
        install: InstallId,
        reason: StopReason,
        at: DateTime<Utc>,
    ) -> Result<Vec<LeaseId>, AuthorityError>;

    /// Delete terminal rows that reached their terminal state before `before`.
    async fn purge_terminal(&self, before: DateTime<Utc>) -> Result<u64, AuthorityError>;
}

/// Answer of the executor to a lease command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorAnswer {
    /// The executor did what was asked for this lease id.
    Done,
    /// The lease id is not the executor's live lease for the resource. Nothing changed.
    Stale,
    /// The executor is not connected.
    Unreachable,
}

/// Commands to the executor. Later: a new `ToRuntimeMessage` variant plus an `ACCEPTS_*` constant in
/// `agent_runtime_protocol`, handled by `roxd`. Every command names the lease id and never a session or a port.
#[async_trait]
pub trait ExecutorChannel: Send + Sync {
    /// Close the resource of `lease` on `machine`, using the stored first-party cleanup method.
    async fn stop(
        &self,
        machine: HarnessId,
        lease: LeaseId,
        cleanup: &serde_json::Value,
    ) -> ExecutorAnswer;
}

/// What a second, independent path observed about a resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    /// Whether the resource exists.
    pub present: bool,
    /// SHA-256 of the instance key the resource presented, when it presented one.
    pub instance_hash: Option<[u8; 32]>,
}

/// The second path that checks a resource before a lease becomes `active`. Never the executor's ack.
#[async_trait]
pub trait ResourceObserver: Send + Sync {
    /// Observe the resource of `lease`.
    async fn observe(
        &self,
        machine: HarnessId,
        lease: LeaseId,
        resource_key: &str,
    ) -> Result<Observation, AuthorityError>;
}

/// One session journal frame after redaction. There is no field that holds the stored frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedFrame {
    /// Log row id.
    pub id: Uuid,
    /// Frame kind, for example `tool_call` or `agent_message`.
    pub kind: String,
    /// Frame JSON with every secret-shaped value and every tool argument and result replaced.
    pub content: serde_json::Value,
}

/// The only way package code reads a session journal. Tool results are stored verbatim with secrets
/// (`agent_session_log.content`), so the projection redacts on read. Implemented by the journal owner.
#[async_trait]
pub trait JournalProjection: Send + Sync {
    /// Frames of the agent session named by `proof`'s target, after `after`, at most `limit`, redacted.
    /// The implementation refuses a proof whose capability is not `sessions.read` or whose target is not an
    /// `agent-session` entity, and a proof that [`super::decide::Authorized::is_current`] rejects.
    async fn redacted_frames(
        &self,
        proof: &super::decide::Authorized,
        after: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<RedactedFrame>, AuthorityError>;
}
