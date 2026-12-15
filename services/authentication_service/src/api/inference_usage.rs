//! HTTP routes for owner-scoped personal inference usage and pre-call admission checks (RX-12).
//!
//! Exposed under both `/` and `/auth` when mounted by `api.rs`:
//! - `GET /account/inference/usage` (also reachable at `GET /auth/account/inference/usage`)
//! - `POST /account/inference/admission-check` (also reachable at `POST /auth/account/inference/admission-check`)

use std::fmt;
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Query, Request, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, RETRY_AFTER, X_CONTENT_TYPE_OPTIONS,
        },
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use feature_flags_core::rox_account::RoxAccountFlags;
use rox_authorization_core::{
    models::{CredentialOrigin, RoxUserAuthentication},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, USER_API_KEY_HEADER, UserOnly, is_program_run,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::inference_keys::{AccountIdResolver, PgAccountIdResolver};
use crate::service::inference_keys::{InferenceKeyCaller, validate_app_header_not_inference_key};
use crate::service::inference_usage::{
    AccountInferenceUsageReport, InferenceAdmissionError, InferenceReserveAdmission,
    InferenceUsageBackend, InferenceUsageError, InferenceUsageService, OmniRouteUsageClient,
    ReserveInferenceRequest, UsageExportFormat, UsageFilter, UsageGranularity, UsageModelSelection,
};

/// Headers indicating delegated or Team-owner inspection of another person's personal usage.
const FORBIDDEN_DELEGATION_HEADERS: &[&str] = &[
    "x-rox-target-account-id",
    "x-rox-acting-as-account-id",
    "x-rox-team-delegation",
    "x-rox-team-owner-view",
];

/// Router state for `/account/inference/usage` and `/account/inference/admission-check`.
pub struct InferenceUsageRouterState<B, Auth> {
    pub service: Option<Arc<InferenceUsageService<B>>>,
    pub authorization_state: RoxAuthorizationState<Auth>,
    pub account_resolver: Arc<dyn AccountIdResolver>,
    pub flags_override: Option<RoxAccountFlags>,
    /// Optional pool for the owner reporting export audit (R65, R66).
    /// `None` disables audit recording without changing export behavior.
    pub reporting_db: Option<PgPool>,
}

impl<B, Auth> Clone for InferenceUsageRouterState<B, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
            account_resolver: self.account_resolver.clone(),
            flags_override: self.flags_override,
            reporting_db: self.reporting_db.clone(),
        }
    }
}

impl<B, Auth> InferenceUsageRouterState<B, Auth>
where
    B: InferenceUsageBackend,
{
    /// Construct router state with an active [`InferenceUsageService`].
    pub fn new(
        service: Arc<InferenceUsageService<B>>,
        authorization_state: RoxAuthorizationState<Auth>,
        account_resolver: Arc<dyn AccountIdResolver>,
    ) -> Self {
        Self {
            service: Some(service),
            authorization_state,
            account_resolver,
            flags_override: None,
            reporting_db: None,
        }
    }

    /// Override evaluated [`RoxAccountFlags`] (primarily for deterministic tests).
    #[must_use]
    pub fn with_flags_override(mut self, flags: RoxAccountFlags) -> Self {
        self.flags_override = Some(flags);
        self
    }

    /// Enable the owner reporting export audit with a reporting database pool.
    #[must_use]
    pub fn with_reporting_db(mut self, db: PgPool) -> Self {
        self.reporting_db = Some(db);
        self
    }

    fn effective_flags(&self) -> RoxAccountFlags {
        self.flags_override.unwrap_or_else(|| {
            RoxAccountFlags::from_env_lookup(|key| {
                rox_env_var::optional_read_env_var(key).ok().flatten()
            })
        })
    }
}

impl<Auth> InferenceUsageRouterState<OmniRouteUsageClient, Auth> {
    /// Construct router state from `ROX_OMNIROUTE_CORE_URL` / `ROX_OMNIROUTE_CORE_TOKEN` and RoxDB.
    ///
    /// When `ROX_OMNIROUTE_CORE_URL` is unset, routes remain mounted and fail closed with `503`.
    pub fn from_env(
        db: PgPool,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Result<Self, InferenceUsageError> {
        let service = OmniRouteUsageClient::from_env()?
            .map(|client| Arc::new(InferenceUsageService::new(client)));
        Ok(Self {
            service,
            authorization_state,
            account_resolver: Arc::new(PgAccountIdResolver::new(db.clone())),
            flags_override: None,
            reporting_db: Some(db),
        })
    }

    /// Construct a fail-closed router state (`service = None`) so all routes remain mounted
    /// and return `503 Service Unavailable` instead of `404 Not Found`.
    pub fn unavailable(db: PgPool, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service: None,
            authorization_state,
            account_resolver: Arc::new(PgAccountIdResolver::new(db.clone())),
            flags_override: None,
            reporting_db: Some(db),
        }
    }
}

impl<B, Auth> FromRef<InferenceUsageRouterState<B, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &InferenceUsageRouterState<B, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the Axum router for personal inference usage and pre-call admission checks.
///
/// Routes:
/// - `GET /account/inference/usage`
/// - `POST /account/inference/admission-check`
pub fn router<B, Auth, T>(state: InferenceUsageRouterState<B, Auth>) -> Router<T>
where
    B: InferenceUsageBackend + 'static,
    Auth: RoxAuthorizationService + 'static,
    T: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/account/inference/usage",
            get(get_usage_handler::<B, Auth>),
        )
        .route(
            "/account/inference/admission-check",
            post(admission_check_handler::<B, Auth>),
        )
        .layer(middleware::from_fn(
            reject_inference_key_in_app_api_key_header,
        ))
        .with_state(state)
}

/// Validated query parameters for `GET /account/inference/usage`.
///
/// `deny_unknown_fields` rejects client attempts to inject `accountId`, `userId`,
/// `upstreamUserId`, `teamId`, arbitrary SQL, or target URLs.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageQueryParams {
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub granularity: UsageGranularity,
    #[serde(default, alias = "key_id")]
    pub key_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default, alias = "model_selection")]
    pub model_selection: UsageModelSelection,
    #[serde(default)]
    pub export: Option<UsageExportFormat>,
}

/// Request body for `POST /account/inference/admission-check`.
///
/// Custom [`fmt::Debug`] redacts `presented_key` so secrets never leak into logs.
#[derive(Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdmissionCheckHttpRequest {
    pub request_id: String,
    #[serde(default)]
    pub external_key_id: Option<String>,
    #[serde(default)]
    pub presented_key: Option<String>,
    pub model: String,
    pub route: String,
    pub estimated_input_tokens: u64,
    pub max_output_tokens: u64,
    #[serde(default)]
    pub streaming: Option<bool>,
    #[serde(default)]
    pub ttl_seconds: Option<u64>,
}

impl fmt::Debug for AdmissionCheckHttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmissionCheckHttpRequest")
            .field("request_id", &self.request_id)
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

/// Machine-readable error payload for `/account/inference/usage`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceUsageErrorResponse {
    pub code: String,
    pub message: String,
}

/// Machine-readable error payload for `/account/inference/admission-check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceAdmissionErrorResponse {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_micro_usd: Option<u64>,
}

/// Reject OmniRoute inference keys presented in `x-macro-user-api-key` before any auth lookup.
async fn reject_inference_key_in_app_api_key_header(request: Request, next: Next) -> Response {
    if let Some(presented) = request
        .headers()
        .get(USER_API_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        && let Err(err) = validate_app_header_not_inference_key(presented)
    {
        return usage_error_response(InferenceUsageError::from(err));
    }

    next.run(request).await
}

fn usage_error_response(err: InferenceUsageError) -> Response {
    let status = match &err {
        InferenceUsageError::DelegatedAccessForbidden
        | InferenceUsageError::CrossDomainKeyRejected(_)
        | InferenceUsageError::Forbidden(_) => StatusCode::FORBIDDEN,
        InferenceUsageError::InvalidFilter(_) => StatusCode::BAD_REQUEST,
        InferenceUsageError::NotFound(_) => StatusCode::NOT_FOUND,
        InferenceUsageError::Unconfigured
        | InferenceUsageError::UpstreamUnauthorized(_)
        | InferenceUsageError::UpstreamUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        InferenceUsageError::UpstreamTimeout => StatusCode::GATEWAY_TIMEOUT,
    };

    let message = match &err {
        InferenceUsageError::UpstreamUnauthorized(_)
        | InferenceUsageError::UpstreamUnavailable(_) => {
            tracing::error!(code = err.code(), "OmniRoute Core usage upstream error");
            "inference usage service is temporarily unavailable".to_owned()
        }
        InferenceUsageError::UpstreamTimeout => {
            tracing::warn!(code = err.code(), "OmniRoute Core usage request timed out");
            "inference usage service timed out".to_owned()
        }
        other => other.to_string(),
    };

    (
        status,
        Json(InferenceUsageErrorResponse {
            code: err.code().to_owned(),
            message,
        }),
    )
        .into_response()
}

fn admission_error_response(err: InferenceAdmissionError) -> Response {
    let (status, retry_after, remaining, message) = match &err {
        InferenceAdmissionError::RateLimited {
            retry_after_seconds,
            message,
        } => (
            StatusCode::TOO_MANY_REQUESTS,
            Some(*retry_after_seconds),
            None,
            message.clone(),
        ),
        InferenceAdmissionError::ModelOrRouteForbidden { message, .. } => {
            (StatusCode::FORBIDDEN, None, None, message.clone())
        }
        InferenceAdmissionError::BudgetExhausted {
            remaining_micro_usd,
            message,
            ..
        } => (
            StatusCode::PAYMENT_REQUIRED,
            None,
            *remaining_micro_usd,
            message.clone(),
        ),
        InferenceAdmissionError::Unauthorized { message, .. } => {
            (StatusCode::UNAUTHORIZED, None, None, message.clone())
        }
        InferenceAdmissionError::RequestIdConflict { message, .. } => {
            (StatusCode::CONFLICT, None, None, message.clone())
        }
        InferenceAdmissionError::InvalidInput(message) => {
            (StatusCode::BAD_REQUEST, None, None, message.clone())
        }
        InferenceAdmissionError::NotFound(message) => {
            (StatusCode::NOT_FOUND, None, None, message.clone())
        }
        InferenceAdmissionError::CoreUnavailable(_) => {
            tracing::error!(
                code = err.code(),
                "OmniRoute Core admission unavailable (fail-closed)"
            );
            (
                StatusCode::SERVICE_UNAVAILABLE,
                None,
                None,
                "inference admission service is unavailable".to_owned(),
            )
        }
    };

    let body = InferenceAdmissionErrorResponse {
        code: err.code().to_owned(),
        message,
        retryable: err.is_retryable(),
        retry_after_seconds: retry_after,
        remaining_micro_usd: remaining,
    };

    let mut response = (status, Json(body)).into_response();
    if let Some(seconds) = retry_after
        && let Ok(val) = HeaderValue::from_str(&seconds.to_string())
    {
        response.headers_mut().insert(RETRY_AFTER, val);
    }
    response
}

/// Best-effort owner reporting audit for usage exports (R65, R66). Only the
/// allowlisted filter values travel to the audit log; aggregate exports never
/// contain prompts, responses, secrets or key material by construction.
fn audit_usage_export(
    db: Option<PgPool>,
    executor: Uuid,
    filter: &UsageFilter,
    format: UsageExportFormat,
    body: &str,
) {
    let Some(db) = db else { return };
    let row_count = match format {
        UsageExportFormat::Csv => body.lines().count().saturating_sub(1) as i64,
        UsageExportFormat::Json => serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|value| value.get("series")?.as_array().map(Vec::len))
            .unwrap_or(0) as i64,
    };
    let mut filters = std::collections::BTreeMap::new();
    if let Some(from) = &filter.from {
        filters.insert("from".to_owned(), from.clone());
    }
    if let Some(to) = &filter.to {
        filters.insert("to".to_owned(), to.clone());
    }
    if let Some(key_id) = &filter.key_id {
        filters.insert("key_id".to_owned(), key_id.clone());
    }
    if let Some(model) = &filter.model {
        filters.insert("model".to_owned(), model.clone());
    }
    tokio::spawn(async move {
        let input = crate::service::owner_reporting::ExportAuditInput {
            executor_account_id: Some(executor),
            kind: "inference_usage_export".to_owned(),
            filters,
            format: match format {
                UsageExportFormat::Csv => "csv",
                UsageExportFormat::Json => "json",
            }
            .to_owned(),
            row_count,
            masked_fields: vec!["key_name".to_owned()],
            detail: None,
        };
        if let Err(error) =
            crate::service::owner_reporting::record_export_audit(&db, &input).await
        {
            tracing::warn!(%error, "usage export audit failed");
        }
    });
}

fn require_service<B, Auth>(
    state: &InferenceUsageRouterState<B, Auth>,
) -> Result<&InferenceUsageService<B>, InferenceUsageError> {
    state
        .service
        .as_deref()
        .ok_or(InferenceUsageError::Unconfigured)
}

async fn authorize_personal_caller<B, Auth>(
    state: &InferenceUsageRouterState<B, Auth>,
    user: &RoxUserAuthentication,
    headers: &HeaderMap,
) -> Result<InferenceKeyCaller, InferenceUsageError> {
    // Reject account managers, scoped agent runs, bots, harnesses, and internal service tokens.
    if matches!(
        user.origin,
        CredentialOrigin::AccountManager(_)
            | CredentialOrigin::ScopedMacroApiJwt
            | CredentialOrigin::Bot
            | CredentialOrigin::Harness
            | CredentialOrigin::Internal
    ) {
        return Err(InferenceUsageError::DelegatedAccessForbidden);
    }

    // Reject agent/routine program runs and code-mode execution headers.
    if is_program_run(user.attribution(), headers) {
        return Err(InferenceUsageError::DelegatedAccessForbidden);
    }

    // Refuse any delegated / Team-owner inspection header.
    if FORBIDDEN_DELEGATION_HEADERS
        .iter()
        .any(|header| headers.contains_key(*header))
    {
        return Err(InferenceUsageError::DelegatedAccessForbidden);
    }

    let account_id = state
        .account_resolver
        .resolve_account_id(user)
        .await
        .map_err(InferenceUsageError::from)?
        .ok_or_else(|| InferenceUsageError::NotFound("account not found".to_owned()))?;

    Ok(InferenceKeyCaller::account_holder(account_id))
}

/// Fetch personal OmniRoute API usage statistics for the authenticated account holder.
///
/// Never exposes prompts, completions, or secrets, and strictly refuses Team-owner or
/// delegated inspection of another member's personal usage.
#[utoipa::path(
    get,
    path = "/account/inference/usage",
    operation_id = "get_inference_usage",
    params(
        ("from" = Option<String>, Query, description = "UTC RFC3339 lower bound (inclusive)"),
        ("to" = Option<String>, Query, description = "UTC RFC3339 upper bound (exclusive)"),
        ("granularity" = Option<String>, Query, description = "Time-series bucket: hour or day"),
        ("keyId" = Option<String>, Query, description = "Optional personal inference key ID filter"),
        ("model" = Option<String>, Query, description = "Optional model filter"),
        ("modelSelection" = Option<String>, Query, description = "Group/filter by served or requested model"),
        ("export" = Option<String>, Query, description = "Optional safe export format: csv or json"),
    ),
    responses(
        (status = 200, body = AccountInferenceUsageReport),
        (status = 400, body = InferenceUsageErrorResponse),
        (status = 401, body = InferenceUsageErrorResponse),
        (status = 403, body = InferenceUsageErrorResponse),
        (status = 503, body = InferenceUsageErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn get_usage_handler<B, Auth>(
    State(state): State<InferenceUsageRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Query(params): Query<UsageQueryParams>,
) -> Response
where
    B: InferenceUsageBackend,
    Auth: RoxAuthorizationService,
{
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(err) => return usage_error_response(err),
    };
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return usage_error_response(err),
    };

    let filter = UsageFilter {
        from: params.from,
        to: params.to,
        granularity: params.granularity,
        key_id: params.key_id,
        model: params.model,
        model_selection: params.model_selection,
    };

    if let Some(export_format) = params.export {
        let audit_filter = filter.clone();
        return match service
            .export_account_usage(&caller, filter, export_format)
            .await
        {
            Ok(exported) => {
                audit_usage_export(
                    state.reporting_db.clone(),
                    caller.account_id,
                    &audit_filter,
                    export_format,
                    &exported.body,
                );
                let mut response = (StatusCode::OK, exported.body).into_response();
                let resp_headers = response.headers_mut();
                resp_headers.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static(exported.content_type),
                );
                if let Ok(disp) = HeaderValue::from_str(&format!(
                    "attachment; filename=\"{}\"",
                    exported.filename
                )) {
                    resp_headers.insert(CONTENT_DISPOSITION, disp);
                }
                resp_headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
                resp_headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
                response
            }
            Err(err) => usage_error_response(err),
        };
    }

    match service.get_account_usage(&caller, filter).await {
        Ok(report) => {
            let mut response = (StatusCode::OK, Json(report)).into_response();
            response
                .headers_mut()
                .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(err) => usage_error_response(err),
    }
}

/// Internal/diagnostic endpoint proxying OmniRoute Core pre-call `reserve` statuses
/// (`200`, `429` + `Retry-After`, `403`, non-retryable `402`, and fail-closed `503`).
#[utoipa::path(
    post,
    path = "/account/inference/admission-check",
    operation_id = "check_inference_admission",
    request_body = AdmissionCheckHttpRequest,
    responses(
        (status = 200, body = InferenceReserveAdmission),
        (status = 400, body = InferenceAdmissionErrorResponse),
        (status = 401, body = InferenceAdmissionErrorResponse),
        (status = 402, body = InferenceAdmissionErrorResponse),
        (status = 403, body = InferenceAdmissionErrorResponse),
        (status = 409, body = InferenceAdmissionErrorResponse),
        (status = 429, body = InferenceAdmissionErrorResponse),
        (status = 503, body = InferenceAdmissionErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn admission_check_handler<B, Auth>(
    State(state): State<InferenceUsageRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<AdmissionCheckHttpRequest>,
) -> Response
where
    B: InferenceUsageBackend,
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return usage_error_response(err),
    };
    if !state
        .effective_flags()
        .security_posture()
        .inference_paid_spend_allowed()
    {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(InferenceAdmissionErrorResponse {
                code: "inference_paid_spend_disabled".to_owned(),
                message: "paid inference spend is currently disabled".to_owned(),
                retryable: false,
                retry_after_seconds: None,
                remaining_micro_usd: None,
            }),
        )
            .into_response();
    }
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(_) => {
            return admission_error_response(InferenceAdmissionError::CoreUnavailable(
                "inference usage service is not configured".to_owned(),
            ));
        }
    };

    let req = ReserveInferenceRequest {
        request_id: body.request_id,
        account_id: Some(caller.account_id),
        external_key_id: body.external_key_id,
        presented_key: body.presented_key,
        model: body.model,
        route: body.route,
        estimated_input_tokens: body.estimated_input_tokens,
        max_output_tokens: body.max_output_tokens,
        streaming: body.streaming,
        ttl_seconds: body.ttl_seconds,
    };

    match service.check_admission(&caller, req).await {
        Ok(admitted) => (StatusCode::OK, Json(admitted)).into_response(),
        Err(err) => admission_error_response(err),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use bot_id::BotId;
    use rox_authorization_core::models::{
        AuthorizedUserApiKey, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
        ValidatedIdentity,
    };
    use shared_types::user::UserContext;
    use rootcause::Report;
    use serde_json::json;
    use tower::ServiceExt;
    use uuid::Uuid;
    use wiremock::MockServer;

    use crate::service::inference_keys::InferenceKeyError;
    use crate::service::inference_usage::{
        BILLING_DOMAIN_PERSONAL_OMNIROUTE_API, OmniRouteUsageConfig, SAFE_USAGE_EXPORT_CSV_HEADER,
        SettleInferenceRequest,
        test_support::{ForcedReserveResponse, MockUsageCoreResponder},
    };

    use super::*;

    const CORE_TOKEN: &str = "core-usage-http-token";

    #[derive(Clone)]
    struct TestAuthService {
        api_key_lookups: Arc<AtomicUsize>,
    }

    impl TestAuthService {
        fn new() -> Self {
            Self {
                api_key_lookups: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    fn user_context(email: &str) -> UserContext {
        UserContext {
            user_id: format!("macro|{email}"),
            fusion_user_id: format!("fa-{email}"),
            permissions: None,
            organization_id: None,
        }
    }

    impl RoxAuthorizationService for TestAuthService {
        async fn authorize(
            &self,
            jwt: &str,
        ) -> Result<UserContext, Report<RoxAuthorizationError>> {
            self.authorize_identity(jwt).await.map(|cred| UserContext {
                user_id: cred.identity.user_id,
                fusion_user_id: cred.identity.fusion_user_id,
                permissions: cred.identity.permissions,
                organization_id: cred.identity.organization_id,
            })
        }

        async fn authorize_identity(
            &self,
            jwt: &str,
        ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
            match jwt {
                "session-alice" => Ok(ValidatedCredential::session(user_context("alice@rox.one"))),
                "session-team-owner" => Ok(ValidatedCredential::session(user_context(
                    "team-owner@rox.one",
                ))),
                "agent-alice" => Ok(ValidatedCredential {
                    origin: CredentialOrigin::RoxApiJwt,
                    identity: ValidatedIdentity {
                        agent_id: Some(BotId::new_from_uuid(Uuid::now_v7())),
                        agent_via: Some("TestAgent".to_owned()),
                        routine_id: None,
                        artifact_id: None,
                        user_id: "macro|alice@rox.one".to_owned(),
                        fusion_user_id: "fa-alice@rox.one".to_owned(),
                        organization_id: None,
                        permissions: None,
                    },
                }),
                _ => Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
            }
        }

        async fn authorize_internal(
            &self,
            _provided_key: &str,
            _claims: InternalIdentityClaims,
        ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
            Err(Report::new(RoxAuthorizationError::InvalidCredentials))
        }

        async fn authorize_user_api_key(
            &self,
            _api_key: &str,
        ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
            self.api_key_lookups.fetch_add(1, Ordering::SeqCst);
            Ok(AuthorizedUserApiKey {
                user_context: user_context("alice@rox.one"),
                account_manager: None,
            })
        }
    }

    struct MapAccountResolver {
        accounts: HashMap<String, Uuid>,
    }

    #[async_trait]
    impl AccountIdResolver for MapAccountResolver {
        async fn resolve_account_id(
            &self,
            user: &RoxUserAuthentication,
        ) -> Result<Option<Uuid>, InferenceKeyError> {
            Ok(self.accounts.get(&user.user_context.user_id).copied())
        }
    }

    async fn build_test_app_with_flags(
        alice_id: Uuid,
        team_owner_id: Uuid,
        flags: RoxAccountFlags,
    ) -> (
        Router,
        Arc<InferenceUsageService<OmniRouteUsageClient>>,
        MockUsageCoreResponder,
        TestAuthService,
        MockServer,
    ) {
        let server = MockServer::start().await;
        let mock = MockUsageCoreResponder::new(CORE_TOKEN);
        mock.mount_on(&server).await;

        let client = OmniRouteUsageClient::new(OmniRouteUsageConfig::new(server.uri(), CORE_TOKEN))
            .expect("usage client");
        let service = Arc::new(InferenceUsageService::new(client));
        let auth_service = TestAuthService::new();

        let mut accounts = HashMap::new();
        accounts.insert("macro|alice@rox.one".to_owned(), alice_id);
        accounts.insert("macro|team-owner@rox.one".to_owned(), team_owner_id);

        let state = InferenceUsageRouterState::new(
            service.clone(),
            RoxAuthorizationState::new(Arc::new(auth_service.clone())),
            Arc::new(MapAccountResolver { accounts }),
        )
        .with_flags_override(flags);

        let app: Router = router(state);
        (app, service, mock, auth_service, server)
    }

    async fn build_test_app(
        alice_id: Uuid,
        team_owner_id: Uuid,
    ) -> (
        Router,
        Arc<InferenceUsageService<OmniRouteUsageClient>>,
        MockUsageCoreResponder,
        TestAuthService,
        MockServer,
    ) {
        build_test_app_with_flags(alice_id, team_owner_id, RoxAccountFlags::all_enabled()).await
    }

    #[tokio::test]
    async fn t20_http_concurrent_admission_check_returns_one_200_and_one_non_retryable_402() {
        let alice_id = Uuid::now_v7();
        let team_owner_id = Uuid::now_v7();
        let (app, _service, mock, _auth, _server) = build_test_app(alice_id, team_owner_id).await;

        mock.register_account(alice_id, true, 5_000);
        mock.register_key(alice_id, "key-1", "ext-1", "Key 1", "ROX_k001");
        mock.register_key(alice_id, "key-2", "ext-2", "Key 2", "ROX_k002");

        let make_req = |request_id: &str, ext_key: &str| {
            HttpRequest::post("/account/inference/admission-check")
                .header("authorization", "Bearer session-alice")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "requestId": request_id,
                        "externalKeyId": ext_key,
                        "model": "gpt-4.1-mini",
                        "route": "/v1/chat/completions",
                        "estimatedInputTokens": 600,
                        "maxOutputTokens": 400,
                        "streaming": false,
                    })
                    .to_string(),
                ))
                .expect("admission check request")
        };

        let (res_1, res_2) = tokio::join!(
            app.clone().oneshot(make_req("http-t20-1", "ext-1")),
            app.oneshot(make_req("http-t20-2", "ext-2")),
        );
        let res_1 = res_1.expect("resp 1");
        let res_2 = res_2.expect("resp 2");

        let statuses = [res_1.status(), res_2.status()];
        assert!(statuses.contains(&StatusCode::OK));
        assert!(statuses.contains(&StatusCode::PAYMENT_REQUIRED));

        let rejected = if res_1.status() == StatusCode::PAYMENT_REQUIRED {
            res_1
        } else {
            res_2
        };
        let bytes = axum::body::to_bytes(rejected.into_body(), usize::MAX)
            .await
            .expect("body bytes");
        let err: InferenceAdmissionErrorResponse =
            serde_json::from_slice(&bytes).expect("decode 402 body");
        assert_eq!(err.code, "budget_exhausted");
        assert!(!err.retryable, "402 response must set retryable=false");
        assert_eq!(err.remaining_micro_usd, Some(1_000));
    }

    #[tokio::test]
    async fn t21_http_proxies_429_retry_after_403_model_forbidden_402_budget_and_503_fail_closed() {
        let alice_id = Uuid::now_v7();
        let team_owner_id = Uuid::now_v7();
        let (app, _service, mock, _auth, _server) = build_test_app(alice_id, team_owner_id).await;
        mock.register_account(alice_id, true, 50_000);
        mock.register_key(alice_id, "key-1", "ext-1", "Default", "ROX_def1");

        let send_check = |app: Router, request_id: &'static str| async move {
            app.oneshot(
                HttpRequest::post("/account/inference/admission-check")
                    .header("authorization", "Bearer session-alice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": request_id,
                            "externalKeyId": "ext-1",
                            "model": "gpt-4.1-mini",
                            "route": "/v1/chat/completions",
                            "estimatedInputTokens": 200,
                            "maxOutputTokens": 100,
                        })
                        .to_string(),
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp")
        };

        // 429 + Retry-After header proxied verbatim.
        mock.set_forced_reserve(Some(ForcedReserveResponse::RateLimited {
            retry_after: 23,
            message: "TPM limit exceeded".to_owned(),
        }));
        let resp_429 = send_check(app.clone(), "http-429").await;
        assert_eq!(resp_429.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            resp_429
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok()),
            Some("23")
        );
        let body_429: InferenceAdmissionErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(resp_429.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode 429");
        assert!(body_429.retryable);
        assert_eq!(body_429.retry_after_seconds, Some(23));

        // 403 model_forbidden proxied verbatim.
        mock.set_forced_reserve(Some(ForcedReserveResponse::Forbidden {
            reason: "model_forbidden".to_owned(),
            message: "Model disallowed".to_owned(),
        }));
        let resp_403 = send_check(app.clone(), "http-403").await;
        assert_eq!(resp_403.status(), StatusCode::FORBIDDEN);
        let body_403: InferenceAdmissionErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(resp_403.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode 403");
        assert_eq!(body_403.code, "model_forbidden");
        assert!(!body_403.retryable);

        // 402 budget_exhausted proxied with retryable=false.
        mock.set_forced_reserve(Some(ForcedReserveResponse::BudgetExhausted {
            message: "No remaining budget".to_owned(),
        }));
        let resp_402 = send_check(app.clone(), "http-402").await;
        assert_eq!(resp_402.status(), StatusCode::PAYMENT_REQUIRED);
        let body_402: InferenceAdmissionErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(resp_402.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode 402");
        assert_eq!(body_402.code, "budget_exhausted");
        assert!(!body_402.retryable);

        // 503 Core unavailable fails closed.
        mock.set_forced_reserve(Some(ForcedReserveResponse::ServiceUnavailable {
            message: "Core down".to_owned(),
        }));
        let resp_503 = send_check(app.clone(), "http-503").await;
        assert_eq!(resp_503.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body_503: InferenceAdmissionErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(resp_503.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode 503");
        assert_eq!(body_503.code, "core_unavailable");
        assert!(!body_503.retryable);

        // Unconfigured router state also fails closed with 503.
        let mut accounts = HashMap::new();
        accounts.insert("macro|alice@rox.one".to_owned(), alice_id);
        let unconfigured_app: Router = router(InferenceUsageRouterState::<
            OmniRouteUsageClient,
            TestAuthService,
        > {
            service: None,
            authorization_state: RoxAuthorizationState::new(Arc::new(TestAuthService::new())),
            account_resolver: Arc::new(MapAccountResolver { accounts }),
            flags_override: Some(RoxAccountFlags::all_enabled()),
            reporting_db: None,
        });
        let resp_unconfigured = send_check(unconfigured_app, "http-unconfigured").await;
        assert_eq!(resp_unconfigured.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn t21_http_usage_enforces_personal_owner_rejects_team_owner_delegation_and_sql_injection()
     {
        let alice_id = Uuid::now_v7();
        let team_owner_id = Uuid::now_v7();
        let (app, _service, mock, auth, _server) = build_test_app(alice_id, team_owner_id).await;
        mock.register_account(alice_id, true, 100_000);

        // 1. Inference key in `x-macro-user-api-key` rejected before auth DB lookup.
        let cross_key_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/usage")
                    .header(USER_API_KEY_HEADER, "ROX_secret_key_1234567890")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(cross_key_resp.status(), StatusCode::FORBIDDEN);
        assert_eq!(auth.api_key_lookups.load(Ordering::SeqCst), 0);

        // 2. Team owner attempting to view member's personal usage via delegation header is refused.
        for header in FORBIDDEN_DELEGATION_HEADERS {
            let resp = app
                .clone()
                .oneshot(
                    HttpRequest::get("/account/inference/usage")
                        .header("authorization", "Bearer session-team-owner")
                        .header(*header, alice_id.to_string())
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(
                resp.status(),
                StatusCode::FORBIDDEN,
                "delegation header {header} must be refused"
            );
        }

        // 3. Agent/program token is refused with 403.
        let agent_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/usage")
                    .header("authorization", "Bearer agent-alice")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(agent_resp.status(), StatusCode::FORBIDDEN);

        // 4. Unknown query parameters (`upstreamUserId`, `accountId`, `sql`, `url`) are rejected.
        for bad_query in [
            "/account/inference/usage?upstreamUserId=usr_other",
            "/account/inference/usage?accountId=00000000-0000-0000-0000-000000000001",
            "/account/inference/usage?sql=SELECT+*+FROM+obs_bodies",
            "/account/inference/usage?url=http://169.254.169.254/latest",
        ] {
            let resp = app
                .clone()
                .oneshot(
                    HttpRequest::get(bad_query)
                        .header("authorization", "Bearer session-alice")
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(
                resp.status(),
                StatusCode::BAD_REQUEST,
                "injected query {bad_query} must be rejected"
            );
        }
        assert!(
            mock.last_usage_query().is_none(),
            "rejected queries must never reach OmniRoute Core"
        );
    }

    #[tokio::test]
    async fn t21_http_usage_preserves_revoked_key_history_null_latency_and_safe_csv_export() {
        let alice_id = Uuid::now_v7();
        let team_owner_id = Uuid::now_v7();
        let (app, service, mock, _auth, _server) = build_test_app(alice_id, team_owner_id).await;
        mock.register_account(alice_id, true, 50_000);
        mock.register_key(alice_id, "key-rev", "ext-rev", "Old Laptop", "ROX_old9");

        service
            .reserve_inference(ReserveInferenceRequest {
                request_id: "http-usage-rev-1".to_owned(),
                account_id: None,
                external_key_id: Some("ext-rev".to_owned()),
                presented_key: None,
                model: "gpt-4.1-mini".to_owned(),
                route: "/v1/chat/completions".to_owned(),
                estimated_input_tokens: 500,
                max_output_tokens: 500,
                streaming: Some(false),
                ttl_seconds: Some(120),
            })
            .await
            .expect("reserve");
        service
            .settle_inference(SettleInferenceRequest {
                request_id: "http-usage-rev-1".to_owned(),
                model_served: Some("gpt-4.1-mini".to_owned()),
                input_tokens: Some(400),
                output_tokens: Some(100),
                latency_ms: None,
                http_status: Some(200),
                provider_cost_micro_usd: Some(1_400),
                ..SettleInferenceRequest::default()
            })
            .await
            .expect("settle");
        mock.revoke_key("ext-rev", "2026-04-16T12:04:00Z");

        // JSON usage report.
        let resp = app
            .clone()
            .oneshot(
                HttpRequest::get(
                    "/account/inference/usage?from=2026-04-01T00:00:00Z&to=2026-05-01T00:00:00Z&granularity=day&modelSelection=served",
                )
                .header("authorization", "Bearer session-alice")
                .body(Body::empty())
                .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("bytes");
        let report: AccountInferenceUsageReport =
            serde_json::from_slice(&bytes).expect("decode usage report");
        assert_eq!(report.billing_domain, BILLING_DOMAIN_PERSONAL_OMNIROUTE_API);
        assert_eq!(report.charged_micro_usd, 2_000);
        assert_eq!(report.provider_cost_micro_usd, Some(1_400));
        assert_eq!(report.totals.median_latency_ms, None);
        assert_eq!(report.totals.p95_latency_ms, None);
        assert_eq!(report.by_key.len(), 1);
        assert!(report.by_key[0].revoked);

        // Safe CSV export via HTTP.
        let csv_resp = app
            .oneshot(
                HttpRequest::get("/account/inference/usage?export=csv")
                    .header("authorization", "Bearer session-alice")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(csv_resp.status(), StatusCode::OK);
        assert_eq!(
            csv_resp
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("text/csv; charset=utf-8")
        );
        let csv_bytes = axum::body::to_bytes(csv_resp.into_body(), usize::MAX)
            .await
            .expect("csv bytes");
        let csv_text = String::from_utf8(csv_bytes.to_vec()).expect("utf8 csv");
        assert!(csv_text.starts_with(SAFE_USAGE_EXPORT_CSV_HEADER));
        assert!(csv_text.contains("key-rev,Old Laptop,ROX_old9,true,gpt-4.1-mini"));
        assert!(!csv_text.contains("prompt"));
        assert!(!csv_text.contains("ROX_secret_"));
    }

    #[tokio::test]
    async fn t20_admission_check_rejects_foreign_account_key_idor_403() {
        let alice_id = Uuid::now_v7();
        let victim_id = Uuid::now_v7();
        let (app, _service, mock, _auth, _server) = build_test_app(alice_id, victim_id).await;

        mock.register_account(alice_id, true, 50_000);
        mock.register_account(victim_id, true, 50_000);
        mock.register_key(alice_id, "key-alice", "ext-alice", "Alice Key", "ROX_ali1");
        mock.register_key(
            victim_id,
            "key-victim",
            "ext-victim",
            "Victim Key",
            "ROX_vic1",
        );

        // Alice tries to run admission-check against Victim's `externalKeyId` (IDOR).
        let idor_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/inference/admission-check")
                    .header("authorization", "Bearer session-alice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": "http-idor-foreign-key",
                            "externalKeyId": "ext-victim",
                            "model": "gpt-4.1-mini",
                            "route": "/v1/chat/completions",
                            "estimatedInputTokens": 600,
                            "maxOutputTokens": 400,
                            "streaming": false,
                        })
                        .to_string(),
                    ))
                    .expect("idor request"),
            )
            .await
            .expect("idor response");

        assert_eq!(idor_resp.status(), StatusCode::FORBIDDEN);
        let bytes = axum::body::to_bytes(idor_resp.into_body(), usize::MAX)
            .await
            .expect("idor body bytes");
        let err: InferenceAdmissionErrorResponse =
            serde_json::from_slice(&bytes).expect("decode 403 body");
        assert_eq!(err.code, "key_owner_mismatch");
        assert!(!err.retryable);

        // Victim's budget must remain completely untouched (zero reservation DoS).
        let victim_snap = mock.account_snapshot(victim_id);
        assert_eq!(victim_snap.reserved_micro_usd, 0);
        assert_eq!(victim_snap.spent_micro_usd, 0);

        // Alice's own key still succeeds with 200 OK.
        let own_resp = app
            .oneshot(
                HttpRequest::post("/account/inference/admission-check")
                    .header("authorization", "Bearer session-alice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": "http-own-key-ok",
                            "externalKeyId": "ext-alice",
                            "model": "gpt-4.1-mini",
                            "route": "/v1/chat/completions",
                            "estimatedInputTokens": 600,
                            "maxOutputTokens": 400,
                            "streaming": false,
                        })
                        .to_string(),
                    ))
                    .expect("own key request"),
            )
            .await
            .expect("own key response");
        assert_eq!(own_resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn p1_3_admission_check_rejects_before_core_when_paid_spend_flag_disabled() {
        let alice_id = Uuid::now_v7();
        let team_owner_id = Uuid::now_v7();
        let mut flags = RoxAccountFlags::all_enabled();
        flags.inference_paid_spend_enabled = false;

        let (app, _service, mock, _auth, _server) =
            build_test_app_with_flags(alice_id, team_owner_id, flags).await;

        mock.register_account(alice_id, true, 50_000);
        mock.register_key(alice_id, "key-alice", "ext-alice", "Alice Key", "ROX_ali1");

        let resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/inference/admission-check")
                    .header("authorization", "Bearer session-alice")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "requestId": "http-p1-3-disabled",
                            "externalKeyId": "ext-alice",
                            "model": "gpt-4.1-mini",
                            "route": "/v1/chat/completions",
                            "estimatedInputTokens": 600,
                            "maxOutputTokens": 400,
                            "streaming": false,
                        })
                        .to_string(),
                    ))
                    .expect("admission check request"),
            )
            .await
            .expect("admission check response");

        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("body bytes");
        let err: InferenceAdmissionErrorResponse =
            serde_json::from_slice(&bytes).expect("decode 503 error");
        assert_eq!(err.code, "inference_paid_spend_disabled");
        assert!(!err.retryable);

        // Core must NEVER have been called or reserved any budget.
        let snap = mock.account_snapshot(alice_id);
        assert_eq!(snap.reserved_micro_usd, 0);
        assert_eq!(snap.spent_micro_usd, 0);

        // History reads remain allowed even when paid spend is disabled.
        let usage_resp = app
            .oneshot(
                HttpRequest::get("/account/inference/usage")
                    .header("authorization", "Bearer session-alice")
                    .body(Body::empty())
                    .expect("usage req"),
            )
            .await
            .expect("usage resp");
        assert_eq!(usage_resp.status(), StatusCode::OK);
    }
}
