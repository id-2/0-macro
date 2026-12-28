pub mod context;
mod event;
pub mod file;
mod health;
pub(crate) mod swagger;

use super::config::Config;
use super::service::dynamodb::client::DynamodbClient;
use super::service::s3::client::S3Client;
use crate::api::context::{AppState, AuthorizationService};
use agent_correlation_inbound::CorrelationState;
use anyhow::Context;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use rox_auth::middleware::decode_jwt::JwtValidationArgs;
use rox_tower_layers::RoxRequestIdAndTracingLayer;
use service_urls::StaticFilePublicUrl;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use std::time::Duration;
use tower_http::limit::RequestBodyLimitLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use {
    rox_authorization_core::models::InternalAuthConfig,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::PgUserApiKeyAuthorizationRepo,
    rox_authorization_outbound::PgUserApiKeyAuthorizer,
    rox_authorization_outbound::RoxAuthJwtValidator,
};

static MAX_REQUEST_SIZE: usize = 4096;

/// Identity assumed for internal service callers that don't forward an acting user.
pub const ROX_INTERNAL_USER_ID: &str = "macro|INTERNAL@rox.one";

pub async fn setup_and_serve(
    config: Config,
    jwt_validation_args: JwtValidationArgs,
) -> anyhow::Result<()> {
    let aws_config = rox_aws_config::get_macro_aws_config().await;

    let metadata_client = DynamodbClient::new(
        &aws_config,
        config
            .static_file_service_dynamodb_table_name
            .as_ref()
            .to_owned(),
    );

    let sqs_client = aws_sdk_sqs::Client::new(&aws_config);
    let inner_client = rox_aws_config::s3_client().await;
    let storage_client = S3Client::new(
        inner_client,
        config.static_storage_bucket.as_ref().to_owned(),
    );

    // RoxDB only answers who a caller is and what it may do: whom a user API
    // key belongs to (an agent teammate uploading a screenshot), and an
    // agent's code's session and its owner's choices. The files stay in
    // DynamoDB and S3.
    let db = PgPoolOptions::new()
        .min_connections(1)
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .context("could not connect to roxdb")?;

    let authorization_state = RoxAuthorizationState::new(Arc::new(AuthorizationService::new(
        RoxAuthJwtValidator::new(jwt_validation_args.clone()),
        InternalAuthConfig {
            api_key: config.internal_api_key.as_ref().to_string(),
            default_user_id: Some(ROX_INTERNAL_USER_ID.to_string()),
        },
        rox_authorization_core::ports::NoBotAuthorizer,
        PgUserApiKeyAuthorizer::new(PgUserApiKeyAuthorizationRepo::new(db.clone())),
    )));
    let correlation = CorrelationState::new(
        agent_correlation_outbound::PgCorrelationRepository(db.clone()),
        jwt_validation_args,
    )
    .with_program_actions(bots_outbound::action_modes::program_actions(
        &db,
        Arc::new(scheduled_action_outbound::PgBotSessions::new(db.clone())),
        Arc::new(scheduled_action_outbound::pg_run_log::PgRunLog::new(
            db.clone(),
        )),
    ));

    let state = AppState {
        metadata_client,
        storage_client: Arc::new(storage_client),
        sqs_client,
        config: Arc::new(config),
        public_url: Arc::new(StaticFilePublicUrl::new()?),
        authorization_state,
    };

    let state_clone = state.clone();
    if !cfg!(feature = "local_auth") {
        tokio::spawn(async move { event::poll::poll_s3_events(state_clone).await });
    }

    let port = state.config.port;
    let environment = state.config.environment;
    let app = app(state, correlation);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .unwrap();

    tracing::info!(
        "\n💀 static_file_service 💀\nenvironment: {:?}\nport: {}",
        environment,
        port
    );

    axum::serve(listener, app.into_make_service())
        .await
        .context("error starting service")
}

/// Every route the service serves. Authentication is enforced per handler by
/// `RoxAuthorizationExtractor`, which accepts user credentials (JWT) as well
/// as the internal service key. Before any handler runs, a code-mode credential
/// is refused outside its session's scope, and a personal bot's request goes to
/// its owner's action modes.
fn app(state: AppState, correlation: CorrelationState) -> Router {
    // `/internal` is `/api` again, which admits signed-in people by design.
    // ast-grep-ignore: rust-internal-routes-require-internal
    Router::new()
        .nest(
            "/api", // needed for cdn routing
            Router::new().merge(file::router()).merge(health::router()),
        )
        .nest(
            "/internal",
            // Same file router; internal callers authenticate with the internal
            // service key headers instead of a jwt
            file::router(),
        )
        .with_state(state)
        .merge(
            SwaggerUi::new("/api/docs")
                .url("/api/api-doc/openapi.json", swagger::ApiDoc::openapi()),
        )
        .layer(axum::middleware::from_fn_with_state(
            correlation,
            agent_correlation_inbound::propagate,
        ))
        .layer(rox_cors::cors_layer())
        .layer(DefaultBodyLimit::disable())
        .layer(RequestBodyLimitLayer::new(MAX_REQUEST_SIZE)) // 1GB
        // Outermost: each request's span adopts the caller's traceparent, so
        // an upload (the agent runtime's, the web's) joins the caller's trace.
        .layer(RoxRequestIdAndTracingLayer::new(Duration::from_millis(200)).into_inner())
}

#[cfg(test)]
mod test;
