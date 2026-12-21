//! Idempotent asynchronous resource provisioning engine (RX-04).
//!
//! Decouples account/team activation from slow or flaky external providers
//! (mailbox, Google Drive, inference key, starter content/channels) via durable
//! `provisioning_operations` rows keyed by `(owner_kind, owner_id, resource_kind, slot)`
//! with an immutable `operation_id` used for external idempotency and reconciliation.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Duration, Utc};
use feature_flags_core::rox_account::RoxAccountFlags;
use sqlx::{PgConnection, PgPool, Row};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::account_lifecycle;
use super::inference_keys::{
    CoreKeyView, EnsureDefaultKeyRequest, InferenceKeyBackend, InferenceKeyError,
    OmniRouteCoreClient, RoxKeyOperationState, RoxKeyStatus,
};

/// Default polling interval for the background resource provisioning worker.
pub const PROVISIONING_WORKER_POLL_INTERVAL: std::time::Duration =
    std::time::Duration::from_secs(5);
const OUTBOX_POLL_BATCH_LIMIT: i64 = 32;
const MAX_WORKER_ROUNDS_PER_TICK: usize = 16;

/// Default worker lease duration while an operation is in `processing`.
pub const DEFAULT_LEASE_DURATION_SECS: i64 = 60;
/// Base exponential backoff delay for `retryable` operations.
pub const DEFAULT_BASE_BACKOFF_SECS: i64 = 5;
/// Maximum exponential backoff delay cap for `retryable` operations.
pub const DEFAULT_MAX_BACKOFF_SECS: i64 = 30 * 60;

/// Canonical provisioning slots initialized when a human account activates (`account.activated.v1`).
pub const ACCOUNT_PROVISIONING_SLOTS: &[(ResourceKind, &str)] = &[
    (ResourceKind::Mailbox, "primary"),
    (ResourceKind::Calendar, "personal"),
    (ResourceKind::DriveFolder, "personal"),
    (ResourceKind::InferenceKey, "default"),
    (ResourceKind::StarterContent, "default"),
    (ResourceKind::StarterChannel, "default"),
];

/// Canonical provisioning slots initialized when a Team is created (`team.created.v1`).
pub const TEAM_PROVISIONING_SLOTS: &[(ResourceKind, &str)] = &[
    (ResourceKind::DriveFolder, "team_shared"),
    (ResourceKind::StarterChannel, "default"),
];

/// Lifecycle state of a single provisioning operation in `provisioning_operations`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvisioningState {
    Pending,
    Processing,
    Ready,
    Retryable,
    Unknown,
    Blocked,
    Revoked,
}

impl ProvisioningState {
    /// Database text representation matching `provisioning_operations.state`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Ready => "ready",
            Self::Retryable => "retryable",
            Self::Unknown => "unknown",
            Self::Blocked => "blocked",
            Self::Revoked => "revoked",
        }
    }

    /// Parses a database state string.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "pending" => Some(Self::Pending),
            "processing" => Some(Self::Processing),
            "ready" => Some(Self::Ready),
            "retryable" => Some(Self::Retryable),
            "unknown" => Some(Self::Unknown),
            "blocked" => Some(Self::Blocked),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }

    /// Whether an automatic worker may claim an operation in this state.
    pub fn is_auto_claimable(self) -> bool {
        matches!(self, Self::Pending | Self::Retryable)
    }
}

impl fmt::Display for ProvisioningState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Resource owner category matching `provisioning_operations.owner_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerKind {
    Account,
    Team,
}

impl OwnerKind {
    /// Database text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Team => "team",
        }
    }

    /// Parses a database owner kind string.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "account" => Some(Self::Account),
            "team" => Some(Self::Team),
            _ => None,
        }
    }
}

impl fmt::Display for OwnerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Independent external/internal resource kinds provisioned asynchronously.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Mailbox,
    Calendar,
    DriveFolder,
    InferenceKey,
    StarterContent,
    StarterChannel,
}

impl ResourceKind {
    /// Database text representation matching `provisioning_operations.resource_kind`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mailbox => "mailbox",
            Self::Calendar => "calendar",
            Self::DriveFolder => "drive_folder",
            Self::InferenceKey => "inference_key",
            Self::StarterContent => "starter_content",
            Self::StarterChannel => "starter_channel",
        }
    }

    /// Parses a database resource kind string.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "mailbox" => Some(Self::Mailbox),
            "calendar" => Some(Self::Calendar),
            "drive_folder" => Some(Self::DriveFolder),
            "inference_key" => Some(Self::InferenceKey),
            "starter_content" => Some(Self::StarterContent),
            "starter_channel" => Some(Self::StarterChannel),
            _ => None,
        }
    }
}

impl fmt::Display for ResourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Durable provisioning operation row mirroring `provisioning_operations`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProvisioningOperation {
    pub id: Uuid,
    pub owner_kind: OwnerKind,
    pub owner_id: Uuid,
    pub resource_kind: ResourceKind,
    pub slot: String,
    pub operation_id: Uuid,
    pub state: ProvisioningState,
    pub external_id: Option<String>,
    pub attempts: i32,
    pub lease_until: Option<DateTime<Utc>>,
    pub next_retry_at: Option<DateTime<Utc>>,
    pub error_code: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Outcome of a single external provisioning attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvisionAttemptResult {
    /// Resource was created or already existed for `operation_id`.
    Ready { external_id: String },
    /// Transient provider failure safe to retry after exponential backoff.
    Retryable { error_code: String },
    /// Request may have reached the provider before timing out; caller must
    /// reconcile by `operation_id` before any further creation attempt.
    TimeoutAfterSend,
    /// Permanent or policy-level failure requiring intervention.
    Blocked { error_code: String },
    /// The provisioner issued a resource after the owner closed or rotated generations
    /// and already revoked the late resource: persist as `revoked`, never `ready`.
    Revoked {
        external_id: Option<String>,
        error_code: String,
    },
}

/// Outcome of querying an external provider for an existing resource created with `operation_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReconcileResult {
    /// Provider confirmed the resource already exists under this `operation_id`.
    Found { external_id: String },
    /// Provider definitively confirmed no resource was created for this `operation_id`.
    NotFound,
    /// Provider could not confirm either way; blind retries must stay blocked.
    Unknown { error_code: String },
}

/// Provider-specific adapter invoked by an independent worker for one [`ResourceKind`].
#[async_trait::async_trait]
pub trait ResourceProvisioner: Send + Sync {
    /// The resource kind this worker provisions.
    fn resource_kind(&self) -> ResourceKind;

    /// Attempts to provision the resource using `op.operation_id` as the idempotency key.
    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult;

    /// Queries the provider by `op.operation_id` to resolve an ambiguous/timed-out attempt.
    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult;

    /// Revokes a previously issued external resource that must not stay active
    /// (e.g. late issuance racing account closure). Defaults to a no-op so
    /// provisioners without external side effects need no changes.
    async fn revoke_issued_key(
        &self,
        op: &ProvisioningOperation,
        external_id: &str,
    ) -> Result<(), ProvisioningError> {
        let _ = (op, external_id);
        Ok(())
    }
}

/// Errors produced by provisioning storage or engine orchestration.
#[derive(Debug, thiserror::Error)]
pub enum ProvisioningError {
    #[error("operation not found: {0}")]
    OperationNotFound(Uuid),
    #[error("no provisioner registered for resource kind {0}")]
    MissingProvisioner(ResourceKind),
    #[error("invalid state transition from {current} for operation {operation_id}")]
    InvalidStateTransition {
        operation_id: Uuid,
        current: ProvisioningState,
    },
    #[error("storage error: {0}")]
    Storage(String),
    #[error("upstream inference key call failed: {0}")]
    Upstream(String),
    #[error("explicit confirmation is required before running issuance repair")]
    ConfirmationRequired,
}

/// Result of executing one worker step on a claimed operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerStepOutcome {
    Ready {
        operation_id: Uuid,
        resource_kind: ResourceKind,
        external_id: String,
    },
    Retryable {
        operation_id: Uuid,
        resource_kind: ResourceKind,
        error_code: String,
        next_retry_at: DateTime<Utc>,
    },
    Unknown {
        operation_id: Uuid,
        resource_kind: ResourceKind,
        error_code: String,
    },
    Blocked {
        operation_id: Uuid,
        resource_kind: ResourceKind,
        error_code: String,
    },
    /// Operation was already revoked (or revoked mid-flight); worker did not resurrect it.
    SkippedRevoked {
        operation_id: Uuid,
        resource_kind: ResourceKind,
    },
    /// Owner account was closed before completion; operation was blocked rather than resurrected.
    BlockedOwnerClosed {
        operation_id: Uuid,
        resource_kind: ResourceKind,
    },
}

/// Result of an explicit administrator retry of an `unknown` operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdminRetryOutcome {
    /// Reconciliation found the resource already created; transitioned to `ready` without duplicate.
    ReconciledReady { external_id: String },
    /// Reconciliation definitively returned `NotFound`; safe to reset to `pending`.
    ResetToPending,
    /// Reconciliation still could not determine status; stays `unknown` to prevent duplicates.
    StillUnknown { error_code: String },
    /// Operation was revoked or owner closed; cannot be retried.
    BlockedOrRevoked { state: ProvisioningState },
}

/// Latest known access state of an account owner for issuance guards.
///
/// Snapshots are pinned before an external call and re-verified before any `ready`
/// row is persisted, so work prepared before closure or a generation change can
/// never commit afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerAccessSnapshot {
    /// Whether the account currently accepts provisioning (`status = 'active'`).
    pub active: bool,
    /// Current `accounts.access_generation`, bumped on every closure.
    pub access_generation: i64,
}

/// Persistence state update applied when finalizing a worker step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationTransition {
    pub state: ProvisioningState,
    pub external_id: Option<String>,
    pub next_retry_at: Option<DateTime<Utc>>,
    pub error_code: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Outcome of guarded persistence update (protects `revoked` and closed-owner invariants).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersistOutcome {
    Updated(ProvisioningOperation),
    SkippedRevoked,
    BlockedOwnerClosed(ProvisioningOperation),
}

/// Persistence contract supporting both PostgreSQL (`PgProvisioningStore`) and
/// deterministic in-memory unit testing (`InMemoryProvisioningStore`).
#[async_trait::async_trait]
pub trait ProvisioningStore: Send + Sync {
    /// Idempotently creates a provisioning row for `(owner_kind, owner_id, resource_kind, slot)`.
    ///
    /// On conflict, preserves the existing row and its immutable `operation_id`.
    async fn enqueue_operation(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        now: DateTime<Utc>,
    ) -> Result<ProvisioningOperation, ProvisioningError>;

    /// Fetches a single operation by its row primary key `id`.
    async fn get_operation_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError>;

    /// Fetches a single operation by its unique slot key.
    async fn get_operation_by_slot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError>;

    /// Lists all provisioning operations belonging to `(owner_kind, owner_id)`.
    async fn list_operations_for_owner(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<Vec<ProvisioningOperation>, ProvisioningError>;

    /// Checks whether the owning account/team has been permanently closed.
    async fn is_owner_closed(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<bool, ProvisioningError>;

    /// Returns the latest access snapshot for an account owner, or `None` when the
    /// owner kind carries no access generation (teams) or the account row is missing.
    async fn owner_access_snapshot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<Option<OwnerAccessSnapshot>, ProvisioningError>;

    /// Atomically claims the next due `pending`/`retryable` operation for `resource_kind`.
    ///
    /// Never claims `ready`, `unknown`, `blocked`, `revoked`, or currently leased rows.
    async fn claim_due_operation(
        &self,
        resource_kind: ResourceKind,
        lease_duration: Duration,
        now: DateTime<Utc>,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError>;

    /// Applies a guarded state transition, refusing to resurrect `revoked` rows or
    /// mark operations `ready` for a closed owner.
    async fn finalize_operation(
        &self,
        id: Uuid,
        transition: OperationTransition,
    ) -> Result<PersistOutcome, ProvisioningError>;

    /// Marks an operation as `revoked` (e.g. operator/user revoked an inference key).
    async fn revoke_operation(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        reason: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError>;

    /// Resets an `unknown` operation to `pending` after reconciliation confirmed `NotFound`.
    async fn reset_unknown_to_pending(
        &self,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<PersistOutcome, ProvisioningError>;
}

/// Computes deterministic exponential backoff with bounded jitter derived from
/// `(operation_id, attempts)` so tests are repeatable and real workers spread load.
pub fn compute_backoff_with_jitter(
    attempts: i32,
    operation_id: Uuid,
    base_backoff: Duration,
    max_backoff: Duration,
) -> Duration {
    let shift = attempts.saturating_sub(1).clamp(0, 20) as u32;
    let base_secs = base_backoff.num_seconds().max(1);
    let max_secs = max_backoff.num_seconds().max(base_secs);
    let exp_secs = base_secs
        .saturating_mul(1_i64.checked_shl(shift).unwrap_or(i64::MAX))
        .min(max_secs);

    // Deterministic 0..=25% jitter from operation_id bytes mixed with attempt count.
    let bytes = operation_id.as_bytes();
    let mix = u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]) ^ (attempts as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let max_jitter = (exp_secs / 4).max(1);
    let jitter_secs = (mix % (max_jitter as u64 + 1)) as i64;

    Duration::seconds(exp_secs.saturating_add(jitter_secs).min(max_secs))
}

/// Independent-worker orchestrator over any [`ProvisioningStore`].
pub struct ProvisioningEngine<S: ProvisioningStore> {
    store: S,
    provisioners: HashMap<ResourceKind, Arc<dyn ResourceProvisioner>>,
    lease_duration: Duration,
    base_backoff: Duration,
    max_backoff: Duration,
}

impl<S: ProvisioningStore> ProvisioningEngine<S> {
    /// Builds a new engine with default lease and backoff settings.
    pub fn new(store: S) -> Self {
        Self {
            store,
            provisioners: HashMap::new(),
            lease_duration: Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
            base_backoff: Duration::seconds(DEFAULT_BASE_BACKOFF_SECS),
            max_backoff: Duration::seconds(DEFAULT_MAX_BACKOFF_SECS),
        }
    }

    /// Returns a reference to the backing store.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Registers an independent worker provisioner for its [`ResourceKind`].
    pub fn register_provisioner(&mut self, provisioner: Arc<dyn ResourceProvisioner>) {
        self.provisioners
            .insert(provisioner.resource_kind(), provisioner);
    }

    /// Idempotently initializes all four personal account provisioning operations
    /// from an `account.activated.v1` event. Safe to invoke 100+ times for the same account.
    pub async fn enqueue_from_activation(
        &self,
        account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ProvisioningOperation>, ProvisioningError> {
        let mut ops = Vec::with_capacity(ACCOUNT_PROVISIONING_SLOTS.len());
        for &(resource_kind, slot) in ACCOUNT_PROVISIONING_SLOTS {
            let op = self
                .store
                .enqueue_operation(OwnerKind::Account, account_id, resource_kind, slot, now)
                .await?;
            ops.push(op);
        }
        Ok(ops)
    }

    /// Idempotently initializes team provisioning operations from a `team.created.v1` event.
    pub async fn enqueue_from_team_created(
        &self,
        team_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ProvisioningOperation>, ProvisioningError> {
        let mut ops = Vec::with_capacity(TEAM_PROVISIONING_SLOTS.len());
        for &(resource_kind, slot) in TEAM_PROVISIONING_SLOTS {
            let op = self
                .store
                .enqueue_operation(OwnerKind::Team, team_id, resource_kind, slot, now)
                .await?;
            ops.push(op);
        }
        Ok(ops)
    }

    /// Claims and executes at most one due operation for `resource_kind`.
    pub async fn run_worker_once(
        &self,
        resource_kind: ResourceKind,
        now: DateTime<Utc>,
    ) -> Result<Option<WorkerStepOutcome>, ProvisioningError> {
        let Some(op) = self
            .store
            .claim_due_operation(resource_kind, self.lease_duration, now)
            .await?
        else {
            return Ok(None);
        };

        let outcome = self.execute_claimed_operation(op, now).await?;
        Ok(Some(outcome))
    }

    /// Runs one step for every registered independent worker.
    ///
    /// A failure or timeout in one resource kind never blocks or aborts sibling workers.
    pub async fn run_all_due_once(
        &self,
        now: DateTime<Utc>,
    ) -> Result<Vec<WorkerStepOutcome>, ProvisioningError> {
        let mut kinds: Vec<ResourceKind> = self.provisioners.keys().copied().collect();
        kinds.sort_by_key(|kind| kind.as_str());

        let mut outcomes = Vec::new();
        for kind in kinds {
            if let Some(outcome) = self.run_worker_once(kind, now).await? {
                outcomes.push(outcome);
            }
        }
        Ok(outcomes)
    }

    /// Executes a previously claimed operation.
    ///
    /// Enforces:
    /// - revoked resources and closed owners are never resurrected (even for delayed workers);
    /// - `TimeoutAfterSend` always reconciles by `operation_id` before allowing any retry;
    /// - `Unknown` blocks blind retries until an explicit reconciled admin retry.
    pub async fn execute_claimed_operation(
        &self,
        op: ProvisioningOperation,
        now: DateTime<Utc>,
    ) -> Result<WorkerStepOutcome, ProvisioningError> {
        let provisioner = self
            .provisioners
            .get(&op.resource_kind)
            .ok_or(ProvisioningError::MissingProvisioner(op.resource_kind))?
            .clone();

        // Re-check latest state before touching any external provider so a delayed
        // worker never calls out for an already-revoked resource or closed account.
        if let Some(latest) = self.store.get_operation_by_id(op.id).await?
            && latest.state == ProvisioningState::Revoked
        {
            return Ok(WorkerStepOutcome::SkippedRevoked {
                operation_id: op.operation_id,
                resource_kind: op.resource_kind,
            });
        }

        if self
            .store
            .is_owner_closed(op.owner_kind, op.owner_id)
            .await?
        {
            let outcome = self
                .store
                .finalize_operation(
                    op.id,
                    OperationTransition {
                        state: ProvisioningState::Blocked,
                        external_id: None,
                        next_retry_at: None,
                        error_code: Some("owner_closed".to_owned()),
                        updated_at: now,
                    },
                )
                .await?;
            return Ok(match outcome {
                PersistOutcome::SkippedRevoked => WorkerStepOutcome::SkippedRevoked {
                    operation_id: op.operation_id,
                    resource_kind: op.resource_kind,
                },
                PersistOutcome::Updated(_) | PersistOutcome::BlockedOwnerClosed(_) => {
                    WorkerStepOutcome::BlockedOwnerClosed {
                        operation_id: op.operation_id,
                        resource_kind: op.resource_kind,
                    }
                }
            });
        }

        // Pin the account's access generation before touching the provider so a
        // late response can never commit after closure or a generation change.
        let pinned_generation = self.pinned_access_generation(&op).await?;

        let attempt = provisioner.provision(&op).await;

        // A provisioner that caught its own late issuance already revoked the key;
        // persist the local row as revoked without touching `finalize_operation`
        // (whose closed-owner guard would otherwise force `blocked`).
        if let ProvisionAttemptResult::Revoked { error_code, .. } = &attempt {
            let _ = self
                .store
                .revoke_operation(
                    op.owner_kind,
                    op.owner_id,
                    op.resource_kind,
                    &op.slot,
                    error_code,
                    now,
                )
                .await?;
            return Ok(WorkerStepOutcome::SkippedRevoked {
                operation_id: op.operation_id,
                resource_kind: op.resource_kind,
            });
        }

        if let ProvisionAttemptResult::Ready { external_id } = &attempt
            && let Some(outcome) = self
                .guard_late_key_issuance(&provisioner, &op, external_id, pinned_generation, now)
                .await?
        {
            return Ok(outcome);
        }

        let transition = match attempt {
            ProvisionAttemptResult::Ready { external_id } => OperationTransition {
                state: ProvisioningState::Ready,
                external_id: Some(external_id),
                next_retry_at: None,
                error_code: None,
                updated_at: now,
            },
            ProvisionAttemptResult::Retryable { error_code } => {
                let delay = compute_backoff_with_jitter(
                    op.attempts,
                    op.operation_id,
                    self.base_backoff,
                    self.max_backoff,
                );
                OperationTransition {
                    state: ProvisioningState::Retryable,
                    external_id: None,
                    next_retry_at: Some(now + delay),
                    error_code: Some(error_code),
                    updated_at: now,
                }
            }
            ProvisionAttemptResult::TimeoutAfterSend => {
                // Never blindly create a duplicate after a post-send timeout:
                // reconcile by the immutable operation_id first.
                match provisioner.reconcile_by_operation_id(&op).await {
                    ReconcileResult::Found { external_id } => {
                        if let Some(outcome) = self
                            .guard_late_key_issuance(
                                &provisioner,
                                &op,
                                &external_id,
                                pinned_generation,
                                now,
                            )
                            .await?
                        {
                            return Ok(outcome);
                        }
                        OperationTransition {
                            state: ProvisioningState::Ready,
                            external_id: Some(external_id),
                            next_retry_at: None,
                            error_code: None,
                            updated_at: now,
                        }
                    }
                    ReconcileResult::NotFound => {
                        let delay = compute_backoff_with_jitter(
                            op.attempts,
                            op.operation_id,
                            self.base_backoff,
                            self.max_backoff,
                        );
                        OperationTransition {
                            state: ProvisioningState::Retryable,
                            external_id: None,
                            next_retry_at: Some(now + delay),
                            error_code: Some("timeout_reconciled_not_found".to_owned()),
                            updated_at: now,
                        }
                    }
                    ReconcileResult::Unknown { error_code } => OperationTransition {
                        state: ProvisioningState::Unknown,
                        external_id: None,
                        next_retry_at: None,
                        error_code: Some(error_code),
                        updated_at: now,
                    },
                }
            }
            ProvisionAttemptResult::Blocked { error_code } => OperationTransition {
                state: ProvisioningState::Blocked,
                external_id: None,
                next_retry_at: None,
                error_code: Some(error_code),
                updated_at: now,
            },
            // Normally returned early above via `revoke_operation`; kept total so a
            // future caller going through `finalize_operation` still lands revoked.
            ProvisionAttemptResult::Revoked {
                external_id,
                error_code,
            } => OperationTransition {
                state: ProvisioningState::Revoked,
                external_id,
                next_retry_at: None,
                error_code: Some(error_code),
                updated_at: now,
            },
        };

        let persisted = self.store.finalize_operation(op.id, transition).await?;
        Ok(match persisted {
            PersistOutcome::SkippedRevoked => WorkerStepOutcome::SkippedRevoked {
                operation_id: op.operation_id,
                resource_kind: op.resource_kind,
            },
            PersistOutcome::BlockedOwnerClosed(_) => WorkerStepOutcome::BlockedOwnerClosed {
                operation_id: op.operation_id,
                resource_kind: op.resource_kind,
            },
            PersistOutcome::Updated(updated) => match updated.state {
                ProvisioningState::Ready => WorkerStepOutcome::Ready {
                    operation_id: updated.operation_id,
                    resource_kind: updated.resource_kind,
                    external_id: updated.external_id.unwrap_or_default(),
                },
                ProvisioningState::Retryable => WorkerStepOutcome::Retryable {
                    operation_id: updated.operation_id,
                    resource_kind: updated.resource_kind,
                    error_code: updated.error_code.unwrap_or_default(),
                    next_retry_at: updated.next_retry_at.unwrap_or(now),
                },
                ProvisioningState::Unknown => WorkerStepOutcome::Unknown {
                    operation_id: updated.operation_id,
                    resource_kind: updated.resource_kind,
                    error_code: updated.error_code.unwrap_or_default(),
                },
                ProvisioningState::Blocked => WorkerStepOutcome::Blocked {
                    operation_id: updated.operation_id,
                    resource_kind: updated.resource_kind,
                    error_code: updated.error_code.unwrap_or_default(),
                },
                ProvisioningState::Revoked => WorkerStepOutcome::SkippedRevoked {
                    operation_id: updated.operation_id,
                    resource_kind: updated.resource_kind,
                },
                ProvisioningState::Pending | ProvisioningState::Processing => {
                    WorkerStepOutcome::Unknown {
                        operation_id: updated.operation_id,
                        resource_kind: updated.resource_kind,
                        error_code: "unexpected_post_step_state".to_owned(),
                    }
                }
            },
        })
    }

    /// Pins the account's current access generation for a personal inference key
    /// operation. Returns `None` for other resource kinds (or when no snapshot is
    /// available) so their behavior is unchanged.
    async fn pinned_access_generation(
        &self,
        op: &ProvisioningOperation,
    ) -> Result<Option<i64>, ProvisioningError> {
        if op.resource_kind != ResourceKind::InferenceKey || op.owner_kind != OwnerKind::Account {
            return Ok(None);
        }
        Ok(self
            .store
            .owner_access_snapshot(op.owner_kind, op.owner_id)
            .await?
            .filter(|snapshot| snapshot.active)
            .map(|snapshot| snapshot.access_generation))
    }

    /// Late-issuance guard for personal inference keys: re-verifies the account is
    /// still active at the pinned generation before a `Ready` result may persist.
    ///
    /// When the account closed or its generation changed while issuance was in
    /// flight, revokes the late key through the provisioner (best effort) and
    /// finalizes the local row as `revoked`, returning the outcome to report.
    /// Returns `None` when the result may persist normally.
    async fn guard_late_key_issuance(
        &self,
        provisioner: &Arc<dyn ResourceProvisioner>,
        op: &ProvisioningOperation,
        external_id: &str,
        pinned_generation: Option<i64>,
        now: DateTime<Utc>,
    ) -> Result<Option<WorkerStepOutcome>, ProvisioningError> {
        if op.resource_kind != ResourceKind::InferenceKey || op.owner_kind != OwnerKind::Account {
            return Ok(None);
        }
        let live = self
            .store
            .owner_access_snapshot(op.owner_kind, op.owner_id)
            .await?;
        let fresh = matches!(&live, Some(snapshot) if snapshot.active && pinned_generation.is_none_or(|pinned| pinned == snapshot.access_generation));
        if fresh {
            return Ok(None);
        }
        let external_revoke_error = provisioner
            .revoke_issued_key(op, external_id)
            .await
            .err()
            .map(|err| err.to_string());
        let reason = match external_revoke_error {
            Some(err) => format!("late_issuance_revoked; core_revoke_failed: {err}"),
            None => "late_issuance_after_closure_revoked".to_owned(),
        };
        let _ = self
            .store
            .revoke_operation(
                op.owner_kind,
                op.owner_id,
                op.resource_kind,
                &op.slot,
                &reason,
                now,
            )
            .await?;
        Ok(Some(WorkerStepOutcome::SkippedRevoked {
            operation_id: op.operation_id,
            resource_kind: op.resource_kind,
        }))
    }

    /// Safe operator retry for an `unknown` operation.
    ///
    /// Always invokes `reconcile_by_operation_id` first; transitions back to `pending`
    /// ONLY when the provider definitively confirms `ReconcileResult::NotFound`.
    pub async fn admin_retry_unknown_operation(
        &self,
        operation_row_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<AdminRetryOutcome, ProvisioningError> {
        let op = self
            .store
            .get_operation_by_id(operation_row_id)
            .await?
            .ok_or(ProvisioningError::OperationNotFound(operation_row_id))?;

        if op.state == ProvisioningState::Revoked {
            return Ok(AdminRetryOutcome::BlockedOrRevoked {
                state: ProvisioningState::Revoked,
            });
        }

        if op.state != ProvisioningState::Unknown {
            return Err(ProvisioningError::InvalidStateTransition {
                operation_id: op.operation_id,
                current: op.state,
            });
        }

        if self
            .store
            .is_owner_closed(op.owner_kind, op.owner_id)
            .await?
        {
            let _ = self
                .store
                .finalize_operation(
                    op.id,
                    OperationTransition {
                        state: ProvisioningState::Blocked,
                        external_id: None,
                        next_retry_at: None,
                        error_code: Some("owner_closed".to_owned()),
                        updated_at: now,
                    },
                )
                .await?;
            return Ok(AdminRetryOutcome::BlockedOrRevoked {
                state: ProvisioningState::Blocked,
            });
        }

        let provisioner = self
            .provisioners
            .get(&op.resource_kind)
            .ok_or(ProvisioningError::MissingProvisioner(op.resource_kind))?
            .clone();

        match provisioner.reconcile_by_operation_id(&op).await {
            ReconcileResult::Found { external_id } => {
                match self
                    .store
                    .finalize_operation(
                        op.id,
                        OperationTransition {
                            state: ProvisioningState::Ready,
                            external_id: Some(external_id.clone()),
                            next_retry_at: None,
                            error_code: None,
                            updated_at: now,
                        },
                    )
                    .await?
                {
                    PersistOutcome::Updated(_) => {
                        Ok(AdminRetryOutcome::ReconciledReady { external_id })
                    }
                    PersistOutcome::SkippedRevoked => Ok(AdminRetryOutcome::BlockedOrRevoked {
                        state: ProvisioningState::Revoked,
                    }),
                    PersistOutcome::BlockedOwnerClosed(_) => {
                        Ok(AdminRetryOutcome::BlockedOrRevoked {
                            state: ProvisioningState::Blocked,
                        })
                    }
                }
            }
            ReconcileResult::Unknown { error_code } => {
                let _ = self
                    .store
                    .finalize_operation(
                        op.id,
                        OperationTransition {
                            state: ProvisioningState::Unknown,
                            external_id: None,
                            next_retry_at: None,
                            error_code: Some(error_code.clone()),
                            updated_at: now,
                        },
                    )
                    .await?;
                Ok(AdminRetryOutcome::StillUnknown { error_code })
            }
            ReconcileResult::NotFound => {
                match self.store.reset_unknown_to_pending(op.id, now).await? {
                    PersistOutcome::Updated(_) => Ok(AdminRetryOutcome::ResetToPending),
                    PersistOutcome::SkippedRevoked => Ok(AdminRetryOutcome::BlockedOrRevoked {
                        state: ProvisioningState::Revoked,
                    }),
                    PersistOutcome::BlockedOwnerClosed(_) => {
                        Ok(AdminRetryOutcome::BlockedOrRevoked {
                            state: ProvisioningState::Blocked,
                        })
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// PostgreSQL adapter (`PgProvisioningStore`) using runtime `sqlx::query`
// ---------------------------------------------------------------------------

fn decode_operation_row(
    row: &sqlx::postgres::PgRow,
) -> Result<ProvisioningOperation, ProvisioningError> {
    let owner_kind_raw: String = row
        .try_get("owner_kind")
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
    let resource_kind_raw: String = row
        .try_get("resource_kind")
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
    let state_raw: String = row
        .try_get("state")
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

    let owner_kind = OwnerKind::parse(&owner_kind_raw).ok_or_else(|| {
        ProvisioningError::Storage(format!("unknown owner_kind: {owner_kind_raw}"))
    })?;
    let resource_kind = ResourceKind::parse(&resource_kind_raw).ok_or_else(|| {
        ProvisioningError::Storage(format!("unknown resource_kind: {resource_kind_raw}"))
    })?;
    let state = ProvisioningState::parse(&state_raw)
        .ok_or_else(|| ProvisioningError::Storage(format!("unknown state: {state_raw}")))?;

    Ok(ProvisioningOperation {
        id: row
            .try_get("id")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        owner_kind,
        owner_id: row
            .try_get("owner_id")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        resource_kind,
        slot: row
            .try_get("slot")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        operation_id: row
            .try_get("operation_id")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        state,
        external_id: row
            .try_get("external_id")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        attempts: row
            .try_get("attempts")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        lease_until: row
            .try_get("lease_until")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        next_retry_at: row
            .try_get("next_retry_at")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        error_code: row
            .try_get("error_code")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?,
    })
}

/// Idempotently inserts a `provisioning_operations` row inside an existing PostgreSQL
/// transaction, preserving any existing row's `operation_id` on `(owner_kind, owner_id, resource_kind, slot)` conflict.
pub async fn enqueue_operation_in_tx(
    conn: &mut PgConnection,
    owner_kind: OwnerKind,
    owner_id: Uuid,
    resource_kind: ResourceKind,
    slot: &str,
) -> Result<ProvisioningOperation, ProvisioningError> {
    let id = Uuid::now_v7();
    let operation_id = Uuid::now_v7();

    sqlx::query(
        r#"
        INSERT INTO provisioning_operations (
            id,
            owner_kind,
            owner_id,
            resource_kind,
            slot,
            operation_id,
            state
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'pending')
        ON CONFLICT (owner_kind, owner_id, resource_kind, slot) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(owner_kind.as_str())
    .bind(owner_id)
    .bind(resource_kind.as_str())
    .bind(slot)
    .bind(operation_id)
    .execute(&mut *conn)
    .await
    .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

    let row = sqlx::query(
        r#"
        SELECT
            id, owner_kind, owner_id, resource_kind, slot, operation_id,
            state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
        FROM provisioning_operations
        WHERE owner_kind = $1
          AND owner_id = $2
          AND resource_kind = $3
          AND slot = $4
        "#,
    )
    .bind(owner_kind.as_str())
    .bind(owner_id)
    .bind(resource_kind.as_str())
    .bind(slot)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

    decode_operation_row(&row)
}

async fn is_owner_closed_in_tx(
    conn: &mut PgConnection,
    owner_kind: OwnerKind,
    owner_id: Uuid,
) -> Result<bool, ProvisioningError> {
    match owner_kind {
        OwnerKind::Account => {
            let status = sqlx::query_scalar::<_, String>(
                r#"
                SELECT status
                FROM accounts
                WHERE id = $1
                "#,
            )
            .bind(owner_id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

            Ok(matches!(status.as_deref(), Some("closed")))
        }
        OwnerKind::Team => Ok(false),
    }
}

/// PostgreSQL-backed [`ProvisioningStore`].
#[derive(Clone, Debug)]
pub struct PgProvisioningStore {
    db: PgPool,
    owner_filter: Option<Uuid>,
}

impl PgProvisioningStore {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            owner_filter: None,
        }
    }

    fn with_owner_filter(db: PgPool, owner_filter: Option<Uuid>) -> Self {
        Self { db, owner_filter }
    }
}

#[async_trait::async_trait]
impl ProvisioningStore for PgProvisioningStore {
    async fn enqueue_operation(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        _now: DateTime<Utc>,
    ) -> Result<ProvisioningOperation, ProvisioningError> {
        let mut tx = self
            .db
            .begin()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
        let op =
            enqueue_operation_in_tx(&mut tx, owner_kind, owner_id, resource_kind, slot).await?;
        tx.commit()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
        Ok(op)
    }

    async fn get_operation_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let row = sqlx::query(
            r#"
            SELECT
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            FROM provisioning_operations
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        row.as_ref().map(decode_operation_row).transpose()
    }

    async fn get_operation_by_slot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let row = sqlx::query(
            r#"
            SELECT
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            FROM provisioning_operations
            WHERE owner_kind = $1
              AND owner_id = $2
              AND resource_kind = $3
              AND slot = $4
            "#,
        )
        .bind(owner_kind.as_str())
        .bind(owner_id)
        .bind(resource_kind.as_str())
        .bind(slot)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        row.as_ref().map(decode_operation_row).transpose()
    }

    async fn list_operations_for_owner(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<Vec<ProvisioningOperation>, ProvisioningError> {
        let rows = sqlx::query(
            r#"
            SELECT
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            FROM provisioning_operations
            WHERE owner_kind = $1
              AND owner_id = $2
            ORDER BY resource_kind ASC, slot ASC
            "#,
        )
        .bind(owner_kind.as_str())
        .bind(owner_id)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        rows.iter().map(decode_operation_row).collect()
    }

    async fn is_owner_closed(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<bool, ProvisioningError> {
        let mut conn = self
            .db
            .acquire()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
        is_owner_closed_in_tx(&mut conn, owner_kind, owner_id).await
    }

    async fn owner_access_snapshot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<Option<OwnerAccessSnapshot>, ProvisioningError> {
        if owner_kind != OwnerKind::Account {
            return Ok(None);
        }
        let row = sqlx::query(
            r#"
            SELECT status, access_generation
            FROM accounts
            WHERE id = $1
            "#,
        )
        .bind(owner_id)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
        Ok(row.map(|row| {
            let status: String = row.try_get("status").unwrap_or_default();
            let access_generation: i64 = row.try_get("access_generation").unwrap_or(0);
            OwnerAccessSnapshot {
                active: status == "active",
                access_generation,
            }
        }))
    }

    async fn claim_due_operation(
        &self,
        resource_kind: ResourceKind,
        lease_duration: Duration,
        now: DateTime<Utc>,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let lease_until = now + lease_duration;
        let row = sqlx::query(
            r#"
            UPDATE provisioning_operations
            SET state = 'processing',
                attempts = attempts + 1,
                lease_until = $2,
                updated_at = $3
            WHERE id = (
                SELECT id
                FROM provisioning_operations
                WHERE resource_kind = $1
                  AND state IN ('pending', 'retryable')
                  AND (next_retry_at IS NULL OR next_retry_at <= $3)
                  AND (lease_until IS NULL OR lease_until <= $3)
                  AND ($4::UUID IS NULL OR owner_id = $4)
                ORDER BY COALESCE(next_retry_at, created_at) ASC
                LIMIT 1
                FOR UPDATE SKIP LOCKED
            )
            RETURNING
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            "#,
        )
        .bind(resource_kind.as_str())
        .bind(lease_until)
        .bind(now)
        .bind(self.owner_filter)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        row.as_ref().map(decode_operation_row).transpose()
    }

    async fn finalize_operation(
        &self,
        id: Uuid,
        transition: OperationTransition,
    ) -> Result<PersistOutcome, ProvisioningError> {
        let mut tx = self
            .db
            .begin()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        let existing_row = sqlx::query(
            r#"
            SELECT
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            FROM provisioning_operations
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        let Some(existing_row) = existing_row else {
            return Err(ProvisioningError::OperationNotFound(id));
        };
        let existing = decode_operation_row(&existing_row)?;

        if existing.state == ProvisioningState::Revoked {
            tx.commit()
                .await
                .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
            return Ok(PersistOutcome::SkippedRevoked);
        }

        let owner_closed =
            is_owner_closed_in_tx(&mut tx, existing.owner_kind, existing.owner_id).await?;
        if owner_closed {
            let blocked_row = sqlx::query(
                r#"
                UPDATE provisioning_operations
                SET state = 'blocked',
                    lease_until = NULL,
                    next_retry_at = NULL,
                    error_code = 'owner_closed',
                    updated_at = $2
                WHERE id = $1
                  AND state <> 'revoked'
                RETURNING
                    id, owner_kind, owner_id, resource_kind, slot, operation_id,
                    state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
                "#,
            )
            .bind(id)
            .bind(transition.updated_at)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

            tx.commit()
                .await
                .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
            return Ok(PersistOutcome::BlockedOwnerClosed(decode_operation_row(
                &blocked_row,
            )?));
        }

        let updated_row = sqlx::query(
            r#"
            UPDATE provisioning_operations
            SET state = $2,
                external_id = COALESCE($3, external_id),
                lease_until = NULL,
                next_retry_at = $4,
                error_code = $5,
                updated_at = $6
            WHERE id = $1
              AND state <> 'revoked'
            RETURNING
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            "#,
        )
        .bind(id)
        .bind(transition.state.as_str())
        .bind(transition.external_id.as_deref())
        .bind(transition.next_retry_at)
        .bind(transition.error_code.as_deref())
        .bind(transition.updated_at)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        match updated_row {
            Some(row) => Ok(PersistOutcome::Updated(decode_operation_row(&row)?)),
            None => Ok(PersistOutcome::SkippedRevoked),
        }
    }

    async fn revoke_operation(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        reason: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let row = sqlx::query(
            r#"
            UPDATE provisioning_operations
            SET state = 'revoked',
                lease_until = NULL,
                next_retry_at = NULL,
                error_code = $5,
                updated_at = $6
            WHERE owner_kind = $1
              AND owner_id = $2
              AND resource_kind = $3
              AND slot = $4
            RETURNING
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            "#,
        )
        .bind(owner_kind.as_str())
        .bind(owner_id)
        .bind(resource_kind.as_str())
        .bind(slot)
        .bind(reason)
        .bind(now)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        row.as_ref().map(decode_operation_row).transpose()
    }

    async fn reset_unknown_to_pending(
        &self,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<PersistOutcome, ProvisioningError> {
        let mut tx = self
            .db
            .begin()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        let existing_row = sqlx::query(
            r#"
            SELECT
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            FROM provisioning_operations
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        let Some(existing_row) = existing_row else {
            return Err(ProvisioningError::OperationNotFound(id));
        };
        let existing = decode_operation_row(&existing_row)?;

        if existing.state == ProvisioningState::Revoked {
            tx.commit()
                .await
                .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
            return Ok(PersistOutcome::SkippedRevoked);
        }

        if is_owner_closed_in_tx(&mut tx, existing.owner_kind, existing.owner_id).await? {
            let blocked_row = sqlx::query(
                r#"
                UPDATE provisioning_operations
                SET state = 'blocked',
                    lease_until = NULL,
                    next_retry_at = NULL,
                    error_code = 'owner_closed',
                    updated_at = $2
                WHERE id = $1
                  AND state <> 'revoked'
                RETURNING
                    id, owner_kind, owner_id, resource_kind, slot, operation_id,
                    state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
                "#,
            )
            .bind(id)
            .bind(now)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
            tx.commit()
                .await
                .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
            return Ok(PersistOutcome::BlockedOwnerClosed(decode_operation_row(
                &blocked_row,
            )?));
        }

        let row = sqlx::query(
            r#"
            UPDATE provisioning_operations
            SET state = 'pending',
                lease_until = NULL,
                next_retry_at = $2,
                error_code = NULL,
                updated_at = $2
            WHERE id = $1
              AND state = 'unknown'
            RETURNING
                id, owner_kind, owner_id, resource_kind, slot, operation_id,
                state, external_id, attempts, lease_until, next_retry_at, error_code, updated_at
            "#,
        )
        .bind(id)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        match row {
            Some(row) => Ok(PersistOutcome::Updated(decode_operation_row(&row)?)),
            None => Err(ProvisioningError::InvalidStateTransition {
                operation_id: existing.operation_id,
                current: existing.state,
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// Background provisioning worker (`domain_outbox` + `provisioning_operations`)
// ---------------------------------------------------------------------------

/// Summary of one background provisioning worker polling tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProvisioningWorkerTickReport {
    pub outbox_events_processed: usize,
    pub operations_processed: usize,
    pub skipped_disabled: bool,
    pub skipped_dry_run: bool,
}

/// Reads Rox account rollout flags (`ROX_FLAG_RESOURCE_PROVISIONING`,
/// `ROX_FLAG_DIAGNOSTIC_DRY_RUN`, and per-resource flags) from the environment.
pub fn load_provisioning_flags() -> RoxAccountFlags {
    RoxAccountFlags::from_env_lookup(|key| rox_env_var::optional_read_env_var(key).ok().flatten())
}

// ---------------------------------------------------------------------------
// Real idempotent provisioners for personal/team folders, starter content,
// and welcome/team channels (completing #102 / ASI-704)
// ---------------------------------------------------------------------------

const DRIVE_FOLDER_NAMESPACE: Uuid = Uuid::from_u128(0x8c2a_71d4_5e93_4b16_92f0_4a8b_1c3d_7e59);
const STARTER_CHANNEL_NAMESPACE: Uuid = Uuid::from_u128(0x61b4_9e20_3f7c_4a85_b3d1_8e50_2a9f_4c18);
/// Matches `STARTER_DOC_ID_NAMESPACE` in `document_storage_service` (`initialize_starter_docs.rs`).
const STARTER_DOC_ID_NAMESPACE: Uuid = Uuid::from_u128(0x3d1c_5f86_9e4b_45d2_a7c8_6b0e_2f9a_1d47);
const STARTER_HOW_TO_GUIDE_NAME: &str = "Rox how to guide";
const STARTER_TASK_NAMES: [&str; 3] = [
    "Intro to tasks",
    "Advanced task features",
    "How we use tasks at Rox",
];

/// Deterministic UUIDv5 for an account or team root folder slot.
pub fn deterministic_drive_folder_uuid(owner_kind: OwnerKind, owner_id: Uuid, slot: &str) -> Uuid {
    Uuid::new_v5(
        &DRIVE_FOLDER_NAMESPACE,
        format!("folder:{}:{owner_id}:{slot}", owner_kind.as_str()).as_bytes(),
    )
}

fn deterministic_drive_share_perm_uuid(owner_kind: OwnerKind, owner_id: Uuid, slot: &str) -> Uuid {
    Uuid::new_v5(
        &DRIVE_FOLDER_NAMESPACE,
        format!("perm:{}:{owner_id}:{slot}", owner_kind.as_str()).as_bytes(),
    )
}

/// Deterministic UUIDv5 for a user's starter document, matching `document_storage_service`.
pub fn deterministic_starter_doc_uuid(rox_user_id: &str, document_name: &str) -> Uuid {
    Uuid::new_v5(
        &STARTER_DOC_ID_NAMESPACE,
        format!("{rox_user_id}:{document_name}").as_bytes(),
    )
}

fn deterministic_starter_channel_uuid(owner_kind: OwnerKind, owner_id: Uuid, slot: &str) -> Uuid {
    Uuid::new_v5(
        &STARTER_CHANNEL_NAMESPACE,
        format!("channel:{}:{owner_id}:{slot}", owner_kind.as_str()).as_bytes(),
    )
}

/// Resolved account identity passed to starter resource backends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProvisioningAccountIdentity {
    pub account_id: Uuid,
    pub handle: String,
    pub rox_address: String,
    pub rox_user_profile_id: String,
    pub fusionauth_user_id: String,
}

impl ProvisioningAccountIdentity {
    /// Extracts the external login email from `macro|<email>` when present.
    pub fn login_email(&self) -> &str {
        self.rox_user_profile_id
            .strip_prefix("macro|")
            .unwrap_or(&self.rox_address)
    }
}

/// Error classification returned by provisioning backends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvisioningBackendError {
    Retryable(String),
    Blocked(String),
    TimeoutAfterSend,
}

impl ProvisioningBackendError {
    fn into_attempt_result(self) -> ProvisionAttemptResult {
        match self {
            Self::Retryable(error_code) => ProvisionAttemptResult::Retryable { error_code },
            Self::Blocked(error_code) => ProvisionAttemptResult::Blocked { error_code },
            Self::TimeoutAfterSend => ProvisionAttemptResult::TimeoutAfterSend,
        }
    }
}

/// Resolves an immutable `account_id` into its [`ProvisioningAccountIdentity`].
#[async_trait::async_trait]
pub trait AccountIdentityLookup: Send + Sync {
    async fn resolve_account_identity(
        &self,
        account_id: Uuid,
    ) -> Result<Result<ProvisioningAccountIdentity, &'static str>, String>;
}

/// PostgreSQL-backed [`AccountIdentityLookup`].
#[derive(Clone)]
pub struct PgAccountIdentityLookup {
    pool: PgPool,
}

impl PgAccountIdentityLookup {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl AccountIdentityLookup for PgAccountIdentityLookup {
    async fn resolve_account_identity(
        &self,
        account_id: Uuid,
    ) -> Result<Result<ProvisioningAccountIdentity, &'static str>, String> {
        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|e| format!("db_acquire_failed: {e}"))?;
        match load_account_rox_identity_in_tx(&mut conn, account_id).await {
            Ok(Ok(identity)) => Ok(Ok(ProvisioningAccountIdentity {
                account_id,
                handle: identity.handle.as_str().to_owned(),
                rox_address: identity.address,
                rox_user_profile_id: identity.rox_id,
                fusionauth_user_id: identity.fusionauth_user_id,
            })),
            Ok(Err(code)) => Ok(Err(code)),
            Err(err) => Err(format!("load_account_identity_failed: {err}")),
        }
    }
}

/// Persists and queries idempotent `account_resource_receipts` confirmations.
#[async_trait::async_trait]
pub trait ResourceReceiptRecorder: Send + Sync {
    async fn find_ready_receipt(
        &self,
        account_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
    ) -> Result<Option<String>, String>;

    async fn record_ready_receipt(
        &self,
        account_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        operation_id: Uuid,
        source: &str,
        reason: &str,
        external_id: &str,
    ) -> Result<(), String>;
}

/// PostgreSQL-backed [`ResourceReceiptRecorder`] writing to `account_resource_receipts`.
#[derive(Clone)]
pub struct PgResourceReceiptRecorder {
    pool: PgPool,
}

impl PgResourceReceiptRecorder {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl ResourceReceiptRecorder for PgResourceReceiptRecorder {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime sqlx query reads account_resource_receipts"
    )]
    async fn find_ready_receipt(
        &self,
        account_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
    ) -> Result<Option<String>, String> {
        sqlx::query_scalar::<_, Option<String>>(
            r#"
            SELECT external_id
            FROM account_resource_receipts
            WHERE account_id = $1
              AND resource_kind = $2
              AND slot = $3
              AND state = 'ready'
            ORDER BY observed_at DESC
            LIMIT 1
            "#,
        )
        .bind(account_id)
        .bind(resource_kind.as_str())
        .bind(slot)
        .fetch_optional(&self.pool)
        .await
        .map(|opt| opt.flatten())
        .map_err(|e| e.to_string())
    }

    async fn record_ready_receipt(
        &self,
        account_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        operation_id: Uuid,
        source: &str,
        reason: &str,
        external_id: &str,
    ) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        crate::service::account_state::record_resource_receipt_in_tx(
            &mut tx,
            &crate::service::account_state::ResourceReceiptInput {
                account_id,
                resource_kind: resource_kind.as_str().to_owned(),
                slot: slot.to_owned(),
                operation_id,
                source: source.to_owned(),
                state: crate::service::account_state::ResourceState::Ready,
                reason: Some(reason.to_owned()),
                external_id: Some(external_id.to_owned()),
                observed_at: None,
            },
        )
        .await
        .map_err(|e| e.to_string())?;
        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Backend port for initializing personal and team root storage folders.
#[async_trait::async_trait]
pub trait DriveFolderBackend: Send + Sync {
    async fn ensure_personal_folder(
        &self,
        identity: &ProvisioningAccountIdentity,
        slot: &str,
        operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError>;

    async fn ensure_team_shared_folder(
        &self,
        team_id: Uuid,
        slot: &str,
        operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError>;

    async fn find_existing_folder(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        slot: &str,
    ) -> Result<Option<Uuid>, String>;
}

/// PostgreSQL-backed personal/team root folder initializer (`"Project"`, `"SharePermission"`,
/// `"ProjectPermission"`, `entity`, `entity_access`, and `storage_accounts`).
#[derive(Clone)]
pub struct PgDriveFolderBackend {
    pool: PgPool,
}

impl PgDriveFolderBackend {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl DriveFolderBackend for PgDriveFolderBackend {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime sqlx queries initialize personal root folder and storage_accounts"
    )]
    async fn ensure_personal_folder(
        &self,
        identity: &ProvisioningAccountIdentity,
        slot: &str,
        _operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError> {
        let folder_uuid =
            deterministic_drive_folder_uuid(OwnerKind::Account, identity.account_id, slot);
        let perm_uuid =
            deterministic_drive_share_perm_uuid(OwnerKind::Account, identity.account_id, slot);
        let folder_id_str = folder_uuid.to_string();
        let perm_id_str = perm_uuid.to_string();

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ProvisioningBackendError::Retryable("db_begin_failed".to_owned()))?;

        sqlx::query(
            r#"
            INSERT INTO "Project" ("id", "name", "userId", "parentId", "createdAt", "updatedAt")
            VALUES ($1, 'Personal', $2, NULL, NOW(), NOW())
            ON CONFLICT ("id") DO NOTHING
            "#,
        )
        .bind(&folder_id_str)
        .bind(&identity.rox_user_profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_personal_folder_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO "SharePermission" ("id", "linkShare", "linkShareAccessLevel", "createdAt", "updatedAt")
            VALUES ($1, NULL, NULL, NOW(), NOW())
            ON CONFLICT ("id") DO NOTHING
            "#,
        )
        .bind(&perm_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_folder_share_perm_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO "ProjectPermission" ("projectId", "sharePermissionId")
            VALUES ($1, $2)
            ON CONFLICT ("projectId") DO NOTHING
            "#,
        )
        .bind(&folder_id_str)
        .bind(&perm_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_project_permission_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO entity (id, entity_type, owner_type, owner_id, created_at, updated_at)
            VALUES ($1, 'project', 'user'::entity_owner_type, $2, NOW(), NOW())
            ON CONFLICT (id) DO NOTHING
            "#,
        )
        .bind(folder_uuid)
        .bind(&identity.rox_user_profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_folder_entity_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'project', $2, 'user'::entity_access_source_type, 'owner'::"AccessLevel")
            ON CONFLICT (entity_id, entity_type, source_id, source_type)
            WHERE granted_from_project_id IS NULL
            DO NOTHING
            "#,
        )
        .bind(folder_uuid)
        .bind(&identity.rox_user_profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_folder_access_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO "UserHistory" ("userId", "itemId", "itemType")
            SELECT $1, $2, 'project'
            WHERE EXISTS (SELECT 1 FROM "User" WHERE id = $1)
            ON CONFLICT ("userId", "itemId", "itemType") DO NOTHING
            "#,
        )
        .bind(&identity.rox_user_profile_id)
        .bind(&folder_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_folder_history_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
            VALUES ('account', $1, $2)
            ON CONFLICT (owner_kind, owner_id) DO NOTHING
            "#,
        )
        .bind(identity.account_id)
        .bind(user_quota::DEFAULT_STORAGE_QUOTA_BYTES)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_storage_account_failed".to_owned())
        })?;

        tx.commit().await.map_err(|_| {
            ProvisioningBackendError::Retryable("personal_folder_commit_failed".to_owned())
        })?;

        Ok(folder_uuid)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime sqlx queries initialize team shared root folder and storage_accounts"
    )]
    async fn ensure_team_shared_folder(
        &self,
        team_id: Uuid,
        slot: &str,
        _operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError> {
        let folder_uuid = deterministic_drive_folder_uuid(OwnerKind::Team, team_id, slot);
        let perm_uuid = deterministic_drive_share_perm_uuid(OwnerKind::Team, team_id, slot);
        let folder_id_str = folder_uuid.to_string();
        let perm_id_str = perm_uuid.to_string();
        let team_id_str = team_id.to_string();

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ProvisioningBackendError::Retryable("db_begin_failed".to_owned()))?;

        sqlx::query(
            r#"
            INSERT INTO "Project" ("id", "name", "userId", "parentId", "createdAt", "updatedAt")
            VALUES ($1, 'Shared', $2, NULL, NOW(), NOW())
            ON CONFLICT ("id") DO NOTHING
            "#,
        )
        .bind(&folder_id_str)
        .bind(&team_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| ProvisioningBackendError::Retryable("upsert_team_folder_failed".to_owned()))?;

        sqlx::query(
            r#"
            INSERT INTO "SharePermission" ("id", "linkShare", "linkShareAccessLevel", "createdAt", "updatedAt")
            VALUES ($1, NULL, NULL, NOW(), NOW())
            ON CONFLICT ("id") DO NOTHING
            "#,
        )
        .bind(&perm_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_folder_share_perm_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO "ProjectPermission" ("projectId", "sharePermissionId")
            VALUES ($1, $2)
            ON CONFLICT ("projectId") DO NOTHING
            "#,
        )
        .bind(&folder_id_str)
        .bind(&perm_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_project_permission_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO entity (id, entity_type, owner_type, owner_id, created_at, updated_at)
            VALUES ($1, 'project', 'team'::entity_owner_type, $2, NOW(), NOW())
            ON CONFLICT (id) DO NOTHING
            "#,
        )
        .bind(folder_uuid)
        .bind(&team_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_team_folder_entity_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'project', $2, 'team'::entity_access_source_type, 'owner'::"AccessLevel")
            ON CONFLICT (entity_id, entity_type, source_id, source_type)
            WHERE granted_from_project_id IS NULL
            DO NOTHING
            "#,
        )
        .bind(folder_uuid)
        .bind(&team_id_str)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_team_folder_access_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
            VALUES ('team', $1, $2)
            ON CONFLICT (owner_kind, owner_id) DO NOTHING
            "#,
        )
        .bind(team_id)
        .bind(user_quota::storage_quota::TEAM_BASE_QUOTA_BYTES)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_team_storage_account_failed".to_owned())
        })?;

        tx.commit().await.map_err(|_| {
            ProvisioningBackendError::Retryable("team_folder_commit_failed".to_owned())
        })?;

        Ok(folder_uuid)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile reads Project row by deterministic folder id"
    )]
    async fn find_existing_folder(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        slot: &str,
    ) -> Result<Option<Uuid>, String> {
        let folder_uuid = deterministic_drive_folder_uuid(owner_kind, owner_id, slot);
        let exists: bool = sqlx::query_scalar(
            r#"SELECT EXISTS(SELECT 1 FROM "Project" WHERE "id" = $1 AND "deletedAt" IS NULL)"#,
        )
        .bind(folder_uuid.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(exists.then_some(folder_uuid))
    }
}

/// Real idempotent provisioner for `(drive_folder, personal)` and `(drive_folder, team_shared)`.
pub struct DriveFolderProvisioner<B, I, R> {
    backend: B,
    identities: I,
    receipts: R,
}

impl<B, I, R> DriveFolderProvisioner<B, I, R> {
    pub fn new(backend: B, identities: I, receipts: R) -> Self {
        Self {
            backend,
            identities,
            receipts,
        }
    }
}

#[async_trait::async_trait]
impl<B, I, R> ResourceProvisioner for DriveFolderProvisioner<B, I, R>
where
    B: DriveFolderBackend + 'static,
    I: AccountIdentityLookup + 'static,
    R: ResourceReceiptRecorder + 'static,
{
    fn resource_kind(&self) -> ResourceKind {
        ResourceKind::DriveFolder
    }

    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        match op.owner_kind {
            OwnerKind::Account => {
                if let Ok(Some(existing_ext)) = self
                    .receipts
                    .find_ready_receipt(op.owner_id, ResourceKind::DriveFolder, &op.slot)
                    .await
                {
                    return ProvisionAttemptResult::Ready {
                        external_id: existing_ext,
                    };
                }

                let identity = match self.identities.resolve_account_identity(op.owner_id).await {
                    Ok(Ok(id)) => id,
                    Ok(Err(code)) => {
                        return ProvisionAttemptResult::Blocked {
                            error_code: code.to_owned(),
                        };
                    }
                    Err(_) => {
                        return ProvisionAttemptResult::Retryable {
                            error_code: "load_account_identity_failed".to_owned(),
                        };
                    }
                };

                let folder_uuid = match self
                    .backend
                    .ensure_personal_folder(&identity, &op.slot, op.operation_id)
                    .await
                {
                    Ok(uuid) => uuid,
                    Err(err) => return err.into_attempt_result(),
                };

                let external_id = format!("rox-folder:{folder_uuid}");
                if self
                    .receipts
                    .record_ready_receipt(
                        op.owner_id,
                        ResourceKind::DriveFolder,
                        &op.slot,
                        op.operation_id,
                        "document_storage_service",
                        "personal folder initialized",
                        &external_id,
                    )
                    .await
                    .is_err()
                {
                    return ProvisionAttemptResult::Retryable {
                        error_code: "record_drive_folder_receipt_failed".to_owned(),
                    };
                }

                ProvisionAttemptResult::Ready { external_id }
            }
            OwnerKind::Team => {
                match self
                    .backend
                    .ensure_team_shared_folder(op.owner_id, &op.slot, op.operation_id)
                    .await
                {
                    Ok(folder_uuid) => ProvisionAttemptResult::Ready {
                        external_id: format!("rox-team-folder:{folder_uuid}"),
                    },
                    Err(err) => err.into_attempt_result(),
                }
            }
        }
    }

    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
        if op.owner_kind == OwnerKind::Account {
            match self
                .receipts
                .find_ready_receipt(op.owner_id, ResourceKind::DriveFolder, &op.slot)
                .await
            {
                Ok(Some(external_id)) => return ReconcileResult::Found { external_id },
                Ok(None) => {}
                Err(err) => {
                    return ReconcileResult::Unknown { error_code: err };
                }
            }
        }

        match self
            .backend
            .find_existing_folder(op.owner_kind, op.owner_id, &op.slot)
            .await
        {
            Ok(Some(folder_uuid)) => {
                let prefix = match op.owner_kind {
                    OwnerKind::Account => "rox-folder",
                    OwnerKind::Team => "rox-team-folder",
                };
                let external_id = format!("{prefix}:{folder_uuid}");
                if op.owner_kind == OwnerKind::Account {
                    let _ = self
                        .receipts
                        .record_ready_receipt(
                            op.owner_id,
                            ResourceKind::DriveFolder,
                            &op.slot,
                            op.operation_id,
                            "document_storage_service",
                            "personal folder reconciled",
                            &external_id,
                        )
                        .await;
                }
                ReconcileResult::Found { external_id }
            }
            Ok(None) => ReconcileResult::NotFound,
            Err(error_code) => ReconcileResult::Unknown { error_code },
        }
    }
}

/// Backend port for initializing starter guide + starter tasks in `document_storage_service`.
#[async_trait::async_trait]
pub trait StarterContentBackend: Send + Sync {
    async fn initialize_starter_docs_and_tasks(
        &self,
        identity: &ProvisioningAccountIdentity,
        operation_id: Uuid,
    ) -> Result<String, ProvisioningBackendError>;

    async fn find_existing_starter_content(
        &self,
        identity: &ProvisioningAccountIdentity,
    ) -> Result<Option<String>, String>;
}

/// Production [`StarterContentBackend`] calling `DocumentStorageServiceClient::initialize_starter_docs`.
#[derive(Clone)]
pub struct DssStarterContentBackend {
    pool: PgPool,
    client: Arc<document_storage_service_client::DocumentStorageServiceClient>,
}

impl DssStarterContentBackend {
    pub fn new(
        pool: PgPool,
        client: Arc<document_storage_service_client::DocumentStorageServiceClient>,
    ) -> Self {
        Self { pool, client }
    }
}

#[async_trait::async_trait]
impl StarterContentBackend for DssStarterContentBackend {
    async fn initialize_starter_docs_and_tasks(
        &self,
        identity: &ProvisioningAccountIdentity,
        _operation_id: Uuid,
    ) -> Result<String, ProvisioningBackendError> {
        match self
            .client
            .initialize_starter_docs(&identity.rox_user_profile_id)
            .await
        {
            Ok(Some(guide)) => Ok(guide.document_id),
            Ok(None) => Ok(deterministic_starter_doc_uuid(
                &identity.rox_user_profile_id,
                STARTER_HOW_TO_GUIDE_NAME,
            )
            .to_string()),
            Err(err) => {
                tracing::warn!(
                    error = ?err,
                    account_id = %identity.account_id,
                    "document_storage_service starter docs initialization failed; marking retryable"
                );
                Err(ProvisioningBackendError::Retryable(
                    "dss_starter_docs_failed".to_owned(),
                ))
            }
        }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile checks deterministic starter guide row in Document"
    )]
    async fn find_existing_starter_content(
        &self,
        identity: &ProvisioningAccountIdentity,
    ) -> Result<Option<String>, String> {
        let guide_id = deterministic_starter_doc_uuid(
            &identity.rox_user_profile_id,
            STARTER_HOW_TO_GUIDE_NAME,
        )
        .to_string();
        let exists: bool = sqlx::query_scalar(
            r#"SELECT EXISTS(SELECT 1 FROM "Document" WHERE "id" = $1 AND "deletedAt" IS NULL)"#,
        )
        .bind(&guide_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(exists.then_some(guide_id))
    }
}

/// PostgreSQL-direct [`StarterContentBackend`] used when running DB-only worker ticks
/// without an external HTTP `document_storage_service` server.
#[derive(Clone)]
pub struct PgStarterContentBackend {
    pool: PgPool,
}

impl PgStarterContentBackend {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl StarterContentBackend for PgStarterContentBackend {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime sqlx queries seed deterministic starter guide and task documents"
    )]
    async fn initialize_starter_docs_and_tasks(
        &self,
        identity: &ProvisioningAccountIdentity,
        _operation_id: Uuid,
    ) -> Result<String, ProvisioningBackendError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ProvisioningBackendError::Retryable("db_begin_failed".to_owned()))?;

        let guide_uuid = deterministic_starter_doc_uuid(
            &identity.rox_user_profile_id,
            STARTER_HOW_TO_GUIDE_NAME,
        );
        let mut docs_to_seed = Vec::with_capacity(1 + STARTER_TASK_NAMES.len());
        docs_to_seed.push((guide_uuid, STARTER_HOW_TO_GUIDE_NAME, "note"));
        for task_name in STARTER_TASK_NAMES {
            let task_uuid =
                deterministic_starter_doc_uuid(&identity.rox_user_profile_id, task_name);
            docs_to_seed.push((task_uuid, task_name, "task"));
        }

        for (doc_uuid, doc_name, sub_type) in docs_to_seed {
            let doc_id_str = doc_uuid.to_string();
            let perm_id_str = Uuid::new_v5(
                &STARTER_DOC_ID_NAMESPACE,
                format!("perm:{doc_id_str}").as_bytes(),
            )
            .to_string();

            sqlx::query(
                r#"
                INSERT INTO "Document" ("id", "owner", "name", "fileType", "subType")
                VALUES ($1, $2, $3, 'md', $4)
                ON CONFLICT ("id") DO NOTHING
                "#,
            )
            .bind(&doc_id_str)
            .bind(&identity.rox_user_profile_id)
            .bind(doc_name)
            .bind(sub_type)
            .execute(&mut *tx)
            .await
            .map_err(|_| {
                ProvisioningBackendError::Retryable("upsert_starter_doc_failed".to_owned())
            })?;

            sqlx::query(
                r#"
                INSERT INTO "SharePermission" ("id", "linkShare", "linkShareAccessLevel", "createdAt", "updatedAt")
                VALUES ($1, NULL, NULL, NOW(), NOW())
                ON CONFLICT ("id") DO NOTHING
                "#,
            )
            .bind(&perm_id_str)
            .execute(&mut *tx)
            .await
            .map_err(|_| {
                ProvisioningBackendError::Retryable("upsert_starter_doc_perm_failed".to_owned())
            })?;

            sqlx::query(
                r#"
                INSERT INTO "DocumentPermission" ("documentId", "sharePermissionId")
                VALUES ($1, $2)
                ON CONFLICT ("documentId") DO NOTHING
                "#,
            )
            .bind(&doc_id_str)
            .bind(&perm_id_str)
            .execute(&mut *tx)
            .await
            .map_err(|_| {
                ProvisioningBackendError::Retryable("upsert_doc_permission_link_failed".to_owned())
            })?;

            sqlx::query(
                r#"
                INSERT INTO entity (id, entity_type, owner_type, owner_id, created_at, updated_at)
                VALUES ($1, 'document', 'user'::entity_owner_type, $2, NOW(), NOW())
                ON CONFLICT (id) DO NOTHING
                "#,
            )
            .bind(doc_uuid)
            .bind(&identity.rox_user_profile_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| {
                ProvisioningBackendError::Retryable("upsert_starter_doc_entity_failed".to_owned())
            })?;

            sqlx::query(
                r#"
                INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
                VALUES ($1, 'document', $2, 'user'::entity_access_source_type, 'owner'::"AccessLevel")
                ON CONFLICT (entity_id, entity_type, source_id, source_type)
                WHERE granted_from_project_id IS NULL
                DO NOTHING
                "#,
            )
            .bind(doc_uuid)
            .bind(&identity.rox_user_profile_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| {
                ProvisioningBackendError::Retryable("upsert_starter_doc_access_failed".to_owned())
            })?;
        }

        tx.commit().await.map_err(|_| {
            ProvisioningBackendError::Retryable("starter_docs_commit_failed".to_owned())
        })?;

        Ok(guide_uuid.to_string())
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile checks deterministic starter guide row in Document"
    )]
    async fn find_existing_starter_content(
        &self,
        identity: &ProvisioningAccountIdentity,
    ) -> Result<Option<String>, String> {
        let guide_id = deterministic_starter_doc_uuid(
            &identity.rox_user_profile_id,
            STARTER_HOW_TO_GUIDE_NAME,
        )
        .to_string();
        let exists: bool = sqlx::query_scalar(
            r#"SELECT EXISTS(SELECT 1 FROM "Document" WHERE "id" = $1 AND "deletedAt" IS NULL)"#,
        )
        .bind(&guide_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(exists.then_some(guide_id))
    }
}

/// Real idempotent provisioner for `(starter_content, default)`.
pub struct StarterContentProvisioner<B, I, R> {
    backend: B,
    identities: I,
    receipts: R,
}

impl<B, I, R> StarterContentProvisioner<B, I, R> {
    pub fn new(backend: B, identities: I, receipts: R) -> Self {
        Self {
            backend,
            identities,
            receipts,
        }
    }
}

#[async_trait::async_trait]
impl<B, I, R> ResourceProvisioner for StarterContentProvisioner<B, I, R>
where
    B: StarterContentBackend + 'static,
    I: AccountIdentityLookup + 'static,
    R: ResourceReceiptRecorder + 'static,
{
    fn resource_kind(&self) -> ResourceKind {
        ResourceKind::StarterContent
    }

    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        if op.owner_kind != OwnerKind::Account {
            return ProvisionAttemptResult::Blocked {
                error_code: "unsupported_owner_kind".to_owned(),
            };
        }

        if let Ok(Some(existing_ext)) = self
            .receipts
            .find_ready_receipt(op.owner_id, ResourceKind::StarterContent, &op.slot)
            .await
        {
            return ProvisionAttemptResult::Ready {
                external_id: existing_ext,
            };
        }

        let identity = match self.identities.resolve_account_identity(op.owner_id).await {
            Ok(Ok(id)) => id,
            Ok(Err(code)) => {
                return ProvisionAttemptResult::Blocked {
                    error_code: code.to_owned(),
                };
            }
            Err(_) => {
                return ProvisionAttemptResult::Retryable {
                    error_code: "load_account_identity_failed".to_owned(),
                };
            }
        };

        let guide_id = match self
            .backend
            .initialize_starter_docs_and_tasks(&identity, op.operation_id)
            .await
        {
            Ok(id) => id,
            Err(err) => return err.into_attempt_result(),
        };

        let external_id = format!("rox-starter-content:{guide_id}");
        if self
            .receipts
            .record_ready_receipt(
                op.owner_id,
                ResourceKind::StarterContent,
                &op.slot,
                op.operation_id,
                "document_storage_service",
                "starter documents and tasks initialized",
                &external_id,
            )
            .await
            .is_err()
        {
            return ProvisionAttemptResult::Retryable {
                error_code: "record_starter_content_receipt_failed".to_owned(),
            };
        }

        ProvisionAttemptResult::Ready { external_id }
    }

    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
        if op.owner_kind != OwnerKind::Account {
            return ReconcileResult::NotFound;
        }

        match self
            .receipts
            .find_ready_receipt(op.owner_id, ResourceKind::StarterContent, &op.slot)
            .await
        {
            Ok(Some(external_id)) => return ReconcileResult::Found { external_id },
            Ok(None) => {}
            Err(error_code) => return ReconcileResult::Unknown { error_code },
        }

        let identity = match self.identities.resolve_account_identity(op.owner_id).await {
            Ok(Ok(id)) => id,
            Ok(Err(_)) => return ReconcileResult::NotFound,
            Err(error_code) => return ReconcileResult::Unknown { error_code },
        };

        match self.backend.find_existing_starter_content(&identity).await {
            Ok(Some(guide_id)) => {
                let external_id = format!("rox-starter-content:{guide_id}");
                let _ = self
                    .receipts
                    .record_ready_receipt(
                        op.owner_id,
                        ResourceKind::StarterContent,
                        &op.slot,
                        op.operation_id,
                        "document_storage_service",
                        "starter documents and tasks reconciled",
                        &external_id,
                    )
                    .await;
                ReconcileResult::Found { external_id }
            }
            Ok(None) => ReconcileResult::NotFound,
            Err(error_code) => ReconcileResult::Unknown { error_code },
        }
    }
}

/// Backend port for initializing the personal support welcome channel and team starter channel.
#[async_trait::async_trait]
pub trait StarterChannelBackend: Send + Sync {
    async fn ensure_welcome_support_channel(
        &self,
        identity: &ProvisioningAccountIdentity,
        channel_name: &str,
        operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError>;

    async fn ensure_team_general_channel(
        &self,
        team_id: Uuid,
        operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError>;

    async fn find_existing_channel(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        account_identity: Option<&ProvisioningAccountIdentity>,
        channel_name: Option<&str>,
    ) -> Result<Option<Uuid>, String>;
}

fn build_welcome_channel_name(identity: &ProvisioningAccountIdentity) -> String {
    if let Ok(parsed) = rox_user_id::email::Email::parse_from_str(identity.login_email()) {
        crate::api::webhooks::user::create_user_webhook::support_channel_name(&parsed)
    } else {
        format!("Rox Support x {}", identity.handle)
    }
}

/// Production [`StarterChannelBackend`] calling `ChannelService`, `FavoritesService`,
/// and `post_support_channel_welcome`.
#[derive(Clone)]
pub struct LiveStarterChannelBackend {
    pool: PgPool,
    channel_service: Arc<crate::api::context::ChannelServiceType>,
    channel_messages: Arc<dyn messages_core::api::MessageCommands>,
    favorites_service: Arc<crate::api::context::FavoritesServiceType>,
    entity_access_service: Arc<crate::api::context::EntityAccessServiceType>,
}

impl LiveStarterChannelBackend {
    pub fn new(
        pool: PgPool,
        channel_service: Arc<crate::api::context::ChannelServiceType>,
        channel_messages: Arc<dyn messages_core::api::MessageCommands>,
        favorites_service: Arc<crate::api::context::FavoritesServiceType>,
        entity_access_service: Arc<crate::api::context::EntityAccessServiceType>,
    ) -> Self {
        Self {
            pool,
            channel_service,
            channel_messages,
            favorites_service,
            entity_access_service,
        }
    }
}

#[async_trait::async_trait]
impl StarterChannelBackend for LiveStarterChannelBackend {
    #[allow(
        clippy::disallowed_methods,
        reason = "checks comms_channels before creating support welcome channel"
    )]
    async fn ensure_welcome_support_channel(
        &self,
        identity: &ProvisioningAccountIdentity,
        channel_name: &str,
        _operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError> {
        use channels_core::{
            models::{CreateChannelRequest, CreateChannelType},
            ports::ChannelService,
        };
        use favorites_core::ports::FavoritesService;

        if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT id
            FROM comms_channels
            WHERE owner_id = $1
              AND channel_type = 'private'::comms_channel_type
              AND name = $2
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .bind(&identity.rox_user_profile_id)
        .bind(channel_name)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("lookup_support_channel_failed".to_owned())
        })? {
            return Ok(existing_id);
        }

        let owner_id =
            rox_user_id::user_id::RoxUserIdStr::try_from(identity.rox_user_profile_id.clone())
                .map_err(|_| {
                    ProvisioningBackendError::Blocked("invalid_account_rox_user_id".to_owned())
                })?;

        let participants = crate::api::webhooks::user::create_user_webhook::ROX_SUPPORT_EMAILS
            .into_iter()
            .map(rox_user_id::user_id::RoxUserIdStr::try_from_email)
            .collect::<Result<HashSet<_>, _>>()
            .map_err(|_| {
                ProvisioningBackendError::Blocked("invalid_support_participants".to_owned())
            })?;

        let channel = self
            .channel_service
            .create_system_channel(
                owner_id.clone(),
                CreateChannelRequest {
                    name: Some(channel_name.to_owned()),
                    channel_type: CreateChannelType::Private,
                    team_id: None,
                    auto_join_team: false,
                    participants,
                },
            )
            .await
            .map_err(|err| {
                tracing::warn!(
                    error = ?err,
                    account_id = %identity.account_id,
                    "failed to create personal welcome support channel"
                );
                ProvisioningBackendError::Retryable("create_support_channel_failed".to_owned())
            })?;

        let channel_uuid = Uuid::parse_str(&channel.id).map_err(|_| {
            ProvisioningBackendError::Retryable("invalid_created_channel_id".to_owned())
        })?;

        let channel_entity = entity_kind::EntityType::Channel.with_entity_str(&channel.id);
        if let Err(err) = self
            .favorites_service
            .add_favorite_with_established_access(&owner_id, &channel_entity)
            .await
        {
            tracing::warn!(
                error = ?err,
                channel_id = %channel.id,
                "failed to favorite welcome support channel"
            );
        }

        let welcome_gateway =
            crate::service::user::support_channel_welcome::AuthorizedSupportChannelMessages::new(
                self.channel_messages.clone(),
                self.entity_access_service.clone(),
            );
        if let Err(err) =
            crate::service::user::support_channel_welcome::post_support_channel_welcome(
                &welcome_gateway,
                &channel.id,
                owner_id,
            )
            .await
        {
            tracing::warn!(
                error = ?err,
                channel_id = %channel.id,
                "failed to post support welcome message; channel itself is ready"
            );
        }

        Ok(channel_uuid)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "checks comms_channels and team_user before creating team general channel"
    )]
    async fn ensure_team_general_channel(
        &self,
        team_id: Uuid,
        _operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError> {
        use channels_core::{
            models::{CreateChannelRequest, CreateChannelType, Sender},
            ports::ChannelService,
        };

        if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT id
            FROM comms_channels
            WHERE team_id = $1
              AND channel_type = 'team'::comms_channel_type
              AND lower(name) = 'general'
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ProvisioningBackendError::Retryable("lookup_team_channel_failed".to_owned()))?
        {
            return Ok(existing_id);
        }

        let Some(owner_raw) = sqlx::query_scalar::<_, String>(
            r#"
            SELECT user_id
            FROM team_user
            WHERE team_id = $1
            ORDER BY (role::text = 'admin') DESC, created_at ASC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ProvisioningBackendError::Retryable("lookup_team_owner_failed".to_owned()))?
        else {
            return Err(ProvisioningBackendError::Blocked(
                "missing_team_owner".to_owned(),
            ));
        };

        let owner = rox_user_id::user_id::RoxUserIdStr::try_from(owner_raw).map_err(|_| {
            ProvisioningBackendError::Blocked("invalid_team_owner_user_id".to_owned())
        })?;

        let channel = self
            .channel_service
            .create_channel(
                Sender::new_from_user(owner.clone()),
                None,
                CreateChannelRequest {
                    name: Some("general".to_owned()),
                    channel_type: CreateChannelType::Team,
                    team_id: Some(team_id),
                    auto_join_team: true,
                    participants: HashSet::from([owner]),
                },
            )
            .await
            .map_err(|_| {
                ProvisioningBackendError::Retryable("create_team_channel_failed".to_owned())
            })?;

        Uuid::parse_str(&channel.id).map_err(|_| {
            ProvisioningBackendError::Retryable("invalid_created_channel_id".to_owned())
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile queries comms_channels"
    )]
    async fn find_existing_channel(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        account_identity: Option<&ProvisioningAccountIdentity>,
        channel_name: Option<&str>,
    ) -> Result<Option<Uuid>, String> {
        match owner_kind {
            OwnerKind::Account => {
                let (Some(identity), Some(name)) = (account_identity, channel_name) else {
                    return Ok(None);
                };
                sqlx::query_scalar::<_, Uuid>(
                    r#"
                    SELECT id
                    FROM comms_channels
                    WHERE owner_id = $1
                      AND channel_type = 'private'::comms_channel_type
                      AND name = $2
                    ORDER BY created_at ASC
                    LIMIT 1
                    "#,
                )
                .bind(&identity.rox_user_profile_id)
                .bind(name)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| e.to_string())
            }
            OwnerKind::Team => sqlx::query_scalar::<_, Uuid>(
                r#"
                SELECT id
                FROM comms_channels
                WHERE team_id = $1
                  AND channel_type = 'team'::comms_channel_type
                  AND lower(name) = 'general'
                ORDER BY created_at ASC
                LIMIT 1
                "#,
            )
            .bind(owner_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string()),
        }
    }
}

/// PostgreSQL-direct [`StarterChannelBackend`] used when running DB-only worker ticks
/// without an event broker or connection gateway runtime.
#[derive(Clone)]
pub struct PgStarterChannelBackend {
    pool: PgPool,
}

impl PgStarterChannelBackend {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl StarterChannelBackend for PgStarterChannelBackend {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime sqlx queries initialize comms_channels and participant membership"
    )]
    async fn ensure_welcome_support_channel(
        &self,
        identity: &ProvisioningAccountIdentity,
        channel_name: &str,
        _operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError> {
        if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT id
            FROM comms_channels
            WHERE owner_id = $1
              AND channel_type = 'private'::comms_channel_type
              AND name = $2
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .bind(&identity.rox_user_profile_id)
        .bind(channel_name)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("lookup_support_channel_failed".to_owned())
        })? {
            return Ok(existing_id);
        }

        let channel_uuid =
            deterministic_starter_channel_uuid(OwnerKind::Account, identity.account_id, "default");
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ProvisioningBackendError::Retryable("db_begin_failed".to_owned()))?;

        sqlx::query(
            r#"
            INSERT INTO comms_channels (id, name, channel_type, owner_id, team_id, auto_join_team)
            VALUES ($1, $2, 'private'::comms_channel_type, $3, NULL, FALSE)
            ON CONFLICT (id) DO NOTHING
            "#,
        )
        .bind(channel_uuid)
        .bind(channel_name)
        .bind(&identity.rox_user_profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_support_channel_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO comms_channel_participants (channel_id, role, user_id)
            VALUES ($1, 'owner'::comms_participant_role, $2)
            ON CONFLICT (channel_id, user_id) DO NOTHING
            "#,
        )
        .bind(channel_uuid)
        .bind(&identity.rox_user_profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable(
                "upsert_support_channel_participant_failed".to_owned(),
            )
        })?;

        sqlx::query(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'channel', $2, 'user'::entity_access_source_type, 'owner'::"AccessLevel")
            ON CONFLICT (entity_id, entity_type, source_id, source_type)
            WHERE granted_from_project_id IS NULL
            DO NOTHING
            "#,
        )
        .bind(channel_uuid)
        .bind(&identity.rox_user_profile_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_support_channel_access_failed".to_owned())
        })?;

        tx.commit().await.map_err(|_| {
            ProvisioningBackendError::Retryable("support_channel_commit_failed".to_owned())
        })?;

        Ok(channel_uuid)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "runtime sqlx queries initialize team general channel"
    )]
    async fn ensure_team_general_channel(
        &self,
        team_id: Uuid,
        _operation_id: Uuid,
    ) -> Result<Uuid, ProvisioningBackendError> {
        if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT id
            FROM comms_channels
            WHERE team_id = $1
              AND channel_type = 'team'::comms_channel_type
              AND lower(name) = 'general'
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ProvisioningBackendError::Retryable("lookup_team_channel_failed".to_owned()))?
        {
            return Ok(existing_id);
        }

        let Some(owner_raw) = sqlx::query_scalar::<_, String>(
            r#"
            SELECT user_id
            FROM team_user
            WHERE team_id = $1
            ORDER BY (role::text = 'admin') DESC, created_at ASC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ProvisioningBackendError::Retryable("lookup_team_owner_failed".to_owned()))?
        else {
            return Err(ProvisioningBackendError::Blocked(
                "missing_team_owner".to_owned(),
            ));
        };

        let channel_uuid = deterministic_starter_channel_uuid(OwnerKind::Team, team_id, "default");
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ProvisioningBackendError::Retryable("db_begin_failed".to_owned()))?;

        sqlx::query(
            r#"
            INSERT INTO comms_channels (id, name, channel_type, owner_id, team_id, auto_join_team)
            VALUES ($1, 'general', 'team'::comms_channel_type, $2, $3, TRUE)
            ON CONFLICT (id) DO NOTHING
            "#,
        )
        .bind(channel_uuid)
        .bind(&owner_raw)
        .bind(team_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_team_channel_failed".to_owned())
        })?;

        sqlx::query(
            r#"
            INSERT INTO comms_channel_participants (channel_id, role, user_id)
            VALUES ($1, 'owner'::comms_participant_role, $2)
            ON CONFLICT (channel_id, user_id) DO NOTHING
            "#,
        )
        .bind(channel_uuid)
        .bind(&owner_raw)
        .execute(&mut *tx)
        .await
        .map_err(|_| {
            ProvisioningBackendError::Retryable("upsert_team_channel_participant_failed".to_owned())
        })?;

        tx.commit().await.map_err(|_| {
            ProvisioningBackendError::Retryable("team_channel_commit_failed".to_owned())
        })?;

        Ok(channel_uuid)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile queries comms_channels"
    )]
    async fn find_existing_channel(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        account_identity: Option<&ProvisioningAccountIdentity>,
        channel_name: Option<&str>,
    ) -> Result<Option<Uuid>, String> {
        match owner_kind {
            OwnerKind::Account => {
                let (Some(identity), Some(name)) = (account_identity, channel_name) else {
                    return Ok(None);
                };
                sqlx::query_scalar::<_, Uuid>(
                    r#"
                    SELECT id
                    FROM comms_channels
                    WHERE owner_id = $1
                      AND channel_type = 'private'::comms_channel_type
                      AND name = $2
                    ORDER BY created_at ASC
                    LIMIT 1
                    "#,
                )
                .bind(&identity.rox_user_profile_id)
                .bind(name)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| e.to_string())
            }
            OwnerKind::Team => sqlx::query_scalar::<_, Uuid>(
                r#"
                SELECT id
                FROM comms_channels
                WHERE team_id = $1
                  AND channel_type = 'team'::comms_channel_type
                  AND lower(name) = 'general'
                ORDER BY created_at ASC
                LIMIT 1
                "#,
            )
            .bind(owner_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string()),
        }
    }
}

/// Real idempotent provisioner for `(starter_channel, default)` on both accounts and teams.
pub struct StarterChannelProvisioner<B, I, R> {
    backend: B,
    identities: I,
    receipts: R,
}

impl<B, I, R> StarterChannelProvisioner<B, I, R> {
    pub fn new(backend: B, identities: I, receipts: R) -> Self {
        Self {
            backend,
            identities,
            receipts,
        }
    }
}

#[async_trait::async_trait]
impl<B, I, R> ResourceProvisioner for StarterChannelProvisioner<B, I, R>
where
    B: StarterChannelBackend + 'static,
    I: AccountIdentityLookup + 'static,
    R: ResourceReceiptRecorder + 'static,
{
    fn resource_kind(&self) -> ResourceKind {
        ResourceKind::StarterChannel
    }

    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        match op.owner_kind {
            OwnerKind::Account => {
                if let Ok(Some(existing_ext)) = self
                    .receipts
                    .find_ready_receipt(op.owner_id, ResourceKind::StarterChannel, &op.slot)
                    .await
                {
                    return ProvisionAttemptResult::Ready {
                        external_id: existing_ext,
                    };
                }

                let identity = match self.identities.resolve_account_identity(op.owner_id).await {
                    Ok(Ok(id)) => id,
                    Ok(Err(code)) => {
                        return ProvisionAttemptResult::Blocked {
                            error_code: code.to_owned(),
                        };
                    }
                    Err(_) => {
                        return ProvisionAttemptResult::Retryable {
                            error_code: "load_account_identity_failed".to_owned(),
                        };
                    }
                };

                let channel_name = build_welcome_channel_name(&identity);
                let channel_uuid = match self
                    .backend
                    .ensure_welcome_support_channel(&identity, &channel_name, op.operation_id)
                    .await
                {
                    Ok(id) => id,
                    Err(err) => return err.into_attempt_result(),
                };

                let external_id = format!("rox-channel:{channel_uuid}");
                if self
                    .receipts
                    .record_ready_receipt(
                        op.owner_id,
                        ResourceKind::StarterChannel,
                        &op.slot,
                        op.operation_id,
                        "channels",
                        "welcome support channel initialized",
                        &external_id,
                    )
                    .await
                    .is_err()
                {
                    return ProvisionAttemptResult::Retryable {
                        error_code: "record_starter_channel_receipt_failed".to_owned(),
                    };
                }

                ProvisionAttemptResult::Ready { external_id }
            }
            OwnerKind::Team => {
                match self
                    .backend
                    .ensure_team_general_channel(op.owner_id, op.operation_id)
                    .await
                {
                    Ok(channel_uuid) => ProvisionAttemptResult::Ready {
                        external_id: format!("rox-team-channel:{channel_uuid}"),
                    },
                    Err(err) => err.into_attempt_result(),
                }
            }
        }
    }

    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
        if op.owner_kind == OwnerKind::Account {
            match self
                .receipts
                .find_ready_receipt(op.owner_id, ResourceKind::StarterChannel, &op.slot)
                .await
            {
                Ok(Some(external_id)) => return ReconcileResult::Found { external_id },
                Ok(None) => {}
                Err(error_code) => return ReconcileResult::Unknown { error_code },
            }

            let identity = match self.identities.resolve_account_identity(op.owner_id).await {
                Ok(Ok(id)) => id,
                Ok(Err(_)) => return ReconcileResult::NotFound,
                Err(error_code) => return ReconcileResult::Unknown { error_code },
            };
            let channel_name = build_welcome_channel_name(&identity);
            match self
                .backend
                .find_existing_channel(
                    OwnerKind::Account,
                    op.owner_id,
                    Some(&identity),
                    Some(&channel_name),
                )
                .await
            {
                Ok(Some(channel_uuid)) => {
                    let external_id = format!("rox-channel:{channel_uuid}");
                    let _ = self
                        .receipts
                        .record_ready_receipt(
                            op.owner_id,
                            ResourceKind::StarterChannel,
                            &op.slot,
                            op.operation_id,
                            "channels",
                            "welcome support channel reconciled",
                            &external_id,
                        )
                        .await;
                    ReconcileResult::Found { external_id }
                }
                Ok(None) => ReconcileResult::NotFound,
                Err(error_code) => ReconcileResult::Unknown { error_code },
            }
        } else {
            match self
                .backend
                .find_existing_channel(OwnerKind::Team, op.owner_id, None, None)
                .await
            {
                Ok(Some(channel_uuid)) => ReconcileResult::Found {
                    external_id: format!("rox-team-channel:{channel_uuid}"),
                },
                Ok(None) => ReconcileResult::NotFound,
                Err(error_code) => ReconcileResult::Unknown { error_code },
            }
        }
    }
}

/// Real provisioner dependencies wired into the provisioning worker and immediate
/// post-activation ticks.
#[derive(Clone)]
pub struct ProvisioningDependencies {
    pub drive_folder: Arc<dyn ResourceProvisioner>,
    pub starter_content: Arc<dyn ResourceProvisioner>,
    pub starter_channel: Arc<dyn ResourceProvisioner>,
}

impl ProvisioningDependencies {
    /// Builds production dependencies wired to `DocumentStorageServiceClient`,
    /// `ChannelService`, `FavoritesService`, and `AuthorizedSupportChannelMessages`.
    pub fn from_services(
        pool: PgPool,
        document_storage_service_client: Arc<
            document_storage_service_client::DocumentStorageServiceClient,
        >,
        channel_service: Arc<crate::api::context::ChannelServiceType>,
        channel_messages: Arc<dyn messages_core::api::MessageCommands>,
        favorites_service: Arc<crate::api::context::FavoritesServiceType>,
        entity_access_service: Arc<crate::api::context::EntityAccessServiceType>,
    ) -> Self {
        let identities = PgAccountIdentityLookup::new(pool.clone());
        let receipts = PgResourceReceiptRecorder::new(pool.clone());
        Self {
            drive_folder: Arc::new(DriveFolderProvisioner::new(
                PgDriveFolderBackend::new(pool.clone()),
                identities.clone(),
                receipts.clone(),
            )),
            starter_content: Arc::new(StarterContentProvisioner::new(
                DssStarterContentBackend::new(pool.clone(), document_storage_service_client),
                identities.clone(),
                receipts.clone(),
            )),
            starter_channel: Arc::new(StarterChannelProvisioner::new(
                LiveStarterChannelBackend::new(
                    pool,
                    channel_service,
                    channel_messages,
                    favorites_service,
                    entity_access_service,
                ),
                identities,
                receipts,
            )),
        }
    }

    /// Builds PostgreSQL-backed real provisioners for DB-only worker invocations
    /// where no external HTTP `document_storage_service` runtime is attached.
    pub fn pg_only(pool: PgPool) -> Self {
        let identities = PgAccountIdentityLookup::new(pool.clone());
        let receipts = PgResourceReceiptRecorder::new(pool.clone());
        Self {
            drive_folder: Arc::new(DriveFolderProvisioner::new(
                PgDriveFolderBackend::new(pool.clone()),
                identities.clone(),
                receipts.clone(),
            )),
            starter_content: Arc::new(StarterContentProvisioner::new(
                PgStarterContentBackend::new(pool.clone()),
                identities.clone(),
                receipts.clone(),
            )),
            starter_channel: Arc::new(StarterChannelProvisioner::new(
                PgStarterChannelBackend::new(pool),
                identities,
                receipts,
            )),
        }
    }

    /// Builds custom provisioner bindings for unit tests.
    pub fn custom(
        drive_folder: Arc<dyn ResourceProvisioner>,
        starter_content: Arc<dyn ResourceProvisioner>,
        starter_channel: Arc<dyn ResourceProvisioner>,
    ) -> Self {
        Self {
            drive_folder,
            starter_content,
            starter_channel,
        }
    }
}

// ---------------------------------------------------------------------------
// Real OmniRoute Core inference key provisioner (RX owner admin U8)
// ---------------------------------------------------------------------------

/// Slot carrying the personal starter inference key.
pub const INFERENCE_KEY_DEFAULT_SLOT: &str = "default";

/// Error code reported while OmniRoute Core is not configured: attempts stay
/// retryable so wiring Core later heals them without operator intervention.
pub const CORE_UNCONFIGURED_ERROR: &str = "core_unconfigured";

/// Latest known access state for a personal account, backing issuance guards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountGate {
    /// Whether the account currently accepts provisioning.
    pub active: bool,
    /// Current `accounts.access_generation`, bumped on every closure.
    pub access_generation: i64,
}

/// Read-only access check over Rox accounts used before and after key issuance.
#[async_trait::async_trait]
pub trait InferenceKeyAccessGate: Send + Sync {
    /// Returns the latest gate for `account_id`, or `None` when the row is missing.
    async fn account_gate(
        &self,
        account_id: Uuid,
    ) -> Result<Option<AccountGate>, ProvisioningError>;
}

/// Live gate reading `accounts.status` / `access_generation` via `account_lifecycle`.
#[derive(Clone, Debug)]
pub struct PgInferenceKeyAccessGate {
    db: PgPool,
}

impl PgInferenceKeyAccessGate {
    /// Builds a gate over the given pool.
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl InferenceKeyAccessGate for PgInferenceKeyAccessGate {
    async fn account_gate(
        &self,
        account_id: Uuid,
    ) -> Result<Option<AccountGate>, ProvisioningError> {
        match account_lifecycle::account_access(&self.db, account_id).await {
            Ok(None) => Ok(None),
            Ok(Some(access)) => Ok(Some(AccountGate {
                active: access.status == "active",
                access_generation: access.access_generation,
            })),
            Err(err) => Err(ProvisioningError::Storage(err.to_string())),
        }
    }
}

/// Deterministic in-memory gate for unit tests.
#[derive(Debug, Default)]
pub struct StaticInferenceKeyAccessGate {
    inner: Mutex<Option<AccountGate>>,
}

impl StaticInferenceKeyAccessGate {
    /// Gate reporting an active account at `generation`.
    pub fn active(generation: i64) -> Self {
        Self {
            inner: Mutex::new(Some(AccountGate {
                active: true,
                access_generation: generation,
            })),
        }
    }

    /// Gate reporting a closed or inactive account at `generation`.
    pub fn closed(generation: i64) -> Self {
        Self {
            inner: Mutex::new(Some(AccountGate {
                active: false,
                access_generation: generation,
            })),
        }
    }

    /// Gate reporting a missing account row.
    pub fn missing() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// Replaces the reported gate (e.g. to simulate closure mid-issuance).
    pub fn set(&self, gate: Option<AccountGate>) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = gate;
    }
}

#[async_trait::async_trait]
impl InferenceKeyAccessGate for StaticInferenceKeyAccessGate {
    async fn account_gate(
        &self,
        _account_id: Uuid,
    ) -> Result<Option<AccountGate>, ProvisioningError> {
        Ok(*self.inner.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Real provisioner issuing the personal starter inference key through OmniRoute Core.
///
/// Replaces the former synthetic confirmation for [`ResourceKind::InferenceKey`]:
/// no code path marks the operation `ready` without a real Core confirmation.
/// Other resource kinds are untouched.
pub struct InferenceKeyProvisioner<B> {
    backend: Option<Arc<B>>,
    gate: Arc<dyn InferenceKeyAccessGate>,
    core_configured: bool,
}

impl<B> Clone for InferenceKeyProvisioner<B> {
    fn clone(&self) -> Self {
        Self {
            backend: self.backend.clone(),
            gate: self.gate.clone(),
            core_configured: self.core_configured,
        }
    }
}

impl<B: InferenceKeyBackend> InferenceKeyProvisioner<B> {
    /// Builds a provisioner over an explicit backend and access gate.
    pub fn new(backend: B, gate: Arc<dyn InferenceKeyAccessGate>) -> Self {
        Self {
            backend: Some(Arc::new(backend)),
            gate,
            core_configured: true,
        }
    }

    /// Builds a provisioner that reports retryable `core_unconfigured` until Core is wired.
    pub fn unconfigured(gate: Arc<dyn InferenceKeyAccessGate>) -> Self {
        Self {
            backend: None,
            gate,
            core_configured: false,
        }
    }

    /// Reads the latest access gate for an account (used by issuance and repair).
    pub async fn account_gate(
        &self,
        account_id: Uuid,
    ) -> Result<Option<AccountGate>, ProvisioningError> {
        self.gate.account_gate(account_id).await
    }

    /// Lists active default-slot key ids known to Core (read-only).
    pub async fn active_default_key_ids(
        &self,
        account_id: Uuid,
    ) -> Result<Vec<String>, ProvisioningError> {
        let Some(backend) = self.backend.as_ref() else {
            return Err(ProvisioningError::Upstream(
                CORE_UNCONFIGURED_ERROR.to_owned(),
            ));
        };
        match backend.list_keys(account_id).await {
            Ok(keys) => Ok(keys
                .iter()
                .filter(|key| {
                    core_key_is_active(key)
                        && key.slot.as_deref() == Some(INFERENCE_KEY_DEFAULT_SLOT)
                })
                .map(|key| key.id.clone())
                .collect()),
            Err(InferenceKeyError::NotFound(_)) => Ok(Vec::new()),
            Err(err) => Err(ProvisioningError::Upstream(err.to_string())),
        }
    }
}

impl InferenceKeyProvisioner<OmniRouteCoreClient> {
    /// Builds the worker provisioner from `ROX_OMNIROUTE_CORE_URL` / `ROX_OMNIROUTE_CORE_TOKEN`.
    ///
    /// Missing or unreadable configuration yields an unconfigured provisioner whose
    /// attempts report retryable `core_unconfigured` instead of a fake `ready`.
    pub fn from_env(db: PgPool) -> Self {
        let gate = Arc::new(PgInferenceKeyAccessGate::new(db));
        match OmniRouteCoreClient::from_env() {
            Ok(Some(client)) => Self::new(client, gate),
            Ok(None) => Self::unconfigured(gate),
            Err(err) => {
                tracing::warn!(
                    "omniroute core client unavailable, inference keys stay unconfigured: {err}"
                );
                Self::unconfigured(gate)
            }
        }
    }
}

#[async_trait::async_trait]
impl<B: InferenceKeyBackend> ResourceProvisioner for InferenceKeyProvisioner<B> {
    fn resource_kind(&self) -> ResourceKind {
        ResourceKind::InferenceKey
    }

    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        if op.owner_kind != OwnerKind::Account || op.slot != INFERENCE_KEY_DEFAULT_SLOT {
            return ProvisionAttemptResult::Blocked {
                error_code: "unexpected_inference_key_slot".to_owned(),
            };
        }
        let Some(backend) = self.backend.as_ref().filter(|_| self.core_configured) else {
            // Never confirm a fake key: an unconfigured Core stays retryable.
            return ProvisionAttemptResult::Retryable {
                error_code: CORE_UNCONFIGURED_ERROR.to_owned(),
            };
        };

        // Pre-issuance guard: never call Core for a closed, inactive or missing account.
        let gate = match self.gate.account_gate(op.owner_id).await {
            Ok(gate) => gate,
            Err(_) => {
                return ProvisionAttemptResult::Retryable {
                    error_code: "access_gate_unavailable".to_owned(),
                };
            }
        };
        let Some(gate) = gate else {
            return ProvisionAttemptResult::Blocked {
                error_code: "account_not_found".to_owned(),
            };
        };
        if !gate.active {
            return ProvisionAttemptResult::Blocked {
                error_code: "owner_not_active".to_owned(),
            };
        }
        let pinned_generation = gate.access_generation;

        if let Err(err) = backend.ensure_account(op.owner_id).await {
            return map_key_error(err);
        }

        let request = EnsureDefaultKeyRequest {
            operation_id: op.operation_id.to_string(),
            name: None,
            expires_at: None,
            limits: None,
        };
        let status = match backend.ensure_default_key(op.owner_id, &request).await {
            Ok(status) => status,
            Err(InferenceKeyError::UpstreamTimeout) => {
                return ProvisionAttemptResult::TimeoutAfterSend;
            }
            Err(err) => return map_key_error(err),
        };

        match status.state {
            RoxKeyOperationState::Ready => {
                let Some(key_id) = status.key_id else {
                    // Core confirmed readiness without a key id: reconcile by listing.
                    return ProvisionAttemptResult::TimeoutAfterSend;
                };
                // Post-issuance guard: a closure or generation change in flight
                // must revoke the late key instead of confirming it. Any gate
                // failure also fails closed: revoke rather than risk a leak.
                match self.gate.account_gate(op.owner_id).await {
                    Ok(Some(live))
                        if live.active && live.access_generation == pinned_generation =>
                    {
                        ProvisionAttemptResult::Ready {
                            external_id: key_id,
                        }
                    }
                    _ => {
                        let _ = backend.revoke_key(op.owner_id, &key_id).await;
                        ProvisionAttemptResult::Revoked {
                            external_id: Some(key_id),
                            error_code: "late_issuance_after_closure_revoked".to_owned(),
                        }
                    }
                }
            }
            // A revoked default key stays revoked: never mint a replacement behind
            // the same operation.
            RoxKeyOperationState::Revoked => ProvisionAttemptResult::Blocked {
                error_code: "core_default_key_revoked".to_owned(),
            },
            RoxKeyOperationState::Prepared
            | RoxKeyOperationState::Provisioning
            | RoxKeyOperationState::Revoking => ProvisionAttemptResult::Retryable {
                error_code: "core_operation_incomplete".to_owned(),
            },
            RoxKeyOperationState::OutcomeUnknown => ProvisionAttemptResult::TimeoutAfterSend,
        }
    }

    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
        let Some(backend) = self.backend.as_ref().filter(|_| self.core_configured) else {
            return ReconcileResult::Unknown {
                error_code: CORE_UNCONFIGURED_ERROR.to_owned(),
            };
        };
        match backend.list_keys(op.owner_id).await {
            Ok(keys) => match keys.iter().find(|key| {
                core_key_is_active(key) && key.slot.as_deref() == Some(op.slot.as_str())
            }) {
                Some(key) => ReconcileResult::Found {
                    external_id: key.id.clone(),
                },
                None => ReconcileResult::NotFound,
            },
            Err(InferenceKeyError::NotFound(_)) => ReconcileResult::NotFound,
            Err(err) => ReconcileResult::Unknown {
                error_code: err.code().to_owned(),
            },
        }
    }

    async fn revoke_issued_key(
        &self,
        op: &ProvisioningOperation,
        external_id: &str,
    ) -> Result<(), ProvisioningError> {
        let Some(backend) = self.backend.as_ref() else {
            return Ok(());
        };
        if op.owner_kind != OwnerKind::Account {
            return Ok(());
        }
        match backend.revoke_key(op.owner_id, external_id).await {
            Ok(_) => Ok(()),
            // The late key is already gone: the goal state holds.
            Err(InferenceKeyError::NotFound(_))
            | Err(InferenceKeyError::Conflict(_))
            | Err(InferenceKeyError::ClaimGone(_)) => Ok(()),
            Err(err) => Err(ProvisioningError::Upstream(err.to_string())),
        }
    }
}

/// Maps a Core failure to a worker outcome. Transient transport/rate failures stay
/// retryable; policy and credential failures block for an operator.
fn map_key_error(err: InferenceKeyError) -> ProvisionAttemptResult {
    let code = err.code().to_owned();
    match err {
        InferenceKeyError::UpstreamTimeout => ProvisionAttemptResult::TimeoutAfterSend,
        InferenceKeyError::Unconfigured => ProvisionAttemptResult::Retryable {
            error_code: CORE_UNCONFIGURED_ERROR.to_owned(),
        },
        InferenceKeyError::UpstreamUnavailable(_) | InferenceKeyError::RateLimited(_) => {
            ProvisionAttemptResult::Retryable { error_code: code }
        }
        InferenceKeyError::NotFound(_) => ProvisionAttemptResult::Retryable {
            error_code: "core_binding_not_found".to_owned(),
        },
        _ => ProvisionAttemptResult::Blocked { error_code: code },
    }
}

/// Whether a Core key view counts as usable for reconciliation.
fn core_key_is_active(key: &CoreKeyView) -> bool {
    match key.status {
        Some(status) => status == RoxKeyStatus::Active,
        None => key.revoked_at.is_none(),
    }
}

// ---------------------------------------------------------------------------
// Inference key reconciliation (preview) and missed-issuance repair (RX owner admin U8)
// ---------------------------------------------------------------------------

/// Read-only Core binding state for one account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreKeyBinding {
    /// Core knows no account binding (`GET /rox/accounts/:id` answers 404).
    Missing,
    /// Core binding exists with the given quota budget.
    Present { budget_micro_usd: u64 },
}

/// One of the five discrepancy classes between Rox operations, Core bindings and keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyDiscrepancyKind {
    /// Core has no account binding for an active Rox account.
    MissingBinding,
    /// A local `ready` row exists but Core holds no active key for the slot.
    FalseReady,
    /// More than one active Core key exists for the same slot.
    DuplicateKeys,
    /// An active Core key has no live local operation for its slot.
    OrphanKey,
    /// The Core quota budget differs from the expected budget.
    QuotaMismatch,
}

impl KeyDiscrepancyKind {
    /// Stable machine-readable name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingBinding => "missing_binding",
            Self::FalseReady => "false_ready",
            Self::DuplicateKeys => "duplicate_keys",
            Self::OrphanKey => "orphan_key",
            Self::QuotaMismatch => "quota_mismatch",
        }
    }
}

/// Single reconciliation finding. Old `ready` rows are never trusted on their own:
/// every finding is derived from a live Core query, never from `external_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyDiscrepancy {
    pub account_id: Uuid,
    pub kind: KeyDiscrepancyKind,
    pub detail: String,
    pub operation_id: Option<Uuid>,
    pub key_id: Option<String>,
}

/// Classifies discrepancies for one active account from live Core data (pure, no I/O).
pub fn classify_account_key_discrepancies(
    account_id: Uuid,
    ops: &[ProvisioningOperation],
    binding: CoreKeyBinding,
    keys: &[CoreKeyView],
    expected_budget_micro_usd: Option<u64>,
) -> Vec<KeyDiscrepancy> {
    let mut out = Vec::new();
    if binding == CoreKeyBinding::Missing {
        out.push(KeyDiscrepancy {
            account_id,
            kind: KeyDiscrepancyKind::MissingBinding,
            detail: "core account binding not found".to_owned(),
            operation_id: None,
            key_id: None,
        });
    }

    let live_ops: Vec<&ProvisioningOperation> = ops
        .iter()
        .filter(|op| {
            op.resource_kind == ResourceKind::InferenceKey
                && op.owner_kind == OwnerKind::Account
                && op.state != ProvisioningState::Revoked
        })
        .collect();

    for op in &live_ops {
        if op.state == ProvisioningState::Ready
            && !keys
                .iter()
                .any(|key| core_key_is_active(key) && key.slot.as_deref() == Some(op.slot.as_str()))
        {
            out.push(KeyDiscrepancy {
                account_id,
                kind: KeyDiscrepancyKind::FalseReady,
                detail: format!(
                    "local ready row without an active core key for slot '{}'",
                    op.slot
                ),
                operation_id: Some(op.operation_id),
                key_id: None,
            });
        }
    }

    // Group active keys by slot for duplicate/orphan detection.
    let mut slots: Vec<(String, Vec<&CoreKeyView>)> = Vec::new();
    for key in keys.iter().filter(|key| core_key_is_active(key)) {
        let slot = key.slot.clone().unwrap_or_default();
        match slots.iter_mut().find(|(name, _)| *name == slot) {
            Some((_, group)) => group.push(key),
            None => slots.push((slot, vec![key])),
        }
    }
    for (slot, group) in &slots {
        if group.len() > 1 {
            let ids: Vec<&str> = group.iter().map(|key| key.id.as_str()).collect();
            out.push(KeyDiscrepancy {
                account_id,
                kind: KeyDiscrepancyKind::DuplicateKeys,
                detail: format!(
                    "{} active core keys for slot '{slot}': {}",
                    ids.len(),
                    ids.join(", ")
                ),
                operation_id: None,
                key_id: None,
            });
        }
        if !live_ops.iter().any(|op| op.slot == *slot) {
            for key in group {
                out.push(KeyDiscrepancy {
                    account_id,
                    kind: KeyDiscrepancyKind::OrphanKey,
                    detail: format!(
                        "active core key without a live local operation for slot '{slot}'"
                    ),
                    operation_id: None,
                    key_id: Some(key.id.clone()),
                });
            }
        }
    }

    if let (CoreKeyBinding::Present { budget_micro_usd }, Some(expected)) =
        (binding, expected_budget_micro_usd)
        && budget_micro_usd != expected
    {
        out.push(KeyDiscrepancy {
            account_id,
            kind: KeyDiscrepancyKind::QuotaMismatch,
            detail: format!("core budget {budget_micro_usd} != expected {expected}"),
            operation_id: None,
            key_id: None,
        });
    }

    out
}

/// Per-account reconciliation result. `scan_error` is set when Core could not be
/// queried; `discrepancies` is empty then. Preview only: never writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountKeyReconciliation {
    pub account_id: Uuid,
    pub discrepancies: Vec<KeyDiscrepancy>,
    pub scan_error: Option<String>,
}

/// Sweeps all active accounts, comparing Rox operations against live Core bindings
/// and keys. Read-only: only `SELECT` locally and `GET` against Core.
pub async fn reconcile_inference_key_provisioning<S, B>(
    db: &PgPool,
    store: &S,
    backend: &B,
    expected_budgets: &HashMap<Uuid, u64>,
) -> Result<Vec<AccountKeyReconciliation>, ProvisioningError>
where
    S: ProvisioningStore,
    B: InferenceKeyBackend,
{
    let account_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM accounts WHERE status = 'active' ORDER BY id")
            .fetch_all(db)
            .await
            .map_err(|err| ProvisioningError::Storage(err.to_string()))?;

    let mut report = Vec::with_capacity(account_ids.len());
    for account_id in account_ids {
        let ops = store
            .list_operations_for_owner(OwnerKind::Account, account_id)
            .await?;
        let key_ops: Vec<ProvisioningOperation> = ops
            .into_iter()
            .filter(|op| op.resource_kind == ResourceKind::InferenceKey)
            .collect();

        let binding = match backend.get_account(account_id).await {
            Ok(response) => CoreKeyBinding::Present {
                budget_micro_usd: response.policy.budget_micro_usd,
            },
            Err(InferenceKeyError::NotFound(_)) => CoreKeyBinding::Missing,
            Err(err) => {
                report.push(AccountKeyReconciliation {
                    account_id,
                    discrepancies: Vec::new(),
                    scan_error: Some(err.to_string()),
                });
                continue;
            }
        };
        let keys = match backend.list_keys(account_id).await {
            Ok(keys) => keys,
            Err(InferenceKeyError::NotFound(_)) => Vec::new(),
            Err(err) => {
                report.push(AccountKeyReconciliation {
                    account_id,
                    discrepancies: Vec::new(),
                    scan_error: Some(err.to_string()),
                });
                continue;
            }
        };
        report.push(AccountKeyReconciliation {
            account_id,
            discrepancies: classify_account_key_discrepancies(
                account_id,
                &key_ops,
                binding,
                &keys,
                expected_budgets.get(&account_id).copied(),
            ),
            scan_error: None,
        });
    }
    Ok(report)
}

/// Why issuance repair refused an account. Refusals never touch Core or storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssuanceRepairRefusal {
    /// Repair was invoked without explicit confirmation.
    ConfirmationRequired,
    /// The account is not active.
    AccountNotActive,
    /// The slot operation was revoked: repair must not resurrect it.
    OperationRevoked,
    /// The link between the local operation and Core keys is ambiguous.
    AmbiguousLink,
}

/// Repair plan for one account, decided before any write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssuanceRepairPlan {
    /// A live `ready` operation already matches an active Core key.
    AlreadyIssued,
    /// A (re-)issuance attempt is safe under the operation's idempotency key.
    Issue { operation_id: Uuid },
    /// Refused without touching Core or storage.
    Refused { reason: IssuanceRepairRefusal },
}

/// Decides repair for one account (pure, no I/O). `op` is the default-slot
/// operation; `active_default_key_ids` are live Core key ids for that slot.
pub fn plan_issuance_repair(
    op: &ProvisioningOperation,
    active_default_key_ids: &[String],
    confirmed: bool,
) -> IssuanceRepairPlan {
    if !confirmed {
        return IssuanceRepairPlan::Refused {
            reason: IssuanceRepairRefusal::ConfirmationRequired,
        };
    }
    if op.state == ProvisioningState::Revoked {
        return IssuanceRepairPlan::Refused {
            reason: IssuanceRepairRefusal::OperationRevoked,
        };
    }
    if active_default_key_ids.len() > 1 {
        return IssuanceRepairPlan::Refused {
            reason: IssuanceRepairRefusal::AmbiguousLink,
        };
    }
    if active_default_key_ids.len() == 1 {
        if op.state == ProvisioningState::Ready {
            return IssuanceRepairPlan::AlreadyIssued;
        }
        // A live key without an attributing `ready` row: do not guess.
        return IssuanceRepairPlan::Refused {
            reason: IssuanceRepairRefusal::AmbiguousLink,
        };
    }
    IssuanceRepairPlan::Issue {
        operation_id: op.operation_id,
    }
}

/// Outcome of issuance repair for one account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepairedIssuance {
    /// A live `ready` operation already matched an active Core key: no writes.
    AlreadyIssued,
    /// The missing key was issued and persisted as `ready`.
    Issued { external_id: String },
    /// Issuance raced closure or a generation change: the late key was revoked
    /// and the row finalized as `revoked`, never `ready`.
    RevokedLate,
    /// The attempt persisted as retryable/blocked/unknown; see `error_code`.
    AttemptFailed { error_code: String },
    /// Refused without touching Core or storage.
    Refused { reason: IssuanceRepairRefusal },
}

/// Outcome of issuance repair for one account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuanceRepairOutcome {
    pub account_id: Uuid,
    pub decision: RepairedIssuance,
}

impl<B: InferenceKeyBackend> InferenceKeyProvisioner<B> {
    /// Repairs missed issuance for one account through the shared engine flow
    /// (generation pin, late-issuance revocation, guarded persistence).
    /// Assumes confirmation was already checked by the caller.
    async fn repair_one<S: ProvisioningStore>(
        &self,
        engine: &ProvisioningEngine<S>,
        account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<IssuanceRepairOutcome, ProvisioningError> {
        let outcome = |decision| IssuanceRepairOutcome {
            account_id,
            decision,
        };
        match self.account_gate(account_id).await? {
            Some(gate) if gate.active => {}
            _ => {
                return Ok(outcome(RepairedIssuance::Refused {
                    reason: IssuanceRepairRefusal::AccountNotActive,
                }));
            }
        }
        let store = engine.store();
        let op = match store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::InferenceKey,
                INFERENCE_KEY_DEFAULT_SLOT,
            )
            .await?
        {
            Some(op) => op,
            None => {
                store
                    .enqueue_operation(
                        OwnerKind::Account,
                        account_id,
                        ResourceKind::InferenceKey,
                        INFERENCE_KEY_DEFAULT_SLOT,
                        now,
                    )
                    .await?
            }
        };
        let active_ids = self.active_default_key_ids(account_id).await?;
        match plan_issuance_repair(&op, &active_ids, true) {
            IssuanceRepairPlan::AlreadyIssued => Ok(outcome(RepairedIssuance::AlreadyIssued)),
            IssuanceRepairPlan::Refused { reason } => {
                Ok(outcome(RepairedIssuance::Refused { reason }))
            }
            IssuanceRepairPlan::Issue { .. } => {
                let fresh = store.get_operation_by_id(op.id).await?.unwrap_or(op);
                match engine.execute_claimed_operation(fresh, now).await? {
                    WorkerStepOutcome::Ready { external_id, .. } => {
                        Ok(outcome(RepairedIssuance::Issued { external_id }))
                    }
                    WorkerStepOutcome::SkippedRevoked { .. } => {
                        Ok(outcome(RepairedIssuance::RevokedLate))
                    }
                    WorkerStepOutcome::Retryable { error_code, .. }
                    | WorkerStepOutcome::Unknown { error_code, .. }
                    | WorkerStepOutcome::Blocked { error_code, .. } => {
                        Ok(outcome(RepairedIssuance::AttemptFailed { error_code }))
                    }
                    WorkerStepOutcome::BlockedOwnerClosed { .. } => {
                        Ok(outcome(RepairedIssuance::Refused {
                            reason: IssuanceRepairRefusal::AccountNotActive,
                        }))
                    }
                }
            }
        }
    }
}

/// Repairs missed inference key issuance for selected active accounts.
///
/// Requires explicit `confirmed = true`, otherwise returns
/// [`ProvisioningError::ConfirmationRequired`] before touching Core or storage.
/// Skips revoked operations and ambiguous operation/key links; old `ready` rows
/// are re-verified against live Core keys, never trusted.
pub async fn repair_missed_key_issuance<S, B>(
    store: S,
    provisioner: InferenceKeyProvisioner<B>,
    account_ids: &[Uuid],
    confirmed: bool,
    now: DateTime<Utc>,
) -> Result<Vec<IssuanceRepairOutcome>, ProvisioningError>
where
    S: ProvisioningStore + Clone,
    B: InferenceKeyBackend + 'static,
{
    if !confirmed {
        return Err(ProvisioningError::ConfirmationRequired);
    }
    let mut engine = ProvisioningEngine::new(store);
    engine.register_provisioner(Arc::new(provisioner.clone()));
    let mut outcomes = Vec::with_capacity(account_ids.len());
    for account_id in account_ids {
        outcomes.push(provisioner.repair_one(&engine, *account_id, now).await?);
    }
    Ok(outcomes)
}

const ROX_SYSTEM_EMAIL_LABELS: [&str; 8] = [
    "INBOX",
    "SENT",
    "DRAFT",
    "TRASH",
    "SPAM",
    "UNREAD",
    "STARRED",
    "IMPORTANT",
];

struct AccountRoxIdentity {
    handle: rox_user_id::handle::MailboxHandle,
    address: String,
    rox_id: String,
    fusionauth_user_id: String,
}

enum RoxLinkResolution {
    Ready(Uuid),
    Blocked(&'static str),
}

#[allow(
    clippy::disallowed_methods,
    reason = "provisioning worker uses runtime sqlx queries across additive provisioning tables"
)]
async fn load_account_rox_identity_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Result<AccountRoxIdentity, &'static str>, sqlx::Error> {
    let handle_raw: Option<String> = sqlx::query_scalar(
        r#"
        SELECT normalized
        FROM handles
        WHERE owner_kind = 'account'
          AND account_id = $1
          AND state = 'active'
        LIMIT 1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(handle_raw) = handle_raw else {
        return Ok(Err("missing_active_handle"));
    };
    let Ok(handle) = rox_user_id::handle::MailboxHandle::parse(&handle_raw) else {
        return Ok(Err("invalid_active_handle"));
    };
    let link_row = sqlx::query(
        r#"
        SELECT rox_user_id, user_profile_id
        FROM account_user_links
        WHERE account_id = $1
        ORDER BY is_primary DESC, created_at ASC
        LIMIT 1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(link_row) = link_row else {
        return Ok(Err("missing_account_user_link"));
    };
    let rox_user_id: Option<Uuid> = link_row.try_get("rox_user_id")?;
    let user_profile_id: String = link_row.try_get("user_profile_id")?;
    let fusionauth_user_id = rox_user_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| user_profile_id.clone());
    let address = handle.email_address();
    Ok(Ok(AccountRoxIdentity {
        handle,
        address,
        rox_id: user_profile_id,
        fusionauth_user_id,
    }))
}

#[allow(
    clippy::disallowed_methods,
    reason = "provisioning worker uses runtime sqlx queries across additive provisioning tables"
)]
async fn ensure_rox_email_link_in_tx(
    conn: &mut PgConnection,
    identity: &AccountRoxIdentity,
) -> Result<RoxLinkResolution, sqlx::Error> {
    sqlx::query("SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("rox-mailbox:{}", identity.address))
        .fetch_one(&mut *conn)
        .await?;

    let existing = sqlx::query(
        r#"
        SELECT id, rox_id, fusionauth_user_id
        FROM email_links
        WHERE lower(email_address) = lower($1)
          AND provider = 'ROX'
          AND deleting_at IS NULL
        ORDER BY created_at ASC
        LIMIT 1
        "#,
    )
    .bind(&identity.address)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(row) = existing {
        let link_id: Uuid = row.try_get("id")?;
        let rox_id: String = row.try_get("rox_id")?;
        let fusionauth_user_id: String = row.try_get("fusionauth_user_id")?;
        if rox_id != identity.rox_id || fusionauth_user_id != identity.fusionauth_user_id {
            return Ok(RoxLinkResolution::Blocked("rox_mailbox_link_conflict"));
        }
        return Ok(RoxLinkResolution::Ready(link_id));
    }

    let has_external_primary: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM email_links
            WHERE rox_id = $1
              AND is_primary
              AND deleting_at IS NULL
        )
        "#,
    )
    .bind(&identity.rox_id)
    .fetch_one(&mut *conn)
    .await?;

    let new_link_id = rox_uuid::generate_uuid_v7();
    sqlx::query(
        r#"
        INSERT INTO email_links (
            id, rox_id, fusionauth_user_id, email_address, provider, is_sync_active, is_primary
        )
        VALUES ($1, $2, $3, $4, 'ROX', false, $5)
        ON CONFLICT (fusionauth_user_id, email_address, provider) DO NOTHING
        "#,
    )
    .bind(new_link_id)
    .bind(&identity.rox_id)
    .bind(&identity.fusionauth_user_id)
    .bind(&identity.address)
    .bind(!has_external_primary)
    .execute(&mut *conn)
    .await?;

    let link_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id
        FROM email_links
        WHERE rox_id = $1
          AND provider = 'ROX'
          AND deleting_at IS NULL
        ORDER BY (LOWER(email_address) = LOWER($2)) DESC, created_at DESC
        LIMIT 1
        "#,
    )
    .bind(&identity.rox_id)
    .bind(&identity.address)
    .fetch_optional(&mut *conn)
    .await?;

    Ok(match link_id {
        Some(id) => RoxLinkResolution::Ready(id),
        None => RoxLinkResolution::Blocked("rox_mailbox_link_conflict"),
    })
}

/// PostgreSQL-backed idempotent provisioner for `@rox.one` personal mailboxes.
struct PgMailboxProvisioner {
    pool: PgPool,
}

#[async_trait::async_trait]
impl ResourceProvisioner for PgMailboxProvisioner {
    fn resource_kind(&self) -> ResourceKind {
        ResourceKind::Mailbox
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "provisioning worker uses runtime sqlx queries across mailbox tables"
    )]
    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        if op.owner_kind != OwnerKind::Account {
            return ProvisionAttemptResult::Blocked {
                error_code: "unsupported_owner_kind".to_owned(),
            };
        }
        let Ok(mut tx) = self.pool.begin().await else {
            return ProvisionAttemptResult::Retryable {
                error_code: "db_begin_failed".to_owned(),
            };
        };
        let identity = match load_account_rox_identity_in_tx(&mut tx, op.owner_id).await {
            Ok(Ok(identity)) => identity,
            Ok(Err(code)) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Blocked {
                    error_code: code.to_owned(),
                };
            }
            Err(_) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Retryable {
                    error_code: "load_account_identity_failed".to_owned(),
                };
            }
        };

        let link_id = match ensure_rox_email_link_in_tx(&mut tx, &identity).await {
            Ok(RoxLinkResolution::Ready(id)) => id,
            Ok(RoxLinkResolution::Blocked(code)) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Blocked {
                    error_code: code.to_owned(),
                };
            }
            Err(_) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Retryable {
                    error_code: "ensure_rox_link_failed".to_owned(),
                };
            }
        };

        let existing_handle_owner: Option<Uuid> =
            match sqlx::query_scalar("SELECT account_id FROM rox_mailboxes WHERE handle = $1")
                .bind(identity.handle.as_str())
                .fetch_optional(&mut *tx)
                .await
            {
                Ok(owner) => owner,
                Err(_) => {
                    let _ = tx.rollback().await;
                    return ProvisionAttemptResult::Retryable {
                        error_code: "rox_mailbox_lookup_failed".to_owned(),
                    };
                }
            };
        if existing_handle_owner.is_some_and(|owner| owner != op.owner_id) {
            let _ = tx.rollback().await;
            return ProvisionAttemptResult::Blocked {
                error_code: "rox_mailbox_handle_conflict".to_owned(),
            };
        }

        if sqlx::query(
            r#"
            INSERT INTO rox_mailboxes (
                account_id, handle, state, inbound_ready, outbound_ready, updated_at
            )
            VALUES ($1, $2, 'outbound_ready', true, true, NOW())
            ON CONFLICT (account_id) DO UPDATE
            SET handle = EXCLUDED.handle,
                state = CASE
                    WHEN rox_mailboxes.state = 'blocked' THEN 'blocked'
                    ELSE 'outbound_ready'
                END,
                inbound_ready = CASE
                    WHEN rox_mailboxes.state = 'blocked' THEN false
                    ELSE true
                END,
                outbound_ready = CASE
                    WHEN rox_mailboxes.state = 'blocked' THEN false
                    ELSE true
                END,
                updated_at = NOW()
            "#,
        )
        .bind(op.owner_id)
        .bind(identity.handle.as_str())
        .execute(&mut *tx)
        .await
        .is_err()
        {
            let _ = tx.rollback().await;
            return ProvisionAttemptResult::Retryable {
                error_code: "upsert_rox_mailbox_failed".to_owned(),
            };
        }

        if sqlx::query(
            "INSERT INTO email_settings (link_id) VALUES ($1) ON CONFLICT (link_id) DO NOTHING",
        )
        .bind(link_id)
        .execute(&mut *tx)
        .await
        .is_err()
        {
            let _ = tx.rollback().await;
            return ProvisionAttemptResult::Retryable {
                error_code: "upsert_email_settings_failed".to_owned(),
            };
        }

        let label_ids: Vec<Uuid> = (0..ROX_SYSTEM_EMAIL_LABELS.len())
            .map(|_| rox_uuid::generate_uuid_v7())
            .collect();
        let label_names: Vec<String> = ROX_SYSTEM_EMAIL_LABELS
            .iter()
            .map(|label| (*label).to_owned())
            .collect();
        if sqlx::query(
            r#"
            INSERT INTO email_labels (id, link_id, provider_label_id, name, type)
            SELECT id, $2, label, label, 'System'::email_label_type_enum
            FROM UNNEST($1::uuid[], $3::text[]) AS t(id, label)
            ON CONFLICT (link_id, provider_label_id) DO NOTHING
            "#,
        )
        .bind(&label_ids)
        .bind(link_id)
        .bind(&label_names)
        .execute(&mut *tx)
        .await
        .is_err()
        {
            let _ = tx.rollback().await;
            return ProvisionAttemptResult::Retryable {
                error_code: "upsert_email_labels_failed".to_owned(),
            };
        }

        if tx.commit().await.is_err() {
            return ProvisionAttemptResult::Retryable {
                error_code: "mailbox_tx_commit_failed".to_owned(),
            };
        }

        ProvisionAttemptResult::Ready {
            external_id: format!("rox-mailbox:{link_id}"),
        }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile reads rox_mailboxes and email_links"
    )]
    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
        let row = sqlx::query(
            r#"
            SELECT l.id
            FROM rox_mailboxes m
            JOIN account_user_links aul ON aul.account_id = m.account_id
            JOIN email_links l
              ON l.rox_id = aul.user_profile_id
             AND l.provider = 'ROX'
             AND l.deleting_at IS NULL
            WHERE m.account_id = $1
              AND m.outbound_ready = true
            LIMIT 1
            "#,
        )
        .bind(op.owner_id)
        .fetch_optional(&self.pool)
        .await;
        match row {
            Ok(Some(row)) => match row.try_get::<Uuid, _>("id") {
                Ok(link_id) => ReconcileResult::Found {
                    external_id: format!("rox-mailbox:{link_id}"),
                },
                Err(err) => ReconcileResult::Unknown {
                    error_code: err.to_string(),
                },
            },
            Ok(None) => ReconcileResult::NotFound,
            Err(err) => ReconcileResult::Unknown {
                error_code: err.to_string(),
            },
        }
    }
}

/// PostgreSQL-backed idempotent provisioner for the built-in personal Rox calendar.
struct PgCalendarProvisioner {
    pool: PgPool,
}

#[async_trait::async_trait]
impl ResourceProvisioner for PgCalendarProvisioner {
    fn resource_kind(&self) -> ResourceKind {
        ResourceKind::Calendar
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "provisioning worker uses runtime sqlx queries across calendar tables"
    )]
    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        if op.owner_kind != OwnerKind::Account {
            return ProvisionAttemptResult::Blocked {
                error_code: "unsupported_owner_kind".to_owned(),
            };
        }
        let Ok(mut tx) = self.pool.begin().await else {
            return ProvisionAttemptResult::Retryable {
                error_code: "db_begin_failed".to_owned(),
            };
        };
        let identity = match load_account_rox_identity_in_tx(&mut tx, op.owner_id).await {
            Ok(Ok(identity)) => identity,
            Ok(Err(code)) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Blocked {
                    error_code: code.to_owned(),
                };
            }
            Err(_) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Retryable {
                    error_code: "load_account_identity_failed".to_owned(),
                };
            }
        };

        if sqlx::query("SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("rox-calendar:{}", identity.rox_id))
            .fetch_one(&mut *tx)
            .await
            .is_err()
        {
            let _ = tx.rollback().await;
            return ProvisionAttemptResult::Retryable {
                error_code: "calendar_lock_failed".to_owned(),
            };
        }

        let link_id = match ensure_rox_email_link_in_tx(&mut tx, &identity).await {
            Ok(RoxLinkResolution::Ready(id)) => id,
            Ok(RoxLinkResolution::Blocked(code)) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Blocked {
                    error_code: code.to_owned(),
                };
            }
            Err(_) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Retryable {
                    error_code: "ensure_rox_link_failed".to_owned(),
                };
            }
        };

        let new_account_id = rox_uuid::generate_uuid_v7();
        let provider_account_id = format!("rox:{}", identity.rox_id);
        if sqlx::query(
            r#"
            INSERT INTO calendar_accounts (
                id, owner_id, email_link_id, provider, provider_account_id, sync_status, last_synced_at
            )
            VALUES ($1, $2, $3, 'rox', $4, 'ready', NOW())
            ON CONFLICT (email_link_id) DO NOTHING
            "#,
        )
        .bind(new_account_id)
        .bind(&identity.rox_id)
        .bind(link_id)
        .bind(&provider_account_id)
        .execute(&mut *tx)
        .await
        .is_err()
        {
            let _ = tx.rollback().await;
            return ProvisionAttemptResult::Retryable {
                error_code: "upsert_calendar_account_failed".to_owned(),
            };
        }

        let calendar_account_id: Uuid = match sqlx::query_scalar(
            "SELECT id FROM calendar_accounts WHERE email_link_id = $1 LIMIT 1",
        )
        .bind(link_id)
        .fetch_one(&mut *tx)
        .await
        {
            Ok(id) => id,
            Err(_) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Retryable {
                    error_code: "fetch_calendar_account_failed".to_owned(),
                };
            }
        };

        let now = Utc::now();
        let range = calendar_events_core::models::OccurrenceRange::maintenance_horizon(now);
        let new_calendar_id = rox_uuid::generate_uuid_v7();
        let inserted_calendar_id: Option<Uuid> = match sqlx::query_scalar(
            r#"
            INSERT INTO calendars (
                id, account_id, provider_calendar_id, name, time_zone, access_role,
                is_primary, is_selected, is_deleted, synced_at,
                materialized_starts_at, materialized_ends_at,
                materialized_start_date, materialized_end_date
            )
            VALUES (
                $1, $2, 'primary', 'Personal', 'UTC', 'owner',
                true, true, false, $3,
                $4, $5, $6, $7
            )
            ON CONFLICT (account_id, provider_calendar_id) DO NOTHING
            RETURNING id
            "#,
        )
        .bind(new_calendar_id)
        .bind(calendar_account_id)
        .bind(now)
        .bind(range.starts_at)
        .bind(range.ends_at)
        .bind(range.start_date)
        .bind(range.end_date)
        .fetch_optional(&mut *tx)
        .await
        {
            Ok(id) => id,
            Err(_) => {
                let _ = tx.rollback().await;
                return ProvisionAttemptResult::Retryable {
                    error_code: "upsert_personal_calendar_failed".to_owned(),
                };
            }
        };

        let calendar_id = match inserted_calendar_id {
            Some(id) => {
                let seq: i64 = match sqlx::query_scalar(
                    r#"
                    INSERT INTO calendar_change_counters (link_id, seq)
                    VALUES ($1, 1)
                    ON CONFLICT (link_id) DO UPDATE
                    SET seq = calendar_change_counters.seq + 1,
                        updated_at = NOW()
                    RETURNING seq
                    "#,
                )
                .bind(link_id)
                .fetch_one(&mut *tx)
                .await
                {
                    Ok(seq) => seq,
                    Err(_) => {
                        let _ = tx.rollback().await;
                        return ProvisionAttemptResult::Retryable {
                            error_code: "append_calendar_counter_failed".to_owned(),
                        };
                    }
                };
                if sqlx::query(
                    r#"
                    INSERT INTO calendar_change_log (link_id, seq, kind, event_id, calendar_id)
                    VALUES ($1, $2, 3, NULL, $3)
                    "#,
                )
                .bind(link_id)
                .bind(seq)
                .bind(id)
                .execute(&mut *tx)
                .await
                .is_err()
                {
                    let _ = tx.rollback().await;
                    return ProvisionAttemptResult::Retryable {
                        error_code: "append_calendar_change_log_failed".to_owned(),
                    };
                }
                id
            }
            None => match sqlx::query_scalar(
                r#"
                SELECT id
                FROM calendars
                WHERE account_id = $1
                  AND provider_calendar_id = 'primary'
                LIMIT 1
                "#,
            )
            .bind(calendar_account_id)
            .fetch_one(&mut *tx)
            .await
            {
                Ok(id) => id,
                Err(_) => {
                    let _ = tx.rollback().await;
                    return ProvisionAttemptResult::Retryable {
                        error_code: "fetch_personal_calendar_failed".to_owned(),
                    };
                }
            },
        };

        if tx.commit().await.is_err() {
            return ProvisionAttemptResult::Retryable {
                error_code: "calendar_tx_commit_failed".to_owned(),
            };
        }

        ProvisionAttemptResult::Ready {
            external_id: format!("rox-calendar:{calendar_id}"),
        }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "reconcile reads calendar_accounts and calendars"
    )]
    async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
        let row: Result<Option<Uuid>, sqlx::Error> = sqlx::query_scalar(
            r#"
            SELECT c.id
            FROM account_user_links aul
            JOIN email_links l
              ON l.rox_id = aul.user_profile_id
             AND l.provider = 'ROX'
             AND l.deleting_at IS NULL
            JOIN calendar_accounts ca
              ON ca.email_link_id = l.id
             AND ca.provider = 'rox'
             AND ca.sync_status <> 'disabled'
            JOIN calendars c
              ON c.account_id = ca.id
             AND c.provider_calendar_id = 'primary'
             AND NOT c.is_deleted
            WHERE aul.account_id = $1
            LIMIT 1
            "#,
        )
        .bind(op.owner_id)
        .fetch_optional(&self.pool)
        .await;
        match row {
            Ok(Some(calendar_id)) => ReconcileResult::Found {
                external_id: format!("rox-calendar:{calendar_id}"),
            },
            Ok(None) => ReconcileResult::NotFound,
            Err(err) => ReconcileResult::Unknown {
                error_code: err.to_string(),
            },
        }
    }
}

/// Drains a bounded batch of unpublished `domain_outbox` events and seeds their
/// corresponding idempotent `provisioning_operations` rows inside one transaction.
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for additive domain_outbox table"
)]
async fn drain_domain_outbox_batch(
    pool: &PgPool,
    now: DateTime<Utc>,
    owner_filter: Option<Uuid>,
) -> Result<usize, ProvisioningError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

    let rows = sqlx::query(
        r#"
        SELECT id, event_type, aggregate_id
        FROM domain_outbox
        WHERE published_at IS NULL
          AND event_type IN ('account.activated', 'team.created')
          AND ($2::UUID IS NULL OR aggregate_id = $2)
        ORDER BY created_at ASC
        LIMIT $1
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .bind(OUTBOX_POLL_BATCH_LIMIT)
    .bind(owner_filter)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

    let mut processed = 0usize;
    for row in rows {
        let id: Uuid = row
            .try_get("id")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
        let event_type: String = row
            .try_get("event_type")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;
        let aggregate_id: Uuid = row
            .try_get("aggregate_id")
            .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        match event_type.as_str() {
            "account.activated" => {
                for &(resource_kind, slot) in ACCOUNT_PROVISIONING_SLOTS {
                    enqueue_operation_in_tx(
                        &mut tx,
                        OwnerKind::Account,
                        aggregate_id,
                        resource_kind,
                        slot,
                    )
                    .await?;
                }
            }
            "team.created" => {
                for &(resource_kind, slot) in TEAM_PROVISIONING_SLOTS {
                    enqueue_operation_in_tx(
                        &mut tx,
                        OwnerKind::Team,
                        aggregate_id,
                        resource_kind,
                        slot,
                    )
                    .await?;
                }
            }
            _ => continue,
        }

        sqlx::query(
            r#"
            UPDATE domain_outbox
            SET published_at = $2
            WHERE id = $1
              AND published_at IS NULL
            "#,
        )
        .bind(id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

        processed += 1;
    }

    tx.commit()
        .await
        .map_err(|e| ProvisioningError::Storage(e.to_string()))?;

    Ok(processed)
}

/// Executes a single idempotent polling tick over `domain_outbox` and
/// `provisioning_operations`, honoring `ROX_FLAG_RESOURCE_PROVISIONING`,
/// `ROX_FLAG_DIAGNOSTIC_DRY_RUN`, and per-subsystem rollout flags.
pub async fn run_provisioning_worker_tick(
    pool: &PgPool,
    flags: RoxAccountFlags,
    now: DateTime<Utc>,
) -> Result<ProvisioningWorkerTickReport, ProvisioningError> {
    let deps = ProvisioningDependencies::pg_only(pool.clone());
    run_provisioning_worker_tick_scoped_with_deps(pool, flags, now, None, &deps).await
}

/// Executes a single idempotent polling tick using explicit [`ProvisioningDependencies`].
pub async fn run_provisioning_worker_tick_with_deps(
    pool: &PgPool,
    flags: RoxAccountFlags,
    now: DateTime<Utc>,
    deps: &ProvisioningDependencies,
) -> Result<ProvisioningWorkerTickReport, ProvisioningError> {
    run_provisioning_worker_tick_scoped_with_deps(pool, flags, now, None, deps).await
}

/// Executes an immediate scoped provisioning tick for a single account or team owner.
pub async fn run_provisioning_worker_tick_for_owner_with_deps(
    pool: &PgPool,
    flags: RoxAccountFlags,
    now: DateTime<Utc>,
    owner_id: Uuid,
    deps: &ProvisioningDependencies,
) -> Result<ProvisioningWorkerTickReport, ProvisioningError> {
    run_provisioning_worker_tick_scoped_with_deps(pool, flags, now, Some(owner_id), deps).await
}

#[cfg(test)]
async fn run_provisioning_worker_tick_scoped(
    pool: &PgPool,
    flags: RoxAccountFlags,
    now: DateTime<Utc>,
    owner_filter: Option<Uuid>,
) -> Result<ProvisioningWorkerTickReport, ProvisioningError> {
    let deps = ProvisioningDependencies::pg_only(pool.clone());
    run_provisioning_worker_tick_scoped_with_deps(pool, flags, now, owner_filter, &deps).await
}

async fn run_provisioning_worker_tick_scoped_with_deps(
    pool: &PgPool,
    flags: RoxAccountFlags,
    now: DateTime<Utc>,
    owner_filter: Option<Uuid>,
    deps: &ProvisioningDependencies,
) -> Result<ProvisioningWorkerTickReport, ProvisioningError> {
    if !flags.resource_provisioning_enabled {
        return Ok(ProvisioningWorkerTickReport {
            skipped_disabled: true,
            ..Default::default()
        });
    }

    if flags.diagnostic_dry_run_mode {
        tracing::debug!("provisioning worker tick skipped: ROX_FLAG_DIAGNOSTIC_DRY_RUN is enabled");
        return Ok(ProvisioningWorkerTickReport {
            skipped_dry_run: true,
            ..Default::default()
        });
    }

    let outbox_events_processed = drain_domain_outbox_batch(pool, now, owner_filter).await?;

    let store = PgProvisioningStore::with_owner_filter(pool.clone(), owner_filter);
    let mut engine = ProvisioningEngine::new(store);

    if flags.rox_mailbox_enabled {
        engine.register_provisioner(Arc::new(PgMailboxProvisioner { pool: pool.clone() }));
    }
    engine.register_provisioner(Arc::new(PgCalendarProvisioner { pool: pool.clone() }));
    engine.register_provisioner(deps.drive_folder.clone());
    if flags.inference_key_issuance_enabled {
        // Real OmniRoute Core issuance: an unconfigured Core yields retryable
        // `core_unconfigured`, never a synthetic `ready`.
        engine.register_provisioner(Arc::new(InferenceKeyProvisioner::from_env(pool.clone())));
    }
    engine.register_provisioner(deps.starter_content.clone());
    engine.register_provisioner(deps.starter_channel.clone());

    let mut operations_processed = 0usize;
    for _ in 0..MAX_WORKER_ROUNDS_PER_TICK {
        let outcomes = engine.run_all_due_once(now).await?;
        if outcomes.is_empty() {
            break;
        }
        operations_processed += outcomes.len();
    }

    Ok(ProvisioningWorkerTickReport {
        outbox_events_processed,
        operations_processed,
        skipped_disabled: false,
        skipped_dry_run: false,
    })
}

/// Spawns the multi-replica background provisioning worker loop with default PG dependencies.
pub fn spawn_provisioning_worker(
    pool: PgPool,
    shutdown: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    let deps = ProvisioningDependencies::pg_only(pool.clone());
    spawn_provisioning_worker_with_deps(pool, deps, shutdown)
}

/// Spawns the multi-replica background provisioning worker loop wired to explicit
/// [`ProvisioningDependencies`] (`document_storage_service` + `channels` / support welcome).
pub fn spawn_provisioning_worker_with_deps(
    pool: PgPool,
    deps: ProvisioningDependencies,
    shutdown: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(PROVISIONING_WORKER_POLL_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => {
                    tracing::info!("provisioning worker shutting down");
                    return;
                }
                _ = interval.tick() => {}
            }

            let flags = load_provisioning_flags();
            match run_provisioning_worker_tick_with_deps(&pool, flags, Utc::now(), &deps).await {
                Ok(report) => {
                    if report.outbox_events_processed > 0 || report.operations_processed > 0 {
                        tracing::info!(
                            outbox_events_processed = report.outbox_events_processed,
                            operations_processed = report.operations_processed,
                            "provisioning worker tick completed"
                        );
                    }
                }
                Err(error) => {
                    tracing::warn!(
                        error = ?error,
                        "provisioning worker tick failed; will retry on next interval"
                    );
                }
            }
        }
    })
}

// ---------------------------------------------------------------------------
// Pure in-memory store (`InMemoryProvisioningStore`) for deterministic T06 tests
// ---------------------------------------------------------------------------

type SlotKey = (OwnerKind, Uuid, ResourceKind, String);

#[derive(Default)]
struct InMemoryState {
    by_id: HashMap<Uuid, ProvisioningOperation>,
    by_slot: HashMap<SlotKey, Uuid>,
    closed_owners: HashSet<(OwnerKind, Uuid)>,
    access: HashMap<(OwnerKind, Uuid), OwnerAccessSnapshot>,
}

/// Deterministic in-memory mirror of `provisioning_operations` enforcing the exact
/// same unique `(owner_kind, owner_id, resource_kind, slot)`, immutable `operation_id`,
/// lease, revocation, and closed-owner invariants as PostgreSQL.
#[derive(Clone, Default)]
pub struct InMemoryProvisioningStore {
    inner: Arc<Mutex<InMemoryState>>,
}

impl InMemoryProvisioningStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks an account or team as permanently closed so delayed workers cannot resurrect it.
    pub fn mark_owner_closed(&self, owner_kind: OwnerKind, owner_id: Uuid) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.closed_owners.insert((owner_kind, owner_id));
    }

    /// Total number of stored operations across all owners and slots.
    pub fn total_operations(&self) -> usize {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.by_id.len()
    }

    /// Pins a deterministic access snapshot for an owner (test seam mirroring
    /// `accounts.status` / `access_generation`). Defaults to active generation 0.
    pub fn set_owner_access_snapshot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        active: bool,
        access_generation: i64,
    ) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.access.insert(
            (owner_kind, owner_id),
            OwnerAccessSnapshot {
                active,
                access_generation,
            },
        );
    }
}

#[async_trait::async_trait]
impl ProvisioningStore for InMemoryProvisioningStore {
    async fn enqueue_operation(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        now: DateTime<Utc>,
    ) -> Result<ProvisioningOperation, ProvisioningError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let key = (owner_kind, owner_id, resource_kind, slot.to_owned());
        if let Some(&existing_id) = guard.by_slot.get(&key)
            && let Some(existing) = guard.by_id.get(&existing_id)
        {
            return Ok(existing.clone());
        }

        let op = ProvisioningOperation {
            id: Uuid::now_v7(),
            owner_kind,
            owner_id,
            resource_kind,
            slot: slot.to_owned(),
            operation_id: Uuid::now_v7(),
            state: ProvisioningState::Pending,
            external_id: None,
            attempts: 0,
            lease_until: None,
            next_retry_at: None,
            error_code: None,
            updated_at: now,
        };
        guard.by_slot.insert(key, op.id);
        guard.by_id.insert(op.id, op.clone());
        Ok(op)
    }

    async fn get_operation_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard.by_id.get(&id).cloned())
    }

    async fn get_operation_by_slot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let key = (owner_kind, owner_id, resource_kind, slot.to_owned());
        Ok(guard
            .by_slot
            .get(&key)
            .and_then(|id| guard.by_id.get(id))
            .cloned())
    }

    async fn list_operations_for_owner(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<Vec<ProvisioningOperation>, ProvisioningError> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut ops: Vec<ProvisioningOperation> = guard
            .by_id
            .values()
            .filter(|op| op.owner_kind == owner_kind && op.owner_id == owner_id)
            .cloned()
            .collect();
        ops.sort_by(|a, b| {
            a.resource_kind
                .as_str()
                .cmp(b.resource_kind.as_str())
                .then_with(|| a.slot.cmp(&b.slot))
        });
        Ok(ops)
    }

    async fn is_owner_closed(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<bool, ProvisioningError> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard.closed_owners.contains(&(owner_kind, owner_id)))
    }

    async fn owner_access_snapshot(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
    ) -> Result<Option<OwnerAccessSnapshot>, ProvisioningError> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if owner_kind != OwnerKind::Account {
            return Ok(None);
        }
        if guard.closed_owners.contains(&(owner_kind, owner_id)) {
            return Ok(Some(
                guard
                    .access
                    .get(&(owner_kind, owner_id))
                    .copied()
                    .unwrap_or(OwnerAccessSnapshot {
                        active: false,
                        access_generation: 0,
                    }),
            ));
        }
        Ok(Some(
            guard
                .access
                .get(&(owner_kind, owner_id))
                .copied()
                .unwrap_or(OwnerAccessSnapshot {
                    active: true,
                    access_generation: 0,
                }),
        ))
    }

    async fn claim_due_operation(
        &self,
        resource_kind: ResourceKind,
        lease_duration: Duration,
        now: DateTime<Utc>,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let candidate_id = guard
            .by_id
            .values()
            .filter(|op| {
                op.resource_kind == resource_kind
                    && op.state.is_auto_claimable()
                    && op.next_retry_at.is_none_or(|t| t <= now)
                    && op.lease_until.is_none_or(|t| t <= now)
            })
            .min_by_key(|op| (op.next_retry_at.unwrap_or(op.updated_at), op.id))
            .map(|op| op.id);

        let Some(id) = candidate_id else {
            return Ok(None);
        };

        let op = guard
            .by_id
            .get_mut(&id)
            .ok_or(ProvisioningError::OperationNotFound(id))?;
        op.state = ProvisioningState::Processing;
        op.attempts += 1;
        op.lease_until = Some(now + lease_duration);
        op.updated_at = now;
        Ok(Some(op.clone()))
    }

    async fn finalize_operation(
        &self,
        id: Uuid,
        transition: OperationTransition,
    ) -> Result<PersistOutcome, ProvisioningError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(existing) = guard.by_id.get(&id) else {
            return Err(ProvisioningError::OperationNotFound(id));
        };

        if existing.state == ProvisioningState::Revoked {
            return Ok(PersistOutcome::SkippedRevoked);
        }

        let owner_closed = guard
            .closed_owners
            .contains(&(existing.owner_kind, existing.owner_id));
        let op = guard
            .by_id
            .get_mut(&id)
            .ok_or(ProvisioningError::OperationNotFound(id))?;

        if owner_closed {
            op.state = ProvisioningState::Blocked;
            op.lease_until = None;
            op.next_retry_at = None;
            op.error_code = Some("owner_closed".to_owned());
            op.updated_at = transition.updated_at;
            return Ok(PersistOutcome::BlockedOwnerClosed(op.clone()));
        }

        op.state = transition.state;
        if let Some(external_id) = transition.external_id {
            op.external_id = Some(external_id);
        }
        op.lease_until = None;
        op.next_retry_at = transition.next_retry_at;
        op.error_code = transition.error_code;
        op.updated_at = transition.updated_at;
        Ok(PersistOutcome::Updated(op.clone()))
    }

    async fn revoke_operation(
        &self,
        owner_kind: OwnerKind,
        owner_id: Uuid,
        resource_kind: ResourceKind,
        slot: &str,
        reason: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<ProvisioningOperation>, ProvisioningError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let key = (owner_kind, owner_id, resource_kind, slot.to_owned());
        let Some(&id) = guard.by_slot.get(&key) else {
            return Ok(None);
        };
        let Some(op) = guard.by_id.get_mut(&id) else {
            return Ok(None);
        };
        op.state = ProvisioningState::Revoked;
        op.lease_until = None;
        op.next_retry_at = None;
        op.error_code = Some(reason.to_owned());
        op.updated_at = now;
        Ok(Some(op.clone()))
    }

    async fn reset_unknown_to_pending(
        &self,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<PersistOutcome, ProvisioningError> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(existing) = guard.by_id.get(&id) else {
            return Err(ProvisioningError::OperationNotFound(id));
        };

        if existing.state == ProvisioningState::Revoked {
            return Ok(PersistOutcome::SkippedRevoked);
        }

        let owner_closed = guard
            .closed_owners
            .contains(&(existing.owner_kind, existing.owner_id));
        let op = guard
            .by_id
            .get_mut(&id)
            .ok_or(ProvisioningError::OperationNotFound(id))?;

        if owner_closed {
            op.state = ProvisioningState::Blocked;
            op.lease_until = None;
            op.next_retry_at = None;
            op.error_code = Some("owner_closed".to_owned());
            op.updated_at = now;
            return Ok(PersistOutcome::BlockedOwnerClosed(op.clone()));
        }

        if op.state != ProvisioningState::Unknown {
            return Err(ProvisioningError::InvalidStateTransition {
                operation_id: op.operation_id,
                current: op.state,
            });
        }

        op.state = ProvisioningState::Pending;
        op.lease_until = None;
        op.next_retry_at = Some(now);
        op.error_code = None;
        op.updated_at = now;
        Ok(PersistOutcome::Updated(op.clone()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    fn base_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-11T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    struct StubProvisioner {
        kind: ResourceKind,
        provision_calls: AtomicUsize,
        reconcile_calls: AtomicUsize,
        provision_behavior:
            Mutex<Box<dyn Fn(&ProvisioningOperation) -> ProvisionAttemptResult + Send>>,
        reconcile_behavior: Mutex<Box<dyn Fn(&ProvisioningOperation) -> ReconcileResult + Send>>,
    }

    impl StubProvisioner {
        fn always_ready(kind: ResourceKind, prefix: &'static str) -> Arc<Self> {
            Arc::new(Self {
                kind,
                provision_calls: AtomicUsize::new(0),
                reconcile_calls: AtomicUsize::new(0),
                provision_behavior: Mutex::new(Box::new(move |op| ProvisionAttemptResult::Ready {
                    external_id: format!("{prefix}:{}", op.operation_id),
                })),
                reconcile_behavior: Mutex::new(Box::new(|_| ReconcileResult::NotFound)),
            })
        }

        fn custom<P, R>(kind: ResourceKind, provision_fn: P, reconcile_fn: R) -> Arc<Self>
        where
            P: Fn(&ProvisioningOperation) -> ProvisionAttemptResult + Send + 'static,
            R: Fn(&ProvisioningOperation) -> ReconcileResult + Send + 'static,
        {
            Arc::new(Self {
                kind,
                provision_calls: AtomicUsize::new(0),
                reconcile_calls: AtomicUsize::new(0),
                provision_behavior: Mutex::new(Box::new(provision_fn)),
                reconcile_behavior: Mutex::new(Box::new(reconcile_fn)),
            })
        }

        fn provision_calls(&self) -> usize {
            self.provision_calls.load(Ordering::SeqCst)
        }

        fn reconcile_calls(&self) -> usize {
            self.reconcile_calls.load(Ordering::SeqCst)
        }
    }

    #[async_trait::async_trait]
    impl ResourceProvisioner for StubProvisioner {
        fn resource_kind(&self) -> ResourceKind {
            self.kind
        }

        async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
            self.provision_calls.fetch_add(1, Ordering::SeqCst);
            let f = self.provision_behavior.lock().unwrap();
            f(op)
        }

        async fn reconcile_by_operation_id(&self, op: &ProvisioningOperation) -> ReconcileResult {
            self.reconcile_calls.fetch_add(1, Ordering::SeqCst);
            let f = self.reconcile_behavior.lock().unwrap();
            f(op)
        }
    }

    #[tokio::test]
    async fn t06_hundred_duplicate_activation_events_produce_one_operation_per_slot_with_stable_operation_id()
     {
        let store = InMemoryProvisioningStore::new();
        let engine = ProvisioningEngine::new(store.clone());
        let account_id = Uuid::now_v7();
        let t0 = base_time();

        let first = engine
            .enqueue_from_activation(account_id, t0)
            .await
            .expect("initial activation enqueue succeeds");
        assert_eq!(first.len(), 6);

        let initial_op_ids: HashMap<(ResourceKind, String), Uuid> = first
            .iter()
            .map(|op| ((op.resource_kind, op.slot.clone()), op.operation_id))
            .collect();

        // Redeliver the exact same account.activated.v1 event 100 times.
        for i in 1..=100 {
            let repeated = engine
                .enqueue_from_activation(account_id, t0 + Duration::seconds(i))
                .await
                .expect("duplicate activation enqueue is idempotent");
            assert_eq!(repeated.len(), 6);
            for op in &repeated {
                assert_eq!(
                    initial_op_ids.get(&(op.resource_kind, op.slot.clone())),
                    Some(&op.operation_id),
                    "operation_id must remain immutable across redeliveries"
                );
            }
        }

        assert_eq!(store.total_operations(), 6);
        let listed = store
            .list_operations_for_owner(OwnerKind::Account, account_id)
            .await
            .unwrap();
        assert_eq!(listed.len(), 6);
    }

    #[tokio::test]
    async fn t06_timeout_after_external_create_reconciles_without_creating_duplicate() {
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());

        // Simulates an external provider that DID create the resource before the HTTP
        // response timed out, and later returns that exact resource on reconcile_by_operation_id.
        let external_created: Arc<Mutex<HashMap<Uuid, String>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let created_for_provision = external_created.clone();
        let created_for_reconcile = external_created.clone();

        let drive = StubProvisioner::custom(
            ResourceKind::DriveFolder,
            move |op| {
                created_for_provision.lock().unwrap().insert(
                    op.operation_id,
                    format!("gdrive-folder-{}", op.operation_id),
                );
                ProvisionAttemptResult::TimeoutAfterSend
            },
            move |op| match created_for_reconcile.lock().unwrap().get(&op.operation_id) {
                Some(ext_id) => ReconcileResult::Found {
                    external_id: ext_id.clone(),
                },
                None => ReconcileResult::NotFound,
            },
        );
        engine.register_provisioner(drive.clone());

        let account_id = Uuid::now_v7();
        let t0 = base_time();
        engine
            .enqueue_from_activation(account_id, t0)
            .await
            .unwrap();

        let outcome = engine
            .run_worker_once(ResourceKind::DriveFolder, t0)
            .await
            .unwrap()
            .expect("drive worker claimed operation");

        let op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::DriveFolder,
                "personal",
            )
            .await
            .unwrap()
            .unwrap();

        assert_eq!(
            outcome,
            WorkerStepOutcome::Ready {
                operation_id: op.operation_id,
                resource_kind: ResourceKind::DriveFolder,
                external_id: format!("gdrive-folder-{}", op.operation_id),
            }
        );
        assert_eq!(op.state, ProvisioningState::Ready);
        assert_eq!(
            op.external_id.as_deref(),
            Some(format!("gdrive-folder-{}", op.operation_id).as_str())
        );
        // Exactly one create attempt and one reconcile — zero blind duplicate creates.
        assert_eq!(drive.provision_calls(), 1);
        assert_eq!(drive.reconcile_calls(), 1);
        assert_eq!(external_created.lock().unwrap().len(), 1);

        // Subsequent worker runs do not re-claim or duplicate the ready resource.
        let second = engine
            .run_worker_once(ResourceKind::DriveFolder, t0 + Duration::minutes(10))
            .await
            .unwrap();
        assert!(second.is_none());
        assert_eq!(drive.provision_calls(), 1);
    }

    #[tokio::test]
    async fn t06_unknown_outcome_blocks_blind_retry_until_reconciled() {
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());

        let provider_reconcile_knows_not_found = Arc::new(AtomicBool::new(false));
        let flag_for_reconcile = provider_reconcile_knows_not_found.clone();
        let attempt_counter = Arc::new(AtomicUsize::new(0));
        let attempt_for_provision = attempt_counter.clone();

        let inference = StubProvisioner::custom(
            ResourceKind::InferenceKey,
            move |op| {
                let n = attempt_for_provision.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    ProvisionAttemptResult::TimeoutAfterSend
                } else {
                    ProvisionAttemptResult::Ready {
                        external_id: format!("inf-key-{}", op.operation_id),
                    }
                }
            },
            move |_| {
                if flag_for_reconcile.load(Ordering::SeqCst) {
                    ReconcileResult::NotFound
                } else {
                    ReconcileResult::Unknown {
                        error_code: "provider_503_during_reconcile".to_owned(),
                    }
                }
            },
        );
        engine.register_provisioner(inference.clone());

        let account_id = Uuid::now_v7();
        let t0 = base_time();
        engine
            .enqueue_from_activation(account_id, t0)
            .await
            .unwrap();

        let step1 = engine
            .run_worker_once(ResourceKind::InferenceKey, t0)
            .await
            .unwrap()
            .expect("worker runs initial attempt");
        let op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::InferenceKey,
                "default",
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            step1,
            WorkerStepOutcome::Unknown {
                operation_id: op.operation_id,
                resource_kind: ResourceKind::InferenceKey,
                error_code: "provider_503_during_reconcile".to_owned(),
            }
        );
        assert_eq!(op.state, ProvisioningState::Unknown);
        assert_eq!(inference.provision_calls(), 1);
        assert_eq!(inference.reconcile_calls(), 1);

        // Automatic workers MUST NOT blindly retry an `unknown` operation.
        for mins in [1, 5, 60, 1440] {
            let claimed = engine
                .run_worker_once(ResourceKind::InferenceKey, t0 + Duration::minutes(mins))
                .await
                .unwrap();
            assert!(claimed.is_none());
        }
        assert_eq!(inference.provision_calls(), 1);

        // Admin retry while provider still returns Unknown keeps it Unknown (no blind create).
        let still_unknown = engine
            .admin_retry_unknown_operation(op.id, t0 + Duration::minutes(10))
            .await
            .unwrap();
        assert_eq!(
            still_unknown,
            AdminRetryOutcome::StillUnknown {
                error_code: "provider_503_during_reconcile".to_owned()
            }
        );
        assert_eq!(inference.provision_calls(), 1);
        assert_eq!(inference.reconcile_calls(), 2);

        // Once provider definitively confirms NotFound, admin retry resets to Pending,
        // and the next worker run completes the creation using the SAME operation_id.
        provider_reconcile_knows_not_found.store(true, Ordering::SeqCst);
        let reset = engine
            .admin_retry_unknown_operation(op.id, t0 + Duration::minutes(15))
            .await
            .unwrap();
        assert_eq!(reset, AdminRetryOutcome::ResetToPending);
        assert_eq!(inference.reconcile_calls(), 3);

        let completed = engine
            .run_worker_once(ResourceKind::InferenceKey, t0 + Duration::minutes(15))
            .await
            .unwrap()
            .expect("worker picks up pending operation after verified NotFound");
        assert_eq!(
            completed,
            WorkerStepOutcome::Ready {
                operation_id: op.operation_id,
                resource_kind: ResourceKind::InferenceKey,
                external_id: format!("inf-key-{}", op.operation_id),
            }
        );
        assert_eq!(inference.provision_calls(), 2);
    }

    #[tokio::test]
    async fn t06_failed_google_drive_does_not_block_mailbox_or_inference_key_and_recovers_only_missing_step()
     {
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());

        let drive_healthy = Arc::new(AtomicBool::new(false));
        let drive_flag = drive_healthy.clone();

        let mailbox = StubProvisioner::always_ready(ResourceKind::Mailbox, "mbox");
        let calendar = StubProvisioner::always_ready(ResourceKind::Calendar, "cal");
        let inference = StubProvisioner::always_ready(ResourceKind::InferenceKey, "key");
        let starter = StubProvisioner::always_ready(ResourceKind::StarterContent, "starter");
        let starter_channel =
            StubProvisioner::always_ready(ResourceKind::StarterChannel, "welcome-chan");
        let drive = StubProvisioner::custom(
            ResourceKind::DriveFolder,
            move |op| {
                if drive_flag.load(Ordering::SeqCst) {
                    ProvisionAttemptResult::Ready {
                        external_id: format!("gdrive:{}", op.operation_id),
                    }
                } else {
                    ProvisionAttemptResult::Retryable {
                        error_code: "google_drive_unavailable".to_owned(),
                    }
                }
            },
            |_| ReconcileResult::NotFound,
        );

        engine.register_provisioner(mailbox.clone());
        engine.register_provisioner(calendar.clone());
        engine.register_provisioner(inference.clone());
        engine.register_provisioner(starter.clone());
        engine.register_provisioner(starter_channel.clone());
        engine.register_provisioner(drive.clone());

        let account_id = Uuid::now_v7();
        let t0 = base_time();
        engine
            .enqueue_from_activation(account_id, t0)
            .await
            .unwrap();

        // First wave: storage folder fails, while mailbox, calendar, inference_key, starter_content, and starter_channel succeed.
        let wave1 = engine.run_all_due_once(t0).await.unwrap();
        assert_eq!(wave1.len(), 6);

        let mailbox_op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::Mailbox,
                "primary",
            )
            .await
            .unwrap()
            .unwrap();
        let inference_op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::InferenceKey,
                "default",
            )
            .await
            .unwrap()
            .unwrap();
        let starter_op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::StarterContent,
                "default",
            )
            .await
            .unwrap()
            .unwrap();
        let drive_op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::DriveFolder,
                "personal",
            )
            .await
            .unwrap()
            .unwrap();

        assert_eq!(mailbox_op.state, ProvisioningState::Ready);
        assert_eq!(inference_op.state, ProvisioningState::Ready);
        assert_eq!(starter_op.state, ProvisioningState::Ready);
        assert_eq!(drive_op.state, ProvisioningState::Retryable);
        assert!(drive_op.next_retry_at.is_some_and(|retry_at| retry_at > t0));

        // Google Drive recovers; advance clock past backoff and run all workers again.
        drive_healthy.store(true, Ordering::SeqCst);
        let t_recover = drive_op.next_retry_at.unwrap() + Duration::seconds(1);
        let wave2 = engine.run_all_due_once(t_recover).await.unwrap();

        // ONLY the missing drive_folder step executes and transitions to Ready.
        assert_eq!(wave2.len(), 1);
        assert_eq!(
            wave2[0],
            WorkerStepOutcome::Ready {
                operation_id: drive_op.operation_id,
                resource_kind: ResourceKind::DriveFolder,
                external_id: format!("gdrive:{}", drive_op.operation_id),
            }
        );
        assert_eq!(mailbox.provision_calls(), 1);
        assert_eq!(inference.provision_calls(), 1);
        assert_eq!(starter.provision_calls(), 1);
        assert_eq!(drive.provision_calls(), 2);
    }

    #[tokio::test]
    async fn t06_revoked_resource_or_closed_account_is_never_resurrected_by_delayed_worker() {
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());

        let inference = StubProvisioner::always_ready(ResourceKind::InferenceKey, "key");
        let mailbox = StubProvisioner::always_ready(ResourceKind::Mailbox, "mbox");
        engine.register_provisioner(inference.clone());
        engine.register_provisioner(mailbox.clone());

        let t0 = base_time();

        // Case 1: Inference key is revoked while a delayed worker holds a claimed job.
        let account_revoked = Uuid::now_v7();
        engine
            .enqueue_from_activation(account_revoked, t0)
            .await
            .unwrap();
        let claimed_key = store
            .claim_due_operation(
                ResourceKind::InferenceKey,
                Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                t0,
            )
            .await
            .unwrap()
            .expect("worker claims inference_key");

        // Operator revokes the inference key before the delayed worker executes/commits.
        store
            .revoke_operation(
                OwnerKind::Account,
                account_revoked,
                ResourceKind::InferenceKey,
                "default",
                "user_revoked_key",
                t0 + Duration::seconds(5),
            )
            .await
            .unwrap();

        let delayed_revoked = engine
            .execute_claimed_operation(claimed_key.clone(), t0 + Duration::seconds(10))
            .await
            .unwrap();
        assert_eq!(
            delayed_revoked,
            WorkerStepOutcome::SkippedRevoked {
                operation_id: claimed_key.operation_id,
                resource_kind: ResourceKind::InferenceKey,
            }
        );
        let after_revoked = store
            .get_operation_by_id(claimed_key.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(after_revoked.state, ProvisioningState::Revoked);
        assert_eq!(after_revoked.external_id, None);
        assert_eq!(inference.provision_calls(), 0);

        // Case 2: Account is closed while a delayed worker is about to run/finalize mailbox.
        let account_closed = Uuid::now_v7();
        engine
            .enqueue_from_activation(account_closed, t0)
            .await
            .unwrap();
        let claimed_mailbox = store
            .claim_due_operation(
                ResourceKind::Mailbox,
                Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                t0,
            )
            .await
            .unwrap()
            .expect("worker claims mailbox");

        // Ensure we target the closed account's mailbox specifically.
        let closed_mailbox_op = if claimed_mailbox.owner_id == account_closed {
            claimed_mailbox
        } else {
            store
                .claim_due_operation(
                    ResourceKind::Mailbox,
                    Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                    t0,
                )
                .await
                .unwrap()
                .expect("worker claims closed account mailbox")
        };
        assert_eq!(closed_mailbox_op.owner_id, account_closed);

        store.mark_owner_closed(OwnerKind::Account, account_closed);

        let delayed_closed = engine
            .execute_claimed_operation(closed_mailbox_op.clone(), t0 + Duration::seconds(10))
            .await
            .unwrap();
        assert_eq!(
            delayed_closed,
            WorkerStepOutcome::BlockedOwnerClosed {
                operation_id: closed_mailbox_op.operation_id,
                resource_kind: ResourceKind::Mailbox,
            }
        );
        let after_closed = store
            .get_operation_by_id(closed_mailbox_op.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(after_closed.state, ProvisioningState::Blocked);
        assert_eq!(after_closed.error_code.as_deref(), Some("owner_closed"));
        assert_eq!(after_closed.external_id, None);
        assert_eq!(mailbox.provision_calls(), 0);

        // Even if an in-flight worker already received Ready from a provider and calls
        // finalize_operation after account closure or revocation, store rejects resurrection.
        let finalize_closed = store
            .finalize_operation(
                closed_mailbox_op.id,
                OperationTransition {
                    state: ProvisioningState::Ready,
                    external_id: Some("mbox-zombie".to_owned()),
                    next_retry_at: None,
                    error_code: None,
                    updated_at: t0 + Duration::seconds(20),
                },
            )
            .await
            .unwrap();
        assert!(matches!(
            finalize_closed,
            PersistOutcome::BlockedOwnerClosed(op) if op.state == ProvisioningState::Blocked && op.external_id.is_none()
        ));

        let finalize_revoked = store
            .finalize_operation(
                claimed_key.id,
                OperationTransition {
                    state: ProvisioningState::Ready,
                    external_id: Some("key-zombie".to_owned()),
                    next_retry_at: None,
                    error_code: None,
                    updated_at: t0 + Duration::seconds(20),
                },
            )
            .await
            .unwrap();
        assert_eq!(finalize_revoked, PersistOutcome::SkippedRevoked);
    }

    #[tokio::test]
    async fn t06_pg_provisioning_store_enforces_unique_slot_stable_op_id_and_closed_revoked_guards()
    {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert active test account");

        let store = PgProvisioningStore::new(pool.clone());
        let engine = ProvisioningEngine::new(store.clone());
        let t0 = Utc::now();

        let first = engine
            .enqueue_from_activation(account_id, t0)
            .await
            .expect("initial pg enqueue");
        let second = engine
            .enqueue_from_activation(account_id, t0 + Duration::seconds(5))
            .await
            .expect("repeat pg enqueue");
        assert_eq!(first.len(), 6);
        assert_eq!(second.len(), 6);
        for (a, b) in first.iter().zip(second.iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.operation_id, b.operation_id);
        }

        // Revoke inference_key and verify finalize_operation refuses to resurrect it.
        let revoked = store
            .revoke_operation(
                OwnerKind::Account,
                account_id,
                ResourceKind::InferenceKey,
                "default",
                "revoked_in_test",
                t0,
            )
            .await
            .unwrap()
            .expect("inference_key row exists");
        assert_eq!(revoked.state, ProvisioningState::Revoked);

        let attempt_resurrect = store
            .finalize_operation(
                revoked.id,
                OperationTransition {
                    state: ProvisioningState::Ready,
                    external_id: Some("should-never-stick".to_owned()),
                    next_retry_at: None,
                    error_code: None,
                    updated_at: t0 + Duration::seconds(1),
                },
            )
            .await
            .unwrap();
        assert_eq!(attempt_resurrect, PersistOutcome::SkippedRevoked);

        // Close account and verify finalize_operation blocks mailbox rather than marking ready.
        sqlx::query("UPDATE accounts SET status = 'closed' WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
        let mailbox = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::Mailbox,
                "primary",
            )
            .await
            .unwrap()
            .unwrap();
        let blocked = store
            .finalize_operation(
                mailbox.id,
                OperationTransition {
                    state: ProvisioningState::Ready,
                    external_id: Some("mbox-should-not-stick".to_owned()),
                    next_retry_at: None,
                    error_code: None,
                    updated_at: t0 + Duration::seconds(2),
                },
            )
            .await
            .unwrap();
        assert!(matches!(
            blocked,
            PersistOutcome::BlockedOwnerClosed(op)
                if op.state == ProvisioningState::Blocked && op.external_id.is_none()
        ));

        // Cleanup test fixtures.
        sqlx::query(
            "DELETE FROM provisioning_operations WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime SQL keeps the migration regression independent of offline query metadata"
    )]
    async fn profile_history_rereads_company_after_concurrent_rule_change_waits(db: PgPool) {
        let account = Uuid::now_v7();
        let subject = Uuid::now_v7();
        let email = "profile-history@example.org";
        let profile = "macro|profile-history@example.org";
        let mut setup = db.begin().await.unwrap();
        let company: i32 = sqlx::query_scalar(
            r#"INSERT INTO "Organization"(name) VALUES ('Directory') RETURNING id"#,
        )
        .fetch_one(&mut *setup)
        .await
        .unwrap();
        sqlx::query("INSERT INTO accounts(id, status) VALUES ($1, 'active')")
            .bind(account)
            .execute(&mut *setup)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO rox_user(id,username,email,stripe_customer_id) VALUES ($1,$2,$2,$3)",
        )
        .bind(subject)
        .bind(email)
        .bind(format!("cus_{subject}"))
        .execute(&mut *setup)
        .await
        .unwrap();
        sqlx::query(r#"INSERT INTO "User"(id,email,rox_user_id) VALUES ($1,$2,$3)"#)
            .bind(profile)
            .bind(email)
            .bind(subject)
            .execute(&mut *setup)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links(account_id,user_profile_id,rox_user_id,is_primary)
             VALUES ($1,$2,$3,true)",
        )
        .bind(account)
        .bind(profile)
        .bind(subject)
        .execute(&mut *setup)
        .await
        .unwrap();
        setup.commit().await.unwrap();

        let mut change_company = db.begin().await.unwrap();
        let company_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *change_company)
            .await
            .unwrap();
        sqlx::query(r#"UPDATE "User" SET "organizationId"=$1 WHERE id=$2"#)
            .bind(company)
            .bind(profile)
            .execute(&mut *change_company)
            .await
            .unwrap();

        let mut edit_rule = db.begin().await.unwrap();
        let rule_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *edit_rule)
            .await
            .unwrap();

        tokio::join!(
            async {
                sqlx::query(
                    r#"INSERT INTO "OrganizationEmailMatches"(email,"organizationId") VALUES ($1,$2)"#,
                )
                .bind(email)
                .bind(company)
                .execute(&mut *edit_rule)
                .await
                .unwrap();
                edit_rule.commit().await.unwrap();
            },
            async {
                tokio::time::timeout(std::time::Duration::from_secs(5), async {
                    loop {
                        let waiting: bool =
                            sqlx::query_scalar("SELECT $1 = ANY(pg_blocking_pids($2))")
                                .bind(company_pid)
                                .bind(rule_pid)
                                .fetch_one(&mut *change_company)
                                .await
                                .unwrap();
                        if waiting {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    }
                })
                .await
                .expect("rule history write must wait for the company transaction");
                change_company.commit().await.unwrap();
            }
        );

        let history: (Option<i32>, Option<i32>) = sqlx::query_as(
            "SELECT company_id,email_company_id FROM owner_profile_history
             WHERE user_profile_id=$1 AND valid_until IS NULL",
        )
        .bind(profile)
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(history, (Some(company), Some(company)));
    }

    #[tokio::test]
    #[allow(
        clippy::disallowed_methods,
        reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for additive outbox/provisioning tables"
    )]
    async fn m4_provisioning_worker_respects_flags_dry_run_and_processes_outbox_idempotently() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        // Deterministic Core absence: without `ROX_OMNIROUTE_CORE_URL` the inference
        // slot must end retryable, never fake-ready.
        // SAFETY: this test process does not read or mutate env concurrently.
        unsafe { std::env::remove_var("ROX_OMNIROUTE_CORE_URL") };

        let account_id = Uuid::now_v7();
        let rox_user_id = Uuid::now_v7();
        let outbox_id = Uuid::now_v7();
        let membership_outbox_id = Uuid::now_v7();
        let suffix = &account_id.simple().to_string()[..8];
        let handle = format!("m4prov{suffix}");
        let external_email = format!("m4prov-{suffix}@external.example");
        let profile_id = format!("macro|{external_email}");
        let stripe_id = format!("cus_m4prov_{suffix}");
        let t0 = Utc::now();

        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert active account");

        sqlx::query(
            "INSERT INTO rox_user (id, username, stripe_customer_id, email, has_trialed) VALUES ($1, $2, $3, $4, false)",
        )
        .bind(rox_user_id)
        .bind(&handle)
        .bind(&stripe_id)
        .bind(&external_email)
        .execute(&pool)
        .await
        .expect("insert rox_user");

        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(account_id)
        .bind(rox_user_id)
        .bind(&profile_id)
        .execute(&pool)
        .await
        .expect("insert account_user_link");

        sqlx::query(
            r#"
            INSERT INTO handles (normalized, owner_kind, account_id, state)
            VALUES ($1, 'account', $2, 'active')
            "#,
        )
        .bind(&handle)
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert active handle");

        sqlx::query(
            r#"
            INSERT INTO domain_outbox (id, event_type, event_version, aggregate_id, payload)
            VALUES ($1, 'account.activated', 1, $2, '{"account_id": "test"}'::jsonb),
                   ($3, 'team.membership.changed', 1, $2, '{}'::jsonb),
                   (gen_random_uuid(), 'account.entitlement.changed', 1, $2, '{}'::jsonb)
            "#,
        )
        .bind(outbox_id)
        .bind(account_id)
        .bind(membership_outbox_id)
        .execute(&pool)
        .await
        .expect("insert unpublished outbox event");

        // The previous binary ran this UPDATE even for events it did not handle.
        let legacy_ack = sqlx::query(
            "UPDATE domain_outbox SET published_at=$2 WHERE id=$1 AND published_at IS NULL",
        )
        .bind(membership_outbox_id)
        .bind(t0)
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(
            legacy_ack.rows_affected(),
            0,
            "legacy ack must not lose the event"
        );

        // 1. Disabled (`ROX_FLAG_RESOURCE_PROVISIONING=false`): no-op, zero mutations.
        let disabled_report = run_provisioning_worker_tick_scoped(
            &pool,
            RoxAccountFlags::default(),
            t0,
            Some(account_id),
        )
        .await
        .expect("disabled tick succeeds");
        assert!(disabled_report.skipped_disabled);
        assert_eq!(disabled_report.outbox_events_processed, 0);
        assert_eq!(disabled_report.operations_processed, 0);

        // 2. Dry-run (`ROX_FLAG_DIAGNOSTIC_DRY_RUN=true`): no-op, zero mutations.
        let mut dry_run_flags = RoxAccountFlags::all_enabled();
        dry_run_flags.diagnostic_dry_run_mode = true;
        let dry_run_report =
            run_provisioning_worker_tick_scoped(&pool, dry_run_flags, t0, Some(account_id))
                .await
                .expect("dry-run tick succeeds");
        assert!(dry_run_report.skipped_dry_run);
        assert_eq!(dry_run_report.outbox_events_processed, 0);
        assert_eq!(dry_run_report.operations_processed, 0);

        let still_unpublished: bool =
            sqlx::query_scalar("SELECT published_at IS NULL FROM domain_outbox WHERE id = $1")
                .bind(outbox_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(
            still_unpublished,
            "disabled and dry-run must not mutate domain_outbox"
        );

        // 3. Enabled live mode: drains domain_outbox, seeds and completes all 6 slots.
        let live_report = run_provisioning_worker_tick_scoped(
            &pool,
            RoxAccountFlags::all_enabled(),
            t0,
            Some(account_id),
        )
        .await
        .expect("live tick succeeds");
        assert!(!live_report.skipped_disabled);
        assert!(!live_report.skipped_dry_run);
        assert_eq!(live_report.outbox_events_processed, 1);
        assert_eq!(live_report.operations_processed, 6);
        let pending: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM domain_outbox WHERE aggregate_id=$1 AND published_at IS NULL
             AND event_type IN ('account.entitlement.changed', 'team.membership.changed')",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(pending, 2, "quota events must wait for their own consumer");

        let delivered: bool =
            sqlx::query_scalar("SELECT owner_acknowledge_team_membership_event($1, $2)")
                .bind(membership_outbox_id)
                .bind(t0)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(
            delivered,
            "the membership publisher can acknowledge delivery"
        );
        let unpublished: bool =
            sqlx::query_scalar("SELECT published_at IS NULL FROM domain_outbox WHERE id=$1")
                .bind(membership_outbox_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(!unpublished);

        let store = PgProvisioningStore::new(pool.clone());
        let ops = store
            .list_operations_for_owner(OwnerKind::Account, account_id)
            .await
            .unwrap();
        assert_eq!(ops.len(), 6);
        for op in &ops {
            if op.resource_kind == ResourceKind::InferenceKey {
                // No Core configured: retryable `core_unconfigured`, never fake-ready.
                assert_eq!(op.state, ProvisioningState::Retryable);
                assert_eq!(op.error_code.as_deref(), Some(CORE_UNCONFIGURED_ERROR));
                assert_eq!(op.external_id, None);
            } else {
                assert_eq!(op.state, ProvisioningState::Ready);
            }
        }

        // Verify real PG provisioning for Mailbox and Personal Calendar.
        let mailbox_state: (String, bool, bool) = sqlx::query_as(
            "SELECT state, inbound_ready, outbound_ready FROM rox_mailboxes WHERE account_id = $1 AND handle = $2",
        )
        .bind(account_id)
        .bind(&handle)
        .fetch_one(&pool)
        .await
        .expect("rox_mailboxes row provisioned");
        assert_eq!(mailbox_state, ("outbound_ready".to_owned(), true, true));

        let link_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM email_links WHERE rox_id = $1 AND provider = 'ROX' AND email_address = $2",
        )
        .bind(&profile_id)
        .bind(format!("{handle}@rox.one"))
        .fetch_one(&pool)
        .await
        .expect("ROX email_link provisioned");

        let label_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM email_labels WHERE link_id = $1 AND type = 'System'",
        )
        .bind(link_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(label_count, 8);

        let calendar_row: (String, String, bool, bool) = sqlx::query_as(
            r#"
            SELECT c.name, c.access_role, c.is_primary, c.is_selected
            FROM calendar_accounts ca
            JOIN calendars c ON c.account_id = ca.id
            WHERE ca.email_link_id = $1
              AND ca.provider = 'rox'
              AND ca.sync_status = 'ready'
            "#,
        )
        .bind(link_id)
        .fetch_one(&pool)
        .await
        .expect("Personal calendar provisioned");
        assert_eq!(
            calendar_row,
            ("Personal".to_owned(), "owner".to_owned(), true, true)
        );

        // 4. Subsequent tick is strictly idempotent (zero duplicate work for this account).
        // Re-run at the same instant: the retryable inference slot is still backed off.
        let repeat_report = run_provisioning_worker_tick_scoped(
            &pool,
            RoxAccountFlags::all_enabled(),
            t0,
            Some(account_id),
        )
        .await
        .expect("idempotent repeat tick succeeds");
        assert_eq!(repeat_report.outbox_events_processed, 0);
        assert_eq!(repeat_report.operations_processed, 0);

        // 5. `spawn_provisioning_worker` starts and stops cleanly via CancellationToken.
        let stop = CancellationToken::new();
        let handle_join = spawn_provisioning_worker(pool.clone(), stop.clone());
        stop.cancel();
        handle_join
            .await
            .expect("provisioning worker exits cleanly");

        // Cleanup test fixtures.
        let _ = sqlx::query("DELETE FROM comms_channel_participants WHERE user_id = $1")
            .bind(&profile_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM comms_channels WHERE owner_id = $1")
            .bind(&profile_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query(
            r#"DELETE FROM "ProjectPermission" WHERE "projectId" IN (SELECT "id" FROM "Project" WHERE "userId" = $1)"#,
        )
        .bind(&profile_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query(r#"DELETE FROM "Project" WHERE "userId" = $1"#)
            .bind(&profile_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query(
            r#"DELETE FROM "DocumentPermission" WHERE "documentId" IN (SELECT "id" FROM "Document" WHERE "owner" = $1)"#,
        )
        .bind(&profile_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query(r#"DELETE FROM "Document" WHERE "owner" = $1"#)
            .bind(&profile_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM entity_access WHERE source_id = $1")
            .bind(&profile_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM entity WHERE owner_id = $1")
            .bind(&profile_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_resource_receipts WHERE account_id = $1")
            .bind(account_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query(
            "DELETE FROM storage_accounts WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM email_links WHERE id = $1")
            .bind(link_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM rox_mailboxes WHERE account_id = $1")
            .bind(account_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM handles WHERE normalized = $1")
            .bind(&handle)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_user_links WHERE account_id = $1")
            .bind(account_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM rox_user WHERE id = $1")
            .bind(rox_user_id)
            .execute(&pool)
            .await;
        sqlx::query(
            "DELETE FROM provisioning_operations WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("DELETE FROM domain_outbox WHERE aggregate_id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .unwrap();
    }

    // ------------------------------------------------------------------
    // U8: real inference key issuance, late-issuance revocation, reconciliation.
    // ------------------------------------------------------------------

    use crate::service::inference_keys::{
        CoreAccountResponse, CoreClaimResponse, CoreManagedUser, CreateInferenceKeyRequest,
        RotateInferenceKeyRequest, RoxAccountPolicy, RoxKeyOperationStatus,
        UpdateInferenceKeyRequest,
    };

    #[derive(Default)]
    struct FakeCoreState {
        bindings: HashSet<Uuid>,
        keys: HashMap<Uuid, Vec<CoreKeyView>>,
        revoked_log: Vec<(Uuid, String)>,
        ensure_key_calls: usize,
        forced_state: Option<RoxKeyOperationState>,
        on_issue: Option<Box<dyn Fn() + Send + Sync>>,
    }

    #[derive(Clone)]
    struct FakeKeyBackend {
        state: Arc<Mutex<FakeCoreState>>,
    }

    impl FakeKeyBackend {
        fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new(FakeCoreState::default())),
            }
        }

        fn lock(&self) -> std::sync::MutexGuard<'_, FakeCoreState> {
            self.state.lock().unwrap_or_else(|e| e.into_inner())
        }

        fn revoked_log(&self) -> Vec<(Uuid, String)> {
            self.lock().revoked_log.clone()
        }

        fn on_issue(&self, hook: impl Fn() + Send + Sync + 'static) {
            self.lock().on_issue = Some(Box::new(hook));
        }

        fn policy_response(&self, account_id: Uuid) -> CoreAccountResponse {
            CoreAccountResponse {
                user: CoreManagedUser {
                    id: format!("usr_{account_id}"),
                    status: "active".to_owned(),
                    origin: "rox".to_owned(),
                    policy: "standard".to_owned(),
                    external_issuer: None,
                    external_account_id: None,
                    created_at: None,
                    updated_at: None,
                },
                policy: RoxAccountPolicy {
                    user_id: format!("usr_{account_id}"),
                    policy_version: "v1".to_owned(),
                    paid_enabled: false,
                    budget_micro_usd: 0,
                    spent_micro_usd: 0,
                    reserved_micro_usd: 0,
                    remaining_micro_usd: 0,
                    max_rpm: 0,
                    max_tpm: 0,
                    max_concurrency: 0,
                    allowed_models: Vec::new(),
                    allowed_routes: Vec::new(),
                    reconciliation_hold_micro_usd: 0,
                    period_start: None,
                    period_end: None,
                    issuance_paused: false,
                    spend_paused: false,
                    updated_at: None,
                },
                status_label: "active".to_owned(),
            }
        }

        fn status_response(
            &self,
            account_id: Uuid,
            state: RoxKeyOperationState,
            key_id: Option<String>,
        ) -> RoxKeyOperationStatus {
            RoxKeyOperationStatus {
                operation_id: "op".to_owned(),
                user_id: format!("usr_{account_id}"),
                slot: INFERENCE_KEY_DEFAULT_SLOT.to_owned(),
                state,
                key_id,
                key_prefix: "rk-test".to_owned(),
                key_last4: "0000".to_owned(),
                envelope_expires_at: "2026-12-12T00:00:00Z".to_owned(),
                claimed_at: None,
            }
        }
    }

    fn active_key_view(account_id: Uuid, key_id: &str) -> CoreKeyView {
        CoreKeyView {
            id: key_id.to_owned(),
            user_id: format!("usr_{account_id}"),
            name: "default".to_owned(),
            slot: Some(INFERENCE_KEY_DEFAULT_SLOT.to_owned()),
            key_prefix: "rk-test".to_owned(),
            key_last4: "0000".to_owned(),
            issued_at: "2026-12-11T00:00:00Z".to_owned(),
            last_used_at: None,
            expires_at: None,
            revoked_at: None,
            status: Some(RoxKeyStatus::Active),
            claim_state: None,
            limits: None,
        }
    }

    #[async_trait::async_trait]
    impl InferenceKeyBackend for FakeKeyBackend {
        async fn ensure_account(
            &self,
            account_id: Uuid,
        ) -> Result<CoreAccountResponse, InferenceKeyError> {
            let response = {
                let mut state = self.lock();
                state.bindings.insert(account_id);
                self.policy_response(account_id)
            };
            Ok(response)
        }

        async fn get_account(
            &self,
            account_id: Uuid,
        ) -> Result<CoreAccountResponse, InferenceKeyError> {
            if self.lock().bindings.contains(&account_id) {
                Ok(self.policy_response(account_id))
            } else {
                Err(InferenceKeyError::NotFound("no core binding".to_owned()))
            }
        }

        async fn ensure_default_key(
            &self,
            account_id: Uuid,
            _req: &EnsureDefaultKeyRequest,
        ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
            let hook = self.lock().on_issue.take();
            if let Some(hook) = hook {
                hook();
            }
            let mut state = self.lock();
            state.ensure_key_calls += 1;
            if let Some(forced) = state.forced_state {
                let key_id = (forced == RoxKeyOperationState::Ready)
                    .then(|| format!("core-key-{}", state.ensure_key_calls));
                return Ok(self.status_response(account_id, forced, key_id));
            }
            let revoked_default = state.keys.entry(account_id).or_default().iter().any(|key| {
                key.slot.as_deref() == Some(INFERENCE_KEY_DEFAULT_SLOT) && key.revoked_at.is_some()
            });
            if revoked_default {
                // Mirrors Core: a revoked default key stays revoked, never re-minted.
                return Ok(self.status_response(account_id, RoxKeyOperationState::Revoked, None));
            }
            let existing_id = state
                .keys
                .entry(account_id)
                .or_default()
                .iter()
                .find(|key| {
                    key.slot.as_deref() == Some(INFERENCE_KEY_DEFAULT_SLOT)
                        && core_key_is_active(key)
                })
                .map(|key| key.id.clone());
            if let Some(id) = existing_id {
                return Ok(self.status_response(account_id, RoxKeyOperationState::Ready, Some(id)));
            }
            let key_id = format!("core-key-{}", state.ensure_key_calls);
            state
                .keys
                .entry(account_id)
                .or_default()
                .push(active_key_view(account_id, &key_id));
            Ok(self.status_response(account_id, RoxKeyOperationState::Ready, Some(key_id)))
        }

        async fn create_key(
            &self,
            _account_id: Uuid,
            _req: &CreateInferenceKeyRequest,
        ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
            Err(InferenceKeyError::InvalidInput(
                "unused in provisioning tests".to_owned(),
            ))
        }

        async fn list_keys(&self, account_id: Uuid) -> Result<Vec<CoreKeyView>, InferenceKeyError> {
            Ok(self
                .lock()
                .keys
                .get(&account_id)
                .cloned()
                .unwrap_or_default())
        }

        async fn claim_key(
            &self,
            _account_id: Uuid,
            _key_id: &str,
        ) -> Result<CoreClaimResponse, InferenceKeyError> {
            Err(InferenceKeyError::InvalidInput(
                "unused in provisioning tests".to_owned(),
            ))
        }

        async fn update_key(
            &self,
            _account_id: Uuid,
            _key_id: &str,
            _req: &UpdateInferenceKeyRequest,
        ) -> Result<CoreKeyView, InferenceKeyError> {
            Err(InferenceKeyError::InvalidInput(
                "unused in provisioning tests".to_owned(),
            ))
        }

        async fn rotate_key(
            &self,
            _account_id: Uuid,
            _key_id: &str,
            _req: &RotateInferenceKeyRequest,
        ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
            Err(InferenceKeyError::InvalidInput(
                "unused in provisioning tests".to_owned(),
            ))
        }

        async fn revoke_key(
            &self,
            account_id: Uuid,
            key_id: &str,
        ) -> Result<CoreKeyView, InferenceKeyError> {
            let mut state = self.lock();
            state.revoked_log.push((account_id, key_id.to_owned()));
            let keys = state.keys.entry(account_id).or_default();
            match keys.iter_mut().find(|key| key.id == key_id) {
                Some(key) => {
                    key.revoked_at = Some("2026-12-11T01:00:00Z".to_owned());
                    key.status = Some(RoxKeyStatus::Revoked);
                    Ok(key.clone())
                }
                None => Err(InferenceKeyError::NotFound("unknown key".to_owned())),
            }
        }
    }

    fn inference_test_op(account_id: Uuid, state: ProvisioningState) -> ProvisioningOperation {
        ProvisioningOperation {
            id: Uuid::now_v7(),
            owner_kind: OwnerKind::Account,
            owner_id: account_id,
            resource_kind: ResourceKind::InferenceKey,
            slot: INFERENCE_KEY_DEFAULT_SLOT.to_owned(),
            operation_id: Uuid::now_v7(),
            state,
            external_id: None,
            attempts: 0,
            lease_until: None,
            next_retry_at: None,
            error_code: None,
            updated_at: base_time(),
        }
    }

    fn ready_test_op(account_id: Uuid, slot: &str) -> ProvisioningOperation {
        ProvisioningOperation {
            slot: slot.to_owned(),
            state: ProvisioningState::Ready,
            ..inference_test_op(account_id, ProvisioningState::Ready)
        }
    }

    fn discrepancy_kinds(out: &[KeyDiscrepancy]) -> Vec<KeyDiscrepancyKind> {
        let mut kinds: Vec<KeyDiscrepancyKind> = out.iter().map(|finding| finding.kind).collect();
        kinds.sort_by_key(|kind| kind.as_str());
        kinds
    }

    #[tokio::test]
    async fn u8_unconfigured_core_never_marks_ready() {
        let gate = Arc::new(StaticInferenceKeyAccessGate::active(0));
        let provisioner = InferenceKeyProvisioner::<FakeKeyBackend>::unconfigured(gate);
        let account_id = Uuid::now_v7();
        let op = inference_test_op(account_id, ProvisioningState::Pending);

        // Direct attempt: retryable, never ready, no backend to call.
        assert_eq!(
            provisioner.provision(&op).await,
            ProvisionAttemptResult::Retryable {
                error_code: CORE_UNCONFIGURED_ERROR.to_owned(),
            }
        );

        // Through the engine: persists as retryable, never ready.
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());
        engine.register_provisioner(Arc::new(provisioner));
        engine
            .enqueue_from_activation(account_id, base_time())
            .await
            .unwrap();
        let claimed = store
            .claim_due_operation(
                ResourceKind::InferenceKey,
                Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                base_time(),
            )
            .await
            .unwrap()
            .expect("inference_key claimed");
        let outcome = engine
            .execute_claimed_operation(claimed.clone(), base_time())
            .await
            .unwrap();
        assert!(
            matches!(
                outcome,
                WorkerStepOutcome::Retryable { ref error_code, .. }
                if error_code == CORE_UNCONFIGURED_ERROR
            ),
            "unexpected outcome: {outcome:?}"
        );
        let persisted = store
            .get_operation_by_id(claimed.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(persisted.state, ProvisioningState::Retryable);
        assert_eq!(persisted.external_id, None);
    }

    #[tokio::test]
    async fn u8_closed_account_blocks_before_core_call() {
        let gate = Arc::new(StaticInferenceKeyAccessGate::closed(3));
        let provisioner = InferenceKeyProvisioner::new(FakeKeyBackend::new(), gate);
        let account_id = Uuid::now_v7();

        assert_eq!(
            provisioner
                .provision(&inference_test_op(account_id, ProvisioningState::Pending))
                .await,
            ProvisionAttemptResult::Blocked {
                error_code: "owner_not_active".to_owned(),
            }
        );

        // Engine-level: a closed owner blocks before any Core call.
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());
        engine.register_provisioner(Arc::new(InferenceKeyProvisioner::new(
            FakeKeyBackend::new(),
            Arc::new(StaticInferenceKeyAccessGate::active(0)),
        )));
        engine
            .enqueue_from_activation(account_id, base_time())
            .await
            .unwrap();
        let claimed = store
            .claim_due_operation(
                ResourceKind::InferenceKey,
                Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                base_time(),
            )
            .await
            .unwrap()
            .expect("inference_key claimed");
        store.mark_owner_closed(OwnerKind::Account, account_id);
        let outcome = engine
            .execute_claimed_operation(claimed.clone(), base_time())
            .await
            .unwrap();
        assert_eq!(
            outcome,
            WorkerStepOutcome::BlockedOwnerClosed {
                operation_id: claimed.operation_id,
                resource_kind: ResourceKind::InferenceKey,
            }
        );
    }

    #[tokio::test]
    async fn u8_late_closure_revokes_key_and_finalizes_revoked() {
        let backend = FakeKeyBackend::new();
        let gate = Arc::new(StaticInferenceKeyAccessGate::active(7));
        // Simulate closure racing issuance: the gate flips while Core is in flight.
        let hook_gate = gate.clone();
        backend.on_issue(move || {
            hook_gate.set(Some(AccountGate {
                active: false,
                access_generation: 8,
            }));
        });
        let provisioner_probe = backend.clone();
        let provisioner = InferenceKeyProvisioner::new(backend, gate);

        let store = InMemoryProvisioningStore::new();
        let account_id = Uuid::now_v7();
        store.set_owner_access_snapshot(OwnerKind::Account, account_id, true, 7);
        let mut engine = ProvisioningEngine::new(store.clone());
        engine.register_provisioner(Arc::new(provisioner));
        engine
            .enqueue_from_activation(account_id, base_time())
            .await
            .unwrap();
        let claimed = store
            .claim_due_operation(
                ResourceKind::InferenceKey,
                Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                base_time(),
            )
            .await
            .unwrap()
            .expect("inference_key claimed");

        let outcome = engine
            .execute_claimed_operation(claimed.clone(), base_time())
            .await
            .unwrap();
        assert_eq!(
            outcome,
            WorkerStepOutcome::SkippedRevoked {
                operation_id: claimed.operation_id,
                resource_kind: ResourceKind::InferenceKey,
            }
        );
        let persisted = store
            .get_operation_by_id(claimed.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(persisted.state, ProvisioningState::Revoked);
        assert_eq!(persisted.external_id, None);
        assert!(
            persisted
                .error_code
                .as_deref()
                .is_some_and(|code| code.contains("late_issuance")),
            "late issuance must be recorded, got {:?}",
            persisted.error_code
        );
        let revoked = provisioner_probe.revoked_log();
        assert_eq!(revoked.len(), 1, "the late Core key must be revoked");
        assert_eq!(revoked[0].0, account_id);
    }

    #[tokio::test]
    async fn u8_generation_change_midflight_revoked_by_engine() {
        let backend = FakeKeyBackend::new();
        // The provisioner's own gate stays green, so it returns Ready...
        let gate = Arc::new(StaticInferenceKeyAccessGate::active(7));
        let store = InMemoryProvisioningStore::new();
        let account_id = Uuid::now_v7();
        store.set_owner_access_snapshot(OwnerKind::Account, account_id, true, 7);
        // ...but the engine snapshot rotates mid-flight, forcing revocation.
        let hook_store = store.clone();
        backend.on_issue(move || {
            hook_store.set_owner_access_snapshot(OwnerKind::Account, account_id, true, 8);
        });
        let provisioner_probe = backend.clone();
        let provisioner = InferenceKeyProvisioner::new(backend, gate);
        let mut engine = ProvisioningEngine::new(store.clone());
        engine.register_provisioner(Arc::new(provisioner));
        engine
            .enqueue_from_activation(account_id, base_time())
            .await
            .unwrap();
        let claimed = store
            .claim_due_operation(
                ResourceKind::InferenceKey,
                Duration::seconds(DEFAULT_LEASE_DURATION_SECS),
                base_time(),
            )
            .await
            .unwrap()
            .expect("inference_key claimed");

        let outcome = engine
            .execute_claimed_operation(claimed.clone(), base_time())
            .await
            .unwrap();
        assert_eq!(
            outcome,
            WorkerStepOutcome::SkippedRevoked {
                operation_id: claimed.operation_id,
                resource_kind: ResourceKind::InferenceKey,
            }
        );
        let persisted = store
            .get_operation_by_id(claimed.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(persisted.state, ProvisioningState::Revoked);
        assert_eq!(persisted.external_id, None);
        let revoked = provisioner_probe.revoked_log();
        assert_eq!(revoked.len(), 1, "the engine must revoke the late Core key");
        assert_eq!(revoked[0].0, account_id);
    }

    #[tokio::test]
    async fn u8_repair_refuses_missing_or_inactive_account() {
        let gate = Arc::new(StaticInferenceKeyAccessGate::missing());
        let store = InMemoryProvisioningStore::new();
        let provisioner = InferenceKeyProvisioner::new(FakeKeyBackend::new(), gate);
        let account_id = Uuid::now_v7();

        let outcomes = repair_missed_key_issuance(
            store.clone(),
            provisioner,
            &[account_id],
            true,
            base_time(),
        )
        .await
        .unwrap();
        assert_eq!(
            outcomes,
            vec![IssuanceRepairOutcome {
                account_id,
                decision: RepairedIssuance::Refused {
                    reason: IssuanceRepairRefusal::AccountNotActive,
                },
            }]
        );
        assert_eq!(store.total_operations(), 0);
    }

    #[tokio::test]
    async fn u8_reconcile_classifies_all_five_discrepancy_kinds() {
        let account_id = Uuid::now_v7();

        // 1. Missing binding.
        let out =
            classify_account_key_discrepancies(account_id, &[], CoreKeyBinding::Missing, &[], None);
        assert_eq!(
            discrepancy_kinds(&out),
            [KeyDiscrepancyKind::MissingBinding]
        );

        // 2. False ready: local ready row, no Core key.
        let ready = ready_test_op(account_id, INFERENCE_KEY_DEFAULT_SLOT);
        let out = classify_account_key_discrepancies(
            account_id,
            &[ready.clone()],
            CoreKeyBinding::Present {
                budget_micro_usd: 0,
            },
            &[],
            None,
        );
        assert_eq!(discrepancy_kinds(&out), [KeyDiscrepancyKind::FalseReady]);
        assert_eq!(out[0].operation_id, Some(ready.operation_id));

        // 3. Duplicate keys: two active keys, one live (non-ready) operation.
        let pending = inference_test_op(account_id, ProvisioningState::Pending);
        let keys = vec![
            active_key_view(account_id, "key-a"),
            active_key_view(account_id, "key-b"),
        ];
        let out = classify_account_key_discrepancies(
            account_id,
            &[pending],
            CoreKeyBinding::Present {
                budget_micro_usd: 0,
            },
            &keys,
            None,
        );
        assert_eq!(discrepancy_kinds(&out), [KeyDiscrepancyKind::DuplicateKeys]);

        // 4. Orphan key: active key without any local operation.
        let keys = vec![active_key_view(account_id, "key-solo")];
        let out = classify_account_key_discrepancies(
            account_id,
            &[],
            CoreKeyBinding::Present {
                budget_micro_usd: 0,
            },
            &keys,
            None,
        );
        assert_eq!(discrepancy_kinds(&out), [KeyDiscrepancyKind::OrphanKey]);
        assert_eq!(out[0].key_id.as_deref(), Some("key-solo"));

        // 5. Quota mismatch where representable; silence when matching or unknown.
        let out = classify_account_key_discrepancies(
            account_id,
            &[],
            CoreKeyBinding::Present {
                budget_micro_usd: 100,
            },
            &[],
            Some(200),
        );
        assert_eq!(discrepancy_kinds(&out), [KeyDiscrepancyKind::QuotaMismatch]);
        let out = classify_account_key_discrepancies(
            account_id,
            &[],
            CoreKeyBinding::Present {
                budget_micro_usd: 200,
            },
            &[],
            Some(200),
        );
        assert!(out.is_empty());
        let out = classify_account_key_discrepancies(
            account_id,
            &[],
            CoreKeyBinding::Present {
                budget_micro_usd: 100,
            },
            &[],
            None,
        );
        assert!(out.is_empty());

        // Clean account: ready row plus its live key, matching budget.
        let keys = vec![active_key_view(account_id, "key-ok")];
        let out = classify_account_key_discrepancies(
            account_id,
            &[ready],
            CoreKeyBinding::Present {
                budget_micro_usd: 200,
            },
            &keys,
            Some(200),
        );
        assert!(out.is_empty(), "clean account must report nothing: {out:?}");
    }

    #[tokio::test]
    async fn u8_repair_requires_confirmation_and_skips_revoked_or_ambiguous() {
        let gate = Arc::new(StaticInferenceKeyAccessGate::active(0));
        let store = InMemoryProvisioningStore::new();
        let provisioner = InferenceKeyProvisioner::new(FakeKeyBackend::new(), gate);
        let t0 = base_time();

        // No confirmation: refuse before any Core call or row creation.
        let err = repair_missed_key_issuance(
            store.clone(),
            provisioner.clone(),
            &[Uuid::now_v7()],
            false,
            t0,
        )
        .await
        .expect_err("repair without confirmation must fail");
        assert_eq!(
            err.to_string(),
            ProvisioningError::ConfirmationRequired.to_string()
        );
        assert_eq!(store.total_operations(), 0);

        // Revoked operation: excluded.
        let revoked_account = Uuid::now_v7();
        store
            .enqueue_operation(
                OwnerKind::Account,
                revoked_account,
                ResourceKind::InferenceKey,
                INFERENCE_KEY_DEFAULT_SLOT,
                t0,
            )
            .await
            .unwrap();
        store
            .revoke_operation(
                OwnerKind::Account,
                revoked_account,
                ResourceKind::InferenceKey,
                INFERENCE_KEY_DEFAULT_SLOT,
                "user_revoked_key",
                t0,
            )
            .await
            .unwrap();
        let outcomes = repair_missed_key_issuance(
            store.clone(),
            provisioner.clone(),
            &[revoked_account],
            true,
            t0,
        )
        .await
        .unwrap();
        assert_eq!(
            outcomes,
            vec![IssuanceRepairOutcome {
                account_id: revoked_account,
                decision: RepairedIssuance::Refused {
                    reason: IssuanceRepairRefusal::OperationRevoked,
                },
            }]
        );

        // Ambiguous links: duplicate keys, or a key without a ready row.
        let pending = inference_test_op(Uuid::now_v7(), ProvisioningState::Pending);
        assert_eq!(
            plan_issuance_repair(&pending, &["key-a".to_owned(), "key-b".to_owned()], true),
            IssuanceRepairPlan::Refused {
                reason: IssuanceRepairRefusal::AmbiguousLink,
            }
        );
        assert_eq!(
            plan_issuance_repair(&pending, &["key-solo".to_owned()], true),
            IssuanceRepairPlan::Refused {
                reason: IssuanceRepairRefusal::AmbiguousLink,
            }
        );
        assert_eq!(
            plan_issuance_repair(&pending, &[], false),
            IssuanceRepairPlan::Refused {
                reason: IssuanceRepairRefusal::ConfirmationRequired,
            }
        );
    }

    #[tokio::test]
    async fn u8_repair_issues_missing_key_then_reports_already_issued() {
        let gate = Arc::new(StaticInferenceKeyAccessGate::active(0));
        let store = InMemoryProvisioningStore::new();
        let provisioner = InferenceKeyProvisioner::new(FakeKeyBackend::new(), gate);
        let account_id = Uuid::now_v7();
        let t0 = base_time();

        // No local row at all: repair seeds it, issues once, persists ready.
        let outcomes =
            repair_missed_key_issuance(store.clone(), provisioner.clone(), &[account_id], true, t0)
                .await
                .unwrap();
        assert_eq!(outcomes.len(), 1);
        let external_id = match &outcomes[0].decision {
            RepairedIssuance::Issued { external_id } => external_id.clone(),
            other => panic!("expected issuance, got {other:?}"),
        };
        assert!(!external_id.is_empty());
        let op = store
            .get_operation_by_slot(
                OwnerKind::Account,
                account_id,
                ResourceKind::InferenceKey,
                INFERENCE_KEY_DEFAULT_SLOT,
            )
            .await
            .unwrap()
            .expect("repair seeds the missing row");
        assert_eq!(op.state, ProvisioningState::Ready);
        assert_eq!(op.external_id.as_deref(), Some(external_id.as_str()));

        // Second pass: already issued, no duplicate Core call.
        let outcomes = repair_missed_key_issuance(
            store.clone(),
            provisioner.clone(),
            &[account_id],
            true,
            t0 + Duration::seconds(60),
        )
        .await
        .unwrap();
        assert_eq!(
            outcomes,
            vec![IssuanceRepairOutcome {
                account_id,
                decision: RepairedIssuance::AlreadyIssued,
            }]
        );
    }

    #[tokio::test]
    async fn u8_pg_owner_access_snapshot_tracks_status_and_generation() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert active test account");

        let store = PgProvisioningStore::new(pool.clone());
        let snapshot = store
            .owner_access_snapshot(OwnerKind::Account, account_id)
            .await
            .expect("snapshot reads")
            .expect("account row exists");
        assert!(snapshot.active);
        assert_eq!(snapshot.access_generation, 0);

        sqlx::query("UPDATE accounts SET status = 'closed', access_generation = 3 WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("close test account");
        let snapshot = store
            .owner_access_snapshot(OwnerKind::Account, account_id)
            .await
            .expect("snapshot reads")
            .expect("account row exists");
        assert!(!snapshot.active);
        assert_eq!(snapshot.access_generation, 3);

        let missing = store
            .owner_access_snapshot(OwnerKind::Account, Uuid::now_v7())
            .await
            .expect("snapshot reads");
        assert_eq!(missing, None);

        let team = store
            .owner_access_snapshot(OwnerKind::Team, Uuid::now_v7())
            .await
            .expect("snapshot reads");
        assert_eq!(team, None);

        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(&pool)
            .await
            .expect("cleanup test account");
    }

    // ------------------------------------------------------------------
    // ASI-704: real DriveFolderProvisioner, StarterContentProvisioner,
    // and StarterChannelProvisioner invocation + idempotency receipt tests.
    // ------------------------------------------------------------------

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct RecordedReceiptEntry {
        account_id: Uuid,
        resource_kind: ResourceKind,
        slot: String,
        operation_id: Uuid,
        source: String,
        reason: String,
        external_id: String,
    }

    #[derive(Clone, Default)]
    struct InMemoryReceiptRecorder {
        entries: Arc<Mutex<Vec<RecordedReceiptEntry>>>,
    }

    impl InMemoryReceiptRecorder {
        fn entries(&self) -> Vec<RecordedReceiptEntry> {
            self.entries.lock().unwrap().clone()
        }
    }

    #[async_trait::async_trait]
    impl ResourceReceiptRecorder for InMemoryReceiptRecorder {
        async fn find_ready_receipt(
            &self,
            account_id: Uuid,
            resource_kind: ResourceKind,
            slot: &str,
        ) -> Result<Option<String>, String> {
            let guard = self.entries.lock().unwrap();
            Ok(guard
                .iter()
                .rev()
                .find(|entry| {
                    entry.account_id == account_id
                        && entry.resource_kind == resource_kind
                        && entry.slot == slot
                })
                .map(|entry| entry.external_id.clone()))
        }

        async fn record_ready_receipt(
            &self,
            account_id: Uuid,
            resource_kind: ResourceKind,
            slot: &str,
            operation_id: Uuid,
            source: &str,
            reason: &str,
            external_id: &str,
        ) -> Result<(), String> {
            let mut guard = self.entries.lock().unwrap();
            let exists = guard.iter().any(|entry| {
                entry.account_id == account_id
                    && entry.resource_kind == resource_kind
                    && entry.slot == slot
                    && entry.operation_id == operation_id
            });
            if !exists {
                guard.push(RecordedReceiptEntry {
                    account_id,
                    resource_kind,
                    slot: slot.to_owned(),
                    operation_id,
                    source: source.to_owned(),
                    reason: reason.to_owned(),
                    external_id: external_id.to_owned(),
                });
            }
            Ok(())
        }
    }

    #[derive(Clone, Default)]
    struct InMemoryIdentityLookup {
        by_account: Arc<Mutex<HashMap<Uuid, ProvisioningAccountIdentity>>>,
    }

    impl InMemoryIdentityLookup {
        fn insert(&self, identity: ProvisioningAccountIdentity) {
            self.by_account
                .lock()
                .unwrap()
                .insert(identity.account_id, identity);
        }
    }

    #[async_trait::async_trait]
    impl AccountIdentityLookup for InMemoryIdentityLookup {
        async fn resolve_account_identity(
            &self,
            account_id: Uuid,
        ) -> Result<Result<ProvisioningAccountIdentity, &'static str>, String> {
            let guard = self.by_account.lock().unwrap();
            Ok(guard
                .get(&account_id)
                .cloned()
                .ok_or("missing_account_user_link"))
        }
    }

    #[derive(Clone, Default)]
    struct RecordingDriveFolderBackend {
        personal_calls: Arc<Mutex<Vec<(String, String, Uuid)>>>,
        team_calls: Arc<Mutex<Vec<(Uuid, String, Uuid)>>>,
        created_folders: Arc<Mutex<HashMap<(OwnerKind, Uuid, String), Uuid>>>,
        timeout_first_personal: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl DriveFolderBackend for RecordingDriveFolderBackend {
        async fn ensure_personal_folder(
            &self,
            identity: &ProvisioningAccountIdentity,
            slot: &str,
            operation_id: Uuid,
        ) -> Result<Uuid, ProvisioningBackendError> {
            self.personal_calls.lock().unwrap().push((
                identity.rox_user_profile_id.clone(),
                slot.to_owned(),
                operation_id,
            ));
            let folder_uuid =
                deterministic_drive_folder_uuid(OwnerKind::Account, identity.account_id, slot);
            self.created_folders.lock().unwrap().insert(
                (OwnerKind::Account, identity.account_id, slot.to_owned()),
                folder_uuid,
            );
            if self.timeout_first_personal.swap(false, Ordering::SeqCst) {
                return Err(ProvisioningBackendError::TimeoutAfterSend);
            }
            Ok(folder_uuid)
        }

        async fn ensure_team_shared_folder(
            &self,
            team_id: Uuid,
            slot: &str,
            operation_id: Uuid,
        ) -> Result<Uuid, ProvisioningBackendError> {
            self.team_calls
                .lock()
                .unwrap()
                .push((team_id, slot.to_owned(), operation_id));
            let folder_uuid = deterministic_drive_folder_uuid(OwnerKind::Team, team_id, slot);
            self.created_folders
                .lock()
                .unwrap()
                .insert((OwnerKind::Team, team_id, slot.to_owned()), folder_uuid);
            Ok(folder_uuid)
        }

        async fn find_existing_folder(
            &self,
            owner_kind: OwnerKind,
            owner_id: Uuid,
            slot: &str,
        ) -> Result<Option<Uuid>, String> {
            Ok(self
                .created_folders
                .lock()
                .unwrap()
                .get(&(owner_kind, owner_id, slot.to_owned()))
                .copied())
        }
    }

    #[derive(Clone, Default)]
    struct RecordingStarterContentBackend {
        calls: Arc<Mutex<Vec<(String, Uuid)>>>,
        seeded_guides: Arc<Mutex<HashMap<String, String>>>,
        timeout_first: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl StarterContentBackend for RecordingStarterContentBackend {
        async fn initialize_starter_docs_and_tasks(
            &self,
            identity: &ProvisioningAccountIdentity,
            operation_id: Uuid,
        ) -> Result<String, ProvisioningBackendError> {
            self.calls
                .lock()
                .unwrap()
                .push((identity.rox_user_profile_id.clone(), operation_id));
            let guide_id = deterministic_starter_doc_uuid(
                &identity.rox_user_profile_id,
                STARTER_HOW_TO_GUIDE_NAME,
            )
            .to_string();
            self.seeded_guides
                .lock()
                .unwrap()
                .insert(identity.rox_user_profile_id.clone(), guide_id.clone());
            if self.timeout_first.swap(false, Ordering::SeqCst) {
                return Err(ProvisioningBackendError::TimeoutAfterSend);
            }
            Ok(guide_id)
        }

        async fn find_existing_starter_content(
            &self,
            identity: &ProvisioningAccountIdentity,
        ) -> Result<Option<String>, String> {
            Ok(self
                .seeded_guides
                .lock()
                .unwrap()
                .get(&identity.rox_user_profile_id)
                .cloned())
        }
    }

    #[derive(Clone, Default)]
    struct RecordingStarterChannelBackend {
        welcome_calls: Arc<Mutex<Vec<(String, String, Uuid)>>>,
        team_calls: Arc<Mutex<Vec<(Uuid, Uuid)>>>,
        created_account_channels: Arc<Mutex<HashMap<(String, String), Uuid>>>,
        created_team_channels: Arc<Mutex<HashMap<Uuid, Uuid>>>,
        timeout_first_welcome: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl StarterChannelBackend for RecordingStarterChannelBackend {
        async fn ensure_welcome_support_channel(
            &self,
            identity: &ProvisioningAccountIdentity,
            channel_name: &str,
            operation_id: Uuid,
        ) -> Result<Uuid, ProvisioningBackendError> {
            self.welcome_calls.lock().unwrap().push((
                identity.rox_user_profile_id.clone(),
                channel_name.to_owned(),
                operation_id,
            ));
            let channel_uuid = deterministic_starter_channel_uuid(
                OwnerKind::Account,
                identity.account_id,
                "default",
            );
            self.created_account_channels.lock().unwrap().insert(
                (
                    identity.rox_user_profile_id.clone(),
                    channel_name.to_owned(),
                ),
                channel_uuid,
            );
            if self.timeout_first_welcome.swap(false, Ordering::SeqCst) {
                return Err(ProvisioningBackendError::TimeoutAfterSend);
            }
            Ok(channel_uuid)
        }

        async fn ensure_team_general_channel(
            &self,
            team_id: Uuid,
            operation_id: Uuid,
        ) -> Result<Uuid, ProvisioningBackendError> {
            self.team_calls
                .lock()
                .unwrap()
                .push((team_id, operation_id));
            let channel_uuid =
                deterministic_starter_channel_uuid(OwnerKind::Team, team_id, "default");
            self.created_team_channels
                .lock()
                .unwrap()
                .insert(team_id, channel_uuid);
            Ok(channel_uuid)
        }

        async fn find_existing_channel(
            &self,
            owner_kind: OwnerKind,
            owner_id: Uuid,
            account_identity: Option<&ProvisioningAccountIdentity>,
            channel_name: Option<&str>,
        ) -> Result<Option<Uuid>, String> {
            match owner_kind {
                OwnerKind::Account => {
                    let (Some(identity), Some(name)) = (account_identity, channel_name) else {
                        return Ok(None);
                    };
                    Ok(self
                        .created_account_channels
                        .lock()
                        .unwrap()
                        .get(&(identity.rox_user_profile_id.clone(), name.to_owned()))
                        .copied())
                }
                OwnerKind::Team => Ok(self
                    .created_team_channels
                    .lock()
                    .unwrap()
                    .get(&owner_id)
                    .copied()),
            }
        }
    }

    #[tokio::test]
    async fn activation_invokes_real_drive_folder_starter_content_and_starter_channel_with_receipts()
     {
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());

        let account_id = Uuid::now_v7();
        let identities = InMemoryIdentityLookup::default();
        identities.insert(ProvisioningAccountIdentity {
            account_id,
            handle: "newsolo".to_owned(),
            rox_address: "newsolo@rox.one".to_owned(),
            rox_user_profile_id: "macro|newsolo@example.com".to_owned(),
            fusionauth_user_id: Uuid::now_v7().to_string(),
        });
        let receipts = InMemoryReceiptRecorder::default();

        let drive_backend = RecordingDriveFolderBackend::default();
        let content_backend = RecordingStarterContentBackend::default();
        let channel_backend = RecordingStarterChannelBackend::default();

        engine.register_provisioner(StubProvisioner::always_ready(ResourceKind::Mailbox, "mbox"));
        engine.register_provisioner(StubProvisioner::always_ready(ResourceKind::Calendar, "cal"));
        engine.register_provisioner(StubProvisioner::always_ready(
            ResourceKind::InferenceKey,
            "key",
        ));
        engine.register_provisioner(Arc::new(DriveFolderProvisioner::new(
            drive_backend.clone(),
            identities.clone(),
            receipts.clone(),
        )));
        engine.register_provisioner(Arc::new(StarterContentProvisioner::new(
            content_backend.clone(),
            identities.clone(),
            receipts.clone(),
        )));
        engine.register_provisioner(Arc::new(StarterChannelProvisioner::new(
            channel_backend.clone(),
            identities.clone(),
            receipts.clone(),
        )));

        let t0 = base_time();
        let ops = engine
            .enqueue_from_activation(account_id, t0)
            .await
            .expect("enqueue activation slots");
        assert_eq!(ops.len(), 6);

        let outcomes = engine.run_all_due_once(t0).await.expect("run due workers");
        assert_eq!(outcomes.len(), 6);
        for outcome in &outcomes {
            assert!(matches!(outcome, WorkerStepOutcome::Ready { .. }));
        }

        // Prove personal folder, starter docs/tasks, and welcome channel were actually invoked.
        let drive_calls = drive_backend.personal_calls.lock().unwrap().clone();
        assert_eq!(drive_calls.len(), 1);
        assert_eq!(drive_calls[0].0, "macro|newsolo@example.com");
        assert_eq!(drive_calls[0].1, "personal");

        let content_calls = content_backend.calls.lock().unwrap().clone();
        assert_eq!(content_calls.len(), 1);
        assert_eq!(content_calls[0].0, "macro|newsolo@example.com");

        let welcome_calls = channel_backend.welcome_calls.lock().unwrap().clone();
        assert_eq!(welcome_calls.len(), 1);
        assert_eq!(welcome_calls[0].0, "macro|newsolo@example.com");
        assert_eq!(welcome_calls[0].1, "Rox Support x newsolo");

        // Prove clean idempotency receipts were recorded for all three starter resources.
        let recorded = receipts.entries();
        assert_eq!(recorded.len(), 3);
        assert!(recorded.iter().any(|r| {
            r.resource_kind == ResourceKind::DriveFolder
                && r.slot == "personal"
                && r.source == "document_storage_service"
                && r.external_id.starts_with("rox-folder:")
        }));
        assert!(recorded.iter().any(|r| {
            r.resource_kind == ResourceKind::StarterContent
                && r.slot == "default"
                && r.source == "document_storage_service"
                && r.external_id.starts_with("rox-starter-content:")
        }));
        assert!(recorded.iter().any(|r| {
            r.resource_kind == ResourceKind::StarterChannel
                && r.slot == "default"
                && r.source == "channels"
                && r.external_id.starts_with("rox-channel:")
        }));

        // Redelivering activation and running another tick performs zero duplicate invocations.
        engine
            .enqueue_from_activation(account_id, t0 + Duration::seconds(5))
            .await
            .unwrap();
        let repeat_outcomes = engine
            .run_all_due_once(t0 + Duration::seconds(5))
            .await
            .unwrap();
        assert!(repeat_outcomes.is_empty());
        assert_eq!(drive_backend.personal_calls.lock().unwrap().len(), 1);
        assert_eq!(content_backend.calls.lock().unwrap().len(), 1);
        assert_eq!(channel_backend.welcome_calls.lock().unwrap().len(), 1);
        assert_eq!(receipts.entries().len(), 3);
    }

    #[tokio::test]
    async fn starter_provisioners_reconcile_post_send_timeouts_and_provision_team_slots_without_duplicates()
     {
        let store = InMemoryProvisioningStore::new();
        let mut engine = ProvisioningEngine::new(store.clone());

        let account_id = Uuid::now_v7();
        let team_id = Uuid::now_v7();
        let identities = InMemoryIdentityLookup::default();
        identities.insert(ProvisioningAccountIdentity {
            account_id,
            handle: "recoveruser".to_owned(),
            rox_address: "recoveruser@rox.one".to_owned(),
            rox_user_profile_id: "macro|recoveruser@example.com".to_owned(),
            fusionauth_user_id: Uuid::now_v7().to_string(),
        });
        let receipts = InMemoryReceiptRecorder::default();

        let drive_backend = RecordingDriveFolderBackend {
            timeout_first_personal: Arc::new(AtomicBool::new(true)),
            ..Default::default()
        };
        let content_backend = RecordingStarterContentBackend {
            timeout_first: Arc::new(AtomicBool::new(true)),
            ..Default::default()
        };
        let channel_backend = RecordingStarterChannelBackend {
            timeout_first_welcome: Arc::new(AtomicBool::new(true)),
            ..Default::default()
        };

        engine.register_provisioner(StubProvisioner::always_ready(ResourceKind::Mailbox, "mbox"));
        engine.register_provisioner(StubProvisioner::always_ready(ResourceKind::Calendar, "cal"));
        engine.register_provisioner(StubProvisioner::always_ready(
            ResourceKind::InferenceKey,
            "key",
        ));
        engine.register_provisioner(Arc::new(DriveFolderProvisioner::new(
            drive_backend.clone(),
            identities.clone(),
            receipts.clone(),
        )));
        engine.register_provisioner(Arc::new(StarterContentProvisioner::new(
            content_backend.clone(),
            identities.clone(),
            receipts.clone(),
        )));
        engine.register_provisioner(Arc::new(StarterChannelProvisioner::new(
            channel_backend.clone(),
            identities.clone(),
            receipts.clone(),
        )));

        let t0 = base_time();
        engine
            .enqueue_from_activation(account_id, t0)
            .await
            .unwrap();
        engine.enqueue_from_team_created(team_id, t0).await.unwrap();

        // `run_all_due_once` claims one operation per resource kind per round; two rounds cover both account + team.
        let round1 = engine.run_all_due_once(t0).await.unwrap();
        let round2 = engine
            .run_all_due_once(t0 + Duration::seconds(1))
            .await
            .unwrap();
        assert!(!round1.is_empty());
        assert_eq!(round1.len() + round2.len(), 8);

        // Even though the initial personal attempts returned TimeoutAfterSend,
        // `reconcile_by_operation_id` recovered all three without a second create call!
        assert_eq!(drive_backend.personal_calls.lock().unwrap().len(), 1);
        assert_eq!(content_backend.calls.lock().unwrap().len(), 1);
        assert_eq!(channel_backend.welcome_calls.lock().unwrap().len(), 1);
        assert_eq!(drive_backend.team_calls.lock().unwrap().len(), 1);
        assert_eq!(channel_backend.team_calls.lock().unwrap().len(), 1);
        assert_eq!(receipts.entries().len(), 3);
    }
}
