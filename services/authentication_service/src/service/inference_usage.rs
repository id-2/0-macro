//! Server-side OmniRoute Core usage & pre-call admission/settlement client (RX-12).
//!
//! Enforces:
//! - Strict billing domain separation (`BillingDomain`): built-in Rox AI billing (`ai_billing`,
//!   Premium/Team seats) never shares or transfers balances into personal OmniRoute API
//!   (`https://api.rox.one/v1`) or external BYOK providers; one request has at most one payer
//!   and one financial posting (`resolve_single_payer`).
//! - Owner-scoped usage queries backed exclusively by server-verified `account_id` and a
//!   strict allowlist of validated filters (never arbitrary SQL, URLs, or `upstream_user_id`).
//! - Exact micro-USD accounting with user-charged spend separated from technical provider cost,
//!   nullable latency metrics (`Option<i64>`, distinct from `0`), preserved history for revoked
//!   keys, and prompt/secret-free safe exports.
//! - Exact pre-call admission status mapping (`429` + `Retry-After`, `403`, non-retryable `402`
//!   `budget_exhausted`, and fail-closed `503` on Core unavailability).

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::service::inference_keys::{
    ENV_OMNIROUTE_CORE_TOKEN, InferenceKeyCaller, InferenceKeyError, OmniRouteCoreConfig,
    ROX_PAID_ACTIVE_MESSAGE, ROX_PAID_NOT_CONFIGURED_MESSAGE, validate_bearer_for_inference,
};

/// Billing domain identifier for built-in Rox AI (`crates/ai_billing`).
pub const BILLING_DOMAIN_BUILT_IN_AI: &str = "built_in_ai_billing";

/// Billing domain identifier for personal OmniRoute API (`https://api.rox.one/v1`).
pub const BILLING_DOMAIN_PERSONAL_OMNIROUTE_API: &str = "personal_omniroute_api";

/// Billing domain identifier for external BYOK provider keys.
pub const BILLING_DOMAIN_EXTERNAL_BYOK: &str = "external_byok_provider";

/// Default currency reported for personal OmniRoute API usage.
pub const USAGE_CURRENCY_USD: &str = "USD";

/// Default timezone reported for personal OmniRoute API usage.
pub const USAGE_TIMEZONE_UTC: &str = "UTC";

/// Safe CSV export header (never includes prompts, responses, or secrets).
pub const SAFE_USAGE_EXPORT_CSV_HEADER: &str = "period,day,key_id,key_name,key_prefix,key_revoked,model,requests,errors,tokens_in,tokens_cached,tokens_out,tokens_reasoning,charged_micro_usd,median_latency_ms,p95_latency_ms";

/// Maximum length for validated filter tokens (`key_id`, `model`, `request_id`).
const MAX_IDENTIFIER_LEN: usize = 128;

// ---------------------------------------------------------------------------
// Billing domain separation (AI Billing vs Personal OmniRoute API vs BYOK)
// ---------------------------------------------------------------------------

/// Mutually exclusive billing circuits across Rox AI surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BillingDomain {
    /// Built-in Rox AI features billed through `crates/ai_billing` (personal Premium or Team seat).
    BuiltInAiBilling,
    /// Personal OmniRoute model gateway (`https://api.rox.one/v1`) billed strictly from personal budget.
    PersonalOmniRouteApi,
    /// External bring-your-own-key provider billed directly by the third-party provider.
    ExternalByokProvider,
}

impl BillingDomain {
    /// Stable wire identifier for this billing domain.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BuiltInAiBilling => BILLING_DOMAIN_BUILT_IN_AI,
            Self::PersonalOmniRouteApi => BILLING_DOMAIN_PERSONAL_OMNIROUTE_API,
            Self::ExternalByokProvider => BILLING_DOMAIN_EXTERNAL_BYOK,
        }
    }
}

/// Execution surface originating an AI inference call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestSurface {
    /// Built-in Rox AI feature (assistant, summaries, workspace AI).
    BuiltInRoxAi,
    /// Personal OmniRoute API gateway (`https://api.rox.one/v1`).
    PersonalOmniRouteGateway,
    /// Direct third-party BYOK call using the user's own external provider key.
    ExternalByok { provider: String },
}

/// Single authoritative payer resolved for one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayerTarget {
    /// Personal Rox subscription/credits in `crates/ai_billing`.
    AiBillingPersonal { account_id: Uuid },
    /// Team seat allowance/credits in `crates/ai_billing`.
    AiBillingTeamSeat {
        team_id: Uuid,
        member_account_id: Uuid,
    },
    /// Personal OmniRoute inference budget owned strictly by `account_id`.
    PersonalOmniRouteAccount { account_id: Uuid },
    /// External provider account (zero Rox ledger postings).
    ExternalByokAccount { provider: String },
}

/// Input for [`resolve_single_payer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayerResolutionRequest {
    pub surface: RequestSurface,
    pub account_id: Uuid,
    /// Optional Team context; ignored for `PersonalOmniRouteGateway` and `ExternalByok`.
    pub team_id: Option<Uuid>,
    /// Optional funding domain requested by a caller (rejected on any cross-domain mismatch).
    pub requested_funding_domain: Option<BillingDomain>,
    /// Informational `ai_billing` balance snapshot — NEVER transferred into `PersonalOmniRouteApi`.
    pub ai_billing_balance_cents: Option<u64>,
}

/// Verified single-payer resolution guaranteeing at most one financial posting per request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinglePayerResolution {
    pub domain: BillingDomain,
    pub payer: PayerTarget,
    /// Maximum financial ledger postings allowed in Rox for this request (`1` or `0` for BYOK).
    pub ledger_entries_allowed: u8,
    /// Always `false` for `PersonalOmniRouteApi` and `ExternalByokProvider`.
    pub allows_ai_billing_transfer: bool,
}

/// Errors raised when an operation violates billing domain isolation or single-payer invariants.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BillingDomainError {
    #[error(
        "cross-domain balance transfer forbidden: surface domain {surface:?} cannot be funded by {requested:?}"
    )]
    CrossDomainBalanceTransferForbidden {
        surface: BillingDomain,
        requested: BillingDomain,
    },
    #[error("a single request must resolve to at most one financial posting (found {postings})")]
    MultipleFinancialPostingsForbidden { postings: usize },
    #[error("external BYOK provider name must be non-empty")]
    InvalidProviderName,
}

/// Resolve the single authoritative billing domain and payer for a request.
///
/// Invariants:
/// - Premium / Team seat balances from `ai_billing` NEVER transfer to `PersonalOmniRouteApi`.
/// - `PersonalOmniRouteGateway` ALWAYS bills `PayerTarget::PersonalOmniRouteAccount` (never a Team).
/// - Each request resolves to at most one financial posting (`1` for Rox-billed domains, `0` for BYOK).
pub fn resolve_single_payer(
    req: &PayerResolutionRequest,
) -> Result<SinglePayerResolution, BillingDomainError> {
    match &req.surface {
        RequestSurface::BuiltInRoxAi => {
            if let Some(requested) = req.requested_funding_domain
                && requested != BillingDomain::BuiltInAiBilling
            {
                return Err(BillingDomainError::CrossDomainBalanceTransferForbidden {
                    surface: BillingDomain::BuiltInAiBilling,
                    requested,
                });
            }
            let payer = match req.team_id {
                Some(team_id) => PayerTarget::AiBillingTeamSeat {
                    team_id,
                    member_account_id: req.account_id,
                },
                None => PayerTarget::AiBillingPersonal {
                    account_id: req.account_id,
                },
            };
            Ok(SinglePayerResolution {
                domain: BillingDomain::BuiltInAiBilling,
                payer,
                ledger_entries_allowed: 1,
                allows_ai_billing_transfer: false,
            })
        }
        RequestSurface::PersonalOmniRouteGateway => {
            // `ai_billing` (Premium or Team) balance is strictly isolated from personal OmniRoute API.
            if let Some(requested) = req.requested_funding_domain
                && requested != BillingDomain::PersonalOmniRouteApi
            {
                return Err(BillingDomainError::CrossDomainBalanceTransferForbidden {
                    surface: BillingDomain::PersonalOmniRouteApi,
                    requested,
                });
            }
            Ok(SinglePayerResolution {
                domain: BillingDomain::PersonalOmniRouteApi,
                payer: PayerTarget::PersonalOmniRouteAccount {
                    account_id: req.account_id,
                },
                ledger_entries_allowed: 1,
                allows_ai_billing_transfer: false,
            })
        }
        RequestSurface::ExternalByok { provider } => {
            let trimmed = provider.trim();
            if trimmed.is_empty() {
                return Err(BillingDomainError::InvalidProviderName);
            }
            if let Some(requested) = req.requested_funding_domain
                && requested != BillingDomain::ExternalByokProvider
            {
                return Err(BillingDomainError::CrossDomainBalanceTransferForbidden {
                    surface: BillingDomain::ExternalByokProvider,
                    requested,
                });
            }
            Ok(SinglePayerResolution {
                domain: BillingDomain::ExternalByokProvider,
                payer: PayerTarget::ExternalByokAccount {
                    provider: trimmed.to_owned(),
                },
                ledger_entries_allowed: 0,
                allows_ai_billing_transfer: false,
            })
        }
    }
}

/// Verify that a set of planned postings for a single request never bills more than one payer.
pub fn validate_single_financial_posting(
    resolutions: &[SinglePayerResolution],
) -> Result<(), BillingDomainError> {
    let total_postings: usize = resolutions
        .iter()
        .map(|r| usize::from(r.ledger_entries_allowed))
        .sum();
    if total_postings > 1 {
        return Err(BillingDomainError::MultipleFinancialPostingsForbidden {
            postings: total_postings,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Configuration (reuses OmniRouteCoreConfig & ROX_OMNIROUTE_CORE_* env vars)
// ---------------------------------------------------------------------------

/// Configuration for [`OmniRouteUsageClient`], reusing [`OmniRouteCoreConfig`].
#[derive(Clone)]
pub struct OmniRouteUsageConfig {
    /// Core base URL, issuer, and timeout from [`OmniRouteCoreConfig`].
    pub core: OmniRouteCoreConfig,
    token: Zeroizing<String>,
}

impl fmt::Debug for OmniRouteUsageConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OmniRouteUsageConfig")
            .field("core", &self.core)
            .field("token", &"[REDACTED]")
            .finish()
    }
}

impl OmniRouteUsageConfig {
    /// Construct usage client configuration from base URL and management Bearer token.
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        let token = token.into();
        let core = OmniRouteCoreConfig::new(base_url, token.clone());
        Self {
            core,
            token: Zeroizing::new(token),
        }
    }

    /// Wrap an existing [`OmniRouteCoreConfig`] with its management Bearer token.
    pub fn from_core_config(core: OmniRouteCoreConfig, token: impl Into<String>) -> Self {
        Self {
            core,
            token: Zeroizing::new(token.into()),
        }
    }

    /// Override the HTTP request timeout.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.core = self.core.with_timeout(timeout);
        self
    }

    /// Load configuration from `ROX_OMNIROUTE_CORE_URL` and `ROX_OMNIROUTE_CORE_TOKEN`.
    ///
    /// Returns `None` when `ROX_OMNIROUTE_CORE_URL` is unset or blank (fail-closed disabled).
    pub fn from_env() -> Option<Self> {
        let core = OmniRouteCoreConfig::from_env()?;
        let token = std::env::var(ENV_OMNIROUTE_CORE_TOKEN)
            .unwrap_or_default()
            .trim()
            .to_owned();
        Some(Self::from_core_config(core, token))
    }

    fn bearer_token(&self) -> &str {
        self.token.as_str()
    }
}

// ---------------------------------------------------------------------------
// Usage filters, Core wire shapes, and public AccountInferenceUsageReport
// ---------------------------------------------------------------------------

/// Time-series bucket granularity for account inference usage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum UsageGranularity {
    Hour,
    #[default]
    Day,
}

impl UsageGranularity {
    pub const fn as_query_str(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
        }
    }
}

/// Which model name column is used for grouping and filtering usage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum UsageModelSelection {
    #[default]
    Served,
    Requested,
}

impl UsageModelSelection {
    pub const fn as_query_str(self) -> &'static str {
        match self {
            Self::Served => "served",
            Self::Requested => "requested",
        }
    }
}

/// Strictly validated query filter for `GET /rox/accounts/:accountId/usage`.
///
/// Never accepts arbitrary SQL, URLs, or `upstream_user_id` from clients.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsageFilter {
    pub from: Option<String>,
    pub to: Option<String>,
    pub granularity: UsageGranularity,
    pub key_id: Option<String>,
    pub model: Option<String>,
    pub model_selection: UsageModelSelection,
}

impl UsageFilter {
    /// Validate all filter fields before calling OmniRoute Core.
    pub fn validate(&self) -> Result<(), InferenceUsageError> {
        let parsed_from = match &self.from {
            Some(raw) => Some(validate_rfc3339_timestamp("from", raw)?),
            None => None,
        };
        let parsed_to = match &self.to {
            Some(raw) => Some(validate_rfc3339_timestamp("to", raw)?),
            None => None,
        };
        if let (Some(from_dt), Some(to_dt)) = (parsed_from, parsed_to)
            && from_dt >= to_dt
        {
            return Err(InferenceUsageError::InvalidFilter(
                "`from` must be strictly earlier than `to`".to_owned(),
            ));
        }

        if let Some(key_id) = &self.key_id {
            validate_safe_filter_token("keyId", key_id)?;
        }
        if let Some(model) = &self.model {
            validate_safe_model_filter(model)?;
        }

        Ok(())
    }
}

fn validate_rfc3339_timestamp(
    field: &str,
    raw: &str,
) -> Result<DateTime<chrono::FixedOffset>, InferenceUsageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(InferenceUsageError::InvalidFilter(format!(
            "{field} must be a valid RFC3339 timestamp"
        )));
    }
    DateTime::parse_from_rfc3339(trimmed).map_err(|_| {
        InferenceUsageError::InvalidFilter(format!("{field} must be a valid RFC3339 timestamp"))
    })
}

fn validate_safe_filter_token(field: &str, raw: &str) -> Result<(), InferenceUsageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_IDENTIFIER_LEN
        || trimmed.contains("..")
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.'))
    {
        return Err(InferenceUsageError::InvalidFilter(format!(
            "invalid {field} filter value"
        )));
    }
    Ok(())
}

fn validate_safe_model_filter(raw: &str) -> Result<(), InferenceUsageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_IDENTIFIER_LEN
        || trimmed.contains("..")
        || trimmed.contains("://")
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.' | '/'))
    {
        return Err(InferenceUsageError::InvalidFilter(
            "invalid model filter value".to_owned(),
        ));
    }
    Ok(())
}

/// Period metadata returned by OmniRoute Core's `queryRoxAccountUsage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreUsagePeriod {
    pub from: String,
    pub to: String,
    pub timezone: String,
    pub granularity: UsageGranularity,
}

/// Per-bucket row returned by OmniRoute Core's `queryRoxAccountUsage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreUsageRow {
    pub period: String,
    pub day: String,
    pub key_id: String,
    pub key_name: String,
    pub key_prefix: String,
    #[serde(default)]
    pub key_revoked_at: Option<String>,
    pub model: String,
    pub requests: u64,
    #[serde(default)]
    pub success_requests: u64,
    #[serde(default)]
    pub error_requests: u64,
    #[serde(default)]
    pub client_error_requests: u64,
    #[serde(default)]
    pub server_error_requests: u64,
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub cached_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub spent_micro_usd: Option<u64>,
    #[serde(default)]
    pub spent_usd: Option<f64>,
    #[serde(default)]
    pub unpriced_requests: u64,
    #[serde(default)]
    pub median_latency_ms: Option<i64>,
    #[serde(default)]
    pub p95_latency_ms: Option<i64>,
}

/// Per-key aggregate returned by OmniRoute Core's `queryRoxAccountUsage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreUsageByKeyTotal {
    pub key_id: String,
    pub key_name: String,
    pub key_prefix: String,
    #[serde(default)]
    pub key_revoked_at: Option<String>,
    pub requests: u64,
    #[serde(default)]
    pub error_requests: u64,
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub cached_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub spent_micro_usd: u64,
    #[serde(default)]
    pub provider_cost_micro_usd: Option<u64>,
}

/// Raw usage report decoded from `GET /rox/accounts/:accountId/usage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreAccountUsageReport {
    pub managed_user_id: String,
    pub updated_at: String,
    pub period: CoreUsagePeriod,
    pub currency: String,
    #[serde(default)]
    pub estimated_lag_seconds: u64,
    pub paid_enabled: bool,
    pub status_label: String,
    #[serde(default)]
    pub budget_micro_usd: u64,
    #[serde(default)]
    pub spent_micro_usd: u64,
    #[serde(default)]
    pub reserved_micro_usd: u64,
    #[serde(default)]
    pub remaining_micro_usd: u64,
    #[serde(default)]
    pub ledger_spent_micro_usd: u64,
    #[serde(default)]
    pub ledger_reconciled: bool,
    #[serde(default)]
    pub rows: Vec<CoreUsageRow>,
    #[serde(default)]
    pub by_key_totals: Vec<CoreUsageByKeyTotal>,
    #[serde(default)]
    pub excluded_invalid_timestamps: u64,
}

/// Account-wide aggregated request/token/latency totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub requests: u64,
    pub errors: u64,
    pub tokens_in: u64,
    pub tokens_cached: u64,
    pub tokens_out: u64,
    pub tokens_reasoning: u64,
    /// Median latency in milliseconds, or `null` when no measurement exists (never coerced to `0`).
    pub median_latency_ms: Option<i64>,
    /// P95 latency in milliseconds, or `null` when no measurement exists (never coerced to `0`).
    pub p95_latency_ms: Option<i64>,
}

/// Usage breakdown for a single personal inference key (including revoked keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UsageByKeySummary {
    pub key_id: String,
    pub key_name: String,
    pub key_prefix: String,
    pub revoked: bool,
    pub revoked_at: Option<String>,
    pub requests: u64,
    pub errors: u64,
    pub tokens_in: u64,
    pub tokens_cached: u64,
    pub tokens_out: u64,
    pub tokens_reasoning: u64,
    /// User-charged spend in micro-USD.
    pub charged_micro_usd: u64,
    /// Technical provider cost in micro-USD (strictly separate from user-charged spend).
    pub provider_cost_micro_usd: Option<u64>,
}

/// Usage breakdown grouped by model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UsageByModelSummary {
    pub model: String,
    pub requests: u64,
    pub errors: u64,
    pub tokens_in: u64,
    pub tokens_cached: u64,
    pub tokens_out: u64,
    pub tokens_reasoning: u64,
    /// Sum of priced user charges, or `null` when every request for this model was unpriced.
    pub charged_micro_usd: Option<u64>,
    pub unpriced_requests: u64,
    pub median_latency_ms: Option<i64>,
    pub p95_latency_ms: Option<i64>,
}

/// Time-series usage bucket for charting and safe export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UsageSeriesPoint {
    pub period: String,
    pub day: String,
    pub key_id: String,
    pub key_name: String,
    pub key_prefix: String,
    pub key_revoked_at: Option<String>,
    pub model: String,
    pub requests: u64,
    pub success_requests: u64,
    pub errors: u64,
    pub client_error_requests: u64,
    pub server_error_requests: u64,
    pub tokens_in: u64,
    pub tokens_cached: u64,
    pub tokens_out: u64,
    pub tokens_reasoning: u64,
    pub charged_micro_usd: Option<u64>,
    pub unpriced_requests: u64,
    pub median_latency_ms: Option<i64>,
    pub p95_latency_ms: Option<i64>,
}

/// Owner-scoped usage report for the personal OmniRoute API billing domain.
///
/// Strictly separated from `crates/ai_billing` and free of prompts, responses, or secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccountInferenceUsageReport {
    /// Always `"personal_omniroute_api"` (distinct from `crates/ai_billing`).
    pub billing_domain: String,
    pub paid_access_configured: bool,
    pub status_label: String,
    pub period_start: String,
    pub period_end: String,
    pub currency: String,
    pub timezone: String,
    pub granularity: UsageGranularity,
    pub updated_at: String,
    pub reporting_delay_seconds: u64,
    pub budget_micro_usd: u64,
    /// Total charged to the user in micro-USD.
    pub charged_micro_usd: u64,
    /// Technical provider cost in micro-USD (strictly separate from user-charged spend).
    pub provider_cost_micro_usd: Option<u64>,
    pub reserved_micro_usd: u64,
    pub remaining_micro_usd: u64,
    pub ledger_spent_micro_usd: u64,
    pub ledger_reconciled: bool,
    pub totals: UsageTotals,
    pub by_key: Vec<UsageByKeySummary>,
    pub by_model: Vec<UsageByModelSummary>,
    pub series: Vec<UsageSeriesPoint>,
}

impl From<CoreAccountUsageReport> for AccountInferenceUsageReport {
    fn from(core: CoreAccountUsageReport) -> Self {
        let status_label = if !core.paid_enabled {
            ROX_PAID_NOT_CONFIGURED_MESSAGE.to_owned()
        } else if core.status_label.trim().is_empty() {
            ROX_PAID_ACTIVE_MESSAGE.to_owned()
        } else {
            core.status_label
        };

        let currency = if core.currency.trim().is_empty() {
            USAGE_CURRENCY_USD.to_owned()
        } else {
            core.currency
        };

        let timezone = if core.period.timezone.trim().is_empty() {
            USAGE_TIMEZONE_UTC.to_owned()
        } else {
            core.period.timezone
        };

        // Aggregate technical provider cost strictly from per-key ledger data;
        // preserve `None` when no provider cost was recorded (distinct from `Some(0)`).
        let mut provider_cost_sum: u64 = 0;
        let mut has_provider_cost = false;
        let by_key: Vec<UsageByKeySummary> = core
            .by_key_totals
            .into_iter()
            .map(|item| {
                if let Some(cost) = item.provider_cost_micro_usd {
                    has_provider_cost = true;
                    provider_cost_sum = provider_cost_sum.saturating_add(cost);
                }
                UsageByKeySummary {
                    key_id: item.key_id,
                    key_name: item.key_name,
                    key_prefix: item.key_prefix,
                    revoked: item.key_revoked_at.is_some(),
                    revoked_at: item.key_revoked_at,
                    requests: item.requests,
                    errors: item.error_requests,
                    tokens_in: item.input_tokens,
                    tokens_cached: item.cached_tokens,
                    tokens_out: item.output_tokens,
                    tokens_reasoning: item.reasoning_tokens,
                    charged_micro_usd: item.spent_micro_usd,
                    provider_cost_micro_usd: item.provider_cost_micro_usd,
                }
            })
            .collect();

        let mut total_requests: u64 = 0;
        let mut total_errors: u64 = 0;
        let mut total_tokens_in: u64 = 0;
        let mut total_tokens_cached: u64 = 0;
        let mut total_tokens_out: u64 = 0;
        let mut total_tokens_reasoning: u64 = 0;
        let mut all_medians: Vec<i64> = Vec::new();
        let mut all_p95s: Vec<i64> = Vec::new();

        struct ModelAccumulator {
            requests: u64,
            errors: u64,
            tokens_in: u64,
            tokens_cached: u64,
            tokens_out: u64,
            tokens_reasoning: u64,
            charged_sum: u64,
            has_priced: bool,
            unpriced_requests: u64,
            medians: Vec<i64>,
            p95s: Vec<i64>,
        }

        let mut model_map: BTreeMap<String, ModelAccumulator> = BTreeMap::new();
        let mut series = Vec::with_capacity(core.rows.len());

        for row in core.rows {
            total_requests = total_requests.saturating_add(row.requests);
            total_errors = total_errors.saturating_add(row.error_requests);
            total_tokens_in = total_tokens_in.saturating_add(row.input_tokens);
            total_tokens_cached = total_tokens_cached.saturating_add(row.cached_tokens);
            total_tokens_out = total_tokens_out.saturating_add(row.output_tokens);
            total_tokens_reasoning = total_tokens_reasoning.saturating_add(row.reasoning_tokens);

            if let Some(m) = row.median_latency_ms {
                all_medians.push(m);
            }
            if let Some(p95) = row.p95_latency_ms {
                all_p95s.push(p95);
            }

            let entry = model_map
                .entry(row.model.clone())
                .or_insert_with(|| ModelAccumulator {
                    requests: 0,
                    errors: 0,
                    tokens_in: 0,
                    tokens_cached: 0,
                    tokens_out: 0,
                    tokens_reasoning: 0,
                    charged_sum: 0,
                    has_priced: false,
                    unpriced_requests: 0,
                    medians: Vec::new(),
                    p95s: Vec::new(),
                });

            entry.requests = entry.requests.saturating_add(row.requests);
            entry.errors = entry.errors.saturating_add(row.error_requests);
            entry.tokens_in = entry.tokens_in.saturating_add(row.input_tokens);
            entry.tokens_cached = entry.tokens_cached.saturating_add(row.cached_tokens);
            entry.tokens_out = entry.tokens_out.saturating_add(row.output_tokens);
            entry.tokens_reasoning = entry.tokens_reasoning.saturating_add(row.reasoning_tokens);
            entry.unpriced_requests = entry
                .unpriced_requests
                .saturating_add(row.unpriced_requests);
            if let Some(spent) = row.spent_micro_usd {
                entry.has_priced = true;
                entry.charged_sum = entry.charged_sum.saturating_add(spent);
            }
            if let Some(m) = row.median_latency_ms {
                entry.medians.push(m);
            }
            if let Some(p95) = row.p95_latency_ms {
                entry.p95s.push(p95);
            }

            series.push(UsageSeriesPoint {
                period: row.period,
                day: row.day,
                key_id: row.key_id,
                key_name: row.key_name,
                key_prefix: row.key_prefix,
                key_revoked_at: row.key_revoked_at,
                model: row.model,
                requests: row.requests,
                success_requests: row.success_requests,
                errors: row.error_requests,
                client_error_requests: row.client_error_requests,
                server_error_requests: row.server_error_requests,
                tokens_in: row.input_tokens,
                tokens_cached: row.cached_tokens,
                tokens_out: row.output_tokens,
                tokens_reasoning: row.reasoning_tokens,
                charged_micro_usd: row.spent_micro_usd,
                unpriced_requests: row.unpriced_requests,
                median_latency_ms: row.median_latency_ms,
                p95_latency_ms: row.p95_latency_ms,
            });
        }

        let by_model = model_map
            .into_iter()
            .map(|(model, mut acc)| UsageByModelSummary {
                model,
                requests: acc.requests,
                errors: acc.errors,
                tokens_in: acc.tokens_in,
                tokens_cached: acc.tokens_cached,
                tokens_out: acc.tokens_out,
                tokens_reasoning: acc.tokens_reasoning,
                charged_micro_usd: acc.has_priced.then_some(acc.charged_sum),
                unpriced_requests: acc.unpriced_requests,
                median_latency_ms: nearest_rank_percentile(&mut acc.medians, 50),
                p95_latency_ms: nearest_rank_percentile(&mut acc.p95s, 95),
            })
            .collect();

        let totals = UsageTotals {
            requests: total_requests,
            errors: total_errors,
            tokens_in: total_tokens_in,
            tokens_cached: total_tokens_cached,
            tokens_out: total_tokens_out,
            tokens_reasoning: total_tokens_reasoning,
            median_latency_ms: nearest_rank_percentile(&mut all_medians, 50),
            p95_latency_ms: nearest_rank_percentile(&mut all_p95s, 95),
        };

        Self {
            billing_domain: BILLING_DOMAIN_PERSONAL_OMNIROUTE_API.to_owned(),
            paid_access_configured: core.paid_enabled,
            status_label,
            period_start: core.period.from,
            period_end: core.period.to,
            currency,
            timezone,
            granularity: core.period.granularity,
            updated_at: core.updated_at,
            reporting_delay_seconds: core.estimated_lag_seconds,
            budget_micro_usd: core.budget_micro_usd,
            charged_micro_usd: core.spent_micro_usd,
            provider_cost_micro_usd: has_provider_cost.then_some(provider_cost_sum),
            reserved_micro_usd: core.reserved_micro_usd,
            remaining_micro_usd: core.remaining_micro_usd,
            ledger_spent_micro_usd: core.ledger_spent_micro_usd,
            ledger_reconciled: core.ledger_reconciled,
            totals,
            by_key,
            by_model,
            series,
        }
    }
}

fn nearest_rank_percentile(values: &mut [i64], percentile: usize) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let rank = (percentile * values.len()).div_ceil(100).max(1);
    values.get(rank - 1).copied()
}

/// Supported formats for safe usage report exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum UsageExportFormat {
    Csv,
    Json,
}

/// Rendered safe usage export free of prompts, responses, key hashes, and secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeUsageExport {
    pub content_type: &'static str,
    pub filename: &'static str,
    pub body: String,
}

/// Render an [`AccountInferenceUsageReport`] as a safe CSV or JSON export.
///
/// Contains only aggregate usage counters and safe key prefixes — never prompts,
/// model completions, or secret key material. Missing latency/cost values are serialized
/// as empty CSV cells (`""`) or JSON `null`, never coerced to `0`.
pub fn export_safe_usage_report(
    report: &AccountInferenceUsageReport,
    format: UsageExportFormat,
) -> Result<SafeUsageExport, InferenceUsageError> {
    match format {
        UsageExportFormat::Json => {
            let body = serde_json::to_string_pretty(report)
                .map_err(|err| InferenceUsageError::UpstreamUnavailable(err.to_string()))?;
            Ok(SafeUsageExport {
                content_type: "application/json; charset=utf-8",
                filename: "rox-inference-usage.json",
                body,
            })
        }
        UsageExportFormat::Csv => {
            let mut lines = Vec::with_capacity(report.series.len() + 1);
            lines.push(SAFE_USAGE_EXPORT_CSV_HEADER.to_owned());
            for row in &report.series {
                let cells = [
                    csv_cell(&row.period),
                    csv_cell(&row.day),
                    csv_cell(&row.key_id),
                    csv_cell(&row.key_name),
                    csv_cell(&row.key_prefix),
                    csv_cell(if row.key_revoked_at.is_some() {
                        "true"
                    } else {
                        "false"
                    }),
                    csv_cell(&row.model),
                    row.requests.to_string(),
                    row.errors.to_string(),
                    row.tokens_in.to_string(),
                    row.tokens_cached.to_string(),
                    row.tokens_out.to_string(),
                    row.tokens_reasoning.to_string(),
                    row.charged_micro_usd
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    row.median_latency_ms
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    row.p95_latency_ms
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                ];
                lines.push(cells.join(","));
            }
            let mut body = lines.join("\n");
            body.push('\n');
            Ok(SafeUsageExport {
                content_type: "text/csv; charset=utf-8",
                filename: "rox-inference-usage.csv",
                body,
            })
        }
    }
}

/// Quote one CSV cell. Cells that start (after optional whitespace) with `=`,
/// `+`, `-` or `@` are prefixed with a single quote so spreadsheet exports
/// never execute formulas (R66; mirrors
/// `crate::service::owner_reporting::neutralize_csv_cell`).
fn csv_cell(value: &str) -> String {
    let mut cell = value.to_owned();
    if cell.trim_start().starts_with(['=', '+', '-', '@']) {
        cell.insert(0, '\'');
    }
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell
    }
}

// ---------------------------------------------------------------------------
// Pre-call Reserve / Settle / Release wire models (exact rox-api.ts contract)
// ---------------------------------------------------------------------------

/// Lifecycle state of an OmniRoute inference reservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReservationState {
    Reserved,
    Settled,
    Released,
    PendingReconciliation,
}

/// Reservation snapshot returned by Core on `reserve`, `settle`, and `release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceReservation {
    pub request_id: String,
    pub user_id: String,
    pub key_id: String,
    pub external_key_id: String,
    pub model_requested: String,
    #[serde(default)]
    pub model_served: Option<String>,
    pub route: String,
    #[serde(default)]
    pub streaming: bool,
    #[serde(default)]
    pub tariff_version: Option<String>,
    pub estimated_input_tokens: u64,
    pub max_output_tokens: u64,
    pub reserved_micro_usd: u64,
    #[serde(default)]
    pub actual_micro_usd: Option<u64>,
    #[serde(default)]
    pub provider_cost_micro_usd: Option<u64>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub cached_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub reasoning_tokens: Option<u64>,
    #[serde(default)]
    pub latency_ms: Option<i64>,
    #[serde(default)]
    pub http_status: Option<u16>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub finish_reason: Option<String>,
    #[serde(default)]
    pub fallback_from: Option<String>,
    pub state: ReservationState,
    pub created_at: String,
    pub expires_at: String,
    #[serde(default)]
    pub finalized_at: Option<String>,
}

/// Request payload for `POST /rox/inference/reserve`.
///
/// Custom [`fmt::Debug`] redacts `presented_key` so secrets never leak into logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReserveInferenceRequest {
    pub request_id: String,
    /// Server-verified Rox `account_id` owning the caller session (enforced by `check_admission`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external_key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presented_key: Option<String>,
    pub model: String,
    pub route: String,
    pub estimated_input_tokens: u64,
    pub max_output_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub streaming: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl_seconds: Option<u64>,
}

impl fmt::Debug for ReserveInferenceRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReserveInferenceRequest")
            .field("request_id", &self.request_id)
            .field("account_id", &self.account_id)
            .field("external_key_id", &self.external_key_id)
            .field(
                "presented_key",
                &self.presented_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("model", &self.model)
            .field("route", &self.route)
            .field("estimated_input_tokens", &self.estimated_input_tokens)
            .field("max_output_tokens", &self.max_output_tokens)
            .field("streaming", &self.streaming)
            .field("ttl_seconds", &self.ttl_seconds)
            .finish()
    }
}

/// Admitted response returned by `POST /rox/inference/reserve` on HTTP `200`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceReserveAdmission {
    pub admitted: bool,
    pub http_status: u16,
    pub reason: String,
    #[serde(default)]
    pub idempotent_replay: bool,
    #[serde(default)]
    pub reservation: Option<InferenceReservation>,
    #[serde(default)]
    pub remaining_account_micro_usd: Option<u64>,
}

/// Request payload for `POST /rox/inference/settle`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettleInferenceRequest {
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_served: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disconnected: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_cost_micro_usd: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown_cost: Option<bool>,
}

/// Request payload for `POST /rox/inference/release`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInferenceRequest {
    pub request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<i64>,
}

/// Settlement outcome status from Core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InferenceSettleStatus {
    Settled,
    Released,
    PendingReconciliation,
    Duplicate,
}

/// Response returned by `POST /rox/inference/settle` and `POST /rox/inference/release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceSettleOutcome {
    pub request_id: String,
    pub status: InferenceSettleStatus,
    pub charged_micro_usd: u64,
    pub released_micro_usd: u64,
    #[serde(default)]
    pub provider_cost_micro_usd: Option<u64>,
    pub remaining_account_micro_usd: u64,
    #[serde(default)]
    pub tariff_version: Option<String>,
    pub reservation: InferenceReservation,
}

// ---------------------------------------------------------------------------
// Error types
// ---------------------------------------------------------------------------

/// Errors returned by usage reporting operations.
#[derive(Debug, thiserror::Error)]
pub enum InferenceUsageError {
    #[error("personal inference usage cannot be viewed on behalf of another person or team member")]
    DelegatedAccessForbidden,
    #[error("invalid usage filter: {0}")]
    InvalidFilter(String),
    #[error("cross-domain API key usage is forbidden: {0}")]
    CrossDomainKeyRejected(#[from] user_api_key_core::KeyDomainViolation),
    #[error("inference usage forbidden: {0}")]
    Forbidden(String),
    #[error("inference usage account not found: {0}")]
    NotFound(String),
    #[error("inference usage service is not configured")]
    Unconfigured,
    #[error("upstream OmniRoute Core rejected management credentials: {0}")]
    UpstreamUnauthorized(String),
    #[error("upstream OmniRoute Core timed out")]
    UpstreamTimeout,
    #[error("upstream OmniRoute Core unavailable: {0}")]
    UpstreamUnavailable(String),
}

impl InferenceUsageError {
    /// Stable machine-readable error code.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::DelegatedAccessForbidden => "delegated_access_forbidden",
            Self::InvalidFilter(_) => "invalid_filter",
            Self::CrossDomainKeyRejected(_) => "cross_domain_key_rejected",
            Self::Forbidden(_) => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::Unconfigured => "inference_usage_unconfigured",
            Self::UpstreamUnauthorized(_) | Self::UpstreamUnavailable(_) => "upstream_unavailable",
            Self::UpstreamTimeout => "upstream_timeout",
        }
    }
}

impl From<InferenceKeyError> for InferenceUsageError {
    fn from(err: InferenceKeyError) -> Self {
        match err {
            InferenceKeyError::DelegatedManagementForbidden => Self::DelegatedAccessForbidden,
            InferenceKeyError::CrossDomainKeyRejected(v) => Self::CrossDomainKeyRejected(v),
            InferenceKeyError::InvalidInput(m) => Self::InvalidFilter(m),
            InferenceKeyError::Forbidden(m) => Self::Forbidden(m_or_default(m, "forbidden")),
            InferenceKeyError::ReauthRequired => Self::Forbidden("reauth required".to_owned()),
            InferenceKeyError::NotFound(m) => Self::NotFound(m),
            InferenceKeyError::Unconfigured => Self::Unconfigured,
            InferenceKeyError::UpstreamUnauthorized(m) => Self::UpstreamUnauthorized(m),
            InferenceKeyError::UpstreamTimeout => Self::UpstreamTimeout,
            InferenceKeyError::UpstreamUnavailable(m)
            | InferenceKeyError::Conflict(m)
            | InferenceKeyError::ClaimGone(m)
            | InferenceKeyError::RateLimited(m) => Self::UpstreamUnavailable(m),
        }
    }
}

fn m_or_default(message: String, fallback: &str) -> String {
    if message.trim().is_empty() {
        fallback.to_owned()
    } else {
        message
    }
}

/// Errors returned by pre-call admission (`reserve`), `settle`, and `release`.
///
/// Preserves exact HTTP status semantics:
/// - `429` -> [`InferenceAdmissionError::RateLimited`] (carries `Retry-After`)
/// - `403` -> [`InferenceAdmissionError::ModelOrRouteForbidden`]
/// - `402` -> [`InferenceAdmissionError::BudgetExhausted`] (`retryable: false`, forbids auto-retry)
/// - `503` / network / timeout -> [`InferenceAdmissionError::CoreUnavailable`] (fail-closed)
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InferenceAdmissionError {
    #[error("rate limit exceeded (retry after {retry_after_seconds}s): {message}")]
    RateLimited {
        retry_after_seconds: u64,
        message: String,
    },
    #[error("inference model or route forbidden ({code}): {message}")]
    ModelOrRouteForbidden { code: String, message: String },
    #[error("inference budget exhausted ({code}, retryable={retryable}): {message}")]
    BudgetExhausted {
        code: String,
        retryable: bool,
        remaining_micro_usd: Option<u64>,
        message: String,
    },
    #[error("inference key unauthorized ({code}): {message}")]
    Unauthorized { code: String, message: String },
    #[error("request_id conflict ({code}): {message}")]
    RequestIdConflict { code: String, message: String },
    #[error("invalid inference admission request: {0}")]
    InvalidInput(String),
    #[error("inference reservation not found: {0}")]
    NotFound(String),
    #[error("OmniRoute Core unavailable (fail-closed): {0}")]
    CoreUnavailable(String),
}

impl InferenceAdmissionError {
    /// Whether an automated caller may retry the paid inference call.
    ///
    /// Always `false` for `BudgetExhausted` (`402`), `ModelOrRouteForbidden` (`403`),
    /// `Unauthorized` (`401`), `RequestIdConflict` (`409`), `InvalidInput` (`400`), and
    /// `CoreUnavailable` (`503` fail-closed). Only `RateLimited` (`429`) is retryable after
    /// honoring `retry_after_seconds`.
    pub const fn is_retryable(&self) -> bool {
        match self {
            Self::RateLimited { .. } => true,
            Self::BudgetExhausted { retryable, .. } => *retryable,
            Self::ModelOrRouteForbidden { .. }
            | Self::Unauthorized { .. }
            | Self::RequestIdConflict { .. }
            | Self::InvalidInput(_)
            | Self::NotFound(_)
            | Self::CoreUnavailable(_) => false,
        }
    }

    /// Stable machine-readable error code.
    pub fn code(&self) -> &str {
        match self {
            Self::RateLimited { .. } => "rate_limited",
            Self::ModelOrRouteForbidden { code, .. } => code.as_str(),
            Self::BudgetExhausted { code, .. } => code.as_str(),
            Self::Unauthorized { code, .. } => code.as_str(),
            Self::RequestIdConflict { code, .. } => code.as_str(),
            Self::InvalidInput(_) => "invalid_input",
            Self::NotFound(_) => "not_found",
            Self::CoreUnavailable(_) => "core_unavailable",
        }
    }

    /// `Retry-After` delay in seconds when rate limited.
    pub const fn retry_after_seconds(&self) -> Option<u64> {
        match self {
            Self::RateLimited {
                retry_after_seconds,
                ..
            } => Some(*retry_after_seconds),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Outbound port & reqwest HTTP client
// ---------------------------------------------------------------------------

/// Key identifier record returned by `GET /rox/accounts/:accountId/keys` for
/// pre-admission ownership checks.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountKeyIdentifier {
    pub id: String,
    #[serde(default)]
    pub external_key_id: Option<String>,
}

/// Outbound port for OmniRoute Core usage reporting and pre-call reservation/settlement.
#[async_trait]
pub trait InferenceUsageBackend: Send + Sync {
    async fn get_account_usage(
        &self,
        account_id: Uuid,
        filter: &UsageFilter,
    ) -> Result<CoreAccountUsageReport, InferenceUsageError>;

    async fn list_account_key_identifiers(
        &self,
        account_id: Uuid,
    ) -> Result<Vec<AccountKeyIdentifier>, InferenceAdmissionError>;

    async fn reserve_inference(
        &self,
        req: &ReserveInferenceRequest,
    ) -> Result<InferenceReserveAdmission, InferenceAdmissionError>;

    async fn settle_inference(
        &self,
        req: &SettleInferenceRequest,
    ) -> Result<InferenceSettleOutcome, InferenceAdmissionError>;

    async fn release_inference(
        &self,
        req: &ReleaseInferenceRequest,
    ) -> Result<InferenceSettleOutcome, InferenceAdmissionError>;
}

/// HTTP client implementing [`InferenceUsageBackend`] against OmniRoute Core (`rox-api.ts`).
#[derive(Clone)]
pub struct OmniRouteUsageClient {
    config: OmniRouteUsageConfig,
    http: reqwest::Client,
}

impl fmt::Debug for OmniRouteUsageClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OmniRouteUsageClient")
            .field("config", &self.config)
            .finish()
    }
}

impl OmniRouteUsageClient {
    /// Construct a bounded HTTP client with redirects disabled.
    pub fn new(config: OmniRouteUsageConfig) -> Result<Self, InferenceUsageError> {
        let http = reqwest::Client::builder()
            .timeout(config.core.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|err| InferenceUsageError::UpstreamUnavailable(err.to_string()))?;

        Ok(Self { config, http })
    }

    /// Construct a client from `ROX_OMNIROUTE_CORE_URL` and `ROX_OMNIROUTE_CORE_TOKEN`.
    pub fn from_env() -> Result<Option<Self>, InferenceUsageError> {
        match OmniRouteUsageConfig::from_env() {
            Some(cfg) => Ok(Some(Self::new(cfg)?)),
            None => Ok(None),
        }
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.config.core.base_url, path)
    }

    fn with_auth(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let token = self.config.bearer_token();
        if token.is_empty() {
            builder
        } else {
            builder.bearer_auth(token)
        }
    }
}

#[derive(Deserialize)]
struct CoreErrorEnvelope {
    error: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreAccountKeysEnvelope {
    #[serde(default)]
    keys: Vec<AccountKeyIdentifier>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CoreReserveDecisionEnvelope {
    #[serde(default)]
    admitted: bool,
    #[serde(default)]
    http_status: Option<u16>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    retry_after_seconds: Option<u64>,
    #[serde(default)]
    idempotent_replay: bool,
    #[serde(default)]
    reservation: Option<InferenceReservation>,
    #[serde(default)]
    remaining_account_micro_usd: Option<u64>,
    #[serde(default)]
    error: Option<String>,
}

fn extract_retry_after_seconds(
    headers: &reqwest::header::HeaderMap,
    body_fallback: Option<u64>,
) -> u64 {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .or(body_fallback)
        .unwrap_or(1)
        .max(1)
}

fn map_usage_http_error(status: reqwest::StatusCode, message: String) -> InferenceUsageError {
    match status {
        reqwest::StatusCode::BAD_REQUEST => InferenceUsageError::InvalidFilter(message),
        reqwest::StatusCode::UNAUTHORIZED => InferenceUsageError::UpstreamUnauthorized(message),
        reqwest::StatusCode::FORBIDDEN => InferenceUsageError::Forbidden(message),
        reqwest::StatusCode::NOT_FOUND => InferenceUsageError::NotFound(message),
        _ => InferenceUsageError::UpstreamUnavailable(message),
    }
}

fn map_reserve_http_response(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    body: &str,
) -> Result<InferenceReserveAdmission, InferenceAdmissionError> {
    let parsed = serde_json::from_str::<CoreReserveDecisionEnvelope>(body).ok();
    let reason_text = parsed
        .as_ref()
        .and_then(|p| p.reason.clone())
        .filter(|s| !s.trim().is_empty());
    let message = parsed
        .as_ref()
        .and_then(|p| p.message.clone().or_else(|| p.error.clone()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));

    match status {
        reqwest::StatusCode::OK => {
            let envelope = parsed.ok_or_else(|| {
                InferenceAdmissionError::CoreUnavailable(
                    "malformed OmniRoute Core reserve JSON response".to_owned(),
                )
            })?;
            if !envelope.admitted {
                // Fail-closed: HTTP 200 without admitted=true is never treated as admitted.
                return Err(InferenceAdmissionError::CoreUnavailable(
                    "Core returned 200 without admitted=true".to_owned(),
                ));
            }
            Ok(InferenceReserveAdmission {
                admitted: true,
                http_status: envelope.http_status.unwrap_or(200),
                reason: envelope.reason.unwrap_or_else(|| "admitted".to_owned()),
                idempotent_replay: envelope.idempotent_replay,
                reservation: envelope.reservation,
                remaining_account_micro_usd: envelope.remaining_account_micro_usd,
            })
        }
        reqwest::StatusCode::TOO_MANY_REQUESTS => {
            let retry_after_seconds = extract_retry_after_seconds(
                headers,
                parsed.as_ref().and_then(|p| p.retry_after_seconds),
            );
            Err(InferenceAdmissionError::RateLimited {
                retry_after_seconds,
                message,
            })
        }
        reqwest::StatusCode::FORBIDDEN => Err(InferenceAdmissionError::ModelOrRouteForbidden {
            code: reason_text.unwrap_or_else(|| "forbidden".to_owned()),
            message,
        }),
        reqwest::StatusCode::PAYMENT_REQUIRED => {
            let code = match reason_text.as_deref() {
                Some(
                    known @ ("key_budget_exhausted"
                    | "paid_access_not_configured"
                    | "operator_budget_cap_reached"
                    | "budget_exhausted"),
                ) => known.to_owned(),
                _ => "budget_exhausted".to_owned(),
            };
            Err(InferenceAdmissionError::BudgetExhausted {
                code,
                // Explicitly forbid automated retry of a paid inference request on 402.
                retryable: false,
                remaining_micro_usd: parsed.as_ref().and_then(|p| p.remaining_account_micro_usd),
                message,
            })
        }
        reqwest::StatusCode::UNAUTHORIZED => Err(InferenceAdmissionError::Unauthorized {
            code: reason_text.unwrap_or_else(|| "unauthorized".to_owned()),
            message,
        }),
        reqwest::StatusCode::CONFLICT => Err(InferenceAdmissionError::RequestIdConflict {
            code: reason_text.unwrap_or_else(|| "request_id_conflict".to_owned()),
            message,
        }),
        reqwest::StatusCode::BAD_REQUEST => Err(InferenceAdmissionError::InvalidInput(message)),
        _ => Err(InferenceAdmissionError::CoreUnavailable(message)),
    }
}

fn map_settle_http_error(status: reqwest::StatusCode, body: &str) -> InferenceAdmissionError {
    let message = serde_json::from_str::<CoreErrorEnvelope>(body)
        .map(|env| env.error)
        .unwrap_or_else(|_| format!("HTTP {}", status.as_u16()));
    match status {
        reqwest::StatusCode::BAD_REQUEST => InferenceAdmissionError::InvalidInput(message),
        reqwest::StatusCode::NOT_FOUND => InferenceAdmissionError::NotFound(message),
        reqwest::StatusCode::UNAUTHORIZED => InferenceAdmissionError::Unauthorized {
            code: "unauthorized".to_owned(),
            message,
        },
        reqwest::StatusCode::CONFLICT => InferenceAdmissionError::RequestIdConflict {
            code: "conflict".to_owned(),
            message,
        },
        _ => InferenceAdmissionError::CoreUnavailable(message),
    }
}

#[async_trait]
impl InferenceUsageBackend for OmniRouteUsageClient {
    async fn get_account_usage(
        &self,
        account_id: Uuid,
        filter: &UsageFilter,
    ) -> Result<CoreAccountUsageReport, InferenceUsageError> {
        let mut query: Vec<(&str, String)> = vec![
            ("issuer", self.config.core.issuer.clone()),
            ("granularity", filter.granularity.as_query_str().to_owned()),
            (
                "modelSelection",
                filter.model_selection.as_query_str().to_owned(),
            ),
        ];
        if let Some(from) = &filter.from {
            query.push(("from", from.trim().to_owned()));
        }
        if let Some(to) = &filter.to {
            query.push(("to", to.trim().to_owned()));
        }
        if let Some(key_id) = &filter.key_id {
            query.push(("keyId", key_id.trim().to_owned()));
        }
        if let Some(model) = &filter.model {
            query.push(("model", model.trim().to_owned()));
        }

        let response = self
            .with_auth(
                self.http
                    .get(self.endpoint(&format!("/rox/accounts/{account_id}/usage")))
                    .query(&query),
            )
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    InferenceUsageError::UpstreamTimeout
                } else {
                    InferenceUsageError::UpstreamUnavailable(err.to_string())
                }
            })?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| InferenceUsageError::UpstreamUnavailable(err.to_string()))?;

        if status.is_success() {
            return serde_json::from_str::<CoreAccountUsageReport>(&body).map_err(|err| {
                InferenceUsageError::UpstreamUnavailable(format!(
                    "malformed OmniRoute Core usage JSON: {err}"
                ))
            });
        }

        let message = serde_json::from_str::<CoreErrorEnvelope>(&body)
            .map(|envelope| envelope.error)
            .unwrap_or_else(|_| format!("HTTP {}", status.as_u16()));
        Err(map_usage_http_error(status, message))
    }

    async fn list_account_key_identifiers(
        &self,
        account_id: Uuid,
    ) -> Result<Vec<AccountKeyIdentifier>, InferenceAdmissionError> {
        let response = self
            .with_auth(
                self.http
                    .get(self.endpoint(&format!("/rox/accounts/{account_id}/keys")))
                    .query(&[("issuer", self.config.core.issuer.as_str())]),
            )
            .send()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        if status.is_success() {
            let envelope =
                serde_json::from_str::<CoreAccountKeysEnvelope>(&body).map_err(|err| {
                    InferenceAdmissionError::CoreUnavailable(format!(
                        "malformed OmniRoute Core account keys JSON: {err}"
                    ))
                })?;
            return Ok(envelope.keys);
        }

        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }

        let message = serde_json::from_str::<CoreErrorEnvelope>(&body)
            .map(|env| env.error)
            .unwrap_or_else(|_| format!("HTTP {}", status.as_u16()));
        Err(InferenceAdmissionError::CoreUnavailable(message))
    }

    async fn reserve_inference(
        &self,
        req: &ReserveInferenceRequest,
    ) -> Result<InferenceReserveAdmission, InferenceAdmissionError> {
        let response = self
            .with_auth(
                self.http
                    .post(self.endpoint("/rox/inference/reserve"))
                    .json(req),
            )
            .send()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        let status = response.status();
        let headers = response.headers().clone();
        let body = response
            .text()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        map_reserve_http_response(status, &headers, &body)
    }

    async fn settle_inference(
        &self,
        req: &SettleInferenceRequest,
    ) -> Result<InferenceSettleOutcome, InferenceAdmissionError> {
        let response = self
            .with_auth(
                self.http
                    .post(self.endpoint("/rox/inference/settle"))
                    .json(req),
            )
            .send()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        if status.is_success() {
            return serde_json::from_str::<InferenceSettleOutcome>(&body).map_err(|err| {
                InferenceAdmissionError::CoreUnavailable(format!(
                    "malformed OmniRoute Core settle JSON: {err}"
                ))
            });
        }

        Err(map_settle_http_error(status, &body))
    }

    async fn release_inference(
        &self,
        req: &ReleaseInferenceRequest,
    ) -> Result<InferenceSettleOutcome, InferenceAdmissionError> {
        let response = self
            .with_auth(
                self.http
                    .post(self.endpoint("/rox/inference/release"))
                    .json(req),
            )
            .send()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| InferenceAdmissionError::CoreUnavailable(err.to_string()))?;

        if status.is_success() {
            return serde_json::from_str::<InferenceSettleOutcome>(&body).map_err(|err| {
                InferenceAdmissionError::CoreUnavailable(format!(
                    "malformed OmniRoute Core release JSON: {err}"
                ))
            });
        }

        Err(map_settle_http_error(status, &body))
    }
}

// ---------------------------------------------------------------------------
// Domain service
// ---------------------------------------------------------------------------

/// Domain service for owner-scoped personal inference usage and pre-call reserve/settle/release.
#[derive(Debug, Clone)]
pub struct InferenceUsageService<B> {
    backend: B,
}

impl<B> InferenceUsageService<B>
where
    B: InferenceUsageBackend,
{
    /// Construct a service backed by an [`InferenceUsageBackend`].
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    /// Fetch owner-scoped usage statistics for the authenticated account holder.
    ///
    /// Refuses delegated access (including Team owners/admins attempting to inspect a member's
    /// personal usage) and strictly validates all filter parameters.
    pub async fn get_account_usage(
        &self,
        caller: &InferenceKeyCaller,
        filter: UsageFilter,
    ) -> Result<AccountInferenceUsageReport, InferenceUsageError> {
        let account_id = caller
            .authorize_self_management()
            .map_err(InferenceUsageError::from)?;
        filter.validate()?;

        let raw = self.backend.get_account_usage(account_id, &filter).await?;
        Ok(AccountInferenceUsageReport::from(raw))
    }

    /// Export owner-scoped usage statistics in CSV or JSON without prompts, responses, or secrets.
    pub async fn export_account_usage(
        &self,
        caller: &InferenceKeyCaller,
        filter: UsageFilter,
        format: UsageExportFormat,
    ) -> Result<SafeUsageExport, InferenceUsageError> {
        let report = self.get_account_usage(caller, filter).await?;
        export_safe_usage_report(&report, format)
    }

    /// Perform caller-scoped fail-closed pre-call admission check via OmniRoute Core.
    ///
    /// Enforces personal ownership (`caller.authorize_self_management()`), binds the
    /// server-verified `account_id` onto the Core reservation request, and rejects any
    /// `external_key_id` that does not belong to `caller.account_id` with `403 Forbidden`.
    pub async fn check_admission(
        &self,
        caller: &InferenceKeyCaller,
        mut req: ReserveInferenceRequest,
    ) -> Result<InferenceReserveAdmission, InferenceAdmissionError> {
        let account_id = caller.authorize_self_management().map_err(|err| {
            InferenceAdmissionError::ModelOrRouteForbidden {
                code: "delegated_access_forbidden".to_owned(),
                message: err.to_string(),
            }
        })?;

        validate_reserve_request(&req)?;
        req.account_id = Some(account_id);

        if let Some(ext_key_id) = req
            .external_key_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let owned_keys = self
                .backend
                .list_account_key_identifiers(account_id)
                .await?;
            let is_owned = owned_keys.iter().any(|key| {
                key.id == ext_key_id || key.external_key_id.as_deref() == Some(ext_key_id)
            });
            if !is_owned {
                return Err(InferenceAdmissionError::ModelOrRouteForbidden {
                    code: "key_owner_mismatch".to_owned(),
                    message: "inference key does not belong to the authenticated account"
                        .to_owned(),
                });
            }
        }

        self.backend.reserve_inference(&req).await
    }

    /// Perform fail-closed pre-call admission & atomic micro-USD reservation via OmniRoute Core.
    pub async fn reserve_inference(
        &self,
        req: ReserveInferenceRequest,
    ) -> Result<InferenceReserveAdmission, InferenceAdmissionError> {
        validate_reserve_request(&req)?;
        self.backend.reserve_inference(&req).await
    }

    /// Finalize a reserved inference request with actual token usage & provider cost.
    pub async fn settle_inference(
        &self,
        req: SettleInferenceRequest,
    ) -> Result<InferenceSettleOutcome, InferenceAdmissionError> {
        validate_request_id(&req.request_id)?;
        self.backend.settle_inference(&req).await
    }

    /// Release an unused inference reservation on pre-work upstream failure.
    pub async fn release_inference(
        &self,
        req: ReleaseInferenceRequest,
    ) -> Result<InferenceSettleOutcome, InferenceAdmissionError> {
        validate_request_id(&req.request_id)?;
        self.backend.release_inference(&req).await
    }
}

fn validate_request_id(request_id: &str) -> Result<(), InferenceAdmissionError> {
    let trimmed = request_id.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_IDENTIFIER_LEN {
        return Err(InferenceAdmissionError::InvalidInput(
            "requestId must be 1..128 characters".to_owned(),
        ));
    }
    Ok(())
}

fn validate_reserve_request(req: &ReserveInferenceRequest) -> Result<(), InferenceAdmissionError> {
    validate_request_id(&req.request_id)?;
    if req
        .external_key_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
        && req
            .presented_key
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        return Err(InferenceAdmissionError::InvalidInput(
            "either externalKeyId or presentedKey is required".to_owned(),
        ));
    }
    if let Some(presented) = &req.presented_key {
        validate_bearer_for_inference(presented).map_err(|err| {
            InferenceAdmissionError::Unauthorized {
                code: "invalid_key_type".to_owned(),
                message: err.to_string(),
            }
        })?;
    }
    if req.model.trim().is_empty() {
        return Err(InferenceAdmissionError::InvalidInput(
            "model is required".to_owned(),
        ));
    }
    let route = req.route.trim();
    if route.is_empty() || !route.starts_with("/v1/") {
        return Err(InferenceAdmissionError::ModelOrRouteForbidden {
            code: "route_forbidden".to_owned(),
            message: format!("Route is not allowed: {route}"),
        });
    }
    if req
        .estimated_input_tokens
        .saturating_add(req.max_output_tokens)
        < 1
    {
        return Err(InferenceAdmissionError::InvalidInput(
            "estimatedInputTokens + maxOutputTokens must be >= 1".to_owned(),
        ));
    }
    if let Some(ttl) = req.ttl_seconds
        && !(1..=3600).contains(&ttl)
    {
        return Err(InferenceAdmissionError::InvalidInput(
            "ttlSeconds must be 1..3600".to_owned(),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test support & T20 / T21 tests
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) mod test_support {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use serde_json::{Value, json};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    use super::*;

    #[derive(Clone)]
    pub struct MockAccountState {
        pub paid_enabled: bool,
        pub budget_micro_usd: u64,
        pub spent_micro_usd: u64,
        pub reserved_micro_usd: u64,
        pub allowed_models: Vec<String>,
        pub allowed_routes: Vec<String>,
        pub current_period_start: String,
        pub current_period_end: String,
    }

    #[derive(Clone)]
    pub struct MockKeyState {
        pub key_id: String,
        pub account_id: String,
        pub name: String,
        pub key_prefix: String,
        pub revoked_at: Option<String>,
    }

    #[derive(Clone)]
    struct StoredReservation {
        request_id: String,
        account_id: String,
        key_id: String,
        external_key_id: String,
        model_requested: String,
        model_served: Option<String>,
        route: String,
        streaming: bool,
        estimated_input_tokens: u64,
        max_output_tokens: u64,
        reserved_micro_usd: u64,
        actual_micro_usd: Option<u64>,
        provider_cost_micro_usd: Option<u64>,
        input_tokens: Option<u64>,
        cached_tokens: Option<u64>,
        output_tokens: Option<u64>,
        reasoning_tokens: Option<u64>,
        latency_ms: Option<i64>,
        http_status: Option<u16>,
        error_code: Option<String>,
        finish_reason: Option<String>,
        state: &'static str,
        created_at: String,
    }

    #[derive(Clone)]
    struct LedgerEntry {
        account_id: String,
        request_id: String,
        charged_micro_usd: u64,
    }

    #[derive(Clone)]
    pub enum ForcedReserveResponse {
        RateLimited { retry_after: u64, message: String },
        Forbidden { reason: String, message: String },
        BudgetExhausted { message: String },
        ServiceUnavailable { message: String },
    }

    struct MockUsageCoreState {
        expected_token: String,
        accounts: HashMap<String, MockAccountState>,
        keys_by_external: HashMap<String, MockKeyState>,
        reservations: HashMap<String, StoredReservation>,
        ledger: Vec<LedgerEntry>,
        /// Flat price per 1000 tokens in micro-USD for deterministic test accounting.
        micro_usd_per_1k_tokens: u64,
        forced_reserve: Option<ForcedReserveResponse>,
        last_usage_query: Option<String>,
    }

    /// Stateful `wiremock` responder simulating OmniRoute Core's `/rox/inference/*` and
    /// `/rox/accounts/:accountId/usage` endpoints for T20 and T21 tests.
    #[derive(Clone)]
    pub struct MockUsageCoreResponder {
        state: Arc<Mutex<MockUsageCoreState>>,
    }

    impl MockUsageCoreResponder {
        pub fn new(expected_token: impl Into<String>) -> Self {
            Self {
                state: Arc::new(Mutex::new(MockUsageCoreState {
                    expected_token: expected_token.into(),
                    accounts: HashMap::new(),
                    keys_by_external: HashMap::new(),
                    reservations: HashMap::new(),
                    ledger: Vec::new(),
                    // 1_000 tokens = 4_000 micro-USD ($0.004)
                    micro_usd_per_1k_tokens: 4_000,
                    forced_reserve: None,
                    last_usage_query: None,
                })),
            }
        }

        pub fn register_account(
            &self,
            account_id: Uuid,
            paid_enabled: bool,
            budget_micro_usd: u64,
        ) {
            self.state.lock().expect("mock lock").accounts.insert(
                account_id.to_string(),
                MockAccountState {
                    paid_enabled,
                    budget_micro_usd,
                    spent_micro_usd: 0,
                    reserved_micro_usd: 0,
                    allowed_models: vec!["gpt-4.1-mini".to_owned(), "claude-sonnet-4-5".to_owned()],
                    allowed_routes: vec![
                        "/v1/chat/completions".to_owned(),
                        "/v1/responses".to_owned(),
                    ],
                    current_period_start: "2026-04-01T00:00:00Z".to_owned(),
                    current_period_end: "2026-05-01T00:00:00Z".to_owned(),
                },
            );
        }

        pub fn register_key(
            &self,
            account_id: Uuid,
            key_id: impl Into<String>,
            external_key_id: impl Into<String>,
            name: impl Into<String>,
            key_prefix: impl Into<String>,
        ) {
            let ext = external_key_id.into();
            self.state
                .lock()
                .expect("mock lock")
                .keys_by_external
                .insert(
                    ext,
                    MockKeyState {
                        key_id: key_id.into(),
                        account_id: account_id.to_string(),
                        name: name.into(),
                        key_prefix: key_prefix.into(),
                        revoked_at: None,
                    },
                );
        }

        pub fn revoke_key(&self, external_key_id: &str, revoked_at: &str) {
            if let Some(key) = self
                .state
                .lock()
                .expect("mock lock")
                .keys_by_external
                .get_mut(external_key_id)
            {
                key.revoked_at = Some(revoked_at.to_owned());
            }
        }

        /// Simulate rolling over into a new calendar month — MUST NOT auto-grant legacy
        /// `10000` or `20000` cents subsidies!
        pub fn advance_period_month(&self, account_id: Uuid, new_start: &str, new_end: &str) {
            if let Some(acct) = self
                .state
                .lock()
                .expect("mock lock")
                .accounts
                .get_mut(&account_id.to_string())
            {
                acct.current_period_start = new_start.to_owned();
                acct.current_period_end = new_end.to_owned();
                // Intentionally NEVER adds 10_000 or 20_000 cents!
            }
        }

        pub fn set_forced_reserve(&self, forced: Option<ForcedReserveResponse>) {
            self.state.lock().expect("mock lock").forced_reserve = forced;
        }

        pub fn account_snapshot(&self, account_id: Uuid) -> MockAccountState {
            self.state
                .lock()
                .expect("mock lock")
                .accounts
                .get(&account_id.to_string())
                .cloned()
                .expect("account registered")
        }

        pub fn ledger_count_for_request(&self, request_id: &str) -> usize {
            self.state
                .lock()
                .expect("mock lock")
                .ledger
                .iter()
                .filter(|entry| entry.request_id == request_id)
                .count()
        }

        pub fn last_usage_query(&self) -> Option<String> {
            self.state
                .lock()
                .expect("mock lock")
                .last_usage_query
                .clone()
        }

        pub async fn mount_on(&self, server: &MockServer) {
            Mock::given(wiremock::matchers::any())
                .respond_with(self.clone())
                .mount(server)
                .await;
        }
    }

    fn cost_for_tokens(tokens: u64, rate_per_1k: u64) -> u64 {
        if tokens == 0 || rate_per_1k == 0 {
            return 0;
        }
        let exact = (u128::from(tokens) * u128::from(rate_per_1k)).div_ceil(1_000);
        u64::try_from(exact).unwrap_or(u64::MAX)
    }

    fn reservation_json(res: &StoredReservation) -> Value {
        json!({
            "requestId": res.request_id,
            "userId": format!("usr_{}", res.account_id),
            "keyId": res.key_id,
            "externalKeyId": res.external_key_id,
            "modelRequested": res.model_requested,
            "modelServed": res.model_served,
            "route": res.route,
            "streaming": res.streaming,
            "tariffVersion": "v1",
            "estimatedInputTokens": res.estimated_input_tokens,
            "maxOutputTokens": res.max_output_tokens,
            "reservedMicroUsd": res.reserved_micro_usd,
            "actualMicroUsd": res.actual_micro_usd,
            "providerCostMicroUsd": res.provider_cost_micro_usd,
            "inputTokens": res.input_tokens,
            "cachedTokens": res.cached_tokens,
            "outputTokens": res.output_tokens,
            "reasoningTokens": res.reasoning_tokens,
            "latencyMs": res.latency_ms,
            "httpStatus": res.http_status,
            "errorCode": res.error_code,
            "finishReason": res.finish_reason,
            "fallbackFrom": null,
            "state": res.state,
            "createdAt": res.created_at,
            "expiresAt": "2026-12-31T23:59:59Z",
            "finalizedAt": if res.state == "reserved" { Value::Null } else { Value::String("2026-04-16T12:00:05Z".to_owned()) }
        })
    }

    impl Respond for MockUsageCoreResponder {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let mut state = self.state.lock().expect("mock lock");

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
                ("POST", ["rox", "inference", "reserve"]) => {
                    if let Some(forced) = state.forced_reserve.clone() {
                        return match forced {
                            ForcedReserveResponse::RateLimited {
                                retry_after,
                                message,
                            } => ResponseTemplate::new(429)
                                .insert_header("retry-after", retry_after.to_string())
                                .set_body_json(json!({
                                    "admitted": false,
                                    "httpStatus": 429,
                                    "reason": "account_rpm_limit",
                                    "message": message,
                                    "retryAfterSeconds": retry_after,
                                })),
                            ForcedReserveResponse::Forbidden { reason, message } => {
                                ResponseTemplate::new(403).set_body_json(json!({
                                    "admitted": false,
                                    "httpStatus": 403,
                                    "reason": reason,
                                    "message": message,
                                }))
                            }
                            ForcedReserveResponse::BudgetExhausted { message } => {
                                ResponseTemplate::new(402).set_body_json(json!({
                                    "admitted": false,
                                    "httpStatus": 402,
                                    "reason": "budget_exhausted",
                                    "message": message,
                                    "remainingAccountMicroUsd": 0,
                                }))
                            }
                            ForcedReserveResponse::ServiceUnavailable { message } => {
                                ResponseTemplate::new(503)
                                    .set_body_json(json!({ "error": message }))
                            }
                        };
                    }

                    let request_id = body["requestId"].as_str().unwrap_or_default().to_owned();
                    let ext_key_id = body["externalKeyId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned();
                    let model = body["model"].as_str().unwrap_or_default().to_owned();
                    let route = body["route"].as_str().unwrap_or_default().to_owned();
                    let est_in = body["estimatedInputTokens"].as_u64().unwrap_or(0);
                    let max_out = body["maxOutputTokens"].as_u64().unwrap_or(0);
                    let streaming = body["streaming"].as_bool().unwrap_or(false);

                    let Some(key) = state.keys_by_external.get(&ext_key_id).cloned() else {
                        return ResponseTemplate::new(401).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 401,
                            "reason": "unknown_key",
                            "message": "Unknown inference API key",
                        }));
                    };
                    if let Some(expected_account_id) = body["accountId"].as_str()
                        && key.account_id != expected_account_id
                    {
                        return ResponseTemplate::new(403).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 403,
                            "reason": "key_owner_mismatch",
                            "message": "Inference key does not belong to the authenticated account",
                        }));
                    }
                    if key.revoked_at.is_some() {
                        return ResponseTemplate::new(401).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 401,
                            "reason": "revoked_key",
                            "message": "API key has been revoked",
                        }));
                    }

                    let rate = state.micro_usd_per_1k_tokens;
                    let reserve_micro_usd = cost_for_tokens(est_in.saturating_add(max_out), rate);

                    let Some(acct) = state.accounts.get_mut(&key.account_id) else {
                        return ResponseTemplate::new(403).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 403,
                            "reason": "user_not_allowed",
                            "message": "Account not found",
                        }));
                    };

                    if !acct.paid_enabled {
                        return ResponseTemplate::new(402).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 402,
                            "reason": "paid_access_not_configured",
                            "message": ROX_PAID_NOT_CONFIGURED_MESSAGE,
                            "remainingAccountMicroUsd": 0,
                        }));
                    }

                    if !acct.allowed_routes.iter().any(|r| r == &route) {
                        return ResponseTemplate::new(403).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 403,
                            "reason": "route_forbidden",
                            "message": format!("Route is not allowed: {route}"),
                        }));
                    }

                    if !acct.allowed_models.iter().any(|m| m == &model) {
                        return ResponseTemplate::new(403).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 403,
                            "reason": "model_forbidden",
                            "message": format!("Model is not allowed: {model}"),
                        }));
                    }

                    let remaining = acct
                        .budget_micro_usd
                        .saturating_sub(acct.spent_micro_usd)
                        .saturating_sub(acct.reserved_micro_usd);
                    if reserve_micro_usd > remaining {
                        return ResponseTemplate::new(402).set_body_json(json!({
                            "admitted": false,
                            "httpStatus": 402,
                            "reason": "budget_exhausted",
                            "message": "Account inference budget exhausted",
                            "remainingAccountMicroUsd": remaining,
                        }));
                    }

                    acct.reserved_micro_usd =
                        acct.reserved_micro_usd.saturating_add(reserve_micro_usd);
                    let remaining_after = acct
                        .budget_micro_usd
                        .saturating_sub(acct.spent_micro_usd)
                        .saturating_sub(acct.reserved_micro_usd);

                    let stored = StoredReservation {
                        request_id: request_id.clone(),
                        account_id: key.account_id.clone(),
                        key_id: key.key_id.clone(),
                        external_key_id: ext_key_id,
                        model_requested: model,
                        model_served: None,
                        route,
                        streaming,
                        estimated_input_tokens: est_in,
                        max_output_tokens: max_out,
                        reserved_micro_usd: reserve_micro_usd,
                        actual_micro_usd: None,
                        provider_cost_micro_usd: None,
                        input_tokens: None,
                        cached_tokens: None,
                        output_tokens: None,
                        reasoning_tokens: None,
                        latency_ms: None,
                        http_status: None,
                        error_code: None,
                        finish_reason: None,
                        state: "reserved",
                        created_at: "2026-04-16T12:00:00Z".to_owned(),
                    };
                    let res_json = reservation_json(&stored);
                    state.reservations.insert(request_id, stored);

                    ResponseTemplate::new(200).set_body_json(json!({
                        "admitted": true,
                        "httpStatus": 200,
                        "reason": "admitted",
                        "idempotentReplay": false,
                        "reservation": res_json,
                        "remainingAccountMicroUsd": remaining_after,
                    }))
                }
                ("POST", ["rox", "inference", "settle"]) => {
                    let request_id = body["requestId"].as_str().unwrap_or_default().to_owned();
                    let rate = state.micro_usd_per_1k_tokens;
                    let Some(existing) = state.reservations.get(&request_id).cloned() else {
                        return ResponseTemplate::new(404)
                            .set_body_json(json!({ "error": "Inference reservation not found" }));
                    };

                    if existing.state != "reserved" {
                        let remaining = state
                            .accounts
                            .get(&existing.account_id)
                            .map(|a| {
                                a.budget_micro_usd
                                    .saturating_sub(a.spent_micro_usd)
                                    .saturating_sub(a.reserved_micro_usd)
                            })
                            .unwrap_or(0);
                        let actual = existing.actual_micro_usd.unwrap_or(0);
                        return ResponseTemplate::new(200).set_body_json(json!({
                            "requestId": request_id,
                            "status": "duplicate",
                            "chargedMicroUsd": actual,
                            "releasedMicroUsd": existing.reserved_micro_usd.saturating_sub(actual),
                            "providerCostMicroUsd": existing.provider_cost_micro_usd,
                            "remainingAccountMicroUsd": remaining,
                            "tariffVersion": "v1",
                            "reservation": reservation_json(&existing),
                        }));
                    }

                    let input_tokens = body["inputTokens"].as_u64().unwrap_or(0);
                    let cached_tokens = body["cachedTokens"].as_u64().unwrap_or(0);
                    let output_tokens = body["outputTokens"].as_u64().unwrap_or(0);
                    let reasoning_tokens = body["reasoningTokens"].as_u64().unwrap_or(0);
                    let total_tokens = input_tokens
                        .saturating_add(cached_tokens)
                        .saturating_add(output_tokens)
                        .saturating_add(reasoning_tokens);
                    let charged = cost_for_tokens(total_tokens, rate);
                    let released = existing.reserved_micro_usd.saturating_sub(charged);
                    let provider_cost = body["providerCostMicroUsd"].as_u64();
                    let disconnected = body["disconnected"].as_bool().unwrap_or(false);
                    let latency_ms = body["latencyMs"].as_i64();
                    let http_status = body["httpStatus"]
                        .as_u64()
                        .and_then(|v| u16::try_from(v).ok())
                        .unwrap_or(if disconnected { 499 } else { 200 });

                    let remaining = {
                        let acct = state
                            .accounts
                            .get_mut(&existing.account_id)
                            .expect("account");
                        acct.reserved_micro_usd = acct
                            .reserved_micro_usd
                            .saturating_sub(existing.reserved_micro_usd);
                        acct.spent_micro_usd = acct.spent_micro_usd.saturating_add(charged);
                        acct.budget_micro_usd
                            .saturating_sub(acct.spent_micro_usd)
                            .saturating_sub(acct.reserved_micro_usd)
                    };

                    let mut updated = existing;
                    updated.model_served = body["modelServed"]
                        .as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| Some(updated.model_requested.clone()));
                    updated.actual_micro_usd = Some(charged);
                    updated.provider_cost_micro_usd = provider_cost;
                    updated.input_tokens = Some(input_tokens);
                    updated.cached_tokens = Some(cached_tokens);
                    updated.output_tokens = Some(output_tokens);
                    updated.reasoning_tokens = Some(reasoning_tokens);
                    updated.latency_ms = latency_ms;
                    updated.http_status = Some(http_status);
                    updated.error_code = body["errorCode"].as_str().map(ToOwned::to_owned);
                    updated.finish_reason = body["finishReason"]
                        .as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| disconnected.then(|| "client_disconnect".to_owned()));
                    updated.state = "settled";

                    let res_json = reservation_json(&updated);
                    let ledger_entry = LedgerEntry {
                        account_id: updated.account_id.clone(),
                        request_id: request_id.clone(),
                        charged_micro_usd: charged,
                    };
                    state.reservations.insert(request_id.clone(), updated);
                    state.ledger.push(ledger_entry);

                    ResponseTemplate::new(200).set_body_json(json!({
                        "requestId": request_id,
                        "status": "settled",
                        "chargedMicroUsd": charged,
                        "releasedMicroUsd": released,
                        "providerCostMicroUsd": provider_cost,
                        "remainingAccountMicroUsd": remaining,
                        "tariffVersion": "v1",
                        "reservation": res_json,
                    }))
                }
                ("POST", ["rox", "inference", "release"]) => {
                    let request_id = body["requestId"].as_str().unwrap_or_default().to_owned();
                    let Some(existing) = state.reservations.get(&request_id).cloned() else {
                        return ResponseTemplate::new(404)
                            .set_body_json(json!({ "error": "Inference reservation not found" }));
                    };
                    let remaining = {
                        let acct = state
                            .accounts
                            .get_mut(&existing.account_id)
                            .expect("account");
                        if existing.state == "reserved" {
                            acct.reserved_micro_usd = acct
                                .reserved_micro_usd
                                .saturating_sub(existing.reserved_micro_usd);
                        }
                        acct.budget_micro_usd
                            .saturating_sub(acct.spent_micro_usd)
                            .saturating_sub(acct.reserved_micro_usd)
                    };
                    let mut updated = existing;
                    let released = updated.reserved_micro_usd;
                    updated.state = "released";
                    updated.actual_micro_usd = Some(0);
                    updated.http_status = body["httpStatus"]
                        .as_u64()
                        .and_then(|v| u16::try_from(v).ok())
                        .or(Some(502));
                    updated.error_code = body["errorCode"]
                        .as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| Some("upstream_error".to_owned()));
                    let res_json = reservation_json(&updated);
                    state.reservations.insert(request_id.clone(), updated);

                    ResponseTemplate::new(200).set_body_json(json!({
                        "requestId": request_id,
                        "status": "released",
                        "chargedMicroUsd": 0,
                        "releasedMicroUsd": released,
                        "providerCostMicroUsd": null,
                        "remainingAccountMicroUsd": remaining,
                        "tariffVersion": "v1",
                        "reservation": res_json,
                    }))
                }
                ("GET", ["rox", "accounts", account_id, "keys"]) => {
                    let keys: Vec<Value> = state
                        .keys_by_external
                        .iter()
                        .filter(|(_, key)| key.account_id == *account_id)
                        .map(|(ext_key_id, key)| {
                            json!({
                                "id": key.key_id,
                                "externalKeyId": ext_key_id,
                            })
                        })
                        .collect();
                    ResponseTemplate::new(200).set_body_json(json!({ "keys": keys }))
                }
                ("GET", ["rox", "accounts", account_id, "usage"]) => {
                    state.last_usage_query = request.url.query().map(ToOwned::to_owned);
                    let query_map: HashMap<String, String> = request
                        .url
                        .query_pairs()
                        .map(|(k, v)| (k.into_owned(), v.into_owned()))
                        .collect();
                    let granularity = query_map
                        .get("granularity")
                        .map(String::as_str)
                        .unwrap_or("day");
                    let filter_key_id = query_map.get("keyId").map(String::as_str);
                    let filter_model = query_map.get("model").map(String::as_str);

                    let Some(acct) = state.accounts.get(*account_id) else {
                        return ResponseTemplate::new(404)
                            .set_body_json(json!({ "error": "Rox account not found" }));
                    };

                    let keys_by_id: HashMap<&str, &MockKeyState> = state
                        .keys_by_external
                        .values()
                        .filter(|k| k.account_id == *account_id)
                        .map(|k| (k.key_id.as_str(), k))
                        .collect();

                    let mut rows = Vec::new();
                    let mut by_key_map: BTreeMap<String, Value> = BTreeMap::new();

                    for res in state
                        .reservations
                        .values()
                        .filter(|r| r.account_id == *account_id && r.state == "settled")
                    {
                        if let Some(kid) = filter_key_id
                            && res.key_id != kid
                        {
                            continue;
                        }
                        let model = res.model_served.as_deref().unwrap_or(&res.model_requested);
                        if let Some(m) = filter_model
                            && model != m
                        {
                            continue;
                        }
                        let key = keys_by_id.get(res.key_id.as_str());
                        let key_name = key.map(|k| k.name.as_str()).unwrap_or("key");
                        let key_prefix = key.map(|k| k.key_prefix.as_str()).unwrap_or("ROX_");
                        let key_revoked_at = key.and_then(|k| k.revoked_at.clone());
                        let is_error = res.http_status.is_some_and(|s| s >= 400);
                        let charged = res.actual_micro_usd.unwrap_or(0);
                        let period = if granularity == "hour" {
                            "2026-04-16T12:00:00Z"
                        } else {
                            "2026-04-16"
                        };

                        rows.push(json!({
                            "period": period,
                            "day": "2026-04-16",
                            "keyId": res.key_id,
                            "keyName": key_name,
                            "keyPrefix": key_prefix,
                            "keyRevokedAt": key_revoked_at,
                            "model": model,
                            "requests": 1,
                            "successRequests": if is_error { 0 } else { 1 },
                            "errorRequests": if is_error { 1 } else { 0 },
                            "clientErrorRequests": if res.http_status.is_some_and(|s| (400..500).contains(&s)) { 1 } else { 0 },
                            "serverErrorRequests": if res.http_status.is_some_and(|s| s >= 500) { 1 } else { 0 },
                            "inputTokens": res.input_tokens.unwrap_or(0),
                            "cachedTokens": res.cached_tokens.unwrap_or(0),
                            "outputTokens": res.output_tokens.unwrap_or(0),
                            "reasoningTokens": res.reasoning_tokens.unwrap_or(0),
                            "spentMicroUsd": charged,
                            "spentUsd": (charged as f64) / 1_000_000.0,
                            "unpricedRequests": 0,
                            "medianLatencyMs": res.latency_ms,
                            "p95LatencyMs": res.latency_ms,
                        }));

                        let entry = by_key_map.entry(res.key_id.clone()).or_insert_with(|| {
                            json!({
                                "keyId": res.key_id,
                                "keyName": key_name,
                                "keyPrefix": key_prefix,
                                "keyRevokedAt": key_revoked_at,
                                "requests": 0u64,
                                "errorRequests": 0u64,
                                "inputTokens": 0u64,
                                "cachedTokens": 0u64,
                                "outputTokens": 0u64,
                                "reasoningTokens": 0u64,
                                "spentMicroUsd": 0u64,
                                "providerCostMicroUsd": Value::Null,
                            })
                        });
                        entry["requests"] = json!(entry["requests"].as_u64().unwrap_or(0) + 1);
                        if is_error {
                            entry["errorRequests"] =
                                json!(entry["errorRequests"].as_u64().unwrap_or(0) + 1);
                        }
                        entry["inputTokens"] = json!(
                            entry["inputTokens"].as_u64().unwrap_or(0)
                                + res.input_tokens.unwrap_or(0)
                        );
                        entry["cachedTokens"] = json!(
                            entry["cachedTokens"].as_u64().unwrap_or(0)
                                + res.cached_tokens.unwrap_or(0)
                        );
                        entry["outputTokens"] = json!(
                            entry["outputTokens"].as_u64().unwrap_or(0)
                                + res.output_tokens.unwrap_or(0)
                        );
                        entry["reasoningTokens"] = json!(
                            entry["reasoningTokens"].as_u64().unwrap_or(0)
                                + res.reasoning_tokens.unwrap_or(0)
                        );
                        entry["spentMicroUsd"] =
                            json!(entry["spentMicroUsd"].as_u64().unwrap_or(0) + charged);
                        if let Some(pc) = res.provider_cost_micro_usd {
                            let prev = entry["providerCostMicroUsd"].as_u64().unwrap_or(0);
                            entry["providerCostMicroUsd"] = json!(prev + pc);
                        }
                    }

                    let ledger_spent: u64 = state
                        .ledger
                        .iter()
                        .filter(|e| e.account_id == *account_id)
                        .map(|e| e.charged_micro_usd)
                        .sum();
                    let remaining = acct
                        .budget_micro_usd
                        .saturating_sub(acct.spent_micro_usd)
                        .saturating_sub(acct.reserved_micro_usd);
                    let status_label = if acct.paid_enabled {
                        ROX_PAID_ACTIVE_MESSAGE
                    } else {
                        ROX_PAID_NOT_CONFIGURED_MESSAGE
                    };

                    ResponseTemplate::new(200).set_body_json(json!({
                        "managedUserId": format!("usr_{account_id}"),
                        "updatedAt": "2026-04-16T12:05:00Z",
                        "period": {
                            "from": query_map.get("from").cloned().unwrap_or_else(|| acct.current_period_start.clone()),
                            "to": query_map.get("to").cloned().unwrap_or_else(|| acct.current_period_end.clone()),
                            "timezone": "UTC",
                            "granularity": granularity,
                        },
                        "currency": "USD",
                        "estimatedLagSeconds": 0,
                        "paidEnabled": acct.paid_enabled,
                        "statusLabel": status_label,
                        "budgetMicroUsd": acct.budget_micro_usd,
                        "spentMicroUsd": acct.spent_micro_usd,
                        "reservedMicroUsd": acct.reserved_micro_usd,
                        "remainingMicroUsd": remaining,
                        "ledgerSpentMicroUsd": ledger_spent,
                        "ledgerReconciled": acct.spent_micro_usd == ledger_spent,
                        "rows": rows,
                        "byKeyTotals": by_key_map.into_values().collect::<Vec<Value>>(),
                        "excludedInvalidTimestamps": 0,
                    }))
                }
                _ => ResponseTemplate::new(404).set_body_json(
                    json!({ "error": format!("unhandled mock route: {method} {path}") }),
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use wiremock::MockServer;

    use crate::service::inference_keys::CallerActorKind;

    use super::test_support::{ForcedReserveResponse, MockUsageCoreResponder};
    use super::*;

    const TEST_CORE_TOKEN: &str = "core-usage-test-token";

    async fn setup_service() -> (
        InferenceUsageService<OmniRouteUsageClient>,
        MockUsageCoreResponder,
        MockServer,
    ) {
        let server = MockServer::start().await;
        let mock = MockUsageCoreResponder::new(TEST_CORE_TOKEN);
        mock.mount_on(&server).await;

        let client =
            OmniRouteUsageClient::new(OmniRouteUsageConfig::new(server.uri(), TEST_CORE_TOKEN))
                .expect("usage client");
        (InferenceUsageService::new(client), mock, server)
    }

    #[tokio::test]
    async fn t20_two_keys_racing_for_last_budget_never_overspend_and_return_non_retryable_402() {
        let (service, mock, _server) = setup_service().await;
        let account_id = Uuid::now_v7();
        // Remaining budget is 5_000 micro-USD; each call reserves 4_000 micro-USD (1_000 tokens).
        mock.register_account(account_id, true, 5_000);
        mock.register_key(account_id, "key-1", "ext-key-1", "Laptop", "ROX_lap1");
        mock.register_key(account_id, "key-2", "ext-key-2", "CLI", "ROX_cli2");

        let req_1 = ReserveInferenceRequest {
            request_id: "req-t20-race-1".to_owned(),
            account_id: None,
            external_key_id: Some("ext-key-1".to_owned()),
            presented_key: None,
            model: "gpt-4.1-mini".to_owned(),
            route: "/v1/chat/completions".to_owned(),
            estimated_input_tokens: 600,
            max_output_tokens: 400,
            streaming: Some(false),
            ttl_seconds: Some(120),
        };
        let req_2 = ReserveInferenceRequest {
            request_id: "req-t20-race-2".to_owned(),
            account_id: None,
            external_key_id: Some("ext-key-2".to_owned()),
            presented_key: None,
            model: "gpt-4.1-mini".to_owned(),
            route: "/v1/chat/completions".to_owned(),
            estimated_input_tokens: 600,
            max_output_tokens: 400,
            streaming: Some(false),
            ttl_seconds: Some(120),
        };

        let (res_1, res_2) = tokio::join!(
            service.reserve_inference(req_1),
            service.reserve_inference(req_2),
        );

        let (winner, loser) = match (res_1, res_2) {
            (Ok(admitted), Err(err)) | (Err(err), Ok(admitted)) => (admitted, err),
            (Ok(_), Ok(_)) => panic!("both keys succeeded and overspent the last budget!"),
            (Err(e1), Err(e2)) => panic!("expected exactly one winner, got errors: {e1:?}, {e2:?}"),
        };

        assert!(winner.admitted);
        assert_eq!(winner.http_status, 200);
        assert_eq!(winner.remaining_account_micro_usd, Some(1_000));

        match &loser {
            InferenceAdmissionError::BudgetExhausted {
                code,
                retryable,
                remaining_micro_usd,
                ..
            } => {
                assert_eq!(code, "budget_exhausted");
                assert!(!*retryable, "402 budget_exhausted must never auto-retry");
                assert_eq!(*remaining_micro_usd, Some(1_000));
            }
            other => panic!("expected non-retryable 402 BudgetExhausted, got {other:?}"),
        }
        assert!(!loser.is_retryable());

        // Account balance must remain strictly non-negative.
        let snap = mock.account_snapshot(account_id);
        assert_eq!(snap.reserved_micro_usd, 4_000);
        assert!(snap.budget_micro_usd >= snap.spent_micro_usd + snap.reserved_micro_usd);
    }

    #[tokio::test]
    async fn t21_stream_disconnect_idempotent_request_id_retry_and_no_monthly_auto_grant() {
        let (service, mock, _server) = setup_service().await;
        let account_id = Uuid::now_v7();
        let initial_budget = 20_000;
        mock.register_account(account_id, true, initial_budget);
        mock.register_key(account_id, "key-a", "ext-key-a", "Primary", "ROX_pri1");
        mock.register_key(account_id, "key-b", "ext-key-b", "Worker", "ROX_wrk2");

        // 1. Streaming request reserves 4_000 micro-USD, then client disconnects mid-stream.
        let reserved = service
            .reserve_inference(ReserveInferenceRequest {
                request_id: "req-t21-stream-1".to_owned(),
                account_id: None,
                external_key_id: Some("ext-key-a".to_owned()),
                presented_key: None,
                model: "gpt-4.1-mini".to_owned(),
                route: "/v1/responses".to_owned(),
                estimated_input_tokens: 500,
                max_output_tokens: 500,
                streaming: Some(true),
                ttl_seconds: Some(300),
            })
            .await
            .expect("reserve stream");
        assert!(reserved.admitted);

        let settle_req = SettleInferenceRequest {
            request_id: "req-t21-stream-1".to_owned(),
            model_served: Some("gpt-4.1-mini".to_owned()),
            provider: Some("openai".to_owned()),
            input_tokens: Some(400),
            cached_tokens: Some(0),
            output_tokens: Some(100),
            reasoning_tokens: Some(0),
            latency_ms: Some(185),
            http_status: Some(499),
            error_code: Some("client_disconnect".to_owned()),
            finish_reason: Some("client_disconnect".to_owned()),
            disconnected: Some(true),
            fallback_from: None,
            provider_cost_micro_usd: Some(1_200),
            unknown_cost: Some(false),
        };
        let first_settle = service
            .settle_inference(settle_req.clone())
            .await
            .expect("settle disconnected stream");
        assert_eq!(first_settle.status, InferenceSettleStatus::Settled);
        assert_eq!(first_settle.charged_micro_usd, 2_000);
        assert_eq!(first_settle.released_micro_usd, 2_000);
        assert_eq!(first_settle.provider_cost_micro_usd, Some(1_200));
        assert_eq!(first_settle.remaining_account_micro_usd, 18_000);

        // 2. Retrying settlement with the exact same request_id produces ZERO double debit.
        let replay_settle = service
            .settle_inference(settle_req)
            .await
            .expect("idempotent settle replay");
        assert_eq!(replay_settle.status, InferenceSettleStatus::Duplicate);
        assert_eq!(replay_settle.charged_micro_usd, 2_000);
        assert_eq!(replay_settle.remaining_account_micro_usd, 18_000);
        assert_eq!(mock.ledger_count_for_request("req-t21-stream-1"), 1);

        // 3. Second key executes a normal call so we can verify per-key sum == account ledger.
        service
            .reserve_inference(ReserveInferenceRequest {
                request_id: "req-t21-key-b".to_owned(),
                account_id: None,
                external_key_id: Some("ext-key-b".to_owned()),
                presented_key: None,
                model: "claude-sonnet-4-5".to_owned(),
                route: "/v1/chat/completions".to_owned(),
                estimated_input_tokens: 750,
                max_output_tokens: 250,
                streaming: Some(false),
                ttl_seconds: Some(300),
            })
            .await
            .expect("reserve key b");
        service
            .settle_inference(SettleInferenceRequest {
                request_id: "req-t21-key-b".to_owned(),
                model_served: Some("claude-sonnet-4-5".to_owned()),
                provider: Some("anthropic".to_owned()),
                input_tokens: Some(750),
                cached_tokens: Some(0),
                output_tokens: Some(250),
                reasoning_tokens: Some(0),
                latency_ms: Some(410),
                http_status: Some(200),
                provider_cost_micro_usd: Some(2_900),
                ..SettleInferenceRequest::default()
            })
            .await
            .expect("settle key b");

        // 3b. Pre-work upstream failure releases reservation cleanly with 0 charge.
        service
            .reserve_inference(ReserveInferenceRequest {
                request_id: "req-t21-release".to_owned(),
                account_id: None,
                external_key_id: Some("ext-key-a".to_owned()),
                presented_key: None,
                model: "gpt-4.1-mini".to_owned(),
                route: "/v1/chat/completions".to_owned(),
                estimated_input_tokens: 500,
                max_output_tokens: 500,
                streaming: Some(false),
                ttl_seconds: Some(120),
            })
            .await
            .expect("reserve for release");
        let released = service
            .release_inference(ReleaseInferenceRequest {
                request_id: "req-t21-release".to_owned(),
                http_status: Some(502),
                error_code: Some("upstream_error".to_owned()),
                latency_ms: Some(35),
            })
            .await
            .expect("release reservation");
        assert_eq!(released.status, InferenceSettleStatus::Released);
        assert_eq!(released.charged_micro_usd, 0);
        assert_eq!(released.released_micro_usd, 4_000);
        assert_eq!(released.remaining_account_micro_usd, 14_000);

        // 4. Rolling into a new month MUST NOT auto-grant legacy 10_000 or 20_000 cents subsidies.
        mock.advance_period_month(account_id, "2026-05-01T00:00:00Z", "2026-06-01T00:00:00Z");

        let caller = InferenceKeyCaller::account_holder(account_id);
        let report = service
            .get_account_usage(&caller, UsageFilter::default())
            .await
            .expect("usage report");

        assert_eq!(report.budget_micro_usd, initial_budget);
        assert_ne!(
            report.budget_micro_usd,
            initial_budget + 10_000 * 10_000,
            "must never auto-grant legacy 10000 cents"
        );
        assert_ne!(
            report.budget_micro_usd,
            initial_budget + 20_000 * 10_000,
            "must never auto-grant legacy 20000 cents"
        );

        // 5. Sum across by_key reconciles exactly with account charged & ledger totals.
        let sum_by_key: u64 = report.by_key.iter().map(|k| k.charged_micro_usd).sum();
        assert_eq!(sum_by_key, 6_000);
        assert_eq!(report.charged_micro_usd, sum_by_key);
        assert_eq!(report.ledger_spent_micro_usd, sum_by_key);
        assert!(report.ledger_reconciled);
        assert_eq!(report.provider_cost_micro_usd, Some(4_100));
        assert_ne!(
            report.provider_cost_micro_usd,
            Some(report.charged_micro_usd),
            "provider technical cost is tracked separately from user-charged spend"
        );
    }

    #[tokio::test]
    async fn t21_proxies_429_retry_after_403_model_forbidden_402_budget_and_503_fail_closed() {
        let (service, mock, _server) = setup_service().await;
        let account_id = Uuid::now_v7();
        mock.register_account(account_id, true, 100_000);
        mock.register_key(account_id, "key-1", "ext-key-1", "Default", "ROX_def1");

        let base_req = |request_id: &str| ReserveInferenceRequest {
            request_id: request_id.to_owned(),
            account_id: None,
            external_key_id: Some("ext-key-1".to_owned()),
            presented_key: None,
            model: "gpt-4.1-mini".to_owned(),
            route: "/v1/chat/completions".to_owned(),
            estimated_input_tokens: 200,
            max_output_tokens: 100,
            streaming: Some(false),
            ttl_seconds: Some(60),
        };

        // 1. 429 RateLimited preserves Retry-After header value.
        mock.set_forced_reserve(Some(ForcedReserveResponse::RateLimited {
            retry_after: 17,
            message: "Account RPM limit exceeded".to_owned(),
        }));
        let err_429 = service
            .reserve_inference(base_req("req-429"))
            .await
            .expect_err("expected 429");
        assert_eq!(
            err_429,
            InferenceAdmissionError::RateLimited {
                retry_after_seconds: 17,
                message: "Account RPM limit exceeded".to_owned(),
            }
        );
        assert_eq!(err_429.retry_after_seconds(), Some(17));
        assert!(err_429.is_retryable());

        // 2. 403 ModelOrRouteForbidden.
        mock.set_forced_reserve(Some(ForcedReserveResponse::Forbidden {
            reason: "model_forbidden".to_owned(),
            message: "Model is not allowed: o3-pro".to_owned(),
        }));
        let err_403 = service
            .reserve_inference(base_req("req-403"))
            .await
            .expect_err("expected 403");
        assert_eq!(
            err_403,
            InferenceAdmissionError::ModelOrRouteForbidden {
                code: "model_forbidden".to_owned(),
                message: "Model is not allowed: o3-pro".to_owned(),
            }
        );
        assert!(!err_403.is_retryable());

        // 3. 402 BudgetExhausted is explicitly non-retryable.
        mock.set_forced_reserve(Some(ForcedReserveResponse::BudgetExhausted {
            message: "Account inference budget exhausted".to_owned(),
        }));
        let err_402 = service
            .reserve_inference(base_req("req-402"))
            .await
            .expect_err("expected 402");
        assert_eq!(
            err_402,
            InferenceAdmissionError::BudgetExhausted {
                code: "budget_exhausted".to_owned(),
                retryable: false,
                remaining_micro_usd: Some(0),
                message: "Account inference budget exhausted".to_owned(),
            }
        );
        assert!(!err_402.is_retryable());

        // 4. 503 upstream failure fails closed.
        mock.set_forced_reserve(Some(ForcedReserveResponse::ServiceUnavailable {
            message: "Core overloaded".to_owned(),
        }));
        let err_503 = service
            .reserve_inference(base_req("req-503"))
            .await
            .expect_err("expected 503 fail-closed");
        assert!(matches!(
            err_503,
            InferenceAdmissionError::CoreUnavailable(_)
        ));
        assert!(!err_503.is_retryable());

        // 5. Network unavailability (closed port) fails closed and never opens paid access.
        let unreachable_client = OmniRouteUsageClient::new(
            OmniRouteUsageConfig::new("http://127.0.0.1:1", TEST_CORE_TOKEN)
                .with_timeout(Duration::from_millis(250)),
        )
        .expect("unreachable client");
        let unreachable_service = InferenceUsageService::new(unreachable_client);
        let err_net = unreachable_service
            .reserve_inference(base_req("req-net-down"))
            .await
            .expect_err("unreachable Core must fail closed");
        assert!(matches!(
            err_net,
            InferenceAdmissionError::CoreUnavailable(_)
        ));
        assert!(!err_net.is_retryable());
    }

    #[tokio::test]
    async fn t21_separates_ai_billing_from_personal_omniroute_and_preserves_revoked_key_history_without_prompts()
     {
        let account_id = Uuid::now_v7();
        let team_id = Uuid::now_v7();

        // 1. Billing domain separation: ai_billing (Premium/Team) NEVER funds PersonalOmniRouteApi.
        let built_in_team = resolve_single_payer(&PayerResolutionRequest {
            surface: RequestSurface::BuiltInRoxAi,
            account_id,
            team_id: Some(team_id),
            requested_funding_domain: None,
            ai_billing_balance_cents: Some(50_000),
        })
        .expect("team built-in AI");
        assert_eq!(built_in_team.domain, BillingDomain::BuiltInAiBilling);
        assert_eq!(
            built_in_team.payer,
            PayerTarget::AiBillingTeamSeat {
                team_id,
                member_account_id: account_id,
            }
        );
        assert_eq!(built_in_team.ledger_entries_allowed, 1);

        let personal_api = resolve_single_payer(&PayerResolutionRequest {
            surface: RequestSurface::PersonalOmniRouteGateway,
            account_id,
            // Even when the user belongs to a Team and has a large ai_billing balance,
            // personal OmniRoute API bills ONLY the personal OmniRoute account.
            team_id: Some(team_id),
            requested_funding_domain: None,
            ai_billing_balance_cents: Some(50_000),
        })
        .expect("personal OmniRoute API");
        assert_eq!(personal_api.domain, BillingDomain::PersonalOmniRouteApi);
        assert_eq!(
            personal_api.payer,
            PayerTarget::PersonalOmniRouteAccount { account_id }
        );
        assert_eq!(personal_api.ledger_entries_allowed, 1);
        assert!(!personal_api.allows_ai_billing_transfer);

        let cross_domain_err = resolve_single_payer(&PayerResolutionRequest {
            surface: RequestSurface::PersonalOmniRouteGateway,
            account_id,
            team_id: Some(team_id),
            requested_funding_domain: Some(BillingDomain::BuiltInAiBilling),
            ai_billing_balance_cents: Some(50_000),
        })
        .expect_err("ai_billing balance transfer to personal OmniRoute API must be forbidden");
        assert_eq!(
            cross_domain_err,
            BillingDomainError::CrossDomainBalanceTransferForbidden {
                surface: BillingDomain::PersonalOmniRouteApi,
                requested: BillingDomain::BuiltInAiBilling,
            }
        );

        let byok = resolve_single_payer(&PayerResolutionRequest {
            surface: RequestSurface::ExternalByok {
                provider: "openai".to_owned(),
            },
            account_id,
            team_id: Some(team_id),
            requested_funding_domain: None,
            ai_billing_balance_cents: Some(50_000),
        })
        .expect("BYOK");
        assert_eq!(byok.domain, BillingDomain::ExternalByokProvider);
        assert_eq!(byok.ledger_entries_allowed, 0);

        // Single-posting invariant rejects charging two Rox billing circuits on one request.
        assert!(validate_single_financial_posting(&[personal_api.clone(), byok]).is_ok());
        assert_eq!(
            validate_single_financial_posting(&[built_in_team, personal_api]),
            Err(BillingDomainError::MultipleFinancialPostingsForbidden { postings: 2 })
        );

        // 2. Revoked key history preservation, null latency (distinct from 0), and safe export.
        let (service, mock, _server) = setup_service().await;
        mock.register_account(account_id, true, 50_000);
        mock.register_key(account_id, "key-old", "ext-old", "Old CI", "ROX_old1");

        service
            .reserve_inference(ReserveInferenceRequest {
                request_id: "req-revoked-history-1".to_owned(),
                account_id: None,
                external_key_id: Some("ext-old".to_owned()),
                presented_key: None,
                model: "gpt-4.1-mini".to_owned(),
                route: "/v1/chat/completions".to_owned(),
                estimated_input_tokens: 500,
                max_output_tokens: 500,
                streaming: Some(false),
                ttl_seconds: Some(120),
            })
            .await
            .expect("reserve on soon-to-be-revoked key");
        service
            .settle_inference(SettleInferenceRequest {
                request_id: "req-revoked-history-1".to_owned(),
                model_served: Some("gpt-4.1-mini".to_owned()),
                input_tokens: Some(500),
                output_tokens: Some(250),
                // Missing latency -> must remain `None` (null), NEVER coerced to `Some(0)`.
                latency_ms: None,
                http_status: Some(200),
                provider_cost_micro_usd: Some(1_800),
                ..SettleInferenceRequest::default()
            })
            .await
            .expect("settle on soon-to-be-revoked key");

        // Revoke the key AFTER usage occurred.
        mock.revoke_key("ext-old", "2026-04-16T12:02:00Z");

        // Team owner attempting to view member's personal usage is strictly refused.
        let team_owner_caller =
            InferenceKeyCaller::delegated(Uuid::now_v7(), account_id, CallerActorKind::TeamOwner);
        let delegated_err = service
            .get_account_usage(&team_owner_caller, UsageFilter::default())
            .await
            .expect_err("team owner must never see member personal usage");
        assert!(matches!(
            delegated_err,
            InferenceUsageError::DelegatedAccessForbidden
        ));

        // Account holder sees personal usage with revoked key preserved & null latency intact.
        let owner_caller = InferenceKeyCaller::account_holder(account_id);
        let report = service
            .get_account_usage(&owner_caller, UsageFilter::default())
            .await
            .expect("owner usage report");
        assert_eq!(report.billing_domain, BILLING_DOMAIN_PERSONAL_OMNIROUTE_API);
        assert_eq!(report.currency, "USD");
        assert_eq!(report.timezone, "UTC");
        assert!(report.paid_access_configured);
        assert_eq!(report.totals.requests, 1);
        assert_eq!(report.totals.median_latency_ms, None);
        assert_eq!(report.totals.p95_latency_ms, None);
        assert_eq!(report.by_key.len(), 1);
        assert_eq!(report.by_key[0].key_id, "key-old");
        assert!(report.by_key[0].revoked);
        assert_eq!(
            report.by_key[0].revoked_at.as_deref(),
            Some("2026-04-16T12:02:00Z")
        );

        // Safe CSV export contains no prompts, completions, or secrets, and keeps null latency empty.
        let csv_export = service
            .export_account_usage(
                &owner_caller,
                UsageFilter::default(),
                UsageExportFormat::Csv,
            )
            .await
            .expect("safe csv export");
        assert!(csv_export.body.starts_with(SAFE_USAGE_EXPORT_CSV_HEADER));
        assert!(!csv_export.body.contains("prompt"));
        assert!(!csv_export.body.contains("completion"));
        assert!(!csv_export.body.contains("ROX_secret_"));
        assert!(
            csv_export
                .body
                .contains("key-old,Old CI,ROX_old1,true,gpt-4.1-mini")
        );
        // Trailing two columns (median_latency_ms, p95_latency_ms) must be empty, not `,0,0`.
        let data_line = csv_export.body.lines().nth(1).expect("csv data line");
        assert!(data_line.ends_with(",3000,,"));

        // Account with paid_enabled == false reports exact Russian status label.
        let unpaid_account = Uuid::now_v7();
        mock.register_account(unpaid_account, false, 0);
        let unpaid_report = service
            .get_account_usage(
                &InferenceKeyCaller::account_holder(unpaid_account),
                UsageFilter::default(),
            )
            .await
            .expect("unpaid report");
        assert!(!unpaid_report.paid_access_configured);
        assert_eq!(unpaid_report.status_label, ROX_PAID_NOT_CONFIGURED_MESSAGE);

        // Arbitrary SQL/URL injection in filter is rejected before touching Core.
        let sql_err = service
            .get_account_usage(
                &owner_caller,
                UsageFilter {
                    key_id: Some("key-1' OR 1=1--".to_owned()),
                    ..UsageFilter::default()
                },
            )
            .await
            .expect_err("SQL filter injection must be rejected");
        assert!(matches!(sql_err, InferenceUsageError::InvalidFilter(_)));
    }
}
