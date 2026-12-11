use axum::extract::FromRef;
use s3_client::S3;
use std::sync::Arc;
use {
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::NoopMacroAuthJwtValidator,
};

use crate::config::Config;

pub(crate) type AuthorizationService = RoxAuthorizationServiceImpl<NoopMacroAuthJwtValidator>;

#[derive(Clone, FromRef)]
pub struct ApiContext {
    pub db: sqlx::PgPool,
    pub s3_client: S3,
    pub sqs_client: Arc<sqs_client::SQS>,
    pub authorization_state: RoxAuthorizationState<AuthorizationService>,
    pub config: Arc<Config>,
}
