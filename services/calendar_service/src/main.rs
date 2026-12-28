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
    AppServiceUrl, AuthServiceRpcIdentity, AuthServiceRpcUrl, ConnectionGatewayUrl,
    DocumentStorageServiceUrl,
};
use sqlx::postgres::PgPoolOptions;
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::Instrument as _;
use uuid::Uuid;
use {
    calendar_events_core::mutations::CalendarMutationServiceImpl,
    calendar_events_core::service::CalendarService,
    calendar_events_outbound::google::GoogleCalendarClient,
    calendar_events_outbound::pg::PgCalendarRepository,
    calendar_events_outbound::rox_provider::{
        RoxGuestMail, RoxGuestMailKind, RoxInviteEmailSender,
    },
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

    let aws_config = rox_aws_config::get_macro_aws_config().await;
    let secretsmanager_client = secretsmanager_client::SecretsManager::new(
        aws_sdk_secretsmanager::Client::new(&aws_config),
    );

    let config = Config::from_env().context("expected to be able to generate config")?;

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

    let internal_rpc_credentials = rox_rpc::tls::InternalRpcCredentials::load()
        .context("failed to load internal RPC credentials (INTERNAL_RPC_CERTIFICATE, INTERNAL_RPC_PRIVATE_KEY, INTERNAL_RPC_CA_BUNDLE)")?;
    // Report our own certificate's expiry for as long as this process runs.
    let _internal_rpc_certificate_expiry =
        rox_rpc::tls::report_certificate_expiry(&internal_rpc_credentials.certificate_pem)
            .context("INTERNAL_RPC_CERTIFICATE is not a readable certificate")?;
    let auth_service_client = authentication_service_rpc::client::AuthRpcClient::connect(
        &AuthServiceRpcUrl::new()?,
        &AuthServiceRpcIdentity::new()?,
        &internal_rpc_credentials,
    )
    .context("failed to build the authentication service client")?;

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
        ))
        .with_event_broker(rox_event_broker.clone()),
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
            .with_event_broker(rox_event_broker.clone())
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
            tracker: event_broker_tracker.clone(),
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
        .with_program_actions(bots_outbound::action_modes::program_actions(
            &db,
            Arc::new(scheduled_action_outbound::PgBotSessions::new(db.clone())),
            Arc::new(scheduled_action_outbound::pg_run_log::PgRunLog::new(
                db.clone(),
            )),
        )),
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

#[derive(Clone)]
struct ResendInviteEmailSender {
    http_client: reqwest::Client,
    api_key: String,
    base_url: String,
    /// Waited for at shutdown as long as `EVENT_BROKER_DRAIN_TIMEOUT` allows;
    /// mail still unsent then is lost.
    tracker: TaskTracker,
}

/// The most recipients Resend takes in one email.
const RESEND_MAX_RECIPIENTS: usize = 50;
/// How often one email is tried while Resend refuses it for the request rate.
const RESEND_ATTEMPTS: u32 = 5;
/// The wait after a rate refusal that names none, and the longest one honored.
const RESEND_RETRY: Duration = Duration::from_secs(1);
const RESEND_MAX_RETRY: Duration = Duration::from_secs(10);

impl RoxInviteEmailSender for ResendInviteEmailSender {
    fn send(&self, calendar_id: Uuid, provider_event_id: &str, mail: Vec<RoxGuestMail>) {
        let sender = self.clone();
        let span = tracing::info_span!(
            "calendar.mail_guests",
            %calendar_id,
            provider_event_id,
            message_count = mail.len(),
            recipient_count = mail.iter().map(|mail| mail.recipients.len()).sum::<usize>(),
            failed_email_count = tracing::field::Empty,
        );
        // One after another: a series with many occurrences of its own would
        // otherwise run into the request rate at once.
        let deliver = async move {
            let mut failed = 0_usize;
            for mail in mail {
                failed += sender.deliver(mail).await;
            }
            tracing::Span::current().record("failed_email_count", failed);
        };
        self.tracker.spawn(deliver.instrument(span));
    }
}

impl ResendInviteEmailSender {
    /// Sends one message, and returns how many of its emails failed.
    async fn deliver(&self, mail: RoxGuestMail) -> usize {
        use base64::Engine as _;

        let from = sender_address(mail.organizer_name.as_deref(), &mail.organizer_email);
        let title = match mail.occurrence_date {
            Some(day) => format!("{} ({day})", mail.title),
            None => mail.title,
        };
        let (subject, text, method) = match mail.kind {
            RoxGuestMailKind::Invitation => (
                title.clone(),
                format!("Calendar invitation: {title}"),
                "REQUEST",
            ),
            RoxGuestMailKind::Cancellation => (
                format!("Cancelled: {title}"),
                format!("This meeting was cancelled: {title}"),
                "CANCEL",
            ),
            RoxGuestMailKind::Removal => (
                format!("No longer invited: {title}"),
                format!("You are no longer invited to this meeting: {title}"),
                "CANCEL",
            ),
        };
        let encoded_ics = base64::engine::general_purpose::STANDARD.encode(&mail.ics);
        let mut failed = 0;
        for recipients in mail.recipients.chunks(RESEND_MAX_RECIPIENTS) {
            let body = serde_json::json!({
                "from": from,
                "to": recipients,
                "subject": subject,
                "text": text,
                "attachments": [{
                    "filename": "invite.ics",
                    "content": encoded_ics,
                    "content_type": format!("text/calendar; method={method}")
                }]
            });
            if !self.post(&body).await {
                failed += 1;
            }
        }
        failed
    }

    /// Posts one email, waiting out rate refusals, and returns whether Resend
    /// took it.
    async fn post(&self, body: &serde_json::Value) -> bool {
        for attempt in 1..=RESEND_ATTEMPTS {
            let result = self
                .http_client
                .post(format!("{}/emails", self.base_url))
                .bearer_auth(&self.api_key)
                .json(body)
                .send()
                .await;
            let response = match result {
                Ok(response) => response,
                Err(error) => {
                    tracing::warn!(error = ?error.without_url(), "failed to deliver calendar guest mail via Resend");
                    return false;
                }
            };
            let status = response.status();
            if status.is_success() {
                return true;
            }
            if status != reqwest::StatusCode::TOO_MANY_REQUESTS || attempt == RESEND_ATTEMPTS {
                tracing::warn!(%status, attempt, "Resend rejected calendar guest mail");
                return false;
            }
            let wait = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse().ok())
                .map_or(RESEND_RETRY, Duration::from_secs);
            tokio::time::sleep(wait.min(RESEND_MAX_RETRY)).await;
        }
        false
    }
}

/// The `From` header for an organizer, whose name is quoted where it has to be.
fn sender_address(name: Option<&str>, email: &str) -> String {
    let email = email.trim();
    let name = name
        .map(|name| name.replace(['\r', '\n'], " ").trim().to_owned())
        .filter(|name| !name.is_empty());
    let Some(name) = name else {
        return email.to_owned();
    };
    if name.contains(['"', '\\', ',', ';', '<', '>', '(', ')', ':', '@', '.']) {
        let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\" <{email}>")
    } else {
        format!("{name} <{email}>")
    }
}
