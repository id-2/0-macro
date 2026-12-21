//! Server-side OmniRoute Core API client and personal inference key service (RX-11).
//!
//! Enforces:
//! - Only server-verified `account_id` is ever sent to OmniRoute Core (never browser-supplied IDs).
//! - Strict personal ownership: Team owners, Team admins, and service agents are refused
//!   (`InferenceKeyError::DelegatedManagementForbidden`).
//! - Idempotent default key issuance (`operation_id`) without creating orphan keys on timeout retries.
//! - One-time secret reveal (`claim_key_once`) requiring fresh user verification (`reauth_verified`),
//!   with `Zeroizing<String>` storage and redacted `Debug` formatting.
//! - Revoked default keys remain revoked across re-login and replayed activation events.
//! - Strict domain separation between Rox application API keys (`x-macro-user-api-key`) and
//!   OmniRoute inference Bearer keys (`https://api.rox.one/v1`).

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use zeroize::Zeroizing;

/// Default issuer sent to OmniRoute Core for Rox accounts.
pub const ROX_DEFAULT_ISSUER: &str = "rox";

/// Public inference gateway base URL shown to Rox clients.
pub const ROX_INFERENCE_API_BASE_URL: &str = "https://api.rox.one/v1";

/// Exact status message returned when an inference key exists but paid access is not enabled.
pub const ROX_PAID_NOT_CONFIGURED_MESSAGE: &str = "Ключ создан, платный доступ не настроен";

/// Exact status message returned when paid access is enabled on the account policy.
pub const ROX_PAID_ACTIVE_MESSAGE: &str = "Платный доступ активен";

/// Environment variable configuring the OmniRoute Core base URL (disabled when unset).
pub const ENV_OMNIROUTE_CORE_URL: &str = "ROX_OMNIROUTE_CORE_URL";

/// Environment variable configuring the OmniRoute Core management Bearer token.
pub const ENV_OMNIROUTE_CORE_TOKEN: &str = "ROX_OMNIROUTE_CORE_TOKEN";

/// Default HTTP request timeout for OmniRoute Core calls.
const DEFAULT_CORE_TIMEOUT: Duration = Duration::from_secs(10);

/// Maximum allowed length of a key name (mirrors OmniRoute Core).
pub const MAX_INFERENCE_KEY_NAME_LEN: usize = 64;

/// Conservative fallback estimate (micro-USD per 1M tokens) when estimating a connection test preview.
const PREVIEW_ESTIMATE_MICRO_USD_PER_MTOK: u64 = 5_000_000;

/// Configuration for [`OmniRouteCoreClient`].
#[derive(Clone)]
pub struct OmniRouteCoreConfig {
    /// Base URL of the OmniRoute Core management API (no trailing slash required).
    pub base_url: String,
    token: Zeroizing<String>,
    /// Issuer identifier forwarded to Core (defaults to `"rox"`).
    pub issuer: String,
    /// Per-request HTTP timeout.
    pub timeout: Duration,
}

impl fmt::Debug for OmniRouteCoreConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OmniRouteCoreConfig")
            .field("base_url", &self.base_url)
            .field("token", &"[REDACTED]")
            .field("issuer", &self.issuer)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl OmniRouteCoreConfig {
    /// Build a client configuration with explicit base URL and Bearer token.
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            token: Zeroizing::new(token.into()),
            issuer: ROX_DEFAULT_ISSUER.to_owned(),
            timeout: DEFAULT_CORE_TIMEOUT,
        }
    }

    /// Override the HTTP request timeout.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Load configuration from `ROX_OMNIROUTE_CORE_URL` and `ROX_OMNIROUTE_CORE_TOKEN`.
    ///
    /// Returns `None` when `ROX_OMNIROUTE_CORE_URL` is unset or blank (offline/disabled by default).
    /// Read through the shared `rox_env_var` wrapper (Doppler `APP_SECRETS_JSON`, then the
    /// process environment) per CS-14; an unreadable value counts as unset.
    pub fn from_env() -> Option<Self> {
        let setting = |key| rox_env_var::optional_read_env_var(key).ok().flatten();
        let base_url = setting(ENV_OMNIROUTE_CORE_URL)?;
        let base_url = base_url.trim().trim_end_matches('/').to_owned();
        if base_url.is_empty() {
            return None;
        }
        let token = setting(ENV_OMNIROUTE_CORE_TOKEN)
            .unwrap_or_default()
            .trim()
            .to_owned();
        Some(Self::new(base_url, token))
    }

    fn bearer_token(&self) -> &str {
        self.token.as_str()
    }

    /// Whether a non-blank management Bearer token is configured.
    pub(crate) fn has_management_token(&self) -> bool {
        !self.bearer_token().trim().is_empty()
    }
}

/// Optional per-key rate, concurrency, budget, model, and route caps (must stay within account policy).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoxKeyLimits {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rpm: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpm: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_concurrency: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_micro_usd: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_models: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_routes: Option<Vec<String>>,
}

/// Core managed user record returned by `/rox/accounts/*`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreManagedUser {
    pub id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub policy: String,
    #[serde(default)]
    pub external_issuer: Option<String>,
    #[serde(default)]
    pub external_account_id: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

/// Account-level inference policy maintained by OmniRoute Core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RoxAccountPolicy {
    pub user_id: String,
    pub policy_version: String,
    pub paid_enabled: bool,
    pub budget_micro_usd: u64,
    pub spent_micro_usd: u64,
    pub reserved_micro_usd: u64,
    pub remaining_micro_usd: u64,
    pub max_rpm: u64,
    pub max_tpm: u64,
    pub max_concurrency: u64,
    #[serde(default)]
    pub allowed_models: Vec<String>,
    #[serde(default)]
    pub allowed_routes: Vec<String>,
    #[serde(default)]
    pub reconciliation_hold_micro_usd: u64,
    #[serde(default)]
    pub period_start: Option<String>,
    #[serde(default)]
    pub period_end: Option<String>,
    #[serde(default)]
    pub issuance_paused: bool,
    #[serde(default)]
    pub spend_paused: bool,
    #[serde(default)]
    pub updated_at: Option<String>,
}

/// Response from `POST /rox/accounts/ensure` and `GET /rox/accounts/:accountId`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreAccountResponse {
    pub user: CoreManagedUser,
    pub policy: RoxAccountPolicy,
    pub status_label: String,
}

/// Lifecycle state of an idempotent Rox key issuance/rotation operation in OmniRoute Core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoxKeyOperationState {
    Prepared,
    Provisioning,
    OutcomeUnknown,
    Ready,
    Revoking,
    Revoked,
}

/// One-time reveal envelope state for a Rox inference key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoxKeyClaimState {
    Unclaimed,
    Claimed,
    Expired,
    Revoked,
}

/// Effective lifecycle status of a Rox inference key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoxKeyStatus {
    Active,
    Expired,
    Revoked,
}

/// Status returned by `POST /keys/default`, `POST /keys`, and `POST /keys/:keyId/rotate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RoxKeyOperationStatus {
    pub operation_id: String,
    pub user_id: String,
    pub slot: String,
    pub state: RoxKeyOperationState,
    pub key_id: Option<String>,
    pub key_prefix: String,
    pub key_last4: String,
    pub envelope_expires_at: String,
    pub claimed_at: Option<String>,
}

/// Raw key view returned by OmniRoute Core endpoints.
///
/// Optional fields use `#[serde(default)]` because `DELETE /rox/accounts/:accountId/keys/:keyId`
/// returns Core's `ManagedKey` shape, whereas `GET`/`PATCH`/`claim` return `RoxKeyView`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreKeyView {
    pub id: String,
    pub user_id: String,
    pub name: String,
    #[serde(default)]
    pub slot: Option<String>,
    pub key_prefix: String,
    #[serde(default)]
    pub key_last4: String,
    pub issued_at: String,
    #[serde(default)]
    pub last_used_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub revoked_at: Option<String>,
    #[serde(default)]
    pub status: Option<RoxKeyStatus>,
    #[serde(default)]
    pub claim_state: Option<RoxKeyClaimState>,
    #[serde(default)]
    pub limits: Option<RoxKeyLimits>,
}

impl CoreKeyView {
    /// True when Core already reports the key as revoked, by status or timestamp.
    ///
    /// Revocation is irreversible, so bulk revocation skips revoked keys instead
    /// of re-revoking them.
    pub fn is_revoked(&self) -> bool {
        self.status == Some(RoxKeyStatus::Revoked) || self.revoked_at.is_some()
    }
}

/// Safe public metadata for a Rox inference key. Never contains the secret or hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceKeyMetadata {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    pub key_prefix: String,
    pub key_last4: String,
    pub status: RoxKeyStatus,
    pub claimable: bool,
    pub expires_at: Option<String>,
    pub limits: Option<RoxKeyLimits>,
    pub last_used_at: Option<String>,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<String>,
    pub api_base_url: String,
}

impl From<CoreKeyView> for InferenceKeyMetadata {
    fn from(core: CoreKeyView) -> Self {
        let status = core.status.unwrap_or_else(|| {
            if core.revoked_at.is_some() {
                RoxKeyStatus::Revoked
            } else {
                RoxKeyStatus::Active
            }
        });
        let claimable =
            status == RoxKeyStatus::Active && core.claim_state == Some(RoxKeyClaimState::Unclaimed);

        Self {
            id: core.id,
            name: core.name,
            slot: core.slot,
            key_prefix: core.key_prefix,
            key_last4: core.key_last4,
            status,
            claimable,
            expires_at: core.expires_at,
            limits: core.limits,
            last_used_at: core.last_used_at,
            created_at: core.issued_at,
            revoked_at: core.revoked_at,
            api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
        }
    }
}

/// One-time revealed inference key secret.
///
/// The plaintext secret is held inside [`Zeroizing<String>`] so memory is scrubbed on drop,
/// and [`fmt::Debug`] always renders `"[REDACTED]"` so tracing/logs can never capture the key.
#[derive(Clone)]
pub struct ClaimedKeySecret {
    pub key: InferenceKeyMetadata,
    plaintext_key_once: Zeroizing<String>,
}

impl ClaimedKeySecret {
    /// Construct a claimed key secret wrapper around one-time plaintext material.
    pub fn new(key: InferenceKeyMetadata, plaintext_key_once: String) -> Self {
        Self {
            key,
            plaintext_key_once: Zeroizing::new(plaintext_key_once),
        }
    }

    /// Expose the one-time plaintext key solely for serializing the `Cache-Control: no-store` response.
    pub fn expose_plaintext_once(&self) -> &str {
        self.plaintext_key_once.as_str()
    }
}

impl fmt::Debug for ClaimedKeySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClaimedKeySecret")
            .field("key", &self.key)
            .field("plaintext_key_once", &"[REDACTED]")
            .finish()
    }
}

/// Raw claim response decoded from `POST /rox/accounts/:accountId/keys/:keyId/claim`.
#[derive(Clone)]
pub struct CoreClaimResponse {
    pub key: CoreKeyView,
    plaintext_key_once: Zeroizing<String>,
}

impl CoreClaimResponse {
    pub fn new(key: CoreKeyView, plaintext_key_once: String) -> Self {
        Self {
            key,
            plaintext_key_once: Zeroizing::new(plaintext_key_once),
        }
    }

    pub fn expose_plaintext_once(&self) -> &str {
        self.plaintext_key_once.as_str()
    }
}

impl fmt::Debug for CoreClaimResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoreClaimResponse")
            .field("key", &self.key)
            .field("plaintext_key_once", &"[REDACTED]")
            .finish()
    }
}

/// Parameters for idempotent issuance of an account's starter `"default"` key.
#[derive(Debug, Clone, Default)]
pub struct EnsureDefaultKeyRequest {
    pub operation_id: String,
    pub name: Option<String>,
    pub expires_at: Option<String>,
    pub limits: Option<RoxKeyLimits>,
}

/// Parameters for creating an additional personal inference key.
#[derive(Debug, Clone, Default)]
pub struct CreateInferenceKeyRequest {
    pub operation_id: String,
    pub slot: Option<String>,
    pub name: Option<String>,
    pub expires_at: Option<String>,
    pub limits: Option<RoxKeyLimits>,
}

/// Parameters for updating a personal inference key's name, expiry, or limits.
#[derive(Debug, Clone, Default)]
pub struct UpdateInferenceKeyRequest {
    pub name: Option<String>,
    /// `None` keeps existing expiry, `Some(None)` clears it, `Some(Some(ts))` sets it.
    pub expires_at: Option<Option<String>>,
    /// `None` keeps existing limits, `Some(None)` clears them, `Some(Some(l))` replaces them.
    pub limits: Option<Option<RoxKeyLimits>>,
}

/// Parameters for rotating an active personal inference key.
#[derive(Debug, Clone, Default)]
pub struct RotateInferenceKeyRequest {
    pub operation_id: String,
    pub name: Option<String>,
    pub expires_at: Option<Option<String>>,
    pub limits: Option<Option<RoxKeyLimits>>,
}

/// Pre-flight policy and cost preview shown before a user runs a paid connection test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestPreview {
    pub api_base_url: String,
    pub model: String,
    pub estimated_tokens: u64,
    pub paid_enabled: bool,
    pub model_allowed: bool,
    pub can_execute_paid_call: bool,
    pub estimated_cost_micro_usd: u64,
    pub remaining_budget_micro_usd: u64,
    pub status_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Actor classification derived strictly from server-side authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerActorKind {
    /// The human account holder acting on their own personal account.
    AccountHolder,
    /// A Team owner attempting delegated access to another person's personal keys.
    TeamOwner,
    /// A Team admin attempting delegated access to another person's personal keys.
    TeamAdmin,
    /// A service, bot, routine, or agent program credential.
    ServiceAgent,
}

/// Server-verified caller identity for personal inference key operations.
///
/// `account_id` must come exclusively from server-side session/credential resolution,
/// never from a browser request body, path, or query string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InferenceKeyCaller {
    pub account_id: Uuid,
    pub actor_kind: CallerActorKind,
    pub target_account_id: Option<Uuid>,
}

impl InferenceKeyCaller {
    /// Construct a verified personal account holder caller.
    pub fn account_holder(account_id: Uuid) -> Self {
        Self {
            account_id,
            actor_kind: CallerActorKind::AccountHolder,
            target_account_id: None,
        }
    }

    /// Construct a caller attempting delegated access (always rejected by policy).
    pub fn delegated(
        actor_account_id: Uuid,
        target_account_id: Uuid,
        actor_kind: CallerActorKind,
    ) -> Self {
        Self {
            account_id: actor_account_id,
            actor_kind,
            target_account_id: Some(target_account_id),
        }
    }

    /// Enforce strict personal ownership and forbid delegated management.
    pub fn authorize_self_management(&self) -> Result<Uuid, InferenceKeyError> {
        if self.actor_kind != CallerActorKind::AccountHolder {
            return Err(InferenceKeyError::DelegatedManagementForbidden);
        }
        if let Some(target) = self.target_account_id
            && target != self.account_id
        {
            return Err(InferenceKeyError::DelegatedManagementForbidden);
        }
        Ok(self.account_id)
    }
}

/// Errors returned by [`InferenceKeyService`] and [`OmniRouteCoreClient`].
#[derive(Debug, thiserror::Error)]
pub enum InferenceKeyError {
    #[error("personal inference keys cannot be viewed or managed on behalf of another person")]
    DelegatedManagementForbidden,
    #[error("fresh user verification is required before revealing a one-time inference key")]
    ReauthRequired,
    #[error("cross-domain API key usage is forbidden: {0}")]
    CrossDomainKeyRejected(#[from] user_api_key_core::KeyDomainViolation),
    #[error("invalid inference key request: {0}")]
    InvalidInput(String),
    #[error("inference key forbidden: {0}")]
    Forbidden(String),
    #[error("inference key not found: {0}")]
    NotFound(String),
    #[error("inference key conflict: {0}")]
    Conflict(String),
    #[error("one-time key handoff is gone or already claimed: {0}")]
    ClaimGone(String),
    #[error("inference key rate limit exceeded: {0}")]
    RateLimited(String),
    #[error("inference key service is not configured")]
    Unconfigured,
    #[error("upstream OmniRoute Core rejected management credentials: {0}")]
    UpstreamUnauthorized(String),
    #[error("upstream OmniRoute Core request timed out")]
    UpstreamTimeout,
    #[error("upstream OmniRoute Core unavailable: {0}")]
    UpstreamUnavailable(String),
}

impl InferenceKeyError {
    /// Stable machine-readable error code for HTTP responses.
    pub fn code(&self) -> &'static str {
        match self {
            Self::DelegatedManagementForbidden => "delegated_management_forbidden",
            Self::ReauthRequired => "reauth_required",
            Self::CrossDomainKeyRejected(_) => "cross_domain_key_rejected",
            Self::InvalidInput(_) => "invalid_input",
            Self::Forbidden(_) => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::ClaimGone(_) => "claim_gone",
            Self::RateLimited(_) => "rate_limited",
            Self::Unconfigured => "inference_keys_unconfigured",
            Self::UpstreamUnauthorized(_) | Self::UpstreamUnavailable(_) => "upstream_unavailable",
            Self::UpstreamTimeout => "upstream_timeout",
        }
    }
}

/// Validate that a Bearer credential presented to the model inference gateway is not a Rox app API key.
pub fn validate_bearer_for_inference(presented: &str) -> Result<(), InferenceKeyError> {
    user_api_key_core::validate_inference_bearer_not_app_api_key(presented)
        .map_err(InferenceKeyError::CrossDomainKeyRejected)
}

/// Validate that a credential presented in `x-macro-user-api-key` is not an OmniRoute inference key.
pub fn validate_app_header_not_inference_key(presented: &str) -> Result<(), InferenceKeyError> {
    user_api_key_core::validate_app_api_key_not_inference_key(presented)
        .map_err(InferenceKeyError::CrossDomainKeyRejected)
}

/// Pure pre-flight preview evaluator from an account's [`RoxAccountPolicy`].
pub fn evaluate_connection_test_preview(
    policy: &RoxAccountPolicy,
    model: &str,
    estimated_tokens: u64,
) -> ConnectionTestPreview {
    let trimmed_model = model.trim();
    let model_allowed = !trimmed_model.is_empty()
        && policy
            .allowed_models
            .iter()
            .any(|allowed| allowed == trimmed_model);

    let estimated_cost_micro_usd = if estimated_tokens == 0 {
        0
    } else {
        let product =
            u128::from(estimated_tokens) * u128::from(PREVIEW_ESTIMATE_MICRO_USD_PER_MTOK);
        let rounded_up = product.div_ceil(1_000_000);
        u64::try_from(rounded_up).unwrap_or(u64::MAX)
    };

    if !policy.paid_enabled {
        return ConnectionTestPreview {
            api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
            model: trimmed_model.to_owned(),
            estimated_tokens,
            paid_enabled: false,
            model_allowed,
            can_execute_paid_call: false,
            estimated_cost_micro_usd,
            remaining_budget_micro_usd: policy.remaining_micro_usd,
            status_label: ROX_PAID_NOT_CONFIGURED_MESSAGE.to_owned(),
            reason: Some("paid_access_not_configured".to_owned()),
        };
    }

    if policy.spend_paused {
        return ConnectionTestPreview {
            api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
            model: trimmed_model.to_owned(),
            estimated_tokens,
            paid_enabled: true,
            model_allowed,
            can_execute_paid_call: false,
            estimated_cost_micro_usd,
            remaining_budget_micro_usd: policy.remaining_micro_usd,
            status_label: ROX_PAID_ACTIVE_MESSAGE.to_owned(),
            reason: Some("spend_paused".to_owned()),
        };
    }

    if !model_allowed {
        return ConnectionTestPreview {
            api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
            model: trimmed_model.to_owned(),
            estimated_tokens,
            paid_enabled: true,
            model_allowed: false,
            can_execute_paid_call: false,
            estimated_cost_micro_usd,
            remaining_budget_micro_usd: policy.remaining_micro_usd,
            status_label: ROX_PAID_ACTIVE_MESSAGE.to_owned(),
            reason: Some("model_forbidden".to_owned()),
        };
    }

    if policy.remaining_micro_usd < estimated_cost_micro_usd {
        return ConnectionTestPreview {
            api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
            model: trimmed_model.to_owned(),
            estimated_tokens,
            paid_enabled: true,
            model_allowed: true,
            can_execute_paid_call: false,
            estimated_cost_micro_usd,
            remaining_budget_micro_usd: policy.remaining_micro_usd,
            status_label: ROX_PAID_ACTIVE_MESSAGE.to_owned(),
            reason: Some("budget_exhausted".to_owned()),
        };
    }

    ConnectionTestPreview {
        api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
        model: trimmed_model.to_owned(),
        estimated_tokens,
        paid_enabled: true,
        model_allowed: true,
        can_execute_paid_call: true,
        estimated_cost_micro_usd,
        remaining_budget_micro_usd: policy.remaining_micro_usd,
        status_label: ROX_PAID_ACTIVE_MESSAGE.to_owned(),
        reason: None,
    }
}

/// Outbound port for talking to OmniRoute Core's `/rox/*` management API.
#[async_trait]
pub trait InferenceKeyBackend: Send + Sync {
    async fn ensure_account(
        &self,
        account_id: Uuid,
    ) -> Result<CoreAccountResponse, InferenceKeyError>;

    async fn get_account(&self, account_id: Uuid)
    -> Result<CoreAccountResponse, InferenceKeyError>;

    async fn ensure_default_key(
        &self,
        account_id: Uuid,
        req: &EnsureDefaultKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError>;

    async fn create_key(
        &self,
        account_id: Uuid,
        req: &CreateInferenceKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError>;

    async fn list_keys(&self, account_id: Uuid) -> Result<Vec<CoreKeyView>, InferenceKeyError>;

    async fn claim_key(
        &self,
        account_id: Uuid,
        key_id: &str,
    ) -> Result<CoreClaimResponse, InferenceKeyError>;

    async fn update_key(
        &self,
        account_id: Uuid,
        key_id: &str,
        req: &UpdateInferenceKeyRequest,
    ) -> Result<CoreKeyView, InferenceKeyError>;

    async fn rotate_key(
        &self,
        account_id: Uuid,
        key_id: &str,
        req: &RotateInferenceKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError>;

    async fn revoke_key(
        &self,
        account_id: Uuid,
        key_id: &str,
    ) -> Result<CoreKeyView, InferenceKeyError>;

    /// List every key for the account and revoke each non-revoked one.
    ///
    /// Core's per-key response is the confirmation; revocation is irreversible.
    /// Already-revoked keys are skipped. Fails fast on the first error so a
    /// partial revocation stays visible to the caller instead of being hidden.
    async fn revoke_all_for_account(
        &self,
        account_id: Uuid,
    ) -> Result<Vec<CoreKeyView>, InferenceKeyError> {
        let mut revoked = Vec::new();
        for key in self.list_keys(account_id).await? {
            if key.is_revoked() {
                continue;
            }
            revoked.push(self.revoke_key(account_id, &key.id).await?);
        }
        Ok(revoked)
    }
}

/// HTTP client implementing [`InferenceKeyBackend`] against OmniRoute Core (`rox-api.ts`).
#[derive(Clone)]
pub struct OmniRouteCoreClient {
    config: OmniRouteCoreConfig,
    http: reqwest::Client,
}

impl fmt::Debug for OmniRouteCoreClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OmniRouteCoreClient")
            .field("config", &self.config)
            .finish()
    }
}

impl OmniRouteCoreClient {
    /// Construct a bounded HTTP client with redirects disabled.
    pub fn new(config: OmniRouteCoreConfig) -> Result<Self, InferenceKeyError> {
        let http = reqwest::Client::builder()
            .timeout(config.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|err| InferenceKeyError::UpstreamUnavailable(err.to_string()))?;

        Ok(Self { config, http })
    }

    /// Build a client from `ROX_OMNIROUTE_CORE_URL` and `ROX_OMNIROUTE_CORE_TOKEN`, if configured.
    pub fn from_env() -> Result<Option<Self>, InferenceKeyError> {
        match OmniRouteCoreConfig::from_env() {
            Some(cfg) => Ok(Some(Self::new(cfg)?)),
            None => Ok(None),
        }
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.config.base_url, path)
    }

    /// Whether Core management calls can authenticate (non-blank Bearer token).
    pub(crate) fn has_management_token(&self) -> bool {
        self.config.has_management_token()
    }

    /// Build a server-authenticated request to an absolute path on the configured Core.
    pub(crate) fn authenticated_request(
        &self,
        method: reqwest::Method,
        path: &str,
    ) -> Option<reqwest::RequestBuilder> {
        assert!(path.starts_with('/'), "Core API paths must begin with /");
        let token = self.config.bearer_token();
        if token.trim().is_empty() {
            return None;
        }
        Some(
            self.http
                .request(method, self.endpoint(path))
                .bearer_auth(token),
        )
    }

    /// Read the public quota view for an account UUID resolved by the cabinet's authorization.
    pub(crate) async fn read_account_quotas(
        &self,
        account_id: Uuid,
    ) -> Result<AccountQuotasSnapshot, AccountQuotasReadError> {
        let response = self
            .authenticated_request(
                reqwest::Method::GET,
                &format!("/rox/accounts/{account_id}/quotas"),
            )
            .ok_or(AccountQuotasReadError::NotConfigured)?
            .header(reqwest::header::CACHE_CONTROL, "no-cache, no-store")
            .send()
            .await
            .map_err(|_| AccountQuotasReadError::Unavailable)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(AccountQuotasReadError::Unavailable);
        }

        response
            .json()
            .await
            .map_err(|_| AccountQuotasReadError::Unavailable)
    }

    fn with_auth(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let token = self.config.bearer_token();
        if token.is_empty() {
            builder
        } else {
            builder.bearer_auth(token)
        }
    }

    async fn send_json<T: serde::de::DeserializeOwned>(
        &self,
        builder: reqwest::RequestBuilder,
    ) -> Result<T, InferenceKeyError> {
        let response = self.with_auth(builder).send().await.map_err(|err| {
            if err.is_timeout() {
                InferenceKeyError::UpstreamTimeout
            } else {
                InferenceKeyError::UpstreamUnavailable(err.to_string())
            }
        })?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| InferenceKeyError::UpstreamUnavailable(err.to_string()))?;

        if status.is_success() {
            return serde_json::from_str::<T>(&body).map_err(|err| {
                InferenceKeyError::UpstreamUnavailable(format!(
                    "malformed OmniRoute Core JSON response: {err}"
                ))
            });
        }

        let message = serde_json::from_str::<CoreErrorEnvelope>(&body)
            .map(|envelope| envelope.error)
            .unwrap_or_else(|_| format!("HTTP {}", status.as_u16()));

        Err(map_core_http_error(status, message))
    }
}

/// Public cabinet projection; deliberately ignores all upstream-only fields.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountQuotasSnapshot {
    ai_paused: bool,
    free_fallback_enabled: bool,
    // Keep the cabinet's existing shape without exposing internal fallback model IDs.
    #[serde(skip_deserializing)]
    free_fallback_models: [String; 0],
    any_fallback_active: bool,
    pools: Vec<PublicAccountPoolQuota>,
}

#[derive(Deserialize, Serialize)]
#[serde(try_from = "AccountPoolQuota<serde_json::Number>")]
struct PublicAccountPoolQuota(AccountPoolQuota<f64>);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountPoolQuota<Amount> {
    family_label: QuotaFamily,
    unit: QuotaUnit,
    window_kind: QuotaWindow,
    limit_amount: Amount,
    used_amount: Amount,
    remaining_amount: Amount,
    reset_at: Option<DateTime<Utc>>,
    fallback_active: bool,
}

impl TryFrom<AccountPoolQuota<serde_json::Number>> for PublicAccountPoolQuota {
    type Error = &'static str;

    fn try_from(core: AccountPoolQuota<serde_json::Number>) -> Result<Self, Self::Error> {
        const MAX_SAFE_MICRO_USD: u64 = (1 << 53) - 1;
        let is_usd = matches!(core.unit, QuotaUnit::Usd);
        let public_amount = |amount: serde_json::Number| {
            if is_usd {
                // Core accounts in integer micros; validate before any float conversion can round.
                amount
                    .as_u64()
                    .filter(|&micros| micros <= MAX_SAFE_MICRO_USD)
                    .map(|micros| micros as f64 / 1_000_000.0)
                    .ok_or("invalid Core microUSD quota amount")
            } else {
                amount.as_f64().ok_or("invalid Core quota amount")
            }
        };

        Ok(Self(AccountPoolQuota {
            family_label: core.family_label,
            unit: core.unit,
            window_kind: core.window_kind,
            limit_amount: public_amount(core.limit_amount)?,
            used_amount: public_amount(core.used_amount)?,
            remaining_amount: public_amount(core.remaining_amount)?,
            reset_at: core.reset_at,
            fallback_active: core.fallback_active,
        }))
    }
}

#[derive(Deserialize, Serialize)]
enum QuotaFamily {
    #[serde(rename = "Семейство Claude")]
    Claude,
    #[serde(rename = "Семейство ChatGPT / Reasoning")]
    ChatGpt,
    #[serde(rename = "Семейство Gemini")]
    Gemini,
    #[serde(rename = "Модели для кода")]
    Coding,
    #[serde(rename = "Расширенный API-баланс")]
    PaidApi,
    #[serde(rename = "Модели ИИ", other)]
    Other,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum QuotaUnit {
    Ru,
    Usd,
    Rpm,
}

#[derive(Deserialize, Serialize)]
enum QuotaWindow {
    #[serde(rename = "5h")]
    FiveHours,
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    #[serde(rename = "unlimited")]
    Unlimited,
}

#[derive(Clone, Copy)]
pub(crate) enum AccountQuotasReadError {
    NotConfigured,
    Unavailable,
}

#[derive(Deserialize)]
struct CoreErrorEnvelope {
    error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreEnsureAccountBody<'a> {
    issuer: &'a str,
    account_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreDefaultKeyBody<'a> {
    issuer: &'a str,
    operation_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<&'a RoxKeyLimits>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreCreateKeyBody<'a> {
    issuer: &'a str,
    operation_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    slot: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<&'a RoxKeyLimits>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreIssuerOnlyBody<'a> {
    issuer: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreUpdateKeyBody<'a> {
    issuer: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<Option<&'a RoxKeyLimits>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreRotateKeyBody<'a> {
    issuer: &'a str,
    operation_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<Option<&'a RoxKeyLimits>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreOperationEnvelope {
    operation: RoxKeyOperationStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreKeysEnvelope {
    keys: Vec<CoreKeyView>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreKeyEnvelope {
    key: CoreKeyView,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreClaimEnvelope {
    key: CoreKeyView,
    plaintext_key_once: String,
}

fn map_core_http_error(status: reqwest::StatusCode, message: String) -> InferenceKeyError {
    match status {
        reqwest::StatusCode::BAD_REQUEST => InferenceKeyError::InvalidInput(message),
        reqwest::StatusCode::UNAUTHORIZED => InferenceKeyError::UpstreamUnauthorized(message),
        reqwest::StatusCode::FORBIDDEN => InferenceKeyError::Forbidden(message),
        reqwest::StatusCode::NOT_FOUND => InferenceKeyError::NotFound(message),
        reqwest::StatusCode::CONFLICT => InferenceKeyError::Conflict(message),
        reqwest::StatusCode::GONE => InferenceKeyError::ClaimGone(message),
        reqwest::StatusCode::TOO_MANY_REQUESTS => InferenceKeyError::RateLimited(message),
        _ => InferenceKeyError::UpstreamUnavailable(message),
    }
}

#[async_trait]
impl InferenceKeyBackend for OmniRouteCoreClient {
    async fn ensure_account(
        &self,
        account_id: Uuid,
    ) -> Result<CoreAccountResponse, InferenceKeyError> {
        let body = CoreEnsureAccountBody {
            issuer: &self.config.issuer,
            account_id: account_id.to_string(),
        };
        let req = self
            .http
            .post(self.endpoint("/rox/accounts/ensure"))
            .json(&body);
        self.send_json(req).await
    }

    async fn get_account(
        &self,
        account_id: Uuid,
    ) -> Result<CoreAccountResponse, InferenceKeyError> {
        let req = self
            .http
            .get(self.endpoint(&format!("/rox/accounts/{account_id}")))
            .query(&[("issuer", self.config.issuer.as_str())]);
        self.send_json(req).await
    }

    async fn ensure_default_key(
        &self,
        account_id: Uuid,
        req: &EnsureDefaultKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
        let body = CoreDefaultKeyBody {
            issuer: &self.config.issuer,
            operation_id: &req.operation_id,
            name: req.name.as_deref(),
            expires_at: req.expires_at.as_deref(),
            limits: req.limits.as_ref(),
        };
        let http_req = self
            .http
            .post(self.endpoint(&format!("/rox/accounts/{account_id}/keys/default")))
            .json(&body);
        let envelope: CoreOperationEnvelope = self.send_json(http_req).await?;
        Ok(envelope.operation)
    }

    async fn create_key(
        &self,
        account_id: Uuid,
        req: &CreateInferenceKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
        let body = CoreCreateKeyBody {
            issuer: &self.config.issuer,
            operation_id: &req.operation_id,
            slot: req.slot.as_deref(),
            name: req.name.as_deref(),
            expires_at: req.expires_at.as_deref(),
            limits: req.limits.as_ref(),
        };
        let http_req = self
            .http
            .post(self.endpoint(&format!("/rox/accounts/{account_id}/keys")))
            .json(&body);
        let envelope: CoreOperationEnvelope = self.send_json(http_req).await?;
        Ok(envelope.operation)
    }

    async fn list_keys(&self, account_id: Uuid) -> Result<Vec<CoreKeyView>, InferenceKeyError> {
        let req = self
            .http
            .get(self.endpoint(&format!("/rox/accounts/{account_id}/keys")))
            .query(&[("issuer", self.config.issuer.as_str())]);
        let envelope: CoreKeysEnvelope = self.send_json(req).await?;
        Ok(envelope.keys)
    }

    #[tracing::instrument(skip_all)]
    async fn claim_key(
        &self,
        account_id: Uuid,
        key_id: &str,
    ) -> Result<CoreClaimResponse, InferenceKeyError> {
        let encoded_key_id = urlencoding::encode(key_id);
        let body = CoreIssuerOnlyBody {
            issuer: &self.config.issuer,
        };
        let req = self
            .http
            .post(self.endpoint(&format!(
                "/rox/accounts/{account_id}/keys/{encoded_key_id}/claim"
            )))
            .json(&body);
        let envelope: CoreClaimEnvelope = self.send_json(req).await?;
        Ok(CoreClaimResponse::new(
            envelope.key,
            envelope.plaintext_key_once,
        ))
    }

    async fn update_key(
        &self,
        account_id: Uuid,
        key_id: &str,
        req: &UpdateInferenceKeyRequest,
    ) -> Result<CoreKeyView, InferenceKeyError> {
        let encoded_key_id = urlencoding::encode(key_id);
        let body = CoreUpdateKeyBody {
            issuer: &self.config.issuer,
            name: req.name.as_deref(),
            expires_at: req.expires_at.as_ref().map(|opt| opt.as_deref()),
            limits: req.limits.as_ref().map(|opt| opt.as_ref()),
        };
        let http_req = self
            .http
            .patch(self.endpoint(&format!("/rox/accounts/{account_id}/keys/{encoded_key_id}")))
            .json(&body);
        let envelope: CoreKeyEnvelope = self.send_json(http_req).await?;
        Ok(envelope.key)
    }

    async fn rotate_key(
        &self,
        account_id: Uuid,
        key_id: &str,
        req: &RotateInferenceKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
        let encoded_key_id = urlencoding::encode(key_id);
        let body = CoreRotateKeyBody {
            issuer: &self.config.issuer,
            operation_id: &req.operation_id,
            name: req.name.as_deref(),
            expires_at: req.expires_at.as_ref().map(|opt| opt.as_deref()),
            limits: req.limits.as_ref().map(|opt| opt.as_ref()),
        };
        let http_req = self
            .http
            .post(self.endpoint(&format!(
                "/rox/accounts/{account_id}/keys/{encoded_key_id}/rotate"
            )))
            .json(&body);
        let envelope: CoreOperationEnvelope = self.send_json(http_req).await?;
        Ok(envelope.operation)
    }

    async fn revoke_key(
        &self,
        account_id: Uuid,
        key_id: &str,
    ) -> Result<CoreKeyView, InferenceKeyError> {
        let encoded_key_id = urlencoding::encode(key_id);
        let req = self
            .http
            .delete(self.endpoint(&format!("/rox/accounts/{account_id}/keys/{encoded_key_id}")))
            .query(&[("issuer", self.config.issuer.as_str())]);
        let envelope: CoreKeyEnvelope = self.send_json(req).await?;
        Ok(envelope.key)
    }
}

fn validate_key_id(key_id: &str) -> Result<&str, InferenceKeyError> {
    let trimmed = key_id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.chars().any(char::is_control)
        || trimmed.chars().any(char::is_whitespace)
    {
        return Err(InferenceKeyError::InvalidInput("invalid key id".to_owned()));
    }
    Ok(trimmed)
}

fn validate_operation_id(operation_id: &str) -> Result<&str, InferenceKeyError> {
    let trimmed = operation_id.trim();
    if trimmed.len() < 8
        || trimmed.len() > 128
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-'))
    {
        return Err(InferenceKeyError::InvalidInput(
            "operationId must be 8..128 ASCII characters from [a-zA-Z0-9:_-]".to_owned(),
        ));
    }
    Ok(trimmed)
}

fn validate_optional_name(name: Option<&str>) -> Result<Option<String>, InferenceKeyError> {
    let Some(raw) = name else {
        return Ok(None);
    };
    if raw.chars().any(char::is_control) {
        return Err(InferenceKeyError::InvalidInput(
            "key name cannot contain control characters".to_owned(),
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_INFERENCE_KEY_NAME_LEN {
        return Err(InferenceKeyError::InvalidInput(format!(
            "key name must be 1..{MAX_INFERENCE_KEY_NAME_LEN} characters"
        )));
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_limits(limits: Option<&RoxKeyLimits>) -> Result<(), InferenceKeyError> {
    let Some(limits) = limits else {
        return Ok(());
    };
    if matches!(limits.rpm, Some(0)) {
        return Err(InferenceKeyError::InvalidInput(
            "limits.rpm must be positive".to_owned(),
        ));
    }
    if matches!(limits.tpm, Some(0)) {
        return Err(InferenceKeyError::InvalidInput(
            "limits.tpm must be positive".to_owned(),
        ));
    }
    if matches!(limits.max_concurrency, Some(0)) {
        return Err(InferenceKeyError::InvalidInput(
            "limits.maxConcurrency must be positive".to_owned(),
        ));
    }
    if let Some(models) = &limits.allowed_models
        && (models.is_empty() || models.iter().any(|m| m.trim().is_empty()))
    {
        return Err(InferenceKeyError::InvalidInput(
            "limits.allowedModels cannot be empty".to_owned(),
        ));
    }
    if let Some(routes) = &limits.allowed_routes
        && (routes.is_empty() || routes.iter().any(|r| !r.trim().starts_with("/v1/")))
    {
        return Err(InferenceKeyError::InvalidInput(
            "limits.allowedRoutes must contain valid /v1/* routes".to_owned(),
        ));
    }
    Ok(())
}

/// Domain service managing personal inference keys for a Rox account.
#[derive(Debug, Clone)]
pub struct InferenceKeyService<B> {
    backend: B,
}

impl<B> InferenceKeyService<B>
where
    B: InferenceKeyBackend,
{
    /// Create a service backed by an [`InferenceKeyBackend`] (e.g. [`OmniRouteCoreClient`]).
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    /// Ensure the personal account exists in OmniRoute Core and return its policy + status label.
    pub async fn ensure_account(
        &self,
        caller: &InferenceKeyCaller,
    ) -> Result<CoreAccountResponse, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        self.backend.ensure_account(account_id).await
    }

    /// Read the personal account's current policy + status label from OmniRoute Core.
    pub async fn get_account(
        &self,
        caller: &InferenceKeyCaller,
    ) -> Result<CoreAccountResponse, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        self.backend.get_account(account_id).await
    }

    /// Idempotently ensure the starter `"default"` inference key by `operation_id`.
    ///
    /// Retrying with the same `operation_id` after a lost provider response reconciles and returns
    /// the original key without creating an orphan. Once the `"default"` key is revoked, subsequent
    /// logins or activation replays return the revoked operation and never mint a new default key.
    pub async fn ensure_default_key(
        &self,
        caller: &InferenceKeyCaller,
        mut req: EnsureDefaultKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        let op_id = validate_operation_id(&req.operation_id)?.to_owned();
        req.operation_id = op_id;
        req.name = validate_optional_name(req.name.as_deref())?;
        validate_limits(req.limits.as_ref())?;

        self.backend.ensure_default_key(account_id, &req).await
    }

    /// List safe metadata for the caller's personal inference keys. Never includes secrets.
    pub async fn list_keys(
        &self,
        caller: &InferenceKeyCaller,
    ) -> Result<Vec<InferenceKeyMetadata>, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        let keys = self.backend.list_keys(account_id).await?;
        Ok(keys.into_iter().map(InferenceKeyMetadata::from).collect())
    }

    /// Create an additional personal inference key with optional per-key caps below account policy.
    pub async fn create_key(
        &self,
        caller: &InferenceKeyCaller,
        mut req: CreateInferenceKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        let op_id = validate_operation_id(&req.operation_id)?.to_owned();
        req.operation_id = op_id;
        req.name = validate_optional_name(req.name.as_deref())?;
        validate_limits(req.limits.as_ref())?;

        if let Some(slot) = &req.slot {
            let trimmed = slot.trim();
            if trimmed == "default" {
                return Err(InferenceKeyError::InvalidInput(
                    "slot 'default' is reserved for account activation".to_owned(),
                ));
            }
            if trimmed.is_empty()
                || trimmed.len() > 64
                || !trimmed
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-'))
            {
                return Err(InferenceKeyError::InvalidInput(
                    "invalid key slot".to_owned(),
                ));
            }
            req.slot = Some(trimmed.to_owned());
        }

        self.backend.create_key(account_id, &req).await
    }

    /// Atomically claim a key's one-time plaintext secret.
    ///
    /// Requires fresh user verification (`reauth_verified == true`). Concurrent or repeated calls
    /// on the same key receive `Conflict` (409) or `ClaimGone` (410).
    #[tracing::instrument(skip_all)]
    pub async fn claim_key_once(
        &self,
        caller: &InferenceKeyCaller,
        key_id: &str,
        reauth_verified: bool,
    ) -> Result<ClaimedKeySecret, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        if !reauth_verified {
            return Err(InferenceKeyError::ReauthRequired);
        }
        let key_id = validate_key_id(key_id)?;

        let claimed = self.backend.claim_key(account_id, key_id).await?;
        // Defense in depth: ensure Core never returned an app API key token on the inference boundary.
        validate_bearer_for_inference(claimed.expose_plaintext_once())?;

        let plaintext = claimed.expose_plaintext_once().to_owned();
        let metadata = InferenceKeyMetadata::from(claimed.key);
        Ok(ClaimedKeySecret::new(metadata, plaintext))
    }

    /// Rotate an active personal inference key idempotently by `operation_id`, revoking the old key.
    pub async fn rotate_key(
        &self,
        caller: &InferenceKeyCaller,
        key_id: &str,
        mut req: RotateInferenceKeyRequest,
    ) -> Result<RoxKeyOperationStatus, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        let key_id = validate_key_id(key_id)?;
        let op_id = validate_operation_id(&req.operation_id)?.to_owned();
        req.operation_id = op_id;
        req.name = validate_optional_name(req.name.as_deref())?;
        if let Some(Some(limits)) = &req.limits {
            validate_limits(Some(limits))?;
        }

        self.backend.rotate_key(account_id, key_id, &req).await
    }

    /// Update a personal inference key's name, expiration timestamp, or caps.
    pub async fn update_key(
        &self,
        caller: &InferenceKeyCaller,
        key_id: &str,
        mut req: UpdateInferenceKeyRequest,
    ) -> Result<InferenceKeyMetadata, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        let key_id = validate_key_id(key_id)?;
        req.name = validate_optional_name(req.name.as_deref())?;
        if let Some(Some(limits)) = &req.limits {
            validate_limits(Some(limits))?;
        }

        let updated = self.backend.update_key(account_id, key_id, &req).await?;
        Ok(InferenceKeyMetadata::from(updated))
    }

    /// Revoke a personal inference key owned by the verified `account_id`.
    ///
    /// A foreign `key_id` is rejected by Core with `403`/`404` while the foreign owner's key
    /// stays active.
    pub async fn revoke_key(
        &self,
        caller: &InferenceKeyCaller,
        key_id: &str,
    ) -> Result<InferenceKeyMetadata, InferenceKeyError> {
        let account_id = caller.authorize_self_management()?;
        let key_id = validate_key_id(key_id)?;

        let revoked = self.backend.revoke_key(account_id, key_id).await?;
        Ok(InferenceKeyMetadata::from(revoked))
    }

    /// Revoke every active personal inference key for an account during teardown.
    ///
    /// Takes the raw `account_id` instead of an [`InferenceKeyCaller`] because it
    /// runs from server-side deletion flows (self-delete, erasure) where no human
    /// session exists. Lists keys via Core and revokes each non-revoked one;
    /// Core's per-key response is the confirmation. Revocation is irreversible.
    pub async fn revoke_all_for_account(
        &self,
        account_id: Uuid,
    ) -> Result<Vec<InferenceKeyMetadata>, InferenceKeyError> {
        let revoked = self.backend.revoke_all_for_account(account_id).await?;
        Ok(revoked
            .into_iter()
            .map(InferenceKeyMetadata::from)
            .collect())
    }

    /// Compute an explicit cost & policy preview before running a paid inference connection test.
    pub async fn test_connection_preview(
        &self,
        caller: &InferenceKeyCaller,
        model: &str,
        estimated_tokens: u64,
    ) -> Result<ConnectionTestPreview, InferenceKeyError> {
        let account = self.ensure_account(caller).await?;
        Ok(evaluate_connection_test_preview(
            &account.policy,
            model,
            estimated_tokens,
        ))
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    use super::*;

    #[derive(Clone)]
    struct StoredKey {
        id: String,
        account_id: String,
        slot: String,
        name: String,
        plaintext: String,
        key_prefix: String,
        key_last4: String,
        claimed: bool,
        revoked: bool,
        expires_at: Option<String>,
        limits: Option<RoxKeyLimits>,
        operation_id: String,
    }

    #[derive(Default)]
    struct MockCoreState {
        keys_by_id: HashMap<String, StoredKey>,
        op_to_key_id: HashMap<String, String>,
        default_op_by_account: HashMap<String, String>,
        paid_enabled_by_account: HashMap<String, bool>,
        created_count: usize,
        expected_token: String,
    }

    /// Stateful OmniRoute Core HTTP responder for `wiremock` tests (T17-T19).
    #[derive(Clone)]
    pub struct MockCoreResponder {
        state: Arc<Mutex<MockCoreState>>,
        timeout_first_default_call: Arc<AtomicBool>,
        timeout_delay: Duration,
        claim_calls: Arc<AtomicUsize>,
    }

    impl MockCoreResponder {
        pub fn new(expected_token: impl Into<String>) -> Self {
            Self {
                state: Arc::new(Mutex::new(MockCoreState {
                    expected_token: expected_token.into(),
                    ..MockCoreState::default()
                })),
                timeout_first_default_call: Arc::new(AtomicBool::new(false)),
                timeout_delay: Duration::from_millis(350),
                claim_calls: Arc::new(AtomicUsize::new(0)),
            }
        }

        pub fn timeout_once_on_default_issuance(self, delay: Duration) -> Self {
            self.timeout_first_default_call
                .store(true, Ordering::SeqCst);
            Self {
                timeout_delay: delay,
                ..self
            }
        }

        pub fn set_paid_enabled(&self, account_id: Uuid, paid_enabled: bool) {
            self.state
                .lock()
                .expect("mock core lock")
                .paid_enabled_by_account
                .insert(account_id.to_string(), paid_enabled);
        }

        pub fn total_created_keys(&self) -> usize {
            self.state.lock().expect("mock core lock").created_count
        }

        pub fn claim_attempts(&self) -> usize {
            self.claim_calls.load(Ordering::SeqCst)
        }

        pub fn is_key_active(&self, key_id: &str) -> bool {
            self.state
                .lock()
                .expect("mock core lock")
                .keys_by_id
                .get(key_id)
                .is_some_and(|k| !k.revoked)
        }

        pub async fn mount_on(&self, server: &MockServer) {
            Mock::given(wiremock::matchers::any())
                .respond_with(self.clone())
                .mount(server)
                .await;
        }
    }

    fn key_view_json(key: &StoredKey) -> Value {
        let status = if key.revoked { "revoked" } else { "active" };
        let claim_state = if key.revoked {
            "revoked"
        } else if key.claimed {
            "claimed"
        } else {
            "unclaimed"
        };
        json!({
            "id": key.id,
            "userId": format!("usr_{}", key.account_id),
            "name": key.name,
            "slot": key.slot,
            "keyPrefix": key.key_prefix,
            "keyLast4": key.key_last4,
            "issuedAt": "2026-12-11T00:00:00Z",
            "lastUsedAt": null,
            "expiresAt": key.expires_at,
            "revokedAt": if key.revoked { Value::String("2026-12-11T01:00:00Z".to_owned()) } else { Value::Null },
            "status": status,
            "claimState": claim_state,
            "limits": key.limits,
        })
    }

    fn op_status_json(key: &StoredKey) -> Value {
        json!({
            "operationId": key.operation_id,
            "userId": format!("usr_{}", key.account_id),
            "slot": key.slot,
            "state": if key.revoked { "revoked" } else { "ready" },
            "keyId": key.id,
            "keyPrefix": key.key_prefix,
            "keyLast4": key.key_last4,
            "envelopeExpiresAt": "2026-12-12T00:00:00Z",
            "claimedAt": if key.claimed { Value::String("2026-12-11T00:05:00Z".to_owned()) } else { Value::Null },
        })
    }

    fn account_json(account_id: &str, paid_enabled: bool) -> Value {
        json!({
            "user": {
                "id": format!("usr_{account_id}"),
                "status": "allowed",
                "origin": "rox",
                "policy": "rox_pilot",
                "externalIssuer": "rox",
                "externalAccountId": account_id,
            },
            "policy": {
                "userId": format!("usr_{account_id}"),
                "policyVersion": "rox_pilot",
                "paidEnabled": paid_enabled,
                "budgetMicroUsd": if paid_enabled { 5_000_000 } else { 0 },
                "spentMicroUsd": 0,
                "reservedMicroUsd": 0,
                "remainingMicroUsd": if paid_enabled { 5_000_000 } else { 0 },
                "maxRpm": 60,
                "maxTpm": 120_000,
                "maxConcurrency": 4,
                "allowedModels": ["gpt-4.1-mini", "claude-sonnet-4-5"],
                "allowedRoutes": ["/v1/chat/completions", "/v1/responses"],
                "reconciliationHoldMicroUsd": 50_000,
                "issuancePaused": false,
                "spendPaused": false
            },
            "statusLabel": if paid_enabled {
                ROX_PAID_ACTIVE_MESSAGE
            } else {
                ROX_PAID_NOT_CONFIGURED_MESSAGE
            }
        })
    }

    impl Respond for MockCoreResponder {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let mut state = self.state.lock().expect("mock core lock");

            // Verify management Bearer token matches config.
            let expected_auth = format!("Bearer {}", state.expected_token);
            let actual_auth = request
                .headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default();
            if actual_auth != expected_auth {
                return ResponseTemplate::new(401)
                    .set_body_json(json!({ "error": "invalid management token" }));
            }

            let method = request.method.as_str();
            let path = request.url.path();
            let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            let body: Value = serde_json::from_slice(&request.body).unwrap_or_else(|_| json!({}));

            match (method, segments.as_slice()) {
                ("POST", ["rox", "accounts", "ensure"]) => {
                    let account_id = body
                        .get("accountId")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let paid = state
                        .paid_enabled_by_account
                        .get(account_id)
                        .copied()
                        .unwrap_or(false);
                    ResponseTemplate::new(200).set_body_json(account_json(account_id, paid))
                }
                ("GET", ["rox", "accounts", account_id]) => {
                    let paid = state
                        .paid_enabled_by_account
                        .get(*account_id)
                        .copied()
                        .unwrap_or(false);
                    ResponseTemplate::new(200).set_body_json(account_json(account_id, paid))
                }
                ("POST", ["rox", "accounts", account_id, "keys", "default"]) => {
                    let op_id = body
                        .get("operationId")
                        .and_then(Value::as_str)
                        .unwrap_or("default")
                        .to_owned();

                    // Return existing default slot operation (including revoked!) without minting a second key.
                    if let Some(existing_key_id) =
                        state.default_op_by_account.get(*account_id).cloned()
                        && let Some(existing) = state.keys_by_id.get(&existing_key_id)
                    {
                        return ResponseTemplate::new(200)
                            .set_body_json(json!({ "operation": op_status_json(existing) }));
                    }

                    state.created_count += 1;
                    let key_num = state.created_count;
                    let key_id = format!("key_default_{key_num}");
                    let plaintext = format!("ROX_secret_default_{key_num}_abcdef123456");
                    let key_prefix = format!("ROX_def{key_num:04}");
                    let key_last4 = plaintext[plaintext.len() - 4..].to_owned();
                    let stored = StoredKey {
                        id: key_id.clone(),
                        account_id: (*account_id).to_owned(),
                        slot: "default".to_owned(),
                        name: body
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("default")
                            .to_owned(),
                        plaintext,
                        key_prefix,
                        key_last4,
                        claimed: false,
                        revoked: false,
                        expires_at: body
                            .get("expiresAt")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned),
                        limits: body
                            .get("limits")
                            .and_then(|v| serde_json::from_value(v.clone()).ok()),
                        operation_id: op_id.clone(),
                    };
                    let resp_json = json!({ "operation": op_status_json(&stored) });
                    state.op_to_key_id.insert(op_id, key_id.clone());
                    state
                        .default_op_by_account
                        .insert((*account_id).to_owned(), key_id.clone());
                    state.keys_by_id.insert(key_id, stored);

                    // Simulate provider creating the key then dropping/timing out the response once (T17).
                    if self
                        .timeout_first_default_call
                        .swap(false, Ordering::SeqCst)
                    {
                        return ResponseTemplate::new(200)
                            .set_delay(self.timeout_delay)
                            .set_body_json(resp_json);
                    }
                    ResponseTemplate::new(200).set_body_json(resp_json)
                }
                ("POST", ["rox", "accounts", account_id, "keys"]) => {
                    let op_id = body
                        .get("operationId")
                        .and_then(Value::as_str)
                        .unwrap_or("op_create")
                        .to_owned();
                    if let Some(existing_key_id) = state.op_to_key_id.get(&op_id).cloned()
                        && let Some(existing) = state.keys_by_id.get(&existing_key_id)
                    {
                        if existing.account_id != *account_id {
                            return ResponseTemplate::new(409).set_body_json(
                                json!({ "error": "operationId belongs to another owner" }),
                            );
                        }
                        return ResponseTemplate::new(200)
                            .set_body_json(json!({ "operation": op_status_json(existing) }));
                    }

                    state.created_count += 1;
                    let key_num = state.created_count;
                    let key_id = format!("key_custom_{key_num}");
                    let plaintext = format!("ROX_secret_custom_{key_num}_zyxw9876");
                    let key_prefix = format!("ROX_cst{key_num:04}");
                    let key_last4 = plaintext[plaintext.len() - 4..].to_owned();
                    let stored = StoredKey {
                        id: key_id.clone(),
                        account_id: (*account_id).to_owned(),
                        slot: body
                            .get("slot")
                            .and_then(Value::as_str)
                            .unwrap_or("custom")
                            .to_owned(),
                        name: body
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("custom")
                            .to_owned(),
                        plaintext,
                        key_prefix,
                        key_last4,
                        claimed: false,
                        revoked: false,
                        expires_at: body
                            .get("expiresAt")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned),
                        limits: body
                            .get("limits")
                            .and_then(|v| serde_json::from_value(v.clone()).ok()),
                        operation_id: op_id.clone(),
                    };
                    let resp_json = json!({ "operation": op_status_json(&stored) });
                    state.op_to_key_id.insert(op_id, key_id.clone());
                    state.keys_by_id.insert(key_id, stored);
                    ResponseTemplate::new(200).set_body_json(resp_json)
                }
                ("GET", ["rox", "accounts", account_id, "keys"]) => {
                    let keys: Vec<Value> = state
                        .keys_by_id
                        .values()
                        .filter(|k| k.account_id == *account_id)
                        .map(key_view_json)
                        .collect();
                    ResponseTemplate::new(200).set_body_json(json!({ "keys": keys }))
                }
                ("POST", ["rox", "accounts", account_id, "keys", key_id, "claim"]) => {
                    self.claim_calls.fetch_add(1, Ordering::SeqCst);
                    let Some(stored) = state.keys_by_id.get_mut(*key_id) else {
                        return ResponseTemplate::new(404)
                            .insert_header("cache-control", "no-store")
                            .insert_header("pragma", "no-cache")
                            .set_body_json(json!({ "error": "Key handoff not found for owner" }));
                    };
                    if stored.account_id != *account_id {
                        return ResponseTemplate::new(404)
                            .insert_header("cache-control", "no-store")
                            .insert_header("pragma", "no-cache")
                            .set_body_json(json!({ "error": "Key handoff not found for owner" }));
                    }
                    if stored.revoked || stored.claimed {
                        return ResponseTemplate::new(409)
                            .insert_header("cache-control", "no-store")
                            .insert_header("pragma", "no-cache")
                            .set_body_json(
                                json!({ "error": "Key secret already claimed or unavailable" }),
                            );
                    }
                    stored.claimed = true;
                    let plaintext = stored.plaintext.clone();
                    let key_json = key_view_json(stored);
                    ResponseTemplate::new(200)
                        .insert_header("cache-control", "no-store")
                        .insert_header("pragma", "no-cache")
                        .set_body_json(json!({
                            "key": key_json,
                            "plaintextKeyOnce": plaintext,
                        }))
                }
                ("PATCH", ["rox", "accounts", account_id, "keys", key_id]) => {
                    let Some(stored) = state.keys_by_id.get_mut(*key_id) else {
                        return ResponseTemplate::new(404)
                            .set_body_json(json!({ "error": "Key not found" }));
                    };
                    if stored.account_id != *account_id {
                        return ResponseTemplate::new(403)
                            .set_body_json(json!({ "error": "Key does not belong to owner" }));
                    }
                    if stored.revoked {
                        return ResponseTemplate::new(409)
                            .set_body_json(json!({ "error": "Cannot update a revoked key" }));
                    }
                    if let Some(name) = body.get("name").and_then(Value::as_str) {
                        stored.name = name.to_owned();
                    }
                    if let Some(exp) = body.get("expiresAt") {
                        stored.expires_at = exp.as_str().map(ToOwned::to_owned);
                    }
                    if let Some(lim) = body.get("limits") {
                        stored.limits = if lim.is_null() {
                            None
                        } else {
                            serde_json::from_value(lim.clone()).ok()
                        };
                    }
                    ResponseTemplate::new(200)
                        .set_body_json(json!({ "key": key_view_json(stored) }))
                }
                ("POST", ["rox", "accounts", account_id, "keys", key_id, "rotate"]) => {
                    let op_id = body
                        .get("operationId")
                        .and_then(Value::as_str)
                        .unwrap_or("op_rotate")
                        .to_owned();

                    if let Some(existing_new_id) = state.op_to_key_id.get(&op_id).cloned()
                        && let Some(existing_new) = state.keys_by_id.get(&existing_new_id)
                    {
                        return ResponseTemplate::new(200)
                            .set_body_json(json!({ "operation": op_status_json(existing_new) }));
                    }

                    let (old_name, old_expires, old_limits) = {
                        let Some(old) = state.keys_by_id.get(*key_id) else {
                            return ResponseTemplate::new(404)
                                .set_body_json(json!({ "error": "Key not found" }));
                        };
                        if old.account_id != *account_id {
                            return ResponseTemplate::new(403)
                                .set_body_json(json!({ "error": "Key does not belong to owner" }));
                        }
                        if old.revoked {
                            return ResponseTemplate::new(409)
                                .set_body_json(json!({ "error": "Cannot rotate a revoked key" }));
                        }
                        (old.name.clone(), old.expires_at.clone(), old.limits.clone())
                    };

                    if let Some(old) = state.keys_by_id.get_mut(*key_id) {
                        old.revoked = true;
                    }
                    state.created_count += 1;
                    let key_num = state.created_count;
                    let new_id = format!("key_rot_{key_num}");
                    let plaintext = format!("ROX_secret_rot_{key_num}_mnop5678");
                    let key_prefix = format!("ROX_rot{key_num:04}");
                    let key_last4 = plaintext[plaintext.len() - 4..].to_owned();
                    let next = StoredKey {
                        id: new_id.clone(),
                        account_id: (*account_id).to_owned(),
                        slot: format!("rot:{key_id}"),
                        name: body
                            .get("name")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned)
                            .unwrap_or(old_name),
                        plaintext,
                        key_prefix,
                        key_last4,
                        claimed: false,
                        revoked: false,
                        expires_at: match body.get("expiresAt") {
                            Some(Value::Null) => None,
                            Some(Value::String(ts)) => Some(ts.clone()),
                            _ => old_expires,
                        },
                        limits: match body.get("limits") {
                            Some(Value::Null) => None,
                            Some(val) => serde_json::from_value(val.clone()).ok(),
                            None => old_limits,
                        },
                        operation_id: op_id.clone(),
                    };
                    let resp_json = json!({ "operation": op_status_json(&next) });
                    state.op_to_key_id.insert(op_id, new_id.clone());
                    state.keys_by_id.insert(new_id, next);
                    ResponseTemplate::new(200).set_body_json(resp_json)
                }
                ("DELETE", ["rox", "accounts", account_id, "keys", key_id]) => {
                    let Some(stored) = state.keys_by_id.get_mut(*key_id) else {
                        return ResponseTemplate::new(404)
                            .set_body_json(json!({ "error": "Key not found" }));
                    };
                    if stored.account_id != *account_id {
                        return ResponseTemplate::new(403)
                            .set_body_json(json!({ "error": "Key does not belong to owner" }));
                    }
                    stored.revoked = true;
                    // Mirror `rox-api.ts` returning ManagedKey on DELETE.
                    ResponseTemplate::new(200).set_body_json(json!({
                        "key": {
                            "id": stored.id,
                            "userId": format!("usr_{}", stored.account_id),
                            "externalKeyId": format!("ext_{}", stored.id),
                            "fingerprint": "deadbeef",
                            "keyPrefix": stored.key_prefix,
                            "name": stored.name,
                            "issuedAt": "2026-12-11T00:00:00Z",
                            "revokedAt": "2026-12-11T01:00:00Z"
                        }
                    }))
                }
                _ => ResponseTemplate::new(404).set_body_json(
                    json!({ "error": format!("unhandled mock route {method} {path}") }),
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use wiremock::MockServer;

    use super::test_support::MockCoreResponder;
    use super::*;

    const CORE_TOKEN: &str = "core-mgmt-secret-token";

    fn quota_amount_payload(unit: &str, limit: &str, used: &str, remaining: &str) -> String {
        format!(
            r#"{{"aiPaused":false,"freeFallbackEnabled":false,"anyFallbackActive":false,"pools":[{{"familyLabel":"Модели ИИ","unit":"{unit}","windowKind":"5h","limitAmount":{limit},"usedAmount":{used},"remainingAmount":{remaining},"resetAt":null,"fallbackActive":false}}]}}"#
        )
    }

    #[test]
    fn quota_bridge_converts_integer_microusd_without_rounding_other_units() {
        for (unit, core, public) in [
            (
                "usd",
                ["2500001", "2000000", "500001"],
                [2.500001, 2.0, 0.500001],
            ),
            (
                "usd",
                ["9007199254740991", "0", "9007199254740991"],
                [9_007_199_254.740_992, 0.0, 9_007_199_254.740_992],
            ),
            ("ru", ["2.5", "2", "0.5"], [2.5, 2.0, 0.5]),
        ] {
            let snapshot: AccountQuotasSnapshot =
                serde_json::from_str(&quota_amount_payload(unit, core[0], core[1], core[2]))
                    .unwrap();
            let json = serde_json::to_value(snapshot).unwrap();
            let pool = &json["pools"][0];
            assert_eq!(pool["unit"], unit);
            for (field, expected) in ["limitAmount", "usedAmount", "remainingAmount"]
                .into_iter()
                .zip(public)
            {
                assert_eq!(pool[field], serde_json::json!(expected), "{field}");
            }
        }
    }

    #[test]
    fn quota_bridge_rejects_negative_fractional_and_unsafe_microusd() {
        for invalid in ["-1", "0.5", "9007199254740990.5", "9007199254740992"] {
            for index in 0..3 {
                let mut amounts = ["100", "0", "100"];
                amounts[index] = invalid;
                assert!(
                    serde_json::from_str::<AccountQuotasSnapshot>(&quota_amount_payload(
                        "usd", amounts[0], amounts[1], amounts[2],
                    ))
                    .is_err(),
                    "accepted invalid amount {invalid} in field {index}",
                );
            }
        }
    }

    #[tokio::test]
    async fn t17_provider_timeout_retry_and_concurrent_claim_yield_one_key_and_one_reveal() {
        let server = MockServer::start().await;
        let mock = MockCoreResponder::new(CORE_TOKEN)
            .timeout_once_on_default_issuance(Duration::from_millis(350));
        mock.mount_on(&server).await;

        let client = OmniRouteCoreClient::new(
            OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN)
                .with_timeout(Duration::from_millis(120)),
        )
        .expect("build core client");
        let service = InferenceKeyService::new(client);

        let account_id = Uuid::now_v7();
        let caller = InferenceKeyCaller::account_holder(account_id);
        let operation_id = "op-t17-activation-001".to_owned();

        // 1. First attempt times out after Core already created the key (lost provider response).
        let first_err = service
            .ensure_default_key(
                &caller,
                EnsureDefaultKeyRequest {
                    operation_id: operation_id.clone(),
                    name: Some("Starter key".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect_err("first attempt must time out");
        assert!(matches!(first_err, InferenceKeyError::UpstreamTimeout));

        // 2. Retry with the exact same operation_id reconciles and returns the SAME single key.
        let op = service
            .ensure_default_key(
                &caller,
                EnsureDefaultKeyRequest {
                    operation_id: operation_id.clone(),
                    name: Some("Starter key".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("retry with same operation_id must succeed");
        assert_eq!(op.state, RoxKeyOperationState::Ready);
        let key_id = op.key_id.expect("default key id must be present");
        assert_eq!(
            mock.total_created_keys(),
            1,
            "zero orphan keys may be created"
        );

        // 3. Listing keys returns metadata only (never plaintext) and marks key claimable.
        let listed = service.list_keys(&caller).await.expect("list keys");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, key_id);
        assert_eq!(listed[0].api_base_url, ROX_INFERENCE_API_BASE_URL);
        assert!(listed[0].claimable);
        let listed_json = serde_json::to_string(&listed).expect("serialize metadata");
        assert!(!listed_json.contains("ROX_secret_"));

        // 4. Claim without fresh user verification is rejected before touching Core.
        let no_reauth = service
            .claim_key_once(&caller, &key_id, false)
            .await
            .expect_err("unverified claim must be rejected");
        assert!(matches!(no_reauth, InferenceKeyError::ReauthRequired));
        assert_eq!(mock.claim_attempts(), 0);

        // 5. Two concurrent tabs calling claim_key_once yield strictly ONE reveal and ONE conflict.
        let (first_claim, second_claim) = tokio::join!(
            service.claim_key_once(&caller, &key_id, true),
            service.claim_key_once(&caller, &key_id, true),
        );

        let (winner, loser) = match (first_claim, second_claim) {
            (Ok(secret), Err(err)) | (Err(err), Ok(secret)) => (secret, err),
            (Ok(_), Ok(_)) => panic!("two concurrent claims must never both succeed"),
            (Err(a), Err(b)) => panic!("one concurrent claim must succeed; got {a:?} and {b:?}"),
        };

        assert!(matches!(
            loser,
            InferenceKeyError::Conflict(_) | InferenceKeyError::ClaimGone(_)
        ));
        assert!(winner.expose_plaintext_once().starts_with("ROX_"));

        // 6. Debug representation of ClaimedKeySecret MUST NEVER leak plaintext.
        let debug_output = format!("{winner:?}");
        assert!(
            !debug_output.contains(winner.expose_plaintext_once()),
            "Debug output must never leak plaintext secret"
        );
        assert!(debug_output.contains("[REDACTED]"));
    }

    #[tokio::test]
    async fn t18_cross_key_rejection_and_foreign_owner_isolation() {
        let server = MockServer::start().await;
        let mock = MockCoreResponder::new(CORE_TOKEN);
        mock.mount_on(&server).await;

        let client = OmniRouteCoreClient::new(OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN))
            .expect("build core client");
        let service = InferenceKeyService::new(client);

        // 1. Cross-domain rejection between Rox app API keys and OmniRoute inference Bearer keys.
        let app_key = user_api_key_core::models::UserApiKey::generate();
        assert!(matches!(
            validate_bearer_for_inference(app_key.expose()),
            Err(InferenceKeyError::CrossDomainKeyRejected(
                user_api_key_core::KeyDomainViolation::AppApiKeyInInferenceBearer
            ))
        ));
        assert!(matches!(
            validate_app_header_not_inference_key("sk-rox-0123456789abcdef"),
            Err(InferenceKeyError::CrossDomainKeyRejected(
                user_api_key_core::KeyDomainViolation::InferenceKeyInAppApiHeader
            ))
        ));
        assert!(matches!(
            validate_app_header_not_inference_key("ROX_secret_default_1_abcdef123456"),
            Err(InferenceKeyError::CrossDomainKeyRejected(
                user_api_key_core::KeyDomainViolation::InferenceKeyInAppApiHeader
            ))
        ));

        // 2. Account A issues a personal inference key.
        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        let caller_a = InferenceKeyCaller::account_holder(account_a);
        let caller_b = InferenceKeyCaller::account_holder(account_b);

        let op_a = service
            .ensure_default_key(
                &caller_a,
                EnsureDefaultKeyRequest {
                    operation_id: "op-t18-user-a-001".to_owned(),
                    name: Some("User A key".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("user A default key");
        let key_a_id = op_a.key_id.expect("key A id");

        // 3. Foreign account B cannot see, claim, update, rotate, or revoke User A's key.
        let list_b = service.list_keys(&caller_b).await.expect("list B");
        assert!(list_b.is_empty());

        let claim_b = service
            .claim_key_once(&caller_b, &key_a_id, true)
            .await
            .expect_err("B must not claim A's key");
        assert!(matches!(
            claim_b,
            InferenceKeyError::Forbidden(_) | InferenceKeyError::NotFound(_)
        ));

        let revoke_b = service
            .revoke_key(&caller_b, &key_a_id)
            .await
            .expect_err("B must not revoke A's key");
        assert!(matches!(
            revoke_b,
            InferenceKeyError::Forbidden(_) | InferenceKeyError::NotFound(_)
        ));

        // 4. Team owner, Team admin, and service agent are unconditionally blocked from delegated management.
        for delegated_actor in [
            CallerActorKind::TeamOwner,
            CallerActorKind::TeamAdmin,
            CallerActorKind::ServiceAgent,
        ] {
            let delegated_caller =
                InferenceKeyCaller::delegated(account_b, account_a, delegated_actor);
            assert!(matches!(
                service.list_keys(&delegated_caller).await,
                Err(InferenceKeyError::DelegatedManagementForbidden)
            ));
            assert!(matches!(
                service
                    .claim_key_once(&delegated_caller, &key_a_id, true)
                    .await,
                Err(InferenceKeyError::DelegatedManagementForbidden)
            ));
            assert!(matches!(
                service.revoke_key(&delegated_caller, &key_a_id).await,
                Err(InferenceKeyError::DelegatedManagementForbidden)
            ));
        }

        // 5. User A's key MUST remain active and untouched.
        assert!(mock.is_key_active(&key_a_id));
        let list_a = service.list_keys(&caller_a).await.expect("list A");
        assert_eq!(list_a.len(), 1);
        assert_eq!(list_a[0].status, RoxKeyStatus::Active);
    }

    #[tokio::test]
    async fn t19_revoked_default_key_stays_revoked_across_relogin_and_replayed_activation() {
        let server = MockServer::start().await;
        let mock = MockCoreResponder::new(CORE_TOKEN);
        mock.mount_on(&server).await;

        let client = OmniRouteCoreClient::new(OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN))
            .expect("build core client");
        let service = InferenceKeyService::new(client);

        let account_id = Uuid::now_v7();
        let caller = InferenceKeyCaller::account_holder(account_id);

        // 1. Activation issues the default key.
        let initial = service
            .ensure_default_key(
                &caller,
                EnsureDefaultKeyRequest {
                    operation_id: "op-t19-initial-001".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("initial default key");
        let key_id = initial.key_id.clone().expect("default key id");
        assert_eq!(initial.state, RoxKeyOperationState::Ready);

        // 2. Owner revokes the default key.
        let revoked = service
            .revoke_key(&caller, &key_id)
            .await
            .expect("owner revoke succeeds");
        assert_eq!(revoked.status, RoxKeyStatus::Revoked);
        assert!(!mock.is_key_active(&key_id));

        // 3. Replayed activation event (same operation_id) and re-login trigger (new operation_id)
        // MUST NOT resurrect or auto-create a new default key.
        let replayed = service
            .ensure_default_key(
                &caller,
                EnsureDefaultKeyRequest {
                    operation_id: "op-t19-initial-001".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("replayed activation returns revoked status");
        assert_eq!(replayed.state, RoxKeyOperationState::Revoked);
        assert_eq!(replayed.key_id.as_deref(), Some(key_id.as_str()));

        let relogin = service
            .ensure_default_key(
                &caller,
                EnsureDefaultKeyRequest {
                    operation_id: "op-t19-relogin-002".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("re-login returns revoked status");
        assert_eq!(relogin.state, RoxKeyOperationState::Revoked);
        assert_eq!(relogin.key_id.as_deref(), Some(key_id.as_str()));
        assert_eq!(
            mock.total_created_keys(),
            1,
            "no second default key created"
        );

        let listed = service.list_keys(&caller).await.expect("list after revoke");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].status, RoxKeyStatus::Revoked);
        assert!(!listed[0].claimable);

        // Claiming a revoked key must fail.
        let claim_err = service
            .claim_key_once(&caller, &key_id, true)
            .await
            .expect_err("revoked key cannot be claimed");
        assert!(matches!(
            claim_err,
            InferenceKeyError::Conflict(_) | InferenceKeyError::ClaimGone(_)
        ));
    }

    #[tokio::test]
    async fn test_connection_preview_reports_unconfigured_paid_access_before_paid_call() {
        let server = MockServer::start().await;
        let mock = MockCoreResponder::new(CORE_TOKEN);
        mock.mount_on(&server).await;

        let client = OmniRouteCoreClient::new(OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN))
            .expect("build core client");
        let service = InferenceKeyService::new(client);

        let account_id = Uuid::now_v7();
        let caller = InferenceKeyCaller::account_holder(account_id);

        // Default pilot state: paid_enabled == false.
        let unpaid_preview = service
            .test_connection_preview(&caller, "gpt-4.1-mini", 2_000)
            .await
            .expect("unpaid preview");
        assert!(!unpaid_preview.paid_enabled);
        assert!(!unpaid_preview.can_execute_paid_call);
        assert_eq!(unpaid_preview.status_label, ROX_PAID_NOT_CONFIGURED_MESSAGE);
        assert_eq!(
            unpaid_preview.reason.as_deref(),
            Some("paid_access_not_configured")
        );
        assert_eq!(unpaid_preview.api_base_url, ROX_INFERENCE_API_BASE_URL);

        // Once paid access is enabled, preview allows the call and surfaces explicit cost estimate.
        mock.set_paid_enabled(account_id, true);
        let paid_preview = service
            .test_connection_preview(&caller, "gpt-4.1-mini", 2_000)
            .await
            .expect("paid preview");
        assert!(paid_preview.paid_enabled);
        assert!(paid_preview.can_execute_paid_call);
        assert_eq!(paid_preview.status_label, ROX_PAID_ACTIVE_MESSAGE);
        assert!(paid_preview.estimated_cost_micro_usd > 0);
        assert_eq!(paid_preview.reason, None);
    }

    #[test]
    fn claimed_key_secret_debug_never_leaks_plaintext() {
        let metadata = InferenceKeyMetadata {
            id: "key_123".to_owned(),
            name: "Laptop".to_owned(),
            slot: Some("default".to_owned()),
            key_prefix: "ROX_12345678".to_owned(),
            key_last4: "wxyz".to_owned(),
            status: RoxKeyStatus::Active,
            claimable: false,
            expires_at: None,
            limits: None,
            last_used_at: None,
            created_at: "2026-12-11T00:00:00Z".to_owned(),
            revoked_at: None,
            api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
        };
        let secret = "ROX_12345678_super_sensitive_token_wxyz".to_owned();
        let claimed = ClaimedKeySecret::new(metadata, secret.clone());

        let formatted = format!("{claimed:?}");
        assert!(!formatted.contains(&secret));
        assert!(formatted.contains("[REDACTED]"));
        assert_eq!(claimed.expose_plaintext_once(), secret);
    }

    #[tokio::test]
    async fn u8_revoke_all_for_account_revokes_only_active_keys() {
        let server = MockServer::start().await;
        let mock = MockCoreResponder::new(CORE_TOKEN);
        mock.mount_on(&server).await;

        let client = OmniRouteCoreClient::new(OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN))
            .expect("build core client");
        let service = InferenceKeyService::new(client);

        let account_id = Uuid::now_v7();
        let caller = InferenceKeyCaller::account_holder(account_id);

        let default_op = service
            .ensure_default_key(
                &caller,
                EnsureDefaultKeyRequest {
                    operation_id: "op-u8-revoke-all-default".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("default key");
        let default_id = default_op.key_id.expect("default key id");

        let custom_op = service
            .create_key(
                &caller,
                CreateInferenceKeyRequest {
                    operation_id: "op-u8-revoke-all-custom".to_owned(),
                    slot: None,
                    name: Some("laptop".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("custom key");
        let custom_id = custom_op.key_id.expect("custom key id");

        // One key revoked beforehand stays revoked and is skipped by bulk revocation.
        service
            .revoke_key(&caller, &custom_id)
            .await
            .expect("pre-revoke custom key");
        assert!(!mock.is_key_active(&custom_id));

        let revoked = service
            .revoke_all_for_account(account_id)
            .await
            .expect("bulk revoke");
        assert_eq!(revoked.len(), 1);
        assert_eq!(revoked[0].id, default_id);
        assert_eq!(revoked[0].status, RoxKeyStatus::Revoked);
        assert!(!mock.is_key_active(&default_id));

        // A second bulk pass finds nothing active and revokes nothing.
        let again = service
            .revoke_all_for_account(account_id)
            .await
            .expect("idempotent bulk revoke");
        assert!(again.is_empty());

        // An account with no keys revokes nothing.
        let empty = service
            .revoke_all_for_account(Uuid::now_v7())
            .await
            .expect("empty bulk revoke");
        assert!(empty.is_empty());
    }
}
