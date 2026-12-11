#![recursion_limit = "256"]
mod config;
mod health;
use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use config::{Config, Environment};
use contacts::domain::service::{ContactsDomainService, ContactsOutboxServiceImpl};
use contacts::inbound::http::{
    ApiDoc, ContactsRouterState, SocialAuthResolver, contacts_router, social_router,
};
use contacts::inbound::worker::{ContactsWorker, OutboxWorker};
use contacts::outbound::gateway::ConnectionGatewayNotifier;
use contacts::outbound::repository::DbContactsRepository;
use contacts::social::{PgSocialStore, SocialError, SocialFuture, SocialService};
use macro_authorization::{
    InternalAuthConfig, MacroAuthJwtValidator, MacroAuthorizationExtractor,
    MacroAuthorizationService, MacroAuthorizationServiceImpl, MacroAuthorizationState,
    PgUserApiKeyAuthorizationRepo, PgUserApiKeyAuthorizer, UserOrInternal,
};
use macro_entrypoint::MacroEntrypoint;
use macro_service_urls::ConnectionGatewayUrl;
use rate_limit::{RateLimitServiceImpl, RedisRateLimitAdapter};
use sqlx::postgres::PgPoolOptions;
use sqs_worker::SQSWorker;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use uuid::Uuid;

struct ContactsSocialAuthResolver<Auth> {
    authorization_state: MacroAuthorizationState<Auth>,
    db: sqlx::PgPool,
}

impl<Auth> SocialAuthResolver for ContactsSocialAuthResolver<Auth>
where
    Auth: MacroAuthorizationService,
{
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive account_user_links table"
    )]
    fn resolve_account_id<'a>(&'a self, headers: &'a HeaderMap) -> SocialFuture<'a, Uuid> {
        let headers = headers.clone();
        Box::pin(async move {
            let mut request = axum::http::Request::builder()
                .uri("/")
                .body(())
                .map_err(|_| SocialError::Unauthorized)?;
            *request.headers_mut() = headers;
            let (mut parts, ()) = request.into_parts();

            let extractor =
                MacroAuthorizationExtractor::<Auth, UserOrInternal>::from_request_parts(
                    &mut parts,
                    &self.authorization_state,
                )
                .await
                .map_err(|_| SocialError::Unauthorized)?;

            let user_profile_id: &str = extractor.authorization.user.macro_user_id.as_ref();
            let account_id: Option<Uuid> = sqlx::query_scalar(
                "SELECT account_id \
                 FROM account_user_links \
                 WHERE user_profile_id = $1 \
                 LIMIT 1",
            )
            .bind(user_profile_id)
            .fetch_optional(&self.db)
            .await
            .map_err(|err| SocialError::Storage(err.to_string()))?;

            account_id.ok_or(SocialError::Unauthorized)
        })
    }
}

async fn connect_to_database(config: &Config) -> anyhow::Result<sqlx::PgPool> {
    let (min_connections, max_connections): (u32, u32) = match config.environment {
        Environment::Production => (5, 30),
        Environment::Develop => (1, 25),
        Environment::Local => (1, 10),
    };

    let database_url = &config.database_url;

    let db = PgPoolOptions::new()
        .min_connections(min_connections)
        .max_connections(max_connections)
        .connect(database_url)
        .await
        .context("could not connect to db")?;
    Ok(db)
}

async fn create_sqs_worker(config: &Config) -> SQSWorker {
    let queue_url = macro_queues::ContactsQueue::new().to_string();
    let aws_config = macro_aws_config::get_macro_aws_config().await;

    let sqs_client = aws_sdk_sqs::Client::new(&aws_config);
    sqs_worker::SQSWorker::new(
        sqs_client,
        queue_url,
        config
            .contacts_queue_max_messages
            .value()
            .map(|p| p.parse::<i32>().expect("valid number"))
            .unwrap_or(10),
        config
            .contacts_queue_wait_time_seconds
            .value()
            .map(|p| p.parse::<i32>().expect("valid number"))
            .unwrap_or(10),
    )
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    MacroEntrypoint::default().init();

    let config = Config::from_env().context("expected to be able to generate config")?;

    let db = connect_to_database(&config).await?;
    let sqs_worker = create_sqs_worker(&config).await;

    let secretsmanager_client = secretsmanager_client::SecretsManager::new(
        aws_sdk_secretsmanager::Client::new(&macro_aws_config::get_macro_aws_config().await),
    );

    let notifier = Some(
        ConnectionGatewayNotifier::new(
            config.internal_api_key.to_string(),
            ConnectionGatewayUrl::new()?.to_string(),
        )
        .unwrap(),
    );

    let repository = DbContactsRepository::new(db.clone());
    let outbox_repo = DbContactsRepository::new(db.clone());
    let service = Arc::new(ContactsDomainService {
        repository,
        notifier,
    });

    let worker = ContactsWorker::new(sqs_worker, service.clone());
    tokio::spawn(async move {
        worker.poll().await;
    });

    let outbox_worker = OutboxWorker {
        service: ContactsOutboxServiceImpl {
            outbox_repo,
            inner_service: service.clone(),
        },
    };
    tokio::spawn(async move {
        outbox_worker.run().await;
    });

    let jwt_args = macro_auth::middleware::decode_jwt::JwtValidationArgs::new_with_secret_manager(
        config.environment,
        &secretsmanager_client,
    )
    .await?;
    let authorization_service = MacroAuthorizationServiceImpl::new(
        MacroAuthJwtValidator::new(jwt_args.clone()),
        InternalAuthConfig {
            api_key: config.internal_api_key.to_string(),
            default_user_id: None,
        },
        macro_authorization::NoBotAuthorizer,
        PgUserApiKeyAuthorizer::new(PgUserApiKeyAuthorizationRepo::new(db.clone())),
    );
    let authorization_state = MacroAuthorizationState::new(Arc::new(authorization_service));

    let redis_client = redis::Client::open(config.redis_uri.to_string().as_str())
        .context("failed to create redis client")?;

    let rate_limit_service = RateLimitServiceImpl {
        repo: RedisRateLimitAdapter {
            redis: redis_client,
        },
    };

    let cors = macro_cors::cors_layer();
    let port = config.port;

    let social_store = Arc::new(PgSocialStore::new(db.clone()));
    let social_service = Arc::new(SocialService::new(social_store));
    let social_auth = Arc::new(ContactsSocialAuthResolver {
        authorization_state: authorization_state.clone(),
        db: db.clone(),
    });

    let correlation = agent_correlation::inbound::CorrelationState::new(db.clone(), jwt_args);
    let app = mount_at_root_and_prefix(
        contacts_router(ContactsRouterState {
            contacts_service: service,
            rate_limit_service,
            authorization_state,
        })
        .merge(social_router(social_service, social_auth))
        .layer(cors.clone())
        .merge(health::router().layer(cors)),
    )
    .merge(SwaggerUi::new("/docs").url("/api-doc/openapi.json", ApiDoc::openapi()))
    .merge(
        SwaggerUi::new("/contacts/docs").url("/contacts/api-doc/openapi.json", ApiDoc::openapi()),
    );

    let app = app.layer(axum::middleware::from_fn_with_state(
        correlation,
        agent_correlation::inbound::propagate,
    ));
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .unwrap();

    tracing::info!("contacts service is up and running on port {}", &port);

    axum::serve(listener, app.into_make_service())
        .await
        .context("error starting service")?;
    Ok(())
}

/// Path prefix the shared gateway ALB forwards unmodified. Dual-mounted
/// alongside `/` so the dedicated ALB keeps working during cutover.
const GATEWAY_PATH_PREFIX: &str = "/contacts";

fn mount_at_root_and_prefix(inner: Router) -> Router {
    Router::new()
        .merge(inner.clone())
        .nest(GATEWAY_PATH_PREFIX, inner)
}

#[cfg(test)]
mod test;
