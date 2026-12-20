//! A platform owner is a deployment binding, never a permission on a team or staff role.
//! All domain mutations share the same audited, signed command boundary.

#[cfg(test)]
mod test;

use agent_correlation_inbound::{CorrelationState, propagate};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::{MethodFilter, on},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use rox_auth::{
    credential::{CredentialKind, TokenSource, request_credential},
    middleware::decode_jwt::{JwtValidationArgs, validate_macro_access_token},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Acquire, PgConnection, PgPool};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::Instant;
use uuid::Uuid;

use super::context::ApiContext;
use crate::service::webauthn::{self, AssertionInput, WebAuthnConfig, WebAuthnError};
use crate::service::{
    owner_admins, owner_allocations, owner_capacity,
    owner_change::{Change, ChangeError},
    owner_directory, owner_membership, owner_policy, owner_services, owner_supply,
    owner_team_limits,
};

pub(super) const CSRF: &str = "x-rox-owner-csrf";

const ANONYMOUS_AUDIT_LIMIT: usize = 8;
const AUDIT_JOURNAL_LOCK: i64 = i64::from_be_bytes(*b"roxowner");

struct OwnerState {
    db: PgPool,
    jwt: JwtValidationArgs,
    owner: Option<Uuid>,
    owner_emails: Vec<String>,
    check_db_admins: bool,
    passkey_sha256: Option<[u8; 32]>,
    webauthn: WebAuthnConfig,
    anonymous_audit_slots: Mutex<[Instant; ANONYMOUS_AUDIT_LIMIT]>,
}

fn configured_owner(value: Option<&str>) -> Option<Uuid> {
    Uuid::parse_str(value?.trim())
        .ok()
        .filter(|id| !id.is_nil())
}

fn parse_owner_emails(raw: Option<&str>) -> Vec<String> {
    raw.unwrap_or("")
        .split(',')
        .filter_map(owner_admins::normalize_admin_email)
        .collect()
}

impl OwnerState {
    fn from_env(db: PgPool, jwt: JwtValidationArgs, webauthn: WebAuthnConfig) -> Self {
        let setting = |key| rox_env_var::optional_read_env_var(key).ok().flatten();
        let mut state = Self::new(
            db,
            jwt,
            setting("ROX_OWNER_ACCOUNT_ID").as_deref(),
            setting("ROX_OWNER_PASSKEY_SHA256").as_deref(),
            webauthn,
        );
        let emails_raw = setting("ROX_OWNER_EMAILS");
        state.owner_emails = match emails_raw.as_deref() {
            Some(v) => parse_owner_emails(Some(v)),
            None => vec![owner_admins::DEFAULT_BOOTSTRAP_OWNER_EMAIL.to_owned()],
        };
        state.check_db_admins = true;
        state
    }

    fn new(
        db: PgPool,
        jwt: JwtValidationArgs,
        owner: Option<&str>,
        passkey: Option<&str>,
        mut webauthn: WebAuthnConfig,
    ) -> Self {
        webauthn.require_user_verification = true;
        Self {
            db,
            jwt,
            owner: configured_owner(owner),
            owner_emails: Vec::new(),
            check_db_admins: false,
            // Unpadded base64url of SHA-256 over the exact stored public_key_cose
            // bytes. Only deployment configuration can authorize a command key.
            passkey_sha256: passkey.and_then(|value| {
                let mut digest = [0; 32];
                let len = URL_SAFE_NO_PAD
                    .decode_slice(value.trim(), &mut digest)
                    .ok()?;
                (len == digest.len()).then_some(digest)
            }),
            webauthn,
            anonymous_audit_slots: Mutex::new([Instant::now(); ANONYMOUS_AUDIT_LIMIT]),
        }
    }

    // Each slot admits one rejection per rolling minute, across all routes and
    // both mounts. No request-controlled keys or locks across await points.
    fn admit_anonymous_audit(&self) -> bool {
        let mut slots = self
            .anonymous_audit_slots
            .lock()
            .expect("anonymous audit budget");
        let now = Instant::now();
        let Some(slot) = slots.iter_mut().find(|deadline| **deadline <= now) else {
            return false;
        };
        *slot = now + Duration::from_secs(60);
        true
    }

    fn command_key(&self) -> Result<&[u8; 32], Failure> {
        self.passkey_sha256.as_ref().ok_or(Failure::Forbidden)
    }
}

pub(super) fn router(ctx: &ApiContext, correlation: CorrelationState) -> Router {
    router_with_state(
        OwnerState::from_env(
            ctx.db.clone(),
            ctx.jwt_args.clone(),
            WebAuthnConfig::from_env(),
        ),
        correlation,
    )
}

#[derive(Clone, Copy)]
enum Endpoint {
    Session,
    Audit,
    Read,
    Preview,
    Execute,
    Download,
}

impl Endpoint {
    fn name(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Audit => "audit",
            Self::Read => "read",
            Self::Preview => "preview",
            Self::Execute => "execute",
            Self::Download => "download",
        }
    }
}

fn router_with_state(state: OwnerState, correlation: CorrelationState) -> Router {
    use Endpoint::*;
    let state = Arc::new(state);
    let route = |method, endpoint| {
        on(method, move |State(s), r| serve(s, endpoint, r)).route_layer(from_fn_with_state(
            (correlation.clone(), state.clone(), endpoint),
            audited_attribution,
        ))
    };
    Router::new()
        .route("/owner/session", route(MethodFilter::GET, Session))
        .route("/owner/audit", route(MethodFilter::GET, Audit))
        .route("/owner/read", route(MethodFilter::POST, Read))
        .route(
            "/owner/commands/preview",
            route(MethodFilter::POST, Preview),
        )
        .route(
            "/owner/commands/execute",
            route(MethodFilter::POST, Execute),
        )
        .route("/owner/exports/{id}", route(MethodFilter::GET, Download))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .with_state(state)
}

#[derive(Clone, Copy)]
enum Failure {
    Invalid,
    Missing,
    Unauthorized,
    Forbidden,
    MethodNotAllowed,
    LastOwner,
    Conflict,
    Unavailable,
}

impl Failure {
    fn details(self) -> (StatusCode, &'static str) {
        match self {
            Self::Invalid => (StatusCode::BAD_REQUEST, "invalid_request"),
            Self::Missing => (StatusCode::NOT_FOUND, "not_found"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed"),
            Self::LastOwner => (StatusCode::FORBIDDEN, "last_owner"),
            Self::Conflict => (StatusCode::CONFLICT, "conflict"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "owner_unavailable"),
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, code) = self.details();
        let mut response = (status, Json(json!({"code":code}))).into_response();
        if matches!(self, Self::MethodNotAllowed) {
            response
                .headers_mut()
                .insert(header::ALLOW, HeaderValue::from_static("GET"));
        }
        response
    }
}

impl From<ChangeError> for Failure {
    fn from(error: ChangeError) -> Self {
        match error {
            ChangeError::Invalid => Self::Invalid,
            ChangeError::Conflict => Self::Conflict,
            ChangeError::Forbidden => Self::Forbidden,
            ChangeError::Missing => Self::Missing,
            ChangeError::Database(error) => error.into(),
        }
    }
}

impl From<WebAuthnError> for Failure {
    fn from(error: WebAuthnError) -> Self {
        match error {
            WebAuthnError::Database(_) => Self::Unavailable,
            _ => Self::Forbidden,
        }
    }
}

impl From<sqlx::Error> for Failure {
    fn from(error: sqlx::Error) -> Self {
        if let Some(db) = error.as_database_error()
            && matches!(db.code().as_deref(), Some("40001" | "40P01"))
        {
            return Self::Conflict;
        }
        // A database error can contain the offending row or one of the input values.
        tracing::error!("owner transaction failed");
        Self::Unavailable
    }
}

struct DirectSession {
    subject: Uuid,
    profile: String,
    fingerprint: [u8; 32],
    expires_at: i64,
}

fn direct_session(parts: &mut Parts, jwt: &JwtValidationArgs) -> Result<DirectSession, Failure> {
    let headers = &parts.headers;
    if headers.get_all(header::AUTHORIZATION).iter().count() > 1
        || [
            rox_authorization_inbound::CODE_EXECUTION_HEADER,
            rox_auth::constant::INTERNAL_MACRO_USER_ID_HEADER,
            "x-internal-fusionauth-user-id",
            "x-internal-macro-organization-id",
            "x-document-storage-service-user-id",
            "x-macro-harness-for-macro-user-id",
            "x-macro-bot-for-macro-user-id",
            "x-macro-bot-for-fusionauth-user-id",
            "x-macro-bot-for-organization-id",
            "x-macro-bot-scope",
            "x-rox-target-account-id",
            "x-rox-acting-as-account-id",
            "x-rox-team-delegation",
            "x-rox-team-owner-view",
        ]
        .iter()
        .any(|name| headers.contains_key(*name))
    {
        return Err(Failure::Forbidden);
    }
    let credential = request_credential(parts).map_err(|_| Failure::Forbidden)?;
    let token = match credential.kind {
        CredentialKind::UserToken {
            token,
            source: TokenSource::Cookie | TokenSource::Bearer,
        } if credential.user_tokens.len() == 1 => token,
        CredentialKind::None => return Err(Failure::Unauthorized),
        _ => return Err(Failure::Forbidden),
    };
    // Only a FusionAuth session, never the local development override or an API JWT.
    let claims = validate_macro_access_token(&token, jwt).map_err(|_| Failure::Unauthorized)?;
    let expires_at = i64::try_from(claims.exp).map_err(|_| Failure::Unauthorized)?;
    if expires_at <= Utc::now().timestamp() {
        return Err(Failure::Unauthorized);
    }
    let subject = Uuid::parse_str(&claims.fusion_user_id).map_err(|_| Failure::Forbidden)?;
    // The common session decoder omits sub and delegation claims. Inspect those
    // only on the very same compact JWT whose signature was verified above.
    let payload = token.split('.').nth(1).ok_or(Failure::Unauthorized)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| Failure::Unauthorized)?;
    let signed: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Unauthorized)?;
    if subject.is_nil()
        || signed["sub"].as_str() != Some(claims.fusion_user_id.as_str())
        || claims
            .root_rox_id
            .as_ref()
            .is_some_and(|root| root != &claims.fusion_user_id)
        || [
            "act",
            "actor",
            "impersonator",
            "agent_id",
            "agent_via",
            "routine_id",
            "artifact_id",
        ]
        .iter()
        .any(|name| !signed[*name].is_null())
        || signed["authenticationType"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("impersonation"))
    {
        return Err(Failure::Forbidden);
    }
    Ok(DirectSession {
        subject,
        profile: claims.rox_user_id,
        fingerprint: webauthn::session_stepup_fingerprint_for_token(&token),
        expires_at,
    })
}

impl DirectSession {
    fn csrf(&self, owner: Uuid) -> Hmac<Sha256> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.fingerprint).expect("HMAC accepts a SHA-256 key");
        mac.update(b"rox:owner:csrf:v1");
        mac.update(owner.as_bytes());
        mac
    }

    fn protect_origin(
        &self,
        state: &OwnerState,
        endpoint: Endpoint,
        headers: &HeaderMap,
    ) -> Result<Option<Vec<u8>>, Failure> {
        if state.owner.is_none() && state.owner_emails.is_empty() && !state.check_db_admins {
            return Err(Failure::Forbidden);
        }
        let protected = matches!(
            endpoint,
            Endpoint::Read | Endpoint::Preview | Endpoint::Execute
        );
        if protected || headers.contains_key(header::ORIGIN) {
            let mut origins = headers.get_all(header::ORIGIN).iter();
            if origins.next().and_then(|v| v.to_str().ok())
                != Some(state.webauthn.expected_origin.as_str())
                || origins.next().is_some()
            {
                return Err(Failure::Forbidden);
            }
        }
        if protected {
            let mut tokens = headers.get_all(CSRF).iter();
            let token = tokens.next().ok_or(Failure::Forbidden)?;
            if tokens.next().is_some() {
                return Err(Failure::Forbidden);
            }
            let bytes = URL_SAFE_NO_PAD
                .decode(token.as_bytes())
                .map_err(|_| Failure::Forbidden)?;
            return Ok(Some(bytes));
        }
        Ok(None)
    }

    fn verify_csrf(&self, owner: Uuid, csrf_bytes: Option<&[u8]>) -> Result<(), Failure> {
        if let Some(bytes) = csrf_bytes {
            self.csrf(owner)
                .verify_slice(bytes)
                .map_err(|_| Failure::Forbidden)?;
        }
        Ok(())
    }

    async fn lock_account(&self, conn: &mut PgConnection) -> Result<Option<Uuid>, Failure> {
        // A stable parent serializes version checks even before the first grant
        // exists. Lock the live identity links until audit and result commit.
        Ok(sqlx::query_scalar!(
            r#"
            SELECT a.id FROM accounts a
            JOIN account_user_links l ON l.account_id=a.id
            JOIN "User" p ON p.id=l.user_profile_id AND p.rox_user_id=l.rox_user_id
            JOIN rox_user u ON u.id=l.rox_user_id
            WHERE l.rox_user_id=$1 AND l.user_profile_id=$2 AND l.is_primary
              AND NOT p."isAgent" AND u.signup_confirmed AND a.status='active'
            FOR UPDATE OF a FOR SHARE OF l,p,u"#,
            self.subject,
            self.profile,
        )
        .fetch_optional(conn)
        .await?)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AuditFilter {
    from: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
    action: Option<String>,
    before_id: Option<i64>,
    limit: Option<i64>,
}

impl AuditFilter {
    fn validate(&self) -> Result<(), Failure> {
        if matches!((self.from,self.until),(Some(a),Some(b)) if a>=b)
            || self.before_id.is_some_and(|n| n <= 0)
            || !(1..=500).contains(&self.limit.unwrap_or(100))
            || !matches!(
                self.action.as_deref(),
                None | Some(
                    "session"
                        | "audit"
                        | "preview"
                        | "execute"
                        | "download"
                        | "issue_audit_export"
                        | "revoke_export"
                        | "revoke_owner"
                        | "read"
                        | "directory"
                        | "membership"
                        | "policy"
                        | "services"
                        | "capacity"
                        | "supply"
                        | "allocations"
                        | "team_limits"
                        | "admins"
                )
            )
        {
            return Err(Failure::Invalid);
        }
        Ok(())
    }

    async fn snapshot(
        &self,
        conn: &mut PgConnection,
        request_id: Uuid,
    ) -> Result<(Vec<i64>, Option<i64>), Failure> {
        let limit = self.limit.unwrap_or(100);
        let mut ids = sqlx::query_scalar!(
            "SELECT event_id FROM owner_audit_events WHERE request_id <> $1
             AND ($2::timestamptz IS NULL OR occurred_at >= $2)
             AND ($3::timestamptz IS NULL OR occurred_at < $3)
             AND ($4::text IS NULL OR action = $4)
             AND ($5::bigint IS NULL OR event_id < $5)
             ORDER BY event_id DESC LIMIT $6",
            request_id,
            self.from,
            self.until,
            self.action.as_deref(),
            self.before_id,
            limit + 1,
        )
        .fetch_all(conn)
        .await?;
        let next = if ids.len() > limit as usize {
            ids.pop();
            ids.last().copied()
        } else {
            None
        };
        Ok((ids, next))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Reason {
    SecurityReview,
    IncidentResponse,
    AccessReview,
    PrivacyRequest,
    EntitlementChange,
    AccountManagement,
    PolicyChange,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Domain {
    Directory,
    Membership,
    Policy,
    Services,
    Capacity,
    Supply,
    Allocations,
    TeamLimits,
    Admins,
}

impl Domain {
    fn name(self) -> &'static str {
        match self {
            Self::Directory => "directory",
            Self::Membership => "membership",
            Self::Policy => "policy",
            Self::Services => "services",
            Self::Capacity => "capacity",
            Self::Supply => "supply",
            Self::Allocations => "allocations",
            Self::TeamLimits => "team_limits",
            Self::Admins => "admins",
        }
    }

    async fn read(self, conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
        match self {
            Self::Directory => owner_directory::read(conn, query).await,
            Self::Membership => owner_membership::read(conn, query).await,
            Self::Policy => owner_policy::read(conn, query).await,
            Self::Services => owner_services::read(conn, query).await,
            Self::Capacity => owner_capacity::read(conn, query).await,
            Self::Supply => owner_supply::read(conn, query).await,
            Self::Allocations => owner_allocations::read(conn, query).await,
            Self::TeamLimits => owner_team_limits::read(conn, query).await,
            Self::Admins => owner_admins::read(conn, query).await,
        }
    }

    async fn prepare(
        self,
        conn: &mut PgConnection,
        input: &Value,
    ) -> Result<(Change, Prepared), ChangeError> {
        Ok(match self {
            Self::Directory => {
                let (change, action) = owner_directory::prepare(conn, input).await?;
                (change, Prepared::Directory(action))
            }
            Self::Membership => {
                let (change, action) = owner_membership::prepare(conn, input).await?;
                (change, Prepared::Membership(action))
            }
            Self::Policy => {
                let (change, action) = owner_policy::prepare(conn, input).await?;
                (change, Prepared::Policy(action))
            }
            Self::Services => {
                let (change, action) = owner_services::prepare(conn, input).await?;
                (change, Prepared::Services(action))
            }
            Self::Supply => {
                let (change, action) = owner_supply::prepare(conn, input).await?;
                (change, Prepared::Supply(action))
            }
            Self::Allocations => {
                let (change, action) = owner_allocations::prepare(conn, input).await?;
                (change, Prepared::Allocations(action))
            }
            Self::TeamLimits => {
                let (change, action) = owner_team_limits::prepare(conn, input).await?;
                (change, Prepared::TeamLimits(action))
            }
            Self::Admins => {
                let (change, action) = owner_admins::prepare(conn, input).await?;
                (change, Prepared::Admins(action))
            }
            Self::Capacity => {
                return Err(ChangeError::Invalid);
            }
        })
    }
}

// Apply the exact action whose projection was checked against the signature.
// A second lookup under READ COMMITTED could resolve a different target.
enum Prepared {
    Directory(owner_directory::Prepared),
    Membership(owner_membership::Prepared),
    Policy(owner_policy::Prepared),
    Services(owner_services::Prepared),
    Supply(owner_supply::Prepared),
    Allocations(owner_allocations::Prepared),
    TeamLimits(owner_team_limits::Prepared),
    Admins(owner_admins::Prepared),
}

impl Prepared {
    async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        match self {
            Self::Directory(action) => action.apply(conn, owner, command_id).await,
            Self::Membership(action) => action.apply(conn, owner, command_id).await,
            Self::Policy(action) => action.apply(conn, owner, command_id).await,
            Self::Services(action) => action.apply(conn, owner, command_id).await,
            Self::Supply(action) => action.apply(conn, owner, command_id).await,
            Self::Allocations(action) => action.apply(conn, owner, command_id).await,
            Self::TeamLimits(action) => action.apply(conn, owner, command_id).await,
            Self::Admins(action) => action.apply(conn, owner, command_id).await,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DomainRead {
    domain: Domain,
    query: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    IssueAuditExport { filter: AuditFilter },
    RevokeExport { export_id: Uuid },
    RevokeOwner { account_id: Uuid },
    Change { domain: Domain, input: Value },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Command {
    command_id: Uuid,
    reason: Reason,
    action: Action,
}

impl Command {
    fn target(&self) -> (&'static str, Option<Uuid>) {
        match self.action {
            Action::IssueAuditExport { .. } => ("issue_audit_export", Some(self.command_id)),
            Action::RevokeExport { export_id } => ("revoke_export", Some(export_id)),
            Action::RevokeOwner { account_id } => ("revoke_owner", Some(account_id)),
            // Derived from locked records, never a separate client-supplied target.
            Action::Change { domain, .. } => (domain.name(), None),
        }
    }
    fn validate(&self) -> Result<(), Failure> {
        if self.command_id.is_nil() || self.target().1.is_some_and(|id| id.is_nil()) {
            return Err(Failure::Invalid);
        }
        if let Action::IssueAuditExport { filter } = &self.action {
            filter.validate()?;
        }
        Ok(())
    }
    fn fingerprint(&self) -> Result<[u8; 32], Failure> {
        if matches!(self.action, Action::Change { .. }) {
            return fingerprint(self);
        }
        // Keep the original wire digest for outstanding export confirmations.
        Ok(Sha256::digest(serde_json::to_vec(self).map_err(|_| Failure::Invalid)?).into())
    }
}

fn fingerprint(value: &impl Serialize) -> Result<[u8; 32], Failure> {
    let mut value = serde_json::to_value(value).map_err(|_| Failure::Invalid)?;
    value.sort_all_objects();
    Ok(Sha256::digest(serde_json::to_vec(&value).map_err(|_| Failure::Invalid)?).into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assertion {
    credential_id: String,
    client_data_json: String,
    authenticator_data: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    command: Command,
    preview_id: Uuid,
    version: i64,
    assertion: Assertion,
}

enum Operation {
    Session,
    Audit(AuditFilter),
    Read(DomainRead),
    Preview(Command),
    Execute(Confirmation),
    Download(Uuid),
}

impl Operation {
    async fn parse(
        endpoint: Endpoint,
        mut parts: Parts,
        body: axum::body::Body,
    ) -> Result<Self, Failure> {
        if !matches!(endpoint, Endpoint::Audit) && parts.uri.query().is_some() {
            return Err(Failure::Invalid);
        }
        Ok(match endpoint {
            Endpoint::Session => Self::Session,
            Endpoint::Audit => {
                let Query(filter) =
                    Query::<AuditFilter>::try_from_uri(&parts.uri).map_err(|_| Failure::Invalid)?;
                filter.validate()?;
                Self::Audit(filter)
            }
            Endpoint::Download => {
                // Axum implicitly dispatches HEAD to GET, discarding its body.
                if parts.method == Method::HEAD {
                    return Err(Failure::MethodNotAllowed);
                }
                let Path(id) = Path::<Uuid>::from_request_parts(&mut parts, &())
                    .await
                    .map_err(|_| Failure::Invalid)?;
                Self::Download(id)
            }
            Endpoint::Read => {
                let Json(read) =
                    Json::<DomainRead>::from_request(Request::from_parts(parts, body), &())
                        .await
                        .map_err(|_| Failure::Invalid)?;
                Self::Read(read)
            }
            Endpoint::Preview => {
                let Json(cmd) =
                    Json::<Command>::from_request(Request::from_parts(parts, body), &())
                        .await
                        .map_err(|_| Failure::Invalid)?;
                cmd.validate()?;
                Self::Preview(cmd)
            }
            Endpoint::Execute => {
                let Json(proof) =
                    Json::<Confirmation>::from_request(Request::from_parts(parts, body), &())
                        .await
                        .map_err(|_| Failure::Invalid)?;
                proof.command.validate()?;
                Self::Execute(proof)
            }
        })
    }
}

// Only enum values, opaque IDs and explicitly projected fields enter the journal.
// Never persist wire bodies, assertion data, session credentials or error strings.
struct Event {
    request_id: Uuid,
    actor: Option<Uuid>,
    operation: &'static str,
    action: &'static str,
    command_id: Option<Uuid>,
    target_id: Option<Uuid>,
    reason: Option<Value>,
    scope: Option<Value>,
    before: Option<Value>,
    after: Option<Value>,
    replay_of: Option<Uuid>,
}

impl Event {
    fn new(endpoint: Endpoint, actor: Option<Uuid>, op: Option<&Operation>) -> Self {
        let mut event = Self {
            request_id: Uuid::now_v7(),
            actor,
            operation: endpoint.name(),
            action: endpoint.name(),
            command_id: None,
            target_id: None,
            reason: None,
            scope: None,
            before: None,
            after: None,
            replay_of: None,
        };
        match op {
            Some(
                Operation::Preview(command) | Operation::Execute(Confirmation { command, .. }),
            ) => {
                let (action, target) = command.target();
                event.action = action;
                event.target_id = target;
                event.command_id = Some(command.command_id);
                event.reason = Some(json!(command.reason));
                if let Action::IssueAuditExport { filter } = &command.action {
                    event.scope = Some(json!(filter));
                }
            }
            Some(Operation::Read(read)) => event.action = read.domain.name(),
            Some(Operation::Download(id)) => event.target_id = Some(*id),
            Some(Operation::Audit(filter)) => event.scope = Some(json!(filter)),
            _ => {}
        }
        event
    }

    // Take the journal lock before *any* actor or target row, including for
    // denials. Otherwise an actor can hold the very account an owner is editing
    // while waiting for that owner's audit entry to commit.
    async fn lock_journal(conn: &mut PgConnection) -> Result<(), Failure> {
        sqlx::query!(
            "SELECT 1 AS locked FROM pg_advisory_xact_lock($1)",
            AUDIT_JOURNAL_LOCK,
        )
        .fetch_one(conn)
        .await?;
        Ok(())
    }

    async fn record(
        &self,
        conn: &mut PgConnection,
        phase: &str,
        outcome: &str,
    ) -> Result<(), Failure> {
        sqlx::query!(
            "INSERT INTO owner_audit_events
             (request_id,actor_account_id,operation,action,target_id,command_id,reason,
              scope,before_value,after_value,phase,outcome,replay_of)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
            self.request_id,
            self.actor,
            self.operation,
            self.action,
            self.target_id,
            self.command_id,
            self.reason.as_ref().and_then(Value::as_str),
            self.scope,
            self.before,
            self.after,
            phase,
            outcome,
            self.replay_of,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

// An internal response extension, never a client-controlled header. Even failed
// owner transactions have been handled and must not be logged as attribution errors.
#[derive(Clone, Copy)]
struct OwnerHandled;

async fn serve(state: Arc<OwnerState>, endpoint: Endpoint, request: Request) -> Response {
    let mut response = match transact(&state, endpoint, request).await {
        Ok(value) => {
            let mut response = Json(value).into_response();
            if matches!(endpoint, Endpoint::Download) {
                response.headers_mut().insert(
                    header::CONTENT_DISPOSITION,
                    HeaderValue::from_static("attachment; filename=\"owner-audit.json\""),
                );
            }
            response
        }
        Err(failure) => failure.into_response(),
    };
    response.extensions_mut().insert(OwnerHandled);
    response
}

async fn record_anonymous_rejection(
    state: &OwnerState,
    endpoint: Endpoint,
    outcome: &str,
) -> Result<(), Failure> {
    if !state.admit_anonymous_audit() {
        return Ok(());
    }
    let mut tx = state.db.begin().await?;
    Event::lock_journal(&mut tx).await?;
    let event = Event::new(endpoint, None, None);
    event.record(&mut tx, "attempt", "started").await?;
    event.record(&mut tx, "result", outcome).await?;
    tx.commit().await?;
    Ok(())
}

async fn audited_attribution(
    State((correlation, state, endpoint)): State<(CorrelationState, Arc<OwnerState>, Endpoint)>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = propagate(State(correlation), request, next).await;
    if response.extensions_mut().remove::<OwnerHandled>().is_none()
        && let Err(failure) =
            record_anonymous_rejection(&state, endpoint, "attribution_rejected").await
    {
        response = failure.into_response();
    }
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

async fn is_admitted_owner(
    conn: &mut PgConnection,
    state: &OwnerState,
    actor_id: Uuid,
) -> Result<bool, Failure> {
    if Some(actor_id) == state.owner {
        return Ok(true);
    }
    if state.owner_emails.is_empty() && !state.check_db_admins {
        return Ok(false);
    }
    let rows = sqlx::query(
        r#"SELECT lower(COALESCE(u.email, '')) AS email,
                  lower(COALESCE(h.normalized, '')) AS handle
           FROM account_user_links l
           JOIN rox_user u ON u.id = l.rox_user_id
           LEFT JOIN handles h ON h.account_id = l.account_id AND h.state = 'active'
           WHERE l.account_id = $1"#,
    )
    .bind(actor_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut emails: Vec<String> = Vec::new();
    for row in rows {
        use sqlx::Row;
        let email: String = row.try_get("email")?;
        if !email.is_empty() && !emails.contains(&email) {
            emails.push(email);
        }
        let handle: String = row.try_get("handle")?;
        if !handle.is_empty() {
            let rox_email = format!("{handle}@rox.one");
            if !emails.contains(&rox_email) {
                emails.push(rox_email);
            }
        }
    }

    if emails.iter().any(|e| state.owner_emails.contains(e)) {
        return Ok(true);
    }

    if state.check_db_admins {
        let table_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM information_schema.tables
                WHERE table_schema = 'public' AND table_name = 'owner_platform_admins'
            )",
        )
        .fetch_one(&mut *conn)
        .await?;
        if table_exists {
            let admitted: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                    SELECT 1 FROM owner_platform_admins
                    WHERE revoked_at IS NULL
                      AND (account_id = $1 OR lower(email) = ANY($2))
                )",
            )
            .bind(actor_id)
            .bind(&emails)
            .fetch_one(&mut *conn)
            .await?;
            if admitted {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

async fn transact(
    state: &OwnerState,
    endpoint: Endpoint,
    request: Request,
) -> Result<Value, Failure> {
    let (mut parts, body) = request.into_parts();
    let auth = match direct_session(&mut parts, &state.jwt) {
        Ok(auth) => auth,
        Err(error) => {
            record_anonymous_rejection(state, endpoint, error.details().1).await?;
            return Err(error);
        }
    };
    // Never wait for the browser's request body with an account or journal locked.
    let (csrf_bytes, op) = match auth.protect_origin(state, endpoint, &parts.headers) {
        Err(error) => (None, Err(error)),
        Ok(csrf) => (csrf, Operation::parse(endpoint, parts, body).await),
    };
    let policy = matches!(
        &op,
        Ok(Operation::Preview(command) | Operation::Execute(Confirmation { command, .. }))
            if matches!(command.action, Action::Change { domain: Domain::Policy, .. })
    );
    let mut conn = state.db.acquire().await?;
    if policy {
        // Waiting inside REPEATABLE READ would freeze a pre-lock snapshot.
        // Never return a session lock to the pool, even on cancellation.
        conn.close_on_drop();
        sqlx::query!(
            "SELECT 1 AS locked FROM pg_advisory_lock($1)",
            AUDIT_JOURNAL_LOCK
        )
        .fetch_one(&mut *conn)
        .await?;
    }
    let mut tx = conn.begin().await?;
    if policy {
        sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
    } else {
        Event::lock_journal(&mut tx).await?;
    }
    let actor = auth.lock_account(&mut tx).await?;
    let mut event = Event::new(endpoint, actor, op.as_ref().ok());
    event.record(&mut tx, "attempt", "started").await?;
    let admitted = match actor {
        Some(id) => is_admitted_owner(&mut tx, state, id).await?,
        None => false,
    };
    let result = match (actor, admitted) {
        (Some(id), true) => {
            if auth.expires_at <= Utc::now().timestamp() {
                Err(Failure::Unauthorized)
            } else if let Err(error) = auth.verify_csrf(id, csrf_bytes.as_deref()) {
                Err(error)
            } else {
                match op {
                    Err(error) => Err(error),
                    Ok(op) => {
                        // A failed assertion, stale version or database constraint must
                        // leave nothing behind except the denial in the outer transaction.
                        let mut work = tx.begin().await?;
                        let result = apply(&mut work, state, &auth, id, op, &mut event).await;
                        if result.is_ok() {
                            work.commit().await?;
                        } else {
                            work.rollback().await?;
                        }
                        result
                    }
                }
            }
        }
        _ => Err(Failure::Forbidden),
    };
    let outcome = match &result {
        Err(error) => {
            event.after = None;
            error.details().1
        }
        Ok(_) if event.replay_of.is_some() => "replayed",
        Ok(_) if matches!(endpoint, Endpoint::Execute) => "applied",
        Ok(_) => "allowed",
    };
    event.record(&mut tx, "result", outcome).await?;
    tx.commit().await?;
    result
}

async fn apply(
    conn: &mut PgConnection,
    state: &OwnerState,
    auth: &DirectSession,
    owner: Uuid,
    op: Operation,
    event: &mut Event,
) -> Result<Value, Failure> {
    match op {
        Operation::Session => Ok(
            json!({"owner_account_id":owner,"csrf_token":URL_SAFE_NO_PAD.encode(auth.csrf(owner).finalize().into_bytes())}),
        ),
        Operation::Audit(filter) => {
            let (ids, next) = filter.snapshot(conn, event.request_id).await?;
            read_events(conn, &ids, next, false).await
        }
        Operation::Read(read) => Ok(read.domain.read(conn, read.query).await?),
        Operation::Download(id) => download(conn, auth, owner, id).await,
        Operation::Preview(command) => preview(conn, state, auth, owner, &command, event).await,
        Operation::Execute(proof) => execute(conn, state, auth, owner, &proof, event).await,
    }
}

async fn read_events(
    conn: &mut PgConnection,
    ids: &[i64],
    next: Option<i64>,
    export: bool,
) -> Result<Value, Failure> {
    // Use an allowlist: adding an internal column later must not export it.
    let events: Vec<Value> = sqlx::query_scalar(
        r#"SELECT jsonb_build_object(
        'event_id',event_id,'request_id',request_id,'occurred_at',occurred_at,
        'phase',phase,'operation',operation,'action',action,'command_id',command_id,
        'scope',scope,'reason',reason,'outcome',outcome,'replay_of',replay_of)
        || CASE WHEN $2 AND action IN ('directory','membership','policy','services','capacity','supply','allocations','team_limits','admins') THEN '{}'::jsonb
           ELSE jsonb_build_object('before',before_value,'after',after_value) END
        || CASE WHEN $2 THEN '{}'::jsonb ELSE jsonb_build_object(
            'actor_account_id',actor_account_id,'target_id',target_id) END AS event
        FROM owner_audit_events WHERE event_id=ANY($1) ORDER BY event_id DESC"#,
    )
    .bind(ids)
    .bind(export)
    .fetch_all(conn)
    .await?;
    Ok(json!({"events":events,"next_before":next}))
}

async fn download(
    conn: &mut PgConnection,
    auth: &DirectSession,
    owner: Uuid,
    id: Uuid,
) -> Result<Value, Failure> {
    let export = sqlx::query!(
        "UPDATE owner_command_outbox o SET delivered_at=COALESCE(delivered_at,clock_timestamp())
         FROM owner_commands c WHERE o.command_id=c.command_id AND c.command_id=$1
           AND c.actor_account_id=$2 AND c.session_fingerprint=$3 AND c.action='issue_audit_export'
           AND o.cancelled_at IS NULL AND o.expires_at>clock_timestamp()
         RETURNING o.event_ids,o.next_before",
        id,
        owner,
        auth.fingerprint.as_slice(),
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(Failure::Forbidden)?;
    read_events(conn, &export.event_ids, export.next_before, true).await
}

// The configured owner is the only platform authority. A grant can be withdrawn
// from an export, never from that account. Both preview and execution check this
// under the same parent lock; a missing grant relies on unique creation below.
async fn target_version(
    conn: &mut PgConnection,
    owner: Uuid,
    command: &Command,
    event: &mut Event,
) -> Result<(i64, Option<[u8; 32]>, Option<Prepared>), Failure> {
    let version = match command.action {
        Action::Change { domain, ref input } => {
            let (change, action) = domain.prepare(conn, input).await?;
            if change.target.is_nil() {
                return Err(Failure::Invalid);
            }
            let version = sqlx::query_scalar!(
                r#"SELECT COALESCE(MAX(generation),0) AS "version!"
                   FROM owner_commands WHERE target_id=$1"#,
                change.target,
            )
            .fetch_one(conn)
            .await?;
            let digest = fingerprint(&change)?;
            event.target_id = Some(change.target);
            // Store the service's reviewed, non-secret projection, never its input.
            event.before = Some(change.before);
            event.after = Some(change.after);
            return Ok((version, Some(digest), Some(action)));
        }
        Action::RevokeOwner { account_id } if account_id == owner => Err(Failure::LastOwner),
        Action::RevokeOwner { .. } => Err(Failure::Forbidden),
        Action::IssueAuditExport { .. } => Ok(0),
        Action::RevokeExport { export_id } => sqlx::query_scalar!(
            "SELECT c.generation FROM owner_commands c
                JOIN owner_command_outbox o ON o.command_id=c.command_id
                WHERE c.command_id=$1 AND c.actor_account_id=$2 AND c.action='issue_audit_export'
                  AND o.cancelled_at IS NULL AND o.expires_at>clock_timestamp()
                FOR UPDATE OF o",
            export_id,
            owner,
        )
        .fetch_optional(conn)
        .await?
        .ok_or(Failure::Conflict),
    }?;
    Ok((version, None, None))
}

fn effects(event: &mut Event, version: i64, count: usize) {
    event.before = Some(json!({"generation":version,"available":version>0}));
    event.after = Some(json!({"generation":version+1,"available":version==0,"events":count}));
}

async fn preview(
    conn: &mut PgConnection,
    state: &OwnerState,
    auth: &DirectSession,
    owner: Uuid,
    command: &Command,
    event: &mut Event,
) -> Result<Value, Failure> {
    let (version, impact, _) = target_version(conn, owner, command, event).await?;
    if sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM owner_commands WHERE command_id=$1) AS "present!""#,
        command.command_id,
    )
    .fetch_one(&mut *conn)
    .await?
    {
        return Err(Failure::Conflict);
    }
    let credentials: Vec<Vec<u8>> = if Some(owner) == state.owner && state.passkey_sha256.is_some()
    {
        sqlx::query_scalar(
            "SELECT credential_id FROM webauthn_credentials
             WHERE account_id=$1 AND revoked_at IS NULL AND sha256(public_key_cose)=$2
             FOR SHARE",
        )
        .bind(owner)
        .bind(state.command_key()?.as_slice())
        .fetch_all(&mut *conn)
        .await?
    } else if state.check_db_admins {
        sqlx::query_scalar(
            "SELECT credential_id FROM webauthn_credentials
             WHERE account_id=$1 AND revoked_at IS NULL
             FOR SHARE",
        )
        .bind(owner)
        .fetch_all(&mut *conn)
        .await?
    } else {
        return Err(Failure::Forbidden);
    };
    if credentials.is_empty() {
        return Err(Failure::Forbidden);
    }
    let allowed: Vec<_> = credentials
        .iter()
        .map(|id| URL_SAFE_NO_PAD.encode(id))
        .collect();
    // Freeze the exact records being authorized; later audit writes cannot
    // silently enlarge the preview or change its pagination boundary.
    let (ids, next) = match &command.action {
        Action::IssueAuditExport { filter } => filter.snapshot(conn, event.request_id).await?,
        _ => (Vec::new(), None),
    };
    let preview_id = Uuid::now_v7();
    let challenge = webauthn::generate_challenge_b64();
    sqlx::query!("DELETE FROM owner_command_previews WHERE expires_at<=clock_timestamp()")
        .execute(&mut *conn)
        .await?;
    let digest = command.fingerprint()?;
    let expires_at = sqlx::query_scalar!(
        "INSERT INTO owner_command_previews
         (preview_id,actor_account_id,command_id,session_fingerprint,command_fingerprint,
          target_version,challenge,event_ids,next_before,expires_at,impact_sha256)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,
                 LEAST(to_timestamp($10::bigint),clock_timestamp()+$11::bigint*interval '1 second'),$12)
         RETURNING expires_at",
        preview_id,
        owner,
        command.command_id,
        auth.fingerprint.as_slice(),
        digest.as_slice(),
        version,
        challenge,
        ids.as_slice(),
        next,
        auth.expires_at,
        webauthn::CHALLENGE_TTL_SECONDS,
        impact.as_ref().map(|bytes| bytes.as_slice()),
    )
    .fetch_one(conn)
    .await?;
    if impact.is_none() {
        effects(event, version, ids.len());
    }
    Ok(
        json!({"preview_id":preview_id,"command":command,"version":version,"challenge":challenge,
        "rp_id":state.webauthn.rp_id,"user_verification":"required","allow_credentials":allowed,
        "expires_at":expires_at,"before":event.before,"after":event.after,"next_before":next}),
    )
}

async fn execute(
    conn: &mut PgConnection,
    state: &OwnerState,
    auth: &DirectSession,
    owner: Uuid,
    proof: &Confirmation,
    event: &mut Event,
) -> Result<Value, Failure> {
    let assertion = &proof.assertion;
    let expected_key: [u8; 32] = if Some(owner) == state.owner && state.passkey_sha256.is_some() {
        *state.command_key()?
    } else if state.check_db_admins {
        let cred_bytes = URL_SAFE_NO_PAD
            .decode(assertion.credential_id.as_bytes())
            .map_err(|_| Failure::Forbidden)?;
        let digest: Vec<u8> = sqlx::query_scalar(
            "SELECT sha256(public_key_cose) FROM webauthn_credentials
             WHERE account_id=$1 AND credential_id=$2 AND revoked_at IS NULL",
        )
        .bind(owner)
        .bind(cred_bytes.as_slice())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(Failure::Forbidden)?;
        digest.try_into().map_err(|_| Failure::Forbidden)?
    } else {
        return Err(Failure::Forbidden);
    };
    let credential = webauthn::lock_owner_credential_in_tx(
        conn,
        owner,
        &assertion.credential_id,
        &expected_key,
    )
    .await?;
    let command = &proof.command;
    let digest = command.fingerprint()?;
    let previous = sqlx::query!(
        "SELECT request_id,actor_account_id,session_fingerprint,command_fingerprint,preview_id,generation,
                target_id, r.result AS \"result?\"
         FROM owner_commands c LEFT JOIN owner_change_receipts r USING(command_id) WHERE c.command_id=$1",
        command.command_id,
    )
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(row) = previous {
        if row.actor_account_id != owner || row.session_fingerprint != auth.fingerprint {
            return Err(Failure::Forbidden);
        }
        if row.command_fingerprint != digest
            || row.generation - 1 != proof.version
            || row.preview_id != proof.preview_id
        {
            return Err(Failure::Conflict);
        }
        event.replay_of = Some(row.request_id);
        event.target_id = Some(row.target_id);
        return Ok(receipt(
            command.command_id,
            row.target_id,
            row.generation,
            row.result,
        ));
    }
    let row = sqlx::query!(
        "SELECT command_id,command_fingerprint,target_version,challenge,event_ids,next_before,impact_sha256
         FROM owner_command_previews WHERE preview_id=$1 AND actor_account_id=$2
         AND session_fingerprint=$3 AND expires_at>clock_timestamp() FOR UPDATE",
        proof.preview_id,
        owner,
        auth.fingerprint.as_slice(),
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(Failure::Forbidden)?;
    if row.target_version != proof.version
        || row.command_id != command.command_id
        || row.command_fingerprint != digest
    {
        return Err(Failure::Conflict);
    }
    let (version, impact, prepared) = target_version(conn, owner, command, event).await?;
    if proof.version != version
        || row.impact_sha256.as_deref() != impact.as_ref().map(|bytes| bytes.as_slice())
    {
        return Err(Failure::Conflict);
    }
    let target = event.target_id.ok_or(Failure::Invalid)?;
    webauthn::verify_owner_assertion_in_tx(
        conn,
        &state.webauthn,
        &credential,
        &row.challenge,
        &AssertionInput {
            credential_id: &assertion.credential_id,
            client_data_json: &assertion.client_data_json,
            authenticator_data: &assertion.authenticator_data,
            signature: &assertion.signature,
        },
    )
    .await?;
    let consumed = sqlx::query!(
        "DELETE FROM owner_command_previews WHERE preview_id=$1 AND expires_at>clock_timestamp()",
        proof.preview_id,
    )
    .execute(&mut *conn)
    .await?;
    if consumed.rows_affected() != 1 {
        return Err(Failure::Forbidden);
    }
    let generation = version + 1;
    let inserted = sqlx::query!(
        "INSERT INTO owner_commands
         (command_id,request_id,preview_id,actor_account_id,action,target_id,generation,
          session_fingerprint,command_fingerprint)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING",
        command.command_id,
        event.request_id,
        proof.preview_id,
        owner,
        event.action,
        target,
        generation,
        auth.fingerprint.as_slice(),
        digest.as_slice(),
    )
    .execute(&mut *conn)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(Failure::Conflict);
    }
    if let Some(action) = prepared {
        let result = action.apply(conn, owner, command.command_id).await?;
        sqlx::query!(
            "INSERT INTO owner_change_receipts (command_id,result) VALUES ($1,$2)",
            command.command_id,
            &result,
        )
        .execute(conn)
        .await?;
        return Ok(receipt(
            command.command_id,
            target,
            generation,
            Some(result),
        ));
    }
    let revoke = matches!(command.action, Action::RevokeExport { .. });
    if revoke {
        let cancelled = sqlx::query!(
            "UPDATE owner_command_outbox SET cancelled_at=clock_timestamp()
             WHERE command_id=$1 AND cancelled_at IS NULL AND expires_at>clock_timestamp()",
            target,
        )
        .execute(&mut *conn)
        .await?;
        if cancelled.rows_affected() != 1 {
            return Err(Failure::Conflict);
        }
    }
    // Withdrawal is local and synchronous. An issue is delivered only when
    // pulled by the still-authorized owner from the same session.
    sqlx::query!(
        "INSERT INTO owner_command_outbox (command_id,event_ids,next_before,expires_at,delivered_at)
         VALUES ($1,$2,$3,
                 CASE WHEN NOT $4 THEN LEAST(to_timestamp($5::bigint),clock_timestamp()+interval '5 minutes') END,
                 CASE WHEN $4 THEN clock_timestamp() END)",
        command.command_id,
        row.event_ids.as_slice(),
        row.next_before,
        revoke,
        auth.expires_at,
    )
    .execute(conn)
    .await?;
    effects(event, version, row.event_ids.len());
    Ok(receipt(command.command_id, target, generation, None))
}

// A replay reports the immutable command receipt, never a cached access decision.
fn receipt(command_id: Uuid, target_id: Uuid, generation: i64, result: Option<Value>) -> Value {
    let mut receipt =
        json!({"command_id":command_id,"target_id":target_id,"generation":generation});
    if let Some(result) = result {
        receipt["result"] = result;
    }
    receipt
}
