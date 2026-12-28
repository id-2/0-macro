#![recursion_limit = "256"]
mod api;
mod config;
mod http_safety;
mod unfurl;
use std::sync::Arc;

use anyhow::Context;
use config::Config;
use rox_auth::middleware::decode_jwt::JwtValidationArgs;
use rox_entrypoint::RoxEntrypoint;
use {
    ::unfurl_core::service::UnfurlServiceImpl, ::unfurl_inbound::axum_router::UnfurlRouterState,
    ::unfurl_outbound::ReqwestUnfurlFetcher, rox_authorization_core::models::InternalAuthConfig,
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::RoxAuthJwtValidator,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    RoxEntrypoint::default().init();

    // Parse our configuration from the environment.
    let config = Config::from_env().context("expected to be able to generate config")?;

    tracing::trace!("initialized config");

    // Every route fetches a caller-named URL from our own address, so each
    // one requires a signed-in caller or one of our services.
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

    // The shared client serves the legacy bulk-unfurl and proxy routes.
    // Redirects are handled manually so every hop can be checked, while the
    // custom resolver rejects DNS rebinding at connection time.
    let http_client = http_safety::SsrfSafeHttpClient::new()
        .context("failed to build shared safe http client")?;

    let state = api::context::ApiContext {
        authorization_state,
        environment: config.environment,
        http_client,
        jwt_validation_args: jwt_args,
    };

    // ReqwestUnfurlFetcher owns its own client with redirects disabled to
    // close the SSRF redirect-bypass: a 302 → internal IP must not be
    // followed past the assert_not_internal preflight on the original URL.
    let unfurl_fetcher =
        ReqwestUnfurlFetcher::new().context("failed to build unfurl http client")?;
    let unfurl_state = UnfurlRouterState::new(UnfurlServiceImpl::new(unfurl_fetcher));

    api::setup_and_serve(state, unfurl_state, config.port).await?;
    Ok(())
}
