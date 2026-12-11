//! Client and PostgreSQL state adapter for the Rox mail-host provisioning
//! contract (`username@rox.one`).
//!
//! Security invariants:
//! - Never sends a broker/service bearer token to an arbitrary or cleartext
//!   (non-HTTPS) host outside loopback tests; non-loopback hosts must match
//!   [`TRUSTED_ROX_MAIL_HOSTS`] and pass explicit verification via
//!   `ROX_MAIL_PROVISION_HOST_VERIFIED` (or `with_host_verified(true)`).
//! - One-time JMAP passwords live only in [`Zeroizing<String>`] and are never
//!   logged, serialized, or placed in error messages.
//! - On `409 Conflict` owned by another account, service, or historical owner,
//!   never attaches the foreign mailbox and marks `rox_mailboxes.state = 'blocked'`.
//! - Connecting `@rox.one` never resets an existing primary Gmail or Outlook inbox.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Mutex;

use macro_user_id::handle::{MailboxHandle, RESERVED_HANDLES, ROX_MAIL_DOMAIN};
use sqlx::{PgPool, Row};
use uuid::Uuid;
use zeroize::Zeroizing;

#[cfg(test)]
mod test;

/// Boxed future alias for object-safe mailbox store ports.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The existing mail-host endpoint. Tests inject a loopback URL instead.
pub const ROX_MAIL_PROVISION_URL: &str = "https://mail.rox.one/api/provision";

/// Environment flag confirming the production mail-host endpoint has been
/// explicitly verified before transmitting broker credentials.
pub const ROX_MAIL_PROVISION_HOST_VERIFIED_ENV: &str = "ROX_MAIL_PROVISION_HOST_VERIFIED";

/// Allow-listed mail-host FQDNs permitted to receive Rox provisioning tokens.
pub const TRUSTED_ROX_MAIL_HOSTS: &[&str] = &["mail.rox.one"];

/// Lifecycle states stored in `rox_mailboxes.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoxMailboxState {
    Reserved,
    InboundReady,
    OutboundReady,
    NeedsSetup,
    Blocked,
}

impl RoxMailboxState {
    /// Returns the exact PostgreSQL `rox_mailboxes.state` representation.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::InboundReady => "inbound_ready",
            Self::OutboundReady => "outbound_ready",
            Self::NeedsSetup => "needs_setup",
            Self::Blocked => "blocked",
        }
    }

    /// Parses a PostgreSQL `rox_mailboxes.state` value.
    pub fn parse_db(value: &str) -> Result<Self, RoxProvisioningError> {
        match value {
            "reserved" => Ok(Self::Reserved),
            "inbound_ready" => Ok(Self::InboundReady),
            "outbound_ready" => Ok(Self::OutboundReady),
            "needs_setup" => Ok(Self::NeedsSetup),
            "blocked" => Ok(Self::Blocked),
            _ => Err(RoxProvisioningError::InvalidState),
        }
    }

    /// Returns true when the mailbox is blocked due to conflict or policy.
    pub const fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked)
    }
}

impl fmt::Display for RoxMailboxState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RoxMailboxState {
    type Err = RoxProvisioningError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_db(s)
    }
}

/// Persisted status snapshot of an account's first-party `@rox.one` mailbox.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoxMailboxStatus {
    pub account_id: Uuid,
    pub handle: String,
    pub address: String,
    pub state: RoxMailboxState,
    pub inbound_ready: bool,
    pub outbound_ready: bool,
    pub forwarding_only: bool,
}

impl RoxMailboxStatus {
    /// Builds a normalized status snapshot while enforcing the blocked invariant:
    /// a blocked mailbox can never report inbound or outbound readiness.
    pub fn from_parts(
        account_id: Uuid,
        handle: String,
        state: RoxMailboxState,
        inbound_ready: bool,
        outbound_ready: bool,
    ) -> Self {
        let (inbound_ready, outbound_ready) = if state.is_blocked() {
            (false, false)
        } else {
            (inbound_ready, outbound_ready)
        };
        let address = format!("{handle}@{ROX_MAIL_DOMAIN}");
        let forwarding_only = inbound_ready && !outbound_ready;
        Self {
            account_id,
            handle,
            address,
            state,
            inbound_ready,
            outbound_ready,
            forwarding_only,
        }
    }

    /// Returns true when the mailbox may accept inbound mail for its exact address.
    pub const fn accepts_inbound(&self) -> bool {
        self.inbound_ready && !self.state.is_blocked()
    }

    /// Returns true when the owning account may send mail from this address.
    pub const fn allows_outbound(&self) -> bool {
        self.outbound_ready && !self.state.is_blocked()
    }
}

/// Provider of an account's primary inbox selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimaryMailboxProvider {
    Gmail,
    Outlook,
    Rox,
}

/// Represents the account's currently selected primary mailbox.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrimaryMailboxSelection {
    pub provider: PrimaryMailboxProvider,
    pub address: String,
}

/// Resolves which mailbox remains primary after connecting `@rox.one`.
///
/// An existing selected primary Gmail or Outlook mailbox is NEVER reset when
/// connecting `@rox.one`. Only accounts without a primary inbox default to `@rox.one`.
pub fn resolve_primary_after_rox_connect(
    existing_primary: Option<&PrimaryMailboxSelection>,
    rox_address: &str,
) -> PrimaryMailboxSelection {
    if let Some(existing) = existing_primary {
        return existing.clone();
    }
    PrimaryMailboxSelection {
        provider: PrimaryMailboxProvider::Rox,
        address: rox_address.to_owned(),
    }
}

/// A mailbox returned by the Rox mail host. The one-time password is held only
/// for a downstream JMAP handshake and is zeroized when this value is dropped.
pub struct ProvisionedRoxMailbox {
    /// The mailbox address.
    pub address: String,
    /// The JMAP username.
    pub username: String,
    /// The JMAP origin.
    pub jmap_url: String,
    password: Zeroizing<String>,
}

impl ProvisionedRoxMailbox {
    /// Exposes the one-time secret only to the immediate JMAP authentication
    /// adapter. It must never be persisted, logged, or serialized.
    pub fn password(&self) -> &str {
        &self.password
    }
}

impl fmt::Debug for ProvisionedRoxMailbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProvisionedRoxMailbox")
            .field("address", &self.address)
            .field("username", &self.username)
            .field("jmap_url", &self.jmap_url)
            .field("password", &"[REDACTED]")
            .finish()
    }
}

/// Full outcome of provisioning a Rox mailbox for an account.
#[derive(Debug)]
pub struct AccountMailboxProvisionOutcome {
    pub mailbox: ProvisionedRoxMailbox,
    pub status: RoxMailboxStatus,
    pub primary_mailbox: PrimaryMailboxSelection,
}

/// A sanitized provisioning failure. Provider response bodies and credentials
/// are never included because they may reflect secrets or account details.
#[derive(Debug, thiserror::Error)]
pub enum RoxProvisioningError {
    /// The mail host rejected the broker token.
    #[error("Rox broker token was rejected")]
    Unauthorized,
    /// The requested handle is already provisioned for the same owner.
    #[error("mailbox handle is already taken")]
    HandleTaken,
    /// The requested handle belongs to a different, service, or historical owner.
    #[error("mailbox handle belongs to another owner and has been blocked")]
    ForeignMailboxConflict,
    /// The mail host returned an address that does not match the claimed handle.
    #[error("Rox mail host returned a mismatched mailbox address")]
    AddressMismatch,
    /// The configured provisioning endpoint is not a verified trusted HTTPS host.
    #[error("Rox mailbox provisioning endpoint is untrusted or unverified")]
    UntrustedEndpoint,
    /// A stored mailbox row contained an unknown state value.
    #[error("invalid Rox mailbox state")]
    InvalidState,
    /// Persisting or reading `rox_mailboxes` state failed.
    #[error("Rox mailbox storage is unavailable")]
    StorageUnavailable,
    /// The host was unreachable or returned an unsuccessful response.
    #[error("Rox mailbox provisioning is unavailable")]
    Unavailable,
    /// The successful response did not satisfy the provisioning contract.
    #[error("Rox mailbox provisioning returned an invalid response")]
    InvalidResponse,
}

/// Storage port for `rox_mailboxes` state transitions.
pub trait RoxMailboxStore: Send + Sync {
    /// Upserts the state of an account's mailbox without touching `email_links.is_primary`.
    fn upsert_state<'a>(
        &'a self,
        account_id: Uuid,
        handle: &'a MailboxHandle,
        state: RoxMailboxState,
        inbound_ready: bool,
        outbound_ready: bool,
    ) -> BoxFuture<'a, Result<RoxMailboxStatus, RoxProvisioningError>>;

    /// Reads the mailbox status by immutable `account_id`.
    fn get_by_account(
        &self,
        account_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<RoxMailboxStatus>, RoxProvisioningError>>;

    /// Strictly looks up a mailbox by exact normalized handle (no catch-all).
    fn get_by_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> BoxFuture<'a, Result<Option<RoxMailboxStatus>, RoxProvisioningError>>;
}

/// PostgreSQL adapter over `rox_mailboxes`.
#[derive(Clone)]
pub struct PgRoxMailboxStore(pub PgPool);

impl RoxMailboxStore for PgRoxMailboxStore {
    fn upsert_state<'a>(
        &'a self,
        account_id: Uuid,
        handle: &'a MailboxHandle,
        state: RoxMailboxState,
        inbound_ready: bool,
        outbound_ready: bool,
    ) -> BoxFuture<'a, Result<RoxMailboxStatus, RoxProvisioningError>> {
        Box::pin(upsert_mailbox_state(
            &self.0,
            account_id,
            handle,
            state,
            inbound_ready,
            outbound_ready,
        ))
    }

    fn get_by_account(
        &self,
        account_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<RoxMailboxStatus>, RoxProvisioningError>> {
        Box::pin(get_mailbox_by_account(&self.0, account_id))
    }

    fn get_by_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> BoxFuture<'a, Result<Option<RoxMailboxStatus>, RoxProvisioningError>> {
        Box::pin(get_mailbox_by_handle(&self.0, handle))
    }
}

/// In-memory store enforcing the same `rox_mailboxes` uniqueness and lookup
/// invariants as PostgreSQL, used for deterministic tests.
#[derive(Default)]
pub struct InMemoryRoxMailboxStore {
    inner: Mutex<InMemoryMailboxTables>,
}

#[derive(Default)]
struct InMemoryMailboxTables {
    by_account: HashMap<Uuid, RoxMailboxStatus>,
    by_handle: HashMap<String, Uuid>,
}

impl InMemoryRoxMailboxStore {
    /// Creates an empty in-memory mailbox registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Synchronously inspects a mailbox status by account id in tests.
    pub fn snapshot_by_account(&self, account_id: Uuid) -> Option<RoxMailboxStatus> {
        let guard = self.inner.lock().expect("in-memory mailbox store poisoned");
        guard.by_account.get(&account_id).cloned()
    }

    /// Synchronously inspects a mailbox status by normalized handle in tests.
    pub fn snapshot_by_handle(&self, handle: &str) -> Option<RoxMailboxStatus> {
        let parsed = MailboxHandle::parse_normalized(handle).ok()?;
        let guard = self.inner.lock().expect("in-memory mailbox store poisoned");
        let account_id = guard.by_handle.get(parsed.as_str())?;
        guard.by_account.get(account_id).cloned()
    }
}

impl RoxMailboxStore for InMemoryRoxMailboxStore {
    fn upsert_state<'a>(
        &'a self,
        account_id: Uuid,
        handle: &'a MailboxHandle,
        state: RoxMailboxState,
        inbound_ready: bool,
        outbound_ready: bool,
    ) -> BoxFuture<'a, Result<RoxMailboxStatus, RoxProvisioningError>> {
        let result = (|| {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
            let tables = &mut *guard;
            if let Some(&owner) = tables.by_handle.get(handle.as_str())
                && owner != account_id
            {
                return Err(RoxProvisioningError::ForeignMailboxConflict);
            }
            if let Some(old_handle) = tables
                .by_account
                .get(&account_id)
                .filter(|previous| previous.handle != handle.as_str())
                .map(|previous| previous.handle.clone())
            {
                tables.by_handle.remove(&old_handle);
            }
            let status = RoxMailboxStatus::from_parts(
                account_id,
                handle.as_str().to_owned(),
                state,
                inbound_ready,
                outbound_ready,
            );
            tables
                .by_handle
                .insert(handle.as_str().to_owned(), account_id);
            tables.by_account.insert(account_id, status.clone());
            Ok(status)
        })();
        Box::pin(async move { result })
    }

    fn get_by_account(
        &self,
        account_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<RoxMailboxStatus>, RoxProvisioningError>> {
        let result = self
            .inner
            .lock()
            .map(|guard| guard.by_account.get(&account_id).cloned())
            .map_err(|_| RoxProvisioningError::StorageUnavailable);
        Box::pin(async move { result })
    }

    fn get_by_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> BoxFuture<'a, Result<Option<RoxMailboxStatus>, RoxProvisioningError>> {
        let result = (|| {
            let Ok(parsed) = MailboxHandle::parse_normalized(handle) else {
                return Ok(None);
            };
            let guard = self
                .inner
                .lock()
                .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
            let status = guard
                .by_handle
                .get(parsed.as_str())
                .and_then(|account_id| guard.by_account.get(account_id))
                .cloned();
            Ok(status)
        })();
        Box::pin(async move { result })
    }
}

/// Inserts or updates a row in `rox_mailboxes` without modifying any existing
/// primary Gmail or Outlook link in `email_links`.
///
/// Rejects the write if `handle` is already registered to a different `account_id`.
pub async fn upsert_mailbox_state(
    db: &PgPool,
    account_id: Uuid,
    handle: &MailboxHandle,
    state: RoxMailboxState,
    inbound_ready: bool,
    outbound_ready: bool,
) -> Result<RoxMailboxStatus, RoxProvisioningError> {
    let existing_owner: Option<Uuid> =
        sqlx::query_scalar("SELECT account_id FROM rox_mailboxes WHERE handle = $1")
            .bind(handle.as_str())
            .fetch_optional(db)
            .await
            .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    if let Some(owner) = existing_owner
        && owner != account_id
    {
        return Err(RoxProvisioningError::ForeignMailboxConflict);
    }

    let (inbound_ready, outbound_ready) = if state.is_blocked() {
        (false, false)
    } else {
        (inbound_ready, outbound_ready)
    };

    let row = sqlx::query(
        r#"
        INSERT INTO rox_mailboxes (account_id, handle, state, inbound_ready, outbound_ready, updated_at)
        VALUES ($1, $2, $3, $4, $5, NOW())
        ON CONFLICT (account_id) DO UPDATE
        SET handle = EXCLUDED.handle,
            state = EXCLUDED.state,
            inbound_ready = EXCLUDED.inbound_ready,
            outbound_ready = EXCLUDED.outbound_ready,
            updated_at = NOW()
        RETURNING account_id, handle, state, inbound_ready, outbound_ready
        "#,
    )
    .bind(account_id)
    .bind(handle.as_str())
    .bind(state.as_str())
    .bind(inbound_ready)
    .bind(outbound_ready)
    .fetch_one(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    decode_mailbox_row(&row)
}

/// Looks up an account's `rox_mailboxes` row by immutable `account_id`.
pub async fn get_mailbox_by_account(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Option<RoxMailboxStatus>, RoxProvisioningError> {
    let row = sqlx::query(
        r#"
        SELECT account_id, handle, state, inbound_ready, outbound_ready
        FROM rox_mailboxes
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    row.as_ref().map(decode_mailbox_row).transpose()
}

/// Strictly looks up a `rox_mailboxes` row by exact normalized handle.
///
/// Invalid, wildcard, or reserved handles immediately return `Ok(None)`;
/// catch-all resolution is strictly forbidden.
pub async fn get_mailbox_by_handle(
    db: &PgPool,
    handle: &str,
) -> Result<Option<RoxMailboxStatus>, RoxProvisioningError> {
    let Ok(parsed) = MailboxHandle::parse_normalized(handle) else {
        return Ok(None);
    };

    let row = sqlx::query(
        r#"
        SELECT account_id, handle, state, inbound_ready, outbound_ready
        FROM rox_mailboxes
        WHERE handle = $1
        "#,
    )
    .bind(parsed.as_str())
    .fetch_optional(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    row.as_ref().map(decode_mailbox_row).transpose()
}

/// Checks whether the user already has a primary Gmail or Outlook link in
/// `email_links` so `@rox.one` setup never resets it.
pub async fn get_primary_external_mailbox(
    db: &PgPool,
    macro_id: &str,
) -> Result<Option<PrimaryMailboxSelection>, RoxProvisioningError> {
    let row = sqlx::query(
        r#"
        SELECT provider::text AS provider, email_address::text AS email_address
        FROM email_links
        WHERE macro_id = $1
          AND provider IN ('GMAIL', 'OUTLOOK')
          AND is_primary = true
          AND deleting_at IS NULL
        LIMIT 1
        "#,
    )
    .bind(macro_id)
    .fetch_optional(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    let Some(row) = row else {
        return Ok(None);
    };
    let provider_str: String = row
        .try_get("provider")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let address: String = row
        .try_get("email_address")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    let provider = match provider_str.as_str() {
        "GMAIL" => PrimaryMailboxProvider::Gmail,
        "OUTLOOK" => PrimaryMailboxProvider::Outlook,
        _ => return Ok(None),
    };

    Ok(Some(PrimaryMailboxSelection { provider, address }))
}

/// Directory view of a `@rox.one` mailbox combined with its owning `accounts.status`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoxDirectoryEntry {
    pub account_id: Uuid,
    pub handle: String,
    pub address: String,
    pub inbound_ready: bool,
    pub outbound_ready: bool,
    pub blocked: bool,
}

/// Errors produced by PostgreSQL outbound `@rox.one` sender verification.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RoxOutboundSenderError {
    #[error("sender address is not authorized")]
    UnauthorizedSender,
    #[error("account cannot send from another user's Rox address")]
    SenderSpoofingDenied,
    #[error("mailbox is not ready for outbound sending")]
    SenderNotReady,
    #[error("Rox mailbox storage is unavailable")]
    StorageUnavailable,
}

/// Returns true when `address` (or any comma/semicolon-separated address part)
/// targets the first-party `@rox.one` domain (case-insensitive).
pub fn is_rox_email_address(address: &str) -> bool {
    address.split([',', ';']).any(|part| {
        let trimmed = part.trim();
        let candidate = trimmed
            .rsplit_once('<')
            .and_then(|(_, rest)| rest.strip_suffix('>'))
            .unwrap_or(trimmed)
            .trim();
        candidate
            .rsplit_once('@')
            .is_some_and(|(_, domain)| domain.trim().eq_ignore_ascii_case(ROX_MAIL_DOMAIN))
    })
}

fn parse_rox_sender_handle_strict(address: &str) -> Option<MailboxHandle> {
    let trimmed = address.trim();
    if trimmed.is_empty()
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_control() || b == b',' || b == b';')
    {
        return None;
    }
    let inner = if let Some(rest) = trimmed.strip_prefix('<') {
        rest.strip_suffix('>')?
    } else {
        trimmed
    };
    if inner.is_empty() || inner.contains('<') || inner.contains('>') || inner.contains(' ') {
        return None;
    }
    let (local, domain) = inner.split_once('@')?;
    if domain.contains('@') || !domain.eq_ignore_ascii_case(ROX_MAIL_DOMAIN) {
        return None;
    }
    let local_lower = local.to_ascii_lowercase();
    if local_lower.contains('*')
        || local_lower.contains('+')
        || local_lower == "catchall"
        || local_lower == "catch-all"
    {
        return None;
    }
    MailboxHandle::parse(&local_lower).ok()
}

fn decode_directory_row(
    row: &sqlx::postgres::PgRow,
) -> Result<RoxDirectoryEntry, RoxProvisioningError> {
    let status = decode_mailbox_row(row)?;
    let account_status: String = row
        .try_get("account_status")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let account_blocked = matches!(account_status.as_str(), "suspended" | "closed");
    let account_active = account_status == "active";
    let blocked = status.state.is_blocked() || account_blocked;
    let inbound_ready = !blocked && account_active && status.inbound_ready;
    let outbound_ready = !blocked && account_active && status.outbound_ready;

    Ok(RoxDirectoryEntry {
        account_id: status.account_id,
        handle: status.handle,
        address: status.address,
        inbound_ready,
        outbound_ready,
        blocked,
    })
}

/// Strictly looks up a `rox_mailboxes` + `accounts` directory entry by exact
/// normalized handle. Suspended or closed accounts are reported as `blocked`
/// with `inbound_ready = false` and `outbound_ready = false`.
pub async fn get_directory_entry_by_handle(
    db: &PgPool,
    handle: &str,
) -> Result<Option<RoxDirectoryEntry>, RoxProvisioningError> {
    let Ok(parsed) = MailboxHandle::parse_normalized(handle) else {
        return Ok(None);
    };

    let row = sqlx::query(
        r#"
        SELECT m.account_id, m.handle, m.state, m.inbound_ready, m.outbound_ready,
               a.status AS account_status
        FROM rox_mailboxes m
        INNER JOIN accounts a ON a.id = m.account_id
        WHERE m.handle = $1
        "#,
    )
    .bind(parsed.as_str())
    .fetch_optional(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    row.as_ref().map(decode_directory_row).transpose()
}

/// Looks up a `rox_mailboxes` + `accounts` directory entry by immutable `account_id`.
pub async fn get_directory_entry_by_account(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Option<RoxDirectoryEntry>, RoxProvisioningError> {
    let row = sqlx::query(
        r#"
        SELECT m.account_id, m.handle, m.state, m.inbound_ready, m.outbound_ready,
               a.status AS account_status
        FROM rox_mailboxes m
        INNER JOIN accounts a ON a.id = m.account_id
        WHERE m.account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)?;

    row.as_ref().map(decode_directory_row).transpose()
}

/// Resolves an authenticated caller's immutable `account_id` from `account_user_links`
/// using `user_profile_id` (`macro|<email>`) and/or `macro_user_id` (`Uuid`).
pub async fn resolve_account_id_for_profile(
    db: &PgPool,
    user_profile_id: &str,
    macro_user_id: Option<Uuid>,
) -> Result<Option<Uuid>, RoxProvisioningError> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE user_profile_id = $1
           OR ($2::uuid IS NOT NULL AND macro_user_id = $2)
        ORDER BY (user_profile_id = $1) DESC
        LIMIT 1
        "#,
    )
    .bind(user_profile_id)
    .bind(macro_user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| RoxProvisioningError::StorageUnavailable)
}

/// Fail-closed PostgreSQL verification for outbound sends whose `from_address`
/// targets `@rox.one`. Non-`@rox.one` addresses return `Ok(None)`.
pub async fn verify_pg_outbound_sender_if_rox(
    db: &PgPool,
    user_profile_id: &str,
    macro_user_id: Option<Uuid>,
    from_address: &str,
) -> Result<Option<RoxDirectoryEntry>, RoxOutboundSenderError> {
    if !is_rox_email_address(from_address) {
        return Ok(None);
    }
    let handle = parse_rox_sender_handle_strict(from_address)
        .ok_or(RoxOutboundSenderError::UnauthorizedSender)?;
    let sender_account_id = resolve_account_id_for_profile(db, user_profile_id, macro_user_id)
        .await
        .map_err(|_| RoxOutboundSenderError::StorageUnavailable)?
        .ok_or(RoxOutboundSenderError::UnauthorizedSender)?;

    let handle_owner = get_directory_entry_by_handle(db, handle.as_str())
        .await
        .map_err(|_| RoxOutboundSenderError::StorageUnavailable)?
        .ok_or(RoxOutboundSenderError::UnauthorizedSender)?;

    if handle_owner.account_id != sender_account_id {
        return Err(RoxOutboundSenderError::SenderSpoofingDenied);
    }
    if handle_owner.blocked || !handle_owner.outbound_ready {
        return Err(RoxOutboundSenderError::SenderNotReady);
    }

    let account_mailbox = get_directory_entry_by_account(db, sender_account_id)
        .await
        .map_err(|_| RoxOutboundSenderError::StorageUnavailable)?
        .ok_or(RoxOutboundSenderError::UnauthorizedSender)?;

    if account_mailbox.blocked
        || !account_mailbox.outbound_ready
        || account_mailbox.handle != handle.as_str()
        || !account_mailbox
            .address
            .eq_ignore_ascii_case(&handle.email_address())
    {
        return Err(RoxOutboundSenderError::SenderSpoofingDenied);
    }

    Ok(Some(account_mailbox))
}

fn decode_mailbox_row(
    row: &sqlx::postgres::PgRow,
) -> Result<RoxMailboxStatus, RoxProvisioningError> {
    let account_id: Uuid = row
        .try_get("account_id")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let handle: String = row
        .try_get("handle")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let state_raw: String = row
        .try_get("state")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let inbound_ready: bool = row
        .try_get("inbound_ready")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let outbound_ready: bool = row
        .try_get("outbound_ready")
        .map_err(|_| RoxProvisioningError::StorageUnavailable)?;
    let state = RoxMailboxState::parse_db(&state_raw)?;

    Ok(RoxMailboxStatus::from_parts(
        account_id,
        handle,
        state,
        inbound_ready,
        outbound_ready,
    ))
}

fn is_loopback_endpoint(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let bare = host.trim_matches(['[', ']']);
    bare.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn is_trusted_production_host(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    TRUSTED_ROX_MAIL_HOSTS
        .iter()
        .any(|trusted| host.eq_ignore_ascii_case(trusted))
}

fn env_host_verified() -> bool {
    std::env::var(ROX_MAIL_PROVISION_HOST_VERIFIED_ENV)
        .ok()
        .is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            )
        })
}

/// Server-side HTTP adapter for `POST /api/provision`.
#[derive(Clone)]
pub struct RoxMailboxProvisioner {
    http: reqwest::Client,
    endpoint: reqwest::Url,
    host_verified: bool,
    allow_loopback: bool,
}

impl RoxMailboxProvisioner {
    /// Creates an adapter for a specific endpoint. Production uses
    /// [`ROX_MAIL_PROVISION_URL`]; tests use their own loopback server.
    pub fn new(endpoint: reqwest::Url) -> Self {
        Self {
            http: reqwest::Client::new(),
            endpoint,
            host_verified: false,
            allow_loopback: cfg!(test),
        }
    }

    /// Creates a verified adapter for a non-loopback endpoint, validating trust
    /// immediately before any credentials can be supplied.
    pub fn try_new(
        endpoint: reqwest::Url,
        host_verified: bool,
    ) -> Result<Self, RoxProvisioningError> {
        let provisioner = Self {
            http: reqwest::Client::new(),
            endpoint,
            host_verified,
            allow_loopback: false,
        };
        provisioner.validate_endpoint()?;
        Ok(provisioner)
    }

    /// Marks whether the configured provisioning host has been explicitly verified.
    pub fn with_host_verified(mut self, verified: bool) -> Self {
        self.host_verified = verified;
        self
    }

    /// Enables or disables loopback HTTP endpoints (for isolated local tests only).
    pub fn with_allow_loopback(mut self, allow: bool) -> Self {
        self.allow_loopback = allow;
        self
    }

    /// Creates an adapter for the existing public mail host without supplying
    /// or assuming a broker token. Reads `ROX_MAIL_PROVISION_HOST_VERIFIED`
    /// from the environment to gate credential transmission.
    pub fn production() -> Result<Self, RoxProvisioningError> {
        Self::production_verified(env_host_verified())
    }

    /// Creates an adapter for [`ROX_MAIL_PROVISION_URL`] with an explicit
    /// host-verification flag.
    pub fn production_verified(host_verified: bool) -> Result<Self, RoxProvisioningError> {
        let endpoint = reqwest::Url::parse(ROX_MAIL_PROVISION_URL)
            .map_err(|_| RoxProvisioningError::Unavailable)?;
        Ok(Self {
            http: reqwest::Client::new(),
            endpoint,
            host_verified,
            allow_loopback: false,
        })
    }

    /// Validates that the configured endpoint is safe to receive a Rox broker
    /// token. Refuses cleartext non-loopback URLs, untrusted hosts, embedded
    /// URL credentials, and unverified production hosts.
    pub fn validate_endpoint(&self) -> Result<(), RoxProvisioningError> {
        if !self.endpoint.username().is_empty() || self.endpoint.password().is_some() {
            return Err(RoxProvisioningError::UntrustedEndpoint);
        }

        if is_loopback_endpoint(&self.endpoint) {
            if self.allow_loopback && matches!(self.endpoint.scheme(), "http" | "https") {
                return Ok(());
            }
            return Err(RoxProvisioningError::UntrustedEndpoint);
        }

        if self.endpoint.scheme() != "https" {
            return Err(RoxProvisioningError::UntrustedEndpoint);
        }
        if !is_trusted_production_host(&self.endpoint) {
            return Err(RoxProvisioningError::UntrustedEndpoint);
        }
        if !(self.host_verified || env_host_verified()) {
            return Err(RoxProvisioningError::UntrustedEndpoint);
        }

        Ok(())
    }

    /// Provisions the mailbox belonging to the Rox broker access token.
    pub async fn provision(
        &self,
        access_token: &str,
    ) -> Result<ProvisionedRoxMailbox, RoxProvisioningError> {
        self.validate_endpoint()?;
        if access_token.trim().is_empty() {
            return Err(RoxProvisioningError::Unauthorized);
        }

        let response = self
            .http
            .post(self.endpoint.clone())
            .bearer_auth(access_token)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| RoxProvisioningError::Unavailable)?;
        match response.status() {
            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN => {
                return Err(RoxProvisioningError::Unauthorized);
            }
            reqwest::StatusCode::CONFLICT => return Err(RoxProvisioningError::HandleTaken),
            status if !status.is_success() => return Err(RoxProvisioningError::Unavailable),
            _ => {}
        }

        let mut payload = response
            .json::<ProvisionResponse>()
            .await
            .map_err(|_| RoxProvisioningError::InvalidResponse)?;
        let password = Zeroizing::new(std::mem::take(&mut payload.password));
        if payload.address.is_empty()
            || payload.username.is_empty()
            || payload.jmap_url.is_empty()
            || password.is_empty()
        {
            return Err(RoxProvisioningError::InvalidResponse);
        }

        Ok(ProvisionedRoxMailbox {
            address: payload.address,
            username: payload.username,
            jmap_url: payload.jmap_url,
            password,
        })
    }

    /// Provisions and binds `handle@rox.one` to `account_id`, reconciling owner
    /// conflicts against `store` (`rox_mailboxes`) and preserving any existing
    /// primary Gmail or Outlook selection.
    ///
    /// On a `409 Conflict` owned by a different, service, or historical owner,
    /// the foreign address is NEVER attached and the account's mailbox record
    /// is transitioned to [`RoxMailboxState::Blocked`].
    pub async fn provision_for_account<S: RoxMailboxStore + ?Sized>(
        &self,
        store: &S,
        account_id: Uuid,
        handle: &MailboxHandle,
        access_token: &str,
        existing_primary: Option<&PrimaryMailboxSelection>,
    ) -> Result<AccountMailboxProvisionOutcome, RoxProvisioningError> {
        self.validate_endpoint()?;
        if access_token.trim().is_empty() {
            return Err(RoxProvisioningError::Unauthorized);
        }
        if RESERVED_HANDLES.contains(&handle.as_str()) {
            return Err(RoxProvisioningError::ForeignMailboxConflict);
        }

        // Local ownership check before contacting the mail host.
        if let Some(existing) = store.get_by_handle(handle.as_str()).await?
            && existing.account_id != account_id
        {
            if let Some(caller_row) = store.get_by_account(account_id).await?
                && let Ok(caller_handle) = MailboxHandle::parse_normalized(&caller_row.handle)
            {
                let _ = store
                    .upsert_state(
                        account_id,
                        &caller_handle,
                        RoxMailboxState::Blocked,
                        false,
                        false,
                    )
                    .await;
            }
            return Err(RoxProvisioningError::ForeignMailboxConflict);
        }

        let expected_address = handle.email_address();
        let primary_mailbox =
            resolve_primary_after_rox_connect(existing_primary, &expected_address);

        let response = self
            .http
            .post(self.endpoint.clone())
            .bearer_auth(access_token)
            .header(reqwest::header::ACCEPT, "application/json")
            .json(&ProvisionAccountRequest {
                account_id,
                handle: handle.as_str(),
                address: &expected_address,
            })
            .send()
            .await
            .map_err(|_| RoxProvisioningError::Unavailable)?;

        match response.status() {
            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN => {
                return Err(RoxProvisioningError::Unauthorized);
            }
            reqwest::StatusCode::CONFLICT => {
                let conflict = response
                    .json::<ConflictResponse>()
                    .await
                    .unwrap_or_default();
                let is_service_or_historical = conflict
                    .owner_kind
                    .as_deref()
                    .is_some_and(|kind| !kind.eq_ignore_ascii_case("account"));
                let same_owner =
                    conflict.owner_account_id == Some(account_id) && !is_service_or_historical;

                if !same_owner {
                    match store
                        .upsert_state(account_id, handle, RoxMailboxState::Blocked, false, false)
                        .await
                    {
                        Ok(_) | Err(RoxProvisioningError::ForeignMailboxConflict) => {}
                        Err(err) => return Err(err),
                    }
                    return Err(RoxProvisioningError::ForeignMailboxConflict);
                }

                // Same account already exists on the mail host without new one-time credentials.
                let existing = store.get_by_account(account_id).await?;
                if existing.is_none() {
                    store
                        .upsert_state(
                            account_id,
                            handle,
                            RoxMailboxState::NeedsSetup,
                            false,
                            false,
                        )
                        .await?;
                }
                return Err(RoxProvisioningError::HandleTaken);
            }
            status if !status.is_success() => return Err(RoxProvisioningError::Unavailable),
            _ => {}
        }

        let mut payload = response
            .json::<ProvisionResponse>()
            .await
            .map_err(|_| RoxProvisioningError::InvalidResponse)?;
        let password = Zeroizing::new(std::mem::take(&mut payload.password));
        if payload.address.is_empty()
            || payload.username.is_empty()
            || payload.jmap_url.is_empty()
            || password.is_empty()
        {
            return Err(RoxProvisioningError::InvalidResponse);
        }

        if let Some(owner_account_id) = payload.owner_account_id
            && owner_account_id != account_id
        {
            let _ = store
                .upsert_state(account_id, handle, RoxMailboxState::Blocked, false, false)
                .await;
            return Err(RoxProvisioningError::ForeignMailboxConflict);
        }

        if !payload.address.eq_ignore_ascii_case(&expected_address) {
            let _ = store
                .upsert_state(account_id, handle, RoxMailboxState::Blocked, false, false)
                .await;
            return Err(RoxProvisioningError::AddressMismatch);
        }

        let inbound_ready = payload.inbound_ready.unwrap_or(true);
        let outbound_ready = payload.outbound_ready.unwrap_or(true);
        let state = if outbound_ready {
            RoxMailboxState::OutboundReady
        } else if inbound_ready {
            RoxMailboxState::InboundReady
        } else {
            RoxMailboxState::NeedsSetup
        };

        let status = store
            .upsert_state(account_id, handle, state, inbound_ready, outbound_ready)
            .await?;

        Ok(AccountMailboxProvisionOutcome {
            mailbox: ProvisionedRoxMailbox {
                address: payload.address,
                username: payload.username,
                jmap_url: payload.jmap_url,
                password,
            },
            status,
            primary_mailbox,
        })
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ProvisionAccountRequest<'a> {
    account_id: Uuid,
    handle: &'a str,
    address: &'a str,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProvisionResponse {
    address: String,
    username: String,
    password: String,
    jmap_url: String,
    #[serde(default)]
    owner_account_id: Option<Uuid>,
    #[serde(default)]
    inbound_ready: Option<bool>,
    #[serde(default)]
    outbound_ready: Option<bool>,
}

#[derive(Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConflictResponse {
    #[serde(default)]
    owner_account_id: Option<Uuid>,
    #[serde(default)]
    owner_kind: Option<String>,
}
