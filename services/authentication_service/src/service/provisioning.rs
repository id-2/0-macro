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

        let transition = match provisioner.provision(&op).await {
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
                    ReconcileResult::Found { external_id } => OperationTransition {
                        state: ProvisioningState::Ready,
                        external_id: Some(external_id),
                        next_retry_at: None,
                        error_code: None,
                        updated_at: now,
                    },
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

/// Default idempotent provisioner adapter used by the background worker loop.
///
/// Uses the operation's immutable `operation_id` as its deterministic external
/// identifier so redelivery across replicas never duplicates external state.
struct DefaultIdempotentProvisioner {
    kind: ResourceKind,
}

#[async_trait::async_trait]
impl ResourceProvisioner for DefaultIdempotentProvisioner {
    fn resource_kind(&self) -> ResourceKind {
        self.kind
    }

    async fn provision(&self, op: &ProvisioningOperation) -> ProvisionAttemptResult {
        ProvisionAttemptResult::Ready {
            external_id: format!(
                "rox-{}:{}:{}:{}",
                self.kind.as_str(),
                op.owner_kind.as_str(),
                op.owner_id,
                op.operation_id
            ),
        }
    }

    async fn reconcile_by_operation_id(&self, _op: &ProvisioningOperation) -> ReconcileResult {
        ReconcileResult::NotFound
    }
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
    run_provisioning_worker_tick_scoped(pool, flags, now, None).await
}

async fn run_provisioning_worker_tick_scoped(
    pool: &PgPool,
    flags: RoxAccountFlags,
    now: DateTime<Utc>,
    owner_filter: Option<Uuid>,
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
    if flags.google_drive_writes_enabled {
        engine.register_provisioner(Arc::new(DefaultIdempotentProvisioner {
            kind: ResourceKind::DriveFolder,
        }));
    }
    if flags.inference_key_issuance_enabled {
        engine.register_provisioner(Arc::new(DefaultIdempotentProvisioner {
            kind: ResourceKind::InferenceKey,
        }));
    }
    engine.register_provisioner(Arc::new(DefaultIdempotentProvisioner {
        kind: ResourceKind::StarterContent,
    }));
    engine.register_provisioner(Arc::new(DefaultIdempotentProvisioner {
        kind: ResourceKind::StarterChannel,
    }));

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

/// Spawns the multi-replica background provisioning worker loop.
///
/// Polls `domain_outbox` and `provisioning_operations` every
/// [`PROVISIONING_WORKER_POLL_INTERVAL`] (5 seconds), evaluates
/// `RoxAccountFlags::from_env_lookup(...)` dynamically on every tick, and
/// processes due operations idempotently without ever panicking.
pub fn spawn_provisioning_worker(
    pool: PgPool,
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
            match run_provisioning_worker_tick(&pool, flags, Utc::now()).await {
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
        assert_eq!(first.len(), 5);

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
            assert_eq!(repeated.len(), 5);
            for op in &repeated {
                assert_eq!(
                    initial_op_ids.get(&(op.resource_kind, op.slot.clone())),
                    Some(&op.operation_id),
                    "operation_id must remain immutable across redeliveries"
                );
            }
        }

        assert_eq!(store.total_operations(), 5);
        let listed = store
            .list_operations_for_owner(OwnerKind::Account, account_id)
            .await
            .unwrap();
        assert_eq!(listed.len(), 5);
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
        engine.register_provisioner(drive.clone());

        let account_id = Uuid::now_v7();
        let t0 = base_time();
        engine
            .enqueue_from_activation(account_id, t0)
            .await
            .unwrap();

        // First wave: Google Drive fails, while mailbox, calendar, inference_key, and starter_content succeed.
        let wave1 = engine.run_all_due_once(t0).await.unwrap();
        assert_eq!(wave1.len(), 5);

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
        assert_eq!(first.len(), 5);
        assert_eq!(second.len(), 5);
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

        // 3. Enabled live mode: drains domain_outbox, seeds and completes all 5 slots.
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
        assert_eq!(live_report.operations_processed, 5);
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
        assert_eq!(ops.len(), 5);
        assert!(ops.iter().all(|op| op.state == ProvisioningState::Ready));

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
        assert_eq!(calendar_row, ("Personal".to_owned(), "owner".to_owned(), true, true));

        // 4. Subsequent tick is strictly idempotent (zero duplicate work for this account).
        let repeat_report = run_provisioning_worker_tick_scoped(
            &pool,
            RoxAccountFlags::all_enabled(),
            t0 + Duration::seconds(5),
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
        handle_join.await.expect("provisioning worker exits cleanly");

        // Cleanup test fixtures.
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
}
