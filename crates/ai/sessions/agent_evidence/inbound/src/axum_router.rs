//! Axum routes for a session's evidence, mounted under `/agent-sessions`.
//!
//! Reading the card needs `View` on the session. Reviewing needs `Edit` and a
//! person acting for themselves: a program's token is refused, so an agent
//! cannot review its own result.

use std::sync::Arc;

use agent_evidence_core::service::{AgentEvidence, EvidenceError};
use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use entity_access_core::models::{EditAccessLevel, ViewAccessLevel};
use entity_access_core::ports::EntityAccessService;
use entity_access_inbound::axum_extractors::AgentSessionAccessLevelExtractor;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly, is_in_person,
};

use crate::wire::{AgentSessionEvidenceResponse, ReviewAgentSessionEvidenceRequest};

#[cfg(test)]
mod test;

/// Shared state: the service plus what the extractors resolve grants and
/// identity through.
pub struct AgentEvidenceRouterState<Evidence, Access, Auth> {
    service: Arc<Evidence>,
    entity_access: Arc<Access>,
    authorization_state: RoxAuthorizationState<Auth>,
}

impl<Evidence, Access, Auth> AgentEvidenceRouterState<Evidence, Access, Auth> {
    /// Build the state from the service and the extractors' dependencies.
    pub fn new(
        service: Arc<Evidence>,
        entity_access: Arc<Access>,
        authorization_state: RoxAuthorizationState<Auth>,
    ) -> Self {
        Self {
            service,
            entity_access,
            authorization_state,
        }
    }
}

// Manual Clone so `Evidence` need not be Clone (it is behind an Arc).
impl<Evidence, Access, Auth> Clone for AgentEvidenceRouterState<Evidence, Access, Auth> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            entity_access: Arc::clone(&self.entity_access),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Evidence, Access, Auth> FromRef<AgentEvidenceRouterState<Evidence, Access, Auth>>
    for RoxAuthorizationState<Auth>
{
    fn from_ref(state: &AgentEvidenceRouterState<Evidence, Access, Auth>) -> Self {
        state.authorization_state.clone()
    }
}

impl<Evidence, Access, Auth> FromRef<AgentEvidenceRouterState<Evidence, Access, Auth>>
    for Arc<Access>
{
    fn from_ref(state: &AgentEvidenceRouterState<Evidence, Access, Auth>) -> Self {
        Arc::clone(&state.entity_access)
    }
}

/// Build the evidence router, to mount beside the session routers.
pub fn agent_evidence_router<Evidence, Access, Auth, S>(
    state: AgentEvidenceRouterState<Evidence, Access, Auth>,
) -> Router<S>
where
    Evidence: AgentEvidence,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/{session_id}/evidence",
            get(get_agent_session_evidence_handler::<Evidence, Access, Auth>),
        )
        .route(
            "/{session_id}/evidence/review",
            post(review_agent_session_evidence_handler::<Evidence, Access, Auth>),
        )
        .with_state(state)
}

/// Why a request was refused or failed.
#[derive(Debug)]
pub enum AgentEvidenceApiError {
    /// A program asked to review.
    NotInPerson,
    /// The domain refused or failed.
    Domain(EvidenceError),
}

impl From<EvidenceError> for AgentEvidenceApiError {
    fn from(error: EvidenceError) -> Self {
        Self::Domain(error)
    }
}

impl IntoResponse for AgentEvidenceApiError {
    fn into_response(self) -> Response {
        match self {
            Self::NotInPerson => (
                StatusCode::FORBIDDEN,
                "only a person can review an agent's result",
            )
                .into_response(),
            Self::Domain(EvidenceError::Forbidden) => {
                (StatusCode::FORBIDDEN, "forbidden").into_response()
            }
            Self::Domain(error @ (EvidenceError::ResultMoved | EvidenceError::Tampered)) => {
                (StatusCode::CONFLICT, error.to_string()).into_response()
            }
            Self::Domain(EvidenceError::Storage(error)) => {
                tracing::error!(?error, "agent session evidence request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
            }
        }
    }
}

#[utoipa::path(
    get,
    path = "/agent-sessions/{session_id}/evidence",
    tag = "agent-sessions",
    operation_id = "get_agent_session_evidence",
    params(("session_id" = Uuid, Path, description = "ID of the agent session")),
    responses(
        (status = 200, body = AgentSessionEvidenceResponse),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 500, body = String),
    )
)]
/// What is recorded about the session's latest result: what the agent started
/// from, what it did, what checked it, who approved it, and whether the record
/// was edited.
#[tracing::instrument(skip_all, fields(agent.session.id = %access.entity_access_receipt.entity().entity_id), err(Debug))]
pub async fn get_agent_session_evidence_handler<
    Evidence: AgentEvidence,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    access: AgentSessionAccessLevelExtractor<ViewAccessLevel, Access, Auth>,
    State(state): State<AgentEvidenceRouterState<Evidence, Access, Auth>>,
) -> Result<Json<AgentSessionEvidenceResponse>, AgentEvidenceApiError> {
    let card = state.service.card(&access.entity_access_receipt).await?;
    Ok(Json(card.into()))
}

#[utoipa::path(
    post,
    path = "/agent-sessions/{session_id}/evidence/review",
    tag = "agent-sessions",
    operation_id = "review_agent_session_evidence",
    params(("session_id" = Uuid, Path, description = "ID of the agent session")),
    request_body = ReviewAgentSessionEvidenceRequest,
    responses(
        (status = 200, body = AgentSessionEvidenceResponse),
        (status = 401, body = String),
        (status = 403, body = String),
        (status = 409, body = String, description = "The result changed since it was opened"),
        (status = 500, body = String),
    )
)]
/// Record a person's decision on the session's latest result.
#[tracing::instrument(skip_all, fields(agent.session.id = %access.entity_access_receipt.entity().entity_id, changeset.id = %request.changeset_id), err(Debug))]
pub async fn review_agent_session_evidence_handler<
    Evidence: AgentEvidence,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    access: AgentSessionAccessLevelExtractor<EditAccessLevel, Access, Auth>,
    authorization: RoxAuthorizationExtractor<Auth, UserOnly>,
    State(state): State<AgentEvidenceRouterState<Evidence, Access, Auth>>,
    headers: HeaderMap,
    Json(request): Json<ReviewAgentSessionEvidenceRequest>,
) -> Result<Json<AgentSessionEvidenceResponse>, AgentEvidenceApiError> {
    if !is_in_person(&authorization.authorization, &headers) {
        return Err(AgentEvidenceApiError::NotInPerson);
    }
    let card = state
        .service
        .review(
            &access.entity_access_receipt,
            request.changeset_id,
            request.decision.into(),
        )
        .await?;
    Ok(Json(card.into()))
}
