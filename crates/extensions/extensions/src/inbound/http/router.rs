//! Thin HTTP mapping: human session and CSRF at the edge, profile access in [`super::access`],
//! product rules behind [`ExtensionLifecycle`] and [`ExtensionAuthority`].
use super::{
    access::{Need, require},
    model::*,
    ports::{Caller, ErrorCode, ExtensionAuthority, ExtensionLifecycle, PortError},
};
use crate::domain::bot_template::TemplateBot;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, Path, Query, State},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware::{Next, from_fn, map_response},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use rox_authorization_core::{models::CredentialAttribution, ports::RoxAuthorizationService};
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use std::sync::Arc;
use uuid::Uuid;

/// CSRF marker header: every non-GET request sends `x-rox-extensions: 1`.
pub const CSRF_HEADER: &str = "x-rox-extensions";
/// Largest accepted request body.
const BODY_LIMIT: usize = 64 * 1024;
/// Longest accepted package id, digest or capability name.
const MAX_TOKEN_LEN: usize = 128;
/// Most bot parts one update may name: every automation, the instructions and the skills.
const MAX_BOT_PARTS: usize = extension_manifest::MAX_TEMPLATE_AUTOMATIONS + 2;

/// Composition-owned services and the shared credential boundary.
pub struct ExtensionRouterState<A> {
    /// Lifecycle service (role P3).
    pub lifecycle: Arc<dyn ExtensionLifecycle>,
    /// Authority service (role P4).
    pub authority: Arc<dyn ExtensionAuthority>,
    /// Shared Rox credential-validation boundary.
    pub authorization: RoxAuthorizationState<A>,
}
impl<A> Clone for ExtensionRouterState<A> {
    fn clone(&self) -> Self {
        Self {
            lifecycle: self.lifecycle.clone(),
            authority: self.authority.clone(),
            authorization: self.authorization.clone(),
        }
    }
}
impl<A> FromRef<ExtensionRouterState<A>> for RoxAuthorizationState<A> {
    fn from_ref(state: &ExtensionRouterState<A>) -> Self {
        state.authorization.clone()
    }
}

/// Build the management routes with CSRF and `private, no-store` on every response.
/// The host nests the result under `/extensions`.
pub fn router<A: RoxAuthorizationService, T: Send + Sync + 'static>(
    state: ExtensionRouterState<A>,
) -> Router<T> {
    Router::new()
        .route("/catalog", get(catalog::<A>))
        .route("/catalog/{package}", get(package_detail::<A>))
        .route("/effective", get(effective::<A>))
        .route("/test-bundles/{package}/{version}", get(test_bundle::<A>))
        .route("/safe-mode", get(safe_mode::<A>).post(enter_safe_mode::<A>))
        .route("/safe-mode/exit", post(exit_safe_mode::<A>))
        .route("/bots", get(template_bots::<A>))
        .route("/bots/{bot}/update", post(update_template_bot::<A>))
        .route("/profiles", get(profiles::<A>))
        .route("/profiles/{profile}/plans", post(plan::<A>))
        .route(
            "/profiles/{profile}/plans/{plan}/consent",
            post(consent::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/install",
            post(install::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/enable",
            post(enable::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/disable",
            post(disable::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/update",
            post(update::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/rollback",
            post(rollback::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/remove",
            post(remove::<A>),
        )
        .route("/profiles/{profile}/permissions", get(permissions::<A>))
        .route(
            "/profiles/{profile}/packages/{package}/permissions/revoke",
            post(revoke::<A>),
        )
        .route("/profiles/{profile}/diagnostics", get(diagnostics::<A>))
        .route(
            "/profiles/{profile}/diagnostics/reports",
            post(record_health_report::<A>),
        )
        .route(
            "/profiles/{profile}/slot-holders",
            get(slot_holders::<A>).put(set_slot_holder::<A>),
        )
        .route("/packs", get(packs::<A>))
        .route("/profiles/{profile}/packs/plan", post(plan_pack::<A>))
        .route(
            "/profiles/{profile}/theme",
            get(active_theme::<A>).put(set_active_theme::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/contributions",
            get(contribution_toggles::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/contributions/{contribution}",
            put(set_contribution_toggle::<A>),
        )
        .route("/profiles/{profile}/audit", get(audit::<A>))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(from_fn(csrf))
        .layer(map_response(no_store))
        .with_state(state)
}

pub(super) async fn csrf(request: axum::extract::Request, next: Next) -> Response {
    let safe = matches!(
        *request.method(),
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
    );
    let headers = request.headers();
    let marked = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        == Some("1");
    let cross_site = headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
        == Some("cross-site");
    if !safe && (!marked || cross_site) {
        return (
            StatusCode::FORBIDDEN,
            Json(Failure {
                code: ErrorCode::Forbidden,
            }),
        )
            .into_response();
    }
    next.run(request).await
}

/// Rejected JSON (400, 415, 422) becomes the fixed `invalid_input` body; every response is
/// `private, no-store`.
async fn no_store(mut response: Response) -> Response {
    if matches!(
        response.status(),
        StatusCode::BAD_REQUEST
            | StatusCode::UNPROCESSABLE_ENTITY
            | StatusCode::UNSUPPORTED_MEDIA_TYPE
            | StatusCode::PAYLOAD_TOO_LARGE
    ) {
        *response.status_mut() = StatusCode::BAD_REQUEST;
        *response.body_mut() = Json(Failure {
            code: ErrorCode::InvalidInput,
        })
        .into_response()
        .into_body();
        response.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        response
            .headers_mut()
            .remove(axum::http::header::CONTENT_LENGTH);
    }
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

/// Sanitized failure mapped to an HTTP status and a fixed code.
#[derive(Debug, thiserror::Error)]
#[error("{error}")]
pub struct ApiError {
    error: PortError,
    /// The refusal is about the credential kind, not a resource: answer 403 with the code as is.
    /// Concealment (`forbidden` as `not_found`) applies only to resource lookups.
    credential: bool,
}
impl From<PortError> for ApiError {
    fn from(error: PortError) -> Self {
        Self {
            error,
            credential: false,
        }
    }
}
impl From<ErrorCode> for ApiError {
    fn from(code: ErrorCode) -> Self {
        Self::from(PortError::from(code))
    }
}
impl ApiError {
    /// A program credential refused on a person-only route: 403 `forbidden` or
    /// `program_cannot_consent`, never concealed as `not_found`.
    fn credential(code: ErrorCode) -> Self {
        Self {
            error: code.into(),
            credential: true,
        }
    }

    /// Status and wire code. `forbidden` from a port is concealed as `not_found`, so a caller
    /// cannot tell a foreign profile from a missing one.
    pub fn status_and_code(code: ErrorCode) -> (StatusCode, ErrorCode) {
        use ErrorCode::*;
        match code {
            NotFound | Forbidden => (StatusCode::NOT_FOUND, NotFound),
            UnknownPackage | ReleaseUnknown => (StatusCode::NOT_FOUND, code),
            ProgramCannotConsent | PolicyDenied => (StatusCode::FORBIDDEN, code),
            InvalidInput => (StatusCode::BAD_REQUEST, code),
            HostUnavailable | CatalogStale | CatalogUntrusted => {
                (StatusCode::SERVICE_UNAVAILABLE, code)
            }
            ConsentMissing
            | ReleaseRevoked
            | ReleaseNotBundled
            | IntegrityFailed
            | PlanStale
            | PlanExpired
            | IdempotencyKeyReused
            | OperationInProgress
            | TooLate
            | HasDependents
            | NotInstalled
            | NoPreviousVersion
            | DependencyMissing
            | DependencyVersionOutOfRange
            | DependencyCycle
            | ConflictDeclared
            | CapabilityUnknown
            | CapabilityUnavailable
            | SdkTooOld
            | SdkTooNew
            | RoxTooOld
            | RoxTooNew
            | PlatformUnsupported
            | BotLimitReached
            | Cancelled => (StatusCode::CONFLICT, code),
        }
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = if self.credential {
            (StatusCode::FORBIDDEN, self.error.code)
        } else {
            Self::status_and_code(self.error.code)
        };
        (status, Json(Failure { code })).into_response()
    }
}

/// The person behind the request. API tokens, user keys, bots and agent-attributed sessions are
/// programs: every management route refuses them.
fn caller<A: RoxAuthorizationService>(
    user: RoxAuthorizationExtractor<A, UserOnly>,
    refusal: ErrorCode,
) -> Result<Caller, ApiError> {
    // `is_human_session` refuses API tokens, bots and agent-attributed sessions, but passes a session signed
    // for a routine (`routine_id` set, no `agent_id`). A routine is a program: only `Person` attribution passes.
    if !user.authorization.is_human_session()
        || user.authorization.attribution() != CredentialAttribution::Person
    {
        return Err(ApiError::credential(refusal));
    }
    Ok(Caller {
        user_id: user.authorization.rox_user_id,
    })
}

fn valid_token(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_TOKEN_LEN && !value.chars().any(char::is_control)
}

fn check(condition: bool) -> Result<(), ApiError> {
    if condition {
        Ok(())
    } else {
        Err(ErrorCode::InvalidInput.into())
    }
}

#[utoipa::path(operation_id = "extensions_catalog", get, path = "/extensions/catalog", params(CatalogQuery), responses((status = 200, body = CatalogPage), (status = 403, body = Failure), (status = 404, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Search the catalog of packages this build contains and the signed index allows.
#[tracing::instrument(skip_all, err, name = "extensions.catalog", fields(profile_id = ?query.profile_id, shown = tracing::field::Empty))]
pub async fn catalog<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Query(query): Query<CatalogQuery>,
) -> Result<Json<CatalogPage>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(query.query.as_deref().is_none_or(|text| text.len() <= 200))?;
    if let Some(profile) = query.profile_id {
        require(
            &*state.lifecycle,
            &*state.authority,
            &caller,
            profile,
            Need::Read,
        )
        .await?;
    }
    let page = state.lifecycle.catalog(&caller, query).await?;
    tracing::Span::current().record("shown", page.shown);
    Ok(Json(page))
}

#[utoipa::path(operation_id = "extensions_package", get, path = "/extensions/catalog/{package}", params(("package" = String, Path), PackageQuery), responses((status = 200, body = PackageDetail), (status = 403, body = Failure), (status = 404, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Read one package card, with install and grant state when a profile is given.
#[tracing::instrument(skip_all, err, name = "extensions.package", fields(package_id = %package, profile_id = ?query.profile_id))]
pub async fn package_detail<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(package): Path<String>,
    Query(query): Query<PackageQuery>,
) -> Result<Json<PackageDetail>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&package))?;
    if let Some(profile) = query.profile_id {
        require(
            &*state.lifecycle,
            &*state.authority,
            &caller,
            profile,
            Need::Read,
        )
        .await?;
    }
    Ok(Json(
        state
            .lifecycle
            .package(&caller, &package, query.profile_id)
            .await?,
    ))
}

#[utoipa::path(operation_id = "extensions_effective", get, path = "/extensions/effective", responses((status = 200, body = EffectiveSet), (status = 403, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Resolve the caller's effective set of enabled, policy-admitted packages (team installs win over personal).
#[tracing::instrument(skip_all, err, name = "extensions.effective", fields(count = tracing::field::Empty))]
pub async fn effective<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<EffectiveSet>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    let set = state.lifecycle.effective(&caller).await?;
    tracing::Span::current().record("count", set.packages.len());
    Ok(Json(set))
}

#[utoipa::path(operation_id = "extensions_test_bundle", get, path = "/extensions/test-bundles/{package}/{version}", params(("package" = String, Path), ("version" = String, Path)), responses((status = 200, body = TestBundleView), (status = 403, body = Failure), (status = 404, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Read the web code of the locally signed test bundle, when the caller has it enabled.
#[tracing::instrument(skip_all, err, name = "extensions.test_bundle", fields(package = %package, version = %version))]
pub async fn test_bundle<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((package, version)): Path<(String, String)>,
) -> Result<Json<TestBundleView>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&package) && valid_token(&version))?;
    Ok(Json(
        state
            .lifecycle
            .test_bundle(&caller, &package, &version)
            .await?,
    ))
}

#[utoipa::path(operation_id = "extensions_safe_mode", get, path = "/extensions/safe-mode", responses((status = 200, body = SafeModeState), (status = 403, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Read the caller's safe mode record.
#[tracing::instrument(skip_all, err, name = "extensions.safe_mode")]
pub async fn safe_mode<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<SafeModeState>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    Ok(Json(state.lifecycle.safe_mode(&caller).await?))
}

#[utoipa::path(operation_id = "extensions_safe_mode_enter", post, path = "/extensions/safe-mode", request_body = SafeModeEnter, responses((status = 200, body = SafeModeState), (status = 400, body = Failure), (status = 403, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Enter safe mode: no package runs for the caller until a person leaves it. Narrows rights, needs no consent.
#[tracing::instrument(skip_all, err, name = "extensions.safe_mode_enter", fields(reason = ?body.reason))]
pub async fn enter_safe_mode<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Json(body): Json<SafeModeEnter>,
) -> Result<Json<SafeModeState>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(body.reason != crate::domain::safe_mode::SafeModeReason::Agent)?;
    check(
        body.device_id.as_deref().is_none_or(|id| {
            valid_token(id) && id.len() <= crate::domain::safe_mode::MAX_DEVICE_ID
        }),
    )?;
    check(body.suspects.len() <= crate::domain::safe_mode::MAX_SUSPECTS)?;
    Ok(Json(state.lifecycle.enter_safe_mode(&caller, body).await?))
}

#[utoipa::path(operation_id = "extensions_safe_mode_exit", post, path = "/extensions/safe-mode/exit", responses((status = 200, body = SafeModeState), (status = 403, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Leave safe mode. A person only: a program credential gets `program_cannot_consent`.
#[tracing::instrument(skip_all, err, name = "extensions.safe_mode_exit")]
pub async fn exit_safe_mode<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<SafeModeState>, ApiError> {
    let caller = caller(user, ErrorCode::ProgramCannotConsent)?;
    Ok(Json(state.lifecycle.exit_safe_mode(&caller).await?))
}

#[utoipa::path(operation_id = "extensions_bots", get, path = "/extensions/bots", responses((status = 200, body = Vec<TemplateBot>), (status = 403, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// List the caller's bots made from templates, with the parts a newer template release offers.
#[tracing::instrument(skip_all, err, name = "extensions.bots", fields(count = tracing::field::Empty))]
pub async fn template_bots<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<Vec<TemplateBot>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    let bots = state.lifecycle.template_bots(&caller).await?;
    tracing::Span::current().record("count", bots.len());
    Ok(Json(bots))
}

#[utoipa::path(operation_id = "extensions_bot_update", post, path = "/extensions/bots/{bot}/update", params(("bot" = Uuid, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = BotUpdateRequest, responses((status = 204), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Take the chosen parts of a newer template release into a bot. Programs get `program_cannot_consent`.
#[tracing::instrument(skip_all, err, name = "extensions.bot_update", fields(bot_id = %bot, parts = body.parts.len()))]
pub async fn update_template_bot<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(bot): Path<Uuid>,
    Json(body): Json<BotUpdateRequest>,
) -> Result<StatusCode, ApiError> {
    let caller = caller(user, ErrorCode::ProgramCannotConsent)?;
    check(valid_token(&body.version) && body.parts.len() <= MAX_BOT_PARTS)?;
    state
        .lifecycle
        .update_template_bot(&caller, bot, body)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(operation_id = "extensions_profiles", get, path = "/extensions/profiles", responses((status = 200, body = Vec<ProfileView>), (status = 403, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// List the caller's personal profiles and the profiles of the caller's teams.
#[tracing::instrument(skip_all, err, name = "extensions.profiles", fields(count = tracing::field::Empty))]
pub async fn profiles<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<Vec<ProfileView>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    let profiles = state.lifecycle.profiles(&caller).await?;
    tracing::Span::current().record("count", profiles.len());
    Ok(Json(profiles))
}

#[utoipa::path(operation_id = "extensions_plan", post, path = "/extensions/profiles/{profile}/plans", params(("profile" = Uuid, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = PlanRequest, responses((status = 200, body = Plan), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Store a plan for one to 16 changes and return it with its digest. Changes no profile row.
#[tracing::instrument(skip_all, err, name = "extensions.plan", fields(profile_id = %profile, changes = body.changes.len(), plan_id = tracing::field::Empty, consent = tracing::field::Empty))]
pub async fn plan<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Json(body): Json<PlanRequest>,
) -> Result<Json<Plan>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check((1..=MAX_PLAN_CHANGES).contains(&body.changes.len()))?;
    check(body.changes.iter().all(|change| {
        valid_token(&change.package_id)
            && change.version.as_deref().is_none_or(valid_token)
            && change
                .parts
                .iter()
                .flatten()
                .chain(change.capabilities.iter().flatten())
                .all(|value| valid_token(value))
    }))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    let plan = state.lifecycle.plan(&caller, profile, body.changes).await?;
    let span = tracing::Span::current();
    span.record("plan_id", tracing::field::display(plan.plan_id));
    span.record("consent", tracing::field::debug(plan.consent));
    Ok(Json(plan))
}

#[utoipa::path(operation_id = "extensions_consent", post, path = "/extensions/profiles/{profile}/plans/{plan}/consent", params(("profile" = Uuid, Path), ("plan" = Uuid, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ConsentRequest, responses((status = 200, body = ConsentReceipt), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Store a person's consent to one plan digest. Programs get `program_cannot_consent`.
#[tracing::instrument(skip_all, err, name = "extensions.consent", fields(profile_id = %profile, plan_id = %plan, consent_id = tracing::field::Empty))]
pub async fn consent<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, plan)): Path<(Uuid, Uuid)>,
    Json(body): Json<ConsentRequest>,
) -> Result<Json<ConsentReceipt>, ApiError> {
    let caller = caller(user, ErrorCode::ProgramCannotConsent)?;
    check(valid_token(&body.digest))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    let receipt = state
        .lifecycle
        .consent(&caller, profile, plan, &body.digest)
        .await?;
    tracing::Span::current().record("consent_id", tracing::field::display(receipt.consent_id));
    Ok(Json(receipt))
}

/// Shared body of the six apply routes.
async fn apply_change<A: RoxAuthorizationService>(
    state: ExtensionRouterState<A>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    profile: Uuid,
    package: String,
    kind: ChangeKind,
    body: ApplyRequest,
) -> Result<Json<ApplyOutcome>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&package) && valid_token(&body.digest))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    let outcome = state
        .lifecycle
        .apply(&caller, profile, &package, kind, body)
        .await?;
    let span = tracing::Span::current();
    span.record("application", tracing::field::debug(outcome.application));
    span.record("changed", outcome.changed);
    Ok(Json(outcome))
}

#[utoipa::path(operation_id = "extensions_install", post, path = "/extensions/profiles/{profile}/packages/{package}/install", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ApplyRequest, responses((status = 200, body = ApplyOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Apply a stored `install` plan.
#[tracing::instrument(skip_all, err, name = "extensions.install", fields(profile_id = %profile, package_id = %package, plan_id = %body.plan_id, application = tracing::field::Empty, changed = tracing::field::Empty))]
pub async fn install<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<ApplyOutcome>, ApiError> {
    apply_change(state, user, profile, package, ChangeKind::Install, body).await
}

#[utoipa::path(operation_id = "extensions_enable", post, path = "/extensions/profiles/{profile}/packages/{package}/enable", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ApplyRequest, responses((status = 200, body = ApplyOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Apply a stored `enable` plan.
#[tracing::instrument(skip_all, err, name = "extensions.enable", fields(profile_id = %profile, package_id = %package, plan_id = %body.plan_id, application = tracing::field::Empty, changed = tracing::field::Empty))]
pub async fn enable<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<ApplyOutcome>, ApiError> {
    apply_change(state, user, profile, package, ChangeKind::Enable, body).await
}

#[utoipa::path(operation_id = "extensions_disable", post, path = "/extensions/profiles/{profile}/packages/{package}/disable", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ApplyRequest, responses((status = 200, body = ApplyOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Apply a stored `disable` plan. Keeps settings and data.
#[tracing::instrument(skip_all, err, name = "extensions.disable", fields(profile_id = %profile, package_id = %package, plan_id = %body.plan_id, application = tracing::field::Empty, changed = tracing::field::Empty))]
pub async fn disable<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<ApplyOutcome>, ApiError> {
    apply_change(state, user, profile, package, ChangeKind::Disable, body).await
}

#[utoipa::path(operation_id = "extensions_update", post, path = "/extensions/profiles/{profile}/packages/{package}/update", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ApplyRequest, responses((status = 200, body = ApplyOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Apply a stored `update` plan.
#[tracing::instrument(skip_all, err, name = "extensions.update", fields(profile_id = %profile, package_id = %package, plan_id = %body.plan_id, application = tracing::field::Empty, changed = tracing::field::Empty))]
pub async fn update<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<ApplyOutcome>, ApiError> {
    apply_change(state, user, profile, package, ChangeKind::Update, body).await
}

#[utoipa::path(operation_id = "extensions_rollback", post, path = "/extensions/profiles/{profile}/packages/{package}/rollback", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ApplyRequest, responses((status = 200, body = ApplyOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Apply a stored `rollback` plan: pin the previous bundled release and restore its snapshot.
#[tracing::instrument(skip_all, err, name = "extensions.rollback", fields(profile_id = %profile, package_id = %package, plan_id = %body.plan_id, application = tracing::field::Empty, changed = tracing::field::Empty))]
pub async fn rollback<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<ApplyOutcome>, ApiError> {
    apply_change(state, user, profile, package, ChangeKind::Rollback, body).await
}

#[utoipa::path(operation_id = "extensions_remove", post, path = "/extensions/profiles/{profile}/packages/{package}/remove", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = ApplyRequest, responses((status = 200, body = ApplyOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Apply a stored `remove` plan. Revokes grants, stops leases, keeps data, writes a tombstone.
#[tracing::instrument(skip_all, err, name = "extensions.remove", fields(profile_id = %profile, package_id = %package, plan_id = %body.plan_id, application = tracing::field::Empty, changed = tracing::field::Empty))]
pub async fn remove<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<ApplyOutcome>, ApiError> {
    apply_change(state, user, profile, package, ChangeKind::Remove, body).await
}

#[utoipa::path(operation_id = "extensions_permissions", get, path = "/extensions/profiles/{profile}/permissions", params(("profile" = Uuid, Path)), responses((status = 200, body = Vec<PermissionView>), (status = 403, body = Failure), (status = 404, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// List live grants of the profile's installs.
#[tracing::instrument(skip_all, err, name = "extensions.permissions", fields(profile_id = %profile, count = tracing::field::Empty))]
pub async fn permissions<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
) -> Result<Json<Vec<PermissionView>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Read,
    )
    .await?;
    let grants = state.authority.permissions(profile).await?;
    tracing::Span::current().record("count", grants.len());
    Ok(Json(grants))
}

#[utoipa::path(operation_id = "extensions_revoke", post, path = "/extensions/profiles/{profile}/packages/{package}/permissions/revoke", params(("profile" = Uuid, Path), ("package" = String, Path), ("X-Rox-Extensions" = String, Header, description = "Required CSRF header; send 1")), request_body = RevokeRequest, responses((status = 200, body = RevokeOutcome), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 409, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Revoke capabilities of one install. Needs no consent; idempotent on `operationId`.
#[tracing::instrument(skip_all, err, name = "extensions.revoke", fields(profile_id = %profile, package_id = %package, operation_id = %body.operation_id, capabilities = body.capabilities.len(), revoked = tracing::field::Empty))]
pub async fn revoke<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<RevokeRequest>,
) -> Result<Json<RevokeOutcome>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(
        valid_token(&package)
            && (1..=MAX_REVOKE_CAPABILITIES).contains(&body.capabilities.len())
            && body.capabilities.iter().all(|value| valid_token(value)),
    )?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    let outcome = state
        .authority
        .revoke(&caller, profile, &package, body)
        .await?;
    tracing::Span::current().record("revoked", outcome.revoked.len());
    Ok(Json(outcome))
}

#[utoipa::path(operation_id = "extensions_diagnostics", get, path = "/extensions/profiles/{profile}/diagnostics", params(("profile" = Uuid, Path), DiagnosticsQuery), responses((status = 200, body = Vec<InstallHealth>), (status = 403, body = Failure), (status = 404, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// Server health of the profile's installs. Codes and counts only.
#[tracing::instrument(skip_all, err, name = "extensions.diagnostics", fields(profile_id = %profile, package_id = ?query.package_id, count = tracing::field::Empty))]
pub async fn diagnostics<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Query(query): Query<DiagnosticsQuery>,
) -> Result<Json<Vec<InstallHealth>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(query.package_id.as_deref().is_none_or(valid_token))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Read,
    )
    .await?;
    let health = state
        .lifecycle
        .diagnostics(&caller, profile, query.package_id)
        .await?;
    tracing::Span::current().record("count", health.len());
    Ok(Json(health))
}

#[utoipa::path(operation_id = "extensions_audit", get, path = "/extensions/profiles/{profile}/audit", params(("profile" = Uuid, Path), AuditQuery), responses((status = 200, body = AuditPage), (status = 400, body = Failure), (status = 403, body = Failure), (status = 404, body = Failure), (status = 503, body = Failure)), tag = "extensions")]
/// One page of the profile's audit journal, newest first. Profile managers only.
#[tracing::instrument(skip_all, err, name = "extensions.audit", fields(profile_id = %profile, limit = tracing::field::Empty, count = tracing::field::Empty))]
pub async fn audit<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Query(mut query): Query<AuditQuery>,
) -> Result<Json<AuditPage>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    let limit = query.limit.unwrap_or(AUDIT_PAGE_DEFAULT);
    check((1..=AUDIT_PAGE_MAX).contains(&limit))?;
    check(
        query
            .cursor
            .as_deref()
            .is_none_or(|cursor| cursor.len() <= 512),
    )?;
    check(query.package_id.as_deref().is_none_or(valid_token))?;
    query.limit = Some(limit);
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    let page = state.authority.audit(profile, query).await?;
    let span = tracing::Span::current();
    span.record("limit", limit);
    span.record("count", page.entries.len());
    Ok(Json(page))
}

/// List exclusive slot holders and human overrides for `profile` (U14).
#[tracing::instrument(skip_all, err, name = "extensions.slot_holders", fields(profile_id = %profile))]
pub async fn slot_holders<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
) -> Result<Json<Vec<SlotHolderEntry>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Read,
    )
    .await?;
    Ok(Json(state.lifecycle.slot_holders(&caller, profile).await?))
}

/// Save one human exclusive-slot override for `profile` (U14).
#[tracing::instrument(skip_all, err, name = "extensions.set_slot_holder", fields(profile_id = %profile, slot_id = %body.slot_id))]
pub async fn set_slot_holder<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Json(body): Json<SetSlotHolderRequest>,
) -> Result<Json<SlotHolderEntry>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(
        valid_token(&body.slot_id)
            && (body.qualifier.is_empty() || valid_token(&body.qualifier))
            && valid_token(&body.choice),
    )?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    Ok(Json(
        state
            .lifecycle
            .set_slot_holder(&caller, profile, body)
            .await?,
    ))
}

/// Record a contribution health or timing report for `profile` (U17).
#[tracing::instrument(skip_all, err, name = "extensions.record_health_report", fields(profile_id = %profile, package_id = %body.package_id))]
pub async fn record_health_report<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Json(body): Json<HealthReportInput>,
) -> Result<StatusCode, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&body.package_id) && valid_token(&body.contribution_id))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    state
        .lifecycle
        .record_health_report(&caller, profile, body)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// List curated extension packs (U19).
#[tracing::instrument(skip_all, err, name = "extensions.packs")]
pub async fn packs<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<Json<Vec<PackView>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    Ok(Json(state.lifecycle.packs(&caller).await?))
}

/// Build an atomic install and reverse rollback plan for a pack (U19).
#[tracing::instrument(skip_all, err, name = "extensions.plan_pack", fields(profile_id = %profile, pack_id = %body.pack_id))]
pub async fn plan_pack<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Json(body): Json<PackPlanRequest>,
) -> Result<Json<PackPlanView>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&body.pack_id))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    Ok(Json(
        state.lifecycle.plan_pack(&caller, profile, body).await?,
    ))
}

/// Read the active theme selected for `profile` (U20).
#[tracing::instrument(skip_all, err, name = "extensions.active_theme", fields(profile_id = %profile))]
pub async fn active_theme<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
) -> Result<Json<Option<ActiveThemeView>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Read,
    )
    .await?;
    Ok(Json(state.lifecycle.active_theme(&caller, profile).await?))
}

/// Validate (WCAG `>= 4.5:1`) and persist or clear the active theme for `profile` (U20).
#[tracing::instrument(skip_all, err, name = "extensions.set_active_theme", fields(profile_id = %profile))]
pub async fn set_active_theme<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path(profile): Path<Uuid>,
    Json(body): Json<SetActiveThemeRequest>,
) -> Result<Json<Option<ActiveThemeView>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(
        body.package_id.as_deref().is_none_or(valid_token)
            && body.theme_id.as_deref().is_none_or(valid_token),
    )?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    Ok(Json(
        state
            .lifecycle
            .set_active_theme(&caller, profile, body)
            .await?,
    ))
}

/// List per-contribution disable flags for one installed package (U26).
#[tracing::instrument(skip_all, err, name = "extensions.contribution_toggles", fields(profile_id = %profile, package_id = %package))]
pub async fn contribution_toggles<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
) -> Result<Json<Vec<ContributionToggleView>>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&package))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Read,
    )
    .await?;
    Ok(Json(
        state
            .lifecycle
            .contribution_toggles(&caller, profile, &package)
            .await?,
    ))
}

/// Persist the disable toggle for one contribution of an installed package (U26).
#[tracing::instrument(skip_all, err, name = "extensions.set_contribution_toggle", fields(profile_id = %profile, package_id = %package, contribution_id = %contribution))]
pub async fn set_contribution_toggle<A: RoxAuthorizationService>(
    State(state): State<ExtensionRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package, contribution)): Path<(Uuid, String, String)>,
    Json(body): Json<SetContributionToggleRequest>,
) -> Result<Json<ContributionToggleView>, ApiError> {
    let caller = caller(user, ErrorCode::Forbidden)?;
    check(valid_token(&package) && valid_token(&contribution))?;
    require(
        &*state.lifecycle,
        &*state.authority,
        &caller,
        profile,
        Need::Manage,
    )
    .await?;
    Ok(Json(
        state
            .lifecycle
            .set_contribution_toggle(&caller, profile, &package, &contribution, body.disabled)
            .await?,
    ))
}

#[cfg(test)]
mod test;
