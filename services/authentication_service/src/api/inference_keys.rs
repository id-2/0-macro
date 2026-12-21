//! HTTP routes for personal Rox model inference keys (`/account/inference/keys`, RX-11).
//!
//! Exposed under both `/` and `/auth` when mounted by `api.rs`:
//! - `GET /account/inference/keys`
//! - `POST /account/inference/keys`
//! - `POST /account/inference/keys/{id}/claim` (`Cache-Control: no-store`, `Pragma: no-cache`, `X-Content-Type-Options: nosniff`)
//! - `POST /account/inference/keys/{id}/rotate`
//! - `PATCH /account/inference/keys/{id}`
//! - `DELETE /account/inference/keys/{id}`

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::{FromRef, Path, Request, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, PRAGMA, X_CONTENT_TYPE_OPTIONS},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use feature_flags_core::rox_account::RoxAccountFlags;
use rox_authorization_core::{
    models::{CredentialOrigin, RoxUserAuthentication},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, USER_API_KEY_HEADER, UserOnly, is_program_run,
};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::service::account_lifecycle::account_access;
use crate::service::inference_keys::{
    CreateInferenceKeyRequest, InferenceKeyBackend, InferenceKeyCaller, InferenceKeyError,
    InferenceKeyMetadata, InferenceKeyService, OmniRouteCoreClient, ROX_INFERENCE_API_BASE_URL,
    RotateInferenceKeyRequest, RoxKeyLimits, RoxKeyOperationStatus, UpdateInferenceKeyRequest,
    validate_app_header_not_inference_key,
};

/// Headers whose presence indicates an illegal delegated management attempt on personal keys.
const FORBIDDEN_DELEGATION_HEADERS: &[&str] = &[
    "x-rox-target-account-id",
    "x-rox-acting-as-account-id",
    "x-rox-team-delegation",
];

/// Resolves the immutable server-side Rox `account_id` from a verified caller credential.
///
/// Never trusts browser-supplied `account_id` or `user_id` fields.
#[async_trait]
pub trait AccountIdResolver: Send + Sync {
    async fn resolve_account_id(
        &self,
        user: &RoxUserAuthentication,
    ) -> Result<Option<Uuid>, InferenceKeyError>;
}

/// PostgreSQL-backed [`AccountIdResolver`] backed by `account_user_links` / `rox_user`.
#[derive(Clone)]
pub struct PgAccountIdResolver {
    db: PgPool,
}

impl PgAccountIdResolver {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[async_trait]
impl AccountIdResolver for PgAccountIdResolver {
    async fn resolve_account_id(
        &self,
        user: &RoxUserAuthentication,
    ) -> Result<Option<Uuid>, InferenceKeyError> {
        let email = user
            .user_context
            .user_id
            .strip_prefix("macro|")
            .unwrap_or(&user.user_context.user_id);
        if email.trim().is_empty() {
            return Ok(None);
        }
        crate::service::webauthn::resolve_or_ensure_account_id_for_email(&self.db, email)
            .await
            .map_err(|err| {
                tracing::error!(error = ?err, "failed to resolve account_id for inference keys");
                InferenceKeyError::UpstreamUnavailable(
                    "unable to resolve account identity".to_owned(),
                )
            })
    }
}

/// Verifies whether the caller has completed fresh user verification for one-time secret reveal.
#[async_trait]
pub trait ReauthVerifier: Send + Sync {
    async fn verify_fresh_reauth(
        &self,
        user: &RoxUserAuthentication,
        headers: &HeaderMap,
        account_id: Uuid,
    ) -> Result<bool, InferenceKeyError>;
}

/// Default PostgreSQL-backed reauthentication verifier.
///
/// Refuses non-human-session credentials unconditionally and requires an unexpired
/// session-bound passkey step-up entry in `rox_session_stepups` scoped strictly to
/// `(requesting_session_fingerprint, account_id)`.
#[derive(Clone)]
pub struct PgReauthVerifier {
    db: PgPool,
}

impl PgReauthVerifier {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[async_trait]
impl ReauthVerifier for PgReauthVerifier {
    async fn verify_fresh_reauth(
        &self,
        user: &RoxUserAuthentication,
        headers: &HeaderMap,
        account_id: Uuid,
    ) -> Result<bool, InferenceKeyError> {
        if !user.is_human_session() {
            return Ok(false);
        }

        let Some(session_fingerprint) =
            crate::service::webauthn::session_stepup_fingerprint(headers)
        else {
            return Ok(false);
        };

        crate::service::webauthn::has_fresh_session_stepup(
            &self.db,
            &session_fingerprint,
            account_id,
        )
        .await
        .map_err(|err| {
            tracing::error!(
                error = ?err,
                "failed to check session-bound passkey step-up freshness"
            );
            InferenceKeyError::UpstreamUnavailable("unable to verify reauth status".to_owned())
        })
    }
}

/// Router state for `/account/inference/keys` endpoints.
pub struct InferenceKeysRouterState<B, Auth> {
    pub service: Option<Arc<InferenceKeyService<B>>>,
    pub authorization_state: RoxAuthorizationState<Auth>,
    pub account_resolver: Arc<dyn AccountIdResolver>,
    pub reauth_verifier: Arc<dyn ReauthVerifier>,
    pub flags_override: Option<RoxAccountFlags>,
    /// RoxDB pool for closed/unavailable-account guards. `None` (unit tests
    /// without a database) disables the guard; production always sets it.
    pub db: Option<PgPool>,
}

impl<B, Auth> Clone for InferenceKeysRouterState<B, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            authorization_state: self.authorization_state.clone(),
            account_resolver: self.account_resolver.clone(),
            reauth_verifier: self.reauth_verifier.clone(),
            flags_override: self.flags_override,
            db: self.db.clone(),
        }
    }
}

impl<B, Auth> InferenceKeysRouterState<B, Auth>
where
    B: InferenceKeyBackend,
{
    /// Construct router state with an active [`InferenceKeyService`].
    pub fn new(
        service: Arc<InferenceKeyService<B>>,
        authorization_state: RoxAuthorizationState<Auth>,
        account_resolver: Arc<dyn AccountIdResolver>,
        reauth_verifier: Arc<dyn ReauthVerifier>,
    ) -> Self {
        Self {
            service: Some(service),
            authorization_state,
            account_resolver,
            reauth_verifier,
            flags_override: None,
            db: None,
        }
    }

    /// Attach the RoxDB pool so key operations are rejected for closed or
    /// temporarily unavailable accounts. Revocation stays allowed regardless.
    #[must_use]
    pub fn with_db(mut self, db: PgPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Override evaluated [`RoxAccountFlags`] (primarily for deterministic tests).
    #[must_use]
    pub fn with_flags_override(mut self, flags: RoxAccountFlags) -> Self {
        self.flags_override = Some(flags);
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

impl<Auth> InferenceKeysRouterState<OmniRouteCoreClient, Auth> {
    /// Construct router state from `ROX_OMNIROUTE_CORE_URL` / `ROX_OMNIROUTE_CORE_TOKEN` and RoxDB.
    ///
    /// When `ROX_OMNIROUTE_CORE_URL` is unset, endpoints remain mounted and return `503`.
    pub fn from_env(
        db: PgPool,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Result<Self, InferenceKeyError> {
        let service = OmniRouteCoreClient::from_env()?
            .map(|client| Arc::new(InferenceKeyService::new(client)));
        Ok(Self {
            service,
            authorization_state,
            account_resolver: Arc::new(PgAccountIdResolver::new(db.clone())),
            reauth_verifier: Arc::new(PgReauthVerifier::new(db.clone())),
            flags_override: None,
            db: Some(db),
        })
    }

    /// Construct a fail-closed router state (`service = None`) so all routes remain mounted
    /// and return `503 Service Unavailable` instead of `404 Not Found`.
    pub fn unavailable(db: PgPool, authorization_state: RoxAuthorizationState<Auth>) -> Self {
        Self {
            service: None,
            authorization_state,
            account_resolver: Arc::new(PgAccountIdResolver::new(db.clone())),
            reauth_verifier: Arc::new(PgReauthVerifier::new(db.clone())),
            flags_override: None,
            db: Some(db),
        }
    }
}

impl<B, Auth> FromRef<InferenceKeysRouterState<B, Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &InferenceKeysRouterState<B, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

/// Build the Axum router for `/account/inference/keys`.
///
/// Routes:
/// - `GET /account/inference/keys`
/// - `POST /account/inference/keys`
/// - `POST /account/inference/keys/{id}/claim` (`Cache-Control: no-store`, `Pragma: no-cache`, `X-Content-Type-Options: nosniff`)
/// - `POST /account/inference/keys/{id}/rotate`
/// - `PATCH /account/inference/keys/{id}`
/// - `DELETE /account/inference/keys/{id}`
pub fn router<B, Auth, T>(state: InferenceKeysRouterState<B, Auth>) -> Router<T>
where
    B: InferenceKeyBackend + 'static,
    Auth: RoxAuthorizationService + 'static,
    T: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/account/inference/keys",
            get(list_keys_handler::<B, Auth>).post(create_key_handler::<B, Auth>),
        )
        .route(
            "/account/inference/keys/{id}/claim",
            post(claim_key_handler::<B, Auth>),
        )
        .route(
            "/account/inference/keys/{id}/rotate",
            post(rotate_key_handler::<B, Auth>),
        )
        .route(
            "/account/inference/keys/{id}",
            patch(update_key_handler::<B, Auth>).delete(revoke_key_handler::<B, Auth>),
        )
        .layer(middleware::from_fn(
            reject_inference_key_in_app_api_key_header,
        ))
        .with_state(state)
}

/// Deserialize an `Option<Option<T>>` so omitted fields map to `None` and explicit `null` maps to `Some(None)`.
fn double_option<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(de).map(Some)
}

/// Machine-readable error payload for `/account/inference/keys*`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceKeyErrorResponse {
    pub code: String,
    pub message: String,
}

/// Response body for `GET /account/inference/keys`. Never contains any secret.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListInferenceKeysHttpResponse {
    pub api_base_url: String,
    pub keys: Vec<InferenceKeyMetadata>,
}

/// Request body for `POST /account/inference/keys`.
///
/// Rejects unknown fields (`deny_unknown_fields`) so clients can never inject `accountId`/`userId`.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateInferenceKeyHttpRequest {
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub limits: Option<RoxKeyLimits>,
}

/// Response body for `POST /account/inference/keys` and `POST /account/inference/keys/{id}/rotate`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceKeyOperationHttpResponse {
    pub api_base_url: String,
    pub operation: RoxKeyOperationStatus,
}

/// Response body for `POST /account/inference/keys/{id}/claim`.
///
/// Custom [`fmt::Debug`] redacts `plaintext_key_once` so it cannot leak into logs.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClaimInferenceKeyHttpResponse {
    pub api_base_url: String,
    pub key: InferenceKeyMetadata,
    pub plaintext_key_once: String,
}

impl fmt::Debug for ClaimInferenceKeyHttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClaimInferenceKeyHttpResponse")
            .field("api_base_url", &self.api_base_url)
            .field("key", &self.key)
            .field("plaintext_key_once", &"[REDACTED]")
            .finish()
    }
}

/// Request body for `PATCH /account/inference/keys/{id}`.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateInferenceKeyHttpRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub expires_at: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub limits: Option<Option<RoxKeyLimits>>,
}

/// Request body for `POST /account/inference/keys/{id}/rotate`.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateInferenceKeyHttpRequest {
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub expires_at: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub limits: Option<Option<RoxKeyLimits>>,
}

/// Response body for `PATCH /account/inference/keys/{id}` and `DELETE /account/inference/keys/{id}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InferenceKeyHttpResponse {
    pub key: InferenceKeyMetadata,
}

/// Middleware rejecting OmniRoute inference keys presented in `x-macro-user-api-key`
/// before any authorization lookup hits PostgreSQL or cache (T18).
async fn reject_inference_key_in_app_api_key_header(request: Request, next: Next) -> Response {
    if let Some(presented) = request
        .headers()
        .get(USER_API_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        && let Err(err) = validate_app_header_not_inference_key(presented)
    {
        return error_response(err);
    }

    next.run(request).await
}

fn error_response(err: InferenceKeyError) -> Response {
    let status = match &err {
        InferenceKeyError::DelegatedManagementForbidden
        | InferenceKeyError::ReauthRequired
        | InferenceKeyError::CrossDomainKeyRejected(_)
        | InferenceKeyError::Forbidden(_) => StatusCode::FORBIDDEN,
        InferenceKeyError::InvalidInput(_) => StatusCode::BAD_REQUEST,
        InferenceKeyError::NotFound(_) => StatusCode::NOT_FOUND,
        InferenceKeyError::Conflict(_) => StatusCode::CONFLICT,
        InferenceKeyError::ClaimGone(_) => StatusCode::GONE,
        InferenceKeyError::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
        InferenceKeyError::Unconfigured
        | InferenceKeyError::UpstreamUnauthorized(_)
        | InferenceKeyError::UpstreamUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        InferenceKeyError::UpstreamTimeout => StatusCode::GATEWAY_TIMEOUT,
    };

    let message = match &err {
        InferenceKeyError::UpstreamUnauthorized(_) | InferenceKeyError::UpstreamUnavailable(_) => {
            tracing::error!(code = err.code(), "OmniRoute Core upstream error");
            "inference key service is temporarily unavailable".to_owned()
        }
        InferenceKeyError::UpstreamTimeout => {
            tracing::warn!(code = err.code(), "OmniRoute Core request timed out");
            "inference key service timed out".to_owned()
        }
        other => other.to_string(),
    };

    (
        status,
        Json(InferenceKeyErrorResponse {
            code: err.code().to_owned(),
            message,
        }),
    )
        .into_response()
}

/// Reject key operations for closed or temporarily unavailable accounts.
///
/// Closed accounts cannot obtain or operate keys; suspended/pending accounts are
/// temporarily unavailable. Revocation stays allowed so teardown can always run.
/// Returns `None` when the account lifecycle record is absent (pre-lifecycle
/// accounts) or no pool is configured (unit tests without a database).
async fn reject_unavailable_account(db: Option<&PgPool>, account_id: Uuid) -> Option<Response> {
    let access = match account_access(db?, account_id).await {
        Ok(access) => access?,
        Err(err) => {
            tracing::error!(error = ?err, "failed to read account access for inference keys");
            return Some(
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    Json(InferenceKeyErrorResponse {
                        code: "account_unavailable".to_owned(),
                        message: "account status is temporarily unavailable".to_owned(),
                    }),
                )
                    .into_response(),
            );
        }
    };
    match access.status.as_str() {
        "active" => None,
        "closed" => Some(
            (
                StatusCode::FORBIDDEN,
                Json(InferenceKeyErrorResponse {
                    code: "account_closed".to_owned(),
                    message: "account is closed; inference keys cannot be obtained or operated"
                        .to_owned(),
                }),
            )
                .into_response(),
        ),
        _ => Some(
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(InferenceKeyErrorResponse {
                    code: "account_unavailable".to_owned(),
                    message:
                        "account is temporarily unavailable; inference keys cannot be operated"
                            .to_owned(),
                }),
            )
                .into_response(),
        ),
    }
}

fn apply_claim_no_store_headers(response: &mut Response) {
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
}

fn require_service<B, Auth>(
    state: &InferenceKeysRouterState<B, Auth>,
) -> Result<&InferenceKeyService<B>, InferenceKeyError> {
    state
        .service
        .as_deref()
        .ok_or(InferenceKeyError::Unconfigured)
}

async fn authorize_personal_caller<B, Auth>(
    state: &InferenceKeysRouterState<B, Auth>,
    user: &RoxUserAuthentication,
    headers: &HeaderMap,
) -> Result<InferenceKeyCaller, InferenceKeyError> {
    // Reject account managers, scoped agent runs, bots, harnesses, and internal service tokens.
    if matches!(
        user.origin,
        CredentialOrigin::AccountManager(_)
            | CredentialOrigin::ScopedMacroApiJwt
            | CredentialOrigin::Bot
            | CredentialOrigin::Harness
            | CredentialOrigin::Internal
    ) {
        return Err(InferenceKeyError::DelegatedManagementForbidden);
    }

    // Reject agent and routine program tokens as well as code-mode execution headers.
    if is_program_run(user.attribution(), headers) {
        return Err(InferenceKeyError::DelegatedManagementForbidden);
    }

    // Refuse any header attempting delegated access on behalf of another account or Team role.
    if FORBIDDEN_DELEGATION_HEADERS
        .iter()
        .any(|header| headers.contains_key(*header))
    {
        return Err(InferenceKeyError::DelegatedManagementForbidden);
    }

    let account_id = state
        .account_resolver
        .resolve_account_id(user)
        .await?
        .ok_or_else(|| InferenceKeyError::NotFound("account not found".to_owned()))?;

    Ok(InferenceKeyCaller::account_holder(account_id))
}

/// List metadata for the caller's personal inference keys (never returns secrets).
#[utoipa::path(
    get,
    path = "/account/inference/keys",
    operation_id = "list_inference_keys",
    responses(
        (status = 200, body = ListInferenceKeysHttpResponse),
        (status = 401, body = InferenceKeyErrorResponse),
        (status = 403, body = InferenceKeyErrorResponse),
        (status = 503, body = InferenceKeyErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn list_keys_handler<B, Auth>(
    State(state): State<InferenceKeysRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
) -> Response
where
    B: InferenceKeyBackend,
    Auth: RoxAuthorizationService,
{
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(err) => return error_response(err),
    };
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return error_response(err),
    };
    if let Some(response) = reject_unavailable_account(state.db.as_ref(), caller.account_id).await {
        return response;
    }

    match service.list_keys(&caller).await {
        Ok(keys) => (
            StatusCode::OK,
            Json(ListInferenceKeysHttpResponse {
                api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
                keys,
            }),
        )
            .into_response(),
        Err(err) => error_response(err),
    }
}

/// Create an additional personal inference key for the authenticated account holder.
#[utoipa::path(
    post,
    path = "/account/inference/keys",
    operation_id = "create_inference_key",
    request_body = CreateInferenceKeyHttpRequest,
    responses(
        (status = 201, body = InferenceKeyOperationHttpResponse),
        (status = 400, body = InferenceKeyErrorResponse),
        (status = 401, body = InferenceKeyErrorResponse),
        (status = 403, body = InferenceKeyErrorResponse),
        (status = 409, body = InferenceKeyErrorResponse),
        (status = 503, body = InferenceKeyErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn create_key_handler<B, Auth>(
    State(state): State<InferenceKeysRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Json(body): Json<CreateInferenceKeyHttpRequest>,
) -> Response
where
    B: InferenceKeyBackend,
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return error_response(err),
    };
    if let Some(response) = reject_unavailable_account(state.db.as_ref(), caller.account_id).await {
        return response;
    }
    if !state
        .effective_flags()
        .security_posture()
        .inference_key_issuance_allowed()
    {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(InferenceKeyErrorResponse {
                code: "inference_key_issuance_disabled".to_owned(),
                message: "inference key issuance is currently disabled".to_owned(),
            }),
        )
            .into_response();
    }
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(err) => return error_response(err),
    };

    let operation_id = body
        .operation_id
        .filter(|op| !op.trim().is_empty())
        .unwrap_or_else(|| Uuid::now_v7().to_string());

    match service
        .create_key(
            &caller,
            CreateInferenceKeyRequest {
                operation_id,
                slot: body.slot,
                name: body.name,
                expires_at: body.expires_at,
                limits: body.limits,
            },
        )
        .await
    {
        Ok(operation) => (
            StatusCode::CREATED,
            Json(InferenceKeyOperationHttpResponse {
                api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
                operation,
            }),
        )
            .into_response(),
        Err(err) => error_response(err),
    }
}

/// One-time reveal of an unclaimed personal inference key.
///
/// Always emits `Cache-Control: no-store`, `Pragma: no-cache`, and `X-Content-Type-Options: nosniff`
/// and never logs `plaintextKeyOnce`.
#[utoipa::path(
    post,
    path = "/account/inference/keys/{id}/claim",
    operation_id = "claim_inference_key",
    params(("id" = String, Path, description = "Inference key identifier")),
    responses(
        (status = 200, body = ClaimInferenceKeyHttpResponse),
        (status = 401, body = InferenceKeyErrorResponse),
        (status = 403, body = InferenceKeyErrorResponse),
        (status = 404, body = InferenceKeyErrorResponse),
        (status = 409, body = InferenceKeyErrorResponse),
        (status = 410, body = InferenceKeyErrorResponse),
        (status = 503, body = InferenceKeyErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn claim_key_handler<B, Auth>(
    State(state): State<InferenceKeysRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(key_id): Path<String>,
) -> Response
where
    B: InferenceKeyBackend,
    Auth: RoxAuthorizationService,
{
    let mut response = match require_service(&state) {
        Err(err) => error_response(err),
        Ok(service) => {
            match authorize_personal_caller(&state, &auth.authorization, &headers).await {
                Err(err) => error_response(err),
                Ok(caller) => {
                    if let Some(response) =
                        reject_unavailable_account(state.db.as_ref(), caller.account_id).await
                    {
                        return response;
                    }
                    match state
                        .reauth_verifier
                        .verify_fresh_reauth(&auth.authorization, &headers, caller.account_id)
                        .await
                    {
                        Err(err) => error_response(err),
                        Ok(reauth_verified) => {
                            match service
                                .claim_key_once(&caller, &key_id, reauth_verified)
                                .await
                            {
                                Ok(claimed) => (
                                    StatusCode::OK,
                                    Json(ClaimInferenceKeyHttpResponse {
                                        api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
                                        plaintext_key_once: claimed
                                            .expose_plaintext_once()
                                            .to_owned(),
                                        key: claimed.key,
                                    }),
                                )
                                    .into_response(),
                                Err(err) => error_response(err),
                            }
                        }
                    }
                }
            }
        }
    };

    apply_claim_no_store_headers(&mut response);
    response
}

/// Rotate an active personal inference key by `operation_id`, revoking the replaced key.
#[utoipa::path(
    post,
    path = "/account/inference/keys/{id}/rotate",
    operation_id = "rotate_inference_key",
    params(("id" = String, Path, description = "Inference key identifier")),
    request_body = RotateInferenceKeyHttpRequest,
    responses(
        (status = 200, body = InferenceKeyOperationHttpResponse),
        (status = 400, body = InferenceKeyErrorResponse),
        (status = 401, body = InferenceKeyErrorResponse),
        (status = 403, body = InferenceKeyErrorResponse),
        (status = 404, body = InferenceKeyErrorResponse),
        (status = 409, body = InferenceKeyErrorResponse),
        (status = 503, body = InferenceKeyErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn rotate_key_handler<B, Auth>(
    State(state): State<InferenceKeysRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(key_id): Path<String>,
    Json(body): Json<RotateInferenceKeyHttpRequest>,
) -> Response
where
    B: InferenceKeyBackend,
    Auth: RoxAuthorizationService,
{
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return error_response(err),
    };
    if let Some(response) = reject_unavailable_account(state.db.as_ref(), caller.account_id).await {
        return response;
    }
    if !state
        .effective_flags()
        .security_posture()
        .inference_key_issuance_allowed()
    {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(InferenceKeyErrorResponse {
                code: "inference_key_issuance_disabled".to_owned(),
                message: "inference key issuance is currently disabled".to_owned(),
            }),
        )
            .into_response();
    }
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(err) => return error_response(err),
    };

    let operation_id = body
        .operation_id
        .filter(|op| !op.trim().is_empty())
        .unwrap_or_else(|| Uuid::now_v7().to_string());

    match service
        .rotate_key(
            &caller,
            &key_id,
            RotateInferenceKeyRequest {
                operation_id,
                name: body.name,
                expires_at: body.expires_at,
                limits: body.limits,
            },
        )
        .await
    {
        Ok(operation) => (
            StatusCode::OK,
            Json(InferenceKeyOperationHttpResponse {
                api_base_url: ROX_INFERENCE_API_BASE_URL.to_owned(),
                operation,
            }),
        )
            .into_response(),
        Err(err) => error_response(err),
    }
}

/// Update name, expiration, or limits on a personal inference key.
#[utoipa::path(
    patch,
    path = "/account/inference/keys/{id}",
    operation_id = "update_inference_key",
    params(("id" = String, Path, description = "Inference key identifier")),
    request_body = UpdateInferenceKeyHttpRequest,
    responses(
        (status = 200, body = InferenceKeyHttpResponse),
        (status = 400, body = InferenceKeyErrorResponse),
        (status = 401, body = InferenceKeyErrorResponse),
        (status = 403, body = InferenceKeyErrorResponse),
        (status = 404, body = InferenceKeyErrorResponse),
        (status = 409, body = InferenceKeyErrorResponse),
        (status = 503, body = InferenceKeyErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn update_key_handler<B, Auth>(
    State(state): State<InferenceKeysRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(key_id): Path<String>,
    Json(body): Json<UpdateInferenceKeyHttpRequest>,
) -> Response
where
    B: InferenceKeyBackend,
    Auth: RoxAuthorizationService,
{
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(err) => return error_response(err),
    };
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return error_response(err),
    };
    if let Some(response) = reject_unavailable_account(state.db.as_ref(), caller.account_id).await {
        return response;
    }

    match service
        .update_key(
            &caller,
            &key_id,
            UpdateInferenceKeyRequest {
                name: body.name,
                expires_at: body.expires_at,
                limits: body.limits,
            },
        )
        .await
    {
        Ok(key) => (StatusCode::OK, Json(InferenceKeyHttpResponse { key })).into_response(),
        Err(err) => error_response(err),
    }
}

/// Revoke a personal inference key owned by the authenticated account holder.
#[utoipa::path(
    delete,
    path = "/account/inference/keys/{id}",
    operation_id = "revoke_inference_key",
    params(("id" = String, Path, description = "Inference key identifier")),
    responses(
        (status = 200, body = InferenceKeyHttpResponse),
        (status = 401, body = InferenceKeyErrorResponse),
        (status = 403, body = InferenceKeyErrorResponse),
        (status = 404, body = InferenceKeyErrorResponse),
        (status = 503, body = InferenceKeyErrorResponse),
    )
)]
#[tracing::instrument(skip_all)]
pub async fn revoke_key_handler<B, Auth>(
    State(state): State<InferenceKeysRouterState<B, Auth>>,
    auth: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    Path(key_id): Path<String>,
) -> Response
where
    B: InferenceKeyBackend,
    Auth: RoxAuthorizationService,
{
    let service = match require_service(&state) {
        Ok(s) => s,
        Err(err) => return error_response(err),
    };
    let caller = match authorize_personal_caller(&state, &auth.authorization, &headers).await {
        Ok(c) => c,
        Err(err) => return error_response(err),
    };

    match service.revoke_key(&caller, &key_id).await {
        Ok(key) => (StatusCode::OK, Json(InferenceKeyHttpResponse { key })).into_response(),
        Err(err) => error_response(err),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use bot_id::BotId;
    use rootcause::Report;
    use rox_authorization_core::models::{
        AuthorizedUserApiKey, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
        ValidatedIdentity,
    };
    use serde_json::json;
    use shared_types::user::UserContext;
    use tower::ServiceExt;
    use wiremock::MockServer;

    use crate::service::inference_keys::{
        EnsureDefaultKeyRequest, OmniRouteCoreConfig, RoxKeyOperationState, RoxKeyStatus,
        test_support::MockCoreResponder,
    };

    use super::*;

    const CORE_TOKEN: &str = "core-http-test-token";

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
        async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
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
                "session-a" | "session-a-device1" | "session-a-device2" => {
                    Ok(ValidatedCredential::session(user_context("alice@rox.one")))
                }
                "session-b" => Ok(ValidatedCredential::session(user_context("bob@rox.one"))),
                "agent-a" => Ok(ValidatedCredential {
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
                "scoped-a" => Ok(ValidatedCredential {
                    origin: CredentialOrigin::ScopedMacroApiJwt,
                    identity: ValidatedIdentity {
                        agent_id: None,
                        agent_via: None,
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

    struct StaticReauthVerifier {
        allow: bool,
    }

    #[async_trait]
    impl ReauthVerifier for StaticReauthVerifier {
        async fn verify_fresh_reauth(
            &self,
            user: &RoxUserAuthentication,
            _headers: &HeaderMap,
            _account_id: Uuid,
        ) -> Result<bool, InferenceKeyError> {
            Ok(self.allow && user.is_human_session())
        }
    }

    async fn build_test_app_with_options(
        account_a: Uuid,
        account_b: Uuid,
        reauth_verifier: Arc<dyn ReauthVerifier>,
        flags: RoxAccountFlags,
        db: Option<PgPool>,
    ) -> (
        Router,
        Arc<InferenceKeyService<OmniRouteCoreClient>>,
        MockCoreResponder,
        TestAuthService,
        MockServer,
    ) {
        let server = MockServer::start().await;
        let mock = MockCoreResponder::new(CORE_TOKEN);
        mock.mount_on(&server).await;

        let client = OmniRouteCoreClient::new(OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN))
            .expect("core client");
        let service = Arc::new(InferenceKeyService::new(client));
        let auth_service = TestAuthService::new();

        let mut accounts = HashMap::new();
        accounts.insert("macro|alice@rox.one".to_owned(), account_a);
        accounts.insert("macro|bob@rox.one".to_owned(), account_b);

        let mut state = InferenceKeysRouterState::new(
            service.clone(),
            RoxAuthorizationState::new(Arc::new(auth_service.clone())),
            Arc::new(MapAccountResolver { accounts }),
            reauth_verifier,
        )
        .with_flags_override(flags);
        if let Some(db) = db {
            state = state.with_db(db);
        }

        let app: Router = router(state);
        (app, service, mock, auth_service, server)
    }

    async fn build_test_app(
        account_a: Uuid,
        account_b: Uuid,
        reauth_verified: bool,
    ) -> (
        Router,
        Arc<InferenceKeyService<OmniRouteCoreClient>>,
        MockCoreResponder,
        TestAuthService,
        MockServer,
    ) {
        build_test_app_with_options(
            account_a,
            account_b,
            Arc::new(StaticReauthVerifier {
                allow: reauth_verified,
            }),
            RoxAccountFlags::all_enabled(),
            None,
        )
        .await
    }

    #[tokio::test]
    async fn t17_http_concurrent_claim_sets_no_store_headers_and_reveals_secret_strictly_once() {
        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        let (app, service, _mock, _auth, _server) =
            build_test_app(account_a, account_b, true).await;

        let op = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-http-t17-0001".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("issue default key");
        let key_id = op.key_id.expect("default key id");

        let claim_req_1 = HttpRequest::post(format!("/account/inference/keys/{key_id}/claim"))
            .header("authorization", "Bearer session-a")
            .body(Body::empty())
            .expect("req 1");
        let claim_req_2 = HttpRequest::post(format!("/account/inference/keys/{key_id}/claim"))
            .header("authorization", "Bearer session-a")
            .body(Body::empty())
            .expect("req 2");

        let (res_1, res_2) =
            tokio::join!(app.clone().oneshot(claim_req_1), app.oneshot(claim_req_2));
        let res_1 = res_1.expect("http response 1");
        let res_2 = res_2.expect("http response 2");

        // Both winner and loser MUST carry strict anti-caching headers.
        for resp in [&res_1, &res_2] {
            assert_eq!(
                resp.headers()
                    .get(CACHE_CONTROL)
                    .and_then(|v| v.to_str().ok()),
                Some("no-store")
            );
            assert_eq!(
                resp.headers().get(PRAGMA).and_then(|v| v.to_str().ok()),
                Some("no-cache")
            );
            assert_eq!(
                resp.headers()
                    .get(X_CONTENT_TYPE_OPTIONS)
                    .and_then(|v| v.to_str().ok()),
                Some("nosniff")
            );
        }

        let statuses = [res_1.status(), res_2.status()];
        assert!(statuses.contains(&StatusCode::OK));
        assert!(statuses.contains(&StatusCode::CONFLICT));

        let winner_resp = if res_1.status() == StatusCode::OK {
            res_1
        } else {
            res_2
        };
        let bytes = axum::body::to_bytes(winner_resp.into_body(), usize::MAX)
            .await
            .expect("read body");
        let claimed: ClaimInferenceKeyHttpResponse =
            serde_json::from_slice(&bytes).expect("decode claim response");
        assert_eq!(claimed.api_base_url, ROX_INFERENCE_API_BASE_URL);
        assert!(claimed.plaintext_key_once.starts_with("ROX_"));

        let debug = format!("{claimed:?}");
        assert!(!debug.contains(&claimed.plaintext_key_once));
        assert!(debug.contains("[REDACTED]"));
    }

    #[tokio::test]
    async fn t18_http_rejects_cross_key_program_agent_delegation_and_foreign_owner() {
        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        let (app, service, mock, auth, _server) = build_test_app(account_a, account_b, true).await;

        let op = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-http-t18-0001".to_owned(),
                    name: Some("Alice key".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("alice default key");
        let key_a_id = op.key_id.expect("alice key id");

        // 1. Model inference key presented in `x-macro-user-api-key` MUST be rejected BEFORE DB/authorizer lookup.
        for inference_key in [
            "sk-rox-0123456789abcdef",
            "ROX_secret_default_1_abcdef123456",
            "or_0123456789abcdef",
            "omni_0123456789abcdef",
        ] {
            let resp = app
                .clone()
                .oneshot(
                    HttpRequest::get("/account/inference/keys")
                        .header(USER_API_KEY_HEADER, inference_key)
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        }
        assert_eq!(
            auth.api_key_lookups.load(Ordering::SeqCst),
            0,
            "inference keys in x-macro-user-api-key must never hit user API key lookup"
        );

        // 2. Agent/program token and scoped agent token are refused with 403.
        for token in ["agent-a", "scoped-a"] {
            let resp = app
                .clone()
                .oneshot(
                    HttpRequest::get("/account/inference/keys")
                        .header("authorization", format!("Bearer {token}"))
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        }

        // 3. Code-mode execution header and delegation headers are refused with 403.
        let code_mode_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(code_mode_resp.status(), StatusCode::FORBIDDEN);

        let delegated_header_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-b")
                    .header("x-rox-target-account-id", account_a.to_string())
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(delegated_header_resp.status(), StatusCode::FORBIDDEN);

        // 4. Client trying to inject `accountId` in JSON body is rejected by deny_unknown_fields.
        let injected_body_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/inference/keys")
                    .header("authorization", "Bearer session-b")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "accountId": account_a, "name": "hijack" }).to_string(),
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert!(
            injected_body_resp.status() == StatusCode::UNPROCESSABLE_ENTITY
                || injected_body_resp.status() == StatusCode::BAD_REQUEST
        );

        // 5. Foreign user B attempting to delete user A's key is rejected and A's key stays active.
        let foreign_delete_resp = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/inference/keys/{key_a_id}"))
                    .header("authorization", "Bearer session-b")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert!(
            foreign_delete_resp.status() == StatusCode::FORBIDDEN
                || foreign_delete_resp.status() == StatusCode::NOT_FOUND
        );
        assert!(mock.is_key_active(&key_a_id));
    }

    #[tokio::test]
    async fn t19_http_revoke_keeps_default_key_revoked_and_lists_only_metadata() {
        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        let (app, service, mock, _auth, _server) = build_test_app(account_a, account_b, true).await;

        let op = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-http-t19-0001".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("issue default key");
        let key_id = op.key_id.expect("default key id");

        // Owner revokes via HTTP DELETE /account/inference/keys/{id}.
        let delete_resp = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/inference/keys/{key_id}"))
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(delete_resp.status(), StatusCode::OK);
        let deleted_bytes = axum::body::to_bytes(delete_resp.into_body(), usize::MAX)
            .await
            .expect("read body");
        let deleted: InferenceKeyHttpResponse =
            serde_json::from_slice(&deleted_bytes).expect("decode deleted key");
        assert_eq!(deleted.key.status, RoxKeyStatus::Revoked);

        // Replayed activation / re-login MUST NOT create a new default key.
        let replayed = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-http-t19-relogin-0002".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("replayed activation");
        assert_eq!(replayed.state, RoxKeyOperationState::Revoked);
        assert_eq!(mock.total_created_keys(), 1);

        // GET /account/inference/keys returns only safe metadata and shows revoked status.
        let list_resp = app
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(list_resp.status(), StatusCode::OK);
        let list_bytes = axum::body::to_bytes(list_resp.into_body(), usize::MAX)
            .await
            .expect("read body");
        let list_text = String::from_utf8_lossy(&list_bytes);
        assert!(!list_text.contains("ROX_secret_"));
        let listed: ListInferenceKeysHttpResponse =
            serde_json::from_slice(&list_bytes).expect("decode list");
        assert_eq!(listed.api_base_url, ROX_INFERENCE_API_BASE_URL);
        assert_eq!(listed.keys.len(), 1);
        assert_eq!(listed.keys[0].status, RoxKeyStatus::Revoked);
        assert!(!listed.keys[0].claimable);
    }

    #[tokio::test]
    async fn p2_1_key_issuance_flag_blocks_create_and_rotate_while_allowing_list_and_revoke() {
        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        let mut flags = RoxAccountFlags::all_enabled();
        flags.inference_key_issuance_enabled = false;

        let (app, service, mock, _auth, _server) = build_test_app_with_options(
            account_a,
            account_b,
            Arc::new(StaticReauthVerifier { allow: true }),
            flags,
            None,
        )
        .await;

        let op = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-p2-1-seed".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("seed key");
        let key_id = op.key_id.expect("seeded key id");
        assert_eq!(mock.total_created_keys(), 1);

        // POST /account/inference/keys must be blocked with 503 before touching Core.
        let create_resp = app
            .clone()
            .oneshot(
                HttpRequest::post("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "name": "blocked-key" }).to_string()))
                    .expect("create req"),
            )
            .await
            .expect("create resp");
        assert_eq!(create_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let create_err: InferenceKeyErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(create_resp.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode create error");
        assert_eq!(create_err.code, "inference_key_issuance_disabled");
        assert_eq!(mock.total_created_keys(), 1);

        // POST /account/inference/keys/{id}/rotate must also be blocked with 503 before touching Core.
        let rotate_resp = app
            .clone()
            .oneshot(
                HttpRequest::post(format!("/account/inference/keys/{key_id}/rotate"))
                    .header("authorization", "Bearer session-a")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "name": "rotated" }).to_string()))
                    .expect("rotate req"),
            )
            .await
            .expect("rotate resp");
        assert_eq!(rotate_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let rotate_err: InferenceKeyErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(rotate_resp.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode rotate error");
        assert_eq!(rotate_err.code, "inference_key_issuance_disabled");
        assert_eq!(mock.total_created_keys(), 1);

        // Unbreakable security invariants: GET (list) and DELETE (revoke) remain allowed.
        let list_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("list req"),
            )
            .await
            .expect("list resp");
        assert_eq!(list_resp.status(), StatusCode::OK);

        let revoke_resp = app
            .oneshot(
                HttpRequest::delete(format!("/account/inference/keys/{key_id}"))
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("revoke req"),
            )
            .await
            .expect("revoke resp");
        assert_eq!(revoke_resp.status(), StatusCode::OK);
        assert!(!mock.is_key_active(&key_id));
    }

    #[tokio::test]
    #[allow(
        clippy::disallowed_methods,
        reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for rox_session_stepups"
    )]
    async fn p1_2_claim_rejects_different_session_even_when_account_passkey_used_now() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
        )
        .bind(account_a)
        .execute(&pool)
        .await
        .expect("insert account");

        // Seed an active passkey with `last_used_at = NOW()` (e.g., from Device 1).
        let cred_row_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO webauthn_credentials (
                id, account_id, credential_id, public_key_cose, sign_count,
                backup_eligible, backup_state, transports, label, last_used_at
            )
            VALUES ($1, $2, $3, $4, 1, FALSE, FALSE, ARRAY[]::TEXT[], 'Device 1', NOW())
            "#,
        )
        .bind(cred_row_id)
        .bind(account_a)
        .bind(format!("cred-{account_a}").into_bytes())
        .bind(vec![0xa0u8])
        .execute(&pool)
        .await
        .expect("insert passkey with last_used_at = NOW()");

        // Record session step-up ONLY for Device 1 (`session-a-device1`), NOT for Device 2.
        let device1_fp =
            crate::service::webauthn::session_stepup_fingerprint_for_token("session-a-device1");
        crate::service::webauthn::record_session_stepup(
            &pool,
            &device1_fp,
            account_a,
            chrono::Duration::seconds(crate::service::webauthn::SESSION_STEPUP_TTL_SECONDS),
        )
        .await
        .expect("record device 1 stepup");

        let (app, service, _mock, _auth, _server) = build_test_app_with_options(
            account_a,
            account_b,
            Arc::new(PgReauthVerifier::new(pool.clone())),
            RoxAccountFlags::all_enabled(),
            None,
        )
        .await;

        let op = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-p1-2-session-bound".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("seed default key");
        let key_id = op.key_id.expect("key id");

        // Device 2 (different session token for the SAME account) MUST be rejected with 403
        // even though `webauthn_credentials.last_used_at = NOW()`!
        let device2_resp = app
            .clone()
            .oneshot(
                HttpRequest::post(format!("/account/inference/keys/{key_id}/claim"))
                    .header("authorization", "Bearer session-a-device2")
                    .body(Body::empty())
                    .expect("device 2 claim req"),
            )
            .await
            .expect("device 2 claim resp");
        assert_eq!(device2_resp.status(), StatusCode::FORBIDDEN);
        let err_body: InferenceKeyErrorResponse = serde_json::from_slice(
            &axum::body::to_bytes(device2_resp.into_body(), usize::MAX)
                .await
                .expect("bytes"),
        )
        .expect("decode 403 body");
        assert_eq!(err_body.code, "reauth_required");

        // Device 1 (the session that actually completed passkey step-up) succeeds with 200 OK.
        let device1_resp = app
            .oneshot(
                HttpRequest::post(format!("/account/inference/keys/{key_id}/claim"))
                    .header("authorization", "Bearer session-a-device1")
                    .body(Body::empty())
                    .expect("device 1 claim req"),
            )
            .await
            .expect("device 1 claim resp");
        assert_eq!(device1_resp.status(), StatusCode::OK);

        // Cleanup.
        sqlx::query("DELETE FROM rox_session_stepups WHERE account_id = $1")
            .bind(account_a)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM webauthn_credentials WHERE id = $1")
            .bind(cred_row_id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_a)
            .execute(&pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    #[allow(
        clippy::disallowed_methods,
        reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for accounts"
    )]
    async fn u8_closed_account_cannot_operate_keys_but_can_revoke() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = PgPool::connect(&database_url)
            .await
            .expect("connect to test PostgreSQL");

        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        for id in [account_a, account_b] {
            sqlx::query(
                "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
            )
            .bind(id)
            .execute(&pool)
            .await
            .expect("insert account");
        }

        let (app, service, mock, _auth, _server) = build_test_app_with_options(
            account_a,
            account_b,
            Arc::new(StaticReauthVerifier { allow: true }),
            RoxAccountFlags::all_enabled(),
            Some(pool.clone()),
        )
        .await;

        let op = service
            .ensure_default_key(
                &InferenceKeyCaller::account_holder(account_a),
                EnsureDefaultKeyRequest {
                    operation_id: "op-u8-closed-guard-seed".to_owned(),
                    name: Some("default".to_owned()),
                    expires_at: None,
                    limits: None,
                },
            )
            .await
            .expect("seed key");
        let key_id = op.key_id.expect("seeded key id");

        async fn error_code(resp: Response) -> (StatusCode, String) {
            let status = resp.status();
            let body: InferenceKeyErrorResponse = serde_json::from_slice(
                &axum::body::to_bytes(resp.into_body(), usize::MAX)
                    .await
                    .expect("bytes"),
            )
            .expect("decode error");
            (status, body.code)
        }

        // Closed accounts cannot obtain or operate keys.
        sqlx::query("UPDATE accounts SET status = 'closed' WHERE id = $1")
            .bind(account_a)
            .execute(&pool)
            .await
            .expect("close account");

        let list_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("list req"),
            )
            .await
            .expect("list resp");
        assert_eq!(
            error_code(list_resp).await,
            (StatusCode::FORBIDDEN, "account_closed".to_owned())
        );

        for req in [
            HttpRequest::post("/account/inference/keys")
                .header("authorization", "Bearer session-a")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "name": "blocked-key" }).to_string()))
                .expect("create req"),
            HttpRequest::post(format!("/account/inference/keys/{key_id}/claim"))
                .header("authorization", "Bearer session-a")
                .body(Body::empty())
                .expect("claim req"),
            HttpRequest::post(format!("/account/inference/keys/{key_id}/rotate"))
                .header("authorization", "Bearer session-a")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "name": "rotated" }).to_string()))
                .expect("rotate req"),
            HttpRequest::patch(format!("/account/inference/keys/{key_id}"))
                .header("authorization", "Bearer session-a")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "name": "renamed" }).to_string()))
                .expect("update req"),
        ] {
            let resp = app.clone().oneshot(req).await.expect("resp");
            assert_eq!(
                error_code(resp).await,
                (StatusCode::FORBIDDEN, "account_closed".to_owned())
            );
        }
        // Nothing reached Core: only the seeded key exists and it stays active.
        assert_eq!(mock.total_created_keys(), 1);
        assert!(mock.is_key_active(&key_id));

        // Revocation stays allowed so teardown can always run.
        let revoke_resp = app
            .clone()
            .oneshot(
                HttpRequest::delete(format!("/account/inference/keys/{key_id}"))
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("revoke req"),
            )
            .await
            .expect("revoke resp");
        assert_eq!(revoke_resp.status(), StatusCode::OK);
        assert!(!mock.is_key_active(&key_id));

        // Temporarily unavailable (suspended) accounts get 503, not 403.
        sqlx::query("UPDATE accounts SET status = 'suspended' WHERE id = $1")
            .bind(account_a)
            .execute(&pool)
            .await
            .expect("suspend account");
        let suspended_resp = app
            .clone()
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("list req"),
            )
            .await
            .expect("list resp");
        assert_eq!(
            error_code(suspended_resp).await,
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "account_unavailable".to_owned()
            )
        );

        // Active accounts keep working.
        sqlx::query("UPDATE accounts SET status = 'active' WHERE id = $1")
            .bind(account_a)
            .execute(&pool)
            .await
            .expect("reactivate account");
        let active_resp = app
            .oneshot(
                HttpRequest::get("/account/inference/keys")
                    .header("authorization", "Bearer session-a")
                    .body(Body::empty())
                    .expect("list req"),
            )
            .await
            .expect("list resp");
        assert_eq!(active_resp.status(), StatusCode::OK);

        // Cleanup.
        for id in [account_a, account_b] {
            sqlx::query("DELETE FROM accounts WHERE id = $1")
                .bind(id)
                .execute(&pool)
                .await
                .unwrap();
        }
    }
}
