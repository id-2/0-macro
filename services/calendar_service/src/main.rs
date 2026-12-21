#![recursion_limit = "256"]
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use calendar_events_outbound::gateway_refresh::GatewayCalendarRefresh;
use calendar_service::api::context::{ApiContext, AuthorizationService};
use calendar_service::backfill_queue::CalendarBackfillQueueClient;
use calendar_service::calendar_backfill::CalendarBackfillContext;
use calendar_service::calendar_backfill_adapters::RedisCalendarRequestGate;
use calendar_service::calendar_ratelimit::CalendarRateLimiter;
use calendar_service::calendar_reauth::LinkManagerReauthNotifier;
use calendar_service::calendar_tokens::CalendarTokenProviderAdapter;
use calendar_service::config::{Config, calendar_watch_config};
use rox_auth::middleware::decode_jwt::JwtValidationArgs;
use rox_entrypoint::RoxEntrypoint;
use rox_env::Environment;
use service_urls::{
    AppServiceUrl, AuthServiceUrl, ConnectionGatewayUrl, DocumentStorageServiceUrl,
};
use sqlx::postgres::PgPoolOptions;
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use {
    calendar_events_core::mutations::CalendarMutationServiceImpl,
    calendar_events_core::service::CalendarService,
    calendar_events_outbound::google::GoogleCalendarClient,
    calendar_events_outbound::pg::PgCalendarRepository,
};
use {
    rox_authorization_core::models::InternalAuthConfig,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::PgUserApiKeyAuthorizationRepo,
    rox_authorization_outbound::PgUserApiKeyAuthorizer,
    rox_authorization_outbound::RoxAuthJwtValidator,
};
use {
    rox_event_broker_core::RoxEventBrokerService,
    rox_event_broker_outbound::kafka_event_publisher::KafkaEventPublisher,
};

const EVENT_BROKER_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);
/// Concurrent Outlook claim loops per task. Each claim takes at most one item
/// per account, as Google's backfill workers take one job per account, and
/// eight cover the measured demand with headroom.
const OUTLOOK_SYNC_LOOPS: usize = 8;
/// How often the Outlook sync logs its queue depth.
const OUTLOOK_QUEUE_DEPTH_INTERVAL: Duration = Duration::from_secs(60);

mod scheduling_recovery;

#[tokio::main]
#[tracing::instrument(err)]
async fn main() -> anyhow::Result<()> {
    RoxEntrypoint::default().init();
    let env = Environment::new_or_prod();

    let aws_config = rox_aws_config::get_macro_aws_config().await;
    let secretsmanager_client = secretsmanager_client::SecretsManager::new(
        aws_sdk_secretsmanager::Client::new(&aws_config),
    );

    let config = Config::from_env()
        .context("expected to be able to generate config")?
        .resolve_remote_secrets(env, &secretsmanager_client)
        .await
        .context("expected to be able to resolve config secrets")?;

    let (min_connections, max_connections): (u32, u32) = match config.environment {
        Environment::Production => (3, 20),
        Environment::Develop => (1, 10),
        Environment::Local => (1, 10),
    };

    let db = PgPoolOptions::new()
        .min_connections(min_connections)
        .max_connections(max_connections)
        .connect(&config.rox_db_url)
        .await
        .context("could not connect to db")?;

    let redis_inner_client = redis::Client::open(config.redis_uri.as_ref())
        .inspect(|client| {
            client
                .get_connection()
                .map(|_| tracing::info!("initialized redis connection"))
                .inspect_err(|e| {
                    tracing::error!(error=?e, "failed to connect to redis");
                })
                .ok();
        })
        .context("failed to connect to redis")?;

    // One long-lived multiplexed connection shared by the token adapters;
    // cloning it is an Arc bump, not a new TCP dial per provider call.
    let redis_conn = redis_inner_client
        .get_multiplexed_async_connection()
        .await
        .context("failed to get multiplexed redis connection for token sources")?;

    let auth_service_client = authentication_service_client::AuthServiceClient::new(
        config
            .authentication_service_secret_key
            .as_ref()
            .to_string(),
        AuthServiceUrl::new()?.to_string(),
    );

    let connection_gateway_client = connection_gateway_client::client::ConnectionGatewayClient::new(
        config.internal_api_key.to_string(),
        ConnectionGatewayUrl::new()?.to_string(),
    );

    let event_broker_tracker = TaskTracker::new();
    let rox_event_broker = RoxEventBrokerService::new(
        KafkaEventPublisher::new(config.kafka_brokers.as_ref())
            .context("failed to create kafka event publisher")?,
        rox_event_broker_outbound::spawner::TrackedSpawner::new(event_broker_tracker.clone()),
    );

    // Refreshes follow a committed write, so they share the broker's
    // shutdown drain.
    let calendar_refresh = GatewayCalendarRefresh::new(
        connection_gateway_client,
        db.clone(),
        event_broker_tracker.clone(),
    )
    .with_team_refresh(config.team_sharing_enabled())
    .with_sends(cfg!(feature = "connection_gateway"));

    let worker_cancellation_token = CancellationToken::new();
    let worker_tracker = TaskTracker::new();

    let backfill_queue = rox_queues::CalendarServiceBackfillQueue::new();
    let backfill_queue_client = CalendarBackfillQueueClient::new(
        aws_sdk_sqs::Client::new(&aws_config),
        backfill_queue.to_string(),
    );
    let rate_limiter =
        CalendarRateLimiter::new(redis_inner_client, config.redis_rate_limit_window_secs);

    // Reauth-required notifications ride the shared email link-manager queue,
    // whose email_service consumer owns the single reconnect-your-inbox
    // notification; the queue URL resolves from per-environment defaults.
    let link_manager_queue = rox_queues::LinkManagerQueue::new();
    let reauth_notifier = LinkManagerReauthNotifier::new(
        aws_sdk_sqs::Client::new(&aws_config),
        link_manager_queue.to_string(),
    );

    // Sync scheduler + calendar outbox drain.
    worker_tracker.spawn(calendar_service::calendar_outbox::run(
        db.clone(),
        backfill_queue_client,
        calendar_events_core::service::GoogleCalendarSyncScheduler::new(PgCalendarRepository::new(
            db.clone(),
        )),
        calendar_events_core::changes::CalendarChangeLogRetention::new(PgCalendarRepository::new(
            db.clone(),
        )),
        config.calendar_sync_enabled,
        worker_cancellation_token.clone(),
    ));

    // Calendar backfill queue consumers.
    for _ in 0..config.backfill_queue_workers {
        let worker = sqs_worker::SQSWorker::new(
            aws_sdk_sqs::Client::new(&aws_config),
            backfill_queue.to_string(),
            config.backfill_queue_max_messages,
            config.queue_wait_time_seconds,
        );
        let ctx = CalendarBackfillContext::new(
            db.clone(),
            worker.clone(),
            rate_limiter.clone(),
            redis_conn.clone(),
            auth_service_client.clone(),
            calendar_refresh.clone(),
            rox_event_broker.clone(),
            reauth_notifier.clone(),
            calendar_watch_config(),
            config.calendar_sync_enabled,
        );
        let cancellation_token = worker_cancellation_token.clone();
        worker_tracker.spawn(async move {
            calendar_service::calendar_backfill::run_worker(ctx, worker, cancellation_token).await;
        });
    }
    tracing::info!(
        num_workers = config.backfill_queue_workers,
        "calendar backfill workers started"
    );

    let jwt_args =
        JwtValidationArgs::new_with_secret_manager(config.environment, &secretsmanager_client)
            .await?;
    let authorization_state = RoxAuthorizationState::new(Arc::new(AuthorizationService::new(
        RoxAuthJwtValidator::new(jwt_args.clone()),
        InternalAuthConfig {
            api_key: config.internal_api_key.to_string(),
            default_user_id: None,
        },
        rox_authorization_core::ports::NoBotAuthorizer,
        PgUserApiKeyAuthorizer::new(PgUserApiKeyAuthorizationRepo::new(db.clone())),
    )));

    let calendar_service = Arc::new(
        CalendarService::new(PgCalendarRepository::new(db.clone()))
            .with_team_sharing_enabled(config.team_sharing_enabled()),
    );
    let calendar_team_service = Arc::new(
        calendar_events_core::team::CalendarTeamServiceImpl::with_notifier(
            calendar_events_outbound::pg_team::PgCalendarTeamRepository::new(db.clone()),
            calendar_refresh.clone(),
            config.team_sharing_enabled(),
        ),
    );
    let calendar_sharing_service = Arc::new(
        calendar_events_core::sharing::CalendarSharingServiceImpl::new(
            calendar_events_outbound::pg_sharing::PgCalendarSharingRepository::new(db.clone()),
        ),
    );
    let outlook_provider =
        email_api_client_outbound::OutlookApiClientRepository::with_gate(Arc::new(
            email_api_client_outbound::microsoft_gate::RedisMicrosoftRequestGate::new(
                redis_conn.clone(),
                email_api_client_outbound::microsoft_gate::RequestBudget::Live,
            ),
        ))?
        .with_rejected_token_refresh(Arc::new(CalendarTokenProviderAdapter::new(
            redis_conn.clone(),
            Arc::new(auth_service_client.clone()),
        )));
    let outlook_loops = config.outlook_loops();
    tracing::info!(
        outlook_sync = outlook_loops.sync,
        outlook_projection_relay = outlook_loops.relay,
        "starting the Outlook calendar loops this task runs"
    );
    if outlook_loops.sync {
        let sync = calendar_events_core::outlook::OutlookCalendarSync::new(
            PgCalendarRepository::new(db.clone()),
            outlook_provider.clone(),
            CalendarTokenProviderAdapter::new(
                redis_conn.clone(),
                Arc::new(auth_service_client.clone()),
            ),
            calendar_refresh.clone(),
        )
        .with_writes_enabled(config.outlook_writes_enabled);
        let sync = Arc::new(sync);
        for _ in 0..OUTLOOK_SYNC_LOOPS {
            let sync = Arc::clone(&sync);
            let cancellation = worker_cancellation_token.clone();
            worker_tracker.spawn(async move {
                loop {
                    let result = tokio::select! { _ = cancellation.cancelled() => break, result = sync.run_once() => result };
                    match result { Ok(true) => continue, Ok(false) => {}, Err(error) => tracing::warn!(error=?error, "Outlook calendar synchronization will retry") }
                    tokio::select! { _ = cancellation.cancelled() => break, _ = tokio::time::sleep(Duration::from_secs(2)) => {} }
                }
            });
        }
        let cancellation = worker_cancellation_token.clone();
        worker_tracker.spawn(async move {
            let mut tick = tokio::time::interval(OUTLOOK_QUEUE_DEPTH_INTERVAL);
            loop {
                tokio::select! { _ = cancellation.cancelled() => break, _ = tick.tick() => {} }
                // The report logs its own failure on its span.
                let _ = sync.report_queue_depth().await;
            }
        });
    }
    if outlook_loops.relay {
        let relay = calendar_events_core::outlook::CalendarProjectionRelay::new(
            PgCalendarRepository::new(db.clone()),
            rox_event_broker.clone(),
            calendar_refresh.clone(),
        );
        let cancellation = worker_cancellation_token.clone();
        worker_tracker.spawn(async move {
            loop {
                let result = tokio::select! { _ = cancellation.cancelled() => break, result = relay.run_once() => result };
                match result { Ok(true) => continue, Ok(false) => {}, Err(error) => tracing::warn!(error=?error, "Calendar projection publication will retry") }
                tokio::select! { _ = cancellation.cancelled() => break, _ = tokio::time::sleep(Duration::from_secs(2)) => {} }
            }
        });
    }
    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .context("failed to build the calendar http client")?;
    let mut rox_provider =
        calendar_events_outbound::rox_provider::RoxCalendarProvider::new(db.clone());
    if let Some(resend_api_key) = rox_env_var::maybe_read_env("RESEND_API_KEY")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
    {
        let base_url = rox_env_var::maybe_read_env("RESEND_API_BASE_URL")
            .map(|value| value.trim().trim_end_matches('/').to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "https://api.resend.com".to_owned());
        rox_provider = rox_provider.with_invite_sender(Arc::new(ResendInviteEmailSender {
            http_client: http_client.clone(),
            api_key: resend_api_key,
            base_url,
        }));
    }
    let calendar_mutation_service = Arc::new(
        CalendarMutationServiceImpl::new(
            PgCalendarRepository::new(db.clone()),
            calendar_events_core::providers::CalendarProviders {
                outlook: outlook_provider,
                google: GoogleCalendarClient::with_gate(
                    http_client,
                    RedisCalendarRequestGate::new(rate_limiter),
                ),
                rox: rox_provider,
            },
            CalendarTokenProviderAdapter::new(redis_conn, Arc::new(auth_service_client)),
            rox_event_broker.clone(),
            calendar_refresh.clone(),
        )
        .with_outlook_writes_enabled(config.outlook_writes_enabled),
    );

    if config.calendar_sync_enabled && config.outlook_writes_enabled {
        let service = calendar_mutation_service.clone();
        let cancellation = worker_cancellation_token.clone();
        worker_tracker.spawn(async move {
            use calendar_events_core::replacement::CalendarReplacementService;
            loop {
                tokio::select! {
                    _ = cancellation.cancelled() => return,
                    result = service.recover_replacements() => {
                        if let Err(error) = result { tracing::error!(error=?error,"calendar replacement recovery failed"); }
                    }
                }
                tokio::select! {
                    _ = cancellation.cancelled() => return,
                    _ = tokio::time::sleep(Duration::from_secs(15)) => {}
                }
            }
        });
    }

    let app_service_url = AppServiceUrl::new()?;
    let meeting_links = Arc::new(
        calendar_scheduling_outbound::meeting_links::HttpMeetingLinks::new(
            DocumentStorageServiceUrl::new()?.as_str(),
            app_service_url.as_str(),
            config.internal_api_key.to_string(),
        ),
    );
    let management_origin = match config.environment {
        Environment::Production => Some("https://rox.one".into()),
        Environment::Develop => Some("https://dev.rox.one".into()),
        Environment::Local => {
            let origin = app_service_url.as_str().trim_end_matches('/');
            let host = origin
                .strip_prefix("https://")
                .and_then(|rest| rest.split(['/', ':']).next());
            matches!(
                host,
                Some(h) if !h.is_empty() && h != "localhost" && h != "127.0.0.1"
            )
            .then(|| origin.to_string())
        }
    };
    let scheduling_service = Arc::new(calendar_scheduling_core::service::Service::new(
        calendar_scheduling_outbound::postgres::PostgresRepository::new(db.clone()),
        calendar_scheduling_outbound::rox_services::RoxCalendars::with_meeting_links(
            calendar_service.clone(),
            calendar_mutation_service.clone(),
            meeting_links.clone(),
            management_origin,
        ),
        calendar_scheduling_outbound::rox_services::RoxDirectory(
            teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
        ),
    ));
    if config.calendar_sync_enabled {
        worker_tracker.spawn(scheduling_recovery::run(
            scheduling_service.clone(),
            worker_cancellation_token.clone(),
        ));
    }
    let api_result = calendar_service::api::setup_and_serve(ApiContext {
        correlation: agent_correlation_inbound::CorrelationState::new(
            agent_correlation_outbound::PgCorrelationRepository(db.clone()),
            jwt_args,
        )
        .with_program_actions(personal_bot_actions(&db)),
        config: Arc::new(config),
        authorization_state,
        calendar_service,
        calendar_mutation_service,
        calendar_team_service,
        calendar_sharing_service,
        scheduling_service,
        meeting_links,
    })
    .await;

    worker_cancellation_token.cancel();
    worker_tracker.close();
    tracing::info!("waiting for calendar workers to stop");
    worker_tracker.wait().await;
    tracing::info!("calendar workers stopped");

    event_broker_tracker.close();
    tracing::info!("waiting for event broker publishes to drain");
    match tokio::time::timeout(EVENT_BROKER_DRAIN_TIMEOUT, event_broker_tracker.wait()).await {
        Ok(()) => tracing::info!("event broker publishes drained"),
        Err(error) => tracing::warn!(
            error = ?error,
            timeout_seconds = EVENT_BROKER_DRAIN_TIMEOUT.as_secs(),
            "timed out waiting for event broker publishes to drain"
        ),
    }

    api_result
}

struct ResendInviteEmailSender {
    http_client: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl calendar_events_outbound::rox_provider::RoxInviteEmailSender for ResendInviteEmailSender {
    fn send_invite(
        &self,
        organizer_email: String,
        organizer_name: Option<String>,
        recipients: Vec<String>,
        subject: String,
        ics_content: String,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        let http_client = self.http_client.clone();
        let api_key = self.api_key.clone();
        let base_url = self.base_url.clone();
        Box::pin(async move {
            use base64::Engine as _;
            let email = organizer_email.trim();
            let from = match organizer_name
                .as_deref()
                .map(|n| n.replace(['\r', '\n'], " "))
                .map(|n| n.trim().to_owned())
                .filter(|n| !n.is_empty())
            {
                Some(name) => {
                    let needs_quotes = name.chars().any(|c| {
                        matches!(
                            c,
                            '"' | '\\' | ',' | ';' | '<' | '>' | '(' | ')' | ':' | '@' | '.'
                        )
                    });
                    if needs_quotes {
                        let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
                        format!("\"{escaped}\" <{email}>")
                    } else {
                        format!("{name} <{email}>")
                    }
                }
                None => email.to_owned(),
            };
            let encoded_ics =
                base64::engine::general_purpose::STANDARD.encode(ics_content.as_bytes());
            let body = serde_json::json!({
                "from": from,
                "to": recipients,
                "subject": subject,
                "text": format!("Calendar invitation: {subject}"),
                "attachments": [{
                    "filename": "invite.ics",
                    "content": encoded_ics,
                    "content_type": "text/calendar; method=REQUEST"
                }]
            });
            let result = http_client
                .post(format!("{base_url}/emails"))
                .bearer_auth(api_key)
                .json(&body)
                .send()
                .await;
            match result {
                Ok(resp) if !resp.status().is_success() => {
                    tracing::warn!(status = %resp.status(), "Resend rejected calendar .ics invite");
                }
                Err(error) => {
                    tracing::warn!(error = ?error, "failed to deliver calendar .ics invite via Resend");
                }
                Ok(_) => {}
            }
        })
    }
}

/// Asks the owner's action modes about each request of a personal bot's code.
fn personal_bot_actions(
    pool: &sqlx::PgPool,
) -> Arc<dyn agent_correlation_core::program_actions::ProgramActions> {
    use bots_outbound::action_modes::{BotProgramActions, PgActionModes, RoutineRuns};
    let runs = RoutineRuns::new(
        Arc::new(scheduled_action_outbound::PgBotSessions::new(pool.clone())),
        Arc::new(scheduled_action_outbound::pg_run_log::PgRunLog::new(
            pool.clone(),
        )),
    );
    let modes = bots_core::action_modes::ActionModes::new(
        PgActionModes::new(pool.clone()),
        Arc::new(runs),
        Arc::new(bots_outbound::pg_bots_repo::PgBotsRepo::new(pool.clone())),
    );
    Arc::new(BotProgramActions(Arc::new(modes)))
}
