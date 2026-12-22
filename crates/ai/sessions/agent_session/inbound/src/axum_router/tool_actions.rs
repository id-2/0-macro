//! Internal tool calls cannot impersonate a human approval or omit the acting user.
use super::*;
use agent_session_core::tool_actions::SessionAction;
use {rox_authorization_inbound::InternalOnly, rox_authorization_inbound::UserOrInternal};

/// Session controls for authenticated services acting for a verified user.
pub fn agent_session_tool_actions_router<
    R: AgentSessionNotificationRecipient,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    state: AgentSessionControlState<R, Access, Auth>,
) -> Router {
    Router::new().nest(
        "/internal/agent-sessions",
        Router::new()
            .route("/{session_id}", delete(delete_session::<R, Access, Auth>))
            .route("/{session_id}/control", post(control::<R, Access, Auth>))
            .with_state(state),
    )
}

async fn delete_session<
    R: AgentSessionNotificationRecipient,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    _internal: RoxAuthorizationExtractor<Auth, InternalOnly>,
    _user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    _access: AgentSessionAccessLevelExtractor<OwnerAccessLevel, Access, Auth>,
    State(state): State<AgentSessionControlState<R, Access, Auth>>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AgentSessionApiError> {
    state
        .recipient
        .session_deleted(AgentSessionId::new_from_uuid(id))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn control<
    R: AgentSessionNotificationRecipient,
    Access: EntityAccessService,
    Auth: RoxAuthorizationService,
>(
    _internal: RoxAuthorizationExtractor<Auth, InternalOnly>,
    user: RoxAuthorizationExtractor<Auth, UserOrInternal>,
    access: AgentSessionAccessLevelExtractor<EditAccessLevel, Access, Auth>,
    State(state): State<AgentSessionControlState<R, Access, Auth>>,
    Path(id): Path<Uuid>,
    Json(action): Json<SessionAction>,
) -> Result<Json<ControlResponse>, AgentSessionApiError> {
    let action = match action {
        SessionAction::Prompt { prompt } if !prompt.trim().is_empty() => {
            AgentAction::prompt(prompt)
        }
        SessionAction::Stop => AgentAction::Stop,
        _ => return Err(AgentSessionError::Forbidden.into()),
    };
    let id = AgentSessionId::new_from_uuid(id);
    let mut principal = agent_session_core::control::ControlPrincipal::Runtime(Some(
        user.authorization.user.rox_user_id,
    ));
    if state.recipient.runs_personal_bot(id).await? {
        principal = principal.at_personal_bot();
    }
    let accepted = state
        .recipient
        .control_event(
            id,
            ControlEvent::authorized(
                action,
                None,
                None,
                None,
                principal,
                access.entity_access_receipt,
            )?,
        )
        .await?;
    Ok(Json(ControlResponse {
        action_id: accepted.action_id,
        status: accepted.disposition.into(),
    }))
}
