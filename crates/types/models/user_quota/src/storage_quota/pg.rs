//! PostgreSQL storage quota adapter for RX-09.
//!
//! Operates atomically on `storage_accounts`, `team_storage_contributions`,
//! `storage_reservations`, `storage_object_providers`, and `physical_pool_state`
//! while maintaining one global deadlock-free lock order:
//! 1. `storage_accounts` (`owner_kind = 'team'`, ordered by `owner_id ASC`)
//! 2. `storage_accounts` (`owner_kind = 'account'`, ordered by `owner_id ASC`)
//! 3. `team_storage_contributions` (ordered by `account_id ASC`)
//! 4. `storage_reservations` (`upload_id`)
//! 5. `physical_pool_state` (`pool_id`)

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Duration, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool, Row};
use uuid::Uuid;

use super::{
    ContributorCapacityInput, DEFAULT_PHYSICAL_POOL_ID, DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS,
    LeaveTeamOutcome, PERSONAL_QUOTA_BYTES, PersonalQuotaSummary, PhysicalPoolState,
    ReconciliationReport, ReservationState, StorageAccountState, StorageOwner, StorageOwnerKind,
    StorageQuotaError, StorageReservation, TEAM_BASE_QUOTA_BYTES, TeamAllocationPlan,
    TeamQuotaSummary, TeamStorageContribution, TransferReceipt, compute_team_allocation_plan,
    effective_member_contribution_bytes, personal_available_bytes, team_available_bytes,
    team_ceiling_bytes,
};

/// Policy governing how PostgreSQL quota transactions evaluate `physical_pool_state`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PgPhysicalPoolPolicy {
    /// Target `physical_pool_state.pool_id`.
    pub pool_id: String,
    /// Maximum observation age in seconds before strict mode pauses writes.
    pub max_age_secs: i64,
    /// When `true`, unknown limits/usage or stale observations fail with `PhysicalPoolUnknownOrStale`.
    pub strict_mode: bool,
}

impl Default for PgPhysicalPoolPolicy {
    fn default() -> Self {
        Self {
            pool_id: DEFAULT_PHYSICAL_POOL_ID.to_owned(),
            max_age_secs: DEFAULT_PHYSICAL_POOL_MAX_AGE_SECS,
            strict_mode: true,
        }
    }
}

/// Input parameters for [`reserve_upload_in_tx`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReserveUploadInput {
    /// Logical owner charged for the upload (`Account` or `Team`).
    pub owner: StorageOwner,
    /// Unique upload identifier governing idempotency and finalization.
    pub upload_id: Uuid,
    /// Logical bytes to reserve (`> 0`).
    pub bytes: i64,
    /// Additional ciphertext / framing overhead reserved in `physical_pool_state` (`>= 0`).
    pub encryption_overhead_bytes: i64,
    /// Reservation lifetime (`> 0`).
    pub ttl: Duration,
    /// Timestamp used for physical freshness and `expires_at` calculation.
    pub now: DateTime<Utc>,
}

/// Input parameters for [`commit_upload_in_tx`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitUploadInput {
    /// Unique upload identifier being finalized.
    pub upload_id: Uuid,
    /// Actual logical bytes uploaded (`0 <= actual_bytes <= reserved_bytes`).
    pub actual_bytes: i64,
    /// Physical encryption overhead that was originally reserved alongside `reserved_bytes`.
    pub reserved_overhead_bytes: i64,
    /// Actual physical encryption overhead committed alongside `actual_bytes`.
    pub actual_overhead_bytes: i64,
    /// Timestamp checked against `expires_at`.
    pub now: DateTime<Utc>,
}

/// PostgreSQL-backed storage quota store wrapping a [`PgPool`] and [`PgPhysicalPoolPolicy`].
#[derive(Clone, Debug)]
pub struct PgStorageQuotaStore {
    pool: PgPool,
    policy: PgPhysicalPoolPolicy,
}

impl PgStorageQuotaStore {
    /// Creates a new store using the default `"primary"` physical pool in strict mode.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            policy: PgPhysicalPoolPolicy::default(),
        }
    }

    /// Creates a new store with an explicit [`PgPhysicalPoolPolicy`].
    pub fn with_policy(pool: PgPool, policy: PgPhysicalPoolPolicy) -> Self {
        Self { pool, policy }
    }

    /// Returns a reference to the configured physical pool policy.
    pub fn policy(&self) -> &PgPhysicalPoolPolicy {
        &self.policy
    }

    /// Idempotently ensures a personal account row exists with `PERSONAL_QUOTA_BYTES` (1 TB).
    pub async fn ensure_account(
        &self,
        account_id: Uuid,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let state = ensure_storage_account_in_tx(
            &mut tx,
            StorageOwner::account(account_id),
            PERSONAL_QUOTA_BYTES,
        )
        .await?;
        tx.commit().await?;
        Ok(state)
    }

    /// Idempotently ensures a Team row exists with `TEAM_BASE_QUOTA_BYTES` (10 GB).
    pub async fn ensure_team(
        &self,
        team_id: Uuid,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let state = ensure_storage_account_in_tx(
            &mut tx,
            StorageOwner::team(team_id),
            TEAM_BASE_QUOTA_BYTES,
        )
        .await?;
        tx.commit().await?;
        Ok(state)
    }

    /// Upserts observed telemetry into `physical_pool_state`.
    pub async fn upsert_physical_pool(
        &self,
        state: &PhysicalPoolState,
    ) -> Result<PhysicalPoolState, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let updated = upsert_physical_pool_in_tx(&mut tx, state).await?;
        tx.commit().await?;
        Ok(updated)
    }

    /// Sets or updates an account's consented contribution to one Team.
    pub async fn set_contribution(
        &self,
        account_id: Uuid,
        team_id: Uuid,
        consented_cap_bytes: i64,
    ) -> Result<TeamStorageContribution, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let contrib =
            set_contribution_in_tx(&mut tx, account_id, team_id, consented_cap_bytes).await?;
        tx.commit().await?;
        Ok(contrib)
    }

    /// Withdraws an account's contribution when leaving a Team, entering deficit mode if needed.
    pub async fn leave_team(
        &self,
        account_id: Uuid,
        team_id: Uuid,
    ) -> Result<LeaveTeamOutcome, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let outcome = leave_team_in_tx(&mut tx, account_id, team_id).await?;
        tx.commit().await?;
        Ok(outcome)
    }

    /// Atomically reserves logical and physical storage for an upload.
    pub async fn reserve_upload(
        &self,
        owner: StorageOwner,
        upload_id: Uuid,
        bytes: i64,
        encryption_overhead_bytes: i64,
        ttl: Duration,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let input = ReserveUploadInput {
            owner,
            upload_id,
            bytes,
            encryption_overhead_bytes,
            ttl,
            now: Utc::now(),
        };
        let mut tx = self.pool.begin().await?;
        let reservation = reserve_upload_in_tx(&mut tx, &self.policy, &input).await?;
        tx.commit().await?;
        Ok(reservation)
    }

    /// Finalizes a reserved upload after checking `actual_bytes <= reserved_bytes`.
    pub async fn commit_upload(
        &self,
        upload_id: Uuid,
        actual_bytes: i64,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let input = CommitUploadInput {
            upload_id,
            actual_bytes,
            reserved_overhead_bytes: 0,
            actual_overhead_bytes: 0,
            now: Utc::now(),
        };
        let mut tx = self.pool.begin().await?;
        let reservation = commit_upload_in_tx(&mut tx, &self.policy.pool_id, &input).await?;
        tx.commit().await?;
        Ok(reservation)
    }

    /// Cancels an active reservation and releases its reserved bytes.
    pub async fn release_upload(
        &self,
        upload_id: Uuid,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let reservation = release_upload_in_tx(&mut tx, &self.policy.pool_id, upload_id, 0).await?;
        tx.commit().await?;
        Ok(reservation)
    }

    /// Expires an active reservation whose `expires_at <= now`.
    pub async fn expire_upload(
        &self,
        upload_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<StorageReservation, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let reservation =
            expire_upload_in_tx(&mut tx, &self.policy.pool_id, upload_id, 0, now).await?;
        tx.commit().await?;
        Ok(reservation)
    }

    /// Atomically transfers object ownership (`reserve receiver -> commit -> release source`).
    pub async fn transfer_ownership(
        &self,
        from_owner: StorageOwner,
        to_owner: StorageOwner,
        object_bytes: i64,
        upload_id: Uuid,
    ) -> Result<TransferReceipt, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let receipt = transfer_ownership_in_tx(
            &mut tx,
            from_owner,
            to_owner,
            object_bytes,
            upload_id,
            Utc::now(),
        )
        .await?;
        tx.commit().await?;
        Ok(receipt)
    }

    /// Frees logical and physical bytes after permanent object deletion.
    pub async fn delete_object(
        &self,
        owner: StorageOwner,
        object_bytes: i64,
    ) -> Result<StorageAccountState, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let state =
            delete_object_in_tx(&mut tx, &self.policy.pool_id, owner, object_bytes, 0).await?;
        tx.commit().await?;
        Ok(state)
    }

    /// Reconciles `storage_accounts` against `storage_object_providers` and active reservations.
    pub async fn reconcile_owner_usage(
        &self,
        owner: StorageOwner,
    ) -> Result<ReconciliationReport, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let report = reconcile_owner_usage_in_tx(&mut tx, owner).await?;
        tx.commit().await?;
        Ok(report)
    }

    /// Reads the current effective personal quota summary for an account.
    pub async fn personal_summary(
        &self,
        account_id: Uuid,
    ) -> Result<PersonalQuotaSummary, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let summary = personal_summary_in_tx(&mut tx, account_id).await?;
        tx.commit().await?;
        Ok(summary)
    }

    /// Reads the current effective Team quota summary including ceiling and deficit.
    pub async fn team_summary(&self, team_id: Uuid) -> Result<TeamQuotaSummary, StorageQuotaError> {
        let mut tx = self.pool.begin().await?;
        let summary = team_summary_in_tx(&mut tx, team_id).await?;
        tx.commit().await?;
        Ok(summary)
    }
}

/// Idempotently creates a `storage_accounts` row inside the caller's transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn ensure_storage_account_in_tx(
    conn: &mut PgConnection,
    owner: StorageOwner,
    quota_bytes: i64,
) -> Result<StorageAccountState, StorageQuotaError> {
    if quota_bytes < 0 {
        return Err(StorageQuotaError::InvalidByteCount(quota_bytes));
    }

    sqlx::query(
        r#"
        INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
        VALUES ($1, $2, $3)
        ON CONFLICT (owner_kind, owner_id) DO NOTHING
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .bind(quota_bytes)
    .execute(&mut *conn)
    .await?;

    let row = sqlx::query(
        r#"
        SELECT owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        FROM storage_accounts
        WHERE owner_kind = $1 AND owner_id = $2
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .fetch_one(&mut *conn)
    .await?;

    decode_storage_account(&row)
}

/// Upserts observed physical pool metrics inside the caller's transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn upsert_physical_pool_in_tx(
    conn: &mut PgConnection,
    state: &PhysicalPoolState,
) -> Result<PhysicalPoolState, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        INSERT INTO physical_pool_state (
            pool_id,
            expected_owner_permission_id,
            limit_bytes,
            usage_bytes,
            safety_margin_bytes,
            reserved_bytes,
            observed_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (pool_id) DO UPDATE
        SET expected_owner_permission_id = EXCLUDED.expected_owner_permission_id,
            limit_bytes = EXCLUDED.limit_bytes,
            usage_bytes = EXCLUDED.usage_bytes,
            safety_margin_bytes = EXCLUDED.safety_margin_bytes,
            observed_at = EXCLUDED.observed_at
        RETURNING pool_id, expected_owner_permission_id, limit_bytes, usage_bytes,
                  safety_margin_bytes, reserved_bytes, observed_at
        "#,
    )
    .bind(&state.pool_id)
    .bind(&state.expected_owner_permission_id)
    .bind(state.limit_bytes)
    .bind(state.usage_bytes)
    .bind(state.safety_margin_bytes.max(0))
    .bind(state.reserved_bytes.max(0))
    .bind(state.observed_at)
    .fetch_one(&mut *conn)
    .await?;

    decode_physical_pool(&row, state.max_age_secs, state.strict_mode)
}

/// Sets or updates an account's consented contribution to a Team inside a transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn set_contribution_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    team_id: Uuid,
    consented_cap_bytes: i64,
) -> Result<TeamStorageContribution, StorageQuotaError> {
    // 1. Lock Team row first to serialize all contribution changes for this Team.
    let team = lock_storage_account_in_tx(conn, StorageOwner::team(team_id)).await?;

    // Collect existing contributor IDs plus the target account, then lock Accounts in ASC order.
    let mut account_ids: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT account_id
        FROM team_storage_contributions
        WHERE team_id = $1
        ORDER BY account_id ASC
        "#,
    )
    .bind(team_id)
    .fetch_all(&mut *conn)
    .await?;
    if !account_ids.contains(&account_id) {
        account_ids.push(account_id);
        account_ids.sort();
    }

    // 2. Lock Account rows in ascending owner_id order.
    let accounts = lock_account_rows_asc_in_tx(conn, &account_ids).await?;
    let target_account = accounts
        .get(&account_id)
        .ok_or(StorageQuotaError::OwnerNotFound(StorageOwner::account(
            account_id,
        )))?;

    if consented_cap_bytes < 0 || consented_cap_bytes > target_account.quota_bytes {
        return Err(StorageQuotaError::InvalidContributionCap {
            cap_bytes: consented_cap_bytes,
            max_bytes: target_account.quota_bytes,
        });
    }

    // 3. Lock contribution rows for this Team and target account in account_id ASC order.
    let locked_contribs = sqlx::query(
        r#"
        SELECT account_id, team_id, consented_cap_bytes, allocated_bytes, version, updated_at
        FROM team_storage_contributions
        WHERE team_id = $1 OR account_id = $2
        ORDER BY account_id ASC
        FOR UPDATE
        "#,
    )
    .bind(team_id)
    .bind(account_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut contribs_by_account: BTreeMap<Uuid, TeamStorageContribution> = BTreeMap::new();
    for row in &locked_contribs {
        let contrib = decode_contribution(row)?;
        if contrib.account_id == account_id && contrib.team_id != team_id {
            return Err(StorageQuotaError::AlreadyFundingAnotherTeam {
                account_id,
                existing_team_id: contrib.team_id,
                requested_team_id: team_id,
            });
        }
        if contrib.team_id == team_id {
            contribs_by_account.insert(contrib.account_id, contrib);
        }
    }

    // Build deterministic allocation plan using the new cap for `account_id`.
    let mut inputs = Vec::with_capacity(contribs_by_account.len() + 1);
    let mut seen_target = false;
    for (member_id, contrib) in &contribs_by_account {
        if let Some(account) = accounts.get(member_id) {
            let cap = if *member_id == account_id {
                seen_target = true;
                consented_cap_bytes
            } else {
                contrib.consented_cap_bytes
            };
            inputs.push(ContributorCapacityInput {
                account_id: *member_id,
                quota_bytes: account.quota_bytes,
                used_bytes: account.used_bytes,
                reserved_bytes: account.reserved_bytes,
                consented_cap_bytes: cap,
            });
        }
    }
    if !seen_target {
        inputs.push(ContributorCapacityInput {
            account_id,
            quota_bytes: target_account.quota_bytes,
            used_bytes: target_account.used_bytes,
            reserved_bytes: target_account.reserved_bytes,
            consented_cap_bytes,
        });
    }

    let plan = compute_team_allocation_plan(
        team.quota_bytes,
        team.used_bytes,
        team.reserved_bytes,
        &inputs,
    );

    let target_allocated = plan
        .allocations
        .iter()
        .find(|(id, _)| *id == account_id)
        .map_or(0, |(_, allocated)| *allocated);

    // Atomic upsert guarantees `allocated_bytes <= consented_cap_bytes` in a single statement.
    let target_row = sqlx::query(
        r#"
        INSERT INTO team_storage_contributions (
            account_id,
            team_id,
            consented_cap_bytes,
            allocated_bytes,
            version,
            updated_at
        )
        VALUES ($1, $2, $3, $4, 1, NOW())
        ON CONFLICT (account_id) DO UPDATE
        SET consented_cap_bytes = EXCLUDED.consented_cap_bytes,
            allocated_bytes = EXCLUDED.allocated_bytes,
            version = team_storage_contributions.version + 1,
            updated_at = NOW()
        WHERE team_storage_contributions.team_id = EXCLUDED.team_id
        RETURNING account_id, team_id, consented_cap_bytes, allocated_bytes, version, updated_at
        "#,
    )
    .bind(account_id)
    .bind(team_id)
    .bind(consented_cap_bytes)
    .bind(target_allocated)
    .fetch_one(&mut *conn)
    .await?;

    persist_other_allocations_in_tx(conn, &plan, Some(account_id), &contribs_by_account).await?;
    update_team_deficit_in_tx(conn, team_id, plan.deficit_bytes).await?;

    decode_contribution(&target_row)
}

/// Removes an account's contribution to a Team inside a transaction, updating Team deficit if needed.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn leave_team_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    team_id: Uuid,
) -> Result<LeaveTeamOutcome, StorageQuotaError> {
    // 1. Lock Team row first.
    let team = lock_storage_account_in_tx(conn, StorageOwner::team(team_id)).await?;

    let mut account_ids: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT account_id
        FROM team_storage_contributions
        WHERE team_id = $1
        ORDER BY account_id ASC
        "#,
    )
    .bind(team_id)
    .fetch_all(&mut *conn)
    .await?;
    if !account_ids.contains(&account_id) {
        account_ids.push(account_id);
        account_ids.sort();
    }

    // 2. Lock Accounts in ascending order.
    let accounts = lock_account_rows_asc_in_tx(conn, &account_ids).await?;
    let departing_account = accounts
        .get(&account_id)
        .ok_or(StorageQuotaError::OwnerNotFound(StorageOwner::account(
            account_id,
        )))?;

    // 3. Lock Team contributions in account_id ASC order.
    let locked_contribs = lock_team_contributions_asc_in_tx(conn, team_id).await?;

    let released_allocated_bytes = locked_contribs
        .get(&account_id)
        .map_or(0, |c| c.allocated_bytes);

    if locked_contribs.contains_key(&account_id) {
        sqlx::query(
            r#"
            DELETE FROM team_storage_contributions
            WHERE account_id = $1 AND team_id = $2
            "#,
        )
        .bind(account_id)
        .bind(team_id)
        .execute(&mut *conn)
        .await?;
    }

    let remaining_inputs: Vec<ContributorCapacityInput> = locked_contribs
        .values()
        .filter(|c| c.account_id != account_id)
        .filter_map(|c| {
            let acc = accounts.get(&c.account_id)?;
            Some(ContributorCapacityInput {
                account_id: c.account_id,
                quota_bytes: acc.quota_bytes,
                used_bytes: acc.used_bytes,
                reserved_bytes: acc.reserved_bytes,
                consented_cap_bytes: c.consented_cap_bytes,
            })
        })
        .collect();

    let plan = compute_team_allocation_plan(
        team.quota_bytes,
        team.used_bytes,
        team.reserved_bytes,
        &remaining_inputs,
    );

    persist_other_allocations_in_tx(conn, &plan, Some(account_id), &locked_contribs).await?;
    update_team_deficit_in_tx(conn, team_id, plan.deficit_bytes).await?;

    // Departing member's personal available bytes are immediately restored (`A_i = 0`).
    let personal_available = personal_available_bytes(
        departing_account.quota_bytes,
        departing_account.used_bytes,
        departing_account.reserved_bytes,
        0,
    );

    Ok(LeaveTeamOutcome {
        account_id,
        team_id,
        released_allocated_bytes,
        team_deficit_bytes: plan.deficit_bytes,
        personal_available_bytes: personal_available,
    })
}

/// Raises `account_id`'s personal storage to what the owner set for their
/// plan, bought or assigned. Storage already given is never taken back, and
/// without a value from the owner nothing changes.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn raise_personal_quota_to_plan(
    db: impl PgExecutor<'_>,
    account_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE storage_accounts s
        SET quota_bytes = t.storage_quota_bytes, version = s.version + 1, updated_at = now()
        FROM owner_effective_entitlement($1, now()) e
        JOIN owner_plan_terms t
          ON t.tier = CASE e.plan_tier WHEN 'rox_pilot' THEN 'free' ELSE e.plan_tier END
        WHERE s.owner_kind = 'account' AND s.owner_id = $1
          AND s.quota_bytes < t.storage_quota_bytes
        "#,
    )
    .bind(account_id)
    .execute(db)
    .await
    .map(|updated| updated.rows_affected() > 0)
}

/// Atomically reserves logical and physical storage bytes inside a PostgreSQL transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn reserve_upload_in_tx(
    conn: &mut PgConnection,
    policy: &PgPhysicalPoolPolicy,
    input: &ReserveUploadInput,
) -> Result<StorageReservation, StorageQuotaError> {
    if input.bytes <= 0 {
        return Err(StorageQuotaError::InvalidByteCount(input.bytes));
    }
    if input.encryption_overhead_bytes < 0 {
        return Err(StorageQuotaError::InvalidOverheadBytes(
            input.encryption_overhead_bytes,
        ));
    }
    if input.ttl <= Duration::zero() {
        return Err(StorageQuotaError::InvalidTtlSecs(input.ttl.num_seconds()));
    }

    let physical_needed = input
        .bytes
        .checked_add(input.encryption_overhead_bytes)
        .ok_or(StorageQuotaError::ArithmeticOverflow)?;

    match input.owner.kind {
        StorageOwnerKind::Account => {
            // Lock order: storage_accounts(account) -> team_storage_contributions -> storage_reservations -> physical_pool_state.
            raise_personal_quota_to_plan(&mut *conn, input.owner.id).await?;
            let account = lock_storage_account_in_tx(conn, input.owner).await?;
            let contrib = lock_account_contribution_in_tx(conn, input.owner.id).await?;
            let allocated = contrib.map_or(0, |c| c.allocated_bytes);

            if let Some(existing) = lock_reservation_in_tx(conn, input.upload_id).await? {
                return handle_existing_reservation(existing, input);
            }

            let available = personal_available_bytes(
                account.quota_bytes,
                account.used_bytes,
                account.reserved_bytes,
                allocated,
            );
            if input.bytes > available {
                return Err(StorageQuotaError::QuotaExceeded {
                    owner: input.owner,
                    requested_bytes: input.bytes,
                    available_bytes: available,
                });
            }

            let pool = lock_physical_pool_in_tx(conn, policy).await?;
            let physical_available = pool.safe_available(input.now)?;
            if physical_needed > physical_available {
                return Err(StorageQuotaError::PhysicalPoolExhausted {
                    pool_id: pool.pool_id,
                    requested_bytes: physical_needed,
                    available_bytes: physical_available,
                });
            }

            let new_reserved = account
                .reserved_bytes
                .checked_add(input.bytes)
                .ok_or(StorageQuotaError::ArithmeticOverflow)?;

            sqlx::query(
                r#"
                UPDATE storage_accounts
                SET reserved_bytes = $3,
                    version = version + 1,
                    updated_at = $4
                WHERE owner_kind = 'account' AND owner_id = $1 AND version = $2
                "#,
            )
            .bind(input.owner.id)
            .bind(account.version)
            .bind(new_reserved)
            .bind(input.now)
            .execute(&mut *conn)
            .await?;

            increment_physical_reserved_in_tx(conn, &policy.pool_id, physical_needed).await?;
            insert_reservation_in_tx(conn, input).await
        }
        StorageOwnerKind::Team => {
            // Lock order: storage_accounts(team) -> storage_accounts(contributors ASC)
            // -> team_storage_contributions(ASC) -> storage_reservations -> physical_pool_state.
            let team = lock_storage_account_in_tx(conn, input.owner).await?;
            if team.deficit_bytes > 0 {
                return Err(StorageQuotaError::TeamInDeficit {
                    team_id: input.owner.id,
                    deficit_bytes: team.deficit_bytes,
                });
            }

            let contributor_ids: Vec<Uuid> = sqlx::query_scalar(
                r#"
                SELECT account_id
                FROM team_storage_contributions
                WHERE team_id = $1
                ORDER BY account_id ASC
                "#,
            )
            .bind(input.owner.id)
            .fetch_all(&mut *conn)
            .await?;

            let accounts = lock_account_rows_asc_in_tx(conn, &contributor_ids).await?;
            let contribs = lock_team_contributions_asc_in_tx(conn, input.owner.id).await?;

            if let Some(existing) = lock_reservation_in_tx(conn, input.upload_id).await? {
                return handle_existing_reservation(existing, input);
            }

            let inputs = build_contributor_inputs(&contribs, &accounts);
            let current_plan = compute_team_allocation_plan(
                team.quota_bytes,
                team.used_bytes,
                team.reserved_bytes,
                &inputs,
            );
            let available = team_available_bytes(
                current_plan.ceiling_bytes,
                team.used_bytes,
                team.reserved_bytes,
            );
            if input.bytes > available {
                return Err(StorageQuotaError::QuotaExceeded {
                    owner: input.owner,
                    requested_bytes: input.bytes,
                    available_bytes: available,
                });
            }

            let pool = lock_physical_pool_in_tx(conn, policy).await?;
            let physical_available = pool.safe_available(input.now)?;
            if physical_needed > physical_available {
                return Err(StorageQuotaError::PhysicalPoolExhausted {
                    pool_id: pool.pool_id,
                    requested_bytes: physical_needed,
                    available_bytes: physical_available,
                });
            }

            let new_reserved = team
                .reserved_bytes
                .checked_add(input.bytes)
                .ok_or(StorageQuotaError::ArithmeticOverflow)?;
            let next_plan = compute_team_allocation_plan(
                team.quota_bytes,
                team.used_bytes,
                new_reserved,
                &inputs,
            );

            sqlx::query(
                r#"
                UPDATE storage_accounts
                SET reserved_bytes = $3,
                    deficit_bytes = $4,
                    version = version + 1,
                    updated_at = $5
                WHERE owner_kind = 'team' AND owner_id = $1 AND version = $2
                "#,
            )
            .bind(input.owner.id)
            .bind(team.version)
            .bind(new_reserved)
            .bind(next_plan.deficit_bytes)
            .bind(input.now)
            .execute(&mut *conn)
            .await?;

            persist_other_allocations_in_tx(conn, &next_plan, None, &contribs).await?;
            increment_physical_reserved_in_tx(conn, &policy.pool_id, physical_needed).await?;
            insert_reservation_in_tx(conn, input).await
        }
    }
}

/// Finalizes a reserved upload inside a PostgreSQL transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn commit_upload_in_tx(
    conn: &mut PgConnection,
    pool_id: &str,
    input: &CommitUploadInput,
) -> Result<StorageReservation, StorageQuotaError> {
    if input.actual_bytes < 0 {
        return Err(StorageQuotaError::InvalidByteCount(input.actual_bytes));
    }
    if input.reserved_overhead_bytes < 0 {
        return Err(StorageQuotaError::InvalidOverheadBytes(
            input.reserved_overhead_bytes,
        ));
    }
    if input.actual_overhead_bytes < 0 {
        return Err(StorageQuotaError::InvalidOverheadBytes(
            input.actual_overhead_bytes,
        ));
    }

    // Read immutable owner without locking reservation yet so lock hierarchy stays strictly ascending.
    let owner = lookup_reservation_owner_in_tx(conn, input.upload_id).await?;
    let (owner_account, contribs, contributor_accounts) =
        lock_owner_scope_in_tx(conn, owner).await?;
    let existing = lock_reservation_in_tx(conn, input.upload_id)
        .await?
        .ok_or(StorageQuotaError::ReservationNotFound(input.upload_id))?;

    if input.actual_bytes > existing.reserved_bytes {
        return Err(StorageQuotaError::ActualExceedsReservation {
            upload_id: input.upload_id,
            reserved_bytes: existing.reserved_bytes,
            actual_bytes: input.actual_bytes,
        });
    }

    match existing.state {
        ReservationState::Committed => {
            if existing.actual_bytes == Some(input.actual_bytes) {
                return Ok(existing);
            }
            return Err(StorageQuotaError::ReservationAlreadyFinalized {
                upload_id: input.upload_id,
                state: existing.state,
            });
        }
        ReservationState::Released | ReservationState::Expired => {
            return Err(StorageQuotaError::ReservationAlreadyFinalized {
                upload_id: input.upload_id,
                state: existing.state,
            });
        }
        ReservationState::Reserved => {}
    }

    if input.now >= existing.expires_at {
        return Err(StorageQuotaError::ReservationExpired {
            upload_id: input.upload_id,
        });
    }

    let new_reserved = (owner_account.reserved_bytes - existing.reserved_bytes).max(0);
    let new_used = owner_account
        .used_bytes
        .checked_add(input.actual_bytes)
        .ok_or(StorageQuotaError::ArithmeticOverflow)?;

    let new_deficit = if owner.kind == StorageOwnerKind::Team {
        let inputs = build_contributor_inputs(&contribs, &contributor_accounts);
        let plan = compute_team_allocation_plan(
            owner_account.quota_bytes,
            new_used,
            new_reserved,
            &inputs,
        );
        persist_other_allocations_in_tx(conn, &plan, None, &contribs).await?;
        plan.deficit_bytes
    } else {
        0
    };

    sqlx::query(
        r#"
        UPDATE storage_accounts
        SET used_bytes = $3,
            reserved_bytes = $4,
            deficit_bytes = $5,
            version = version + 1,
            updated_at = $6
        WHERE owner_kind = $1 AND owner_id = $2
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .bind(new_used)
    .bind(new_reserved)
    .bind(new_deficit)
    .bind(input.now)
    .execute(&mut *conn)
    .await?;

    let row = sqlx::query(
        r#"
        UPDATE storage_reservations
        SET actual_bytes = $2,
            state = 'committed',
            updated_at = $3
        WHERE upload_id = $1
        RETURNING upload_id, owner_kind, owner_id, reserved_bytes, actual_bytes, state,
                  expires_at, created_at, updated_at
        "#,
    )
    .bind(input.upload_id)
    .bind(input.actual_bytes)
    .bind(input.now)
    .fetch_one(&mut *conn)
    .await?;

    let physical_reserved = existing
        .reserved_bytes
        .checked_add(input.reserved_overhead_bytes)
        .ok_or(StorageQuotaError::ArithmeticOverflow)?;
    let physical_actual = input
        .actual_bytes
        .checked_add(input.actual_overhead_bytes)
        .ok_or(StorageQuotaError::ArithmeticOverflow)?;

    sqlx::query(
        r#"
        UPDATE physical_pool_state
        SET reserved_bytes = GREATEST(0, reserved_bytes - $2),
            usage_bytes = CASE
                WHEN usage_bytes IS NULL THEN NULL
                ELSE usage_bytes + $3
            END
        WHERE pool_id = $1
        "#,
    )
    .bind(pool_id)
    .bind(physical_reserved)
    .bind(physical_actual)
    .execute(&mut *conn)
    .await?;

    decode_reservation(&row, input.reserved_overhead_bytes)
}

/// Releases an active reservation inside a PostgreSQL transaction (idempotent when already `Released`).
pub async fn release_upload_in_tx(
    conn: &mut PgConnection,
    pool_id: &str,
    upload_id: Uuid,
    reserved_overhead_bytes: i64,
) -> Result<StorageReservation, StorageQuotaError> {
    abort_reservation_in_tx(
        conn,
        pool_id,
        upload_id,
        reserved_overhead_bytes,
        ReservationState::Released,
        Utc::now(),
    )
    .await
}

/// Expires an active reservation whose `expires_at <= now` inside a PostgreSQL transaction.
pub async fn expire_upload_in_tx(
    conn: &mut PgConnection,
    pool_id: &str,
    upload_id: Uuid,
    reserved_overhead_bytes: i64,
    now: DateTime<Utc>,
) -> Result<StorageReservation, StorageQuotaError> {
    abort_reservation_in_tx(
        conn,
        pool_id,
        upload_id,
        reserved_overhead_bytes,
        ReservationState::Expired,
        now,
    )
    .await
}

/// Atomically transfers object ownership inside a PostgreSQL transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn transfer_ownership_in_tx(
    conn: &mut PgConnection,
    from_owner: StorageOwner,
    to_owner: StorageOwner,
    object_bytes: i64,
    upload_id: Uuid,
    now: DateTime<Utc>,
) -> Result<TransferReceipt, StorageQuotaError> {
    if object_bytes <= 0 {
        return Err(StorageQuotaError::InvalidByteCount(object_bytes));
    }

    // 1. Lock involved Team storage_accounts in ascending team_id order.
    let mut team_ids: Vec<Uuid> = Vec::new();
    if from_owner.kind == StorageOwnerKind::Team {
        team_ids.push(from_owner.id);
    }
    if to_owner.kind == StorageOwnerKind::Team && !team_ids.contains(&to_owner.id) {
        team_ids.push(to_owner.id);
    }
    team_ids.sort();

    let mut locked_teams: BTreeMap<Uuid, StorageAccountState> = BTreeMap::new();
    for team_id in &team_ids {
        let state = lock_storage_account_in_tx(conn, StorageOwner::team(*team_id)).await?;
        locked_teams.insert(*team_id, state);
    }

    // 2. Collect all involved Account IDs (direct + Team contributors) and lock in ascending order.
    let mut account_id_set: BTreeSet<Uuid> = BTreeSet::new();
    if from_owner.kind == StorageOwnerKind::Account {
        account_id_set.insert(from_owner.id);
    }
    if to_owner.kind == StorageOwnerKind::Account {
        account_id_set.insert(to_owner.id);
    }
    if !team_ids.is_empty() {
        let contrib_ids: Vec<Uuid> = sqlx::query_scalar(
            r#"
            SELECT account_id
            FROM team_storage_contributions
            WHERE team_id = ANY($1)
            ORDER BY account_id ASC
            "#,
        )
        .bind(&team_ids)
        .fetch_all(&mut *conn)
        .await?;
        account_id_set.extend(contrib_ids);
    }

    let account_ids: Vec<Uuid> = account_id_set.into_iter().collect();
    let mut locked_accounts = lock_account_rows_asc_in_tx(conn, &account_ids).await?;

    // 3. Lock involved contributions in account_id ASC order.
    let locked_contribs: BTreeMap<Uuid, TeamStorageContribution> = if account_ids.is_empty() {
        BTreeMap::new()
    } else {
        let rows = sqlx::query(
            r#"
            SELECT account_id, team_id, consented_cap_bytes, allocated_bytes, version, updated_at
            FROM team_storage_contributions
            WHERE account_id = ANY($1)
            ORDER BY account_id ASC
            FOR UPDATE
            "#,
        )
        .bind(&account_ids)
        .fetch_all(&mut *conn)
        .await?;
        let mut map = BTreeMap::new();
        for row in &rows {
            let contrib = decode_contribution(row)?;
            map.insert(contrib.account_id, contrib);
        }
        map
    };

    // 4. Lock reservation row for idempotency check.
    if let Some(existing) = lock_reservation_in_tx(conn, upload_id).await? {
        if existing.state == ReservationState::Committed
            && existing.owner == to_owner
            && existing.actual_bytes == Some(object_bytes)
        {
            return Ok(TransferReceipt {
                upload_id,
                from_owner,
                to_owner,
                transferred_bytes: object_bytes,
                reservation: existing,
            });
        }
        return Err(StorageQuotaError::DuplicateUploadId(upload_id));
    }

    let source_used = match from_owner.kind {
        StorageOwnerKind::Account => {
            locked_accounts
                .get(&from_owner.id)
                .ok_or(StorageQuotaError::OwnerNotFound(from_owner))?
                .used_bytes
        }
        StorageOwnerKind::Team => {
            locked_teams
                .get(&from_owner.id)
                .ok_or(StorageQuotaError::OwnerNotFound(from_owner))?
                .used_bytes
        }
    };
    if source_used < object_bytes {
        return Err(StorageQuotaError::InsufficientUsedBytes {
            owner: from_owner,
            requested_bytes: object_bytes,
            used_bytes: source_used,
        });
    }

    if from_owner != to_owner {
        // Reserve-on-receiver validation first (before touching source).
        match to_owner.kind {
            StorageOwnerKind::Account => {
                let target = locked_accounts
                    .get(&to_owner.id)
                    .ok_or(StorageQuotaError::OwnerNotFound(to_owner))?;
                let allocated = locked_contribs
                    .get(&to_owner.id)
                    .map_or(0, |c| c.allocated_bytes);
                let available = personal_available_bytes(
                    target.quota_bytes,
                    target.used_bytes,
                    target.reserved_bytes,
                    allocated,
                );
                if object_bytes > available {
                    return Err(StorageQuotaError::QuotaExceeded {
                        owner: to_owner,
                        requested_bytes: object_bytes,
                        available_bytes: available,
                    });
                }
            }
            StorageOwnerKind::Team => {
                let target = locked_teams
                    .get(&to_owner.id)
                    .ok_or(StorageQuotaError::OwnerNotFound(to_owner))?;
                if target.deficit_bytes > 0 {
                    return Err(StorageQuotaError::TeamInDeficit {
                        team_id: to_owner.id,
                        deficit_bytes: target.deficit_bytes,
                    });
                }
                let team_contribs = filter_contribs_for_team(&locked_contribs, to_owner.id);
                let inputs = build_contributor_inputs(&team_contribs, &locked_accounts);
                let plan = compute_team_allocation_plan(
                    target.quota_bytes,
                    target.used_bytes,
                    target.reserved_bytes,
                    &inputs,
                );
                let available = team_available_bytes(
                    plan.ceiling_bytes,
                    target.used_bytes,
                    target.reserved_bytes,
                );
                if object_bytes > available {
                    return Err(StorageQuotaError::QuotaExceeded {
                        owner: to_owner,
                        requested_bytes: object_bytes,
                        available_bytes: available,
                    });
                }
            }
        }

        // Apply commit on receiver and release on source in memory, then persist.
        match to_owner.kind {
            StorageOwnerKind::Account => {
                if let Some(target) = locked_accounts.get_mut(&to_owner.id) {
                    target.used_bytes = target
                        .used_bytes
                        .checked_add(object_bytes)
                        .ok_or(StorageQuotaError::ArithmeticOverflow)?;
                }
            }
            StorageOwnerKind::Team => {
                if let Some(target) = locked_teams.get_mut(&to_owner.id) {
                    target.used_bytes = target
                        .used_bytes
                        .checked_add(object_bytes)
                        .ok_or(StorageQuotaError::ArithmeticOverflow)?;
                }
            }
        }
        match from_owner.kind {
            StorageOwnerKind::Account => {
                if let Some(source) = locked_accounts.get_mut(&from_owner.id) {
                    source.used_bytes -= object_bytes;
                }
            }
            StorageOwnerKind::Team => {
                if let Some(source) = locked_teams.get_mut(&from_owner.id) {
                    source.used_bytes -= object_bytes;
                }
            }
        }

        // Persist updated Account rows.
        for owner in [to_owner, from_owner]
            .into_iter()
            .filter(|o| o.kind == StorageOwnerKind::Account)
        {
            if let Some(account) = locked_accounts.get(&owner.id) {
                sqlx::query(
                    r#"
                    UPDATE storage_accounts
                    SET used_bytes = $2,
                        version = version + 1,
                        updated_at = $3
                    WHERE owner_kind = 'account' AND owner_id = $1
                    "#,
                )
                .bind(owner.id)
                .bind(account.used_bytes)
                .bind(now)
                .execute(&mut *conn)
                .await?;
            }
        }

        // Rebalance and persist any involved Teams.
        for team_id in &team_ids {
            if let Some(team) = locked_teams.get(team_id) {
                let team_contribs = filter_contribs_for_team(&locked_contribs, *team_id);
                let inputs = build_contributor_inputs(&team_contribs, &locked_accounts);
                let plan = compute_team_allocation_plan(
                    team.quota_bytes,
                    team.used_bytes,
                    team.reserved_bytes,
                    &inputs,
                );
                sqlx::query(
                    r#"
                    UPDATE storage_accounts
                    SET used_bytes = $2,
                        deficit_bytes = $3,
                        version = version + 1,
                        updated_at = $4
                    WHERE owner_kind = 'team' AND owner_id = $1
                    "#,
                )
                .bind(*team_id)
                .bind(team.used_bytes)
                .bind(plan.deficit_bytes)
                .bind(now)
                .execute(&mut *conn)
                .await?;
                persist_other_allocations_in_tx(conn, &plan, None, &team_contribs).await?;
            }
        }
    }

    let res_row = sqlx::query(
        r#"
        INSERT INTO storage_reservations (
            upload_id,
            owner_kind,
            owner_id,
            reserved_bytes,
            actual_bytes,
            state,
            expires_at,
            created_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $4, 'committed', $5, $5, $5)
        RETURNING upload_id, owner_kind, owner_id, reserved_bytes, actual_bytes, state,
                  expires_at, created_at, updated_at
        "#,
    )
    .bind(upload_id)
    .bind(to_owner.kind.as_str())
    .bind(to_owner.id)
    .bind(object_bytes)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;

    let reservation = decode_reservation(&res_row, 0)?;

    Ok(TransferReceipt {
        upload_id,
        from_owner,
        to_owner,
        transferred_bytes: object_bytes,
        reservation,
    })
}

/// Frees logical and physical bytes after permanent object deletion inside a PostgreSQL transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn delete_object_in_tx(
    conn: &mut PgConnection,
    pool_id: &str,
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

    let (owner_account, contribs, contributor_accounts) =
        lock_owner_scope_in_tx(conn, owner).await?;
    if owner_account.used_bytes < object_bytes {
        return Err(StorageQuotaError::InsufficientUsedBytes {
            owner,
            requested_bytes: object_bytes,
            used_bytes: owner_account.used_bytes,
        });
    }

    let new_used = owner_account.used_bytes - object_bytes;
    let new_deficit = if owner.kind == StorageOwnerKind::Team {
        let inputs = build_contributor_inputs(&contribs, &contributor_accounts);
        let plan = compute_team_allocation_plan(
            owner_account.quota_bytes,
            new_used,
            owner_account.reserved_bytes,
            &inputs,
        );
        persist_other_allocations_in_tx(conn, &plan, None, &contribs).await?;
        plan.deficit_bytes
    } else {
        0
    };

    let updated_row = sqlx::query(
        r#"
        UPDATE storage_accounts
        SET used_bytes = $3,
            deficit_bytes = $4,
            version = version + 1,
            updated_at = $5
        WHERE owner_kind = $1 AND owner_id = $2
        RETURNING owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .bind(new_used)
    .bind(new_deficit)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;

    sqlx::query(
        r#"
        UPDATE physical_pool_state
        SET usage_bytes = CASE
            WHEN usage_bytes IS NULL THEN NULL
            ELSE GREATEST(0, usage_bytes - $2)
        END
        WHERE pool_id = $1
        "#,
    )
    .bind(pool_id)
    .bind(physical_freed)
    .execute(&mut *conn)
    .await?;

    decode_storage_account(&updated_row)
}

/// Reconciles `storage_accounts` counters against `storage_object_providers`, `document_storage_usage` and active reservations.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn reconcile_owner_usage_in_tx(
    conn: &mut PgConnection,
    owner: StorageOwner,
) -> Result<ReconciliationReport, StorageQuotaError> {
    let observed_object_bytes: i64 = sqlx::query_scalar(
        r#"
        SELECT (
            SELECT COALESCE(SUM(size_bytes), 0)
            FROM storage_object_providers
            WHERE owner_kind = $1 AND owner_id = $2
        )::BIGINT + (
            SELECT COALESCE(SUM(size_bytes), 0)
            FROM document_storage_usage
            WHERE $1 = 'account' AND account_id = $2
        )::BIGINT
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .fetch_one(&mut *conn)
    .await?;

    reconcile_owner_usage_with_observed_in_tx(conn, owner, observed_object_bytes).await
}

/// Reconciles `storage_accounts` counters against a caller-supplied observed object byte total.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn reconcile_owner_usage_with_observed_in_tx(
    conn: &mut PgConnection,
    owner: StorageOwner,
    observed_object_bytes: i64,
) -> Result<ReconciliationReport, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        SELECT owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        FROM storage_accounts
        WHERE owner_kind = $1 AND owner_id = $2
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageQuotaError::OwnerNotFound(owner))?;
    let account = decode_storage_account(&row)?;

    let ledger_reserved_bytes: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(reserved_bytes), 0)::BIGINT
        FROM storage_reservations
        WHERE owner_kind = $1 AND owner_id = $2 AND state = 'reserved'
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .fetch_one(&mut *conn)
    .await?;

    let (contributor_allocated_bytes, allocation_delta_bytes) = match owner.kind {
        StorageOwnerKind::Account => (0, 0),
        StorageOwnerKind::Team => {
            let allocated: i64 = sqlx::query_scalar(
                r#"
                SELECT COALESCE(SUM(allocated_bytes), 0)::BIGINT
                FROM team_storage_contributions
                WHERE team_id = $1
                "#,
            )
            .bind(owner.id)
            .fetch_one(&mut *conn)
            .await?;
            let expected_overflow = (i128::from(account.used_bytes)
                + i128::from(account.reserved_bytes)
                - i128::from(account.quota_bytes))
            .max(0);
            let actual_coverage = i128::from(allocated) + i128::from(account.deficit_bytes);
            (allocated, (actual_coverage - expected_overflow) as i64)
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

/// Computes the effective personal quota summary inside a PostgreSQL transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn personal_summary_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<PersonalQuotaSummary, StorageQuotaError> {
    let owner = StorageOwner::account(account_id);
    let row = sqlx::query(
        r#"
        SELECT owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        FROM storage_accounts
        WHERE owner_kind = 'account' AND owner_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageQuotaError::OwnerNotFound(owner))?;
    let account = decode_storage_account(&row)?;

    let contrib_row = sqlx::query(
        r#"
        SELECT account_id, team_id, consented_cap_bytes, allocated_bytes, version, updated_at
        FROM team_storage_contributions
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;

    let contrib = contrib_row.as_ref().map(decode_contribution).transpose()?;
    let allocated = contrib.as_ref().map_or(0, |c| c.allocated_bytes);
    let consented = contrib.as_ref().map_or(0, |c| c.consented_cap_bytes);
    let funded_team_id = contrib.as_ref().map(|c| c.team_id);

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

/// Computes the effective Team quota summary inside a PostgreSQL transaction.
#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
pub async fn team_summary_in_tx(
    conn: &mut PgConnection,
    team_id: Uuid,
) -> Result<TeamQuotaSummary, StorageQuotaError> {
    let owner = StorageOwner::team(team_id);
    let row = sqlx::query(
        r#"
        SELECT owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        FROM storage_accounts
        WHERE owner_kind = 'team' AND owner_id = $1
        "#,
    )
    .bind(team_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageQuotaError::OwnerNotFound(owner))?;
    let team = decode_storage_account(&row)?;

    let rows = sqlx::query(
        r#"
        SELECT c.account_id,
               c.consented_cap_bytes,
               c.allocated_bytes,
               a.quota_bytes,
               a.used_bytes,
               a.reserved_bytes
        FROM team_storage_contributions c
        JOIN storage_accounts a
          ON a.owner_kind = 'account' AND a.owner_id = c.account_id
        WHERE c.team_id = $1
        ORDER BY c.account_id ASC
        "#,
    )
    .bind(team_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut effective_caps = Vec::with_capacity(rows.len());
    let mut total_allocated: i64 = 0;
    let mut active_contributor_count: usize = 0;

    for r in &rows {
        let consented: i64 = r.try_get("consented_cap_bytes")?;
        let allocated: i64 = r.try_get("allocated_bytes")?;
        let quota: i64 = r.try_get("quota_bytes")?;
        let used: i64 = r.try_get("used_bytes")?;
        let reserved: i64 = r.try_get("reserved_bytes")?;

        if consented > 0 {
            active_contributor_count += 1;
        }
        total_allocated = total_allocated
            .checked_add(allocated)
            .ok_or(StorageQuotaError::ArithmeticOverflow)?;
        effective_caps.push(effective_member_contribution_bytes(
            quota, used, reserved, consented,
        ));
    }

    let ceiling = team_ceiling_bytes(team.quota_bytes, effective_caps);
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

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn abort_reservation_in_tx(
    conn: &mut PgConnection,
    pool_id: &str,
    upload_id: Uuid,
    reserved_overhead_bytes: i64,
    target_state: ReservationState,
    now: DateTime<Utc>,
) -> Result<StorageReservation, StorageQuotaError> {
    if reserved_overhead_bytes < 0 {
        return Err(StorageQuotaError::InvalidOverheadBytes(
            reserved_overhead_bytes,
        ));
    }

    let owner = lookup_reservation_owner_in_tx(conn, upload_id).await?;
    let (owner_account, contribs, contributor_accounts) =
        lock_owner_scope_in_tx(conn, owner).await?;
    let existing = lock_reservation_in_tx(conn, upload_id)
        .await?
        .ok_or(StorageQuotaError::ReservationNotFound(upload_id))?;

    if existing.state == target_state {
        return Ok(existing);
    }
    if existing.state != ReservationState::Reserved {
        return Err(StorageQuotaError::ReservationAlreadyFinalized {
            upload_id,
            state: existing.state,
        });
    }
    if target_state == ReservationState::Expired && now < existing.expires_at {
        return Err(StorageQuotaError::ReservationNotYetExpired {
            upload_id,
            expires_at: existing.expires_at,
        });
    }

    let new_reserved = (owner_account.reserved_bytes - existing.reserved_bytes).max(0);
    let new_deficit = if owner.kind == StorageOwnerKind::Team {
        let inputs = build_contributor_inputs(&contribs, &contributor_accounts);
        let plan = compute_team_allocation_plan(
            owner_account.quota_bytes,
            owner_account.used_bytes,
            new_reserved,
            &inputs,
        );
        persist_other_allocations_in_tx(conn, &plan, None, &contribs).await?;
        plan.deficit_bytes
    } else {
        0
    };

    sqlx::query(
        r#"
        UPDATE storage_accounts
        SET reserved_bytes = $3,
            deficit_bytes = $4,
            version = version + 1,
            updated_at = $5
        WHERE owner_kind = $1 AND owner_id = $2
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .bind(new_reserved)
    .bind(new_deficit)
    .bind(now)
    .execute(&mut *conn)
    .await?;

    let row = sqlx::query(
        r#"
        UPDATE storage_reservations
        SET state = $2,
            updated_at = $3
        WHERE upload_id = $1
        RETURNING upload_id, owner_kind, owner_id, reserved_bytes, actual_bytes, state,
                  expires_at, created_at, updated_at
        "#,
    )
    .bind(upload_id)
    .bind(target_state.as_str())
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;

    let physical_reserved = existing
        .reserved_bytes
        .checked_add(reserved_overhead_bytes)
        .ok_or(StorageQuotaError::ArithmeticOverflow)?;

    sqlx::query(
        r#"
        UPDATE physical_pool_state
        SET reserved_bytes = GREATEST(0, reserved_bytes - $2)
        WHERE pool_id = $1
        "#,
    )
    .bind(pool_id)
    .bind(physical_reserved)
    .execute(&mut *conn)
    .await?;

    decode_reservation(&row, reserved_overhead_bytes)
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_owner_scope_in_tx(
    conn: &mut PgConnection,
    owner: StorageOwner,
) -> Result<
    (
        StorageAccountState,
        BTreeMap<Uuid, TeamStorageContribution>,
        BTreeMap<Uuid, StorageAccountState>,
    ),
    StorageQuotaError,
> {
    match owner.kind {
        StorageOwnerKind::Account => {
            let account = lock_storage_account_in_tx(conn, owner).await?;
            let contrib = lock_account_contribution_in_tx(conn, owner.id).await?;
            let mut contribs = BTreeMap::new();
            if let Some(c) = contrib {
                contribs.insert(c.account_id, c);
            }
            Ok((account, contribs, BTreeMap::new()))
        }
        StorageOwnerKind::Team => {
            let team = lock_storage_account_in_tx(conn, owner).await?;
            let contributor_ids: Vec<Uuid> = sqlx::query_scalar(
                r#"
                SELECT account_id
                FROM team_storage_contributions
                WHERE team_id = $1
                ORDER BY account_id ASC
                "#,
            )
            .bind(owner.id)
            .fetch_all(&mut *conn)
            .await?;
            let accounts = lock_account_rows_asc_in_tx(conn, &contributor_ids).await?;
            let contribs = lock_team_contributions_asc_in_tx(conn, owner.id).await?;
            Ok((team, contribs, accounts))
        }
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lookup_reservation_owner_in_tx(
    conn: &mut PgConnection,
    upload_id: Uuid,
) -> Result<StorageOwner, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        SELECT owner_kind, owner_id
        FROM storage_reservations
        WHERE upload_id = $1
        "#,
    )
    .bind(upload_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageQuotaError::ReservationNotFound(upload_id))?;

    let kind_str: String = row.try_get("owner_kind")?;
    let kind = StorageOwnerKind::parse(&kind_str)
        .ok_or_else(|| StorageQuotaError::InvalidDatabaseState(format!("owner_kind={kind_str}")))?;
    let id: Uuid = row.try_get("owner_id")?;
    Ok(StorageOwner { kind, id })
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_storage_account_in_tx(
    conn: &mut PgConnection,
    owner: StorageOwner,
) -> Result<StorageAccountState, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        SELECT owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        FROM storage_accounts
        WHERE owner_kind = $1 AND owner_id = $2
        FOR UPDATE
        "#,
    )
    .bind(owner.kind.as_str())
    .bind(owner.id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageQuotaError::OwnerNotFound(owner))?;

    decode_storage_account(&row)
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_account_rows_asc_in_tx(
    conn: &mut PgConnection,
    account_ids: &[Uuid],
) -> Result<BTreeMap<Uuid, StorageAccountState>, StorageQuotaError> {
    if account_ids.is_empty() {
        return Ok(BTreeMap::new());
    }

    let rows = sqlx::query(
        r#"
        SELECT owner_kind, owner_id, quota_bytes, used_bytes, reserved_bytes, deficit_bytes, version, updated_at
        FROM storage_accounts
        WHERE owner_kind = 'account' AND owner_id = ANY($1)
        ORDER BY owner_id ASC
        FOR UPDATE
        "#,
    )
    .bind(account_ids)
    .fetch_all(&mut *conn)
    .await?;

    let mut map = BTreeMap::new();
    for row in &rows {
        let acc = decode_storage_account(row)?;
        map.insert(acc.owner.id, acc);
    }
    Ok(map)
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_account_contribution_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Option<TeamStorageContribution>, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        SELECT account_id, team_id, consented_cap_bytes, allocated_bytes, version, updated_at
        FROM team_storage_contributions
        WHERE account_id = $1
        FOR UPDATE
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;

    row.as_ref().map(decode_contribution).transpose()
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_team_contributions_asc_in_tx(
    conn: &mut PgConnection,
    team_id: Uuid,
) -> Result<BTreeMap<Uuid, TeamStorageContribution>, StorageQuotaError> {
    let rows = sqlx::query(
        r#"
        SELECT account_id, team_id, consented_cap_bytes, allocated_bytes, version, updated_at
        FROM team_storage_contributions
        WHERE team_id = $1
        ORDER BY account_id ASC
        FOR UPDATE
        "#,
    )
    .bind(team_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut map = BTreeMap::new();
    for row in &rows {
        let contrib = decode_contribution(row)?;
        map.insert(contrib.account_id, contrib);
    }
    Ok(map)
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_reservation_in_tx(
    conn: &mut PgConnection,
    upload_id: Uuid,
) -> Result<Option<StorageReservation>, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        SELECT upload_id, owner_kind, owner_id, reserved_bytes, actual_bytes, state,
               expires_at, created_at, updated_at
        FROM storage_reservations
        WHERE upload_id = $1
        FOR UPDATE
        "#,
    )
    .bind(upload_id)
    .fetch_optional(&mut *conn)
    .await?;

    row.as_ref().map(|r| decode_reservation(r, 0)).transpose()
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn lock_physical_pool_in_tx(
    conn: &mut PgConnection,
    policy: &PgPhysicalPoolPolicy,
) -> Result<PhysicalPoolState, StorageQuotaError> {
    let row = sqlx::query(
        r#"
        SELECT pool_id, expected_owner_permission_id, limit_bytes, usage_bytes,
               safety_margin_bytes, reserved_bytes, observed_at
        FROM physical_pool_state
        WHERE pool_id = $1
        FOR UPDATE
        "#,
    )
    .bind(&policy.pool_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| StorageQuotaError::PhysicalPoolNotFound(policy.pool_id.clone()))?;

    decode_physical_pool(&row, policy.max_age_secs, policy.strict_mode)
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn insert_reservation_in_tx(
    conn: &mut PgConnection,
    input: &ReserveUploadInput,
) -> Result<StorageReservation, StorageQuotaError> {
    let expires_at = input.now + input.ttl;
    let row = sqlx::query(
        r#"
        INSERT INTO storage_reservations (
            upload_id,
            owner_kind,
            owner_id,
            reserved_bytes,
            actual_bytes,
            state,
            expires_at,
            created_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, NULL, 'reserved', $5, $6, $6)
        RETURNING upload_id, owner_kind, owner_id, reserved_bytes, actual_bytes, state,
                  expires_at, created_at, updated_at
        "#,
    )
    .bind(input.upload_id)
    .bind(input.owner.kind.as_str())
    .bind(input.owner.id)
    .bind(input.bytes)
    .bind(expires_at)
    .bind(input.now)
    .fetch_one(&mut *conn)
    .await?;

    decode_reservation(&row, input.encryption_overhead_bytes)
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn increment_physical_reserved_in_tx(
    conn: &mut PgConnection,
    pool_id: &str,
    physical_needed: i64,
) -> Result<(), StorageQuotaError> {
    sqlx::query(
        r#"
        UPDATE physical_pool_state
        SET reserved_bytes = reserved_bytes + $2
        WHERE pool_id = $1
        "#,
    )
    .bind(pool_id)
    .bind(physical_needed)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn persist_other_allocations_in_tx(
    conn: &mut PgConnection,
    plan: &TeamAllocationPlan,
    skip_account_id: Option<Uuid>,
    existing: &BTreeMap<Uuid, TeamStorageContribution>,
) -> Result<(), StorageQuotaError> {
    for &(account_id, allocated_bytes) in &plan.allocations {
        if skip_account_id == Some(account_id) {
            continue;
        }
        let unchanged = existing
            .get(&account_id)
            .is_some_and(|c| c.allocated_bytes == allocated_bytes);
        if unchanged {
            continue;
        }

        sqlx::query(
            r#"
            UPDATE team_storage_contributions
            SET allocated_bytes = $2,
                version = version + 1,
                updated_at = NOW()
            WHERE account_id = $1
            "#,
        )
        .bind(account_id)
        .bind(allocated_bytes)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "RX-09 storage tables are not yet in the offline .sqlx cache"
)]
async fn update_team_deficit_in_tx(
    conn: &mut PgConnection,
    team_id: Uuid,
    deficit_bytes: i64,
) -> Result<(), StorageQuotaError> {
    sqlx::query(
        r#"
        UPDATE storage_accounts
        SET deficit_bytes = $2,
            version = version + 1,
            updated_at = NOW()
        WHERE owner_kind = 'team' AND owner_id = $1
        "#,
    )
    .bind(team_id)
    .bind(deficit_bytes)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

fn handle_existing_reservation(
    existing: StorageReservation,
    input: &ReserveUploadInput,
) -> Result<StorageReservation, StorageQuotaError> {
    if existing.state == ReservationState::Reserved
        && existing.owner == input.owner
        && existing.reserved_bytes == input.bytes
    {
        Ok(existing)
    } else {
        Err(StorageQuotaError::DuplicateUploadId(input.upload_id))
    }
}

fn build_contributor_inputs(
    contribs: &BTreeMap<Uuid, TeamStorageContribution>,
    accounts: &BTreeMap<Uuid, StorageAccountState>,
) -> Vec<ContributorCapacityInput> {
    contribs
        .values()
        .filter_map(|contrib| {
            let acc = accounts.get(&contrib.account_id)?;
            Some(ContributorCapacityInput {
                account_id: contrib.account_id,
                quota_bytes: acc.quota_bytes,
                used_bytes: acc.used_bytes,
                reserved_bytes: acc.reserved_bytes,
                consented_cap_bytes: contrib.consented_cap_bytes,
            })
        })
        .collect()
}

fn filter_contribs_for_team(
    contribs: &BTreeMap<Uuid, TeamStorageContribution>,
    team_id: Uuid,
) -> BTreeMap<Uuid, TeamStorageContribution> {
    contribs
        .iter()
        .filter(|(_, c)| c.team_id == team_id)
        .map(|(k, v)| (*k, v.clone()))
        .collect()
}

fn decode_storage_account(
    row: &sqlx::postgres::PgRow,
) -> Result<StorageAccountState, StorageQuotaError> {
    let kind_str: String = row.try_get("owner_kind")?;
    let kind = StorageOwnerKind::parse(&kind_str)
        .ok_or_else(|| StorageQuotaError::InvalidDatabaseState(format!("owner_kind={kind_str}")))?;
    Ok(StorageAccountState {
        owner: StorageOwner {
            kind,
            id: row.try_get("owner_id")?,
        },
        quota_bytes: row.try_get("quota_bytes")?,
        used_bytes: row.try_get("used_bytes")?,
        reserved_bytes: row.try_get("reserved_bytes")?,
        deficit_bytes: row.try_get("deficit_bytes")?,
        version: row.try_get("version")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn decode_contribution(
    row: &sqlx::postgres::PgRow,
) -> Result<TeamStorageContribution, StorageQuotaError> {
    Ok(TeamStorageContribution {
        account_id: row.try_get("account_id")?,
        team_id: row.try_get("team_id")?,
        consented_cap_bytes: row.try_get("consented_cap_bytes")?,
        allocated_bytes: row.try_get("allocated_bytes")?,
        version: row.try_get("version")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn decode_reservation(
    row: &sqlx::postgres::PgRow,
    encryption_overhead_bytes: i64,
) -> Result<StorageReservation, StorageQuotaError> {
    let kind_str: String = row.try_get("owner_kind")?;
    let kind = StorageOwnerKind::parse(&kind_str)
        .ok_or_else(|| StorageQuotaError::InvalidDatabaseState(format!("owner_kind={kind_str}")))?;
    let state_str: String = row.try_get("state")?;
    let state = ReservationState::parse(&state_str)
        .ok_or_else(|| StorageQuotaError::InvalidDatabaseState(format!("state={state_str}")))?;

    Ok(StorageReservation {
        upload_id: row.try_get("upload_id")?,
        owner: StorageOwner {
            kind,
            id: row.try_get("owner_id")?,
        },
        reserved_bytes: row.try_get("reserved_bytes")?,
        encryption_overhead_bytes,
        actual_bytes: row.try_get("actual_bytes")?,
        state,
        expires_at: row.try_get("expires_at")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn decode_physical_pool(
    row: &sqlx::postgres::PgRow,
    max_age_secs: i64,
    strict_mode: bool,
) -> Result<PhysicalPoolState, StorageQuotaError> {
    Ok(PhysicalPoolState {
        pool_id: row.try_get("pool_id")?,
        expected_owner_permission_id: row.try_get("expected_owner_permission_id")?,
        limit_bytes: row.try_get("limit_bytes")?,
        usage_bytes: row.try_get("usage_bytes")?,
        safety_margin_bytes: row.try_get("safety_margin_bytes")?,
        reserved_bytes: row.try_get("reserved_bytes")?,
        observed_at: row.try_get("observed_at")?,
        max_age_secs,
        strict_mode,
    })
}
