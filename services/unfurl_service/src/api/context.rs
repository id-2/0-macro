use axum::extract::FromRef;
use rox_auth::middleware::decode_jwt::JwtValidationArgs;
use rox_env::Environment;
use {
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::RoxAuthJwtValidator,
};

use crate::http_safety::SsrfSafeHttpClient;

pub type AuthorizationService = RoxAuthorizationServiceImpl<RoxAuthJwtValidator>;

#[derive(Clone, FromRef)]
pub struct ApiContext {
    pub authorization_state: RoxAuthorizationState<AuthorizationService>,
    pub environment: Environment,
    pub http_client: SsrfSafeHttpClient,
    /// Verifies the signed scope of an agent run's credential.
    pub jwt_validation_args: JwtValidationArgs,
}
