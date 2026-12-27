//! Extension host runtime routes (`/storage`, `/settings`, `/calls`) and
//! server-side `extension_packages` lifecycle execution over Postgres + Kafka.
//!
//! All database queries here intentionally use runtime `sqlx::query` /
//! `sqlx::query_scalar` bindings rather than compile-time `sqlx::query!` macros
//! so offline builds (`SQLX_OFFLINE=true`) stay self-contained.

#[cfg(test)]
mod test;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use agent_session_core::events::{AgentSessionLifecycleEvent, AgentSessionLifecycleMacroEvent};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, Path, Query, Request, State},
    http::{HeaderValue, Method, StatusCode, header::CACHE_CONTROL},
    middleware::{Next, from_fn, map_response},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use bot_id::BotId;
use bots_core::browser_access::{
    self, BrowserAccessError, BrowserLogins, RoxHosts,
    models::LoginSecret,
    ports::{BrowserAccessRepo, BrowserNotices, TakeoverAsk},
};
use chrono::{DateTime, Utc};
use extension_packages::activity_board::{ActivityBoardHost, BoardEngine, GroupBy};
use extension_packages::agent_browser::{
    self, ACCESS_CHANGED, LoginState, OWNER_AWAY, OwnerAsk, ROX_HOST, SessionAccess, Visit,
};
use extension_packages::agent_graph::{
    AgentGraph, EventDelivery as GraphEventDelivery, Host as AgentGraphHost,
    SessionSnapshot as GraphSessionSnapshot, Stored as GraphStored,
    TaskSnapshot as GraphTaskSnapshot,
};
use extension_packages::agent_traces::{
    Host as AgentTracesHost, JournalEntry as TracesJournalEntry,
    SessionSnapshot as TracesSessionSnapshot, Stored as TracesStored, scrub_text,
};
use extension_packages::work_cost::{
    ModelRate, PricingTable, SessionEdge, TokenUsage, UsageCall, WorkCost, WorkCostCache,
    WorkCostHost,
};
use extensions::compose::Platform;
use extensions::domain::authority::capability::{Capability, ObjectKind, Target};
use extensions::domain::authority::decide::{Authorized, Decision, DenyCode};
use extensions::domain::authority::ids::{PackageId, TeamId};
use extensions::domain::authority::model::{Actor, ActorKind, AuthorityError};
use kafka_util::{InitialOffset, KafkaEventConsumer, Ungrouped};
use rdkafka::message::Message as _;
use rox_authorization_core::{models::CredentialAttribution, ports::RoxAuthorizationService};
use rox_authorization_inbound::{RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly};
use rox_event_broker_core::{EventBrokerError, RoxEvent, RoxEventConsumerService};
use rox_event_broker_inbound::kafka_event_consumer::KafkaConsumerAdapter;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const CSRF_HEADER: &str = "x-rox-extensions";
const BODY_LIMIT: usize = 512 * 1024;
const STORAGE_KEY_MAX: usize = 256;
pub(crate) const STORAGE_VALUE_MAX_BYTES: usize = 256 * 1024;
const TOPIC_METADATA_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct ExtensionRuntimeState<A> {
    pub pool: PgPool,
    pub authorization: RoxAuthorizationState<A>,
    pub(crate) host_calls: Arc<crate::extensions_host_calls::HostCallBackends>,
}

impl<A> FromRef<ExtensionRuntimeState<A>> for RoxAuthorizationState<A> {
    fn from_ref(state: &ExtensionRuntimeState<A>) -> Self {
        state.authorization.clone()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeFailure {
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    capability: Option<String>,
}

#[derive(Debug)]
pub(crate) struct RuntimeError {
    pub(crate) status: StatusCode,
    pub(crate) code: &'static str,
    pub(crate) capability: Option<String>,
}

impl RuntimeError {
    pub(crate) fn new(status: StatusCode, code: &'static str) -> Self {
        Self {
            status,
            code,
            capability: None,
        }
    }

    pub(crate) fn permission_denied(capability: &str) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "permission_denied",
            capability: Some(capability.to_owned()),
        }
    }

    pub(crate) fn db(err: sqlx::Error) -> Self {
        tracing::warn!(error = ?err, "extension runtime database query failed");
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable")
    }
}

impl IntoResponse for RuntimeError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(RuntimeFailure {
                code: self.code,
                capability: self.capability,
            }),
        )
            .into_response()
    }
}

pub fn router<A: RoxAuthorizationService, T: Send + Sync + 'static>(
    state: ExtensionRuntimeState<A>,
) -> Router<T> {
    Router::new()
        .route(
            "/profiles/{profile}/packages/{package}/calls",
            post(handle_broker_call::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/storage",
            get(storage_list::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/storage/{*key}",
            get(storage_get::<A>)
                .put(storage_put::<A>)
                .delete(storage_delete::<A>),
        )
        .route(
            "/profiles/{profile}/packages/{package}/settings/{key}",
            put(settings_put::<A>),
        )
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(from_fn(csrf))
        .layer(map_response(no_store))
        .with_state(state)
}

async fn csrf(request: Request, next: Next) -> Response {
    let safe = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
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
        return RuntimeError::new(StatusCode::FORBIDDEN, "forbidden").into_response();
    }
    next.run(request).await
}

async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

fn require_person<A: RoxAuthorizationService>(
    user: RoxAuthorizationExtractor<A, UserOnly>,
) -> Result<String, RuntimeError> {
    if !user.authorization.is_human_session()
        || user.authorization.attribution() != CredentialAttribution::Person
    {
        return Err(RuntimeError::new(StatusCode::FORBIDDEN, "forbidden"));
    }
    Ok(user.authorization.rox_user_id.as_ref().to_owned())
}

fn valid_package(package: &str) -> bool {
    !package.is_empty() && package.len() <= 128 && !package.chars().any(char::is_control)
}

fn decode_key(raw: &str) -> Result<String, RuntimeError> {
    let trimmed = raw.trim_start_matches('/');
    let decoded = urlencoding::decode(trimmed)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| trimmed.to_owned());
    if decoded.is_empty() || decoded.len() > STORAGE_KEY_MAX {
        return Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"));
    }
    Ok(decoded)
}

async fn verify_profile_access(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: &str,
) -> Result<(), RuntimeError> {
    let row = sqlx::query(
        "SELECT user_id, team_id FROM extension_profiles WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(profile_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;

    let Some(row) = row else {
        return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
    };
    let owner_user: Option<String> = row.try_get("user_id").map_err(RuntimeError::db)?;
    let owner_team: Option<Uuid> = row.try_get("team_id").map_err(RuntimeError::db)?;

    let allowed = if let Some(owner) = owner_user {
        owner == user_id
    } else if let Some(team_id) = owner_team {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM team_user WHERE team_id = $1 AND user_id = $2)",
        )
        .bind(team_id)
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(RuntimeError::db)?
    } else {
        false
    };

    if !allowed {
        return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
    }
    Ok(())
}

async fn verify_live_install(
    pool: &PgPool,
    profile_id: Uuid,
    package_id: &str,
    install_id: Uuid,
    user_id: &str,
) -> Result<(), RuntimeError> {
    if !valid_package(package_id) {
        return Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"));
    }
    verify_profile_access(pool, profile_id, user_id).await?;

    let row = sqlx::query(
        "SELECT i.state, i.enabled AND NOT EXISTS (SELECT 1 FROM extension_temporary_enables t WHERE t.install_id = i.id AND t.closed_at IS NULL AND t.armed_generation = i.generation AND t.expires_at <= now()) AND NOT EXISTS (SELECT 1 FROM extension_safe_mode s WHERE s.user_id = $4) AS enabled FROM extension_installs i WHERE i.id = $1 AND i.profile_id = $2 AND i.package_id = $3 AND i.removed_at IS NULL",
    )
    .bind(install_id)
    .bind(profile_id)
    .bind(package_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;

    let Some(row) = row else {
        return Err(RuntimeError::new(StatusCode::CONFLICT, "not_installed"));
    };
    let enabled: bool = row.try_get("enabled").map_err(RuntimeError::db)?;
    if !enabled {
        return Err(RuntimeError::new(StatusCode::CONFLICT, "deactivated"));
    }
    Ok(())
}

pub(crate) async fn check_install_grant(
    pool: &PgPool,
    install_id: Uuid,
    capabilities: &[&str],
    primary_capability: &str,
) -> Result<(), RuntimeError> {
    let has_grant = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM extension_grants WHERE install_id = $1 AND revoked_at IS NULL AND consumed_at IS NULL AND capability = ANY($2))",
    )
    .bind(install_id)
    .bind(capabilities)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)?;

    if !has_grant {
        return Err(RuntimeError::permission_denied(primary_capability));
    }
    Ok(())
}

pub(crate) async fn has_session_access(
    pool: &PgPool,
    session_id: Uuid,
    user_id: &str,
) -> Result<bool, RuntimeError> {
    let direct = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM agent_session WHERE id = $1 AND owner_id = $2)",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)?;
    if direct {
        return Ok(true);
    }

    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM entity_access ea
            WHERE ea.entity_id = $1 AND ea.entity_type = 'agent_session'
              AND (
                  ea.source_id = $2
                  OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $2)
                  OR ea.source_id IN (SELECT cp.channel_id::text FROM comms_channel_participants cp WHERE cp.user_id = $2 AND cp.left_at IS NULL)
              )
        )",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StorageListQuery {
    install: Uuid,
    prefix: Option<String>,
    limit: Option<i64>,
}

#[derive(Debug, Serialize)]
struct StorageListResponse {
    keys: Vec<String>,
}

async fn storage_list<A: RoxAuthorizationService>(
    State(state): State<ExtensionRuntimeState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Query(query): Query<StorageListQuery>,
) -> Result<Json<StorageListResponse>, RuntimeError> {
    let user_id = require_person(user)?;
    verify_live_install(&state.pool, profile, &package, query.install, &user_id).await?;
    let prefix = query.prefix.unwrap_or_default();
    let limit = query.limit.unwrap_or(200).clamp(0, 1000);
    if limit == 0 {
        return Ok(Json(StorageListResponse { keys: Vec::new() }));
    }

    let keys = sqlx::query_scalar::<_, String>(
        "SELECT key FROM (
            SELECT key FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3
            UNION
            SELECT key FROM extension_shared_data WHERE profile_id = $1 AND package_id = $2
        ) AS combined
        WHERE ($4 = '' OR starts_with(key, $4))
        ORDER BY key ASC
        LIMIT $5",
    )
    .bind(profile)
    .bind(&package)
    .bind(&user_id)
    .bind(&prefix)
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(RuntimeError::db)?;

    Ok(Json(StorageListResponse { keys }))
}

#[derive(Debug, Deserialize)]
struct InstallQuery {
    install: Uuid,
}

#[derive(Debug, Serialize)]
struct StorageGetResponse {
    value: Value,
    revision: i64,
}

async fn fetch_stored_value(
    pool: &PgPool,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    key: &str,
) -> Result<Option<(Value, i64)>, RuntimeError> {
    if let Some(row) = sqlx::query(
        "SELECT value, revision FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
    )
    .bind(profile_id)
    .bind(package_id)
    .bind(user_id)
    .bind(key)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    {
        let value: Value = row.try_get("value").map_err(RuntimeError::db)?;
        let revision: i64 = row.try_get("revision").map_err(RuntimeError::db)?;
        return Ok(Some((value, revision)));
    }

    if let Some(row) = sqlx::query(
        "SELECT value, revision FROM extension_shared_data WHERE profile_id = $1 AND package_id = $2 AND key = $3",
    )
    .bind(profile_id)
    .bind(package_id)
    .bind(key)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    {
        let value: Value = row.try_get("value").map_err(RuntimeError::db)?;
        let revision: i64 = row.try_get("revision").map_err(RuntimeError::db)?;
        return Ok(Some((value, revision)));
    }

    Ok(None)
}

async fn upsert_user_data(
    pool: &PgPool,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    key: &str,
    value: &Value,
    if_revision: Option<i64>,
) -> Result<i64, RuntimeError> {
    if key.is_empty() || key.len() > STORAGE_KEY_MAX {
        return Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"));
    }
    let bytes = serde_json::to_vec(value)
        .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    if bytes.len() > STORAGE_VALUE_MAX_BYTES {
        return Err(RuntimeError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "quota_exceeded",
        ));
    }

    if let Some(expected_rev) = if_revision {
        let updated = sqlx::query_scalar::<_, i64>(
            "UPDATE extension_user_data
             SET value = $5, revision = revision + 1, updated_at = now()
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4 AND revision = $6
             RETURNING revision",
        )
        .bind(profile_id)
        .bind(package_id)
        .bind(user_id)
        .bind(key)
        .bind(value)
        .bind(expected_rev)
        .fetch_optional(pool)
        .await
        .map_err(RuntimeError::db)?;

        return updated.ok_or_else(|| RuntimeError::new(StatusCode::CONFLICT, "invalid_input"));
    }

    let rev = sqlx::query_scalar::<_, i64>(
        "INSERT INTO extension_user_data (profile_id, package_id, user_id, key, value, revision, updated_at)
         VALUES ($1, $2, $3, $4, $5, 1, now())
         ON CONFLICT (profile_id, package_id, user_id, key)
         DO UPDATE SET value = EXCLUDED.value, revision = extension_user_data.revision + 1, updated_at = now()
         RETURNING revision",
    )
    .bind(profile_id)
    .bind(package_id)
    .bind(user_id)
    .bind(key)
    .bind(value)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)?;

    Ok(rev)
}

async fn storage_get<A: RoxAuthorizationService>(
    State(state): State<ExtensionRuntimeState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package, raw_key)): Path<(Uuid, String, String)>,
    Query(query): Query<InstallQuery>,
) -> Result<Json<StorageGetResponse>, RuntimeError> {
    let user_id = require_person(user)?;
    verify_live_install(&state.pool, profile, &package, query.install, &user_id).await?;
    let key = decode_key(&raw_key)?;

    if let Some((value, revision)) =
        fetch_stored_value(&state.pool, profile, &package, &user_id, &key).await?
    {
        return Ok(Json(StorageGetResponse { value, revision }));
    }

    // On-demand hydration for `rox.work-cost` report/<sessionId>.
    if package == extension_packages::work_cost::PACKAGE_ID
        && let Some(sid_str) = key.strip_prefix("report/")
        && let Ok(sid) = Uuid::parse_str(sid_str)
        && has_session_access(&state.pool, sid, &user_id).await?
    {
        if let Ok((report_val, rev)) =
            compute_and_store_work_cost_report(&state.pool, profile, query.install, &user_id, sid)
                .await
        {
            return Ok(Json(StorageGetResponse {
                value: report_val,
                revision: rev,
            }));
        }
    }

    Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoragePutBody {
    value: Value,
    if_revision: Option<i64>,
}

#[derive(Debug, Serialize)]
struct StoragePutResponse {
    revision: i64,
}

async fn storage_put<A: RoxAuthorizationService>(
    State(state): State<ExtensionRuntimeState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package, raw_key)): Path<(Uuid, String, String)>,
    Query(query): Query<InstallQuery>,
    Json(body): Json<StoragePutBody>,
) -> Result<Json<StoragePutResponse>, RuntimeError> {
    let user_id = require_person(user)?;
    verify_live_install(&state.pool, profile, &package, query.install, &user_id).await?;
    let key = decode_key(&raw_key)?;
    let revision = upsert_user_data(
        &state.pool,
        profile,
        &package,
        &user_id,
        &key,
        &body.value,
        body.if_revision,
    )
    .await?;
    Ok(Json(StoragePutResponse { revision }))
}

async fn storage_delete<A: RoxAuthorizationService>(
    State(state): State<ExtensionRuntimeState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package, raw_key)): Path<(Uuid, String, String)>,
    Query(query): Query<InstallQuery>,
) -> Result<Json<Value>, RuntimeError> {
    let user_id = require_person(user)?;
    verify_live_install(&state.pool, profile, &package, query.install, &user_id).await?;
    let key = decode_key(&raw_key)?;

    sqlx::query(
        "DELETE FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
    )
    .bind(profile)
    .bind(&package)
    .bind(&user_id)
    .bind(&key)
    .execute(&state.pool)
    .await
    .map_err(RuntimeError::db)?;

    Ok(Json(json!({ "deleted": true })))
}

/// Saves one setting of an install. Settings apply to everyone the profile
/// covers, so in a team profile only an admin or owner of the team saves them.
async fn save_install_setting(
    pool: &PgPool,
    profile_id: Uuid,
    install_id: Uuid,
    user_id: &str,
    key: &str,
    value: &Value,
) -> Result<(), RuntimeError> {
    let mut tx = pool.begin().await.map_err(RuntimeError::db)?;
    // The profile lock of the management service, which reads the settings and
    // writes them back when it updates or rolls back an install.
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('extension-profile:' || $1::uuid::text, 0))",
    )
    .bind(profile_id)
    .execute(&mut *tx)
    .await
    .map_err(RuntimeError::db)?;

    let manages = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
             SELECT 1 FROM extension_profiles p
             WHERE p.id = $1 AND p.deleted_at IS NULL
               AND (
                   p.user_id = $2
                   OR EXISTS (
                       SELECT 1 FROM team_user tu
                       WHERE tu.team_id = p.team_id AND tu.user_id = $2
                         AND tu.team_role IN ('admin', 'owner')
                   )
               )
         )",
    )
    .bind(profile_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(RuntimeError::db)?;
    if !manages {
        return Err(RuntimeError::new(StatusCode::FORBIDDEN, "forbidden"));
    }

    sqlx::query(
        "INSERT INTO extension_install_settings AS s
             (install_id, settings, schema_version, revision, user_id, updated_at)
         VALUES ($1, jsonb_build_object($2::text, $3::jsonb), 1, 1, $4, now())
         ON CONFLICT (install_id)
         DO UPDATE SET
             settings = CASE jsonb_typeof(s.settings) WHEN 'object' THEN s.settings ELSE '{}'::jsonb END
                 || EXCLUDED.settings,
             revision = s.revision + 1,
             user_id = EXCLUDED.user_id,
             updated_at = now()",
    )
    .bind(install_id)
    .bind(key)
    .bind(value)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| match error.as_database_error() {
        Some(db) if db.is_check_violation() => {
            RuntimeError::new(StatusCode::TOO_MANY_REQUESTS, "quota_exceeded")
        }
        _ => RuntimeError::db(error),
    })?;
    tx.commit().await.map_err(RuntimeError::db)
}

#[derive(Debug, Deserialize)]
struct SettingsPutBody {
    value: Value,
}

async fn settings_put<A: RoxAuthorizationService>(
    State(state): State<ExtensionRuntimeState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package, key)): Path<(Uuid, String, String)>,
    Query(query): Query<InstallQuery>,
    Json(body): Json<SettingsPutBody>,
) -> Result<Json<Value>, RuntimeError> {
    let user_id = require_person(user)?;
    verify_live_install(&state.pool, profile, &package, query.install, &user_id).await?;
    let decoded_key = decode_key(&key)?;

    save_install_setting(
        &state.pool,
        profile,
        query.install,
        &user_id,
        &decoded_key,
        &body.value,
    )
    .await?;

    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokerCallBody {
    install_id: Uuid,
    method: String,
    #[serde(default)]
    args: Vec<Value>,
}

#[derive(Debug, Serialize)]
struct BrokerCallResponse {
    value: Value,
}

pub(crate) fn deny_code_to_runtime_error(code: DenyCode, capability: Capability) -> RuntimeError {
    let cap_str = capability.as_str();
    match code {
        DenyCode::NotInstalled => RuntimeError::new(StatusCode::CONFLICT, "not_installed"),
        DenyCode::Deactivated => RuntimeError::new(StatusCode::CONFLICT, "deactivated"),
        DenyCode::CapabilityUnavailable => {
            RuntimeError::new(StatusCode::CONFLICT, "capability_unavailable")
        }
        DenyCode::PolicyDenied => RuntimeError {
            status: StatusCode::FORBIDDEN,
            code: "policy_denied",
            capability: Some(cap_str.to_owned()),
        },
        DenyCode::PermissionDenied => RuntimeError::permission_denied(cap_str),
        DenyCode::PermissionRevoked => RuntimeError {
            status: StatusCode::FORBIDDEN,
            code: "permission_revoked",
            capability: Some(cap_str.to_owned()),
        },
        DenyCode::Forbidden => RuntimeError::new(StatusCode::FORBIDDEN, "forbidden"),
    }
}

pub(crate) fn authority_error_to_runtime_error(err: AuthorityError) -> RuntimeError {
    let status = match err {
        AuthorityError::InvalidInput => StatusCode::BAD_REQUEST,
        AuthorityError::NotFound => StatusCode::NOT_FOUND,
        AuthorityError::QuotaExceeded => StatusCode::TOO_MANY_REQUESTS,
        AuthorityError::HostUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        AuthorityError::NotInstalled
        | AuthorityError::PlanStale
        | AuthorityError::PlanExpired
        | AuthorityError::IdempotencyKeyReused
        | AuthorityError::ResourceBusy { .. }
        | AuthorityError::LeaseStale
        | AuthorityError::Cancelled => StatusCode::CONFLICT,
        AuthorityError::Forbidden
        | AuthorityError::ProgramCannotConsent
        | AuthorityError::ConsentMissing
        | AuthorityError::PolicyDenied
        | AuthorityError::PermissionDenied => StatusCode::FORBIDDEN,
    };
    RuntimeError::new(status, err.code())
}

pub(crate) async fn profile_team_id(
    pool: &PgPool,
    profile_id: Uuid,
) -> Result<Option<TeamId>, RuntimeError> {
    let team_id = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT team_id FROM extension_profiles WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(profile_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .flatten();
    Ok(team_id.map(TeamId))
}

pub(crate) async fn resolve_session_target(
    pool: &PgPool,
    profile_id: Uuid,
    session_id: Uuid,
) -> Result<Target, RuntimeError> {
    let project_id = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT src.project_id
         FROM agent_session s
         LEFT JOIN agent_session_source src ON src.id = s.source_id
         WHERE s.id = $1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .flatten();
    let entity_team = sqlx::query_scalar::<_, String>(
        "SELECT ea.source_id
         FROM entity_access ea
         WHERE ea.entity_id = $1 AND ea.entity_type = 'agent_session'
           AND ea.source_type = 'team'::entity_access_source_type
         LIMIT 1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .and_then(|s| Uuid::parse_str(&s).ok())
    .map(TeamId);
    let team = match entity_team {
        Some(t) => Some(t),
        None => profile_team_id(pool, profile_id).await?,
    };
    Ok(Target::Entity {
        object: ObjectKind::AgentSession,
        id: session_id.to_string(),
        project: project_id,
        team,
    })
}

pub(crate) async fn resolve_document_target(
    pool: &PgPool,
    profile_id: Uuid,
    object: ObjectKind,
    doc_id: &str,
) -> Result<Target, RuntimeError> {
    let project_id = sqlx::query_scalar::<_, Option<String>>(
        r#"SELECT d."projectId" FROM "Document" d WHERE d.id = $1 AND d."deletedAt" IS NULL"#,
    )
    .bind(doc_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .flatten()
    .and_then(|s| Uuid::parse_str(&s).ok());
    let entity_team = if let Ok(doc_uuid) = Uuid::parse_str(doc_id) {
        sqlx::query_scalar::<_, String>(
            "SELECT ea.source_id
             FROM entity_access ea
             WHERE ea.entity_id = $1 AND ea.entity_type = 'document'
               AND ea.source_type = 'team'::entity_access_source_type
             LIMIT 1",
        )
        .bind(doc_uuid)
        .fetch_optional(pool)
        .await
        .map_err(RuntimeError::db)?
        .and_then(|s| Uuid::parse_str(&s).ok())
        .map(TeamId)
    } else {
        None
    };
    let team = match entity_team {
        Some(t) => Some(t),
        None => profile_team_id(pool, profile_id).await?,
    };
    Ok(Target::Entity {
        object,
        id: doc_id.to_owned(),
        project: project_id,
        team,
    })
}

pub(crate) async fn authorize_call(
    platform: &Platform,
    user_id: &str,
    package_id: &str,
    capability: Capability,
    target: &Target,
) -> Result<Authorized, RuntimeError> {
    let user = RoxUserIdStr::parse_from_str(user_id)
        .map(CowLike::into_owned)
        .map_err(|_| RuntimeError::new(StatusCode::FORBIDDEN, "forbidden"))?;
    let package = PackageId::parse(package_id).map_err(crate::extensions_host_calls::error_code)?;
    let actor = Actor {
        user,
        kind: ActorKind::PersonInSession,
        session: None,
        operation: None,
    };
    let decision = platform
        .broker()
        .decide(&actor, &package, capability, target)
        .await
        .map_err(authority_error_to_runtime_error)?;
    match decision {
        Decision::Allow(proof) => Ok(*proof),
        Decision::Deny(denial) => Err(deny_code_to_runtime_error(denial.code, capability)),
    }
}

async fn authorize_empty_collection_probe(
    platform: &Platform,
    pool: &PgPool,
    profile_id: Uuid,
    user_id: &str,
    package_id: &str,
    capability: Capability,
    object: ObjectKind,
) -> Result<(), RuntimeError> {
    let team = profile_team_id(pool, profile_id).await?;
    let sentinel = Target::Entity {
        object,
        id: profile_id.to_string(),
        project: None,
        team,
    };
    match authorize_call(platform, user_id, package_id, capability, &sentinel).await {
        Ok(_) => Ok(()),
        // On an empty list there is no concrete entity for caller-rights lookup, so Forbidden
        // after install, availability, policy, and grant checks all passed yields an empty list.
        Err(err) if err.code == "forbidden" => Ok(()),
        Err(err) => Err(err),
    }
}

async fn authorize_dispatcher_method(
    pool: &PgPool,
    platform: &Platform,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    method: &str,
    args: &[Value],
) -> Result<(), RuntimeError> {
    let profile_team = profile_team_id(pool, profile_id).await?;
    match method {
        "documents.read" => {
            let doc_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target =
                resolve_document_target(pool, profile_id, ObjectKind::Document, doc_id).await?;
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::DocumentsRead,
                &target,
            )
            .await?;
        }
        "documents.write" => {
            let doc_id = args
                .first()
                .and_then(|v| v.get("documentId"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target =
                resolve_document_target(pool, profile_id, ObjectKind::Document, doc_id).await?;
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::DocumentsWrite,
                &target,
            )
            .await?;
        }
        "tasks.update" => {
            let task_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target =
                resolve_document_target(pool, profile_id, ObjectKind::Task, task_id).await?;
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::TasksWrite,
                &target,
            )
            .await?;
        }
        "messages.post" => {
            let channel_id = args
                .first()
                .and_then(|v| v.get("discussionId"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target = Target::Entity {
                object: ObjectKind::Channel,
                id: channel_id.to_owned(),
                project: None,
                team: profile_team,
            };
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::MessagesWrite,
                &target,
            )
            .await?;
        }
        "memory.read" => {
            let project_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target = Target::Entity {
                object: ObjectKind::Project,
                id: project_id.to_owned(),
                project: Uuid::parse_str(project_id).ok(),
                team: profile_team,
            };
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::MemoryRead,
                &target,
            )
            .await?;
        }
        "memory.write" => {
            let project_id = args
                .first()
                .and_then(|v| v.get("projectId"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target = Target::Entity {
                object: ObjectKind::Project,
                id: project_id.to_owned(),
                project: Uuid::parse_str(project_id).ok(),
                team: profile_team,
            };
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::MemoryWrite,
                &target,
            )
            .await?;
        }
        "runtimes.status" => {
            let team_str = args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let team_id = Uuid::parse_str(team_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = Target::Entity {
                object: ObjectKind::Project,
                id: team_id.to_string(),
                project: None,
                team: Some(TeamId(team_id)),
            };
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::RuntimesRead,
                &target,
            )
            .await?;
        }
        "sessions.plan" => {
            let sid_str = args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = resolve_session_target(pool, profile_id, sid).await?;
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::SessionsRead,
                &target,
            )
            .await?;
        }
        "sessions.search" => {
            let candidates = load_visible_sessions_json(pool, user_id, 1, None).await?;
            if let Some(first) = candidates.first()
                && let Some(sid_str) = first.pointer("/ref/id").and_then(Value::as_str)
                && let Ok(sid) = Uuid::parse_str(sid_str)
            {
                let target = resolve_session_target(pool, profile_id, sid).await?;
                authorize_call(
                    platform,
                    user_id,
                    package_id,
                    Capability::SessionsRead,
                    &target,
                )
                .await?;
            } else {
                authorize_empty_collection_probe(
                    platform,
                    pool,
                    profile_id,
                    user_id,
                    package_id,
                    Capability::SessionsRead,
                    ObjectKind::AgentSession,
                )
                .await?;
            }
        }
        "sessions.rename" => {
            let sid_str = args
                .first()
                .and_then(|v| v.get("sessionId"))
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = resolve_session_target(pool, profile_id, sid).await?;
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::SessionsWrite,
                &target,
            )
            .await?;
        }
        "sessions.share" | "sessions.revokeShare" => {
            let sid_str = args
                .first()
                .and_then(|v| v.get("sessionId"))
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = resolve_session_target(pool, profile_id, sid).await?;
            authorize_call(
                platform,
                user_id,
                package_id,
                Capability::SessionsShare,
                &target,
            )
            .await?;
        }
        // `model.complete` already goes through `Platform::model_mediator` -> `Broker::decide`.
        _ => {}
    }
    Ok(())
}

async fn handle_broker_call<A: RoxAuthorizationService>(
    State(state): State<ExtensionRuntimeState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Path((profile, package)): Path<(Uuid, String)>,
    Json(body): Json<BrokerCallBody>,
) -> Result<Json<BrokerCallResponse>, RuntimeError> {
    let user_id = require_person(user)?;
    verify_live_install(&state.pool, profile, &package, body.install_id, &user_id).await?;
    let platform = state.host_calls.platform.as_ref();

    let value = match body.method.as_str() {
        "sessions.get" => {
            let sid_str = body
                .args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = resolve_session_target(&state.pool, profile, sid).await?;
            let proof = authorize_call(
                platform,
                &user_id,
                &package,
                Capability::SessionsRead,
                &target,
            )
            .await?;
            state.host_calls.verify_proof_current(&proof).await?;
            load_session_snapshot_json(&state.pool, sid).await?
        }
        "sessions.list" => {
            let limit = body
                .args
                .first()
                .and_then(|v| v.get("limit"))
                .and_then(Value::as_i64)
                .unwrap_or(50)
                .clamp(1, 100);
            let status_filter = body
                .args
                .first()
                .and_then(|v| v.get("status"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let task_id_filter = body
                .args
                .first()
                .and_then(|v| v.get("taskId"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let candidates = crate::extensions_broker_calls::load_visible_sessions_filtered_json(
                &state.pool,
                &user_id,
                limit,
                status_filter.as_deref(),
                task_id_filter.as_deref(),
            )
            .await?;
            if candidates.is_empty() {
                authorize_empty_collection_probe(
                    platform,
                    &state.pool,
                    profile,
                    &user_id,
                    &package,
                    Capability::SessionsRead,
                    ObjectKind::AgentSession,
                )
                .await?;
                Value::Array(Vec::new())
            } else {
                let mut rows = Vec::with_capacity(candidates.len());
                let mut last_err: Option<RuntimeError> = None;
                for row in candidates {
                    let Some(sid_str) = row.pointer("/ref/id").and_then(Value::as_str) else {
                        continue;
                    };
                    let Ok(sid) = Uuid::parse_str(sid_str) else {
                        continue;
                    };
                    let target = resolve_session_target(&state.pool, profile, sid).await?;
                    match authorize_call(
                        platform,
                        &user_id,
                        &package,
                        Capability::SessionsRead,
                        &target,
                    )
                    .await
                    {
                        Ok(_) => rows.push(row),
                        Err(err) if err.code == "permission_denied" || err.code == "forbidden" => {
                            last_err = Some(err);
                        }
                        Err(err) => return Err(err),
                    }
                }
                if rows.is_empty()
                    && let Some(err) = last_err
                {
                    return Err(err);
                }
                Value::Array(rows)
            }
        }
        "sessions.journal" => {
            let sid_str = body
                .args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = resolve_session_target(&state.pool, profile, sid).await?;
            let proof = authorize_call(
                platform,
                &user_id,
                &package,
                Capability::SessionsRead,
                &target,
            )
            .await?;
            state.host_calls.verify_proof_current(&proof).await?;
            let entries = load_projected_journal(&state.pool, sid).await?;
            serde_json::to_value(entries).map_err(|_| {
                RuntimeError::new(StatusCode::INTERNAL_SERVER_ERROR, "host_unavailable")
            })?
        }
        "sessions.cost" => {
            let sid_str = body
                .args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let target = resolve_session_target(&state.pool, profile, sid).await?;
            let proof =
                match authorize_call(platform, &user_id, &package, Capability::UsageRead, &target)
                    .await
                {
                    Ok(proof) => proof,
                    Err(err) if err.code == "permission_denied" => {
                        authorize_call(
                            platform,
                            &user_id,
                            &package,
                            Capability::SessionsRead,
                            &target,
                        )
                        .await?
                    }
                    Err(err) => return Err(err),
                };
            state.host_calls.verify_proof_current(&proof).await?;
            let row = sqlx::query(
                "SELECT COALESCE(SUM(total), 0)::double precision AS total, COUNT(*)::bigint AS rows
                 FROM ai_usage
                 WHERE agent_session_id = $1 OR entity = $1",
            )
            .bind(sid)
            .fetch_one(&state.pool)
            .await
            .map_err(RuntimeError::db)?;
            let total: f64 = row.try_get("total").map_err(RuntimeError::db)?;
            let count: i64 = row.try_get("rows").map_err(RuntimeError::db)?;
            json!({
                "total": total,
                "currency": "USD",
                "rows": count,
            })
        }
        "tasks.get" => {
            let tid_str = body
                .args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let target =
                resolve_document_target(&state.pool, profile, ObjectKind::Task, tid_str).await?;
            let proof =
                authorize_call(platform, &user_id, &package, Capability::TasksRead, &target)
                    .await?;
            state.host_calls.verify_proof_current(&proof).await?;
            load_task_snapshot_json(&state.pool, tid_str, &user_id).await?
        }
        "tasks.list" => {
            let limit = body
                .args
                .first()
                .and_then(|v| v.get("limit"))
                .and_then(Value::as_i64)
                .unwrap_or(50)
                .clamp(1, 100);
            let candidates = load_visible_tasks_json(&state.pool, &user_id, limit).await?;
            if candidates.is_empty() {
                authorize_empty_collection_probe(
                    platform,
                    &state.pool,
                    profile,
                    &user_id,
                    &package,
                    Capability::TasksRead,
                    ObjectKind::Task,
                )
                .await?;
                Value::Array(Vec::new())
            } else {
                let mut rows = Vec::with_capacity(candidates.len());
                let mut last_err: Option<RuntimeError> = None;
                for row in candidates {
                    let Some(tid_str) = row.pointer("/ref/id").and_then(Value::as_str) else {
                        continue;
                    };
                    let target =
                        resolve_document_target(&state.pool, profile, ObjectKind::Task, tid_str)
                            .await?;
                    match authorize_call(
                        platform,
                        &user_id,
                        &package,
                        Capability::TasksRead,
                        &target,
                    )
                    .await
                    {
                        Ok(_) => rows.push(row),
                        Err(err) if err.code == "permission_denied" || err.code == "forbidden" => {
                            last_err = Some(err);
                        }
                        Err(err) => return Err(err),
                    }
                }
                if rows.is_empty()
                    && let Some(err) = last_err
                {
                    return Err(err);
                }
                Value::Array(rows)
            }
        }
        other => {
            if let Some(value) = crate::extensions_broker_calls::handle_broker_extension(
                &state.pool,
                &state.host_calls,
                profile,
                &package,
                body.install_id,
                &user_id,
                other,
                &body.args,
            )
            .await?
            {
                value
            } else {
                authorize_dispatcher_method(
                    &state.pool,
                    platform,
                    profile,
                    &package,
                    &user_id,
                    other,
                    &body.args,
                )
                .await?;
                crate::extensions_dispatcher::handle_extended_broker_call(
                    &state.pool,
                    &state.host_calls,
                    profile,
                    &package,
                    body.install_id,
                    &user_id,
                    other,
                    &body.args,
                )
                .await?
                .ok_or_else(|| RuntimeError::new(StatusCode::CONFLICT, "capability_unavailable"))?
            }
        }
    };

    Ok(Json(BrokerCallResponse { value }))
}

fn normalize_session_status(
    status: &str,
    status_event_name: Option<&str>,
    turn_state: Option<&str>,
) -> &'static str {
    if let Some(ts) = turn_state {
        match ts.to_ascii_lowercase().as_str() {
            "running" | "in_progress" | "streaming" => return "running",
            "waiting_for_input" | "waiting" | "awaiting_approval" | "permission" => {
                return "waiting";
            }
            "error" | "failed" => return "failed",
            "cancelled" | "canceled" | "interrupted" => return "cancelled",
            _ => {}
        }
    }
    if let Some(ev) = status_event_name {
        let lower = ev.to_ascii_lowercase();
        if lower.contains("error") || lower.contains("fail") {
            return "failed";
        }
        if lower.contains("waiting") {
            return "waiting";
        }
        if lower.contains("turn_started") || lower.contains("running") {
            return "running";
        }
        if lower.contains("closed") || lower.contains("settled") || lower.contains("done") {
            return "done";
        }
    }
    match status {
        "disconnected" => "failed",
        _ => "idle",
    }
}

pub(crate) async fn load_session_snapshot_json(
    pool: &PgPool,
    sid: Uuid,
) -> Result<Value, RuntimeError> {
    let row = sqlx::query(
        "SELECT id, name, status, status_event_name, turn_state, task_id, model, harness, created_at, modified_at
         FROM agent_session WHERE id = $1",
    )
    .bind(sid)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;

    Ok(row_to_session_snapshot_json(&row))
}

pub(crate) fn row_to_session_snapshot_json(row: &sqlx::postgres::PgRow) -> Value {
    let id: Uuid = row.try_get("id").unwrap_or_default();
    let name: Option<String> = row.try_get("name").ok().flatten();
    let status: String = row
        .try_get("status")
        .unwrap_or_else(|_| "no_messages".into());
    let status_event_name: Option<String> = row.try_get("status_event_name").ok().flatten();
    let turn_state: Option<String> = row.try_get("turn_state").ok().flatten();
    let task_id: Option<String> = row.try_get("task_id").ok().flatten();
    let model: String = row.try_get("model").unwrap_or_default();
    let harness: String = row.try_get("harness").unwrap_or_default();
    let created_at: DateTime<Utc> = row.try_get("created_at").unwrap_or_else(|_| Utc::now());
    let modified_at: DateTime<Utc> = row.try_get("modified_at").unwrap_or_else(|_| Utc::now());

    let title = name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Agent Session".to_owned());
    let norm =
        normalize_session_status(&status, status_event_name.as_deref(), turn_state.as_deref());

    json!({
        "ref": {
            "type": "agent-session",
            "id": id.to_string(),
            "title": title,
        },
        "status": norm,
        "taskId": task_id,
        "model": model,
        "harness": harness,
        "createdAt": created_at.to_rfc3339(),
        "modifiedAt": modified_at.to_rfc3339(),
    })
}

pub(crate) async fn load_visible_sessions_json(
    pool: &PgPool,
    user_id: &str,
    limit: i64,
    status_filter: Option<&str>,
) -> Result<Vec<Value>, RuntimeError> {
    let rows = sqlx::query(
        "SELECT id, name, status, status_event_name, turn_state, task_id, model, harness, created_at, modified_at
         FROM agent_session s
         WHERE s.is_archived = false
           AND s.list_hidden = false
           AND s.for_warming = false
           AND (
               s.owner_id = $1
               OR EXISTS (
                   SELECT 1 FROM entity_access ea
                   WHERE ea.entity_id = s.id AND ea.entity_type = 'agent_session'
                     AND (
                         ea.source_id = $1
                         OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $1)
                         OR ea.source_id IN (SELECT cp.channel_id::text FROM comms_channel_participants cp WHERE cp.user_id = $1 AND cp.left_at IS NULL)
                     )
               )
           )
         ORDER BY s.modified_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(RuntimeError::db)?;

    let out = rows
        .iter()
        .map(row_to_session_snapshot_json)
        .filter(|val| {
            status_filter.is_none_or(|f| val.get("status").and_then(Value::as_str) == Some(f))
        })
        .collect();
    Ok(out)
}

pub(crate) async fn load_task_snapshot_json(
    pool: &PgPool,
    task_id: &str,
    user_id: &str,
) -> Result<Value, RuntimeError> {
    let row = sqlx::query(
        r#"SELECT d.id, d.name, d.owner
           FROM "Document" d
           WHERE d.id = $1 AND d."deletedAt" IS NULL
             AND (
                 d.owner = $2
                 OR EXISTS (
                     SELECT 1 FROM entity_access ea
                     WHERE ea.entity_id::text = d.id AND ea.entity_type = 'document'
                       AND (
                           ea.source_id = $2
                           OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $2)
                       )
                 )
             )"#,
    )
    .bind(task_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;

    let id: String = row.try_get("id").map_err(RuntimeError::db)?;
    let name: String = row.try_get("name").map_err(RuntimeError::db)?;
    let owner: String = row.try_get("owner").map_err(RuntimeError::db)?;
    Ok(json!({
        "ref": { "type": "task", "id": id, "title": name },
        "status": "open",
        "assigneeId": owner,
    }))
}

async fn load_visible_tasks_json(
    pool: &PgPool,
    user_id: &str,
    limit: i64,
) -> Result<Vec<Value>, RuntimeError> {
    let rows = sqlx::query(
        r#"SELECT d.id, d.name, d.owner
           FROM "Document" d
           WHERE d."deletedAt" IS NULL
             AND d."fileType" = 'task'
             AND (
                 d.owner = $1
                 OR EXISTS (
                     SELECT 1 FROM entity_access ea
                     WHERE ea.entity_id::text = d.id AND ea.entity_type = 'document'
                       AND (
                           ea.source_id = $1
                           OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $1)
                       )
                 )
             )
           ORDER BY d."updatedAt" DESC
           LIMIT $2"#,
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(RuntimeError::db)?;

    rows.into_iter()
        .map(|row| {
            let id: String = row.try_get("id").map_err(RuntimeError::db)?;
            let name: String = row.try_get("name").map_err(RuntimeError::db)?;
            let owner: String = row.try_get("owner").map_err(RuntimeError::db)?;
            Ok(json!({
                "ref": { "type": "task", "id": id, "title": name },
                "status": "open",
                "assigneeId": owner,
            }))
        })
        .collect()
}

fn strip_context_blocks(raw: &str) -> String {
    let mut s = raw.to_owned();
    for (open, close) in [
        ("<macrod-runtime>", "</macrod-runtime>"),
        ("<m-agent-context>", "</m-agent-context>"),
    ] {
        while let (Some(start), Some(end)) = (s.find(open), s.find(close)) {
            if end + close.len() <= start {
                break;
            }
            s.replace_range(start..end + close.len(), "");
        }
    }
    s.trim().to_owned()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiProjectedJournalEntry {
    pub(crate) entry_id: String,
    pub(crate) at: String,
    pub(crate) turn: u64,
    pub(crate) kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent_tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tool_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<String>,
}

pub(crate) async fn load_projected_journal_raw(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<(Vec<ApiProjectedJournalEntry>, Vec<TracesJournalEntry>), sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, direction, content, created_at
         FROM agent_session_log
         WHERE agent_session_id = $1
         ORDER BY created_at ASC, id ASC
         LIMIT 500",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await?;

    let mut api_entries = Vec::new();
    let mut trace_entries = Vec::new();
    let mut turn: u64 = 0;
    let mut prompt_ids: BTreeMap<String, u64> = BTreeMap::new();

    for row in rows {
        let id: Uuid = row.try_get("id")?;
        let direction: String = row.try_get("direction")?;
        let content: Value = row.try_get("content")?;
        let created_at: DateTime<Utc> = row.try_get("created_at")?;
        let at_iso = created_at.to_rfc3339();
        let at_ms = created_at.timestamp_millis();

        let method = content.get("method").and_then(Value::as_str);
        if direction == "to_runtime" && method == Some("session/prompt") {
            turn += 1;
            if let Some(req_id) = content.get("id").and_then(Value::as_str) {
                prompt_ids.insert(req_id.to_owned(), turn);
            }
            let prompt_text = content
                .pointer("/params/prompt")
                .and_then(Value::as_array)
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                        .map(strip_context_blocks)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .filter(|s| !s.is_empty());
            let clean = prompt_text.map(|s| scrub_text(&s));

            api_entries.push(ApiProjectedJournalEntry {
                entry_id: id.to_string(),
                at: at_iso.clone(),
                turn,
                kind: "user_prompt",
                tool_call_id: None,
                parent_tool_call_id: None,
                tool_name: None,
                status: None,
                text: clean.clone(),
            });
            trace_entries.push(TracesJournalEntry {
                entry_id: id.to_string(),
                at_ms,
                turn,
                kind: "user_prompt".to_owned(),
                tool_call_id: None,
                parent_tool_call_id: None,
                tool_name: None,
                status: None,
                text: clean,
                error: None,
                exit_code: None,
                background: false,
            });
            continue;
        }

        if direction == "to_server" && method == Some("session/update") {
            let current_turn = turn.max(1);
            let Some(update) = content.pointer("/params/update") else {
                continue;
            };
            let update_kind = update.get("sessionUpdate").and_then(Value::as_str);
            match update_kind {
                Some("agent_message_chunk") => {
                    let text = update
                        .pointer("/content/text")
                        .and_then(Value::as_str)
                        .map(scrub_text);
                    api_entries.push(ApiProjectedJournalEntry {
                        entry_id: id.to_string(),
                        at: at_iso,
                        turn: current_turn,
                        kind: "agent_message",
                        tool_call_id: None,
                        parent_tool_call_id: None,
                        tool_name: None,
                        status: None,
                        text: text.clone(),
                    });
                    trace_entries.push(TracesJournalEntry {
                        entry_id: id.to_string(),
                        at_ms,
                        turn: current_turn,
                        kind: "agent_message".to_owned(),
                        tool_call_id: None,
                        parent_tool_call_id: None,
                        tool_name: None,
                        status: None,
                        text,
                        error: None,
                        exit_code: None,
                        background: false,
                    });
                }
                Some("agent_thought_chunk") => {
                    let text = update
                        .pointer("/content/text")
                        .and_then(Value::as_str)
                        .map(scrub_text);
                    api_entries.push(ApiProjectedJournalEntry {
                        entry_id: id.to_string(),
                        at: at_iso,
                        turn: current_turn,
                        kind: "agent_thought",
                        tool_call_id: None,
                        parent_tool_call_id: None,
                        tool_name: None,
                        status: None,
                        text: text.clone(),
                    });
                    trace_entries.push(TracesJournalEntry {
                        entry_id: id.to_string(),
                        at_ms,
                        turn: current_turn,
                        kind: "agent_thought".to_owned(),
                        tool_call_id: None,
                        parent_tool_call_id: None,
                        tool_name: None,
                        status: None,
                        text,
                        error: None,
                        exit_code: None,
                        background: false,
                    });
                }
                Some("tool_call") => {
                    let tool_call_id = update
                        .get("toolCallId")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    let raw_name = update
                        .pointer("/_meta/macro/toolName")
                        .and_then(Value::as_str)
                        .or_else(|| update.get("title").and_then(Value::as_str))
                        .unwrap_or("tool");
                    let tool_name = scrub_text(raw_name);
                    let status = update
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("running")
                        .to_owned();
                    api_entries.push(ApiProjectedJournalEntry {
                        entry_id: id.to_string(),
                        at: at_iso,
                        turn: current_turn,
                        kind: "tool_call",
                        tool_call_id: tool_call_id.clone(),
                        parent_tool_call_id: None,
                        tool_name: Some(tool_name.clone()),
                        status: Some(status.clone()),
                        text: None,
                    });
                    trace_entries.push(TracesJournalEntry {
                        entry_id: id.to_string(),
                        at_ms,
                        turn: current_turn,
                        kind: "tool_call".to_owned(),
                        tool_call_id,
                        parent_tool_call_id: None,
                        tool_name: Some(tool_name),
                        status: Some(status),
                        text: None,
                        error: None,
                        exit_code: None,
                        background: false,
                    });
                }
                Some("tool_call_update") => {
                    let tool_call_id = update
                        .get("toolCallId")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    let raw_status = update
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("completed");
                    let mapped_status = if raw_status.eq_ignore_ascii_case("failed")
                        || raw_status.eq_ignore_ascii_case("error")
                    {
                        "failed".to_owned()
                    } else if raw_status.eq_ignore_ascii_case("completed") {
                        "completed".to_owned()
                    } else {
                        "running".to_owned()
                    };
                    if mapped_status != "running" {
                        api_entries.push(ApiProjectedJournalEntry {
                            entry_id: id.to_string(),
                            at: at_iso,
                            turn: current_turn,
                            kind: "tool_result",
                            tool_call_id: tool_call_id.clone(),
                            parent_tool_call_id: None,
                            tool_name: None,
                            status: Some(mapped_status.clone()),
                            text: None,
                        });
                        trace_entries.push(TracesJournalEntry {
                            entry_id: id.to_string(),
                            at_ms,
                            turn: current_turn,
                            kind: "tool_result".to_owned(),
                            tool_call_id,
                            parent_tool_call_id: None,
                            tool_name: None,
                            status: Some(mapped_status),
                            text: None,
                            error: None,
                            exit_code: None,
                            background: false,
                        });
                    }
                }
                _ => {}
            }
            continue;
        }

        if direction == "to_server"
            && let Some(req_id) = content.get("id").and_then(Value::as_str)
            && let Some(&prompt_turn) = prompt_ids.get(req_id)
        {
            let has_error = content.get("error").is_some();
            let stop_reason = content
                .pointer("/result/stopReason")
                .and_then(Value::as_str);
            if has_error || stop_reason.is_some() {
                let status = if has_error { "failed" } else { "completed" }.to_owned();
                let err_text = if has_error {
                    content
                        .pointer("/error/data")
                        .or_else(|| content.pointer("/error/message"))
                        .and_then(Value::as_str)
                        .map(scrub_text)
                } else {
                    None
                };
                api_entries.push(ApiProjectedJournalEntry {
                    entry_id: id.to_string(),
                    at: at_iso,
                    turn: prompt_turn,
                    kind: "lifecycle",
                    tool_call_id: None,
                    parent_tool_call_id: None,
                    tool_name: None,
                    status: Some(status.clone()),
                    text: err_text.clone(),
                });
                trace_entries.push(TracesJournalEntry {
                    entry_id: id.to_string(),
                    at_ms,
                    turn: prompt_turn,
                    kind: "lifecycle".to_owned(),
                    tool_call_id: None,
                    parent_tool_call_id: None,
                    tool_name: None,
                    status: Some(status),
                    text: err_text,
                    error: None,
                    exit_code: None,
                    background: false,
                });
            }
        }
    }

    Ok((api_entries, trace_entries))
}

pub(crate) async fn load_projected_journal(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<Vec<ApiProjectedJournalEntry>, RuntimeError> {
    let (entries, _) = load_projected_journal_raw(pool, session_id)
        .await
        .map_err(RuntimeError::db)?;
    Ok(entries)
}

struct PgWorkCostHost {
    has_permission: bool,
    display_currency: String,
    exchange_rate: f64,
    pricing: PricingTable,
    edges: Vec<SessionEdge>,
    calls: Vec<UsageCall>,
    cache: WorkCostCache,
}

impl WorkCostHost for PgWorkCostHost {
    fn has_usage_permission(&self) -> bool {
        self.has_permission
    }
    fn display_currency(&self) -> String {
        self.display_currency.clone()
    }
    fn exchange_rate(&self) -> f64 {
        self.exchange_rate
    }
    fn load_pricing(&self) -> Result<PricingTable, extension_packages::work_cost::PackageError> {
        Ok(self.pricing.clone())
    }
    fn load_session_edges(
        &self,
    ) -> Result<Vec<SessionEdge>, extension_packages::work_cost::PackageError> {
        Ok(self.edges.clone())
    }
    fn load_usage_for_sessions(
        &self,
        _session_ids: &[String],
    ) -> Result<Vec<UsageCall>, extension_packages::work_cost::PackageError> {
        Ok(self.calls.clone())
    }
    fn cache(&self) -> &WorkCostCache {
        &self.cache
    }
}

pub(crate) async fn compute_and_store_work_cost_report(
    pool: &PgPool,
    profile_id: Uuid,
    install_id: Uuid,
    user_id: &str,
    session_id: Uuid,
) -> Result<(Value, i64), RuntimeError> {
    let settings = sqlx::query_scalar::<_, Value>(
        "SELECT settings FROM extension_install_settings WHERE install_id = $1",
    )
    .bind(install_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;

    let display_currency = settings
        .as_ref()
        .and_then(|s| s.get("display-currency"))
        .and_then(Value::as_str)
        .unwrap_or("USD")
        .to_ascii_uppercase();
    let exchange_rate = settings
        .as_ref()
        .and_then(|s| s.get("exchange-rate"))
        .and_then(Value::as_f64)
        .filter(|r| *r > 0.0)
        .unwrap_or(1.0);

    let pricing_rows = sqlx::query(
        "SELECT model, price_per_million_in::double precision AS price_in, price_per_million_out::double precision AS price_out FROM ai_pricing",
    )
    .fetch_all(pool)
    .await
    .map_err(RuntimeError::db)?;

    let mut models = BTreeMap::new();
    for row in pricing_rows {
        let model: String = row.try_get("model").map_err(RuntimeError::db)?;
        let price_in: f64 = row.try_get("price_in").map_err(RuntimeError::db)?;
        let price_out: f64 = row.try_get("price_out").map_err(RuntimeError::db)?;
        models.insert(
            model,
            ModelRate {
                input_per_million: price_in,
                output_per_million: price_out,
                cache_read_per_million: Some(price_in * 0.1),
                cache_write_per_million: Some(price_in * 1.25),
            },
        );
    }
    // Include free/gateway aliases for Rox R1 Max so usage calls price transparently.
    models
        .entry("rox/rox-r1-max".to_owned())
        .or_insert(ModelRate {
            input_per_million: 0.0,
            output_per_million: 0.0,
            cache_read_per_million: Some(0.0),
            cache_write_per_million: Some(0.0),
        });
    models.entry("rox-r1-max".to_owned()).or_insert(ModelRate {
        input_per_million: 0.0,
        output_per_million: 0.0,
        cache_read_per_million: Some(0.0),
        cache_write_per_million: Some(0.0),
    });

    let usage_rows = sqlx::query(
        "SELECT id, model, input_tokens, output_tokens, cache_read_input_tokens, cache_write_input_tokens
         FROM ai_usage
         WHERE agent_session_id = $1 OR entity = $1
         ORDER BY created_at ASC",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await
    .map_err(RuntimeError::db)?;

    let calls: Vec<UsageCall> = usage_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let id: Uuid = row.try_get("id").unwrap_or_default();
            let model: String = row.try_get("model").unwrap_or_default();
            let input: i64 = row.try_get("input_tokens").unwrap_or(0);
            let output: i64 = row.try_get("output_tokens").unwrap_or(0);
            let cache_read: i64 = row.try_get("cache_read_input_tokens").unwrap_or(0);
            let cache_write: i64 = row.try_get("cache_write_input_tokens").unwrap_or(0);
            UsageCall {
                call_id: id.to_string(),
                session_id: session_id.to_string(),
                step_index: (idx + 1) as u32,
                model,
                tokens: TokenUsage {
                    input: input.max(0) as u64,
                    output: output.max(0) as u64,
                    cache_read: cache_read.max(0) as u64,
                    cache_write: cache_write.max(0) as u64,
                },
            }
        })
        .collect();

    let host = PgWorkCostHost {
        has_permission: true,
        display_currency,
        exchange_rate,
        pricing: PricingTable {
            version: 1,
            currency: "USD".to_owned(),
            models,
        },
        edges: Vec::new(),
        calls,
        cache: WorkCostCache::default(),
    };

    let report = WorkCost::on_turn_finished(&host, &session_id.to_string())
        .map_err(|e| RuntimeError::new(StatusCode::BAD_REQUEST, e.code))?;
    let rev = upsert_user_data(
        pool,
        profile_id,
        extension_packages::work_cost::PACKAGE_ID,
        user_id,
        &format!("report/{session_id}"),
        &report,
        None,
    )
    .await?;

    Ok((report, rev))
}

rox_event_broker_core::declare_topics!(
    ExtensionSessionEvents:
        AgentSessionLifecycleMacroEvent,
);

type ExtensionKafkaConsumer = KafkaConsumerAdapter<Ungrouped, ExtensionSessionEvents>;
type ExtensionEventConsumerService =
    RoxEventConsumerService<ExtensionSessionEvents, ExtensionKafkaConsumer>;

pub async fn run_lifecycle_consumer(
    pool: PgPool,
    brokers: String,
    cancellation_token: CancellationToken,
) {
    let mut retry = Duration::from_secs(2);
    let max_retry = Duration::from_secs(30);

    loop {
        if cancellation_token.is_cancelled() {
            break;
        }

        let setup = (|| -> Result<ExtensionEventConsumerService, rootcause::Report> {
            let consumer = KafkaEventConsumer::<Ungrouped>::from_env(&brokers)?;
            let adapter = ExtensionKafkaConsumer::new_ungrouped(
                consumer,
                InitialOffset::Latest,
                TOPIC_METADATA_TIMEOUT,
            )?;
            Ok(ExtensionEventConsumerService::new(adapter))
        })();

        let consumer = match setup {
            Ok(service) => {
                tracing::info!(
                    "extensions lifecycle consumer listening on agent_session_lifecycle"
                );
                retry = Duration::from_secs(2);
                service
            }
            Err(error) => {
                tracing::warn!(error = ?error, retry_secs = retry.as_secs(), "failed to start extensions lifecycle consumer");
                tokio::select! {
                    biased;
                    _ = cancellation_token.cancelled() => break,
                    _ = tokio::time::sleep(retry) => {}
                }
                retry = (retry * 2).min(max_retry);
                continue;
            }
        };

        loop {
            let msg_res = tokio::select! {
                biased;
                _ = cancellation_token.cancelled() => return,
                res = consumer.recv() => res,
            };

            let message = match msg_res {
                Ok(msg) => msg,
                Err(error) => {
                    tracing::warn!(error = ?error, "extensions lifecycle consumer recv error");
                    break;
                }
            };

            let decoded = match message.decode_payload() {
                Ok(ExtensionSessionEvents::AgentSessionLifecycleMacroEvent(ev)) => ev,
                Err(EventBrokerError::UnsupportedSchemaVersion {
                    topic,
                    expected,
                    actual,
                }) => {
                    let raw = &**message.inner();
                    tracing::warn!(
                        topic,
                        expected,
                        actual,
                        partition = raw.partition(),
                        offset = raw.offset(),
                        "skipping unsupported session lifecycle event"
                    );
                    continue;
                }
                Err(error) => {
                    tracing::warn!(error = ?error, "failed to decode session lifecycle event for extensions");
                    continue;
                }
            };

            if let Err(error) =
                process_lifecycle_event(&pool, &decoded.event().event_id, &decoded.event().event)
                    .await
            {
                tracing::warn!(error = ?error, "extension package lifecycle handler failed");
            }
        }
    }
}

async fn process_lifecycle_event(
    pool: &PgPool,
    event_id: &Uuid,
    event: &AgentSessionLifecycleEvent,
) -> Result<(), anyhow::Error> {
    let identity = event.identity();
    let owner_id: &str = identity.owner_id.as_ref();
    let session_uuid = identity.session_id.as_uuid();
    let session_id = session_uuid.to_string();

    if let Err(err) =
        crate::extensions_events_scheduler::GenericEventDispatcher::with_default_handlers(None)
            .dispatch_lifecycle_event(pool, *event_id, event)
            .await
    {
        tracing::warn!(?err, %session_id, "generic extension event dispatcher failed");
    }

    let installs = sqlx::query(
        "SELECT i.id AS install_id, i.profile_id, i.package_id
         FROM extension_installs i
         JOIN extension_profiles p ON p.id = i.profile_id
         WHERE p.user_id = $1 AND p.deleted_at IS NULL
           AND i.removed_at IS NULL AND i.enabled = true AND NOT EXISTS (SELECT 1 FROM extension_temporary_enables t WHERE t.install_id = i.id AND t.closed_at IS NULL AND t.armed_generation = i.generation AND t.expires_at <= now())
           AND NOT EXISTS (SELECT 1 FROM extension_safe_mode s WHERE s.user_id = $1)
           AND i.package_id = ANY($2)",
    )
    .bind(owner_id)
    .bind(&[extension_packages::agent_graph::PACKAGE_ID])
    .fetch_all(pool)
    .await?;

    let event_name = match event {
        AgentSessionLifecycleEvent::Opened(_) => "session.opened",
        AgentSessionLifecycleEvent::TurnStarted(_) => "session.turn-started",
        AgentSessionLifecycleEvent::TurnEnded(_) => "session.turn-finished",
        AgentSessionLifecycleEvent::Settled(_) => "session.closed",
        _ => "session.updated",
    };

    for row in installs {
        let _install_id: Uuid = row.try_get("install_id")?;
        let profile_id: Uuid = row.try_get("profile_id")?;
        let package_id: String = row.try_get("package_id")?;

        if package_id == extension_packages::agent_graph::PACKAGE_ID {
            let host = PgGraphHost {
                pool: pool.clone(),
                profile_id,
                user_id: owner_id.to_owned(),
            };
            let delivery = GraphEventDelivery {
                event_id: event_id.to_string(),
                name: event_name.to_owned(),
                occurred_at: Utc::now().to_rfc3339(),
                payload: json!({
                    "sessionId": session_id,
                    "status": match event {
                        AgentSessionLifecycleEvent::TurnStarted(_) => "running",
                        AgentSessionLifecycleEvent::TurnEnded(_) | AgentSessionLifecycleEvent::Settled(_) => "done",
                        _ => "idle",
                    }
                }),
            };
            if let Err(err) = AgentGraph::on_event(&host, delivery).await {
                tracing::warn!(?err, %session_id, "agent-graph background handler failed");
            }
        }
    }
    Ok(())
}

struct PgGraphHost {
    pool: PgPool,
    profile_id: Uuid,
    user_id: String,
}

impl AgentGraphHost for PgGraphHost {
    fn aborted(&self) -> bool {
        false
    }
    async fn storage_get(
        &self,
        key: &str,
    ) -> Result<Option<GraphStored>, extension_packages::agent_graph::PackageError> {
        let res = fetch_stored_value(
            &self.pool,
            self.profile_id,
            extension_packages::agent_graph::PACKAGE_ID,
            &self.user_id,
            key,
        )
        .await
        .map_err(|_| {
            extension_packages::agent_graph::PackageError::new("host_unavailable", "db error")
        })?;
        Ok(res.map(|(value, revision)| GraphStored {
            value,
            revision: revision.max(0) as u64,
        }))
    }
    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, extension_packages::agent_graph::PackageError> {
        let rev = upsert_user_data(
            &self.pool,
            self.profile_id,
            extension_packages::agent_graph::PACKAGE_ID,
            &self.user_id,
            key,
            &value,
            if_revision.map(|r| r as i64),
        )
        .await
        .map_err(|e| extension_packages::agent_graph::PackageError::new(e.code, "storage_set"))?;
        Ok(rev.max(0) as u64)
    }
    async fn storage_delete(
        &self,
        key: &str,
    ) -> Result<(), extension_packages::agent_graph::PackageError> {
        sqlx::query(
            "DELETE FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_graph::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .execute(&self.pool)
        .await
        .map_err(|_| extension_packages::agent_graph::PackageError::new("host_unavailable", "db"))?;
        Ok(())
    }
    async fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> Result<Vec<String>, extension_packages::agent_graph::PackageError> {
        sqlx::query_scalar::<_, String>(
            "SELECT key FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND ($4 = '' OR starts_with(key, $4)) ORDER BY key LIMIT $5",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_graph::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(prefix)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(|_| extension_packages::agent_graph::PackageError::new("host_unavailable", "db"))
    }
    async fn session_get(
        &self,
        session_id: &str,
    ) -> Result<GraphSessionSnapshot, extension_packages::agent_graph::PackageError> {
        let sid = Uuid::parse_str(session_id).map_err(|_| {
            extension_packages::agent_graph::PackageError::new("not_found", "bad uuid")
        })?;
        let val = load_session_snapshot_json(&self.pool, sid)
            .await
            .map_err(|e| extension_packages::agent_graph::PackageError::new(e.code, "session"))?;
        Ok(GraphSessionSnapshot {
            id: session_id.to_owned(),
            title: val["ref"]["title"]
                .as_str()
                .unwrap_or("Agent Session")
                .to_owned(),
            status: val["status"].as_str().unwrap_or("idle").to_owned(),
            task_id: val["taskId"].as_str().map(str::to_owned),
            parent_session_id: None,
        })
    }
    async fn task_get(
        &self,
        task_id: &str,
    ) -> Result<GraphTaskSnapshot, extension_packages::agent_graph::PackageError> {
        let val = load_task_snapshot_json(&self.pool, task_id, &self.user_id)
            .await
            .map_err(|e| extension_packages::agent_graph::PackageError::new(e.code, "task"))?;
        Ok(GraphTaskSnapshot {
            id: task_id.to_owned(),
            title: val["ref"]["title"].as_str().unwrap_or(task_id).to_owned(),
            status: "open".to_owned(),
        })
    }
}

pub(crate) struct PgTracesHost {
    pub(crate) pool: PgPool,
    pub(crate) profile_id: Uuid,
    pub(crate) install_id: Uuid,
    pub(crate) user_id: String,
}

impl AgentTracesHost for PgTracesHost {
    fn now_ms(&self) -> i64 {
        Utc::now().timestamp_millis()
    }
    fn aborted(&self) -> bool {
        false
    }
    fn setting(&self, _key: &str) -> Option<Value> {
        None
    }
    fn has_network_connect(&self) -> bool {
        false
    }
    async fn storage_get(
        &self,
        key: &str,
    ) -> Result<Option<TracesStored>, extension_packages::agent_traces::PackageError> {
        let _ = self.install_id;
        let res = fetch_stored_value(
            &self.pool,
            self.profile_id,
            extension_packages::agent_traces::PACKAGE_ID,
            &self.user_id,
            key,
        )
        .await
        .map_err(|_| {
            extension_packages::agent_traces::PackageError::new("host_unavailable", "db")
        })?;
        Ok(res.map(|(value, revision)| TracesStored {
            value,
            revision: revision.max(0) as u64,
        }))
    }
    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, extension_packages::agent_traces::PackageError> {
        let rev = upsert_user_data(
            &self.pool,
            self.profile_id,
            extension_packages::agent_traces::PACKAGE_ID,
            &self.user_id,
            key,
            &value,
            if_revision.map(|r| r as i64),
        )
        .await
        .map_err(|e| extension_packages::agent_traces::PackageError::new(e.code, "storage_set"))?;
        Ok(rev.max(0) as u64)
    }
    async fn storage_delete(
        &self,
        key: &str,
    ) -> Result<(), extension_packages::agent_traces::PackageError> {
        sqlx::query(
            "DELETE FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_traces::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .execute(&self.pool)
        .await
        .map_err(|_| extension_packages::agent_traces::PackageError::new("host_unavailable", "db"))?;
        Ok(())
    }
    async fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> Result<Vec<String>, extension_packages::agent_traces::PackageError> {
        sqlx::query_scalar::<_, String>(
            "SELECT key FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND ($4 = '' OR starts_with(key, $4)) ORDER BY key LIMIT $5",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_traces::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(prefix)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(|_| extension_packages::agent_traces::PackageError::new("host_unavailable", "db"))
    }
    async fn session_get(
        &self,
        session_id: &str,
    ) -> Result<TracesSessionSnapshot, extension_packages::agent_traces::PackageError> {
        let sid = Uuid::parse_str(session_id).map_err(|_| {
            extension_packages::agent_traces::PackageError::new("not_found", "bad uuid")
        })?;
        let val = load_session_snapshot_json(&self.pool, sid)
            .await
            .map_err(|e| extension_packages::agent_traces::PackageError::new(e.code, "session"))?;
        Ok(TracesSessionSnapshot {
            id: session_id.to_owned(),
            title: val["ref"]["title"]
                .as_str()
                .unwrap_or("Agent Session")
                .to_owned(),
            status: val["status"].as_str().unwrap_or("idle").to_owned(),
        })
    }
    async fn session_journal(
        &self,
        session_id: &str,
    ) -> Result<Vec<TracesJournalEntry>, extension_packages::agent_traces::PackageError> {
        let sid = Uuid::parse_str(session_id).map_err(|_| {
            extension_packages::agent_traces::PackageError::new("not_found", "bad uuid")
        })?;
        let (_, traces) = load_projected_journal_raw(&self.pool, sid)
            .await
            .map_err(|_| {
                extension_packages::agent_traces::PackageError::new("host_unavailable", "db")
            })?;
        Ok(traces)
    }
    async fn post_otlp(
        &self,
        _endpoint: &str,
        _payload: Value,
    ) -> Result<(), extension_packages::agent_traces::PackageError> {
        Ok(())
    }
}

/// The hosts a bot's browser never visits: Rox's web app, sign-in and APIs in
/// this environment. A session of the owner there would act as the person.
pub(crate) fn rox_hosts() -> anyhow::Result<RoxHosts> {
    let urls = [
        service_urls::AppServiceUrl::new()?.to_string(),
        service_urls::AuthServiceUrl::new()?.to_string(),
        service_urls::ApiGatewayUrl::new()?.to_string(),
        service_urls::DocumentStorageServiceUrl::new()?.to_string(),
        service_urls::AgentHarnessServiceUrl::new()?.to_string(),
        service_urls::CognitionPublicUrl::new()?.to_string(),
        service_urls::ConnectorIssuerUrl::new()?.to_string(),
        service_urls::ConnectorApiUrl::new()?.to_string(),
        service_urls::McpPublicUrl::new()?.to_string(),
        service_urls::McpChatgptServiceUrl::new()?.to_string(),
        service_urls::SyncServiceUrl::new()?.to_string(),
    ];
    let hosts = urls
        .iter()
        .map(|url| {
            service_urls::Url::parse(url)?
                .host_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow::anyhow!("a Rox service URL names no host"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(RoxHosts::new(hosts))
}

/// One personal bot's rules for the browser package: the sites and logins its
/// owner keeps with the bot. The package's own settings are not read.
pub(crate) struct BotBrowser<Repo> {
    pub(crate) bot: BotId,
    pub(crate) access: std::sync::Arc<browser_access::BrowserAccess<Repo>>,
    pub(crate) logins: BrowserLogins<Repo>,
    pub(crate) notices: std::sync::Arc<dyn BrowserNotices>,
    /// The names of the services the bot reaches without a browser.
    pub(crate) connected_services: Vec<String>,
}

type BrowserPackageError = agent_browser::PackageError;

fn browser_refusal(error: BrowserAccessError) -> BrowserPackageError {
    let code = match &error {
        BrowserAccessError::RoxSite => ROX_HOST,
        // A bot that is gone has no access left.
        BrowserAccessError::AccessChanged | BrowserAccessError::NotFound => ACCESS_CHANGED,
        BrowserAccessError::OwnerAway => OWNER_AWAY,
        BrowserAccessError::Paused => "bot_paused",
        BrowserAccessError::NotAllowed
        | BrowserAccessError::InvalidSite(_)
        | BrowserAccessError::TooManySites
        | BrowserAccessError::PersonOnly => "host_not_allowed",
        BrowserAccessError::Internal(report) => {
            tracing::error!(error = ?report, "a bot's browser access failed");
            "host_unavailable"
        }
    };
    BrowserPackageError::new(code, error.to_string())
}

fn bot_visit(visit: Visit<'_>) -> browser_access::Visit<'_> {
    browser_access::Visit {
        host: visit.host,
        browser_session: visit.browser_session_id,
        revision: visit.revision,
    }
}

impl<Repo: BrowserAccessRepo> agent_browser::BrowserAccess for BotBrowser<Repo> {
    async fn for_new_session(&self) -> Result<SessionAccess, BrowserPackageError> {
        // The revision is read first: a login revoked in between stops the
        // browser at its first step.
        let current = self
            .access
            .for_new_session(self.bot)
            .await
            .map_err(browser_refusal)?;
        let logins = self.logins.load(self.bot).await.map_err(browser_refusal)?;
        Ok(SessionAccess {
            allowed_hosts: current
                .sites
                .iter()
                .flat_map(|site| [site.as_str().to_owned(), format!("*.{}", site.as_str())])
                .collect(),
            revision: current.revision,
            // Without a login that can't be read, its site asks to sign in.
            logins: logins
                .iter()
                .filter_map(|login| {
                    LoginState::from_secret_bytes(login.expose())
                        .inspect_err(|error| {
                            tracing::error!(code = error.code, "a bot's saved login is unreadable");
                        })
                        .ok()
                })
                .collect(),
        })
    }

    async fn connected_services(&self) -> Result<Vec<String>, BrowserPackageError> {
        Ok(self.connected_services.clone())
    }

    async fn check(&self, visit: Visit<'_>) -> Result<(), BrowserPackageError> {
        self.access
            .check(self.bot, bot_visit(visit))
            .await
            .map_err(browser_refusal)
    }

    async fn login_site(&self, visit: Visit<'_>) -> Result<Option<String>, BrowserPackageError> {
        self.access
            .listed_site(self.bot, bot_visit(visit))
            .await
            .map(|site| Some(site.as_str().to_owned()))
            .map_err(browser_refusal)
    }

    async fn save_login(
        &self,
        visit: Visit<'_>,
        login: &LoginState,
    ) -> Result<(), BrowserPackageError> {
        let expires_at = login
            .expires_at_secs()
            .and_then(|secs| i64::try_from(secs).ok())
            .and_then(|secs| DateTime::from_timestamp(secs, 0));
        let secret = LoginSecret::new(login.to_secret_bytes()?);
        self.logins
            .save(self.bot, bot_visit(visit), &secret, expires_at)
            .await
            .map(drop)
            .map_err(browser_refusal)
    }

    async fn call_owner(&self, visit: Visit<'_>) -> Result<(), BrowserPackageError> {
        let Some(browser_session) = visit.browser_session_id else {
            return Ok(());
        };
        self.access
            .call_owner(self.notices.as_ref(), self.bot, visit.host, browser_session)
            .await
            .map_err(browser_refusal)
    }

    async fn ask_owner(
        &self,
        visit: Visit<'_>,
        ask: OwnerAsk<'_>,
    ) -> Result<(), BrowserPackageError> {
        let Some(browser_session) = visit.browser_session_id else {
            return Ok(());
        };
        let ask = TakeoverAsk {
            browser_session,
            request_id: ask.request_id,
            reason: ask.reason,
            reminder: ask.reminder,
        };
        self.access
            .ask_owner(self.notices.as_ref(), self.bot, visit.host, ask)
            .await
            .map_err(browser_refusal)
    }

    fn allows_scripts(&self) -> bool {
        false
    }
}

pub(crate) struct PgActivityBoardHost {
    pub(crate) now_ms: i64,
    pub(crate) engine: BoardEngine,
}

impl ActivityBoardHost for PgActivityBoardHost {
    fn now_ms(&self) -> i64 {
        self.now_ms
    }
    fn stale_after_seconds(&self) -> u64 {
        60
    }
    fn group_by(&self) -> GroupBy {
        GroupBy::Project
    }
    fn recent_completed_limit(&self) -> usize {
        20
    }
    fn engine(&self) -> &BoardEngine {
        &self.engine
    }
}
