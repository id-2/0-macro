//! The HTTP boundary for a user's own-agent onboarding run.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use agent_attribution::{context::current_scope, scope::SessionScope};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use onboarding_core::agent::{AdvanceStep, Capability, Client, RunError, RunState, Step};
use onboarding_outbound::pg_agent_run::{self, RepoError, Snapshot};
use rate_limit_core::{RateLimitConfig, RateLimitKey, RateLimitService};
use rox_authorization_core::models::{CredentialOrigin, RoxUserAuthentication};
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOnly};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use super::context::{ApiContext, DcsAuthorizationService};

#[cfg(test)]
mod test;

pub(super) type AgentUser = RoxAuthorizationExtractor<DcsAuthorizationService, UserOnly>;
const STATUS_LIMIT_PER_HOUR: u64 = 2400;
const WRITE_LIMIT_PER_HOUR: u64 = 120;
const MAX_BODY_BYTES: usize = 1024;

/// Domain-specific removal is injected by cognition composition; there is no
/// path that claims rollback succeeded without executing it.
#[async_trait::async_trait]
pub(in crate::cognition) trait RollbackItems: Send + Sync {
    /// After intake is frozen, prepare any changes that must use their own
    /// domain operation, with durable per-item progress so retries are safe.
    async fn prepare(&self, _owner: &str, _run_id: Uuid) -> anyhow::Result<()> {
        Ok(())
    }

    /// Atomically remove or preserve items. Publish notifications only once
    /// the outer transaction has committed.
    async fn rollback(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        owner: &str,
        run_id: Uuid,
    ) -> anyhow::Result<super::workspace::WorkspaceRollback>;

    fn notify_committed(
        &self,
        owner: &RoxUserAuthentication,
        rollback: super::workspace::WorkspaceRollback,
    );
}

#[derive(Clone)]
pub(super) struct OnboardingRoutes {
    mcp_url: Option<String>,
    rollback_items: Arc<dyn RollbackItems>,
}

pub(super) fn router(rollback_items: Arc<dyn RollbackItems>) -> Router<ApiContext> {
    let mcp_url = service_urls::McpPublicUrl::new()
        .ok()
        .map(|url| format!("{url}/mcp"));
    Router::new()
        .route("/onboarding/agent", get(get_agent_onboarding))
        .route("/onboarding/agent/start", post(start_agent_onboarding))
        .route("/onboarding/agent/advance", post(advance_agent_onboarding))
        .route(
            "/onboarding/agent/rollback",
            post(rollback_agent_onboarding),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(Extension(OnboardingRoutes {
            mcp_url,
            rollback_items,
        }))
}

/// JSON shape polled by the Rox window and read by the external agent.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentOnboardingStatus {
    mcp_url: Option<String>,
    connection: Option<AgentOnboardingConnection>,
    run: Option<AgentOnboardingRun>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentOnboardingConnection {
    client_name: String,
    connected_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentOnboardingRun {
    id: Uuid,
    client: Client,
    capability: Capability,
    state: RunState,
    next_step: Option<Step>,
    completed_steps: Vec<Step>,
    item_counts: BTreeMap<String, i64>,
    preserved_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct StartAgentOnboarding {
    client: Option<Client>,
    capability: Option<Capability>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AdvanceAgentOnboarding {
    run_id: Uuid,
    step: AdvanceStep,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RollbackAgentOnboarding {
    run_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub(super) struct AgentOnboardingError {
    code: &'static str,
    message: String,
}

#[derive(Debug)]
pub(super) struct AgentOnboardingFailure(StatusCode, AgentOnboardingError);

impl AgentOnboardingFailure {
    pub(super) fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self(
            status,
            AgentOnboardingError {
                code,
                message: message.into(),
            },
        )
    }
}

impl IntoResponse for AgentOnboardingFailure {
    fn into_response(self) -> Response {
        (self.0, Json(self.1)).into_response()
    }
}

impl From<RepoError> for AgentOnboardingFailure {
    fn from(error: RepoError) -> Self {
        if let RepoError::Run(error) = error {
            let (status, code) = match error {
                RunError::NotFound => (StatusCode::NOT_FOUND, "run_not_found"),
                RunError::Expired => (StatusCode::CONFLICT, "run_expired"),
                RunError::RollbackInProgress => (StatusCode::CONFLICT, "rollback_in_progress"),
                RunError::NotActive => (StatusCode::CONFLICT, "run_not_active"),
                RunError::OutOfOrder => (StatusCode::CONFLICT, "step_out_of_order"),
                RunError::UploadInProgress => (StatusCode::CONFLICT, "chat_export_in_progress"),
                RunError::WorkspaceInProgress => (StatusCode::CONFLICT, "workspace_in_progress"),
            };
            return Self::new(status, code, error.to_string());
        }
        tracing::error!(error = %error, "onboarding database operation failed");
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "onboarding_unavailable",
            "Onboarding is temporarily unavailable",
        )
    }
}

fn decode<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, AgentOnboardingFailure> {
    body.map(|Json(body)| body).map_err(|rejection| {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            AgentOnboardingFailure::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "request_too_large",
                "Onboarding request is too large",
            )
        } else {
            AgentOnboardingFailure::new(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Invalid onboarding JSON request",
            )
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OnboardingCaller {
    Window,
    Mcp,
    ExistingRunOnly,
}

fn caller(user: &RoxUserAuthentication) -> Result<OnboardingCaller, AgentOnboardingFailure> {
    if user.routine_id.is_none() && user.artifact_id.is_none() {
        if user.is_human_session() {
            return Ok(OnboardingCaller::Window);
        }
        if user.agent_id.is_some()
            && matches!(
                user.origin,
                CredentialOrigin::RoxApiJwt | CredentialOrigin::ScopedMacroApiJwt
            )
            && current_scope() == Some(SessionScope::Mcp)
        {
            return Ok(OnboardingCaller::Mcp);
        }
        if user.agent_id.is_none()
            && matches!(
                user.origin,
                CredentialOrigin::RoxApiJwt | CredentialOrigin::UserApiKey
            )
        {
            return Ok(OnboardingCaller::ExistingRunOnly);
        }
    }
    Err(AgentOnboardingFailure::new(
        StatusCode::FORBIDDEN,
        "onboarding_credential_forbidden",
        "Sign in with Rox or connect an approved MCP client",
    ))
}

/// Admit the owner or their authenticated MCP client. Ordinary owner SDK
/// credentials may work with an existing run, never open or undo one.
pub(super) fn agent_owner(user: &RoxUserAuthentication) -> Result<&str, AgentOnboardingFailure> {
    caller(user)?;
    Ok(user.rox_user_id.as_ref())
}

pub(super) async fn enforce_rate_limit(
    state: &ApiContext,
    owner: &str,
    bucket: &'static str,
    requests_per_hour: u64,
) -> Result<(), AgentOnboardingFailure> {
    let key = RateLimitKey::builder(&bucket).append(&owner).finish();
    match state
        .web_rate_limiter
        .check_rate_limit(
            key,
            RateLimitConfig::new(requests_per_hour, Duration::from_secs(3600)),
        )
        .await
    {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AgentOnboardingFailure::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Too many onboarding requests",
        )),
        Err(error) => {
            tracing::error!(error = %error, "onboarding admission unavailable");
            Err(AgentOnboardingFailure::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "admission_unavailable",
                "Onboarding admission is temporarily unavailable",
            ))
        }
    }
}

fn response(snapshot: Snapshot, mcp_url: Option<String>) -> Json<AgentOnboardingStatus> {
    let connected = snapshot.connection.is_some();
    Json(AgentOnboardingStatus {
        mcp_url,
        connection: snapshot
            .connection
            .map(|connection| AgentOnboardingConnection {
                client_name: connection.client_name,
                connected_at: connection.connected_at,
            }),
        run: snapshot.run.map(|record| {
            let next_step = if record.expired || record.run.rollback_started_at.is_some() {
                None
            } else {
                record.run.next_step(connected)
            };
            let completed_steps = if record.run.state == RunState::Waiting {
                record.run.completed_steps(connected).to_vec()
            } else {
                record.run.steps
            };
            AgentOnboardingRun {
                id: record.id,
                client: record.run.client,
                capability: record.run.capability,
                state: record.run.state,
                next_step,
                completed_steps,
                item_counts: record.item_counts,
                preserved_count: record.preserved_count,
            }
        }),
    })
}

#[utoipa::path(get, path = "/onboarding/agent", tag = "agent-onboarding", operation_id = "get_agent_onboarding", responses(
    (status = 200, body = AgentOnboardingStatus), (status = 401), (status = 403, body = AgentOnboardingError),
    (status = 429, body = AgentOnboardingError), (status = 503, body = AgentOnboardingError)
))]
pub(super) async fn get_agent_onboarding(
    State(state): State<ApiContext>,
    Extension(routes): Extension<OnboardingRoutes>,
    user: AgentUser,
) -> Result<Json<AgentOnboardingStatus>, AgentOnboardingFailure> {
    let owner = agent_owner(&user.authorization)?;
    enforce_rate_limit(
        &state,
        owner,
        "agent-onboarding-status",
        STATUS_LIMIT_PER_HOUR,
    )
    .await?;
    Ok(response(
        pg_agent_run::status(&state.db, owner).await?,
        routes.mcp_url,
    ))
}

#[utoipa::path(post, path = "/onboarding/agent/start", tag = "agent-onboarding", operation_id = "start_agent_onboarding", request_body = StartAgentOnboarding, responses(
    (status = 200, body = AgentOnboardingStatus), (status = 400, body = AgentOnboardingError), (status = 401),
    (status = 403, body = AgentOnboardingError), (status = 409, body = AgentOnboardingError),
    (status = 413, body = AgentOnboardingError), (status = 429, body = AgentOnboardingError), (status = 503, body = AgentOnboardingError)
))]
pub(super) async fn start_agent_onboarding(
    State(state): State<ApiContext>,
    Extension(routes): Extension<OnboardingRoutes>,
    user: AgentUser,
    body: Result<Json<StartAgentOnboarding>, JsonRejection>,
) -> Result<Json<AgentOnboardingStatus>, AgentOnboardingFailure> {
    let authorization = &user.authorization;
    let agent = match caller(authorization)? {
        OnboardingCaller::Window => false,
        OnboardingCaller::Mcp => true,
        OnboardingCaller::ExistingRunOnly => {
            return Err(AgentOnboardingFailure::new(
                StatusCode::FORBIDDEN,
                "onboarding_start_credential_required",
                "Open the Rox onboarding window or start from a connected MCP client",
            ));
        }
    };
    let owner = authorization.rox_user_id.as_ref();
    enforce_rate_limit(
        &state,
        owner,
        "agent-onboarding-write",
        WRITE_LIMIT_PER_HOUR,
    )
    .await?;
    let body = decode(body)?;
    pg_agent_run::start(&state.db, owner, agent, body.client, body.capability).await?;
    Ok(response(
        pg_agent_run::status(&state.db, owner).await?,
        routes.mcp_url,
    ))
}

#[utoipa::path(post, path = "/onboarding/agent/advance", tag = "agent-onboarding", operation_id = "advance_agent_onboarding", request_body = AdvanceAgentOnboarding, responses(
    (status = 200, body = AgentOnboardingStatus), (status = 400, body = AgentOnboardingError), (status = 401),
    (status = 403, body = AgentOnboardingError), (status = 404, body = AgentOnboardingError), (status = 409, body = AgentOnboardingError),
    (status = 413, body = AgentOnboardingError), (status = 429, body = AgentOnboardingError), (status = 503, body = AgentOnboardingError)
))]
pub(super) async fn advance_agent_onboarding(
    State(state): State<ApiContext>,
    Extension(routes): Extension<OnboardingRoutes>,
    user: AgentUser,
    body: Result<Json<AdvanceAgentOnboarding>, JsonRejection>,
) -> Result<Json<AgentOnboardingStatus>, AgentOnboardingFailure> {
    let owner = agent_owner(&user.authorization)?;
    enforce_rate_limit(
        &state,
        owner,
        "agent-onboarding-write",
        WRITE_LIMIT_PER_HOUR,
    )
    .await?;
    let body = decode(body)?;
    pg_agent_run::advance(&state.db, owner, body.run_id, body.step).await?;
    Ok(response(
        pg_agent_run::status(&state.db, owner).await?,
        routes.mcp_url,
    ))
}

#[utoipa::path(post, path = "/onboarding/agent/rollback", tag = "agent-onboarding", operation_id = "rollback_agent_onboarding", request_body = RollbackAgentOnboarding, responses(
    (status = 200, body = AgentOnboardingStatus), (status = 400, body = AgentOnboardingError), (status = 401),
    (status = 403, body = AgentOnboardingError), (status = 404, body = AgentOnboardingError), (status = 409, body = AgentOnboardingError),
    (status = 413, body = AgentOnboardingError), (status = 429, body = AgentOnboardingError), (status = 503, body = AgentOnboardingError)
))]
pub(super) async fn rollback_agent_onboarding(
    State(state): State<ApiContext>,
    Extension(routes): Extension<OnboardingRoutes>,
    user: AgentUser,
    body: Result<Json<RollbackAgentOnboarding>, JsonRejection>,
) -> Result<Json<AgentOnboardingStatus>, AgentOnboardingFailure> {
    let authorization = &user.authorization;
    if !authorization.is_human_session() {
        return Err(AgentOnboardingFailure::new(
            StatusCode::FORBIDDEN,
            "human_session_required",
            "Only the account holder can undo an import in Rox",
        ));
    }
    let owner = agent_owner(authorization)?;
    enforce_rate_limit(
        &state,
        owner,
        "agent-onboarding-write",
        WRITE_LIMIT_PER_HOUR,
    )
    .await?;
    let body = decode(body)?;
    if pg_agent_run::freeze_rollback(&state.db, owner, body.run_id).await? {
        let mut tx = state.db.begin().await.map_err(RepoError::from)?;
        let result = if pg_agent_run::serialize_rollback(&mut tx, owner, body.run_id).await? {
            routes
                .rollback_items
                .prepare(owner, body.run_id)
                .await
                .map_err(rollback_failure)?;
            pg_agent_run::lock_frozen(&mut tx, owner, body.run_id).await?;
            let result = routes
                .rollback_items
                .rollback(&mut tx, owner, body.run_id)
                .await
                .map_err(rollback_failure)?;
            pg_agent_run::finish_rollback(&mut tx, body.run_id, result.preserved).await?;
            result
                .verify_commit_deadline(&mut tx)
                .await
                .map_err(rollback_failure)?;
            Some(result)
        } else {
            None
        };
        tx.commit().await.map_err(RepoError::from)?;
        if let Some(result) = result {
            routes
                .rollback_items
                .notify_committed(authorization, result);
        }
    }
    Ok(response(
        pg_agent_run::status(&state.db, owner).await?,
        routes.mcp_url,
    ))
}

fn rollback_failure(error: anyhow::Error) -> AgentOnboardingFailure {
    tracing::error!(error = %error, "onboarding rollback failed; intake remains frozen");
    AgentOnboardingFailure::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "rollback_unavailable",
        "Unable to finish undoing this import. Retry in Rox.",
    )
}
