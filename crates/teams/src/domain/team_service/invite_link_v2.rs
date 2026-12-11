//! Version 2 shareable team invite links (`https://rox.one/@{handle}/join/{code}`),
//! encrypted restorable secrets, unified v2 + legacy revocation, serialized last-use
//! enforcement, and single-use opaque invite-to-intent exchange for `rox-one-web`.
//!
//! Security invariants:
//! - Invite secrets are 256-bit cryptographically random values; raw codes are never
//!   logged (`Debug` implementations redact them) and never stored in plaintext in
//!   PostgreSQL.
//! - Lookups use `token_hmac = HMAC-SHA256(hmac_key, code)` stored in `team_invite_links_v2`.
//! - Re-copying an existing link without rotation decrypts `token_ciphertext`
//!   (`AES-256-GCM`, 12-byte nonce prefix + ciphertext/tag, AAD bound to `(team_id, generation)`).
//! - GET / preview and `POST /public/invites/exchange` NEVER create team membership,
//!   NEVER increment `uses_count`, and NEVER bill a paid seat.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    future::Future,
    sync::{Arc, Mutex, OnceLock},
};

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use macro_user_id::handle::MailboxHandle;
use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;
use zeroize::Zeroizing;

#[cfg(feature = "outbound")]
use sqlx::{PgConnection, PgPool, Row};

use crate::domain::model::{CreateTeamError, TeamVisibility};

type HmacSha256 = Hmac<Sha256>;

/// Default TTL for an exchanged single-use opaque `intentToken`: 15 minutes.
pub const INVITE_INTENT_TTL_SECS: i64 = 15 * 60;

/// Raw entropy size for v2 invite codes and intent tokens (256 bits).
pub const INVITE_SECRET_BYTES: usize = 32;

/// AES-256-GCM nonce length in bytes (96 bits).
const AES_GCM_NONCE_BYTES: usize = 12;

/// Minimum AES-256-GCM ciphertext length: 12-byte nonce + 16-byte authentication tag.
const MIN_CIPHERTEXT_BLOB_BYTES: usize = AES_GCM_NONCE_BYTES + 16;

/// Base shared storage quota provisioned on Team creation: 10 GB (decimal).
pub const TEAM_BASE_QUOTA_BYTES: i64 = 10_000_000_000;

/// Outbox event type written transactionally on Team creation.
pub const TEAM_CREATED_OUTBOX_EVENT_TYPE: &str = "team.created";

/// Outbox event schema version for `team.created.v1`.
pub const TEAM_CREATED_OUTBOX_EVENT_VERSION: i32 = 1;

/// Process-local fallback keyring used when environment keys are not configured.
static FALLBACK_KEYRING: OnceLock<InviteLinkV2Keyring> = OnceLock::new();

/// Formats the canonical public v2 team invite URL: `https://rox.one/@{handle}/join/{code}`.
pub fn format_v2_invite_url(handle: &str, code: &str) -> String {
    let normalized = handle.trim().trim_start_matches('@').to_ascii_lowercase();
    format!("https://rox.one/@{normalized}/join/{code}")
}

/// Cryptographic failures when encrypting, decrypting, or verifying invite link secrets.
#[derive(Debug, thiserror::Error)]
pub enum InviteLinkV2CryptoError {
    /// AES-256-GCM encryption failed.
    #[error("failed to encrypt invite link secret")]
    EncryptionFailed,
    /// AES-256-GCM decryption failed (wrong key, corrupted blob, or mismatched AAD).
    #[error("failed to decrypt invite link secret")]
    DecryptionFailed,
    /// Decrypted bytes were not valid UTF-8.
    #[error("decrypted invite link secret was not valid UTF-8")]
    InvalidUtf8,
}

/// Key material held outside the database for v2 invite link HMAC indexing and
/// AES-256-GCM authenticated encryption.
#[derive(Clone)]
pub struct InviteLinkV2Keyring {
    hmac_key: Zeroizing<[u8; 32]>,
    enc_key: Zeroizing<[u8; 32]>,
}

impl fmt::Debug for InviteLinkV2Keyring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InviteLinkV2Keyring(<redacted>)")
    }
}

impl InviteLinkV2Keyring {
    /// Constructs a keyring from explicit 256-bit HMAC and encryption keys.
    pub fn new(hmac_key: [u8; 32], enc_key: [u8; 32]) -> Self {
        Self {
            hmac_key: Zeroizing::new(hmac_key),
            enc_key: Zeroizing::new(enc_key),
        }
    }

    /// Loads keys from `TEAM_INVITE_V2_HMAC_KEY` and `TEAM_INVITE_V2_ENC_KEY`
    /// when configured, falling back to a shared process-local random keyring.
    #[allow(
        clippy::disallowed_methods,
        reason = "optional env override for invite link v2 keyring with process-local fallback"
    )]
    pub fn from_env_or_ephemeral() -> Self {
        let hmac_env = std::env::var("TEAM_INVITE_V2_HMAC_KEY").ok();
        let enc_env = std::env::var("TEAM_INVITE_V2_ENC_KEY").ok();
        if let (Some(hmac_raw), Some(enc_raw)) = (hmac_env, enc_env)
            && !hmac_raw.trim().is_empty()
            && !enc_raw.trim().is_empty()
        {
            return Self::new(
                derive_key_32("rox:invite_v2:hmac", hmac_raw.trim()),
                derive_key_32("rox:invite_v2:enc", enc_raw.trim()),
            );
        }
        FALLBACK_KEYRING
            .get_or_init(|| {
                let mut hmac_key = [0u8; 32];
                let mut enc_key = [0u8; 32];
                rand::rng().fill_bytes(&mut hmac_key);
                rand::rng().fill_bytes(&mut enc_key);
                Self::new(hmac_key, enc_key)
            })
            .clone()
    }

    /// Generates a cryptographically random 256-bit URL-safe invite code.
    pub fn generate_code() -> String {
        let mut raw = [0u8; INVITE_SECRET_BYTES];
        rand::rng().fill_bytes(&mut raw);
        URL_SAFE_NO_PAD.encode(raw)
    }

    /// Generates a cryptographically random 256-bit URL-safe single-use intent token.
    pub fn generate_intent_token() -> String {
        let mut raw = [0u8; INVITE_SECRET_BYTES];
        rand::rng().fill_bytes(&mut raw);
        URL_SAFE_NO_PAD.encode(raw)
    }

    /// Computes the deterministic lookup digest `HMAC-SHA256(hmac_key, code)`.
    pub fn compute_hmac(&self, code: &str) -> [u8; 32] {
        let mut mac =
            <HmacSha256 as Mac>::new_from_slice(&*self.hmac_key).expect("HMAC accepts any key length");
        mac.update(code.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        out
    }

    /// Computes a domain-separated HMAC digest for indexing opaque intent tokens.
    pub fn compute_intent_hmac(&self, intent_token: &str) -> [u8; 32] {
        let mut mac =
            <HmacSha256 as Mac>::new_from_slice(&*self.hmac_key).expect("HMAC accepts any key length");
        mac.update(b"intent:");
        mac.update(intent_token.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        out
    }

    /// Constant-time verification of `code` against an indexed `token_hmac`.
    pub fn verify_hmac(&self, code: &str, expected_hmac: &[u8]) -> bool {
        let actual = self.compute_hmac(code);
        expected_hmac.len() == actual.len() && bool::from(actual.ct_eq(expected_hmac))
    }

    /// Encrypts `code` with AES-256-GCM binding AAD to `(team_id, generation)`.
    /// Output format: `nonce (12 bytes) || ciphertext_with_tag`.
    pub fn encrypt_code(
        &self,
        team_id: Uuid,
        generation: i32,
        code: &str,
    ) -> Result<Vec<u8>, InviteLinkV2CryptoError> {
        let cipher = Aes256Gcm::new_from_slice(&*self.enc_key)
            .map_err(|_| InviteLinkV2CryptoError::EncryptionFailed)?;
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let aad = invite_aad(team_id, generation);
        let ciphertext = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: code.as_bytes(),
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| InviteLinkV2CryptoError::EncryptionFailed)?;

        let mut blob = Vec::with_capacity(AES_GCM_NONCE_BYTES + ciphertext.len());
        blob.extend_from_slice(nonce.as_ref());
        blob.extend_from_slice(&ciphertext);
        Ok(blob)
    }

    /// Decrypts a `nonce || ciphertext_with_tag` blob bound to `(team_id, generation)`.
    pub fn decrypt_code(
        &self,
        team_id: Uuid,
        generation: i32,
        blob: &[u8],
    ) -> Result<String, InviteLinkV2CryptoError> {
        if blob.len() < MIN_CIPHERTEXT_BLOB_BYTES {
            return Err(InviteLinkV2CryptoError::DecryptionFailed);
        }
        let cipher = Aes256Gcm::new_from_slice(&*self.enc_key)
            .map_err(|_| InviteLinkV2CryptoError::DecryptionFailed)?;
        let nonce_bytes: [u8; AES_GCM_NONCE_BYTES] = blob[..AES_GCM_NONCE_BYTES]
            .try_into()
            .map_err(|_| InviteLinkV2CryptoError::DecryptionFailed)?;
        let ciphertext = &blob[AES_GCM_NONCE_BYTES..];
        let aad = invite_aad(team_id, generation);

        let plaintext = Zeroizing::new(
            cipher
                .decrypt(
                    &Nonce::from(nonce_bytes),
                    Payload {
                        msg: ciphertext,
                        aad: aad.as_bytes(),
                    },
                )
                .map_err(|_| InviteLinkV2CryptoError::DecryptionFailed)?,
        );
        String::from_utf8(plaintext.to_vec()).map_err(|_| InviteLinkV2CryptoError::InvalidUtf8)
    }
}

fn derive_key_32(purpose: &str, raw: &str) -> [u8; 32] {
    if let Ok(decoded) = URL_SAFE_NO_PAD.decode(raw)
        && decoded.len() == 32
    {
        let mut key = [0u8; 32];
        key.copy_from_slice(&decoded);
        return key;
    }
    let mut hasher = Sha256::new();
    hasher.update(purpose.as_bytes());
    hasher.update(b":");
    hasher.update(raw.as_bytes());
    let digest = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&digest);
    key
}

fn invite_aad(team_id: Uuid, generation: i32) -> String {
    format!("rox:team_invite_v2:{team_id}:{generation}")
}

/// Persisted representation of a v2 invite link row (`team_invite_links_v2`).
/// Notice: never stores plaintext code.
#[derive(Clone, PartialEq, Eq)]
pub struct TeamInviteLinkV2Record {
    /// Invite link row ID.
    pub id: Uuid,
    /// Owning team ID.
    pub team_id: Uuid,
    /// Monotonic generation number; incremented on rotation.
    pub generation: i32,
    /// `HMAC-SHA256(hmac_key, code)` lookup index.
    pub token_hmac: Vec<u8>,
    /// `AES-256-GCM(enc_key, nonce || ciphertext)` for authorized re-copying.
    pub token_ciphertext: Vec<u8>,
    /// Optional cap on total successful joins through this link.
    pub max_uses: Option<i32>,
    /// Number of completed joins recorded against this link.
    pub uses_count: i32,
    /// Optional expiration timestamp.
    pub expires_at: Option<DateTime<Utc>>,
    /// Timestamp when the link was revoked or rotated out.
    pub revoked_at: Option<DateTime<Utc>>,
    /// Account UUID that minted this link.
    pub created_by: Uuid,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

impl fmt::Debug for TeamInviteLinkV2Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TeamInviteLinkV2Record")
            .field("id", &self.id)
            .field("team_id", &self.team_id)
            .field("generation", &self.generation)
            .field("token_hmac", &"<redacted>")
            .field("token_ciphertext", &"<redacted>")
            .field("max_uses", &self.max_uses)
            .field("uses_count", &self.uses_count)
            .field("expires_at", &self.expires_at)
            .field("revoked_at", &self.revoked_at)
            .field("created_by", &self.created_by)
            .field("created_at", &self.created_at)
            .finish()
    }
}

/// Authorized admin view of an active v2 invite link, decrypted from `token_ciphertext`.
#[derive(Clone, PartialEq, Eq)]
pub struct MintedInviteLinkV2 {
    /// Invite link row ID.
    pub id: Uuid,
    /// Owning team ID.
    pub team_id: Uuid,
    /// Link generation.
    pub generation: i32,
    /// Team `@handle` bound to this link.
    pub handle: String,
    /// Decrypted secret code (redacted in `Debug`).
    pub code: String,
    /// Canonical `https://rox.one/@{handle}/join/{code}` URL (redacted in `Debug`).
    pub url: String,
    /// Optional maximum use limit.
    pub max_uses: Option<i32>,
    /// Current completed use count.
    pub uses_count: i32,
    /// Optional expiration timestamp.
    pub expires_at: Option<DateTime<Utc>>,
}

impl fmt::Debug for MintedInviteLinkV2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MintedInviteLinkV2")
            .field("id", &self.id)
            .field("team_id", &self.team_id)
            .field("generation", &self.generation)
            .field("handle", &self.handle)
            .field("code", &"<redacted>")
            .field("url", &"<redacted>")
            .field("max_uses", &self.max_uses)
            .field("uses_count", &self.uses_count)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Parsed invite link format accepted by `POST /public/invites/exchange`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteFormat {
    /// Canonical v2 link: `https://rox.one/@{handle}/join/{code}`.
    V2,
    /// Legacy link: `/app/team-invite?link={code}`.
    Legacy,
}

impl InviteFormat {
    /// Parses `"v2"` or `"legacy"`.
    pub fn parse(raw: &str) -> Result<Self, InviteExchangeError> {
        match raw.trim() {
            "v2" => Ok(Self::V2),
            "legacy" => Ok(Self::Legacy),
            _ => Err(InviteExchangeError::Invalid(
                "format must be \"v2\" or \"legacy\"".to_owned(),
            )),
        }
    }
}

/// Request body for `POST /public/invites/exchange` (matches `rox-one-web/src/backend.ts`).
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "axum", derive(utoipa::ToSchema))]
pub struct ExchangeInviteRequest {
    /// `"v2"` or `"legacy"`.
    pub format: String,
    /// Team `@handle` from the link path (required when `format == "v2"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// Raw invite secret from the link (never logged).
    pub code: String,
}

impl fmt::Debug for ExchangeInviteRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExchangeInviteRequest")
            .field("format", &self.format)
            .field("handle", &self.handle)
            .field("code", &"<redacted>")
            .finish()
    }
}

/// Response body for `POST /public/invites/exchange` (matches `rox-one-web/src/backend.ts`).
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "axum", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ExchangeInviteResponse {
    /// Single-use opaque intent token passed through auth without leaking the invite code.
    pub intent_token: String,
    /// RFC3339 expiration timestamp of the intent token (15 minutes TTL).
    pub expires_at: DateTime<Utc>,
}

impl fmt::Debug for ExchangeInviteResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExchangeInviteResponse")
            .field("intent_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Read-only invite preview metadata returned by GET / link unfurling without side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitePreview {
    /// Team ID referenced by the invite.
    pub team_id: Uuid,
    /// Team display name.
    pub team_name: String,
    /// Active team `@handle`, if bound.
    pub handle: Option<String>,
}

/// Errors returned by `POST /public/invites/exchange` and preview validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InviteExchangeError {
    /// Malformed request format, missing/invalid handle, or malformed code (`400 Bad Request`).
    #[error("invalid invite exchange request: {0}")]
    Invalid(String),
    /// Unknown invite code (`404 Not Found`).
    #[error("invite code not found")]
    NotFound,
    /// Supplied `@handle` does not match the team's active `@handle` (`403 Forbidden`).
    #[error("invite handle does not match team")]
    HandleMismatch,
    /// Invite link was revoked or rotated (`410 Gone`).
    #[error("invite link has been revoked")]
    Revoked,
    /// Invite link expired or reached `max_uses` (`409 Conflict`).
    #[error("invite link has expired or reached its usage limit")]
    Expired,
    /// Unexpected internal error (`500 Internal Server Error`).
    #[error("invite exchange failed: {0}")]
    Internal(String),
}

impl InviteExchangeError {
    /// Machine-readable error code matching `rox-one-web/src/backend.ts`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) | Self::NotFound => "invalid",
            Self::HandleMismatch => "handle_mismatch",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::Internal(_) => "internal",
        }
    }
}

/// Outcome of explicitly redeeming an invite or intent token via authenticated POST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteRedeemOutcome {
    /// Account joined the team and consumed one invite use.
    Joined {
        /// Joined team ID.
        team_id: Uuid,
        /// Joining account ID.
        account_id: Uuid,
        /// Updated `uses_count` on the v2 link (`0` for legacy links).
        uses_count: i32,
    },
    /// Account was already a member of this team; no additional use or seat was billed.
    AlreadyMember {
        /// Team ID.
        team_id: Uuid,
        /// Account ID.
        account_id: Uuid,
    },
}

/// Errors returned when explicitly redeeming an invite intent or code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InviteRedeemError {
    /// Intent token does not exist.
    #[error("invite intent token not found")]
    IntentNotFound,
    /// Intent token TTL elapsed.
    #[error("invite intent token expired")]
    IntentExpired,
    /// Single-use intent token was already redeemed.
    #[error("invite intent token was already used")]
    IntentAlreadyConsumed,
    /// Underlying invite code was revoked or rotated.
    #[error("invite link has been revoked")]
    LinkRevoked,
    /// Underlying invite code expired or exhausted `max_uses`.
    #[error("invite link has expired or reached its usage limit")]
    LinkExpiredOrExhausted,
    /// Team handle changed or did not match the link handle.
    #[error("invite handle does not match team")]
    HandleMismatch,
    /// Account already belongs to a different team.
    #[error("account already belongs to another team")]
    AlreadyInAnotherTeam,
    /// Unexpected storage error.
    #[error("failed to redeem invite: {0}")]
    Internal(String),
}

/// Service port for `POST /public/invites/exchange`.
pub trait InviteExchangeService: Clone + Send + Sync + 'static {
    /// Validates an invite link (v2 or legacy) and mints a single-use opaque
    /// 15-minute `intentToken` without joining the team or consuming a seat.
    fn exchange_invite_to_intent(
        &self,
        req: ExchangeInviteRequest,
    ) -> impl Future<Output = Result<ExchangeInviteResponse, InviteExchangeError>> + Send;
}

/// PII-free outbox event recorded when a Team is created.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TeamCreatedOutboxEvent {
    /// Outbox event UUID.
    pub id: Uuid,
    /// Event type (`"team.created"`).
    pub event_type: String,
    /// Schema version (`1`).
    pub event_version: i32,
    /// Aggregate team ID.
    pub team_id: Uuid,
    /// Bound canonical team handle, if set.
    pub handle: Option<String>,
    /// Owner account ID.
    pub owner_account_id: Uuid,
}

/// Result of registering a Team in the in-memory engine (used for T08/T09 verification).
#[derive(Debug, Clone)]
pub struct RegisteredTeamSnapshot {
    /// Team ID.
    pub team_id: Uuid,
    /// Display name.
    pub name: String,
    /// Bound canonical `@handle`.
    pub handle: String,
    /// Public profile visibility (`"private"` by default).
    pub visibility: TeamVisibility,
    /// Team shared storage base quota (10 GB).
    pub base_quota_bytes: i64,
    /// Creator's explicit consented storage contribution cap (`0` by default).
    pub storage_contribution_cap_bytes: i64,
    /// First generation v2 invite link.
    pub initial_invite: MintedInviteLinkV2,
    /// Outbox event ID (`team.created.v1`).
    pub outbox_event_id: Uuid,
}

#[derive(Clone)]
struct TeamEntry {
    name: String,
    active_handle: String,
    visibility: TeamVisibility,
    base_quota_bytes: i64,
    storage_contribution_cap_bytes: i64,
}

#[derive(Clone)]
struct LegacyLinkEntry {
    team_id: Uuid,
    token_hmac: [u8; 32],
    revoked_at: Option<DateTime<Utc>>,
}

#[derive(Clone)]
enum IntentTarget {
    V2 { link_id: Uuid, handle: String },
    Legacy { token_hmac: [u8; 32] },
}

#[derive(Clone)]
struct StoredIntent {
    team_id: Uuid,
    target: IntentTarget,
    expires_at: DateTime<Utc>,
    consumed: bool,
}

struct InMemoryState {
    teams: HashMap<Uuid, TeamEntry>,
    idempotency_keys: HashMap<(Uuid, String), Uuid>,
    active_handles: HashMap<String, Uuid>,
    retired_handles: HashSet<String>,
    v2_links: HashMap<Uuid, TeamInviteLinkV2Record>,
    v2_by_hmac: HashMap<[u8; 32], Uuid>,
    legacy_links: HashMap<[u8; 32], LegacyLinkEntry>,
    intents_by_hmac: HashMap<[u8; 32], StoredIntent>,
    /// `account_id -> team_id` (enforcing single-team membership invariant).
    account_team: HashMap<Uuid, Uuid>,
    /// `team_id -> member account IDs`.
    team_members: HashMap<Uuid, Vec<Uuid>>,
    /// Number of billed paid seats recorded per team (excluding owner / previews).
    billed_seats: HashMap<Uuid, usize>,
    /// PII-free `team.created.v1` outbox records.
    outbox_events: Vec<TeamCreatedOutboxEvent>,
}

/// Pure thread-safe in-memory engine implementing Team creation idempotency,
/// v2 encrypted invite links, unified v2+legacy revocation, serialized last-use
/// races, and `POST /public/invites/exchange`.
#[derive(Clone)]
pub struct InMemoryInviteLinkV2Engine {
    keyring: InviteLinkV2Keyring,
    state: Arc<Mutex<InMemoryState>>,
}

impl InMemoryInviteLinkV2Engine {
    /// Creates an empty engine backed by the supplied `InviteLinkV2Keyring`.
    pub fn new(keyring: InviteLinkV2Keyring) -> Self {
        Self {
            keyring,
            state: Arc::new(Mutex::new(InMemoryState {
                teams: HashMap::new(),
                idempotency_keys: HashMap::new(),
                active_handles: HashMap::new(),
                retired_handles: HashSet::new(),
                v2_links: HashMap::new(),
                v2_by_hmac: HashMap::new(),
                legacy_links: HashMap::new(),
                intents_by_hmac: HashMap::new(),
                account_team: HashMap::new(),
                team_members: HashMap::new(),
                billed_seats: HashMap::new(),
                outbox_events: Vec::new(),
            })),
        }
    }

    /// Returns a clone of the keyring used by this engine.
    pub fn keyring(&self) -> InviteLinkV2Keyring {
        self.keyring.clone()
    }

    /// Idempotently creates a Team with a unified `@handle`, private-by-default
    /// `public_profiles` state, 10 GB base storage quota, explicit `0`-default
    /// contribution cap, generation-1 v2 invite link, and one `team.created.v1`
    /// outbox event.
    #[allow(
        clippy::too_many_arguments,
        reason = "explicit inputs for idempotent team creation"
    )]
    pub fn create_team_idempotent(
        &self,
        idempotency_key: &str,
        owner_account_id: Uuid,
        name: &str,
        raw_handle: &str,
        visibility: Option<TeamVisibility>,
        storage_contribution_cap_bytes: Option<i64>,
        now: DateTime<Utc>,
    ) -> Result<RegisteredTeamSnapshot, CreateTeamError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(CreateTeamError::InvalidTeamName(name.to_owned()));
        }
        let handle = MailboxHandle::parse_normalized(raw_handle)
            .map_err(|_| CreateTeamError::InvalidHandle(raw_handle.to_owned()))?;
        let visibility = visibility.unwrap_or(TeamVisibility::Private);
        let cap = storage_contribution_cap_bytes.unwrap_or(0);
        if cap < 0 {
            return Err(CreateTeamError::InvalidStorageContribution(cap));
        }

        let mut state = self.state.lock().expect("invite engine lock poisoned");
        let idem_pair = (owner_account_id, idempotency_key.to_owned());
        if let Some(&existing_team_id) = state.idempotency_keys.get(&idem_pair) {
            return self.snapshot_team_locked(&state, existing_team_id);
        }

        if state.account_team.contains_key(&owner_account_id) {
            return Err(CreateTeamError::AlreadyOnTeam);
        }
        if state.active_handles.contains_key(handle.as_str())
            || state.retired_handles.contains(handle.as_str())
        {
            return Err(CreateTeamError::HandleTaken);
        }

        let team_id = Uuid::now_v7();
        let entry = TeamEntry {
            name: trimmed_name.to_owned(),
            active_handle: handle.as_str().to_owned(),
            visibility,
            base_quota_bytes: TEAM_BASE_QUOTA_BYTES,
            storage_contribution_cap_bytes: cap,
        };
        state.teams.insert(team_id, entry);
        state
            .active_handles
            .insert(handle.as_str().to_owned(), team_id);
        state.idempotency_keys.insert(idem_pair, team_id);
        state.account_team.insert(owner_account_id, team_id);
        state.team_members.insert(team_id, vec![owner_account_id]);
        state.billed_seats.insert(team_id, 0);

        let code = InviteLinkV2Keyring::generate_code();
        let token_hmac = self.keyring.compute_hmac(&code);
        let token_ciphertext = self
            .keyring
            .encrypt_code(team_id, 1, &code)
            .map_err(|e| CreateTeamError::StorageLayerError(e.into()))?;
        let link_id = Uuid::now_v7();
        let record = TeamInviteLinkV2Record {
            id: link_id,
            team_id,
            generation: 1,
            token_hmac: token_hmac.to_vec(),
            token_ciphertext,
            max_uses: None,
            uses_count: 0,
            expires_at: None,
            revoked_at: None,
            created_by: owner_account_id,
            created_at: now,
        };
        state.v2_links.insert(link_id, record);
        state.v2_by_hmac.insert(token_hmac, link_id);

        let outbox_id = Uuid::now_v7();
        state.outbox_events.push(TeamCreatedOutboxEvent {
            id: outbox_id,
            event_type: TEAM_CREATED_OUTBOX_EVENT_TYPE.to_owned(),
            event_version: TEAM_CREATED_OUTBOX_EVENT_VERSION,
            team_id,
            handle: Some(handle.as_str().to_owned()),
            owner_account_id,
        });

        self.snapshot_team_locked(&state, team_id)
    }

    fn snapshot_team_locked(
        &self,
        state: &InMemoryState,
        team_id: Uuid,
    ) -> Result<RegisteredTeamSnapshot, CreateTeamError> {
        let team = state
            .teams
            .get(&team_id)
            .ok_or_else(|| CreateTeamError::StorageLayerError(anyhow::anyhow!("team missing")))?;
        let active_record = state
            .v2_links
            .values()
            .filter(|rec| rec.team_id == team_id && rec.revoked_at.is_none())
            .max_by_key(|rec| rec.generation)
            .ok_or_else(|| {
                CreateTeamError::StorageLayerError(anyhow::anyhow!("initial invite missing"))
            })?;
        let code = self
            .keyring
            .decrypt_code(
                team_id,
                active_record.generation,
                &active_record.token_ciphertext,
            )
            .map_err(|e| CreateTeamError::StorageLayerError(e.into()))?;
        let url = format_v2_invite_url(&team.active_handle, &code);
        let outbox_event_id = state
            .outbox_events
            .iter()
            .find(|e| e.team_id == team_id && e.event_type == TEAM_CREATED_OUTBOX_EVENT_TYPE)
            .map(|e| e.id)
            .ok_or_else(|| {
                CreateTeamError::StorageLayerError(anyhow::anyhow!("outbox event missing"))
            })?;

        Ok(RegisteredTeamSnapshot {
            team_id,
            name: team.name.clone(),
            handle: team.active_handle.clone(),
            visibility: team.visibility,
            base_quota_bytes: team.base_quota_bytes,
            storage_contribution_cap_bytes: team.storage_contribution_cap_bytes,
            initial_invite: MintedInviteLinkV2 {
                id: active_record.id,
                team_id,
                generation: active_record.generation,
                handle: team.active_handle.clone(),
                code,
                url,
                max_uses: active_record.max_uses,
                uses_count: active_record.uses_count,
                expires_at: active_record.expires_at,
            },
            outbox_event_id,
        })
    }

    /// Mints or rotates the team's active v2 invite link (`generation += 1`),
    /// immediately revoking all prior active v2 links for the team.
    pub fn mint_or_rotate_v2_link(
        &self,
        team_id: Uuid,
        created_by: Uuid,
        max_uses: Option<i32>,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<MintedInviteLinkV2, InviteExchangeError> {
        if let Some(limit) = max_uses
            && limit <= 0
        {
            return Err(InviteExchangeError::Invalid(
                "max_uses must be positive".to_owned(),
            ));
        }

        let mut state = self.state.lock().expect("invite engine lock poisoned");
        let handle = state
            .teams
            .get(&team_id)
            .ok_or(InviteExchangeError::NotFound)?
            .active_handle
            .clone();

        let mut max_generation = 0;
        for record in state.v2_links.values_mut() {
            if record.team_id == team_id {
                max_generation = max_generation.max(record.generation);
                if record.revoked_at.is_none() {
                    record.revoked_at = Some(now);
                }
            }
        }
        let next_generation = max_generation + 1;
        let code = InviteLinkV2Keyring::generate_code();
        let token_hmac = self.keyring.compute_hmac(&code);
        let token_ciphertext = self
            .keyring
            .encrypt_code(team_id, next_generation, &code)
            .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

        let id = Uuid::now_v7();
        let record = TeamInviteLinkV2Record {
            id,
            team_id,
            generation: next_generation,
            token_hmac: token_hmac.to_vec(),
            token_ciphertext,
            max_uses,
            uses_count: 0,
            expires_at,
            revoked_at: None,
            created_by,
            created_at: now,
        };
        state.v2_links.insert(id, record);
        state.v2_by_hmac.insert(token_hmac, id);

        let url = format_v2_invite_url(&handle, &code);
        Ok(MintedInviteLinkV2 {
            id,
            team_id,
            generation: next_generation,
            handle,
            code,
            url,
            max_uses,
            uses_count: 0,
            expires_at,
        })
    }

    /// Decrypts and returns the team's currently active v2 link for re-copying
    /// without rotating the code.
    pub fn get_active_v2_link(
        &self,
        team_id: Uuid,
    ) -> Result<Option<MintedInviteLinkV2>, InviteLinkV2CryptoError> {
        let state = self.state.lock().expect("invite engine lock poisoned");
        let Some(team) = state.teams.get(&team_id) else {
            return Ok(None);
        };
        let Some(record) = state
            .v2_links
            .values()
            .filter(|rec| rec.team_id == team_id && rec.revoked_at.is_none())
            .max_by_key(|rec| rec.generation)
        else {
            return Ok(None);
        };
        let code = self
            .keyring
            .decrypt_code(team_id, record.generation, &record.token_ciphertext)?;
        let url = format_v2_invite_url(&team.active_handle, &code);
        Ok(Some(MintedInviteLinkV2 {
            id: record.id,
            team_id,
            generation: record.generation,
            handle: team.active_handle.clone(),
            code,
            url,
            max_uses: record.max_uses,
            uses_count: record.uses_count,
            expires_at: record.expires_at,
        }))
    }

    /// Returns the raw stored `TeamInviteLinkV2Record` (for verifying no plaintext is stored).
    pub fn stored_v2_record(&self, link_id: Uuid) -> Option<TeamInviteLinkV2Record> {
        let state = self.state.lock().expect("invite engine lock poisoned");
        state.v2_links.get(&link_id).cloned()
    }

    /// Registers a legacy `/app/team-invite?link={code}` secret for a team.
    pub fn register_legacy_link(&self, team_id: Uuid, legacy_code: &str) {
        let token_hmac = self.keyring.compute_hmac(legacy_code);
        let mut state = self.state.lock().expect("invite engine lock poisoned");
        state.legacy_links.insert(
            token_hmac,
            LegacyLinkEntry {
                team_id,
                token_hmac,
                revoked_at: None,
            },
        );
    }

    /// Unified revocation across both v2 (`https://rox.one/@handle/join/<code>`)
    /// and legacy (`/app/team-invite?link=<code>`) formats for `team_id`.
    pub fn revoke_all_team_links(&self, team_id: Uuid, now: DateTime<Utc>) {
        let mut state = self.state.lock().expect("invite engine lock poisoned");
        for record in state.v2_links.values_mut() {
            if record.team_id == team_id && record.revoked_at.is_none() {
                record.revoked_at = Some(now);
            }
        }
        for legacy in state.legacy_links.values_mut() {
            if legacy.team_id == team_id && legacy.revoked_at.is_none() {
                legacy.revoked_at = Some(now);
            }
        }
    }

    /// Changes the team's active `@handle`, retiring the previous handle and
    /// immediately invalidating prior links bound to the old handle.
    pub fn change_team_handle(
        &self,
        team_id: Uuid,
        new_handle: &str,
        now: DateTime<Utc>,
    ) -> Result<String, CreateTeamError> {
        let parsed = MailboxHandle::parse_normalized(new_handle)
            .map_err(|_| CreateTeamError::InvalidHandle(new_handle.to_owned()))?;
        let mut state = self.state.lock().expect("invite engine lock poisoned");
        if state.active_handles.contains_key(parsed.as_str())
            || state.retired_handles.contains(parsed.as_str())
        {
            return Err(CreateTeamError::HandleTaken);
        }
        let old_handle = {
            let team = state.teams.get_mut(&team_id).ok_or_else(|| {
                CreateTeamError::StorageLayerError(anyhow::anyhow!("team not found"))
            })?;
            std::mem::replace(&mut team.active_handle, parsed.as_str().to_owned())
        };
        state.active_handles.remove(&old_handle);
        state.retired_handles.insert(old_handle);
        state
            .active_handles
            .insert(parsed.as_str().to_owned(), team_id);
        for record in state.v2_links.values_mut() {
            if record.team_id == team_id && record.revoked_at.is_none() {
                record.revoked_at = Some(now);
            }
        }
        Ok(parsed.into_string())
    }

    /// Read-only GET / unfurl preview check: NEVER joins, NEVER increments `uses_count`,
    /// NEVER bills any paid seat.
    pub fn preview_get_link(
        &self,
        format: &str,
        handle: Option<&str>,
        code: &str,
        now: DateTime<Utc>,
    ) -> Result<InvitePreview, InviteExchangeError> {
        let parsed_format = InviteFormat::parse(format)?;
        validate_raw_code(code)?;
        let state = self.state.lock().expect("invite engine lock poisoned");
        let (team_id, _target) = self.validate_link_locked(
            &state,
            parsed_format,
            handle,
            code,
            now,
        )?;
        let team = state
            .teams
            .get(&team_id)
            .ok_or(InviteExchangeError::NotFound)?;
        Ok(InvitePreview {
            team_id,
            team_name: team.name.clone(),
            handle: Some(team.active_handle.clone()),
        })
    }

    /// Validates an invite link and issues a single-use opaque 15-minute `intentToken`.
    /// Never joins the team, never increments `uses_count`, never bills a seat.
    pub fn exchange_invite_to_intent_at(
        &self,
        req: &ExchangeInviteRequest,
        now: DateTime<Utc>,
    ) -> Result<ExchangeInviteResponse, InviteExchangeError> {
        let parsed_format = InviteFormat::parse(&req.format)?;
        validate_raw_code(&req.code)?;

        let mut state = self.state.lock().expect("invite engine lock poisoned");
        let (team_id, target) = self.validate_link_locked(
            &state,
            parsed_format,
            req.handle.as_deref(),
            &req.code,
            now,
        )?;

        let intent_token = InviteLinkV2Keyring::generate_intent_token();
        let intent_hmac = self.keyring.compute_intent_hmac(&intent_token);
        let expires_at = now + Duration::seconds(INVITE_INTENT_TTL_SECS);
        state.intents_by_hmac.insert(
            intent_hmac,
            StoredIntent {
                team_id,
                target,
                expires_at,
                consumed: false,
            },
        );

        Ok(ExchangeInviteResponse {
            intent_token,
            expires_at,
        })
    }

    /// Explicitly redeems a single-use `intentToken` on authenticated POST,
    /// atomically serializing `uses_count + 1 <= max_uses` against revocation and
    /// concurrent redemptions.
    pub fn redeem_intent(
        &self,
        intent_token: &str,
        account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<InviteRedeemOutcome, InviteRedeemError> {
        let intent_hmac = self.keyring.compute_intent_hmac(intent_token);
        let mut state = self.state.lock().expect("invite engine lock poisoned");

        let intent_snapshot = match state.intents_by_hmac.get(&intent_hmac) {
            None => return Err(InviteRedeemError::IntentNotFound),
            Some(intent) if intent.consumed => return Err(InviteRedeemError::IntentAlreadyConsumed),
            Some(intent) if intent.expires_at <= now => {
                return Err(InviteRedeemError::IntentExpired);
            }
            Some(intent) => intent.clone(),
        };

        if let Some(&existing_team_id) = state.account_team.get(&account_id) {
            if existing_team_id == intent_snapshot.team_id {
                if let Some(intent) = state.intents_by_hmac.get_mut(&intent_hmac) {
                    intent.consumed = true;
                }
                return Ok(InviteRedeemOutcome::AlreadyMember {
                    team_id: intent_snapshot.team_id,
                    account_id,
                });
            }
            return Err(InviteRedeemError::AlreadyInAnotherTeam);
        }

        let uses_count = match &intent_snapshot.target {
            IntentTarget::V2 { link_id, handle } => {
                let active_handle = state
                    .teams
                    .get(&intent_snapshot.team_id)
                    .map(|t| t.active_handle.as_str())
                    .ok_or(InviteRedeemError::LinkRevoked)?;
                if active_handle != handle {
                    return Err(InviteRedeemError::HandleMismatch);
                }
                let record = state
                    .v2_links
                    .get_mut(link_id)
                    .ok_or(InviteRedeemError::LinkRevoked)?;
                if record.revoked_at.is_some() {
                    return Err(InviteRedeemError::LinkRevoked);
                }
                if record.expires_at.is_some_and(|exp| exp <= now) {
                    return Err(InviteRedeemError::LinkExpiredOrExhausted);
                }
                if record.max_uses.is_some_and(|max| record.uses_count >= max) {
                    return Err(InviteRedeemError::LinkExpiredOrExhausted);
                }
                record.uses_count += 1;
                record.uses_count
            }
            IntentTarget::Legacy { token_hmac } => {
                let legacy = state
                    .legacy_links
                    .get(token_hmac)
                    .ok_or(InviteRedeemError::LinkRevoked)?;
                if legacy.revoked_at.is_some() {
                    return Err(InviteRedeemError::LinkRevoked);
                }
                0
            }
        };

        if let Some(intent) = state.intents_by_hmac.get_mut(&intent_hmac) {
            intent.consumed = true;
        }
        state
            .account_team
            .insert(account_id, intent_snapshot.team_id);
        state
            .team_members
            .entry(intent_snapshot.team_id)
            .or_default()
            .push(account_id);
        *state
            .billed_seats
            .entry(intent_snapshot.team_id)
            .or_insert(0) += 1;

        Ok(InviteRedeemOutcome::Joined {
            team_id: intent_snapshot.team_id,
            account_id,
            uses_count,
        })
    }

    /// Direct atomic v2 code consumption (used for racing last-use vs revocation).
    pub fn consume_v2_code_directly(
        &self,
        handle: &str,
        code: &str,
        account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<InviteRedeemOutcome, InviteRedeemError> {
        let parsed_handle = MailboxHandle::parse_normalized(handle)
            .map_err(|_| InviteRedeemError::HandleMismatch)?;
        let token_hmac = self.keyring.compute_hmac(code);
        let mut state = self.state.lock().expect("invite engine lock poisoned");

        let link_id = *state
            .v2_by_hmac
            .get(&token_hmac)
            .ok_or(InviteRedeemError::LinkRevoked)?;
        let team_id = state
            .v2_links
            .get(&link_id)
            .ok_or(InviteRedeemError::LinkRevoked)?
            .team_id;
        let active_handle = state
            .teams
            .get(&team_id)
            .map(|t| t.active_handle.as_str())
            .ok_or(InviteRedeemError::LinkRevoked)?;
        if active_handle != parsed_handle.as_str() {
            return Err(InviteRedeemError::HandleMismatch);
        }

        if let Some(&existing_team_id) = state.account_team.get(&account_id) {
            if existing_team_id == team_id {
                return Ok(InviteRedeemOutcome::AlreadyMember {
                    team_id,
                    account_id,
                });
            }
            return Err(InviteRedeemError::AlreadyInAnotherTeam);
        }

        let record = state
            .v2_links
            .get_mut(&link_id)
            .ok_or(InviteRedeemError::LinkRevoked)?;
        if record.revoked_at.is_some() {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if record.expires_at.is_some_and(|exp| exp <= now) {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }
        if record.max_uses.is_some_and(|max| record.uses_count >= max) {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }
        record.uses_count += 1;
        let uses_count = record.uses_count;

        state.account_team.insert(account_id, team_id);
        state
            .team_members
            .entry(team_id)
            .or_default()
            .push(account_id);
        *state.billed_seats.entry(team_id).or_insert(0) += 1;

        Ok(InviteRedeemOutcome::Joined {
            team_id,
            account_id,
            uses_count,
        })
    }

    fn validate_link_locked(
        &self,
        state: &InMemoryState,
        format: InviteFormat,
        raw_handle: Option<&str>,
        code: &str,
        now: DateTime<Utc>,
    ) -> Result<(Uuid, IntentTarget), InviteExchangeError> {
        let token_hmac = self.keyring.compute_hmac(code);
        match format {
            InviteFormat::V2 => {
                let raw_handle = raw_handle.ok_or_else(|| {
                    InviteExchangeError::Invalid("handle is required for v2 invites".to_owned())
                })?;
                let parsed_handle = MailboxHandle::parse_normalized(raw_handle)
                    .map_err(|_| InviteExchangeError::Invalid("invalid handle".to_owned()))?;
                let link_id = *state
                    .v2_by_hmac
                    .get(&token_hmac)
                    .ok_or(InviteExchangeError::NotFound)?;
                let record = state
                    .v2_links
                    .get(&link_id)
                    .ok_or(InviteExchangeError::NotFound)?;
                let team = state
                    .teams
                    .get(&record.team_id)
                    .ok_or(InviteExchangeError::NotFound)?;
                if team.active_handle != parsed_handle.as_str() {
                    return Err(InviteExchangeError::HandleMismatch);
                }
                if record.revoked_at.is_some() {
                    return Err(InviteExchangeError::Revoked);
                }
                if record.expires_at.is_some_and(|exp| exp <= now)
                    || record.max_uses.is_some_and(|max| record.uses_count >= max)
                {
                    return Err(InviteExchangeError::Expired);
                }
                Ok((
                    record.team_id,
                    IntentTarget::V2 {
                        link_id,
                        handle: parsed_handle.into_string(),
                    },
                ))
            }
            InviteFormat::Legacy => {
                let entry = state
                    .legacy_links
                    .get(&token_hmac)
                    .ok_or(InviteExchangeError::NotFound)?;
                if let Some(raw_handle) = raw_handle {
                    let parsed_handle = MailboxHandle::parse_normalized(raw_handle)
                        .map_err(|_| InviteExchangeError::Invalid("invalid handle".to_owned()))?;
                    let team = state
                        .teams
                        .get(&entry.team_id)
                        .ok_or(InviteExchangeError::NotFound)?;
                    if team.active_handle != parsed_handle.as_str() {
                        return Err(InviteExchangeError::HandleMismatch);
                    }
                }
                if entry.revoked_at.is_some() {
                    return Err(InviteExchangeError::Revoked);
                }
                Ok((
                    entry.team_id,
                    IntentTarget::Legacy {
                        token_hmac: entry.token_hmac,
                    },
                ))
            }
        }
    }

    /// Returns the number of members currently on `team_id` (including owner).
    pub fn member_count(&self, team_id: Uuid) -> usize {
        let state = self.state.lock().expect("invite engine lock poisoned");
        state.team_members.get(&team_id).map_or(0, Vec::len)
    }

    /// Returns the number of billed seats recorded for `team_id`.
    pub fn billed_seat_count(&self, team_id: Uuid) -> usize {
        let state = self.state.lock().expect("invite engine lock poisoned");
        state.billed_seats.get(&team_id).copied().unwrap_or(0)
    }

    /// Returns the current `uses_count` for a v2 invite link.
    pub fn link_uses_count(&self, link_id: Uuid) -> i32 {
        let state = self.state.lock().expect("invite engine lock poisoned");
        state
            .v2_links
            .get(&link_id)
            .map_or(0, |record| record.uses_count)
    }

    /// Returns all PII-free `team.created.v1` outbox events recorded for `team_id`.
    pub fn outbox_events_for_team(&self, team_id: Uuid) -> Vec<TeamCreatedOutboxEvent> {
        let state = self.state.lock().expect("invite engine lock poisoned");
        state
            .outbox_events
            .iter()
            .filter(|e| e.team_id == team_id)
            .cloned()
            .collect()
    }
}

impl InviteExchangeService for InMemoryInviteLinkV2Engine {
    async fn exchange_invite_to_intent(
        &self,
        req: ExchangeInviteRequest,
    ) -> Result<ExchangeInviteResponse, InviteExchangeError> {
        self.exchange_invite_to_intent_at(&req, Utc::now())
    }
}

fn validate_raw_code(code: &str) -> Result<(), InviteExchangeError> {
    if code.is_empty()
        || code.len() > 256
        || code
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(InviteExchangeError::Invalid(
            "invite code is empty or malformed".to_owned(),
        ));
    }
    Ok(())
}

/// PostgreSQL-backed multi-replica store for v2 invite links and
/// `POST /public/invites/exchange` intents (`team_invite_intents`).
#[cfg(feature = "outbound")]
#[derive(Clone)]
pub struct PgInviteLinkV2Store {
    pool: PgPool,
    keyring: InviteLinkV2Keyring,
}

#[cfg(feature = "outbound")]
impl PgInviteLinkV2Store {
    /// Creates a new PostgreSQL v2 invite link store.
    pub fn new(pool: PgPool, keyring: InviteLinkV2Keyring) -> Self {
        Self { pool, keyring }
    }

    /// Mints or rotates a team's v2 invite link inside an existing PostgreSQL
    /// transaction, revoking all previously active generations for that team.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 table"
    )]
    pub async fn mint_or_rotate_in_tx(
        conn: &mut PgConnection,
        keyring: &InviteLinkV2Keyring,
        team_id: Uuid,
        created_by: Uuid,
        max_uses: Option<i32>,
        expires_at: Option<DateTime<Utc>>,
    ) -> Result<(TeamInviteLinkV2Record, String), sqlx::Error> {
        sqlx::query(
            r#"
            UPDATE team_invite_links_v2
            SET revoked_at = NOW()
            WHERE team_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        let next_generation: i32 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(MAX(generation), 0) + 1
            FROM team_invite_links_v2
            WHERE team_id = $1
            "#,
        )
        .bind(team_id)
        .fetch_one(&mut *conn)
        .await?;

        let code = InviteLinkV2Keyring::generate_code();
        let token_hmac = keyring.compute_hmac(&code).to_vec();
        let token_ciphertext = keyring
            .encrypt_code(team_id, next_generation, &code)
            .map_err(|err| sqlx::Error::Protocol(err.to_string()))?;
        let id = Uuid::now_v7();

        let row = sqlx::query(
            r#"
            INSERT INTO team_invite_links_v2 (
                id, team_id, generation, token_hmac, token_ciphertext,
                max_uses, uses_count, expires_at, revoked_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, 0, $7, NULL, $8)
            RETURNING created_at
            "#,
        )
        .bind(id)
        .bind(team_id)
        .bind(next_generation)
        .bind(&token_hmac)
        .bind(&token_ciphertext)
        .bind(max_uses)
        .bind(expires_at)
        .bind(created_by)
        .fetch_one(&mut *conn)
        .await?;

        let created_at: DateTime<Utc> = row.try_get("created_at")?;
        Ok((
            TeamInviteLinkV2Record {
                id,
                team_id,
                generation: next_generation,
                token_hmac,
                token_ciphertext,
                max_uses,
                uses_count: 0,
                expires_at,
                revoked_at: None,
                created_by,
                created_at,
            },
            code,
        ))
    }

    /// Reads and decrypts the team's active v2 invite link without rotating it.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 and handles tables"
    )]
    pub async fn get_active_link(
        pool: &PgPool,
        keyring: &InviteLinkV2Keyring,
        team_id: Uuid,
    ) -> Result<Option<MintedInviteLinkV2>, anyhow::Error> {
        let row = sqlx::query(
            r#"
            SELECT l.id, l.team_id, l.generation, l.token_ciphertext,
                   l.max_uses, l.uses_count, l.expires_at, h.normalized AS handle
            FROM team_invite_links_v2 l
            LEFT JOIN handles h
              ON h.owner_kind = 'team' AND h.team_id = l.team_id AND h.state = 'active'
            WHERE l.team_id = $1 AND l.revoked_at IS NULL
            ORDER BY l.generation DESC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        let Some(handle): Option<String> = row.try_get("handle")? else {
            return Ok(None);
        };
        let id: Uuid = row.try_get("id")?;
        let generation: i32 = row.try_get("generation")?;
        let ciphertext: Vec<u8> = row.try_get("token_ciphertext")?;
        let max_uses: Option<i32> = row.try_get("max_uses")?;
        let uses_count: i32 = row.try_get("uses_count")?;
        let expires_at: Option<DateTime<Utc>> = row.try_get("expires_at")?;

        let code = keyring.decrypt_code(team_id, generation, &ciphertext)?;
        let url = format_v2_invite_url(&handle, &code);
        Ok(Some(MintedInviteLinkV2 {
            id,
            team_id,
            generation,
            handle,
            code,
            url,
            max_uses,
            uses_count,
            expires_at,
        }))
    }

    /// Unified revocation in PostgreSQL: revokes active `team_invite_links_v2`
    /// rows and removes any legacy `team_invite_link` row in one transaction.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 table"
    )]
    pub async fn revoke_all_in_tx(
        conn: &mut PgConnection,
        team_id: Uuid,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            UPDATE team_invite_links_v2
            SET revoked_at = NOW()
            WHERE team_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        sqlx::query("DELETE FROM team_invite_link WHERE team_id = $1")
            .bind(team_id)
            .execute(&mut *conn)
            .await?;

        sqlx::query(
            r#"
            UPDATE team_invite_intents
            SET status = 'revoked'
            WHERE team_id = $1 AND status = 'pending'
            "#,
        )
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        Ok(())
    }

    /// Atomically locks a v2 invite row (`FOR UPDATE`), verifies active handle,
    /// non-revoked, non-expired, and `uses_count < max_uses`, then increments
    /// `uses_count` by 1.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 and handles tables"
    )]
    pub async fn consume_v2_use_in_tx(
        conn: &mut PgConnection,
        keyring: &InviteLinkV2Keyring,
        code: &str,
        expected_handle: &str,
    ) -> Result<(Uuid, i32), InviteRedeemError> {
        let normalized_handle = MailboxHandle::parse_normalized(expected_handle)
            .map_err(|_| InviteRedeemError::HandleMismatch)?;
        let token_hmac = keyring.compute_hmac(code).to_vec();

        let row = sqlx::query(
            r#"
            SELECT id, team_id, max_uses, uses_count, expires_at, revoked_at
            FROM team_invite_links_v2
            WHERE token_hmac = $1
            FOR UPDATE
            "#,
        )
        .bind(&token_hmac)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::LinkRevoked)?;

        let link_id: Uuid = row
            .try_get("id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let team_id: Uuid = row
            .try_get("team_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let max_uses: Option<i32> = row
            .try_get("max_uses")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let uses_count: i32 = row
            .try_get("uses_count")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let expires_at: Option<DateTime<Utc>> = row
            .try_get("expires_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let revoked_at: Option<DateTime<Utc>> = row
            .try_get("revoked_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        let active_handle: Option<String> = sqlx::query_scalar(
            r#"
            SELECT normalized
            FROM handles
            WHERE owner_kind = 'team' AND team_id = $1 AND state = 'active'
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        if active_handle.as_deref() != Some(normalized_handle.as_str()) {
            return Err(InviteRedeemError::HandleMismatch);
        }
        if revoked_at.is_some() {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if expires_at.is_some_and(|exp| exp <= Utc::now()) {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }
        if max_uses.is_some_and(|max| uses_count >= max) {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }

        let updated_uses: i32 = sqlx::query_scalar(
            r#"
            UPDATE team_invite_links_v2
            SET uses_count = uses_count + 1
            WHERE id = $1
              AND revoked_at IS NULL
              AND (max_uses IS NULL OR uses_count < max_uses)
            RETURNING uses_count
            "#,
        )
        .bind(link_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::LinkExpiredOrExhausted)?;

        Ok((team_id, updated_uses))
    }

    /// Consumes a previously minted single-use intent token in PostgreSQL across replicas.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_intents and team_invite_links_v2 tables"
    )]
    pub async fn redeem_intent_in_tx(
        &self,
        conn: &mut PgConnection,
        intent_token: &str,
    ) -> Result<Uuid, InviteRedeemError> {
        self.redeem_intent_for_account_in_tx(conn, intent_token, None)
            .await
    }

    /// Atomically consumes a previously minted single-use intent token in PostgreSQL
    /// (`team_invite_intents`) recording `consumed_by_account_id` and incrementing
    /// `team_invite_links_v2.uses_count` inside the caller's transaction.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_intents and team_invite_links_v2 tables"
    )]
    pub async fn redeem_intent_for_account_in_tx(
        &self,
        conn: &mut PgConnection,
        intent_token: &str,
        consumed_by_account_id: Option<Uuid>,
    ) -> Result<Uuid, InviteRedeemError> {
        let token_hash = self.keyring.compute_intent_hmac(intent_token).to_vec();
        let now = Utc::now();

        let intent_row = sqlx::query(
            r#"
            SELECT intent_id, invite_id, team_id, status, expires_at
            FROM team_invite_intents
            WHERE token_hash = $1
            LIMIT 1
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::IntentNotFound)?;

        let intent_id: Uuid = intent_row
            .try_get("intent_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let invite_id: Uuid = intent_row
            .try_get("invite_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let team_id: Uuid = intent_row
            .try_get("team_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let status: String = intent_row
            .try_get("status")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let intent_expires_at: DateTime<Utc> = intent_row
            .try_get("expires_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        match status.as_str() {
            "consumed" => return Err(InviteRedeemError::IntentAlreadyConsumed),
            "revoked" => return Err(InviteRedeemError::LinkRevoked),
            "expired" => return Err(InviteRedeemError::IntentExpired),
            "pending" => {}
            _ => {
                return Err(InviteRedeemError::Internal(format!(
                    "unexpected intent status: {status}"
                )));
            }
        }
        if intent_expires_at <= now {
            return Err(InviteRedeemError::IntentExpired);
        }

        // Atomic single-use transition guarded by status='pending' AND expires_at > NOW().
        let consume_result = sqlx::query(
            r#"
            UPDATE team_invite_intents
            SET status = 'consumed',
                consumed_by_account_id = $2,
                consumed_at = NOW()
            WHERE intent_id = $1
              AND status = 'pending'
              AND expires_at > NOW()
            "#,
        )
        .bind(intent_id)
        .bind(consumed_by_account_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        if consume_result.rows_affected() != 1 {
            if intent_expires_at <= Utc::now() {
                return Err(InviteRedeemError::IntentExpired);
            }
            return Err(InviteRedeemError::IntentAlreadyConsumed);
        }

        let row = sqlx::query(
            r#"
            SELECT team_id, max_uses, uses_count, expires_at, revoked_at
            FROM team_invite_links_v2
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(invite_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::LinkRevoked)?;

        let link_team_id: Uuid = row
            .try_get("team_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let max_uses: Option<i32> = row
            .try_get("max_uses")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let uses_count: i32 = row
            .try_get("uses_count")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let expires_at: Option<DateTime<Utc>> = row
            .try_get("expires_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let revoked_at: Option<DateTime<Utc>> = row
            .try_get("revoked_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        if link_team_id != team_id {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if revoked_at.is_some() {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if expires_at.is_some_and(|exp| exp <= now)
            || max_uses.is_some_and(|max| uses_count >= max)
        {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }

        let update_result = sqlx::query(
            r#"
            UPDATE team_invite_links_v2
            SET uses_count = uses_count + 1
            WHERE id = $1
              AND revoked_at IS NULL
              AND (expires_at IS NULL OR expires_at > NOW())
              AND (max_uses IS NULL OR uses_count < max_uses)
            "#,
        )
        .bind(invite_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        if update_result.rows_affected() != 1 {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }

        Ok(team_id)
    }
}

#[cfg(feature = "outbound")]
impl InviteExchangeService for PgInviteLinkV2Store {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2, team_invite_intents, and handles tables"
    )]
    async fn exchange_invite_to_intent(
        &self,
        req: ExchangeInviteRequest,
    ) -> Result<ExchangeInviteResponse, InviteExchangeError> {
        let parsed_format = InviteFormat::parse(&req.format)?;
        validate_raw_code(&req.code)?;
        let now = Utc::now();

        let (invite_id, team_id) = match parsed_format {
            InviteFormat::V2 => {
                let raw_handle = req.handle.as_deref().ok_or_else(|| {
                    InviteExchangeError::Invalid("handle is required for v2 invites".to_owned())
                })?;
                let parsed_handle = MailboxHandle::parse_normalized(raw_handle)
                    .map_err(|_| InviteExchangeError::Invalid("invalid handle".to_owned()))?;
                let token_hmac = self.keyring.compute_hmac(&req.code).to_vec();

                let row = sqlx::query(
                    r#"
                    SELECT l.id, l.team_id, l.max_uses, l.uses_count, l.expires_at, l.revoked_at,
                           h.normalized AS active_handle
                    FROM team_invite_links_v2 l
                    LEFT JOIN handles h
                      ON h.owner_kind = 'team' AND h.team_id = l.team_id AND h.state = 'active'
                    WHERE l.token_hmac = $1
                    LIMIT 1
                    "#,
                )
                .bind(&token_hmac)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| InviteExchangeError::Internal(e.to_string()))?
                .ok_or(InviteExchangeError::NotFound)?;

                let link_id: Uuid = row
                    .try_get("id")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let team_id: Uuid = row
                    .try_get("team_id")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let max_uses: Option<i32> = row
                    .try_get("max_uses")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let uses_count: i32 = row
                    .try_get("uses_count")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let expires_at: Option<DateTime<Utc>> = row
                    .try_get("expires_at")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let revoked_at: Option<DateTime<Utc>> = row
                    .try_get("revoked_at")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let active_handle: Option<String> = row
                    .try_get("active_handle")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

                if active_handle.as_deref() != Some(parsed_handle.as_str()) {
                    return Err(InviteExchangeError::HandleMismatch);
                }
                if revoked_at.is_some() {
                    return Err(InviteExchangeError::Revoked);
                }
                if expires_at.is_some_and(|exp| exp <= now)
                    || max_uses.is_some_and(|max| uses_count >= max)
                {
                    return Err(InviteExchangeError::Expired);
                }

                (link_id, team_id)
            }
            InviteFormat::Legacy => {
                let legacy_uuid = Uuid::parse_str(req.code.trim())
                    .map_err(|_| InviteExchangeError::NotFound)?;
                let row = sqlx::query(
                    r#"
                    SELECT l.team_id, h.normalized AS active_handle
                    FROM team_invite_link l
                    LEFT JOIN handles h
                      ON h.owner_kind = 'team' AND h.team_id = l.team_id AND h.state = 'active'
                    WHERE l.token = $1
                    LIMIT 1
                    "#,
                )
                .bind(legacy_uuid)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| InviteExchangeError::Internal(e.to_string()))?
                .ok_or(InviteExchangeError::NotFound)?;

                let team_id: Uuid = row
                    .try_get("team_id")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let active_handle: Option<String> = row
                    .try_get("active_handle")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

                if let Some(raw_handle) = req.handle.as_deref() {
                    let parsed_handle = MailboxHandle::parse_normalized(raw_handle)
                        .map_err(|_| InviteExchangeError::Invalid("invalid handle".to_owned()))?;
                    if active_handle.as_deref() != Some(parsed_handle.as_str()) {
                        return Err(InviteExchangeError::HandleMismatch);
                    }
                }

                let backing_link_id: Uuid = sqlx::query_scalar(
                    r#"
                    SELECT id
                    FROM team_invite_links_v2
                    WHERE team_id = $1 AND revoked_at IS NULL
                    ORDER BY generation DESC
                    LIMIT 1
                    "#,
                )
                .bind(team_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| InviteExchangeError::Internal(e.to_string()))?
                .ok_or(InviteExchangeError::Revoked)?;

                (backing_link_id, team_id)
            }
        };

        let intent_id = Uuid::now_v7();
        let intent_token = InviteLinkV2Keyring::generate_intent_token();
        let token_hash = self.keyring.compute_intent_hmac(&intent_token).to_vec();
        let expires_at = now + Duration::seconds(INVITE_INTENT_TTL_SECS);

        sqlx::query(
            r#"
            INSERT INTO team_invite_intents (
                intent_id, invite_id, team_id, token_hash, status, expires_at
            )
            VALUES ($1, $2, $3, $4, 'pending', $5)
            "#,
        )
        .bind(intent_id)
        .bind(invite_id)
        .bind(team_id)
        .bind(&token_hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

        Ok(ExchangeInviteResponse {
            intent_token,
            expires_at,
        })
    }
}
