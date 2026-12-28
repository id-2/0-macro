//! Unified handle registry for accounts and Teams (RX-03).
//!
//! Enforces one global case-insensitive namespace shared across personal
//! `@rox.one` handles, public `rox.one/@<handle>` profiles, and `Team` handles,
//! with 15-minute registration reservations, permanent retirement of used
//! handles, and no silent suffixing on conflicts.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use rox_user_id::handle::MailboxHandle;
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

/// Check ownership before writing a legacy claim marker or issuing a new mailbox.
/// An existing registry row wins over the legacy marker. Hold the user row until
/// the caller finishes, so a concurrent re-key cannot transfer that evidence.
pub async fn owns_protected_handle_in_tx(
    conn: &mut PgConnection,
    user_id: Uuid,
    handle: &MailboxHandle,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query_scalar!(
        r#"
        SELECT u.id
        FROM rox_user u
        LEFT JOIN handles h ON h.normalized = $2
        WHERE u.id = $1 AND (
            (h.normalized IS NULL AND u.mailbox_handle_claimed_at IS NOT NULL
             AND lower(u.username) = $2)
            OR (h.state = 'active' AND h.owner_kind = 'account' AND EXISTS (
                SELECT 1 FROM account_user_links l
                WHERE l.account_id = h.account_id AND l.rox_user_id = u.id
            ))
        )
        FOR UPDATE OF u
        "#,
        user_id,
        handle.as_str(),
    )
    .fetch_optional(conn)
    .await?
    .is_some())
}

/// Default registration reservation TTL: 15 minutes.
pub const DEFAULT_RESERVATION_TTL_SECS: i64 = 15 * 60;

/// Returns the default 15-minute handle reservation duration.
pub fn default_reservation_ttl() -> Duration {
    Duration::seconds(DEFAULT_RESERVATION_TTL_SECS)
}

/// Principal category owning or reserving a handle in the unified registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleOwnerKind {
    /// Immutable human account (`accounts.id`).
    Account,
    /// User-created `Team` (`team_id`).
    Team,
    /// Unassigned registration hold, retired tombstone, or system route.
    Reserved,
}

impl HandleOwnerKind {
    /// Database text representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Team => "team",
            Self::Reserved => "reserved",
        }
    }

    /// Parses a database owner kind string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "account" => Some(Self::Account),
            "team" => Some(Self::Team),
            "reserved" => Some(Self::Reserved),
            _ => None,
        }
    }
}

/// Lifecycle state of a handle row in `handles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleState {
    /// Temporarily held by an in-progress registration attempt until `expires_at`.
    Reserved,
    /// Permanently claimed by an active `Account` or `Team`.
    Active,
    /// Permanently retired after closure/deletion; cannot be re-claimed.
    Retired,
    /// System-reserved route or service name.
    SystemReserved,
}

impl HandleState {
    /// Database text representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::Active => "active",
            Self::Retired => "retired",
            Self::SystemReserved => "system_reserved",
        }
    }

    /// Parses a database state string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "reserved" => Some(Self::Reserved),
            "active" => Some(Self::Active),
            "retired" => Some(Self::Retired),
            "system_reserved" => Some(Self::SystemReserved),
            _ => None,
        }
    }
}

/// Why a handle reservation, extension, or claim could not be completed.
#[derive(Debug, thiserror::Error)]
pub enum HandleError {
    /// Handle failed grammar validation or matched a reserved route/name.
    #[error("invalid or reserved handle")]
    InvalidOrReserved,
    /// Handle is active, retired, system-reserved, or held by another active reservation.
    #[error("handle is already taken")]
    AlreadyTaken,
    /// Caller's reservation expired or was superseded after expiring.
    #[error("handle reservation has expired")]
    ReservationExpired,
    /// The account or team already owns an active handle.
    #[error("owner already has an active handle")]
    AlreadyHasActiveHandle,
    /// Changing an already-active handle is disabled.
    #[error("changing an active handle is disabled")]
    HandleChangeDisabled,
    /// Caller exceeded the handle reservation rate limit.
    #[error("too many handle requests")]
    RateLimited,
    /// Database persistence failure.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl HandleError {
    /// Stable machine-readable error code for API responses.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidOrReserved => "handle_invalid_or_reserved",
            Self::AlreadyTaken => "handle_taken",
            Self::ReservationExpired => "handle_reservation_expired",
            Self::AlreadyHasActiveHandle => "handle_already_claimed",
            Self::HandleChangeDisabled => "handle_change_disabled",
            Self::RateLimited => "handle_rate_limited",
            Self::Database(_) => "handle_error",
        }
    }
}

/// A live registration reservation for a canonical lowercase handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandleReservation {
    /// Canonical lowercase handle.
    pub handle: String,
    /// Reservation identifier tied to the registration attempt.
    pub reservation_id: Uuid,
    /// Timestamp when the hold expires if not extended or claimed.
    pub expires_at: DateTime<Utc>,
    /// Monotonic optimistic-concurrency version of the handle row.
    pub version: i64,
}

/// Full handle row from the unified `handles` registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandleRecord {
    /// Canonical lowercase handle.
    pub normalized: String,
    /// Owner kind (`account`, `team`, or `reserved`).
    pub owner_kind: HandleOwnerKind,
    /// Owning immutable `account_id`, if active for a human account.
    pub account_id: Option<Uuid>,
    /// Owning `team_id`, if active for a Team.
    pub team_id: Option<Uuid>,
    /// Reservation id that currently holds or promoted the handle.
    pub reservation_id: Option<Uuid>,
    /// Current lifecycle state.
    pub state: HandleState,
    /// Expiration timestamp when `state == Reserved`.
    pub expires_at: Option<DateTime<Utc>>,
    /// Monotonic row version.
    pub version: i64,
}

fn decode_handle_row(row: &sqlx::postgres::PgRow) -> Result<HandleRecord, sqlx::Error> {
    let owner_kind_str: String = row.try_get("owner_kind")?;
    let state_str: String = row.try_get("state")?;
    let owner_kind = HandleOwnerKind::parse(&owner_kind_str).ok_or_else(|| {
        sqlx::Error::Decode(format!("unknown owner_kind: {owner_kind_str}").into())
    })?;
    let state = HandleState::parse(&state_str)
        .ok_or_else(|| sqlx::Error::Decode(format!("unknown handle state: {state_str}").into()))?;

    Ok(HandleRecord {
        normalized: row.try_get("normalized")?,
        owner_kind,
        account_id: row.try_get("account_id")?,
        team_id: row.try_get("team_id")?,
        reservation_id: row.try_get("reservation_id")?,
        state,
        expires_at: row.try_get("expires_at")?,
        version: row.try_get("version")?,
    })
}

fn is_active_owner_unique_violation(error: &sqlx::Error) -> bool {
    let sqlx::Error::Database(db_err) = error else {
        return false;
    };
    db_err.is_unique_violation()
        && matches!(
            db_err.constraint(),
            Some("idx_handles_active_account" | "idx_handles_active_team")
        )
}

/// Atomically reserves `normalized_handle` for `reservation_id` with the given `ttl`.
///
/// Overwrites an expired reservation (`state = 'reserved' AND expires_at <= NOW()`)
/// or idempotently refreshes an existing reservation owned by the same `reservation_id`.
/// Fails with [`HandleError::AlreadyTaken`] if the handle is active, retired,
/// system-reserved, held by another unexpired reservation, or already present in
/// legacy `rox_user.username`.
pub async fn reserve_handle(
    db: &PgPool,
    normalized_handle: &str,
    reservation_id: Uuid,
    ttl: Duration,
) -> Result<HandleReservation, HandleError> {
    let handle = MailboxHandle::parse_claim(normalized_handle)
        .map_err(|_| HandleError::InvalidOrReserved)?;
    let ttl_secs = ttl.num_seconds().max(1) as f64;

    let mut tx = db.begin().await?;

    let legacy_taken = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM rox_user
            WHERE lower(username) = $1
        )
        "#,
    )
    .bind(handle.as_str())
    .fetch_one(&mut *tx)
    .await?;

    if legacy_taken {
        return Err(HandleError::AlreadyTaken);
    }

    let row = sqlx::query(
        r#"
        INSERT INTO handles (
            normalized,
            owner_kind,
            account_id,
            team_id,
            reservation_id,
            state,
            expires_at,
            version,
            created_at,
            updated_at
        )
        VALUES (
            $1,
            'reserved',
            NULL,
            NULL,
            $2,
            'reserved',
            NOW() + ($3 * INTERVAL '1 second'),
            1,
            NOW(),
            NOW()
        )
        ON CONFLICT (normalized) DO UPDATE
        SET owner_kind = 'reserved',
            account_id = NULL,
            team_id = NULL,
            reservation_id = EXCLUDED.reservation_id,
            state = 'reserved',
            expires_at = EXCLUDED.expires_at,
            version = handles.version + 1,
            updated_at = NOW()
        WHERE handles.state = 'reserved'
          AND (
              handles.expires_at IS NULL
              OR handles.expires_at <= NOW()
              OR handles.reservation_id = EXCLUDED.reservation_id
          )
        RETURNING expires_at, version
        "#,
    )
    .bind(handle.as_str())
    .bind(reservation_id)
    .bind(ttl_secs)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = row else {
        return Err(HandleError::AlreadyTaken);
    };

    let expires_at: DateTime<Utc> = row.try_get("expires_at")?;
    let version: i64 = row.try_get("version")?;

    tx.commit().await?;

    Ok(HandleReservation {
        handle: handle.into_string(),
        reservation_id,
        expires_at,
        version,
    })
}

/// Extends an unexpired reservation on confirmed registration progress.
///
/// Rejects with [`HandleError::ReservationExpired`] if the reservation expired
/// or was taken over by another attempt.
pub async fn extend_reservation(
    db: &PgPool,
    normalized_handle: &str,
    reservation_id: Uuid,
    ttl: Duration,
) -> Result<HandleReservation, HandleError> {
    let handle = MailboxHandle::parse_claim(normalized_handle)
        .map_err(|_| HandleError::InvalidOrReserved)?;
    let ttl_secs = ttl.num_seconds().max(1) as f64;

    let row = sqlx::query(
        r#"
        UPDATE handles
        SET expires_at = NOW() + ($3 * INTERVAL '1 second'),
            version = version + 1,
            updated_at = NOW()
        WHERE normalized = $1
          AND state = 'reserved'
          AND reservation_id = $2
          AND expires_at > NOW()
        RETURNING expires_at, version
        "#,
    )
    .bind(handle.as_str())
    .bind(reservation_id)
    .bind(ttl_secs)
    .fetch_optional(db)
    .await?;

    let Some(row) = row else {
        return Err(HandleError::ReservationExpired);
    };

    Ok(HandleReservation {
        handle: handle.into_string(),
        reservation_id,
        expires_at: row.try_get("expires_at")?,
        version: row.try_get("version")?,
    })
}

/// Atomically claims `handle` for `account_id` inside an existing PostgreSQL transaction.
///
/// Enforces:
/// - at most one active handle per `account_id` (re-claiming the same handle is idempotent;
///   attempting to claim a different handle returns [`HandleError::HandleChangeDisabled`]);
/// - when `reservation_id_opt` is `Some`, the reservation must still belong to that id and
///   be unexpired;
/// - never reuses `retired` or `system_reserved` handles and never generates a suffixed handle.
pub async fn claim_handle_for_account_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    handle: &MailboxHandle,
    reservation_id_opt: Option<Uuid>,
) -> Result<HandleRecord, HandleError> {
    if let Some(existing_row) = sqlx::query(
        r#"
        SELECT normalized, owner_kind, account_id, team_id, reservation_id, state, expires_at, version
        FROM handles
        WHERE account_id = $1
          AND state = 'active'
        FOR UPDATE
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?
    {
        let existing = decode_handle_row(&existing_row)?;
        if existing.normalized == handle.as_str() {
            return Ok(existing);
        }
        return Err(HandleError::HandleChangeDisabled);
    }

    // Reconcile an already claimed legacy mailbox only for its linked account.
    // This indexed lookup keeps SSO recovery separate from normal admission.
    if handle.reserved_for_claim() {
        let owns_legacy_mailbox = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM account_user_links l
                JOIN rox_user mu ON mu.id = l.rox_user_id
                WHERE l.account_id = $2
                  AND lower(mu.username) = $1
                  AND mu.mailbox_handle_claimed_at IS NOT NULL
            )
            "#,
        )
        .bind(handle.as_str())
        .bind(account_id)
        .fetch_one(&mut *conn)
        .await?;

        if !owns_legacy_mailbox {
            return Err(HandleError::InvalidOrReserved);
        }
    } else {
        let legacy_conflict = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM rox_user mu
                WHERE lower(mu.username) = $1
                  AND NOT EXISTS (
                      SELECT 1
                      FROM account_user_links l
                      WHERE l.rox_user_id = mu.id
                        AND l.account_id = $2
                  )
            )
            "#,
        )
        .bind(handle.as_str())
        .bind(account_id)
        .fetch_one(&mut *conn)
        .await?;

        if legacy_conflict {
            return Err(HandleError::AlreadyTaken);
        }
    }

    if let Some(reservation_id) = reservation_id_opt {
        let updated = sqlx::query(
            r#"
            UPDATE handles
            SET owner_kind = 'account',
                account_id = $2,
                team_id = NULL,
                reservation_id = $3,
                state = 'active',
                expires_at = NULL,
                version = version + 1,
                updated_at = NOW()
            WHERE normalized = $1
              AND state = 'reserved'
              AND reservation_id = $3
              AND expires_at > NOW()
            RETURNING normalized, owner_kind, account_id, team_id, reservation_id, state, expires_at, version
            "#,
        )
        .bind(handle.as_str())
        .bind(account_id)
        .bind(reservation_id)
        .fetch_optional(&mut *conn)
        .await;

        match updated {
            Ok(Some(row)) => return Ok(decode_handle_row(&row)?),
            Ok(None) => {
                let current_state = sqlx::query_scalar::<_, String>(
                    r#"
                    SELECT state
                    FROM handles
                    WHERE normalized = $1
                    "#,
                )
                .bind(handle.as_str())
                .fetch_optional(&mut *conn)
                .await?;

                return match current_state.as_deref() {
                    Some("active" | "retired" | "system_reserved") => {
                        Err(HandleError::AlreadyTaken)
                    }
                    _ => Err(HandleError::ReservationExpired),
                };
            }
            Err(error) if is_active_owner_unique_violation(&error) => {
                return Err(HandleError::AlreadyHasActiveHandle);
            }
            Err(error) => return Err(HandleError::Database(error)),
        }
    }

    let claimed = sqlx::query(
        r#"
        INSERT INTO handles (
            normalized,
            owner_kind,
            account_id,
            team_id,
            reservation_id,
            state,
            expires_at,
            version,
            created_at,
            updated_at
        )
        VALUES ($1, 'account', $2, NULL, NULL, 'active', NULL, 1, NOW(), NOW())
        ON CONFLICT (normalized) DO UPDATE
        SET owner_kind = 'account',
            account_id = EXCLUDED.account_id,
            team_id = NULL,
            reservation_id = NULL,
            state = 'active',
            expires_at = NULL,
            version = handles.version + 1,
            updated_at = NOW()
        WHERE handles.state = 'reserved'
          AND (handles.expires_at IS NULL OR handles.expires_at <= NOW())
        RETURNING normalized, owner_kind, account_id, team_id, reservation_id, state, expires_at, version
        "#,
    )
    .bind(handle.as_str())
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await;

    match claimed {
        Ok(Some(row)) => Ok(decode_handle_row(&row)?),
        Ok(None) => Err(HandleError::AlreadyTaken),
        Err(error) if is_active_owner_unique_violation(&error) => {
            Err(HandleError::AlreadyHasActiveHandle)
        }
        Err(error) => Err(HandleError::Database(error)),
    }
}

/// Atomically claims `normalized_handle` for `account_id` in its own transaction.
pub async fn claim_handle_for_account(
    db: &PgPool,
    account_id: Uuid,
    normalized_handle: &str,
    reservation_id_opt: Option<Uuid>,
) -> Result<HandleRecord, HandleError> {
    let handle = MailboxHandle::parse_normalized(normalized_handle)
        .map_err(|_| HandleError::InvalidOrReserved)?;
    let mut tx = db.begin().await?;
    let record =
        claim_handle_for_account_in_tx(&mut tx, account_id, &handle, reservation_id_opt).await?;
    tx.commit().await?;
    Ok(record)
}

/// Atomically claims `handle` for `team_id` inside an existing PostgreSQL transaction.
pub async fn claim_handle_for_team_in_tx(
    conn: &mut PgConnection,
    team_id: Uuid,
    handle: &MailboxHandle,
) -> Result<HandleRecord, HandleError> {
    if let Some(existing_row) = sqlx::query(
        r#"
        SELECT normalized, owner_kind, account_id, team_id, reservation_id, state, expires_at, version
        FROM handles
        WHERE team_id = $1
          AND state = 'active'
        FOR UPDATE
        "#,
    )
    .bind(team_id)
    .fetch_optional(&mut *conn)
    .await?
    {
        let existing = decode_handle_row(&existing_row)?;
        if existing.normalized == handle.as_str() {
            return Ok(existing);
        }
        return Err(HandleError::HandleChangeDisabled);
    }

    if handle.reserved_for_claim() {
        return Err(HandleError::InvalidOrReserved);
    }

    let legacy_taken = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM rox_user
            WHERE lower(username) = $1
        )
        "#,
    )
    .bind(handle.as_str())
    .fetch_one(&mut *conn)
    .await?;

    if legacy_taken {
        return Err(HandleError::AlreadyTaken);
    }

    let claimed = sqlx::query(
        r#"
        INSERT INTO handles (
            normalized,
            owner_kind,
            account_id,
            team_id,
            reservation_id,
            state,
            expires_at,
            version,
            created_at,
            updated_at
        )
        VALUES ($1, 'team', NULL, $2, NULL, 'active', NULL, 1, NOW(), NOW())
        ON CONFLICT (normalized) DO UPDATE
        SET owner_kind = 'team',
            account_id = NULL,
            team_id = EXCLUDED.team_id,
            reservation_id = NULL,
            state = 'active',
            expires_at = NULL,
            version = handles.version + 1,
            updated_at = NOW()
        WHERE handles.state = 'reserved'
          AND (handles.expires_at IS NULL OR handles.expires_at <= NOW())
        RETURNING normalized, owner_kind, account_id, team_id, reservation_id, state, expires_at, version
        "#,
    )
    .bind(handle.as_str())
    .bind(team_id)
    .fetch_optional(&mut *conn)
    .await;

    match claimed {
        Ok(Some(row)) => Ok(decode_handle_row(&row)?),
        Ok(None) => Err(HandleError::AlreadyTaken),
        Err(error) if is_active_owner_unique_violation(&error) => {
            Err(HandleError::AlreadyHasActiveHandle)
        }
        Err(error) => Err(HandleError::Database(error)),
    }
}

/// Atomically claims `normalized_handle` for `team_id` in its own transaction.
pub async fn claim_handle_for_team(
    db: &PgPool,
    team_id: Uuid,
    normalized_handle: &str,
) -> Result<HandleRecord, HandleError> {
    let handle = MailboxHandle::parse_normalized(normalized_handle)
        .map_err(|_| HandleError::InvalidOrReserved)?;
    let mut tx = db.begin().await?;
    let record = claim_handle_for_team_in_tx(&mut tx, team_id, &handle).await?;
    tx.commit().await?;
    Ok(record)
}

/// Permanently retires a handle so it can never be reassigned to another owner.
pub async fn retire_handle(
    db: &PgPool,
    normalized_handle: &str,
) -> Result<Option<HandleRecord>, HandleError> {
    let normalized = normalized_handle.trim().to_ascii_lowercase();
    let row = sqlx::query(
        r#"
        UPDATE handles
        SET state = 'retired',
            owner_kind = 'reserved',
            account_id = NULL,
            team_id = NULL,
            reservation_id = NULL,
            expires_at = NULL,
            version = version + 1,
            updated_at = NOW()
        WHERE normalized = $1
          AND state IN ('active', 'reserved')
        RETURNING normalized, owner_kind, account_id, team_id, reservation_id, state, expires_at, version
        "#,
    )
    .bind(normalized)
    .fetch_optional(db)
    .await?;

    match row {
        Some(row) => Ok(Some(decode_handle_row(&row)?)),
        None => Ok(None),
    }
}

/// Pure in-memory mirror of the `handles` table for deterministic unit tests (T05).
///
/// Enforces the exact same namespace, reservation TTL, single-active-owner,
/// non-reusable retirement, and case-normalization invariants as the PostgreSQL
/// registry without requiring a live database or real-time sleeps.
#[derive(Clone, Debug, Default)]
pub struct HandleRegistryEngine {
    records: HashMap<String, HandleRecord>,
    active_by_account: HashMap<Uuid, String>,
    active_by_team: HashMap<Uuid, String>,
}

impl HandleRegistryEngine {
    /// Creates an empty registry engine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds a database-level `system_reserved` handle row.
    pub fn seed_system_reserved(&mut self, handle: &str) {
        let normalized = handle.trim().to_ascii_lowercase();
        self.records.insert(
            normalized.clone(),
            HandleRecord {
                normalized,
                owner_kind: HandleOwnerKind::Reserved,
                account_id: None,
                team_id: None,
                reservation_id: None,
                state: HandleState::SystemReserved,
                expires_at: None,
                version: 1,
            },
        );
    }

    /// Reserves `raw_handle` for `reservation_id` until `now + ttl`.
    pub fn reserve_handle(
        &mut self,
        raw_handle: &str,
        reservation_id: Uuid,
        ttl: Duration,
        now: DateTime<Utc>,
    ) -> Result<HandleReservation, HandleError> {
        let handle =
            MailboxHandle::parse_claim(raw_handle).map_err(|_| HandleError::InvalidOrReserved)?;
        let normalized = handle.into_string();
        let ttl = Duration::seconds(ttl.num_seconds().max(1));
        let expires_at = now + ttl;

        match self.records.get_mut(&normalized) {
            None => {
                self.records.insert(
                    normalized.clone(),
                    HandleRecord {
                        normalized: normalized.clone(),
                        owner_kind: HandleOwnerKind::Reserved,
                        account_id: None,
                        team_id: None,
                        reservation_id: Some(reservation_id),
                        state: HandleState::Reserved,
                        expires_at: Some(expires_at),
                        version: 1,
                    },
                );
                Ok(HandleReservation {
                    handle: normalized,
                    reservation_id,
                    expires_at,
                    version: 1,
                })
            }
            Some(existing) => {
                if existing.state != HandleState::Reserved {
                    return Err(HandleError::AlreadyTaken);
                }

                let expired = existing.expires_at.is_none_or(|ts| ts <= now);
                let same_owner = existing.reservation_id == Some(reservation_id);
                if !expired && !same_owner {
                    return Err(HandleError::AlreadyTaken);
                }

                existing.owner_kind = HandleOwnerKind::Reserved;
                existing.account_id = None;
                existing.team_id = None;
                existing.reservation_id = Some(reservation_id);
                existing.state = HandleState::Reserved;
                existing.expires_at = Some(expires_at);
                existing.version += 1;

                Ok(HandleReservation {
                    handle: normalized,
                    reservation_id,
                    expires_at,
                    version: existing.version,
                })
            }
        }
    }

    /// Extends an unexpired reservation owned by `reservation_id`.
    pub fn extend_reservation(
        &mut self,
        raw_handle: &str,
        reservation_id: Uuid,
        ttl: Duration,
        now: DateTime<Utc>,
    ) -> Result<HandleReservation, HandleError> {
        let handle =
            MailboxHandle::parse_claim(raw_handle).map_err(|_| HandleError::InvalidOrReserved)?;
        let normalized = handle.into_string();
        let ttl = Duration::seconds(ttl.num_seconds().max(1));

        let Some(existing) = self.records.get_mut(&normalized) else {
            return Err(HandleError::ReservationExpired);
        };

        let is_live = existing.state == HandleState::Reserved
            && existing.reservation_id == Some(reservation_id)
            && existing.expires_at.is_some_and(|ts| ts > now);
        if !is_live {
            return Err(HandleError::ReservationExpired);
        }

        let expires_at = now + ttl;
        existing.expires_at = Some(expires_at);
        existing.version += 1;

        Ok(HandleReservation {
            handle: normalized,
            reservation_id,
            expires_at,
            version: existing.version,
        })
    }

    /// Claims `raw_handle` for an immutable human account.
    pub fn claim_handle_for_account(
        &mut self,
        account_id: Uuid,
        raw_handle: &str,
        reservation_id_opt: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> Result<HandleRecord, HandleError> {
        let handle = MailboxHandle::parse_normalized(raw_handle)
            .map_err(|_| HandleError::InvalidOrReserved)?;
        let blocked = handle.reserved_for_claim();
        let normalized = handle.into_string();

        if let Some(current_active) = self.active_by_account.get(&account_id) {
            if current_active == &normalized {
                return Ok(self.records[current_active].clone());
            }
            return Err(HandleError::HandleChangeDisabled);
        }
        if blocked {
            return Err(HandleError::InvalidOrReserved);
        }

        if let Some(reservation_id) = reservation_id_opt {
            let Some(existing) = self.records.get_mut(&normalized) else {
                return Err(HandleError::ReservationExpired);
            };
            match existing.state {
                HandleState::Reserved => {
                    let is_live = existing.reservation_id == Some(reservation_id)
                        && existing.expires_at.is_some_and(|ts| ts > now);
                    if !is_live {
                        return Err(HandleError::ReservationExpired);
                    }
                    existing.owner_kind = HandleOwnerKind::Account;
                    existing.account_id = Some(account_id);
                    existing.team_id = None;
                    existing.state = HandleState::Active;
                    existing.expires_at = None;
                    existing.version += 1;
                    let record = existing.clone();
                    self.active_by_account.insert(account_id, normalized);
                    return Ok(record);
                }
                HandleState::Active | HandleState::Retired | HandleState::SystemReserved => {
                    return Err(HandleError::AlreadyTaken);
                }
            }
        }

        match self.records.get_mut(&normalized) {
            None => {
                let record = HandleRecord {
                    normalized: normalized.clone(),
                    owner_kind: HandleOwnerKind::Account,
                    account_id: Some(account_id),
                    team_id: None,
                    reservation_id: None,
                    state: HandleState::Active,
                    expires_at: None,
                    version: 1,
                };
                self.records.insert(normalized.clone(), record.clone());
                self.active_by_account.insert(account_id, normalized);
                Ok(record)
            }
            Some(existing) => {
                if existing.state != HandleState::Reserved {
                    return Err(HandleError::AlreadyTaken);
                }
                let expired = existing.expires_at.is_none_or(|ts| ts <= now);
                if !expired {
                    return Err(HandleError::AlreadyTaken);
                }
                existing.owner_kind = HandleOwnerKind::Account;
                existing.account_id = Some(account_id);
                existing.team_id = None;
                existing.reservation_id = None;
                existing.state = HandleState::Active;
                existing.expires_at = None;
                existing.version += 1;
                let record = existing.clone();
                self.active_by_account.insert(account_id, normalized);
                Ok(record)
            }
        }
    }

    /// Claims `raw_handle` for a `Team`.
    pub fn claim_handle_for_team(
        &mut self,
        team_id: Uuid,
        raw_handle: &str,
        now: DateTime<Utc>,
    ) -> Result<HandleRecord, HandleError> {
        let handle = MailboxHandle::parse_normalized(raw_handle)
            .map_err(|_| HandleError::InvalidOrReserved)?;
        let blocked = handle.reserved_for_claim();
        let normalized = handle.into_string();

        if let Some(current_active) = self.active_by_team.get(&team_id) {
            if current_active == &normalized {
                return Ok(self.records[current_active].clone());
            }
            return Err(HandleError::HandleChangeDisabled);
        }
        if blocked {
            return Err(HandleError::InvalidOrReserved);
        }

        match self.records.get_mut(&normalized) {
            None => {
                let record = HandleRecord {
                    normalized: normalized.clone(),
                    owner_kind: HandleOwnerKind::Team,
                    account_id: None,
                    team_id: Some(team_id),
                    reservation_id: None,
                    state: HandleState::Active,
                    expires_at: None,
                    version: 1,
                };
                self.records.insert(normalized.clone(), record.clone());
                self.active_by_team.insert(team_id, normalized);
                Ok(record)
            }
            Some(existing) => {
                if existing.state != HandleState::Reserved {
                    return Err(HandleError::AlreadyTaken);
                }
                let expired = existing.expires_at.is_none_or(|ts| ts <= now);
                if !expired {
                    return Err(HandleError::AlreadyTaken);
                }
                existing.owner_kind = HandleOwnerKind::Team;
                existing.account_id = None;
                existing.team_id = Some(team_id);
                existing.reservation_id = None;
                existing.state = HandleState::Active;
                existing.expires_at = None;
                existing.version += 1;
                let record = existing.clone();
                self.active_by_team.insert(team_id, normalized);
                Ok(record)
            }
        }
    }

    /// Permanently retires a handle so no future Account or Team can reuse it.
    pub fn retire_handle(&mut self, raw_handle: &str) -> Option<HandleRecord> {
        let normalized = raw_handle.trim().to_ascii_lowercase();
        let existing = self.records.get_mut(&normalized)?;
        if !matches!(existing.state, HandleState::Active | HandleState::Reserved) {
            return None;
        }
        if let Some(account_id) = existing.account_id.take() {
            self.active_by_account.remove(&account_id);
        }
        if let Some(team_id) = existing.team_id.take() {
            self.active_by_team.remove(&team_id);
        }
        existing.owner_kind = HandleOwnerKind::Reserved;
        existing.reservation_id = None;
        existing.state = HandleState::Retired;
        existing.expires_at = None;
        existing.version += 1;
        Some(existing.clone())
    }

    /// Returns the stored record for a handle, normalized to lowercase.
    pub fn get(&self, raw_handle: &str) -> Option<&HandleRecord> {
        self.records.get(&raw_handle.trim().to_ascii_lowercase())
    }

    /// Returns the active handle owned by `account_id`, if any.
    pub fn active_handle_for_account(&self, account_id: Uuid) -> Option<&str> {
        self.active_by_account.get(&account_id).map(String::as_str)
    }

    /// Returns the active handle owned by `team_id`, if any.
    pub fn active_handle_for_team(&self, team_id: Uuid) -> Option<&str> {
        self.active_by_team.get(&team_id).map(String::as_str)
    }

    /// Returns the total number of tracked handle records in the registry.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Returns `true` when the registry contains no handle records.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-11T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn t05_competing_human_and_team_claims_share_one_namespace_without_suffixes() {
        let mut engine = HandleRegistryEngine::new();
        let now = base_time();
        let account_id = Uuid::new_v4();
        let team_id = Uuid::new_v4();

        // Human claims "acme" first; Team attempting "ACME" fails without receiving a suffix.
        let claimed = engine
            .claim_handle_for_account(account_id, "acme", None, now)
            .expect("human claims acme");
        assert_eq!(claimed.normalized, "acme");
        assert_eq!(claimed.owner_kind, HandleOwnerKind::Account);
        assert_eq!(claimed.state, HandleState::Active);

        assert!(matches!(
            engine.claim_handle_for_team(team_id, "ACME", now),
            Err(HandleError::AlreadyTaken)
        ));
        assert_eq!(engine.active_handle_for_team(team_id), None);
        assert_eq!(engine.records.len(), 1);

        // Reverse: Team claims "studio"; Human attempting "Studio" fails without receiving a suffix.
        let second_account = Uuid::new_v4();
        let team_claimed = engine
            .claim_handle_for_team(team_id, "Studio", now)
            .expect("team claims studio");
        assert_eq!(team_claimed.normalized, "studio");
        assert_eq!(team_claimed.owner_kind, HandleOwnerKind::Team);

        assert!(matches!(
            engine.reserve_handle("studio", Uuid::new_v4(), default_reservation_ttl(), now),
            Err(HandleError::AlreadyTaken)
        ));
        assert!(matches!(
            engine.claim_handle_for_account(second_account, "STUDIO", None, now),
            Err(HandleError::AlreadyTaken)
        ));
        assert_eq!(engine.active_handle_for_account(second_account), None);
    }

    #[test]
    fn t05_case_variants_collide_in_reservations_and_claims() {
        let mut engine = HandleRegistryEngine::new();
        let now = base_time();
        let res_a = Uuid::new_v4();
        let res_b = Uuid::new_v4();
        let account_a = Uuid::new_v4();

        let reserved = engine
            .reserve_handle("  Alice  ", res_a, default_reservation_ttl(), now)
            .expect("first reservation succeeds");
        assert_eq!(reserved.handle, "alice");
        assert_eq!(reserved.expires_at, now + Duration::minutes(15));

        assert!(matches!(
            engine.reserve_handle(
                "ALICE",
                res_b,
                default_reservation_ttl(),
                now + Duration::seconds(1)
            ),
            Err(HandleError::AlreadyTaken)
        ));

        // Same reservation can claim using any casing and persists canonical lowercase.
        let claimed = engine
            .claim_handle_for_account(account_a, "aLiCe", Some(res_a), now + Duration::minutes(5))
            .expect("owner claims reserved handle");
        assert_eq!(claimed.normalized, "alice");
        assert_eq!(claimed.account_id, Some(account_a));
    }

    #[test]
    fn t05_expired_reservation_transfers_to_new_attempt_and_old_attempt_cannot_reclaim() {
        let mut engine = HandleRegistryEngine::new();
        let t0 = base_time();
        let res_a = Uuid::new_v4();
        let res_b = Uuid::new_v4();
        let account_a = Uuid::new_v4();
        let account_b = Uuid::new_v4();

        let hold_a = engine
            .reserve_handle("ada", res_a, default_reservation_ttl(), t0)
            .expect("attempt A reserves ada");
        assert_eq!(hold_a.expires_at, t0 + Duration::minutes(15));

        // Still held at 14m59s.
        assert!(matches!(
            engine.reserve_handle(
                "ada",
                res_b,
                default_reservation_ttl(),
                t0 + Duration::seconds(15 * 60 - 1),
            ),
            Err(HandleError::AlreadyTaken)
        ));

        // Confirmed progress extends attempt A's reservation by another 15 minutes.
        let extended = engine
            .extend_reservation(
                "ada",
                res_a,
                default_reservation_ttl(),
                t0 + Duration::minutes(10),
            )
            .expect("extend live reservation");
        assert_eq!(extended.expires_at, t0 + Duration::minutes(25));

        // Once expired at t0 + 25m, attempt A cannot extend or claim its expired reservation.
        let t_expired = t0 + Duration::minutes(25);
        assert!(matches!(
            engine.extend_reservation("ada", res_a, default_reservation_ttl(), t_expired),
            Err(HandleError::ReservationExpired)
        ));
        assert!(matches!(
            engine.claim_handle_for_account(account_a, "ada", Some(res_a), t_expired),
            Err(HandleError::ReservationExpired)
        ));

        // Attempt B can now reserve the expired handle and claim it.
        let hold_b = engine
            .reserve_handle("ada", res_b, default_reservation_ttl(), t_expired)
            .expect("attempt B takes expired reservation");
        assert_eq!(hold_b.reservation_id, res_b);
        assert!(hold_b.version > extended.version);

        // Old attempt A still cannot extend or claim after B holds it.
        assert!(matches!(
            engine.extend_reservation(
                "ada",
                res_a,
                default_reservation_ttl(),
                t_expired + Duration::seconds(5),
            ),
            Err(HandleError::ReservationExpired)
        ));
        assert!(matches!(
            engine.claim_handle_for_account(
                account_a,
                "ada",
                Some(res_a),
                t_expired + Duration::seconds(5),
            ),
            Err(HandleError::ReservationExpired)
        ));

        let claimed_b = engine
            .claim_handle_for_account(
                account_b,
                "ada",
                Some(res_b),
                t_expired + Duration::minutes(1),
            )
            .expect("attempt B claims ada");
        assert_eq!(claimed_b.account_id, Some(account_b));
        assert_eq!(engine.active_handle_for_account(account_a), None);

        // Old attempt A cannot claim after B becomes active either.
        assert!(matches!(
            engine.claim_handle_for_account(
                account_a,
                "ada",
                Some(res_a),
                t_expired + Duration::minutes(2),
            ),
            Err(HandleError::AlreadyTaken)
        ));
    }

    #[test]
    fn t05_retired_handles_cannot_be_reused_by_anyone() {
        let mut engine = HandleRegistryEngine::new();
        let now = base_time();
        let account_a = Uuid::new_v4();
        let account_b = Uuid::new_v4();
        let team_id = Uuid::new_v4();

        engine
            .claim_handle_for_account(account_a, "founder", None, now)
            .expect("claim founder");
        let retired = engine.retire_handle("founder").expect("retire founder");
        assert_eq!(retired.state, HandleState::Retired);
        assert_eq!(retired.account_id, None);
        assert_eq!(retired.team_id, None);

        assert!(matches!(
            engine.reserve_handle("founder", Uuid::new_v4(), default_reservation_ttl(), now),
            Err(HandleError::AlreadyTaken)
        ));
        assert!(matches!(
            engine.claim_handle_for_account(account_b, "FOUNDER", None, now),
            Err(HandleError::AlreadyTaken)
        ));
        assert!(matches!(
            engine.claim_handle_for_team(team_id, "founder", now),
            Err(HandleError::AlreadyTaken)
        ));
        assert!(matches!(
            engine.claim_handle_for_account(account_a, "founder", None, now),
            Err(HandleError::AlreadyTaken)
        ));
    }

    #[test]
    fn t05_rejects_rox_one_web_routes_and_system_reserved_entries() {
        let mut engine = HandleRegistryEngine::new();
        let now = base_time();
        let account_id = Uuid::new_v4();
        let team_id = Uuid::new_v4();

        for route in [
            "app",
            "login",
            "account",
            "docs",
            "pricing",
            "booking-links",
            "delete-account",
            "replace-apps",
            " Stats ",
            "changelog",
            "constructor",
            "rox.one",
        ] {
            assert!(
                matches!(
                    engine.reserve_handle(route, Uuid::new_v4(), default_reservation_ttl(), now),
                    Err(HandleError::InvalidOrReserved)
                ),
                "expected {route} to be rejected for reserve"
            );
            assert!(
                matches!(
                    engine.claim_handle_for_account(account_id, route, None, now),
                    Err(HandleError::InvalidOrReserved)
                ),
                "expected {route} to be rejected for account"
            );
            assert!(
                matches!(
                    engine.claim_handle_for_team(team_id, route, now),
                    Err(HandleError::InvalidOrReserved)
                ),
                "expected {route} to be rejected for team"
            );
        }

        // Database-level `system_reserved` rows are also never claimable.
        engine.seed_system_reserved("future-route");
        assert!(matches!(
            engine.reserve_handle(
                "future-route",
                Uuid::new_v4(),
                default_reservation_ttl(),
                now
            ),
            Err(HandleError::AlreadyTaken)
        ));
        assert!(matches!(
            engine.claim_handle_for_account(account_id, "future-route", None, now),
            Err(HandleError::AlreadyTaken)
        ));
    }

    #[test]
    fn t05_forbids_changing_an_already_active_handle_for_account_and_team() {
        let mut engine = HandleRegistryEngine::new();
        let now = base_time();
        let account_id = Uuid::new_v4();
        let team_id = Uuid::new_v4();

        engine
            .claim_handle_for_account(account_id, "grace", None, now)
            .expect("initial account claim");
        // Idempotent repeat for the exact same handle succeeds.
        assert_eq!(
            engine
                .claim_handle_for_account(account_id, "GRACE", None, now)
                .expect("idempotent repeat")
                .normalized,
            "grace"
        );
        // Changing to a different handle is disabled and does not claim the second handle.
        assert!(matches!(
            engine.claim_handle_for_account(account_id, "hopper", None, now),
            Err(HandleError::HandleChangeDisabled)
        ));
        assert_eq!(engine.active_handle_for_account(account_id), Some("grace"));
        assert!(engine.get("hopper").is_none());

        engine
            .claim_handle_for_team(team_id, "compiler", now)
            .expect("initial team claim");
        assert_eq!(
            engine
                .claim_handle_for_team(team_id, "COMPILER", now)
                .expect("idempotent team repeat")
                .normalized,
            "compiler"
        );
        assert!(matches!(
            engine.claim_handle_for_team(team_id, "cobol", now),
            Err(HandleError::HandleChangeDisabled)
        ));
        assert_eq!(engine.active_handle_for_team(team_id), Some("compiler"));
        assert!(engine.get("cobol").is_none());
    }
}
