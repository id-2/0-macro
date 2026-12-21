#![recursion_limit = "256"]
mod api;
mod config;
mod domain;
mod outbound;

use std::sync::Arc;

use anyhow::Context;
use config::Config;
use rox_auth::middleware::decode_jwt::JwtValidationArgs;
use rox_entrypoint::RoxEntrypoint;
use {
    rox_authorization_core::models::InternalAuthConfig,
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::RoxAuthJwtValidator,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    RoxEntrypoint::default().init();

    let config = Config::from_env().context("expected to be able to generate config")?;

    tracing::trace!("initialized config");

    let secretsmanager_client = secretsmanager_client::SecretsManager::new(
        aws_sdk_secretsmanager::Client::new(&rox_aws_config::get_macro_aws_config().await),
    );

    let jwt_args =
        JwtValidationArgs::new_with_secret_manager(config.environment, &secretsmanager_client)
            .await?;
    let authorization_service = RoxAuthorizationServiceImpl::new(
        RoxAuthJwtValidator::new(jwt_args.clone()),
        InternalAuthConfig {
            api_key: config.internal_api_key.to_string(),
            default_user_id: None,
        },
        rox_authorization_core::ports::NoBotAuthorizer,
        rox_authorization_core::ports::NoUserApiKeyAuthorizer,
    );
    let authorization_state = RoxAuthorizationState::new(Arc::new(authorization_service));

    let http_client = api::proxy::build_http_client().context("failed to build http client")?;

    let state = api::context::ApiContext {
        authorization_state,
        environment: config.environment,
        logo_service: domain::LogoService::new(outbound::FaviconProvider(
            outbound::remote_image::build_http_client()
                .context("failed to build favicon client")?,
        )),
        http_client,
        jwt_validation_args: jwt_args,
    };

    api::setup_and_serve(state, config.port).await?;
    Ok(())
}
