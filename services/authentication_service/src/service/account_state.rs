//! Account-state contract: one persisted read/write authority for lifecycle
//! stage, access generation, desired resources, owning-system receipts, and
//! transition history.
//!
//! Lifecycle stage and access generation stay authoritative on `accounts`.
//! Desired resources and receipts live in the contract tables added by
//! `20261216120000_account_state_contract.sql`; transition history reuses
//! `account_lifecycle_audit`. Read models compose those sources and never
//! synthesize readiness.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use feature_flags_core::rox_account::RoxAccountFlags;
use rox_db_client::user::account::ensure_account_contract_in_tx;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

pub mod backfill;

/// Errors returned by account-state reads and writes.
#[derive(Debug, thiserror::Error)]
pub enum AccountStateError {
    #[error("account not found")]
    AccountNotFound,
    #[error("operation id already used for a different account transition")]
    OperationConflict,
    #[error("invalid account-state input: {0}")]
    Invalid(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Lifecycle stage of an immutable Rox account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleStage {
    Pending,
    Active,
    Suspended,
    Closed,
}

impl LifecycleStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Closed => "closed",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "pending" => Some(Self::Pending),
            "active" => Some(Self::Active),
            "suspended" => Some(Self::Suspended),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Public resource state vocabulary shared by cabinet, owner console, and
/// runtime admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    Pending,
    Ready,
    Retrying,
    Blocked,
    Unknown,
    Revoked,
    Unconfigured,
}

impl ResourceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::Retrying => "retrying",
            Self::Blocked => "blocked",
            Self::Unknown => "unknown",
            Self::Revoked => "revoked",
            Self::Unconfigured => "unconfigured",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "pending" => Some(Self::Pending),
            "ready" => Some(Self::Ready),
            "retrying" => Some(Self::Retrying),
            "blocked" => Some(Self::Blocked),
            "unknown" => Some(Self::Unknown),
            "revoked" => Some(Self::Revoked),
            "unconfigured" => Some(Self::Unconfigured),
            _ => None,
        }
    }
}

/// Whether an immutable account belongs to a human or a service agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountKind {
    Human,
    Agent,
}

/// Transition actions accepted by the contract write path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionAction {
    Activate,
    Suspend,
    Resume,
    Close,
    Restore,
}

impl TransitionAction {
    pub fn as_db_action(self) -> &'static str {
        match self {
            Self::Activate => "activated",
            Self::Suspend => "suspended",
            Self::Resume => "resumed",
            Self::Close => "closed",
            Self::Restore => "restored",
        }
    }

    fn bumps_generation(self) -> bool {
        matches!(
            self,
            Self::Suspend | Self::Resume | Self::Close | Self::Restore
        )
    }
}

/// Input to an idempotent lifecycle transition.
#[derive(Clone, Debug)]
pub struct TransitionInput {
    pub account_id: Uuid,
    pub operation_id: Uuid,
    pub action: TransitionAction,
    pub actor_account_id: Option<Uuid>,
    pub detail: Option<String>,
    /// Required for `Restore`: the prior stage (`pending`, `suspended`, or
    /// `active`) that a closed account returns to.
    pub target_stage: Option<LifecycleStage>,
}

/// Recorded result of a lifecycle transition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionOutcome {
    pub account_id: Uuid,
    pub operation_id: Uuid,
    pub action: String,
    pub outcome: String,
    pub applied: bool,
    pub replayed: bool,
    pub stage: LifecycleStage,
    pub access_generation: i64,
    pub detail: Option<String>,
}

/// Input to an owning-system resource receipt.
#[derive(Clone, Debug)]
pub struct ResourceReceiptInput {
    pub account_id: Uuid,
    pub resource_kind: String,
    pub slot: String,
    pub operation_id: Uuid,
    pub source: String,
    pub state: ResourceState,
    pub reason: Option<String>,
    pub external_id: Option<String>,
    pub observed_at: Option<DateTime<Utc>>,
}

/// Persisted confirmation receipt returned by [`record_resource_receipt_in_tx`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceReceipt {
    pub id: Uuid,
    pub account_id: Uuid,
    pub resource_kind: String,
    pub slot: String,
    pub operation_id: Uuid,
    pub source: String,
    pub state: ResourceState,
    pub reason: Option<String>,
    pub external_id: Option<String>,
    pub observed_at: DateTime<Utc>,
}

/// Current entitlement projection as read by the contract. The effective
/// entitlement authority replaces the underlying computation in a later stage;
/// surfaces already read it through this result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementSnapshot {
    pub plan_tier: String,
    pub subscribed: bool,
    pub source: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub subscription_tier: String,
    pub subscription_source: String,
    pub assignment_id: Option<Uuid>,
}

/// One desired resource paired with its observed state and reason.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountResourceState {
    pub resource_kind: String,
    pub slot: String,
    pub required: bool,
    pub spec: serde_json::Value,
    pub state: ResourceState,
    pub reason: Option<String>,
    pub affected_area: String,
    pub confirmation_source: String,
    pub operation_id: Option<Uuid>,
    pub external_id: Option<String>,
    pub observed_at: Option<DateTime<Utc>>,
}

/// One recorded lifecycle transition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountTransition {
    pub id: Uuid,
    pub generation: i64,
    pub action: String,
    pub actor_account_id: Option<Uuid>,
    pub detail: Option<String>,
    pub outcome: String,
    pub operation_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

/// Complete account-state contract projection returned by the read API.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountState {
    pub account_id: Uuid,
    pub contract_version: i64,
    pub stage: LifecycleStage,
    pub access_generation: i64,
    pub plan_tier: String,
    pub created_at: DateTime<Utc>,
    pub activated_at: Option<DateTime<Utc>>,
    pub entitlement: Option<EntitlementSnapshot>,
    pub resources: Vec<AccountResourceState>,
    pub transitions: Vec<AccountTransition>,
    pub all_required_ready: bool,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Access-relevant projection for session/key authorization checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAccessView {
    pub account_id: Uuid,
    pub stage: LifecycleStage,
    pub access_generation: i64,
}

struct AccountRow {
    id: Uuid,
    stage: LifecycleStage,
    plan_tier: String,
    created_at: DateTime<Utc>,
    activated_at: Option<DateTime<Utc>>,
    access_generation: i64,
}

struct DesiredResourceRow {
    resource_kind: String,
    slot: String,
    required: bool,
    spec: serde_json::Value,
}

struct ProvisioningOpRow {
    resource_kind: String,
    slot: String,
    operation_id: Uuid,
    state: String,
    external_id: Option<String>,
    error_code: Option<String>,
    updated_at: DateTime<Utc>,
}

struct ReceiptRow {
    resource_kind: String,
    slot: String,
    operation_id: Uuid,
    source: String,
    state: String,
    reason: Option<String>,
    external_id: Option<String>,
    observed_at: DateTime<Utc>,
}

struct MailboxRow {
    state: String,
    inbound_ready: bool,
    outbound_ready: bool,
}

/// Ensures a persisted contract and its canonical desired resource set exist
/// inside the caller's transaction.
pub async fn ensure_contract_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    kind: AccountKind,
) -> Result<i64, AccountStateError> {
    let is_agent = matches!(kind, AccountKind::Agent);
    ensure_account_contract_in_tx(&mut *conn, account_id, is_agent)
        .await
        .map_err(|error| match error {
            sqlx::Error::RowNotFound => AccountStateError::AccountNotFound,
            other => AccountStateError::Database(other),
        })
}

/// Records one lifecycle transition exactly once per `operation_id`. The
/// account row is locked so concurrent transitions serialize.
pub async fn record_transition_in_tx(
    conn: &mut PgConnection,
    input: &TransitionInput,
) -> Result<TransitionOutcome, AccountStateError> {
    if let Some(existing) = sqlx::query(
        r#"
        SELECT account_id, action, outcome, detail
        FROM account_lifecycle_audit
        WHERE operation_id = $1
        "#,
    )
    .bind(input.operation_id)
    .fetch_optional(&mut *conn)
    .await?
    {
        let existing_account_id: Uuid = existing.try_get("account_id")?;
        let existing_action: String = existing.try_get("action")?;
        if existing_account_id != input.account_id || existing_action != input.action.as_db_action()
        {
            return Err(AccountStateError::OperationConflict);
        }
        let account = lock_account(conn, input.account_id).await?;
        let outcome: String = existing.try_get("outcome")?;
        let detail: Option<String> = existing.try_get("detail")?;
        return Ok(TransitionOutcome {
            account_id: input.account_id,
            operation_id: input.operation_id,
            action: existing_action,
            applied: outcome == "applied",
            outcome,
            replayed: true,
            stage: account.stage,
            access_generation: account.access_generation,
            detail,
        });
    }

    let account = lock_account(conn, input.account_id).await?;
    let (allowed, rejection_reason) =
        transition_allowed(account.stage, input.action, input.target_stage);

    if !allowed {
        let detail = rejection_reason.or_else(|| input.detail.clone());
        sqlx::query(
            r#"
            INSERT INTO account_lifecycle_audit (
                id, account_id, generation, action, actor_account_id, detail, operation_id, outcome
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'rejected')
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(input.account_id)
        .bind(account.access_generation)
        .bind(input.action.as_db_action())
        .bind(input.actor_account_id)
        .bind(&detail)
        .bind(input.operation_id)
        .execute(&mut *conn)
        .await?;

        return Ok(TransitionOutcome {
            account_id: input.account_id,
            operation_id: input.operation_id,
            action: input.action.as_db_action().to_owned(),
            outcome: "rejected".to_owned(),
            applied: false,
            replayed: false,
            stage: account.stage,
            access_generation: account.access_generation,
            detail,
        });
    }

    let next_stage = match input.action {
        TransitionAction::Activate | TransitionAction::Resume => LifecycleStage::Active,
        TransitionAction::Suspend => LifecycleStage::Suspended,
        TransitionAction::Close => LifecycleStage::Closed,
        TransitionAction::Restore => input.target_stage.ok_or_else(|| {
            AccountStateError::Invalid("restore requires a target stage".to_owned())
        })?,
    };
    let next_generation = if input.action.bumps_generation() {
        account.access_generation + 1
    } else {
        account.access_generation
    };

    let updated = sqlx::query(
        r#"
        UPDATE accounts
        SET status = $2,
            access_generation = $3,
            activated_at = CASE
                WHEN $2 = 'active' THEN COALESCE(activated_at, NOW())
                ELSE activated_at
            END
        WHERE id = $1
        RETURNING status, access_generation
        "#,
    )
    .bind(input.account_id)
    .bind(next_stage.as_str())
    .bind(next_generation)
    .fetch_one(&mut *conn)
    .await?;

    let stored_stage: String = updated.try_get("status")?;
    let stored_generation: i64 = updated.try_get("access_generation")?;
    let stored_stage = LifecycleStage::parse(&stored_stage).ok_or_else(|| {
        AccountStateError::Invalid("unrecognized stored lifecycle stage".to_owned())
    })?;

    sqlx::query(
        r#"
        INSERT INTO account_contracts (account_id, contract_version)
        VALUES ($1, 1)
        ON CONFLICT (account_id) DO UPDATE
        SET contract_version = account_contracts.contract_version + 1,
            updated_at = NOW()
        "#,
    )
    .bind(input.account_id)
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO account_lifecycle_audit (
            id, account_id, generation, action, actor_account_id, detail, operation_id, outcome
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'applied')
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(input.account_id)
    .bind(stored_generation)
    .bind(input.action.as_db_action())
    .bind(input.actor_account_id)
    .bind(input.detail.as_deref())
    .bind(input.operation_id)
    .execute(&mut *conn)
    .await?;

    Ok(TransitionOutcome {
        account_id: input.account_id,
        operation_id: input.operation_id,
        action: input.action.as_db_action().to_owned(),
        outcome: "applied".to_owned(),
        applied: true,
        replayed: false,
        stage: stored_stage,
        access_generation: stored_generation,
        detail: input.detail.clone(),
    })
}

/// Appends one owning-system receipt. Duplicate delivery of the same operation
/// and state is idempotent and returns the stored receipt.
pub async fn record_resource_receipt_in_tx(
    conn: &mut PgConnection,
    input: &ResourceReceiptInput,
) -> Result<ResourceReceipt, AccountStateError> {
    if input.source.is_empty()
        || input.source.len() > 64
        || !input.source.bytes().enumerate().all(|(index, byte)| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || (byte == b'_' && index > 0)
                || (index == 0 && byte.is_ascii_lowercase())
        })
    {
        return Err(AccountStateError::Invalid(
            "invalid receipt source".to_owned(),
        ));
    }
    if input.slot.is_empty()
        || input.slot.len() > 64
        || input.resource_kind.is_empty()
        || input.resource_kind.len() > 64
    {
        return Err(AccountStateError::Invalid(
            "invalid resource kind or slot".to_owned(),
        ));
    }

    let observed_at = input.observed_at.unwrap_or_else(Utc::now);
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        r#"
        INSERT INTO account_resource_receipts (
            id, account_id, resource_kind, slot, operation_id, source, state, reason,
            external_id, observed_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        ON CONFLICT (account_id, resource_kind, slot, operation_id, state) DO NOTHING
        "#,
    )
    .bind(id)
    .bind(input.account_id)
    .bind(&input.resource_kind)
    .bind(&input.slot)
    .bind(input.operation_id)
    .bind(&input.source)
    .bind(input.state.as_str())
    .bind(input.reason.as_deref())
    .bind(input.external_id.as_deref())
    .bind(observed_at)
    .execute(&mut *conn)
    .await?;

    let row = if inserted.rows_affected() > 0 {
        sqlx::query(
            r#"
            SELECT id, account_id, resource_kind, slot, operation_id, source, state, reason,
                   external_id, observed_at
            FROM account_resource_receipts
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await?
    } else {
        sqlx::query(
            r#"
            SELECT id, account_id, resource_kind, slot, operation_id, source, state, reason,
                   external_id, observed_at
            FROM account_resource_receipts
            WHERE account_id = $1
              AND resource_kind = $2
              AND slot = $3
              AND operation_id = $4
              AND state = $5
            "#,
        )
        .bind(input.account_id)
        .bind(&input.resource_kind)
        .bind(&input.slot)
        .bind(input.operation_id)
        .bind(input.state.as_str())
        .fetch_one(&mut *conn)
        .await?
    };

    decode_receipt(&row)
}

/// Reads the full account-state contract projection. Returns `None` when the
/// account does not exist.
pub async fn read_account_state(
    db: &PgPool,
    account_id: Uuid,
    flags: RoxAccountFlags,
) -> Result<Option<AccountState>, AccountStateError> {
    let mut tx = db.begin().await?;
    let state = read_account_state_in(&mut tx, account_id, flags).await?;
    tx.commit().await?;
    Ok(state)
}

/// Connection-scoped variant of [`read_account_state`] for read paths that
/// already hold a transaction or pool connection.
pub async fn read_account_state_in(
    conn: &mut PgConnection,
    account_id: Uuid,
    flags: RoxAccountFlags,
) -> Result<Option<AccountState>, AccountStateError> {
    let Some(account) = fetch_account_row(conn, account_id).await? else {
        return Ok(None);
    };

    let contract_row = sqlx::query(
        r#"
        SELECT contract_version, updated_at
        FROM account_contracts
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;

    let (contract_version, updated_at) = match contract_row {
        Some(row) => (
            row.try_get::<i64, _>("contract_version")?,
            Some(row.try_get::<DateTime<Utc>, _>("updated_at")?),
        ),
        None => (0, None),
    };

    let desired_rows = sqlx::query(
        r#"
        SELECT resource_kind, slot, required, spec
        FROM account_desired_resources
        WHERE account_id = $1
        ORDER BY resource_kind ASC, slot ASC
        "#,
    )
    .bind(account_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut desired = Vec::with_capacity(desired_rows.len());
    for row in desired_rows {
        desired.push(DesiredResourceRow {
            resource_kind: row.try_get("resource_kind")?,
            slot: row.try_get("slot")?,
            required: row.try_get("required")?,
            spec: row.try_get("spec")?,
        });
    }

    let op_rows = sqlx::query(
        r#"
        SELECT resource_kind, slot, operation_id, state, external_id, error_code, updated_at
        FROM provisioning_operations
        WHERE owner_kind = 'account'
          AND owner_id = $1
        ORDER BY resource_kind ASC, slot ASC
        "#,
    )
    .bind(account_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut ops = Vec::with_capacity(op_rows.len());
    for row in op_rows {
        ops.push(ProvisioningOpRow {
            resource_kind: row.try_get("resource_kind")?,
            slot: row.try_get("slot")?,
            operation_id: row.try_get("operation_id")?,
            state: row.try_get("state")?,
            external_id: row.try_get("external_id")?,
            error_code: row.try_get("error_code")?,
            updated_at: row.try_get("updated_at")?,
        });
    }

    let receipt_rows = sqlx::query(
        r#"
        SELECT DISTINCT ON (resource_kind, slot)
               resource_kind, slot, operation_id, source, state, reason, external_id, observed_at
        FROM account_resource_receipts
        WHERE account_id = $1
        ORDER BY resource_kind ASC, slot ASC, observed_at DESC, created_at DESC
        "#,
    )
    .bind(account_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut receipts = Vec::with_capacity(receipt_rows.len());
    for row in receipt_rows {
        receipts.push(ReceiptRow {
            resource_kind: row.try_get("resource_kind")?,
            slot: row.try_get("slot")?,
            operation_id: row.try_get("operation_id")?,
            source: row.try_get("source")?,
            state: row.try_get("state")?,
            reason: row.try_get("reason")?,
            external_id: row.try_get("external_id")?,
            observed_at: row.try_get("observed_at")?,
        });
    }

    let mailbox = sqlx::query(
        r#"
        SELECT state, inbound_ready, outbound_ready
        FROM rox_mailboxes
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|row| {
        Ok::<_, sqlx::Error>(MailboxRow {
            state: row.try_get("state")?,
            inbound_ready: row.try_get("inbound_ready")?,
            outbound_ready: row.try_get("outbound_ready")?,
        })
    })
    .transpose()?;

    let entitlement = sqlx::query(
        r#"
        SELECT plan_tier, subscribed, source, expires_at, subscription_tier,
               subscription_source, assignment_id
        FROM owner_effective_entitlement($1, now())
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|row| {
        Ok::<_, sqlx::Error>(EntitlementSnapshot {
            plan_tier: row.try_get("plan_tier")?,
            subscribed: row.try_get("subscribed")?,
            source: row.try_get("source")?,
            expires_at: row.try_get("expires_at")?,
            subscription_tier: row.try_get("subscription_tier")?,
            subscription_source: row.try_get("subscription_source")?,
            assignment_id: row.try_get("assignment_id")?,
        })
    })
    .transpose()?;

    let transitions = sqlx::query(
        r#"
        SELECT id, generation, action, actor_account_id, detail, outcome, operation_id, created_at
        FROM account_lifecycle_audit
        WHERE account_id = $1
        ORDER BY created_at DESC, id DESC
        LIMIT 100
        "#,
    )
    .bind(account_id)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|row| {
        Ok::<_, sqlx::Error>(AccountTransition {
            id: row.try_get("id")?,
            generation: row.try_get("generation")?,
            action: row.try_get("action")?,
            actor_account_id: row.try_get("actor_account_id")?,
            detail: row.try_get("detail")?,
            outcome: row.try_get("outcome")?,
            operation_id: row.try_get("operation_id")?,
            created_at: row.try_get("created_at")?,
        })
    })
    .collect::<Result<Vec<_>, _>>()?;

    let ops_map: BTreeMap<(String, String), &ProvisioningOpRow> = ops
        .iter()
        .map(|op| ((op.resource_kind.clone(), op.slot.clone()), op))
        .collect();
    let receipts_map: BTreeMap<(String, String), &ReceiptRow> = receipts
        .iter()
        .map(|receipt| {
            (
                (receipt.resource_kind.clone(), receipt.slot.clone()),
                receipt,
            )
        })
        .collect();

    let mut resources: BTreeMap<(String, String), AccountResourceState> = BTreeMap::new();

    for desired_row in &desired {
        let key = (desired_row.resource_kind.clone(), desired_row.slot.clone());
        let state = derive_resource_state(
            &desired_row.resource_kind,
            &desired_row.slot,
            desired_row.required,
            desired_row.spec.clone(),
            flags,
            ops_map.get(&key).copied(),
            receipts_map.get(&key).copied(),
            mailbox.as_ref(),
        );
        resources.insert(key, state);
    }

    for op in &ops {
        let key = (op.resource_kind.clone(), op.slot.clone());
        resources.entry(key).or_insert_with(|| {
            derive_resource_state(
                &op.resource_kind,
                &op.slot,
                false,
                serde_json::json!({}),
                flags,
                Some(op),
                receipts_map
                    .get(&(op.resource_kind.clone(), op.slot.clone()))
                    .copied(),
                mailbox.as_ref(),
            )
        });
    }

    for receipt in &receipts {
        let key = (receipt.resource_kind.clone(), receipt.slot.clone());
        resources.entry(key).or_insert_with(|| {
            derive_resource_state(
                &receipt.resource_kind,
                &receipt.slot,
                false,
                serde_json::json!({}),
                flags,
                ops_map
                    .get(&(receipt.resource_kind.clone(), receipt.slot.clone()))
                    .copied(),
                Some(receipt),
                mailbox.as_ref(),
            )
        });
    }

    let resources: Vec<AccountResourceState> = resources.into_values().collect();
    let all_required_ready = resources
        .iter()
        .filter(|resource| resource.required)
        .all(|resource| resource.state == ResourceState::Ready);

    Ok(Some(AccountState {
        account_id: account.id,
        contract_version,
        stage: account.stage,
        access_generation: account.access_generation,
        plan_tier: account.plan_tier,
        created_at: account.created_at,
        activated_at: account.activated_at,
        entitlement,
        resources,
        transitions,
        all_required_ready,
        updated_at,
    }))
}

/// Reads the lifecycle stage and generation through the contract for a session
/// or key authorization check.
pub async fn read_access(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Option<AccountAccessView>, AccountStateError> {
    let mut conn = db.acquire().await?;
    read_access_in(&mut *conn, account_id).await
}

/// Connection-scoped variant of [`read_access`].
pub async fn read_access_in(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Option<AccountAccessView>, AccountStateError> {
    let row = sqlx::query("SELECT id, status, access_generation FROM accounts WHERE id = $1")
        .bind(account_id)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(decode_access).transpose()
}

/// Access state resolved from a Rox profile id (`macro|<email>`).
pub async fn read_access_by_profile(
    db: &PgPool,
    user_profile_id: &str,
) -> Result<Option<AccountAccessView>, AccountStateError> {
    let row = sqlx::query(
        r#"
        SELECT a.id, a.status, a.access_generation
        FROM accounts a
        JOIN account_user_links l ON l.account_id = a.id
        WHERE l.user_profile_id = $1
        "#,
    )
    .bind(user_profile_id)
    .fetch_optional(db)
    .await?;
    row.map(decode_access).transpose()
}

/// Access state resolved from a legacy `rox_user.id`.
pub async fn read_access_by_rox_user(
    db: &PgPool,
    rox_user_id: Uuid,
) -> Result<Option<AccountAccessView>, AccountStateError> {
    let row = sqlx::query(
        r#"
        SELECT a.id, a.status, a.access_generation
        FROM accounts a
        JOIN account_user_links l ON l.account_id = a.id
        WHERE l.rox_user_id = $1
        "#,
    )
    .bind(rox_user_id)
    .fetch_optional(db)
    .await?;
    row.map(decode_access).transpose()
}

fn decode_access(row: sqlx::postgres::PgRow) -> Result<AccountAccessView, AccountStateError> {
    let status: String = row.try_get("status")?;
    let stage = LifecycleStage::parse(&status).ok_or_else(|| {
        AccountStateError::Invalid("unrecognized stored lifecycle stage".to_owned())
    })?;
    Ok(AccountAccessView {
        account_id: row.try_get("id")?,
        stage,
        access_generation: row.try_get("access_generation")?,
    })
}

async fn lock_account(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<AccountRow, AccountStateError> {
    let row = sqlx::query(
        r#"
        SELECT id, status, plan_tier, created_at, activated_at, access_generation
        FROM accounts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(AccountStateError::AccountNotFound)?;
    decode_account_row(row)
}

async fn fetch_account_row(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Option<AccountRow>, AccountStateError> {
    let row = sqlx::query(
        r#"
        SELECT id, status, plan_tier, created_at, activated_at, access_generation
        FROM accounts
        WHERE id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    row.map(decode_account_row).transpose()
}

fn decode_account_row(row: sqlx::postgres::PgRow) -> Result<AccountRow, AccountStateError> {
    let status: String = row.try_get("status")?;
    let stage = LifecycleStage::parse(&status).ok_or_else(|| {
        AccountStateError::Invalid("unrecognized stored lifecycle stage".to_owned())
    })?;
    Ok(AccountRow {
        id: row.try_get("id")?,
        stage,
        plan_tier: row.try_get("plan_tier")?,
        created_at: row.try_get("created_at")?,
        activated_at: row.try_get("activated_at")?,
        access_generation: row.try_get("access_generation")?,
    })
}

fn decode_receipt(row: &sqlx::postgres::PgRow) -> Result<ResourceReceipt, AccountStateError> {
    let state_raw: String = row.try_get("state")?;
    let state = ResourceState::parse(&state_raw).ok_or_else(|| {
        AccountStateError::Invalid("unrecognized stored receipt state".to_owned())
    })?;
    Ok(ResourceReceipt {
        id: row.try_get("id")?,
        account_id: row.try_get("account_id")?,
        resource_kind: row.try_get("resource_kind")?,
        slot: row.try_get("slot")?,
        operation_id: row.try_get("operation_id")?,
        source: row.try_get("source")?,
        state,
        reason: row.try_get("reason")?,
        external_id: row.try_get("external_id")?,
        observed_at: row.try_get("observed_at")?,
    })
}

fn transition_allowed(
    stage: LifecycleStage,
    action: TransitionAction,
    target_stage: Option<LifecycleStage>,
) -> (bool, Option<String>) {
    match action {
        TransitionAction::Activate => {
            if matches!(stage, LifecycleStage::Pending | LifecycleStage::Active) {
                (true, None)
            } else {
                (
                    false,
                    Some(format!(
                        "account in stage {} cannot be activated",
                        stage.as_str()
                    )),
                )
            }
        }
        TransitionAction::Suspend => {
            if stage == LifecycleStage::Active {
                (true, None)
            } else {
                (
                    false,
                    Some(format!(
                        "account in stage {} cannot be suspended",
                        stage.as_str()
                    )),
                )
            }
        }
        TransitionAction::Resume => {
            if stage == LifecycleStage::Suspended {
                (true, None)
            } else {
                (
                    false,
                    Some(format!(
                        "account in stage {} cannot be resumed",
                        stage.as_str()
                    )),
                )
            }
        }
        TransitionAction::Close => {
            if matches!(
                stage,
                LifecycleStage::Pending | LifecycleStage::Active | LifecycleStage::Suspended
            ) {
                (true, None)
            } else {
                (
                    false,
                    Some(format!(
                        "account in stage {} cannot be closed",
                        stage.as_str()
                    )),
                )
            }
        }
        TransitionAction::Restore => {
            if stage != LifecycleStage::Closed {
                return (
                    false,
                    Some(format!(
                        "account in stage {} cannot be restored",
                        stage.as_str()
                    )),
                );
            }
            match target_stage {
                Some(
                    LifecycleStage::Pending | LifecycleStage::Active | LifecycleStage::Suspended,
                ) => (true, None),
                Some(LifecycleStage::Closed) | None => (
                    false,
                    Some("restore requires a prior pending, active, or suspended stage".to_owned()),
                ),
            }
        }
    }
}

fn disabled_flag_reason(flags: RoxAccountFlags, resource_kind: &str) -> Option<&'static str> {
    match resource_kind {
        "mailbox" => {
            if !flags.resource_provisioning_enabled {
                Some("resource provisioning is disabled (ROX_FLAG_RESOURCE_PROVISIONING)")
            } else if !flags.rox_mailbox_enabled {
                Some("Rox Mail is disabled (ROX_FLAG_ROX_MAILBOX)")
            } else {
                None
            }
        }
        "calendar" | "drive_folder" => (!flags.resource_provisioning_enabled)
            .then_some("resource provisioning is disabled (ROX_FLAG_RESOURCE_PROVISIONING)"),
        "inference_key" => {
            if !flags.resource_provisioning_enabled {
                Some("resource provisioning is disabled (ROX_FLAG_RESOURCE_PROVISIONING)")
            } else if !flags.inference_key_issuance_enabled {
                Some("inference key issuance is disabled (ROX_FLAG_INFERENCE_KEY_ISSUANCE)")
            } else {
                None
            }
        }
        "application_key" | "starter_content" | "starter_channel" => (!flags
            .resource_provisioning_enabled)
            .then_some("resource provisioning is disabled (ROX_FLAG_RESOURCE_PROVISIONING)"),
        _ => None,
    }
}

fn affected_area(resource_kind: &str) -> &'static str {
    match resource_kind {
        "mailbox" => "mail",
        "calendar" => "calendar",
        "drive_folder" => "storage",
        "quota" => "ai_usage",
        "inference_key" => "ai_access",
        "application_key" => "api_access",
        "starter_content" | "starter_channel" => "onboarding",
        _ => "account",
    }
}

fn known_resource_kind(resource_kind: &str) -> bool {
    matches!(
        resource_kind,
        "mailbox"
            | "calendar"
            | "drive_folder"
            | "quota"
            | "inference_key"
            | "application_key"
            | "starter_content"
            | "starter_channel"
    )
}

fn map_provisioning_state(
    state_raw: &str,
    error_code: Option<&str>,
) -> (ResourceState, Option<String>) {
    let error_code = error_code.map(str::trim).filter(|value| !value.is_empty());
    match state_raw {
        "pending" => (
            ResourceState::Pending,
            error_code.map(|code| format!("queued ({code})")),
        ),
        "processing" => (
            ResourceState::Pending,
            Some(error_code.map_or_else(
                || "provisioning in progress".to_owned(),
                |code| format!("provisioning in progress ({code})"),
            )),
        ),
        "ready" => (ResourceState::Ready, None),
        "retryable" => (
            ResourceState::Retrying,
            Some(error_code.map_or_else(
                || "provisioning failed; retry scheduled".to_owned(),
                |code| format!("provisioning failed ({code}); retry scheduled"),
            )),
        ),
        "blocked" => (
            ResourceState::Blocked,
            Some(error_code.map_or_else(
                || "provisioning is blocked".to_owned(),
                |code| format!("provisioning is blocked ({code})"),
            )),
        ),
        "unknown" => (
            ResourceState::Unknown,
            Some(error_code.map_or_else(
                || "provisioning outcome is unknown".to_owned(),
                |code| format!("provisioning outcome is unknown ({code})"),
            )),
        ),
        "revoked" => (
            ResourceState::Revoked,
            Some(error_code.map_or_else(
                || "resource was revoked".to_owned(),
                |code| format!("resource was revoked ({code})"),
            )),
        ),
        other => (
            ResourceState::Unknown,
            Some(format!("unrecognized provisioning state: {other}")),
        ),
    }
}

fn derive_resource_state(
    resource_kind: &str,
    slot: &str,
    required: bool,
    spec: serde_json::Value,
    flags: RoxAccountFlags,
    op: Option<&ProvisioningOpRow>,
    receipt: Option<&ReceiptRow>,
    mailbox: Option<&MailboxRow>,
) -> AccountResourceState {
    let known = known_resource_kind(resource_kind);
    let mut view = AccountResourceState {
        resource_kind: resource_kind.to_owned(),
        slot: slot.to_owned(),
        required,
        spec,
        state: ResourceState::Unknown,
        reason: None,
        affected_area: affected_area(resource_kind).to_owned(),
        confirmation_source: "none".to_owned(),
        operation_id: None,
        external_id: None,
        observed_at: None,
    };
    if !known {
        view.state = ResourceState::Unknown;
        view.reason = Some(format!("unrecognized resource mapping: {resource_kind}"));
        return view;
    }

    if let Some(reason) = disabled_flag_reason(flags, resource_kind) {
        view.state = ResourceState::Unconfigured;
        view.reason = Some(reason.to_owned());
        view.confirmation_source = "configuration".to_owned();
        return view;
    }

    if let Some(receipt) = receipt {
        view.state = ResourceState::parse(&receipt.state).unwrap_or(ResourceState::Unknown);
        if ResourceState::parse(&receipt.state).is_none() {
            view.reason = Some(format!("unrecognized receipt state: {}", receipt.state));
        } else {
            view.reason = receipt.reason.clone();
        }
        view.confirmation_source = receipt.source.clone();
        view.operation_id = Some(receipt.operation_id);
        view.external_id = receipt.external_id.clone();
        view.observed_at = Some(receipt.observed_at);
        return view;
    }

    if let Some(op) = op {
        let (state, reason) = map_provisioning_state(&op.state, op.error_code.as_deref());
        view.state = state;
        view.reason = reason;
        view.confirmation_source = "provisioning_operation".to_owned();
        view.operation_id = Some(op.operation_id);
        view.external_id = op.external_id.clone();
        view.observed_at = Some(op.updated_at);
        return view;
    }

    if resource_kind == "mailbox"
        && let Some(mailbox) = mailbox
    {
        view.confirmation_source = "mailbox_table".to_owned();
        if mailbox.outbound_ready || mailbox.state == "outbound_ready" {
            view.state = ResourceState::Ready;
        } else if mailbox.inbound_ready
            || mailbox.state == "inbound_ready"
            || mailbox.state == "reserved"
        {
            view.state = ResourceState::Pending;
            view.reason = Some("inbound ready; outbound provisioning pending".to_owned());
        } else {
            view.state = ResourceState::Unknown;
            view.reason = Some(format!("unrecognized mailbox state: {}", mailbox.state));
        }
        return view;
    }

    view.state = ResourceState::Unknown;
    view.reason = Some(if resource_kind == "quota" {
        "no quota receipt from OmniRoute Core".to_owned()
    } else {
        "no confirmation from owning system".to_owned()
    });
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provisioning_states_map_to_the_public_vocabulary() {
        assert_eq!(
            map_provisioning_state("processing", None),
            (
                ResourceState::Pending,
                Some("provisioning in progress".to_owned())
            )
        );
        assert_eq!(
            map_provisioning_state("retryable", Some("provider_timeout")),
            (
                ResourceState::Retrying,
                Some("provisioning failed (provider_timeout); retry scheduled".to_owned())
            )
        );
        assert_eq!(
            map_provisioning_state("ready", None),
            (ResourceState::Ready, None)
        );
        assert_eq!(
            map_provisioning_state("mystery", None),
            (
                ResourceState::Unknown,
                Some("unrecognized provisioning state: mystery".to_owned())
            )
        );
    }

    #[test]
    fn transitions_follow_the_lifecycle_state_machine() {
        assert!(transition_allowed(LifecycleStage::Pending, TransitionAction::Activate, None).0);
        assert!(transition_allowed(LifecycleStage::Active, TransitionAction::Suspend, None).0);
        assert!(!transition_allowed(LifecycleStage::Pending, TransitionAction::Suspend, None).0);
        assert!(transition_allowed(LifecycleStage::Suspended, TransitionAction::Resume, None).0);
        assert!(
            transition_allowed(
                LifecycleStage::Closed,
                TransitionAction::Restore,
                Some(LifecycleStage::Suspended)
            )
            .0
        );
        assert!(!transition_allowed(LifecycleStage::Closed, TransitionAction::Restore, None).0);
    }

    #[test]
    fn resource_flag_gating_is_explicit() {
        let disabled = RoxAccountFlags::default();
        assert!(disabled_flag_reason(disabled, "mailbox").is_some());
        assert!(disabled_flag_reason(disabled, "quota").is_none());
        assert!(disabled_flag_reason(RoxAccountFlags::all_enabled(), "mailbox").is_none());
    }

    async fn seed_account(pool: &PgPool, status: &str) -> Uuid {
        let account_id = Uuid::now_v7();
        sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, $2, 'rox_pilot')")
            .bind(account_id)
            .bind(status)
            .execute(pool)
            .await
            .unwrap();
        account_id
    }

    async fn insert_op(
        pool: &PgPool,
        account_id: Uuid,
        resource_kind: &str,
        slot: &str,
        state: &str,
    ) -> Uuid {
        let operation_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO provisioning_operations (
                id, owner_kind, owner_id, resource_kind, slot, operation_id, state
            )
            VALUES ($1, 'account', $2, $3, $4, $5, $6)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(account_id)
        .bind(resource_kind)
        .bind(slot)
        .bind(operation_id)
        .bind(state)
        .execute(pool)
        .await
        .unwrap();
        operation_id
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn account_without_observations_reads_unknown_not_ready_or_zero(pool: PgPool) {
        let account_id = seed_account(&pool, "active").await;
        let mut conn = pool.acquire().await.unwrap();
        ensure_contract_in_tx(&mut *conn, account_id, AccountKind::Human)
            .await
            .unwrap();
        drop(conn);

        let state = read_account_state(&pool, account_id, RoxAccountFlags::all_enabled())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.stage, LifecycleStage::Active);
        let quota = state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "quota")
            .unwrap();
        assert_eq!(quota.state, ResourceState::Unknown);
        assert!(quota.reason.as_deref().unwrap().contains("OmniRoute Core"));
        let mailbox = state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "mailbox")
            .unwrap();
        assert_eq!(mailbox.state, ResourceState::Unknown);
        assert!(!state.all_required_ready);
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn mixed_resource_states_keep_activity_independent(pool: PgPool) {
        let account_id = seed_account(&pool, "active").await;
        let mut conn = pool.acquire().await.unwrap();
        ensure_contract_in_tx(&mut *conn, account_id, AccountKind::Human)
            .await
            .unwrap();
        drop(conn);
        insert_op(&pool, account_id, "mailbox", "primary", "ready").await;
        insert_op(&pool, account_id, "inference_key", "default", "pending").await;

        let state = read_account_state(&pool, account_id, RoxAccountFlags::all_enabled())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.stage, LifecycleStage::Active);
        let mailbox = state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "mailbox")
            .unwrap();
        assert_eq!(mailbox.state, ResourceState::Ready);
        let key = state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "inference_key")
            .unwrap();
        assert_eq!(key.state, ResourceState::Pending);
        assert_eq!(key.confirmation_source, "provisioning_operation");
        assert!(!state.all_required_ready);
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn repeated_transition_returns_original_outcome_and_one_audit_entry(pool: PgPool) {
        let account_id = seed_account(&pool, "pending").await;
        let mut conn = pool.acquire().await.unwrap();
        ensure_contract_in_tx(&mut *conn, account_id, AccountKind::Human)
            .await
            .unwrap();
        let operation_id = Uuid::now_v7();
        let input = TransitionInput {
            account_id,
            operation_id,
            action: TransitionAction::Activate,
            actor_account_id: None,
            detail: Some("test activation".to_owned()),
            target_stage: None,
        };
        let first = record_transition_in_tx(&mut conn, &input).await.unwrap();
        assert!(first.applied);
        assert!(!first.replayed);
        assert_eq!(first.stage, LifecycleStage::Active);

        let second = record_transition_in_tx(&mut conn, &input).await.unwrap();
        assert!(second.applied);
        assert!(second.replayed);
        assert_eq!(second.stage, LifecycleStage::Active);

        let audit_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::bigint FROM account_lifecycle_audit WHERE operation_id = $1",
        )
        .bind(operation_id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        assert_eq!(audit_count, 1);
        let contract_version: i64 = sqlx::query_scalar(
            "SELECT contract_version FROM account_contracts WHERE account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        assert_eq!(contract_version, 2);

        let suspend_op = Uuid::now_v7();
        let suspended = record_transition_in_tx(
            &mut conn,
            &TransitionInput {
                account_id,
                operation_id: suspend_op,
                action: TransitionAction::Suspend,
                actor_account_id: None,
                detail: Some("security review".to_owned()),
                target_stage: None,
            },
        )
        .await
        .unwrap();
        assert!(suspended.applied);
        assert_eq!(suspended.stage, LifecycleStage::Suspended);
        assert_eq!(suspended.access_generation, 1);

        let state = read_account_state(&pool, account_id, RoxAccountFlags::all_enabled())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(state.stage, LifecycleStage::Suspended);
        assert_eq!(state.access_generation, 1);
        assert!(
            state
                .transitions
                .iter()
                .any(|transition| transition.detail.as_deref() == Some("security review"))
        );
        let serialized = serde_json::to_string(&state).unwrap();
        assert!(!serialized.contains("secret"));
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn unrecognized_provisioning_mapping_is_surfaced_as_unknown(pool: PgPool) {
        let account_id = seed_account(&pool, "active").await;
        let mut conn = pool.acquire().await.unwrap();
        ensure_contract_in_tx(&mut *conn, account_id, AccountKind::Human)
            .await
            .unwrap();
        drop(conn);
        insert_op(&pool, account_id, "mystery", "mystery_slot", "processing").await;

        let state = read_account_state(&pool, account_id, RoxAccountFlags::all_enabled())
            .await
            .unwrap()
            .unwrap();
        let mystery = state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "mystery")
            .expect("unrecognized resource is still visible");
        assert_eq!(mystery.state, ResourceState::Unknown);
        assert_eq!(mystery.affected_area, "account");
        assert!(mystery.reason.as_deref().unwrap().contains("unrecognized"));
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn resource_receipt_confirms_state_once_per_operation(pool: PgPool) {
        let account_id = seed_account(&pool, "active").await;
        let mut conn = pool.acquire().await.unwrap();
        ensure_contract_in_tx(&mut *conn, account_id, AccountKind::Human)
            .await
            .unwrap();
        let operation_id = Uuid::now_v7();
        let input = ResourceReceiptInput {
            account_id,
            resource_kind: "quota".to_owned(),
            slot: "personal".to_owned(),
            operation_id,
            source: "core".to_owned(),
            state: ResourceState::Ready,
            reason: Some("effective budget confirmed".to_owned()),
            external_id: Some("quota-v1".to_owned()),
            observed_at: None,
        };
        let first = record_resource_receipt_in_tx(&mut conn, &input)
            .await
            .unwrap();
        let second = record_resource_receipt_in_tx(&mut conn, &input)
            .await
            .unwrap();
        assert_eq!(first.id, second.id);
        drop(conn);

        let state = read_account_state(&pool, account_id, RoxAccountFlags::all_enabled())
            .await
            .unwrap()
            .unwrap();
        let quota = state
            .resources
            .iter()
            .find(|resource| resource.resource_kind == "quota")
            .unwrap();
        assert_eq!(quota.state, ResourceState::Ready);
        assert_eq!(quota.confirmation_source, "core");
    }
}
