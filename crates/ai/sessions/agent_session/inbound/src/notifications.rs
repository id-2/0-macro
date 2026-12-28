//! Internal-only notification production. Identity and payload extraction stay
//! here; validation, deduplication and persistence belong to the domain service.
use super::axum_router::AgentSessionApiError;
use agent_session_core::notifications::{NotificationService, ProduceNotification};
use axum::{
    Json, Router,
    extract::{FromRef, State},
    http::StatusCode,
    routing::post,
};
use std::sync::Arc;
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::InternalOnly, rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState,
};

/// Authorization and the independent producer service.
pub struct NotificationRouterState<Auth> {
    /// Internal credential verifier.
    pub authorization: RoxAuthorizationState<Auth>,
    /// Owning-domain use case.
    pub service: Arc<NotificationService>,
}
impl<Auth> Clone for NotificationRouterState<Auth> {
    fn clone(&self) -> Self {
        Self {
            authorization: self.authorization.clone(),
            service: self.service.clone(),
        }
    }
}
impl<Auth> FromRef<NotificationRouterState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &NotificationRouterState<Auth>) -> Self {
        state.authorization.clone()
    }
}
/// Mount the trusted producer endpoint independently of public session control.
pub fn notification_router<Auth: RoxAuthorizationService>(
    state: NotificationRouterState<Auth>,
) -> Router {
    let authorization = state.authorization.clone();
    Router::new()
        .route(
            "/internal/notifications",
            post(produce::<Auth>).layer(rox_authorization_inbound::require_internal(authorization)),
        )
        .with_state(state)
}
async fn produce<Auth: RoxAuthorizationService>(
    _: RoxAuthorizationExtractor<Auth, InternalOnly>,
    State(state): State<NotificationRouterState<Auth>>,
    Json(input): Json<ProduceNotification>,
) -> Result<StatusCode, AgentSessionApiError> {
    state.service.produce(input).await?;
    Ok(StatusCode::ACCEPTED)
}
