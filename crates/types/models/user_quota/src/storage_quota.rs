//! Domain and PostgreSQL storage quota engine for Rox (RX-09).
//!
//! Enforces exact decimal storage quotas:
//! - Personal account quota `U = 1_000_000_000_000` bytes (1 TB)
//! - Team base quota `B = 10_000_000_000` bytes (10 GB), consumed before contributor capacity
//! - `consented_unused_capacity`: each account may fund at most one Team (`AlreadyFundingAnotherTeam`)
//! - Atomic reservation ledger (`reserve -> commit | release | expire`) keyed by `upload_id`
//! - Non-destructive Team deficit mode (`deficit_bytes > 0`) when a contributor leaves or lowers consent
//! - Shared physical storage pool accounting with staleness / unknown-limit gating.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use utoipa::ToSchema;
use uuid::Uuid;

pub mod pg;
pub use pg::*;

#[cfg(test)]
mod test;

/// Personal account storage quota: exact decimal 1 TB (`U = 1_000_000_000_000` bytes).
pub const PERSONAL_QUOTA_BYTES: i64 = 1_000_000_000_000;

/// Team base storage quota: exact decimal 10 GB (`B = 10_000_000_000` bytes).
pub const TEAM_BASE_QUOTA_BYTES: i64 = 10_000_000_000;

/// Default physical pool identifier in `physical_pool_state`.
pub const DEFAULT_PHYSICAL_POOL_ID: &str = "primary";

/// Default maximum age in seconds before a physical pool observation is treated as stale.
pub const DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS: i64 = 300;

/// Owner kind for storage quota accounting (`storage_accounts.owner_kind`).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum StorageOwnerKind {
    /// Immutable human account (`accounts.id`).
    Account,
    /// User-created Team (`team_id`).
    Team,
}

impl StorageOwnerKind {
    /// Returns the database text representation (`"account"` or `"team"`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Team => "team",
        }
    }

    /// Parses the database text representation into a [`StorageOwnerKind`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "account" => Some(Self::Account),
            "team" => Some(Self::Team),
            _ => None,
        }
    }
}

/// Composite key identifying a personal account or a Team in storage accounting.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
pub struct StorageOwner {
    /// Whether this owner is an `account` or a `team`.
    pub kind: StorageOwnerKind,
    /// Stable UUID (`account_id` or `team_id`).
    pub id: Uuid,
}

impl StorageOwner {
    /// Creates a personal account storage owner.
    pub const fn account(account_id: Uuid) -> Self {
        Self {
            kind: StorageOwnerKind::Account,
            id: account_id,
        }
    }

    /// Creates a Team storage owner.
    pub const fn team(team_id: Uuid) -> Self {
        Self {
            kind: StorageOwnerKind::Team,
            id: team_id,
        }
    }
}

/// Lifecycle state of an upload reservation in `storage_reservations`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReservationState {
    /// Active hold reserving both logical and physical capacity.
    Reserved,
    /// Upload finalized; bytes moved from `reserved_bytes` into `used_bytes`.
    Committed,
    /// Upload cancelled; reserved bytes released back to available capacity.
    Released,
    /// Reservation TTL elapsed; reserved bytes reclaimed back to available capacity.
    Expired,
}

impl ReservationState {
    /// Returns the database text representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::Committed => "committed",
            Self::Released => "released",
            Self::Expired => "expired",
        }
    }

    /// Parses the database text representation into a [`ReservationState`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "reserved" => Some(Self::Reserved),
            "committed" => Some(Self::Committed),
            "released" => Some(Self::Released),
            "expired" => Some(Self::Expired),
            _ => None,
        }
    }
}

/// Persisted storage quota counters for an account or Team (`storage_accounts`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StorageAccountState {
    /// Owner key (`account` or `team` + UUID).
    pub owner: StorageOwner,
    /// Base logical quota in bytes (`U = 1 TB` for Account, `B = 10 GB` for Team).
    pub quota_bytes: i64,
    /// Committed logical bytes currently occupied by live objects.
    pub used_bytes: i64,
    /// Active logical bytes held by in-flight `Reserved` uploads.
    pub reserved_bytes: i64,
    /// Uncovered Team bytes above `B + sum(effective_contributions)` after a member exit or cap cut.
    pub deficit_bytes: i64,
    /// Monotonic optimistic-concurrency version counter.
    pub version: i64,
    /// Timestamp of the last counter update.
    pub updated_at: DateTime<Utc>,
}

/// Account contribution of unused personal capacity to one chosen Team (`team_storage_contributions`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TeamStorageContribution {
    /// Immutable account ID funding the Team (unique across all Teams).
    pub account_id: Uuid,
    /// Team receiving the consented unused capacity.
    pub team_id: Uuid,
    /// Explicit upper bound consented by the account (`0 <= C_i <= U`, default `0`).
    pub consented_cap_bytes: i64,
    /// Portion of `consented_cap_bytes` currently allocated to cover Team usage above `B` (`A_i`).
    pub allocated_bytes: i64,
    /// Monotonic version counter.
    pub version: i64,
    /// Timestamp of the last update.
    pub updated_at: DateTime<Utc>,
}

/// Reservation ledger entry (`storage_reservations`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StorageReservation {
    /// Unique upload identifier governing idempotency and finalization.
    pub upload_id: Uuid,
    /// Storage owner charged for the upload.
    pub owner: StorageOwner,
    /// Logical bytes reserved before upload finalization.
    pub reserved_bytes: i64,
    /// Additional physical ciphertext / framing overhead reserved in the physical pool.
    pub encryption_overhead_bytes: i64,
    /// Actual logical bytes committed upon finalization (`None` while unfinalized or aborted).
    pub actual_bytes: Option<i64>,
    /// Current reservation lifecycle state.
    pub state: ReservationState,
    /// Expiration timestamp after which the reservation may be reclaimed.
    pub expires_at: DateTime<Utc>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

impl StorageReservation {
    /// Total physical bytes held by this reservation (`reserved_bytes + encryption_overhead_bytes`).
    pub fn physical_reserved_bytes(&self) -> Result<i64, StorageQuotaError> {
        self.reserved_bytes
            .checked_add(self.encryption_overhead_bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)
    }
}

/// Shared physical storage pool state (`physical_pool_state`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PhysicalPoolState {
    /// Identifier of the physical storage pool.
    pub pool_id: String,
    /// Optional provider permission identifier used to validate ownership during probes.
    pub expected_owner_permission_id: Option<String>,
    /// Observed physical storage limit in bytes (`None` means unknown).
    pub limit_bytes: Option<i64>,
    /// Observed physical storage usage in bytes (`None` means unknown).
    pub usage_bytes: Option<i64>,
    /// Reserved safety buffer never allocated to writes.
    pub safety_margin_bytes: i64,
    /// Active physical bytes reserved by in-flight uploads not yet reflected in `usage_bytes`.
    pub reserved_bytes: i64,
    /// Timestamp when `limit_bytes` and `usage_bytes` were last observed.
    pub observed_at: DateTime<Utc>,
    /// Maximum allowed observation age in seconds before writes are paused in strict mode.
    pub max_age_secs: i64,
    /// When `true`, unknown limits or stale observations block new writes (`PhysicalPoolUnknownOrStale`).
    pub strict_mode: bool,
}

impl PhysicalPoolState {
    /// Creates a healthy, freshly observed physical pool in strict mode.
    pub fn new_healthy(
        pool_id: impl Into<String>,
        limit_bytes: i64,
        usage_bytes: i64,
        safety_margin_bytes: i64,
        observed_at: DateTime<Utc>,
    ) -> Self {
        Self {
            pool_id: pool_id.into(),
            expected_owner_permission_id: None,
            limit_bytes: Some(limit_bytes),
            usage_bytes: Some(usage_bytes),
            safety_margin_bytes,
            reserved_bytes: 0,
            observed_at,
            max_age_secs: DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS,
            strict_mode: true,
        }
    }

    /// Computes `safe_available = max(0, limit - usage - safety_margin - unreflected_reserved)`.
    ///
    /// In strict mode, returns [`StorageQuotaError::PhysicalPoolUnknownOrStale`] when
    /// `limit_bytes` or `usage_bytes` is unknown or when `observed_at` is older than `max_age_secs`.
    pub fn safe_available(&self, now: DateTime<Utc>) -> Result<i64, StorageQuotaError> {
        let is_stale = now.signed_duration_since(self.observed_at)
            > Duration::seconds(self.max_age_secs.max(0));

        match (self.limit_bytes, self.usage_bytes) {
            (Some(limit), Some(usage)) if !is_stale || !self.strict_mode => {
                let remaining = i128::from(limit)
                    - i128::from(usage)
                    - i128::from(self.safety_margin_bytes)
                    - i128::from(self.reserved_bytes);
                Ok(clamp_non_negative_i64(remaining))
            }
            _ if self.strict_mode => Err(StorageQuotaError::PhysicalPoolUnknownOrStale {
                pool_id: self.pool_id.clone(),
            }),
            _ => Ok(i64::MAX),
        }
    }
}

/// Effective personal quota summary for an account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PersonalQuotaSummary {
    /// Immutable account ID.
    pub account_id: Uuid,
    /// Personal quota `U` in bytes.
    pub quota_bytes: i64,
    /// Personal committed bytes.
    pub used_bytes: i64,
    /// Personal active reserved bytes.
    pub reserved_bytes: i64,
    /// Bytes currently allocated from this account to its funded Team (`A_i`).
    pub allocated_to_team_bytes: i64,
    /// Explicit contribution cap consented by this account (`C_i`, `0` by default).
    pub consented_cap_bytes: i64,
    /// Team currently funded by this account, if any.
    pub funded_team_id: Option<Uuid>,
    /// Remaining personal available bytes: `max(0, U - P_i - A_i)`.
    pub available_bytes: i64,
}

/// Effective Team quota summary including base quota and active contributions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TeamQuotaSummary {
    /// Team UUID.
    pub team_id: Uuid,
    /// Base quota `B = 10 GB` in bytes.
    pub base_quota_bytes: i64,
    /// Total ceiling `B + sum(min(C_i, max(0, U - P_i)))`.
    pub ceiling_bytes: i64,
    /// Team committed logical bytes.
    pub used_bytes: i64,
    /// Team active reserved logical bytes.
    pub reserved_bytes: i64,
    /// Uncovered bytes above ceiling when Team is in deficit mode (`> 0` blocks writes).
    pub deficit_bytes: i64,
    /// Remaining available Team bytes: `max(0, ceiling - used - reserved)` (`0` when in deficit).
    pub available_bytes: i64,
    /// Sum of contributor allocations `sum(A_i)`.
    pub total_contributed_allocated_bytes: i64,
    /// Number of active contributors with `consented_cap_bytes > 0`.
    pub active_contributor_count: usize,
}

/// Result of reconciling `storage_accounts` counters against observed objects and active ledger rows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ReconciliationReport {
    /// Owner reconciled.
    pub owner: StorageOwner,
    /// `storage_accounts.used_bytes`.
    pub accounted_used_bytes: i64,
    /// Sum of observed live object / version sizes.
    pub observed_object_bytes: i64,
    /// `storage_accounts.reserved_bytes`.
    pub accounted_reserved_bytes: i64,
    /// Sum of active `Reserved` rows in `storage_reservations`.
    pub ledger_reserved_bytes: i64,
    /// Signed delta `accounted_used_bytes - observed_object_bytes`.
    pub used_delta_bytes: i64,
    /// Signed delta `accounted_reserved_bytes - ledger_reserved_bytes`.
    pub reserved_delta_bytes: i64,
    /// Sum of `allocated_bytes` across Team contributors (`0` for personal accounts).
    pub contributor_allocated_bytes: i64,
    /// Recorded `deficit_bytes` on the owner (`0` for personal accounts).
    pub deficit_bytes: i64,
    /// Signed delta `(contributor_allocated_bytes + deficit_bytes) - max(0, used + reserved - B)`.
    pub allocation_delta_bytes: i64,
}

impl ReconciliationReport {
    /// Returns `true` when used, reserved, and Team allocation counters all match with zero drift.
    pub fn is_consistent(&self) -> bool {
        self.used_delta_bytes == 0
            && self.reserved_delta_bytes == 0
            && self.allocation_delta_bytes == 0
    }
}

/// Receipt returned after an atomic ownership transfer (`reserve -> commit -> release source`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TransferReceipt {
    /// Upload / transfer identifier used for idempotency.
    pub upload_id: Uuid,
    /// Previous owner whose `used_bytes` were released after commit.
    pub from_owner: StorageOwner,
    /// New owner that received the committed bytes.
    pub to_owner: StorageOwner,
    /// Logical bytes transferred.
    pub transferred_bytes: i64,
    /// Committed reservation record on `to_owner`.
    pub reservation: StorageReservation,
}

/// Outcome returned when an account leaves a Team and withdraws its storage contribution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LeaveTeamOutcome {
    /// Account that left the Team.
    pub account_id: Uuid,
    /// Team that the account left.
    pub team_id: Uuid,
    /// Bytes that were previously allocated (`A_i`) and immediately returned to the departing account.
    pub released_allocated_bytes: i64,
    /// Resulting Team `deficit_bytes` after rebalancing remaining contributors (`> 0` triggers deficit mode).
    pub team_deficit_bytes: i64,
    /// Departing account's restored personal available bytes (`max(0, U - P_i)`).
    pub personal_available_bytes: i64,
}

/// Errors produced by the domain or PostgreSQL storage quota engine.
#[derive(Debug, Error)]
pub enum StorageQuotaError {
    /// Requested account or Team does not exist in `storage_accounts`.
    #[error("storage owner not found: {0:?}")]
    OwnerNotFound(StorageOwner),
    /// Linked login profile does not map to a known `account_id`.
    #[error("profile is not linked to an account: {0}")]
    ProfileNotLinked(String),
    /// Byte count must be strictly positive (or non-negative for actual commit bytes).
    #[error("invalid byte count: {0}")]
    InvalidByteCount(i64),
    /// Encryption overhead must be non-negative.
    #[error("invalid encryption overhead bytes: {0}")]
    InvalidOverheadBytes(i64),
    /// Reservation TTL must be strictly positive.
    #[error("invalid reservation ttl seconds: {0}")]
    InvalidTtlSecs(i64),
    /// Consented contribution cap falls outside `0..=U`.
    #[error("invalid contribution cap {cap_bytes} (allowed 0..={max_bytes})")]
    InvalidContributionCap {
        /// Requested contribution cap.
        cap_bytes: i64,
        /// Maximum allowed cap (`U`).
        max_bytes: i64,
    },
    /// Account already funds a different Team (strict 1-funded-Team-per-account invariant).
    #[error(
        "account {account_id} is already funding team {existing_team_id}; cannot fund {requested_team_id}"
    )]
    AlreadyFundingAnotherTeam {
        /// Account that attempted to fund a second Team.
        account_id: Uuid,
        /// Team currently funded by the account.
        existing_team_id: Uuid,
        /// Second Team that was rejected.
        requested_team_id: Uuid,
    },
    /// Team is in deficit mode (`deficit_bytes > 0`) and rejects write-increasing operations.
    #[error("team {team_id} is in storage deficit ({deficit_bytes} bytes uncovered)")]
    TeamInDeficit {
        /// Team currently in deficit.
        team_id: Uuid,
        /// Uncovered bytes that must be freed or funded before writes resume.
        deficit_bytes: i64,
    },
    /// Logical owner quota is insufficient for the requested bytes.
    #[error(
        "quota exceeded for {owner:?}: requested {requested_bytes}, available {available_bytes}"
    )]
    QuotaExceeded {
        /// Owner whose logical quota was exceeded.
        owner: StorageOwner,
        /// Requested logical bytes.
        requested_bytes: i64,
        /// Available logical bytes.
        available_bytes: i64,
    },
    /// Configured physical pool row does not exist.
    #[error("physical pool not found: {0}")]
    PhysicalPoolNotFound(String),
    /// Physical pool limit/usage is unknown or older than the freshness threshold in strict mode.
    #[error("physical pool {pool_id} limit or usage is unknown or stale")]
    PhysicalPoolUnknownOrStale {
        /// Identifier of the unavailable or stale pool.
        pool_id: String,
    },
    /// Shared physical pool does not have enough safe available capacity.
    #[error(
        "physical pool {pool_id} exhausted: requested {requested_bytes}, available {available_bytes}"
    )]
    PhysicalPoolExhausted {
        /// Identifier of the exhausted pool.
        pool_id: String,
        /// Requested physical bytes including encryption overhead.
        requested_bytes: i64,
        /// Safe available physical bytes.
        available_bytes: i64,
    },
    /// Reservation with the given `upload_id` was not found.
    #[error("storage reservation not found: {0}")]
    ReservationNotFound(Uuid),
    /// `upload_id` was already used with conflicting parameters or already finalized.
    #[error("duplicate upload_id: {0}")]
    DuplicateUploadId(Uuid),
    /// Finalized upload size exceeded the pre-reserved byte budget.
    #[error(
        "actual bytes {actual_bytes} exceed reserved bytes {reserved_bytes} for upload {upload_id}"
    )]
    ActualExceedsReservation {
        /// Upload identifier.
        upload_id: Uuid,
        /// Originally reserved logical bytes.
        reserved_bytes: i64,
        /// Actual bytes reported at commit time.
        actual_bytes: i64,
    },
    /// Reservation is already finalized in a conflicting terminal state.
    #[error("reservation {upload_id} is already finalized in state {state:?}")]
    ReservationAlreadyFinalized {
        /// Upload identifier.
        upload_id: Uuid,
        /// Terminal state already recorded.
        state: ReservationState,
    },
    /// Reservation TTL elapsed before commit.
    #[error("reservation {upload_id} has expired")]
    ReservationExpired {
        /// Upload identifier.
        upload_id: Uuid,
    },
    /// Reservation TTL has not yet elapsed when attempting explicit expiration.
    #[error("reservation {upload_id} has not expired yet (expires at {expires_at})")]
    ReservationNotYetExpired {
        /// Upload identifier.
        upload_id: Uuid,
        /// Expiration timestamp.
        expires_at: DateTime<Utc>,
    },
    /// Attempted to delete or transfer more bytes than currently committed on the owner.
    #[error("insufficient used bytes on {owner:?}: requested {requested_bytes}, used {used_bytes}")]
    InsufficientUsedBytes {
        /// Owner being decremented.
        owner: StorageOwner,
        /// Bytes requested to free/transfer.
        requested_bytes: i64,
        /// Currently committed bytes.
        used_bytes: i64,
    },
    /// Checked integer arithmetic overflowed `i64`.
    #[error("storage quota arithmetic overflow")]
    ArithmeticOverflow,
    /// Unexpected enum value or invariant corruption read from the database.
    #[error("invalid database storage quota state: {0}")]
    InvalidDatabaseState(String),
    /// Underlying PostgreSQL / SQLx error.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Input describing one active Team contributor for deterministic allocation calculation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContributorCapacityInput {
    /// Immutable account ID (used for deterministic `account_id ASC` sorting).
    pub account_id: Uuid,
    /// Personal quota `U` in bytes.
    pub quota_bytes: i64,
    /// Personal committed bytes.
    pub used_bytes: i64,
    /// Personal active reserved bytes.
    pub reserved_bytes: i64,
    /// Consented cap `C_i` (`0 <= C_i <= U`).
    pub consented_cap_bytes: i64,
}

/// Deterministic allocation plan across a Team's active contributors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamAllocationPlan {
    /// Sorted `(account_id, allocated_bytes)` pairs in `account_id ASC` order.
    pub allocations: Vec<(Uuid, i64)>,
    /// Uncovered bytes above `B + sum(effective_contributions)` (`0` in normal mode).
    pub deficit_bytes: i64,
    /// Total Team ceiling `B + sum(min(C_i, max(0, U - P_i)))`.
    pub ceiling_bytes: i64,
}

/// Computes `personal_available(i) = max(0, U - (used + reserved) - A_i)`.
pub fn personal_available_bytes(
    quota_bytes: i64,
    used_bytes: i64,
    reserved_bytes: i64,
    allocated_to_team_bytes: i64,
) -> i64 {
    let remaining = i128::from(quota_bytes)
        - i128::from(used_bytes)
        - i128::from(reserved_bytes)
        - i128::from(allocated_to_team_bytes);
    clamp_non_negative_i64(remaining)
}

/// Computes a member's effective unused capacity offered to their Team: `min(C_i, max(0, U - P_i))`.
pub fn effective_member_contribution_bytes(
    quota_bytes: i64,
    used_bytes: i64,
    reserved_bytes: i64,
    consented_cap_bytes: i64,
) -> i64 {
    let personal_unused =
        (i128::from(quota_bytes) - i128::from(used_bytes) - i128::from(reserved_bytes)).max(0);
    let consented = i128::from(consented_cap_bytes).max(0);
    clamp_non_negative_i64(consented.min(personal_unused))
}

/// Computes `team_ceiling = B + sum(effective_contributions)`.
pub fn team_ceiling_bytes(
    base_quota_bytes: i64,
    contributor_effective_caps: impl IntoIterator<Item = i64>,
) -> i64 {
    let total = contributor_effective_caps
        .into_iter()
        .fold(i128::from(base_quota_bytes).max(0), |acc, cap| {
            acc + i128::from(cap).max(0)
        });
    clamp_non_negative_i64(total)
}

/// Computes `team_available = max(0, team_ceiling - team_used - team_reserved)`.
///
/// Contributor `A_i` allocations are already represented inside `team_used + team_reserved`
/// and are never subtracted a second time.
pub fn team_available_bytes(
    ceiling_bytes: i64,
    team_used_bytes: i64,
    team_reserved_bytes: i64,
) -> i64 {
    let remaining =
        i128::from(ceiling_bytes) - i128::from(team_used_bytes) - i128::from(team_reserved_bytes);
    clamp_non_negative_i64(remaining)
}

/// Computes deterministic contributor allocations (`account_id ASC`), Team ceiling, and deficit.
///
/// Base quota `B` is consumed first; overflow `max(0, team_used + team_reserved - B)` is distributed
/// across contributors in ascending `account_id` order while strictly preserving `P_i + A_i <= U`
/// and `A_i <= C_i`. Any uncovered overflow becomes `deficit_bytes`.
pub fn compute_team_allocation_plan(
    base_quota_bytes: i64,
    team_used_bytes: i64,
    team_reserved_bytes: i64,
    contributors: &[ContributorCapacityInput],
) -> TeamAllocationPlan {
    let mut sorted = contributors.to_vec();
    sorted.sort_by_key(|item| item.account_id);

    let total_team_load = i128::from(team_used_bytes) + i128::from(team_reserved_bytes);
    let mut remaining_overflow = (total_team_load - i128::from(base_quota_bytes)).max(0);
    let mut ceiling = i128::from(base_quota_bytes).max(0);
    let mut allocations = Vec::with_capacity(sorted.len());

    for contributor in sorted {
        let effective_cap = i128::from(effective_member_contribution_bytes(
            contributor.quota_bytes,
            contributor.used_bytes,
            contributor.reserved_bytes,
            contributor.consented_cap_bytes,
        ));
        ceiling += effective_cap;

        let allocated = remaining_overflow.min(effective_cap);
        remaining_overflow -= allocated;
        allocations.push((contributor.account_id, clamp_non_negative_i64(allocated)));
    }

    TeamAllocationPlan {
        allocations,
        deficit_bytes: clamp_non_negative_i64(remaining_overflow),
        ceiling_bytes: clamp_non_negative_i64(ceiling),
    }
}

fn clamp_non_negative_i64(value: i128) -> i64 {
    if value <= 0 {
        0
    } else if value >= i128::from(i64::MAX) {
        i64::MAX
    } else {
        value as i64
    }
}

#[derive(Debug)]
struct EngineState {
    accounts: HashMap<StorageOwner, StorageAccountState>,
    contributions_by_account: BTreeMap<Uuid, TeamStorageContribution>,
    profile_links: HashMap<String, Uuid>,
    reservations: HashMap<Uuid, StorageReservation>,
    physical_pool: PhysicalPoolState,
}

impl EngineState {
    fn team_contributor_inputs(&self, team_id: Uuid) -> Vec<ContributorCapacityInput> {
        self.contributions_by_account
            .values()
            .filter(|contrib| contrib.team_id == team_id)
            .filter_map(|contrib| {
                let account = self
                    .accounts
                    .get(&StorageOwner::account(contrib.account_id))?;
                Some(ContributorCapacityInput {
                    account_id: contrib.account_id,
                    quota_bytes: account.quota_bytes,
                    used_bytes: account.used_bytes,
                    reserved_bytes: account.reserved_bytes,
                    consented_cap_bytes: contrib.consented_cap_bytes,
                })
            })
            .collect()
    }

    fn rebalance_team(
        &mut self,
        team_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<TeamAllocationPlan, StorageQuotaError> {
        let team_owner = StorageOwner::team(team_id);
        let (base_quota, used, reserved) = {
            let team = self
                .accounts
                .get(&team_owner)
                .ok_or(StorageQuotaError::OwnerNotFound(team_owner))?;
            (team.quota_bytes, team.used_bytes, team.reserved_bytes)
        };

        let inputs = self.team_contributor_inputs(team_id);
        let plan = compute_team_allocation_plan(base_quota, used, reserved, &inputs);

        for &(account_id, allocated_bytes) in &plan.allocations {
            if let Some(contrib) = self
                .contributions_by_account
                .get_mut(&account_id)
                .filter(|c| c.allocated_bytes != allocated_bytes)
            {
                contrib.allocated_bytes = allocated_bytes;
                contrib.version += 1;
                contrib.updated_at = now;
            }
        }

        if let Some(team) = self
            .accounts
            .get_mut(&team_owner)
            .filter(|t| t.deficit_bytes != plan.deficit_bytes)
        {
            team.deficit_bytes = plan.deficit_bytes;
            team.version += 1;
            team.updated_at = now;
        }

        Ok(plan)
    }

    fn compute_personal_summary(
        &self,
        account_id: Uuid,
    ) -> Result<PersonalQuotaSummary, StorageQuotaError> {
        let owner = StorageOwner::account(account_id);
        let account = self
            .accounts
            .get(&owner)
            .ok_or(StorageQuotaError::OwnerNotFound(owner))?;
        let contrib = self.contributions_by_account.get(&account_id);
        let allocated = contrib.map_or(0, |c| c.allocated_bytes);
        let consented = contrib.map_or(0, |c| c.consented_cap_bytes);
        let funded_team_id = contrib.map(|c| c.team_id);

        Ok(PersonalQuotaSummary {
            account_id,
            quota_bytes: account.quota_bytes,
            used_bytes: account.used_bytes,
            reserved_bytes: account.reserved_bytes,
            allocated_to_team_bytes: allocated,
            consented_cap_bytes: consented,
            funded_team_id,
            available_bytes: personal_available_bytes(
                account.quota_bytes,
                account.used_bytes,
                account.reserved_bytes,
                allocated,
            ),
        })
    }

    fn compute_team_summary(&self, team_id: Uuid) -> Result<TeamQuotaSummary, StorageQuotaError> {
        let owner = StorageOwner::team(team_id);
        let team = self
            .accounts
            .get(&owner)
            .ok_or(StorageQuotaError::OwnerNotFound(owner))?;
        let inputs = self.team_contributor_inputs(team_id);
        let ceiling = team_ceiling_bytes(
            team.quota_bytes,
            inputs.iter().map(|c| {
                effective_member_contribution_bytes(
                    c.quota_bytes,
                    c.used_bytes,
                    c.reserved_bytes,
                    c.consented_cap_bytes,
                )
            }),
        );
        let total_allocated: i64 = self
            .contributions_by_account
            .values()
            .filter(|c| c.team_id == team_id)
            .map(|c| c.allocated_bytes)
            .sum();
        let active_contributor_count = self
            .contributions_by_account
            .values()
            .filter(|c| c.team_id == team_id && c.consented_cap_bytes > 0)
            .count();

        let available = if team.deficit_bytes > 0 {
            0
        } else {
            team_available_bytes(ceiling, team.used_bytes, team.reserved_bytes)
        };

        Ok(TeamQuotaSummary {
            team_id,
            base_quota_bytes: team.quota_bytes,
            ceiling_bytes: ceiling,
            used_bytes: team.used_bytes,
            reserved_bytes: team.reserved_bytes,
            deficit_bytes: team.deficit_bytes,
            available_bytes: available,
            total_contributed_allocated_bytes: total_allocated,
            active_contributor_count,
        })
    }
}

/// Thread-safe in-memory storage quota engine for atomic domain operations and concurrent tests.
#[derive(Debug)]
pub struct StorageQuotaEngine {
    state: Mutex<EngineState>,
}

impl StorageQuotaEngine {
    /// Creates a new storage quota engine backed by the given shared physical pool state.
    pub fn new(physical_pool: PhysicalPoolState) -> Self {
        Self {
            state: Mutex::new(EngineState {
                accounts: HashMap::new(),
                contributions_by_account: BTreeMap::new(),
                profile_links: HashMap::new(),
                reservations: HashMap::new(),
                physical_pool,
            }),
        }
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, EngineState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers an account with the standard 1 TB personal quota (`PERSONAL_QUOTA_BYTES`).
    pub fn register_account(&self, account_id: Uuid) -> StorageAccountState {
        let now = Utc::now();
        let owner = StorageOwner::account(account_id);
        let mut state = self.lock_state();
        state
            .accounts
            .entry(owner)
            .or_insert_with(|| StorageAccountState {
                owner,
                quota_bytes: PERSONAL_QUOTA_BYTES,
                used_bytes: 0,
                reserved_bytes: 0,
                deficit_bytes: 0,
                version: 1,
                updated_at: now,
            })
            .clone()
    }

    /// Registers an account with a custom non-negative quota.
    pub fn register_account_with_quota(
        &self,
        account_id: Uuid,
        quota_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        if quota_bytes < 0 {
            return Err(StorageQuotaError::InvalidByteCount(quota_bytes));
        }

        let now = Utc::now();
        let owner = StorageOwner::account(account_id);
        let mut state = self.lock_state();
        Ok(state
            .accounts
            .entry(owner)
            .or_insert_with(|| StorageAccountState {
                owner,
                quota_bytes,
                used_bytes: 0,
                reserved_bytes: 0,
                deficit_bytes: 0,
                version: 1,
                updated_at: now,
            })
            .clone())
    }

    /// Registers a Team with the standard 10 GB base quota (`TEAM_BASE_QUOTA_BYTES`).
    pub fn register_team(&self, team_id: Uuid) -> StorageAccountState {
        let now = Utc::now();
        let owner = StorageOwner::team(team_id);
        let mut state = self.lock_state();
        state
            .accounts
            .entry(owner)
            .or_insert_with(|| StorageAccountState {
                owner,
                quota_bytes: TEAM_BASE_QUOTA_BYTES,
                used_bytes: 0,
                reserved_bytes: 0,
                deficit_bytes: 0,
                version: 1,
                updated_at: now,
            })
            .clone()
    }

    /// Links a login profile identifier (e.g. `macro|alice@rox.one`) to an immutable `account_id`.
    pub fn link_profile(
        &self,
        profile_id: impl Into<String>,
        account_id: Uuid,
    ) -> Result<(), StorageQuotaError> {
        let owner = StorageOwner::account(account_id);
        let mut state = self.lock_state();
        if !state.accounts.contains_key(&owner) {
            return Err(StorageQuotaError::OwnerNotFound(owner));
        }
        state.profile_links.insert(profile_id.into(), account_id);
        Ok(())
    }

    /// Sets or updates an account's consented storage contribution to a single Team.
    ///
    /// Enforces `0 <= consented_cap_bytes <= U` and guarantees that one `account_id` can fund
    /// at most one Team (`AlreadyFundingAnotherTeam`). Rebalances Team allocations immediately,
    /// which can resolve a deficit (when adding capacity) or enter deficit mode (when lowering consent).
    pub fn set_contribution(
        &self,
        account_id: Uuid,
        team_id: Uuid,
        consented_cap_bytes: i64,
    ) -> Result<TeamStorageContribution, StorageQuotaError> {
        let now = Utc::now();
        let mut state = self.lock_state();
        let account_owner = StorageOwner::account(account_id);
        let team_owner = StorageOwner::team(team_id);

        let account_quota = state
            .accounts
            .get(&account_owner)
            .ok_or(StorageQuotaError::OwnerNotFound(account_owner))?
            .quota_bytes;

        if !state.accounts.contains_key(&team_owner) {
            return Err(StorageQuotaError::OwnerNotFound(team_owner));
        }

        if consented_cap_bytes < 0 || consented_cap_bytes > account_quota {
            return Err(StorageQuotaError::InvalidContributionCap {
                cap_bytes: consented_cap_bytes,
                max_bytes: account_quota,
            });
        }

        if let Some(existing) = state
            .contributions_by_account
            .get(&account_id)
            .filter(|c| c.team_id != team_id)
        {
            return Err(StorageQuotaError::AlreadyFundingAnotherTeam {
                account_id,
                existing_team_id: existing.team_id,
                requested_team_id: team_id,
            });
        }

        let entry = state
            .contributions_by_account
            .entry(account_id)
            .or_insert_with(|| TeamStorageContribution {
                account_id,
                team_id,
                consented_cap_bytes: 0,
                allocated_bytes: 0,
                version: 0,
                updated_at: now,
            });
        entry.consented_cap_bytes = consented_cap_bytes;
        entry.version += 1;
        entry.updated_at = now;

        state.rebalance_team(team_id, now)?;

        state
            .contributions_by_account
            .get(&account_id)
            .cloned()
            .ok_or(StorageQuotaError::OwnerNotFound(account_owner))
    }

    /// Resolves a linked login profile to its immutable `account_id` and sets its Team contribution.
    ///
    /// Guarantees that linked profiles belonging to the same person still obey the 1-funded-Team limit.
    pub fn set_contribution_for_profile(
        &self,
        profile_id: &str,
        team_id: Uuid,
        consented_cap_bytes: i64,
    ) -> Result<TeamStorageContribution, StorageQuotaError> {
        let account_id = {
            let state = self.lock_state();
            state
                .profile_links
                .get(profile_id)
                .copied()
                .ok_or_else(|| StorageQuotaError::ProfileNotLinked(profile_id.to_owned()))?
        };
        self.set_contribution(account_id, team_id, consented_cap_bytes)
    }

    /// Updates an existing account's consented contribution cap on its funded Team.
    pub fn update_contribution(
        &self,
        account_id: Uuid,
        team_id: Uuid,
        consented_cap_bytes: i64,
    ) -> Result<TeamStorageContribution, StorageQuotaError> {
        self.set_contribution(account_id, team_id, consented_cap_bytes)
    }

    /// Withdraws an account's contribution when leaving a Team.
    ///
    /// Immediately restores the departing account's personal quota (`A_i -> 0`) without deleting
    /// Team data or transferring bytes to the departing member. If remaining contributors cannot cover
    /// `team_used + team_reserved - B`, the Team transitions into non-destructive deficit mode.
    pub fn leave_team(
        &self,
        account_id: Uuid,
        team_id: Uuid,
    ) -> Result<LeaveTeamOutcome, StorageQuotaError> {
        let now = Utc::now();
        let mut state = self.lock_state();
        let account_owner = StorageOwner::account(account_id);
        let team_owner = StorageOwner::team(team_id);

        if !state.accounts.contains_key(&account_owner) {
            return Err(StorageQuotaError::OwnerNotFound(account_owner));
        }
        if !state.accounts.contains_key(&team_owner) {
            return Err(StorageQuotaError::OwnerNotFound(team_owner));
        }

        let released_allocated_bytes = match state.contributions_by_account.get(&account_id) {
            Some(existing) if existing.team_id == team_id => {
                let removed = state.contributions_by_account.remove(&account_id);
                removed.map_or(0, |c| c.allocated_bytes)
            }
            _ => 0,
        };

        let plan = state.rebalance_team(team_id, now)?;
        let personal = state.compute_personal_summary(account_id)?;

        Ok(LeaveTeamOutcome {
            account_id,
            team_id,
            released_allocated_bytes,
            team_deficit_bytes: plan.deficit_bytes,
            personal_available_bytes: personal.available_bytes,
        })
    }

    /// Updates observed physical pool telemetry without double-subtracting active reservations.
    pub fn observe_physical_pool(
        &self,
        limit_bytes: Option<i64>,
        usage_bytes: Option<i64>,
        safety_margin_bytes: i64,
        observed_at: DateTime<Utc>,
    ) {
        let mut state = self.lock_state();
        state.physical_pool.limit_bytes = limit_bytes;
        state.physical_pool.usage_bytes = usage_bytes;
        state.physical_pool.safety_margin_bytes = safety_margin_bytes.max(0);
        state.physical_pool.observed_at = observed_at;
    }

    /// Returns a snapshot of the current shared physical pool state.
    pub fn physical_pool_state(&self) -> PhysicalPoolState {
        self.lock_state().physical_pool.clone()
    }

    /// Returns the effective personal quota summary for an account.
    pub fn personal_summary(
        &self,
        account_id: Uuid,
    ) -> Result<PersonalQuotaSummary, StorageQuotaError> {
        self.lock_state().compute_personal_summary(account_id)
    }

    /// Returns the effective Team quota summary including base quota, ceiling, and deficit.
    pub fn team_summary(&self, team_id: Uuid) -> Result<TeamQuotaSummary, StorageQuotaError> {
        self.lock_state().compute_team_summary(team_id)
    }

    /// Returns a reservation ledger entry by `upload_id`, if present.
    pub fn reservation(&self, upload_id: Uuid) -> Option<StorageReservation> {
        self.lock_state().reservations.get(&upload_id).cloned()
    }

    /// Reserves logical and physical storage bytes for an upload using the current UTC time.
    pub fn reserve_upload(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        bytes: i64,
        encryption_overhead_bytes: i64,
        ttl: Duration,
    ) -> Result<StorageReservation, StorageQuotaError> {
        self.reserve_upload_at(
            owner,
            upload_id,
            bytes,
            encryption_overhead_bytes,
            ttl,
            Utc::now(),
        )
    }

    /// Atomically reserves logical and physical storage bytes for an upload at an explicit timestamp.
    pub fn reserve_upload_at(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        bytes: i64,
        encryption_overhead_bytes: i64,
        ttl: Duration,
        now: DateTime<Utc>,
    ) -> Result<StorageReservation, StorageQuotaError> {
        if bytes <= 0 {
            return Err(StorageQuotaError::InvalidByteCount(bytes));
        }
        if encryption_overhead_bytes < 0 {
            return Err(StorageQuotaError::InvalidOverheadBytes(
                encryption_overhead_bytes,
            ));
        }
        if ttl <= Duration::zero() {
            return Err(StorageQuotaError::InvalidTtlSecs(ttl.num_seconds()));
        }

        let physical_needed = bytes
            .checked_add(encryption_overhead_bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;

        let mut state = self.lock_state();

        if let Some(existing) = state.reservations.get(&upload_id) {
            if existing.state == ReservationState::Reserved
                && existing.owner == owner
                && existing.reserved_bytes == bytes
                && existing.encryption_overhead_bytes == encryption_overhead_bytes
            {
                return Ok(existing.clone());
            }
            return Err(StorageQuotaError::DuplicateUploadId(upload_id));
        }

        // Step 1: Validate logical owner existence, deficit status, and available logical capacity.
        match owner.kind {
            StorageOwnerKind::Account => {
                let summary = state.compute_personal_summary(owner.id)?;
                if bytes > summary.available_bytes {
                    return Err(StorageQuotaError::QuotaExceeded {
                        owner,
                        requested_bytes: bytes,
                        available_bytes: summary.available_bytes,
                    });
                }
            }
            StorageOwnerKind::Team => {
                let summary = state.compute_team_summary(owner.id)?;
                if summary.deficit_bytes > 0 {
                    return Err(StorageQuotaError::TeamInDeficit {
                        team_id: owner.id,
                        deficit_bytes: summary.deficit_bytes,
                    });
                }
                if bytes > summary.available_bytes {
                    return Err(StorageQuotaError::QuotaExceeded {
                        owner,
                        requested_bytes: bytes,
                        available_bytes: summary.available_bytes,
                    });
                }
            }
        }

        // Step 2: Validate shared physical pool freshness and safe available capacity.
        let physical_available = state.physical_pool.safe_available(now)?;
        if physical_needed > physical_available {
            return Err(StorageQuotaError::PhysicalPoolExhausted {
                pool_id: state.physical_pool.pool_id.clone(),
                requested_bytes: physical_needed,
                available_bytes: physical_available,
            });
        }

        // Step 3: Commit logical reservation, contributor allocations, ledger row, and physical reserve.
        let new_reserved = state
            .accounts
            .get(&owner)
            .ok_or(StorageQuotaError::OwnerNotFound(owner))?
            .reserved_bytes
            .checked_add(bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;

        let new_pool_reserved = state
            .physical_pool
            .reserved_bytes
            .checked_add(physical_needed)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;

        if let Some(account) = state.accounts.get_mut(&owner) {
            account.reserved_bytes = new_reserved;
            account.version += 1;
            account.updated_at = now;
        }

        if owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(owner.id, now)?;
        }

        state.physical_pool.reserved_bytes = new_pool_reserved;

        let reservation = StorageReservation {
            upload_id,
            owner,
            reserved_bytes: bytes,
            encryption_overhead_bytes,
            actual_bytes: None,
            state: ReservationState::Reserved,
            expires_at: now + ttl,
            created_at: now,
            updated_at: now,
        };
        state.reservations.insert(upload_id, reservation.clone());

        Ok(reservation)
    }

    /// Finalizes a reserved upload using the current UTC time.
    pub fn commit_upload(
        &self,
        upload_id: Uuid,
        actual_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError> {
        self.commit_upload_at(upload_id, actual_bytes, Utc::now())
    }

    /// Finalizes a reserved upload at an explicit timestamp, validating `0 <= actual_bytes <= reserved_bytes`.
    ///
    /// Repeating `commit_upload_at` with the same `upload_id` and `actual_bytes` is idempotent.
    pub fn commit_upload_at(
        &self,
        upload_id: Uuid,
        actual_bytes: i64,
        now: DateTime<Utc>,
    ) -> Result<StorageReservation, StorageQuotaError> {
        if actual_bytes < 0 {
            return Err(StorageQuotaError::InvalidByteCount(actual_bytes));
        }

        let mut state = self.lock_state();
        let existing = state
            .reservations
            .get(&upload_id)
            .cloned()
            .ok_or(StorageQuotaError::ReservationNotFound(upload_id))?;

        if actual_bytes > existing.reserved_bytes {
            return Err(StorageQuotaError::ActualExceedsReservation {
                upload_id,
                reserved_bytes: existing.reserved_bytes,
                actual_bytes,
            });
        }

        match existing.state {
            ReservationState::Committed => {
                if existing.actual_bytes == Some(actual_bytes) {
                    return Ok(existing);
                }
                return Err(StorageQuotaError::ReservationAlreadyFinalized {
                    upload_id,
                    state: existing.state,
                });
            }
            ReservationState::Released | ReservationState::Expired => {
                return Err(StorageQuotaError::ReservationAlreadyFinalized {
                    upload_id,
                    state: existing.state,
                });
            }
            ReservationState::Reserved => {}
        }

        if now >= existing.expires_at {
            return Err(StorageQuotaError::ReservationExpired { upload_id });
        }

        let physical_reserved = existing.physical_reserved_bytes()?;
        let actual_physical = actual_bytes
            .checked_add(existing.encryption_overhead_bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;

        let owner_state = state
            .accounts
            .get_mut(&existing.owner)
            .ok_or(StorageQuotaError::OwnerNotFound(existing.owner))?;
        owner_state.reserved_bytes = (owner_state.reserved_bytes - existing.reserved_bytes).max(0);
        owner_state.used_bytes = owner_state
            .used_bytes
            .checked_add(actual_bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;
        owner_state.version += 1;
        owner_state.updated_at = now;

        if existing.owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(existing.owner.id, now)?;
        }

        state.physical_pool.reserved_bytes =
            (state.physical_pool.reserved_bytes - physical_reserved).max(0);
        if let Some(usage) = state.physical_pool.usage_bytes {
            state.physical_pool.usage_bytes = Some(
                usage
                    .checked_add(actual_physical)
                    .ok_or(StorageQuotaError::ArithmeticOverflow)?,
            );
        }

        let mut updated = existing;
        updated.actual_bytes = Some(actual_bytes);
        updated.state = ReservationState::Committed;
        updated.updated_at = now;
        state.reservations.insert(upload_id, updated.clone());

        Ok(updated)
    }

    /// Cancels an active reservation and releases its logical and physical bytes.
    pub fn release_upload(&self, upload_id: Uuid) -> Result<StorageReservation, StorageQuotaError> {
        self.release_upload_at(upload_id, Utc::now())
    }

    /// Cancels an active reservation at an explicit timestamp. Idempotent when already `Released`.
    pub fn release_upload_at(
        &self,
        upload_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let mut state = self.lock_state();
        let existing = state
            .reservations
            .get(&upload_id)
            .cloned()
            .ok_or(StorageQuotaError::ReservationNotFound(upload_id))?;

        match existing.state {
            ReservationState::Released => return Ok(existing),
            ReservationState::Committed | ReservationState::Expired => {
                return Err(StorageQuotaError::ReservationAlreadyFinalized {
                    upload_id,
                    state: existing.state,
                });
            }
            ReservationState::Reserved => {}
        }

        let physical_reserved = existing.physical_reserved_bytes()?;
        let owner_state = state
            .accounts
            .get_mut(&existing.owner)
            .ok_or(StorageQuotaError::OwnerNotFound(existing.owner))?;
        owner_state.reserved_bytes = (owner_state.reserved_bytes - existing.reserved_bytes).max(0);
        owner_state.version += 1;
        owner_state.updated_at = now;

        if existing.owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(existing.owner.id, now)?;
        }

        state.physical_pool.reserved_bytes =
            (state.physical_pool.reserved_bytes - physical_reserved).max(0);

        let mut updated = existing;
        updated.state = ReservationState::Released;
        updated.updated_at = now;
        state.reservations.insert(upload_id, updated.clone());

        Ok(updated)
    }

    /// Expires a single reservation once `now >= expires_at`. Idempotent when already `Expired`.
    pub fn expire_upload(
        &self,
        upload_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let mut state = self.lock_state();
        let existing = state
            .reservations
            .get(&upload_id)
            .cloned()
            .ok_or(StorageQuotaError::ReservationNotFound(upload_id))?;

        match existing.state {
            ReservationState::Expired => return Ok(existing),
            ReservationState::Committed | ReservationState::Released => {
                return Err(StorageQuotaError::ReservationAlreadyFinalized {
                    upload_id,
                    state: existing.state,
                });
            }
            ReservationState::Reserved => {}
        }

        if now < existing.expires_at {
            return Err(StorageQuotaError::ReservationNotYetExpired {
                upload_id,
                expires_at: existing.expires_at,
            });
        }

        let physical_reserved = existing.physical_reserved_bytes()?;
        let owner_state = state
            .accounts
            .get_mut(&existing.owner)
            .ok_or(StorageQuotaError::OwnerNotFound(existing.owner))?;
        owner_state.reserved_bytes = (owner_state.reserved_bytes - existing.reserved_bytes).max(0);
        owner_state.version += 1;
        owner_state.updated_at = now;

        if existing.owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(existing.owner.id, now)?;
        }

        state.physical_pool.reserved_bytes =
            (state.physical_pool.reserved_bytes - physical_reserved).max(0);

        let mut updated = existing;
        updated.state = ReservationState::Expired;
        updated.updated_at = now;
        state.reservations.insert(upload_id, updated.clone());

        Ok(updated)
    }

    /// Reclaims all active reservations whose `expires_at <= now`.
    pub fn expire_stale_reservations(&self, now: DateTime<Utc>) -> Vec<StorageReservation> {
        let expired_ids: Vec<Uuid> = {
            let state = self.lock_state();
            state
                .reservations
                .values()
                .filter(|r| r.state == ReservationState::Reserved && now >= r.expires_at)
                .map(|r| r.upload_id)
                .collect()
        };

        let mut expired = Vec::with_capacity(expired_ids.len());
        for upload_id in expired_ids {
            if let Ok(record) = self.expire_upload(upload_id, now) {
                expired.push(record);
            }
        }
        expired
    }

    /// Atomically transfers object ownership: reserve on receiver -> commit -> release source.
    pub fn transfer_ownership(
        &self,
        from_owner: StorageOwner,
        to_owner: StorageOwner,
        object_bytes: i64,
        upload_id: Uuid,
    ) -> Result<TransferReceipt, StorageQuotaError> {
        self.transfer_ownership_at(from_owner, to_owner, object_bytes, upload_id, Utc::now())
    }

    /// Atomically transfers object ownership at an explicit timestamp.
    ///
    /// Executes the reserve-on-receiver -> commit -> release-from-source sequence without
    /// double-counting physical pool usage for objects already resident in the shared pool.
    pub fn transfer_ownership_at(
        &self,
        from_owner: StorageOwner,
        to_owner: StorageOwner,
        object_bytes: i64,
        upload_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<TransferReceipt, StorageQuotaError> {
        if object_bytes <= 0 {
            return Err(StorageQuotaError::InvalidByteCount(object_bytes));
        }

        let mut state = self.lock_state();

        if let Some(existing) = state.reservations.get(&upload_id) {
            if existing.state == ReservationState::Committed
                && existing.owner == to_owner
                && existing.actual_bytes == Some(object_bytes)
            {
                return Ok(TransferReceipt {
                    upload_id,
                    from_owner,
                    to_owner,
                    transferred_bytes: object_bytes,
                    reservation: existing.clone(),
                });
            }
            return Err(StorageQuotaError::DuplicateUploadId(upload_id));
        }

        let source_used = state
            .accounts
            .get(&from_owner)
            .ok_or(StorageQuotaError::OwnerNotFound(from_owner))?
            .used_bytes;
        if source_used < object_bytes {
            return Err(StorageQuotaError::InsufficientUsedBytes {
                owner: from_owner,
                requested_bytes: object_bytes,
                used_bytes: source_used,
            });
        }

        if from_owner == to_owner {
            let reservation = StorageReservation {
                upload_id,
                owner: to_owner,
                reserved_bytes: object_bytes,
                encryption_overhead_bytes: 0,
                actual_bytes: Some(object_bytes),
                state: ReservationState::Committed,
                expires_at: now,
                created_at: now,
                updated_at: now,
            };
            state.reservations.insert(upload_id, reservation.clone());
            return Ok(TransferReceipt {
                upload_id,
                from_owner,
                to_owner,
                transferred_bytes: object_bytes,
                reservation,
            });
        }

        // Step 1: Reserve on receiver (rejects TeamInDeficit or QuotaExceeded before touching source).
        match to_owner.kind {
            StorageOwnerKind::Account => {
                let summary = state.compute_personal_summary(to_owner.id)?;
                if object_bytes > summary.available_bytes {
                    return Err(StorageQuotaError::QuotaExceeded {
                        owner: to_owner,
                        requested_bytes: object_bytes,
                        available_bytes: summary.available_bytes,
                    });
                }
            }
            StorageOwnerKind::Team => {
                let summary = state.compute_team_summary(to_owner.id)?;
                if summary.deficit_bytes > 0 {
                    return Err(StorageQuotaError::TeamInDeficit {
                        team_id: to_owner.id,
                        deficit_bytes: summary.deficit_bytes,
                    });
                }
                if object_bytes > summary.available_bytes {
                    return Err(StorageQuotaError::QuotaExceeded {
                        owner: to_owner,
                        requested_bytes: object_bytes,
                        available_bytes: summary.available_bytes,
                    });
                }
            }
        }

        let target_new_used = state
            .accounts
            .get(&to_owner)
            .ok_or(StorageQuotaError::OwnerNotFound(to_owner))?
            .used_bytes
            .checked_add(object_bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;

        // Step 2: Commit onto receiver.
        if let Some(target) = state.accounts.get_mut(&to_owner) {
            target.used_bytes = target_new_used;
            target.version += 1;
            target.updated_at = now;
        }
        if to_owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(to_owner.id, now)?;
        }

        // Step 3: Release from source (rebalances Team and shrinks deficit if source was in deficit).
        if let Some(source) = state.accounts.get_mut(&from_owner) {
            source.used_bytes -= object_bytes;
            source.version += 1;
            source.updated_at = now;
        }
        if from_owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(from_owner.id, now)?;
        }

        let reservation = StorageReservation {
            upload_id,
            owner: to_owner,
            reserved_bytes: object_bytes,
            encryption_overhead_bytes: 0,
            actual_bytes: Some(object_bytes),
            state: ReservationState::Committed,
            expires_at: now,
            created_at: now,
            updated_at: now,
        };
        state.reservations.insert(upload_id, reservation.clone());

        Ok(TransferReceipt {
            upload_id,
            from_owner,
            to_owner,
            transferred_bytes: object_bytes,
            reservation,
        })
    }

    /// Frees logical and physical bytes after permanent object deletion (e.g. trash purge).
    ///
    /// Always allowed even when a Team is in deficit mode, and automatically pays down
    /// `deficit_bytes` before releasing contributor allocations.
    pub fn delete_object(
        &self,
        owner: StorageOwner,
        object_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        self.delete_object_with_overhead(owner, object_bytes, 0)
    }

    /// Frees logical bytes plus physical encryption overhead after permanent object deletion.
    pub fn delete_object_with_overhead(
        &self,
        owner: StorageOwner,
        object_bytes: i64,
        encryption_overhead_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        if object_bytes <= 0 {
            return Err(StorageQuotaError::InvalidByteCount(object_bytes));
        }
        if encryption_overhead_bytes < 0 {
            return Err(StorageQuotaError::InvalidOverheadBytes(
                encryption_overhead_bytes,
            ));
        }

        let physical_freed = object_bytes
            .checked_add(encryption_overhead_bytes)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;
        let now = Utc::now();
        let mut state = self.lock_state();

        let current_used = state
            .accounts
            .get(&owner)
            .ok_or(StorageQuotaError::OwnerNotFound(owner))?
            .used_bytes;
        if current_used < object_bytes {
            return Err(StorageQuotaError::InsufficientUsedBytes {
                owner,
                requested_bytes: object_bytes,
                used_bytes: current_used,
            });
        }

        if let Some(account) = state.accounts.get_mut(&owner) {
            account.used_bytes -= object_bytes;
            account.version += 1;
            account.updated_at = now;
        }

        if owner.kind == StorageOwnerKind::Team {
            state.rebalance_team(owner.id, now)?;
        }

        if let Some(usage) = state.physical_pool.usage_bytes {
            state.physical_pool.usage_bytes = Some((usage - physical_freed).max(0));
        }

        state
            .accounts
            .get(&owner)
            .cloned()
            .ok_or(StorageQuotaError::OwnerNotFound(owner))
    }

    /// Reconciles `storage_accounts` counters against observed live objects and active reservations.
    pub fn reconcile_owner_usage(
        &self,
        owner: StorageOwner,
        observed_object_bytes: i64,
    ) -> Result<ReconciliationReport, StorageQuotaError> {
        let state = self.lock_state();
        let account = state
            .accounts
            .get(&owner)
            .ok_or(StorageQuotaError::OwnerNotFound(owner))?;

        let ledger_reserved_bytes: i64 = state
            .reservations
            .values()
            .filter(|r| r.owner == owner && r.state == ReservationState::Reserved)
            .map(|r| r.reserved_bytes)
            .sum();

        let (contributor_allocated_bytes, allocation_delta_bytes) = match owner.kind {
            StorageOwnerKind::Account => (0, 0),
            StorageOwnerKind::Team => {
                let allocated: i64 = state
                    .contributions_by_account
                    .values()
                    .filter(|c| c.team_id == owner.id)
                    .map(|c| c.allocated_bytes)
                    .sum();
                let expected_overflow = (i128::from(account.used_bytes)
                    + i128::from(account.reserved_bytes)
                    - i128::from(account.quota_bytes))
                .max(0);
                let actual_coverage = i128::from(allocated) + i128::from(account.deficit_bytes);
                let delta = (actual_coverage - expected_overflow) as i64;
                (allocated, delta)
            }
        };

        Ok(ReconciliationReport {
            owner,
            accounted_used_bytes: account.used_bytes,
            observed_object_bytes,
            accounted_reserved_bytes: account.reserved_bytes,
            ledger_reserved_bytes,
            used_delta_bytes: account.used_bytes - observed_object_bytes,
            reserved_delta_bytes: account.reserved_bytes - ledger_reserved_bytes,
            contributor_allocated_bytes,
            deficit_bytes: account.deficit_bytes,
            allocation_delta_bytes,
        })
    }

    /// Verifies every domain invariant across all accounts, Teams, contributions, reservations, and the physical pool.
    pub fn verify_invariants(&self) -> Result<(), String> {
        let state = self.lock_state();

        for (owner, account) in &state.accounts {
            if account.used_bytes < 0 || account.reserved_bytes < 0 || account.deficit_bytes < 0 {
                return Err(format!("negative counter on owner {owner:?}"));
            }

            let ledger_reserved: i64 = state
                .reservations
                .values()
                .filter(|r| r.owner == *owner && r.state == ReservationState::Reserved)
                .map(|r| r.reserved_bytes)
                .sum();
            if account.reserved_bytes != ledger_reserved {
                return Err(format!(
                    "owner {owner:?} reserved_bytes {} != ledger sum {ledger_reserved}",
                    account.reserved_bytes
                ));
            }

            match owner.kind {
                StorageOwnerKind::Account => {
                    if account.deficit_bytes != 0 {
                        return Err(format!("account {owner:?} has non-zero deficit"));
                    }
                    let allocated = state
                        .contributions_by_account
                        .get(&owner.id)
                        .map_or(0, |c| c.allocated_bytes);
                    let personal_load = i128::from(account.used_bytes)
                        + i128::from(account.reserved_bytes)
                        + i128::from(allocated);
                    if personal_load > i128::from(account.quota_bytes) {
                        return Err(format!(
                            "account {} violated P_i + A_i <= U ({personal_load} > {})",
                            owner.id, account.quota_bytes
                        ));
                    }
                }
                StorageOwnerKind::Team => {
                    let inputs = state.team_contributor_inputs(owner.id);
                    let expected = compute_team_allocation_plan(
                        account.quota_bytes,
                        account.used_bytes,
                        account.reserved_bytes,
                        &inputs,
                    );
                    if account.deficit_bytes != expected.deficit_bytes {
                        return Err(format!(
                            "team {} deficit_bytes {} != expected {}",
                            owner.id, account.deficit_bytes, expected.deficit_bytes
                        ));
                    }
                    let allocated_sum: i128 = state
                        .contributions_by_account
                        .values()
                        .filter(|c| c.team_id == owner.id)
                        .map(|c| i128::from(c.allocated_bytes))
                        .sum();
                    let overflow = (i128::from(account.used_bytes)
                        + i128::from(account.reserved_bytes)
                        - i128::from(account.quota_bytes))
                    .max(0);
                    if allocated_sum + i128::from(account.deficit_bytes) != overflow {
                        return Err(format!(
                            "team {} sum(A_i) + deficit ({} + {}) != overflow ({overflow})",
                            owner.id, allocated_sum, account.deficit_bytes
                        ));
                    }
                }
            }
        }

        for (account_id, contrib) in &state.contributions_by_account {
            if contrib.account_id != *account_id {
                return Err(format!("mismatched contribution key for {account_id}"));
            }
            if contrib.consented_cap_bytes < 0 || contrib.allocated_bytes < 0 {
                return Err(format!("negative contribution values for {account_id}"));
            }
            if contrib.allocated_bytes > contrib.consented_cap_bytes {
                return Err(format!(
                    "account {account_id} allocated_bytes {} > consented_cap_bytes {}",
                    contrib.allocated_bytes, contrib.consented_cap_bytes
                ));
            }
        }

        let expected_pool_reserved: i64 = state
            .reservations
            .values()
            .filter(|r| r.state == ReservationState::Reserved)
            .map(|r| r.reserved_bytes + r.encryption_overhead_bytes)
            .sum();
        if state.physical_pool.reserved_bytes != expected_pool_reserved {
            return Err(format!(
                "physical pool reserved_bytes {} != active reservations sum {expected_pool_reserved}",
                state.physical_pool.reserved_bytes
            ));
        }

        Ok(())
    }
}
