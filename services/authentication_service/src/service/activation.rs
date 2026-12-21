//! Transactional account activation and domain outbox recording (RX-04).
//!
//! Guarantees that activating a Rox account (`POST /auth/registration/complete`)
//! atomically transitions `accounts.status` to `'active'`, claims the unified
//! handle, creates the private `public_profiles` row and 1 TB personal quota in
//! `storage_accounts`, appends one PII-free `account.activated.v1` event to
//! `domain_outbox`, and seeds idempotent `provisioning_operations` rows — all
//! inside a single PostgreSQL transaction without waiting on external providers.

use chrono::{DateTime, Utc};
use rox_db_client::user::{
    account::{AccountStatus, ensure_account_for_profile_in_tx},
    handles::{HandleError, claim_handle_for_account_in_tx},
};
use rox_user_id::handle::MailboxHandle;
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

use crate::service::account_state::{
    AccountKind, AccountStateError, TransitionAction, TransitionInput, ensure_contract_in_tx,
    record_transition_in_tx,
};
use crate::service::owner_directory::accept_invitation;
use crate::service::provisioning::{
    ACCOUNT_PROVISIONING_SLOTS, OwnerKind, ProvisioningError, ProvisioningOperation,
    TEAM_PROVISIONING_SLOTS, enqueue_operation_in_tx,
};

/// Personal storage quota provisioned on account activation: 1 TB (`1_099_511_627_776` bytes).
pub const PERSONAL_QUOTA_BYTES: i64 = user_quota::DEFAULT_STORAGE_QUOTA_BYTES;

/// Domain outbox event type emitted when a human account activates.
pub const ACCOUNT_ACTIVATED_EVENT_TYPE: &str = "account.activated";
/// Schema version for `account.activated.v1`.
pub const ACCOUNT_ACTIVATED_EVENT_VERSION: i32 = 1;

/// Domain outbox event type emitted when a Team is created.
pub const TEAM_CREATED_EVENT_TYPE: &str = "team.created";
/// Schema version for `team.created.v1`.
pub const TEAM_CREATED_EVENT_VERSION: i32 = 1;

/// Input to [`complete_registration_tx`] / [`complete_registration_in_tx`].
///
/// Never accepts client-supplied `roles`, `plan_tier`, or arbitrary `owner_id`:
/// `account_id` must come from the verified server-side registration session.
#[derive(Clone, Debug)]
pub struct CompleteRegistrationInput {
    /// Immutable Rox account UUID resolved server-side.
    pub account_id: Uuid,
    /// Desired handle (normalized to canonical lowercase inside the transaction).
    pub handle: String,
    /// Optional handle reservation identifier from `POST /auth/registration/handles`.
    pub reservation_id: Option<Uuid>,
    /// Optional legacy `rox_user.id`; resolved via `account_user_links` when omitted.
    pub rox_user_id: Option<Uuid>,
}

/// Strictly PII-free payload persisted in `domain_outbox` for `account.activated.v1`.
///
/// Contains ONLY `account_id`, `handle`, `plan_tier`, and `activated_at` — never
/// emails, session tokens, passkey material, or passwords.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AccountActivatedEventPayload {
    pub account_id: Uuid,
    pub handle: String,
    pub plan_tier: String,
    pub activated_at: DateTime<Utc>,
}

/// Strictly PII-free payload persisted in `domain_outbox` for `team.created.v1`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TeamCreatedEventPayload {
    pub team_id: Uuid,
    pub handle: String,
    pub owner_account_id: Uuid,
}

/// Committed result of [`complete_registration_tx`].
#[derive(Clone, Debug)]
pub struct CompletedRegistration {
    pub account_id: Uuid,
    pub handle: String,
    pub address: String,
    pub plan_tier: String,
    pub activated_at: DateTime<Utc>,
    pub outbox_event_id: Uuid,
    pub operations: Vec<ProvisioningOperation>,
}

/// Result of [`record_team_created_outbox_in_tx`].
#[derive(Clone, Debug)]
pub struct RecordedTeamCreation {
    pub team_id: Uuid,
    pub handle: String,
    pub owner_account_id: Uuid,
    pub outbox_event_id: Uuid,
    pub operations: Vec<ProvisioningOperation>,
}

/// Errors returned by transactional activation or team outbox recording.
#[derive(Debug, thiserror::Error)]
pub enum ActivationError {
    #[error("account not found")]
    AccountNotFound,
    #[error("account is suspended and cannot be activated")]
    AccountSuspended,
    #[error("account is closed and cannot be activated")]
    AccountClosed,
    #[error(transparent)]
    Handle(#[from] HandleError),
    #[error(transparent)]
    Provisioning(#[from] ProvisioningError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    AccountState(#[from] AccountStateError),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

impl ActivationError {
    /// Stable machine-readable error code for HTTP responses.
    pub fn code(&self) -> &'static str {
        match self {
            Self::AccountNotFound => "account_not_found",
            Self::AccountSuspended => "account_suspended",
            Self::AccountClosed => "account_closed",
            Self::Handle(err) => err.code(),
            Self::Provisioning(_)
            | Self::Database(_)
            | Self::AccountState(_)
            | Self::Serialization(_) => "activation_failed",
        }
    }
}

/// Builds the strictly PII-free JSON payload for `account.activated.v1`.
pub fn build_account_activated_payload(
    account_id: Uuid,
    handle: &str,
    plan_tier: &str,
    activated_at: DateTime<Utc>,
) -> AccountActivatedEventPayload {
    AccountActivatedEventPayload {
        account_id,
        handle: handle.to_owned(),
        plan_tier: plan_tier.to_owned(),
        activated_at,
    }
}

/// Executes full transactional account activation inside a single PostgreSQL transaction.
pub async fn complete_registration_tx(
    db: &PgPool,
    input: CompleteRegistrationInput,
) -> Result<CompletedRegistration, ActivationError> {
    let mut tx = db.begin().await?;
    let completed = complete_registration_in_tx(&mut tx, &input).await?;
    tx.commit().await?;
    Ok(completed)
}

/// Executes full transactional account activation inside a caller-managed transaction.
///
/// Steps performed atomically:
/// 1. Lock `accounts` row, reject `suspended`/`closed`, set `status = 'active'` and
///    `activated_at = COALESCE(activated_at, NOW())`.
/// 2. Claim the handle via `claim_handle_for_account_in_tx` and update `rox_user.username`
///    + `mailbox_handle_claimed_at`.
/// 3. Insert default private `public_profiles` row (`ON CONFLICT DO NOTHING`).
/// 4. Insert 1 TB personal quota into `storage_accounts` (`ON CONFLICT DO NOTHING`).
/// 5. Idempotently insert one PII-free `account.activated.v1` event into `domain_outbox`.
/// 6. Idempotently insert the 5 account `provisioning_operations` slots preserving `operation_id`.
pub async fn complete_registration_in_tx(
    conn: &mut PgConnection,
    input: &CompleteRegistrationInput,
) -> Result<CompletedRegistration, ActivationError> {
    let handle = MailboxHandle::parse_normalized(&input.handle)
        .map_err(|_| HandleError::InvalidOrReserved)?;

    // 1. Lock account row so concurrent activations serialize and never duplicate outbox rows.
    let account_row = sqlx::query(
        r#"
        SELECT status, plan_tier, activated_at
        FROM accounts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(input.account_id)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(account_row) = account_row else {
        return Err(ActivationError::AccountNotFound);
    };

    let status: String = account_row.try_get("status")?;
    match status.as_str() {
        "suspended" => return Err(ActivationError::AccountSuspended),
        "closed" => return Err(ActivationError::AccountClosed),
        "pending" | "active" => {}
        _ => return Err(ActivationError::AccountClosed),
    }

    let updated_account = sqlx::query(
        r#"
        UPDATE accounts
        SET status = 'active',
            activated_at = COALESCE(activated_at, NOW())
        WHERE id = $1
          AND status IN ('pending', 'active')
        RETURNING plan_tier, activated_at
        "#,
    )
    .bind(input.account_id)
    .fetch_one(&mut *conn)
    .await?;

    let plan_tier: String = updated_account.try_get("plan_tier")?;
    let activated_at: DateTime<Utc> = updated_account.try_get("activated_at")?;

    // 2. Claim reserved handle in unified `handles` table and mirror onto `rox_user`.
    let claimed =
        claim_handle_for_account_in_tx(&mut *conn, input.account_id, &handle, input.reservation_id)
            .await?;

    let rox_user_id = match input.rox_user_id {
        Some(id) => Some(id),
        None => {
            sqlx::query_scalar::<_, Uuid>(
                r#"
                SELECT rox_user_id
                FROM account_user_links
                WHERE account_id = $1
                  AND rox_user_id IS NOT NULL
                ORDER BY is_primary DESC, created_at ASC
                LIMIT 1
                "#,
            )
            .bind(input.account_id)
            .fetch_optional(&mut *conn)
            .await?
        }
    };

    if let Some(rox_user_id) = rox_user_id {
        let update_res = sqlx::query(
            r#"
            UPDATE rox_user
            SET username = $2,
                mailbox_handle_claimed_at = COALESCE(mailbox_handle_claimed_at, NOW())
            WHERE id = $1
              AND (mailbox_handle_claimed_at IS NULL OR lower(username) = lower($2))
            "#,
        )
        .bind(rox_user_id)
        .bind(&claimed.normalized)
        .execute(&mut *conn)
        .await;

        match update_res {
            Ok(done) if done.rows_affected() > 0 => {}
            Ok(_) => {
                let user_exists = sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM rox_user WHERE id = $1)",
                )
                .bind(rox_user_id)
                .fetch_one(&mut *conn)
                .await?;
                if user_exists {
                    return Err(ActivationError::Handle(HandleError::HandleChangeDisabled));
                }
            }
            Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
                return Err(ActivationError::Handle(HandleError::AlreadyTaken));
            }
            Err(err) => return Err(ActivationError::Database(err)),
        }
    }

    // 3. Create default private public_profiles row.
    sqlx::query(
        r#"
        INSERT INTO public_profiles (
            owner_kind,
            owner_id,
            visibility,
            allow_indexing,
            show_rox_email,
            dm_policy
        )
        VALUES ('account', $1, 'private', FALSE, FALSE, 'requests')
        ON CONFLICT (owner_kind, owner_id) DO NOTHING
        "#,
    )
    .bind(input.account_id)
    .execute(&mut *conn)
    .await?;

    // 4. Create personal 1 TB storage quota row.
    sqlx::query(
        r#"
        INSERT INTO storage_accounts (
            owner_kind,
            owner_id,
            quota_bytes
        )
        VALUES ('account', $1, $2)
        ON CONFLICT (owner_kind, owner_id) DO NOTHING
        "#,
    )
    .bind(input.account_id)
    .bind(PERSONAL_QUOTA_BYTES)
    .execute(&mut *conn)
    .await?;

    // 5. Idempotently write PII-free `account.activated.v1` event into `domain_outbox`.
    let outbox_event_id = if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id
        FROM domain_outbox
        WHERE aggregate_id = $1
          AND event_type = $2
          AND event_version = $3
        LIMIT 1
        "#,
    )
    .bind(input.account_id)
    .bind(ACCOUNT_ACTIVATED_EVENT_TYPE)
    .bind(ACCOUNT_ACTIVATED_EVENT_VERSION)
    .fetch_optional(&mut *conn)
    .await?
    {
        existing_id
    } else {
        let event_id = Uuid::now_v7();
        let payload = build_account_activated_payload(
            input.account_id,
            &claimed.normalized,
            &plan_tier,
            activated_at,
        );
        let payload_json = serde_json::to_value(&payload)?;

        sqlx::query(
            r#"
            INSERT INTO domain_outbox (
                id,
                event_type,
                event_version,
                aggregate_id,
                payload
            )
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(event_id)
        .bind(ACCOUNT_ACTIVATED_EVENT_TYPE)
        .bind(ACCOUNT_ACTIVATED_EVENT_VERSION)
        .bind(input.account_id)
        .bind(payload_json)
        .execute(&mut *conn)
        .await?;

        event_id
    };

    // 5b. Record the contract transition exactly once per activation outbox event.
    ensure_contract_in_tx(&mut *conn, input.account_id, AccountKind::Human).await?;
    let transition = record_transition_in_tx(
        &mut *conn,
        &TransitionInput {
            account_id: input.account_id,
            operation_id: outbox_event_id,
            action: TransitionAction::Activate,
            actor_account_id: None,
            detail: Some("activation gate completed".to_owned()),
            target_stage: None,
        },
    )
    .await?;
    if !transition.applied {
        return Err(AccountStateError::Invalid(format!(
            "activation transition rejected: {}",
            transition.detail.unwrap_or_default()
        ))
        .into());
    }

    // 6. Seed idempotent provisioning operations preserving immutable `operation_id`.
    let mut operations = Vec::with_capacity(ACCOUNT_PROVISIONING_SLOTS.len());
    for &(resource_kind, slot) in ACCOUNT_PROVISIONING_SLOTS {
        let op = enqueue_operation_in_tx(
            &mut *conn,
            OwnerKind::Account,
            input.account_id,
            resource_kind,
            slot,
        )
        .await?;
        operations.push(op);
    }

    Ok(CompletedRegistration {
        account_id: input.account_id,
        address: handle.email_address(),
        handle: claimed.normalized,
        plan_tier,
        activated_at,
        outbox_event_id,
        operations,
    })
}

/// Outcome of converging an authenticated SSO or session-backed user through
/// the unified account activation and handle-claim gate.
#[derive(Clone, Debug)]
pub struct AuthenticatedHandleActivationResult {
    pub completed: CompletedRegistration,
    pub email: String,
    pub user_profile_id: String,
    pub is_agent: bool,
    pub newly_activated: bool,
}

/// Error returned when an authenticated handle claim / activation cannot complete.
#[derive(Debug, thiserror::Error)]
pub enum AuthenticatedHandleActivationError {
    #[error("invalid account identity")]
    InvalidIdentity,
    #[error("account already claimed a different mailbox handle")]
    AlreadyClaimed,
    #[error("mailbox handle is already taken")]
    Taken,
    #[error(transparent)]
    Activation(#[from] ActivationError),
}

impl AuthenticatedHandleActivationError {
    /// Classifies a [`HandleError`] into the authenticated `PUT /user/handle` contract.
    pub fn from_handle_error(error: HandleError) -> Self {
        match error {
            HandleError::AlreadyTaken
            | HandleError::ReservationExpired
            | HandleError::InvalidOrReserved
            | HandleError::RateLimited => Self::Taken,
            HandleError::AlreadyHasActiveHandle | HandleError::HandleChangeDisabled => {
                Self::AlreadyClaimed
            }
            HandleError::Database(err) => Self::Activation(ActivationError::Database(err)),
        }
    }
}

/// Converges authenticated handle selection (`PUT /user/handle`, used by SSO/OAuth
/// onboarding as well as post-passkey handle selection) onto the exact same
/// transactional activation gate (`complete_registration_in_tx`) as passkey
/// registration completion.
pub async fn activate_or_claim_handle_for_user(
    db: &PgPool,
    fusionauth_user_id: &str,
    handle: &MailboxHandle,
    reservation_id: Option<Uuid>,
) -> Result<AuthenticatedHandleActivationResult, AuthenticatedHandleActivationError> {
    let fusion_uuid = rox_uuid::string_to_uuid(fusionauth_user_id)
        .map_err(|_| AuthenticatedHandleActivationError::InvalidIdentity)?;

    let mut tx = db.begin().await.map_err(ActivationError::Database)?;

    let user_row = sqlx::query(
        r#"
        SELECT email, username, mailbox_handle_claimed_at
        FROM rox_user
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(fusion_uuid)
    .fetch_optional(&mut *tx)
    .await
    .map_err(ActivationError::Database)?;

    let Some(user_row) = user_row else {
        return Err(AuthenticatedHandleActivationError::InvalidIdentity);
    };

    let email: String = user_row
        .try_get("email")
        .map_err(ActivationError::Database)?;
    let existing_username: String = user_row
        .try_get("username")
        .map_err(ActivationError::Database)?;
    let claimed_at: Option<DateTime<Utc>> = user_row
        .try_get("mailbox_handle_claimed_at")
        .map_err(ActivationError::Database)?;

    if claimed_at.is_some() && !existing_username.eq_ignore_ascii_case(handle.as_str()) {
        return Err(AuthenticatedHandleActivationError::AlreadyClaimed);
    }

    let normalized_email = email.trim().to_ascii_lowercase();
    let user_profile_id = format!("macro|{normalized_email}");
    let is_agent = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT COALESCE(
            (SELECT "isAgent" FROM "User" WHERE lower(id) = lower($1) LIMIT 1),
            FALSE
        )
        "#,
    )
    .bind(&user_profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(ActivationError::Database)?;

    let account_id = ensure_account_for_profile_in_tx(
        &mut tx,
        fusion_uuid,
        &user_profile_id,
        AccountStatus::Pending,
        true,
        is_agent,
    )
    .await
    .map_err(|err| {
        ActivationError::AccountState(AccountStateError::Invalid(format!(
            "unable to ensure account link: {err}"
        )))
    })?;

    let already_emitted_activation = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM domain_outbox
            WHERE aggregate_id = $1
              AND event_type = $2
              AND event_version = $3
        )
        "#,
    )
    .bind(account_id)
    .bind(ACCOUNT_ACTIVATED_EVENT_TYPE)
    .bind(ACCOUNT_ACTIVATED_EVENT_VERSION)
    .fetch_one(&mut *tx)
    .await
    .map_err(ActivationError::Database)?;

    let completed = match complete_registration_in_tx(
        &mut tx,
        &CompleteRegistrationInput {
            account_id,
            handle: handle.as_str().to_owned(),
            reservation_id,
            rox_user_id: Some(fusion_uuid),
        },
    )
    .await
    {
        Ok(done) => done,
        Err(ActivationError::Handle(err)) => {
            return Err(AuthenticatedHandleActivationError::from_handle_error(err));
        }
        Err(other) => return Err(AuthenticatedHandleActivationError::Activation(other)),
    };

    sqlx::query(
        "UPDATE rox_user SET signup_confirmed = TRUE WHERE id = $1 AND NOT signup_confirmed",
    )
    .bind(fusion_uuid)
    .execute(&mut *tx)
    .await
    .map_err(ActivationError::Database)?;

    accept_invitation(&mut tx, account_id, &normalized_email)
        .await
        .map_err(ActivationError::Database)?;

    tx.commit().await.map_err(ActivationError::Database)?;

    Ok(AuthenticatedHandleActivationResult {
        completed,
        email: normalized_email,
        user_profile_id,
        is_agent,
        newly_activated: !already_emitted_activation,
    })
}

/// Converges a pending SSO/OAuth account during login callback if the account
/// already owns a valid claimed handle (for example, an account created with a
/// pre-assigned handle or a retry after partial migration). Accounts that have
/// not chosen a handle yet remain ready for `PUT /user/handle` during onboarding.
pub async fn converge_pending_sso_account_if_handle_ready(
    db: &PgPool,
    user_profile_id: &str,
) -> Result<Option<AuthenticatedHandleActivationResult>, ActivationError> {
    let mut tx = db.begin().await?;

    let candidate = sqlx::query(
        r#"
        SELECT
            a.id AS account_id,
            a.status AS account_status,
            r.id AS rox_user_id,
            r.email AS email,
            r.username AS username,
            r.mailbox_handle_claimed_at AS claimed_at,
            (
                SELECT h.normalized
                FROM handles h
                WHERE h.owner_kind = 'account'
                  AND h.account_id = a.id
                  AND h.state = 'active'
                LIMIT 1
            ) AS active_handle
        FROM account_user_links l
        INNER JOIN accounts a ON a.id = l.account_id
        INNER JOIN rox_user r ON r.id = l.rox_user_id
        WHERE lower(l.user_profile_id) = lower($1)
        ORDER BY l.is_primary DESC, l.created_at ASC
        LIMIT 1
        FOR UPDATE OF a, r
        "#,
    )
    .bind(user_profile_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(candidate) = candidate else {
        return Ok(None);
    };

    let account_id: Uuid = candidate.try_get("account_id")?;
    let account_status: String = candidate.try_get("account_status")?;
    let already_emitted_activation = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM domain_outbox
            WHERE aggregate_id = $1
              AND event_type = $2
              AND event_version = $3
        )
        "#,
    )
    .bind(account_id)
    .bind(ACCOUNT_ACTIVATED_EVENT_TYPE)
    .bind(ACCOUNT_ACTIVATED_EVENT_VERSION)
    .fetch_one(&mut *tx)
    .await?;

    if account_status == "active" && already_emitted_activation {
        return Ok(None);
    }
    if !matches!(account_status.as_str(), "pending" | "active") {
        return Ok(None);
    }

    let active_handle: Option<String> = candidate.try_get("active_handle")?;
    let claimed_at: Option<DateTime<Utc>> = candidate.try_get("claimed_at")?;
    let username: String = candidate.try_get("username")?;
    let handle_candidate = active_handle.or_else(|| claimed_at.map(|_| username));
    let Some(raw_handle) = handle_candidate else {
        return Ok(None);
    };
    let Ok(parsed_handle) = MailboxHandle::parse_normalized(&raw_handle) else {
        return Ok(None);
    };

    let rox_user_id: Uuid = candidate.try_get("rox_user_id")?;
    let email: String = candidate.try_get("email")?;
    let normalized_email = email.trim().to_ascii_lowercase();
    let canonical_profile_id = format!("macro|{normalized_email}");
    let is_agent = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT COALESCE(
            (SELECT "isAgent" FROM "User" WHERE lower(id) = lower($1) LIMIT 1),
            FALSE
        )
        "#,
    )
    .bind(&canonical_profile_id)
    .fetch_one(&mut *tx)
    .await?;

    let completed = complete_registration_in_tx(
        &mut tx,
        &CompleteRegistrationInput {
            account_id,
            handle: parsed_handle.into_string(),
            reservation_id: None,
            rox_user_id: Some(rox_user_id),
        },
    )
    .await?;

    sqlx::query(
        "UPDATE rox_user SET signup_confirmed = TRUE WHERE id = $1 AND NOT signup_confirmed",
    )
    .bind(rox_user_id)
    .execute(&mut *tx)
    .await?;

    accept_invitation(&mut tx, account_id, &normalized_email).await?;

    tx.commit().await?;

    Ok(Some(AuthenticatedHandleActivationResult {
        completed,
        email: normalized_email,
        user_profile_id: canonical_profile_id,
        is_agent,
        newly_activated: !already_emitted_activation,
    }))
}

/// Idempotently records `team.created.v1` in `domain_outbox` and initializes team
/// `provisioning_operations` (`drive_folder/team_shared`, `starter_channel/default`)
/// inside the caller's PostgreSQL transaction.
pub async fn record_team_created_outbox_in_tx(
    conn: &mut PgConnection,
    team_id: Uuid,
    handle: &str,
    owner_account_id: Uuid,
) -> Result<RecordedTeamCreation, ActivationError> {
    let normalized_handle = handle.trim().to_ascii_lowercase();

    let outbox_event_id = if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id
        FROM domain_outbox
        WHERE aggregate_id = $1
          AND event_type = $2
          AND event_version = $3
        LIMIT 1
        "#,
    )
    .bind(team_id)
    .bind(TEAM_CREATED_EVENT_TYPE)
    .bind(TEAM_CREATED_EVENT_VERSION)
    .fetch_optional(&mut *conn)
    .await?
    {
        existing_id
    } else {
        let event_id = Uuid::now_v7();
        let payload = TeamCreatedEventPayload {
            team_id,
            handle: normalized_handle.clone(),
            owner_account_id,
        };
        let payload_json = serde_json::to_value(&payload)?;

        sqlx::query(
            r#"
            INSERT INTO domain_outbox (
                id,
                event_type,
                event_version,
                aggregate_id,
                payload
            )
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(event_id)
        .bind(TEAM_CREATED_EVENT_TYPE)
        .bind(TEAM_CREATED_EVENT_VERSION)
        .bind(team_id)
        .bind(payload_json)
        .execute(&mut *conn)
        .await?;

        event_id
    };

    let mut operations = Vec::with_capacity(TEAM_PROVISIONING_SLOTS.len());
    for &(resource_kind, slot) in TEAM_PROVISIONING_SLOTS {
        let op = enqueue_operation_in_tx(&mut *conn, OwnerKind::Team, team_id, resource_kind, slot)
            .await?;
        operations.push(op);
    }

    Ok(RecordedTeamCreation {
        team_id,
        handle: normalized_handle,
        owner_account_id,
        outbox_event_id,
        operations,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use rox_db_client::user::handles::{default_reservation_ttl, reserve_handle};

    use super::*;
    use crate::service::provisioning::{ProvisioningState, ResourceKind};

    #[test]
    fn t06_outbox_activation_payload_contains_only_allowed_non_pii_fields() {
        let account_id = Uuid::now_v7();
        let activated_at = DateTime::parse_from_rfc3339("2026-12-11T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let payload =
            build_account_activated_payload(account_id, "alice", "rox_pilot", activated_at);
        let json = serde_json::to_value(&payload).unwrap();
        let map = json.as_object().expect("payload must be a JSON object");

        let keys: BTreeSet<&str> = map.keys().map(String::as_str).collect();
        let expected: BTreeSet<&str> = ["account_id", "handle", "plan_tier", "activated_at"]
            .into_iter()
            .collect();
        assert_eq!(keys, expected);

        let serialized = serde_json::to_string(&json).unwrap();
        assert!(!serialized.contains('@'));
        assert!(!serialized.contains("email"));
        assert!(!serialized.contains("token"));
        assert!(!serialized.contains("password"));
    }

    async fn connect_test_db() -> Option<PgPool> {
        let database_url = std::env::var("DATABASE_URL").ok()?;
        Some(
            PgPool::connect(&database_url)
                .await
                .expect("connect to DATABASE_URL"),
        )
    }

    async fn cleanup_account_fixture(
        pool: &PgPool,
        account_id: Uuid,
        rox_user_id: Uuid,
        handle: &str,
    ) {
        let _ = sqlx::query(
            "DELETE FROM provisioning_operations WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .execute(pool)
        .await;
        let _ = sqlx::query("DELETE FROM account_resource_receipts WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_desired_resources WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_contracts WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_lifecycle_audit WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM domain_outbox WHERE aggregate_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query(
            "DELETE FROM storage_accounts WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .execute(pool)
        .await;
        let _ = sqlx::query(
            "DELETE FROM public_profiles WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .execute(pool)
        .await;
        let _ = sqlx::query("DELETE FROM handles WHERE normalized = $1 OR account_id = $2")
            .bind(handle)
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_user_links WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM rox_user WHERE id = $1")
            .bind(rox_user_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
    }

    #[tokio::test]
    async fn t06_pg_complete_registration_tx_commits_atomically_is_idempotent_and_has_no_pii() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let account_id = Uuid::now_v7();
        let rox_user_id = Uuid::now_v7();
        let reservation_id = Uuid::now_v7();
        let suffix = &account_id.simple().to_string()[..8];
        let handle = format!("rx04act{suffix}");
        let email = format!("rx04-{suffix}@external.example");
        let profile_id = format!("macro|{email}");
        let stripe_id = format!("cus_rx04_{suffix}");

        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("insert pending account");
        sqlx::query(
            "INSERT INTO rox_user (id, username, stripe_customer_id, email, has_trialed) VALUES ($1, $2, $3, $4, false)",
        )
        .bind(rox_user_id)
        .bind(&email)
        .bind(&stripe_id)
        .bind(&email)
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

        reserve_handle(&pool, &handle, reservation_id, default_reservation_ttl())
            .await
            .expect("reserve handle");

        let first = complete_registration_tx(
            &pool,
            CompleteRegistrationInput {
                account_id,
                handle: handle.to_uppercase(),
                reservation_id: Some(reservation_id),
                rox_user_id: Some(rox_user_id),
            },
        )
        .await
        .expect("transactional activation commits");

        assert_eq!(first.account_id, account_id);
        assert_eq!(first.handle, handle);
        assert_eq!(first.address, format!("{handle}@rox.one"));
        assert_eq!(first.plan_tier, "rox_pilot");
        assert_eq!(first.operations.len(), 6);

        // Verify accounts row activated.
        let account_row = sqlx::query("SELECT status, activated_at FROM accounts WHERE id = $1")
            .bind(account_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(account_row.get::<String, _>("status"), "active");
        assert!(
            account_row
                .get::<Option<DateTime<Utc>>, _>("activated_at")
                .is_some()
        );

        // Verify rox_user username + mailbox_handle_claimed_at updated.
        let mu_row =
            sqlx::query("SELECT username, mailbox_handle_claimed_at FROM rox_user WHERE id = $1")
                .bind(rox_user_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(mu_row.get::<String, _>("username"), handle);
        assert!(
            mu_row
                .get::<Option<DateTime<Utc>>, _>("mailbox_handle_claimed_at")
                .is_some()
        );

        // Verify closed public_profiles defaults.
        let profile_row = sqlx::query(
            "SELECT visibility, allow_indexing, show_rox_email, dm_policy FROM public_profiles WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(profile_row.get::<String, _>("visibility"), "private");
        assert!(!profile_row.get::<bool, _>("allow_indexing"));
        assert!(!profile_row.get::<bool, _>("show_rox_email"));
        assert_eq!(profile_row.get::<String, _>("dm_policy"), "requests");

        // Verify 1 TB personal quota in storage_accounts.
        let quota_bytes: i64 = sqlx::query_scalar(
            "SELECT quota_bytes FROM storage_accounts WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(quota_bytes, PERSONAL_QUOTA_BYTES);

        // Verify domain_outbox contains exactly 1 PII-free account.activated.v1 event.
        let outbox_rows = sqlx::query(
            "SELECT id, event_type, event_version, payload FROM domain_outbox WHERE aggregate_id = $1",
        )
        .bind(account_id)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(outbox_rows.len(), 1);
        assert_eq!(
            outbox_rows[0].get::<String, _>("event_type"),
            "account.activated"
        );
        assert_eq!(outbox_rows[0].get::<i32, _>("event_version"), 1);
        let outbox_payload: serde_json::Value = outbox_rows[0].get("payload");
        let payload_keys: BTreeSet<&str> = outbox_payload
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            payload_keys,
            BTreeSet::from(["account_id", "handle", "plan_tier", "activated_at"])
        );
        assert!(!outbox_payload.to_string().contains(&email));

        // Verify idempotent repeat call produces zero duplicate outbox events and stable operation_ids.
        let first_op_ids: HashMap<(ResourceKind, String), Uuid> = first
            .operations
            .iter()
            .map(|op| ((op.resource_kind, op.slot.clone()), op.operation_id))
            .collect();

        let second = complete_registration_tx(
            &pool,
            CompleteRegistrationInput {
                account_id,
                handle: handle.clone(),
                reservation_id: Some(reservation_id),
                rox_user_id: Some(rox_user_id),
            },
        )
        .await
        .expect("repeat activation is idempotent");

        assert_eq!(second.outbox_event_id, first.outbox_event_id);
        for op in &second.operations {
            assert_eq!(op.state, ProvisioningState::Pending);
            assert_eq!(
                first_op_ids.get(&(op.resource_kind, op.slot.clone())),
                Some(&op.operation_id)
            );
        }

        let outbox_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM domain_outbox WHERE aggregate_id = $1")
                .bind(account_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(outbox_count, 1);

        cleanup_account_fixture(&pool, account_id, rox_user_id, &handle).await;
    }

    #[tokio::test]
    async fn t06_pg_complete_registration_tx_rolls_back_all_changes_on_handle_failure_or_closed_account()
     {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let account_id = Uuid::now_v7();
        let rox_user_id = Uuid::now_v7();
        let wrong_reservation_id = Uuid::now_v7();
        let suffix = &account_id.simple().to_string()[..8];
        let handle = format!("rx04rb{suffix}");
        let email = format!("rx04rb-{suffix}@external.example");
        let profile_id = format!("macro|{email}");
        let stripe_id = format!("cus_rx04rb_{suffix}");

        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO rox_user (id, username, stripe_customer_id, email, has_trialed) VALUES ($1, $2, $3, $4, false)",
        )
        .bind(rox_user_id)
        .bind(&email)
        .bind(&stripe_id)
        .bind(&email)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(account_id)
        .bind(rox_user_id)
        .bind(&profile_id)
        .execute(&pool)
        .await
        .unwrap();

        // Failing step 2 (reservation doesn't exist/expired) MUST roll back step 1 (accounts.status)
        // and leave 0 rows in public_profiles, storage_accounts, domain_outbox, provisioning_operations.
        let err = complete_registration_tx(
            &pool,
            CompleteRegistrationInput {
                account_id,
                handle: handle.clone(),
                reservation_id: Some(wrong_reservation_id),
                rox_user_id: Some(rox_user_id),
            },
        )
        .await
        .expect_err("unreserved handle claim with reservation_id must fail");
        assert!(matches!(
            err,
            ActivationError::Handle(HandleError::ReservationExpired)
        ));

        let status: String = sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
            .bind(account_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        let activated_at: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT activated_at FROM accounts WHERE id = $1")
                .bind(account_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, "pending");
        assert!(activated_at.is_none());

        let profile_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM public_profiles WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let storage_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM storage_accounts WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let outbox_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM domain_outbox WHERE aggregate_id = $1")
                .bind(account_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let prov_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM provisioning_operations WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(profile_count, 0);
        assert_eq!(storage_count, 0);
        assert_eq!(outbox_count, 0);
        assert_eq!(prov_count, 0);

        // Suspended and closed accounts are explicitly rejected.
        for (bad_status, expect_suspended) in [("suspended", true), ("closed", false)] {
            sqlx::query("UPDATE accounts SET status = $2 WHERE id = $1")
                .bind(account_id)
                .bind(bad_status)
                .execute(&pool)
                .await
                .unwrap();
            let err = complete_registration_tx(
                &pool,
                CompleteRegistrationInput {
                    account_id,
                    handle: handle.clone(),
                    reservation_id: None,
                    rox_user_id: Some(rox_user_id),
                },
            )
            .await
            .expect_err("suspended/closed account cannot activate");
            if expect_suspended {
                assert!(matches!(err, ActivationError::AccountSuspended));
            } else {
                assert!(matches!(err, ActivationError::AccountClosed));
            }
        }

        cleanup_account_fixture(&pool, account_id, rox_user_id, &handle).await;
    }

    #[tokio::test]
    async fn t06_pg_record_team_created_outbox_in_tx_is_idempotent() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let team_id = Uuid::now_v7();
        let owner_account_id = Uuid::now_v7();
        let handle = format!("rx04team{}", &team_id.simple().to_string()[..6]);

        let mut tx1 = pool.begin().await.unwrap();
        let first = record_team_created_outbox_in_tx(&mut tx1, team_id, &handle, owner_account_id)
            .await
            .expect("record team.created.v1");
        tx1.commit().await.unwrap();
        assert_eq!(first.operations.len(), 2);

        let mut tx2 = pool.begin().await.unwrap();
        let second = record_team_created_outbox_in_tx(&mut tx2, team_id, &handle, owner_account_id)
            .await
            .expect("repeat team.created.v1 is idempotent");
        tx2.commit().await.unwrap();

        assert_eq!(second.outbox_event_id, first.outbox_event_id);
        for (a, b) in first.operations.iter().zip(second.operations.iter()) {
            assert_eq!(a.operation_id, b.operation_id);
        }

        let _ = sqlx::query(
            "DELETE FROM provisioning_operations WHERE owner_kind = 'team' AND owner_id = $1",
        )
        .bind(team_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM domain_outbox WHERE aggregate_id = $1")
            .bind(team_id)
            .execute(&pool)
            .await;
    }

    #[test]
    fn sso_handle_activation_uses_1tb_quota_and_maps_handle_conflicts_cleanly() {
        assert_eq!(PERSONAL_QUOTA_BYTES, 1_099_511_627_776);
        assert_eq!(ACCOUNT_PROVISIONING_SLOTS.len(), 6);
        assert!(matches!(
            AuthenticatedHandleActivationError::from_handle_error(HandleError::AlreadyTaken),
            AuthenticatedHandleActivationError::Taken
        ));
        assert!(matches!(
            AuthenticatedHandleActivationError::from_handle_error(HandleError::ReservationExpired),
            AuthenticatedHandleActivationError::Taken
        ));
        assert!(matches!(
            AuthenticatedHandleActivationError::from_handle_error(
                HandleError::AlreadyHasActiveHandle
            ),
            AuthenticatedHandleActivationError::AlreadyClaimed
        ));
        assert!(matches!(
            AuthenticatedHandleActivationError::from_handle_error(
                HandleError::HandleChangeDisabled
            ),
            AuthenticatedHandleActivationError::AlreadyClaimed
        ));
    }

    #[tokio::test]
    async fn sso_pending_account_claiming_handle_converges_to_active_with_quota_outbox_and_slots() {
        let Some(pool) = connect_test_db().await else {
            return;
        };

        let account_id = Uuid::now_v7();
        let rox_user_id = Uuid::now_v7();
        let suffix = &account_id.simple().to_string()[..8];
        let handle_str = format!("ssoact{suffix}");
        let email = format!("sso-{suffix}@example.com");
        let profile_id = format!("macro|{email}");
        let stripe_id = format!("cus_sso_{suffix}");

        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO rox_user (id, username, stripe_customer_id, email, has_trialed, signup_confirmed) VALUES ($1, $2, $3, $4, false, false)",
        )
        .bind(rox_user_id)
        .bind(&email)
        .bind(&stripe_id)
        .bind(&email)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(account_id)
        .bind(rox_user_id)
        .bind(&profile_id)
        .execute(&pool)
        .await
        .unwrap();

        let parsed = MailboxHandle::parse_normalized(&handle_str).unwrap();
        let outcome =
            activate_or_claim_handle_for_user(&pool, &rox_user_id.to_string(), &parsed, None)
                .await
                .expect("SSO handle selection activates pending account");
        assert!(outcome.newly_activated);
        assert_eq!(outcome.completed.account_id, account_id);
        assert_eq!(outcome.completed.operations.len(), 6);

        let status: String = sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
            .bind(account_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(status, "active");

        let quota_bytes: i64 = sqlx::query_scalar(
            "SELECT quota_bytes FROM storage_accounts WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(quota_bytes, 1_099_511_627_776);

        let repeat =
            activate_or_claim_handle_for_user(&pool, &rox_user_id.to_string(), &parsed, None)
                .await
                .expect("repeating same handle claim is idempotent");
        assert!(!repeat.newly_activated);

        cleanup_account_fixture(&pool, account_id, rox_user_id, &handle_str).await;
    }
}
