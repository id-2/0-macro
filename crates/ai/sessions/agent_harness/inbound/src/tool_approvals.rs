//! Answering a tool call the egress proxy holds for the session's owner,
//! mounted under `/agent-sessions`.
//!
//! The caller needs edit access to the session, checked by the extractor
//! before the handler runs; beyond that, only the owner the approval names
//! may approve or decline, which the domain decides. Anyone with edit access
//! may cancel, so a turn is never stuck on an owner who is away. A personal
//! bot's owner approves and declines only in their own signed-in session.

use std::sync::Arc;

use agent_egress_core::model::AgentSessionId;
use agent_runtime_protocol_core::tool_approval::ToolApprovalStatus;
use agent_session_core::error::AgentSessionError;
use agent_session_core::ports::PersonalBotSessions;
use axum::Router;
use axum::extract::{FromRef, Json, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use entity_access_core::models::EditAccessLevel;
use entity_access_core::ports::EntityAccessService;
use entity_access_inbound::axum_extractors::AgentSessionAccessLevelExtractor;
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use {
    agent_egress_core::approval::ApprovalAnswer, agent_egress_core::approval::ToolApprovalAnswers,
    agent_egress_core::approval::ToolApprovalError, agent_egress_core::approval::ToolApprovalId,
};
use {
    rox_authorization_core::models::CredentialAttribution,
    rox_authorization_core::models::RoxUserAuthentication,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState, rox_authorization_inbound::UserOnly,
    rox_authorization_inbound::is_in_person, rox_authorization_inbound::is_program_run,
};

#[cfg(test)]
mod test;

/// How a person answers a held tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolApprovalAnswerDto {
    /// Let it run. Owner only.
    Approve,
    /// Let it run, and let the same person make the calls it covers in this
    /// session without asking again: the same tool on Macro, every tool of a
    /// connected app. Owner only.
    ApproveAndRemember,
    /// Refuse it. Owner only.
    Deny,
    /// Stop waiting on the owner. Anyone with edit access.
    Cancel,
}

impl From<ToolApprovalAnswerDto> for ApprovalAnswer {
    fn from(answer: ToolApprovalAnswerDto) -> Self {
        match answer {
            ToolApprovalAnswerDto::Approve => Self::Approve,
            ToolApprovalAnswerDto::ApproveAndRemember => Self::ApproveAndRemember,
            ToolApprovalAnswerDto::Deny => Self::Deny,
            ToolApprovalAnswerDto::Cancel => Self::Cancel,
        }
    }
}

/// Request body for answering a held tool call.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnswerToolApprovalRequest {
    /// The answer.
    pub answer: ToolApprovalAnswerDto,
}

/// Where a held tool call stands once answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolApprovalStatusDto {
    /// Still waiting. Never the answer to an answer; listed for completeness.
    Pending,
    /// Approved; the call went through.
    Approved,
    /// Declined; the call did not run.
    Denied,
    /// Cancelled; the call did not run.
    Cancelled,
    /// Nobody answered in time.
    Expired,
}

impl From<ToolApprovalStatus> for ToolApprovalStatusDto {
    fn from(status: ToolApprovalStatus) -> Self {
        match status {
            ToolApprovalStatus::Pending => Self::Pending,
            ToolApprovalStatus::Approved => Self::Approved,
            ToolApprovalStatus::Denied => Self::Denied,
            ToolApprovalStatus::Cancelled => Self::Cancelled,
            ToolApprovalStatus::Expired => Self::Expired,
        }
    }
}

/// Response body for answering a held tool call.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnswerToolApprovalResponse {
    /// Where the call stands now.
    pub status: ToolApprovalStatusDto,
}

/// Router state: the answers, plus what the access extractor resolves grants
/// and identity through.
pub struct ToolApprovalsRouterState<Approvals, Access, Auth> {
    approvals: Arc<Approvals>,
    sessions: Arc<dyn PersonalBotSessions>,
    entity_access: Arc<Access>,
    authorization: RoxAuthorizationState<Auth>,
}

impl<Approvals, Access, Auth> ToolApprovalsRouterState<Approvals, Access, Auth> {
    /// Build the state.
    pub fn new(
        approvals: Arc<Approvals>,
        sessions: Arc<dyn PersonalBotSessions>,
        entity_access: Arc<Access>,
        authorization: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            approvals,
            sessions,
            entity_access,
            authorization,
        }
    }
}

impl<Approvals, Access, Auth> Clone for ToolApprovalsRouterState<Approvals, Access, Auth> {
    fn clone(&self) -> Self {
        Self {
            approvals: Arc::clone(&self.approvals),
            sessions: Arc::clone(&self.sessions),
            entity_access: Arc::clone(&self.entity_access),
            authorization: self.authorization.clone(),
        }
    }
}

impl<Approvals, Access, Auth> FromRef<ToolApprovalsRouterState<Approvals, Access, Auth>>
    for RoxAuthorizationState<Auth>
{
    fn from_ref(state: &ToolApprovalsRouterState<Approvals, Access, Auth>) -> Self {
        state.authorization.clone()
    }
}

impl<Approvals, Access, Auth> FromRef<ToolApprovalsRouterState<Approvals, Access, Auth>>
    for Arc<Access>
{
    fn from_ref(state: &ToolApprovalsRouterState<Approvals, Access, Auth>) -> Self {
        Arc::clone(&state.entity_access)
    }
}

/// Build the router. Mount it under `/agent-sessions`.
pub fn tool_approvals_router<Approvals, Access, Auth, S>(
    state: ToolApprovalsRouterState<Approvals, Access, Auth>,
) -> Router<S>
where
    Approvals: ToolApprovalAnswers,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/{session_id}/tool-approvals/{approval_id}",
            post(answer_tool_approval_handler::<Approvals, Access, Auth>),
        )
        .with_state(state)
}

/// Why an answer was refused, on the wire.
#[derive(Debug)]
pub struct ToolApprovalApiError(ToolApprovalError);

impl IntoResponse for ToolApprovalApiError {
    fn into_response(self) -> Response {
        match self.0 {
            ToolApprovalError::NotFound => {
                (StatusCode::NOT_FOUND, "no such tool approval").into_response()
            }
            ToolApprovalError::NotPending => (
                StatusCode::CONFLICT,
                "the tool approval was already resolved",
            )
                .into_response(),
            ToolApprovalError::NotOwner => (
                StatusCode::FORBIDDEN,
                "only the session owner may approve or decline",
            )
                .into_response(),
            ToolApprovalError::NobodyToRemember => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "a call a bot made on nobody's behalf cannot be approved for good",
            )
                .into_response(),
            ToolApprovalError::NeedsPerson => {
                (StatusCode::FORBIDDEN, "a person must answer this in Macro").into_response()
            }
            ToolApprovalError::Egress(error) => {
                tracing::error!(error = ?error, "answering a tool approval failed");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
            }
        }
    }
}

/// Only a person lets a held call run: an agent's program (see
/// [`is_program_run`]) may deny or cancel one, but approving would let it
/// approve its own call.
fn refuse_program_approval(
    answer: ToolApprovalAnswerDto,
    attribution: CredentialAttribution,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, &'static str)> {
    let approves = matches!(
        answer,
        ToolApprovalAnswerDto::Approve | ToolApprovalAnswerDto::ApproveAndRemember
    );
    if approves && is_program_run(attribution, headers) {
        return Err((
            StatusCode::FORBIDDEN,
            "An agent can't approve this for you.",
        ));
    }
    Ok(())
}

/// Whether `caller` may give this answer: no program approves, and a personal
/// bot hears its owner's own session alone. Anyone may stop the wait.
async fn ensure_may_answer(
    sessions: &dyn PersonalBotSessions,
    session: AgentSessionId,
    answer: ToolApprovalAnswerDto,
    caller: &RoxUserAuthentication,
    headers: &HeaderMap,
) -> Result<(), Response> {
    refuse_program_approval(answer, caller.attribution(), headers)
        .map_err(IntoResponse::into_response)?;
    if matches!(answer, ToolApprovalAnswerDto::Cancel) {
        return Ok(());
    }
    sessions
        .ensure_may_answer(session, is_in_person(caller, headers))
        .await
        .map_err(refused_answer)
}

/// Why an answer never reached the approval.
fn refused_answer(error: AgentSessionError) -> Response {
    match error {
        AgentSessionError::Forbidden => (
            StatusCode::FORBIDDEN,
            "Only the owner can answer their personal bot, signed in to the app.",
        )
            .into_response(),
        AgentSessionError::NotFound(_) => {
            (StatusCode::NOT_FOUND, "no such tool approval").into_response()
        }
        error => {
            tracing::error!(error = ?error, "could not tell whose agent asked");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
    }
}

#[utoipa::path(
    post,
    path = "/agent-sessions/{session_id}/tool-approvals/{approval_id}",
    tag = "agent-sessions",
    operation_id = "answer_agent_session_tool_approval",
    params(
        ("session_id" = Uuid, Path, description = "ID of the agent session"),
        ("approval_id" = Uuid, Path, description = "ID of the held tool call"),
    ),
    request_body = AnswerToolApprovalRequest,
    responses(
        (status = 200, body = AnswerToolApprovalResponse),
        (status = 401, body = String),
        (status = 403, body = String, description = "Agent run approving, not the owner for approve or deny, or no edit access; or, for a hold on the agent's permissions, not a person's own session"),
        (status = 404, body = String),
        (status = 409, body = String, description = "Already resolved"),
        (status = 422, body = String, description = "Approve for good, for a call no person asked for"),
        (status = 500, body = String),
    )
)]
/// Answer a tool call the agent made in a turn somebody other than the
/// session's owner prompted. Approve and deny are the owner's; cancel is
/// anyone's with edit access. Agent runs may deny or cancel, but never approve.
/// A personal bot's owner approves and denies only in their own signed-in
/// session: an API key may cancel.
#[tracing::instrument(skip_all, fields(%session_id, %approval_id), err(Debug))]
pub async fn answer_tool_approval_handler<Approvals, Access, Auth>(
    access: AgentSessionAccessLevelExtractor<EditAccessLevel, Access, Auth>,
    caller: RoxAuthorizationExtractor<Auth, UserOnly>,
    headers: HeaderMap,
    State(state): State<ToolApprovalsRouterState<Approvals, Access, Auth>>,
    Path((session_id, approval_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<AnswerToolApprovalRequest>,
) -> Result<Json<AnswerToolApprovalResponse>, Response>
where
    Approvals: ToolApprovalAnswers,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
{
    ensure_may_answer(
        state.sessions.as_ref(),
        AgentSessionId::new_from_uuid(session_id),
        request.answer,
        &caller.authorization,
        &headers,
    )
    .await?;
    // A person answers: a bot has no say over whose access is spent.
    let by = access
        .entity_access_receipt
        .get_authenticated_user()
        .map_err(|_| (StatusCode::FORBIDDEN, "a person must answer").into_response())?
        .clone();
    // A person in their own session, not an agent's or a program's
    // credential: only one may answer a hold on an agent's permissions.
    let by_person = caller.authorization.is_human_session()
        && !is_program_run(caller.authorization.attribution(), &headers);
    let approval = state
        .approvals
        .answer(
            AgentSessionId::new_from_uuid(session_id),
            ToolApprovalId::from_uuid(approval_id),
            request.answer.into(),
            &by,
            by_person,
        )
        .await
        .map_err(|error| ToolApprovalApiError(error).into_response())?;
    Ok(Json(AnswerToolApprovalResponse {
        status: approval.status.into(),
    }))
}
