use crate::api::context::{ApiContext, DssSearchAdapters, PropertiesHandlerState};
use anyhow::Context;
use axum::Router;
use axum::extract::FromRef;
use axum::extract::Request;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::IntoResponse as _;
use github_inbound::github_sync_router::GithubSyncRouterState;
use rox_axum_utils::compose_layers;
use rox_tower_layers::RoxRequestIdAndTracingLayer;
use search_service_inbound::api::context::SearchHandlerState;
use shared_types::version::{ServiceNameState, VersionedApiServiceName, validate_api_version};
use std::time::Duration;
use tower::ServiceBuilder;
use tower_http::compression::CompressionLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

// Utilities
pub(crate) mod context;
#[cfg(test)]
mod delegated_search_test;
mod project_templates;
mod saved_views;
mod sync;
mod task_templates;
pub(crate) mod util;

// Middleware
mod middleware;

// Routes
mod annotations;
mod documents;
mod folders_query;
pub(crate) mod graphql_soup;
mod health;
mod history;
mod instructions;
mod internal;
mod notification;
mod pins;
mod recents;
mod user;
mod user_document_view_location;

mod entity;
mod items;
pub(crate) mod swagger;
mod threads;

// Constants
// auth based constants
pub const ROX_INTERNAL_USER_ID: &str = "macro|INTERNAL@rox.one";

pub(crate) async fn setup_and_serve(state: ApiContext) -> anyhow::Result<()> {
    let sync_sessions = state.sync_sessions.clone();
    // Skills are documents, so the ones turned off for a bot are refused here.
    let bot_action_modes = bots_outbound::action_modes::action_modes(
        &state.db,
        std::sync::Arc::new(scheduled_action_outbound::PgBotSessions::new(
            state.db.clone(),
        )),
        std::sync::Arc::new(scheduled_action_outbound::pg_run_log::PgRunLog::new(
            state.db.clone(),
        )),
    )
    .with_turned_off_skills(std::sync::Arc::new(
        bots_outbound::action_modes::BotSkillSets(std::sync::Arc::new(
            skills_outbound::pg_bot_skill_sets::PgBotSkillSets::new(state.db.clone()),
        )),
    ));
    let correlation = agent_correlation_inbound::CorrelationState::new(
        agent_correlation_outbound::PgCorrelationRepository(state.db.clone()),
        state.jwt_validation_args.clone(),
    )
    .with_program_actions(std::sync::Arc::new(
        bots_outbound::action_modes::BotProgramActions(std::sync::Arc::new(bot_action_modes)),
    ));
    let app = api_router(state.clone())
        .layer(axum::middleware::from_fn_with_state(
            correlation,
            agent_correlation_inbound::propagate,
        ))
        .layer(
            ServiceBuilder::new()
                .layer(RoxRequestIdAndTracingLayer::new(Duration::from_millis(200)).into_inner())
                .layer(axum::middleware::from_fn_with_state(
                    ServiceNameState {
                        service_name: VersionedApiServiceName::DocumentStorageService,
                    },
                    validate_api_version,
                ))
                .layer(
                    rox_cors::cors_layer_with_headers(vec![
                        // The vault's CSRF marker under its current name and
                        // the one clients sent before the rename.
                        axum::http::HeaderName::from_static("x-rox-passwords"),
                        axum::http::HeaderName::from_static("x-macro-passwords"),
                        // CSRF marker of the extension management API.
                        axum::http::HeaderName::from_static(
                            extensions::inbound::http::router::CSRF_HEADER,
                        ),
                        axum::http::HeaderName::from_static(middleware::crm_access::REQUEST_HEADER),
                        axum::http::HeaderName::from_static(
                            complete_graph::MAIL_CACHE_PROFILE_HEADER,
                        ),
                    ])
                    .expose_headers([
                        axum::http::header::RETRY_AFTER,
                        axum::http::HeaderName::from_static(middleware::crm_access::HEADER),
                    ]),
                )
                .layer(CompressionLayer::new().gzip(true)),
        )
        // The health router is attached here so we don't attach the logging middleware to it
        .merge(SwaggerUi::new("/docs").url("/api-doc/openapi.json", swagger::ApiDoc::openapi()))
        .merge(
            SwaggerUi::new("/dss/docs")
                .url("/dss/api-doc/openapi.json", swagger::ApiDoc::openapi()),
        );

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", state.config.port))
        .await
        .unwrap();
    tracing::info!(
        "document storage service is up and running with environment {:?} on port {}",
        &state.config.environment,
        &state.config.port
    );
    let shutdown_sessions = sync_sessions.clone();
    let result = axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(async move {
            rox_entrypoint::shutdown_signal().await;
            shutdown_sessions.cancel();
        })
        .await
        .context("error starting service");
    sync_sessions.shutdown().await;
    result
}

/// Where [`items_router`] is mounted.
pub(crate) const ITEMS_PATH: &str = "/items";

fn items_router(state: ApiContext) -> Router<ApiContext> {
    hide_sign_in_emails_from_programs(
        soup_inbound::axum_router::soup_router(state.soup_router_state.clone()),
        &state,
    )
    .merge(refuse_programs(graphql_soup::router(), &state))
}

/// GraphQL lets a client pick its fields and aliases, so no response
/// rewrite can find a sign-in email in it; programs use the SDK's REST item
/// routes instead, which nothing program-side ever stops doing.
fn refuse_programs<S: Clone + Send + Sync + 'static>(
    router: Router<S>,
    state: &ApiContext,
) -> Router<S> {
    let authorization = state.authorization_state.clone();
    router.layer(axum::middleware::from_fn(
        move |request: axum::extract::Request, next: axum::middleware::Next| {
            let authorization = authorization.clone();
            async move {
                let (request, program) =
                    rox_authorization_inbound::request_is_program(request, &authorization).await;
                if program {
                    tracing::warn!("refused GraphQL to a program");
                    return (
                        axum::http::StatusCode::FORBIDDEN,
                        axum::Json(shared_types::response::ErrorResponse {
                            message: "GraphQL is not available to programs; use the SDK's workspace and search methods.".into(),
                        }),
                    )
                        .into_response();
                }
                next.run(request).await
            }
        },
    ))
}

/// A program reads Macro's own sign-in emails in workspace items and search
/// results only redacted: one that read the code could sign in as the user.
fn hide_sign_in_emails_from_programs<S: Clone + Send + Sync + 'static>(
    router: Router<S>,
    state: &ApiContext,
) -> Router<S> {
    let authorization = state.authorization_state.clone();
    router.layer(axum::middleware::from_fn(move |request, next| {
        rox_authorization_inbound::rewrite_program_json(
            authorization.clone(),
            request,
            next,
            email_types::sign_in_email::hide_sign_in_emails,
        )
    }))
}

fn api_router(state: ApiContext) -> Router {
    let github_sync_service_router_state = GithubSyncRouterState {
        service: state.github_sync_service.clone(),
        entity_access_service: state.entity_access_service.clone(),
        authorization_state: state.authorization_state.clone(),
    };

    // Webhook router is outside auth — LiveKit validates via its own JWT,
    // cal.com validates via HMAC signature.
    let webhook_router = Router::new()
        .nest(
            "/call/guest-chat",
            messages_inbound::guest_chat::router(
                state.guest_chat_service.clone(),
                state.call_public_rate_limiter.clone(),
            ),
        )
        .nest(
            "/call",
            call_inbound::axum_router::webhook_router(
                state.call_webhook_state.clone(),
                state.call_public_rate_limiter.clone(),
            ),
        )
        .nest(
            "/cal",
            calcom_webhooks_inbound::cal_webhook_router::cal_webhook_router(
                state.cal_webhook_state.clone(),
            ),
        );

    // Internal call router — agent-authenticated via x-macro-internal-call header.
    let internal_call_router = Router::new()
        .nest(
            "/call",
            call_inbound::axum_router::internal_call_router(state.call_internal_state.clone()),
        )
        .nest(
            extensions::inbound::agent_link::AGENT_LINK_PREFIX,
            state.extensions_agent_link.clone(),
        );

    let internal_router = Router::new()
        .merge(sync::router())
        .nest(
            "/dictation",
            dictation_inbound::axum_router::dictation_router(state.dictation_state.clone()),
        )
        .nest(
            "/github",
            github_inbound::github_sync_router::github_sync_router(
                github_sync_service_router_state,
            ),
        )
        .nest(
            "/documents",
            documents::router(state.clone())
                .merge(documents_inbound::axum_router::documents_router(
                    state.documents_state.clone(),
                ))
                .layer(ServiceBuilder::new().layer(axum::middleware::from_fn(
                    rox_middleware::connection_drop_prevention_handler,
                ))),
        )
        .nest(
            "/history",
            history::router().layer(compose_layers![
                axum::middleware::from_fn(rox_middleware::connection_drop_prevention_handler),
                CompressionLayer::new(),
            ]),
        )
        .nest("/instructions", instructions::router())
        .nest(ITEMS_PATH, items_router(state.clone()))
        .nest(
            "/threads",
            threads::router(state.clone()).layer(axum::middleware::from_fn(
                rox_middleware::connection_drop_prevention_handler,
            )),
        )
        .nest(
            "/user_document_view_location",
            user_document_view_location::router(state.clone()).layer(axum::middleware::from_fn(
                rox_middleware::connection_drop_prevention_handler,
            )),
        )
        .nest(
            "/pins",
            pins::router().layer(axum::middleware::from_fn(
                rox_middleware::connection_drop_prevention_handler,
            )),
        )
        .nest(
            "/projects",
            folder_inbound::axum_router::projects_router(state.projects_state.clone()).layer(
                ServiceBuilder::new().layer(axum::middleware::from_fn(
                    |req: Request, next: Next| async move {
                        match req.method() {
                            &Method::PUT | &Method::POST | &Method::PATCH | &Method::DELETE => {
                                let uri = req.uri().to_string();
                                // We do not want the upload a folder in the background
                                // If a user cancels the call we need to make sure we aren't
                                // creating documents/projects
                                if !uri.contains("/upload") {
                                    return next.run(req).await;
                                }
                                tokio::task::spawn(agent_attribution::context::capture(
                                    next.run(req),
                                ))
                                .await
                                .unwrap()
                            }
                            _ => next.run(req).await,
                        }
                    },
                )),
            ),
        )
        .nest(
            "/annotations",
            annotations::router(state.clone()).layer(axum::middleware::from_fn(
                rox_middleware::connection_drop_prevention_handler,
            )),
        )
        .nest(
            "/properties",
            properties_inbound::axum_router::router()
                .with_state(PropertiesHandlerState::from_ref(&state))
                .merge(properties_inbound::task_settings::router(
                    state.task_settings_state.clone(),
                )),
        )
        .nest(
            "/search",
            hide_sign_in_emails_from_programs(
                search_service_inbound::api::router().with_state(SearchHandlerState::<
                    DssSearchAdapters,
                >::from_ref(
                    &state
                )),
                &state,
            ),
        )
        .nest(
            "/sync_service",
            document_sync_inbound::axum_router::sync_service_router(
                document_sync_inbound::axum_router::SyncServiceRouterState {
                    service: state.sync_service_client.clone(),
                    authorization_state: state.authorization_state.clone(),
                },
            ),
        )
        .nest(
            "/comms",
            channels_inbound::list_router::channel_list_router(state.channel_list_state.clone()),
        )
        .nest("/entity", entity::router())
        .merge(calendar_events_inbound::axum_router::calendar_router(
            state.calendar_state.clone(),
        ))
        .merge(
            calendar_events_inbound::join_request_router::calendar_join_request_router(
                state.calendar_join_request_state.clone(),
            ),
        )
        .merge(calendar_events_inbound::team_router::team_calendar_router(
            calendar_events_inbound::team_router::CalendarTeamRouterState::new(
                std::sync::Arc::new(calendar_events_core::team::CalendarTeamServiceImpl::new(
                    calendar_events_outbound::pg_team::PgCalendarTeamRepository::new(
                        state.db.clone(),
                    ),
                    state.config.team_sharing_enabled(),
                )),
                state.authorization_state.clone(),
            ),
        ))
        .nest(
            "/channels",
            channels_inbound::axum_router::channels_router(state.channels_state.clone()).merge(
                channels_inbound::axum_router::channel_access_requests_router(
                    state.channels_state.clone(),
                ),
            ),
        )
        .nest(
            "/messages",
            messages_inbound::axum_router::router(state.messages_state.clone()),
        )
        .merge(bots_inbound::axum_router::bots_router(
            state.bots_state.clone(),
        ))
        .merge(bots_inbound::axum_router::bot_changes_router(
            state.bot_changes_state.clone(),
        ))
        .merge(bots_inbound::browser_access::browser_access_router(
            state.bot_browser_access_state.clone(),
        ))
        .merge(bots_inbound::browser_screens::browser_screens_router(
            state.bot_browser_screens_state.clone(),
        ))
        .merge(harnesses_inbound::axum_router::harnesses_router(
            state.harnesses_state.clone(),
        ))
        .merge(
            bots_inbound::channel_webhook_router::channel_scoped_bot_router(
                state.channel_bot_webhook_state.clone(),
            ),
        )
        .nest(
            "/favorites",
            favorites_inbound::axum_router::favorites_router(state.favorites_state.clone()),
        )
        .nest(
            "/kb/v1",
            kb_inbound::axum_router::kb_router(state.kb_state.clone()).merge(
                kb_inbound::capture_router::kb_capture_router(state.kb_capture_state.clone()),
            ),
        )
        .nest(
            "/skills/v1",
            skills_registry_inbound::axum_router::skills_registry_router(
                state.skills_registry_state.clone(),
            ),
        )
        .nest(
            "/channel-labels",
            channel_labels_inbound::axum_router::channel_labels_router(
                state.channel_labels_state.clone(),
            ),
        )
        .nest(
            "/time",
            time_tracking_inbound::axum_router::time_tracking_router(
                state.time_tracking_state.clone(),
            )
            .merge(time_tracking_inbound::report_router::time_report_router(
                state.time_report_state.clone(),
            )),
        )
        .nest(
            "/channel-sections",
            channel_labels_inbound::axum_router::channel_sections_router(
                state.channel_sections_state.clone(),
            ),
        )
        .nest(
            "/support",
            support_desk_inbound::axum_router::support_router(state.support_state.clone()),
        )
        .nest(
            "/account-managers",
            account_manager_inbound::axum_router::account_manager_router(
                state.account_manager_state.clone(),
            ),
        )
        .nest(
            "/user-api-keys",
            user_api_key_inbound::axum_router::user_api_key_router(
                state.user_api_key_state.clone(),
            ),
        )
        .nest(
            "/slack",
            slack_integration_inbound::axum_router::slack_router(state.slack_state.clone()),
        )
        .nest(
            "/external-chats",
            external_chat_inbound::router::external_chats_router(
                state.external_chat_state.chats.clone(),
            ),
        )
        .nest(
            "/whatsapp",
            whatsapp_linked_inbound::router::whatsapp_router(
                state.external_chat_state.whatsapp.clone(),
            ),
        )
        .nest(
            "/messenger-bots",
            messenger_bot_inbound::router::messenger_bot_router(
                state.external_chat_state.bots.clone(),
            ),
        )
        .nest(
            "/reminders",
            reminders_inbound::axum_router::reminders_router(state.reminders_state.clone()),
        )
        .nest(
            "/entities",
            access_requests_inbound::axum_router::router(state.access_requests_state.clone()),
        )
        .nest(
            "/initiatives",
            project_inbound::axum_router::initiative_router(state.initiative_state.clone()).merge(
                project_inbound::axum_router::initiative_activity_router(
                    state.initiative_activity_state.clone(),
                ),
            ),
        )
        .nest(
            "/databases",
            databases_inbound::axum_router::databases_router(state.databases_state.clone())
                .merge(database_sql_runner_inbound::axum_router::sql_router(
                    state.sql_state.clone(),
                ))
                .merge(databases_inbound::starter_router::starter_router(
                    state.database_starter_state.clone(),
                ))
                .merge(
                    database_webhooks_inbound::axum_router::database_webhooks_router(
                        state.database_webhooks_state.clone(),
                    ),
                ),
        )
        .nest(
            "/forms",
            forms_inbound::axum_router::forms_router(state.forms_state.clone()),
        )
        .nest(
            "/collab_surfaces",
            collab_surface_inbound::axum_router::collab_surface_router(
                state.collab_surface_state.clone(),
            ),
        )
        .nest(
            "/foreign_entity",
            foreign_entity_inbound::axum_router::foreign_entity_router(
                state.foreign_entity_state.clone(),
            ),
        )
        .nest(
            "/github_pull_requests",
            github_pull_requests_inbound::axum_router::github_pull_requests_router(
                state.github_pull_request_state.clone(),
            )
            .merge(
                github_pull_requests_inbound::changes_router::github_pull_request_changes_router(
                    state.github_pull_request_changes_state.clone(),
                ),
            )
            .merge(
                github_pull_requests_inbound::images_router::github_pull_request_images_router(
                    state.github_pull_request_images_state.clone(),
                ),
            ),
        )
        .nest(
            "/call",
            call_inbound::axum_router::call_router(state.call_state.clone()),
        )
        .nest(
            "/webhook",
            webhook_inbound::axum_router::webhook_router(state.webhook_state.clone()),
        )
        .nest(
            "/crm",
            crm_inbound::axum_router::crm_router(state.crm_state.clone())
                .nest(
                    "/pipelines",
                    crm_inbound::pipelines::router(state.pipeline_state.clone()),
                )
                .merge(crm_inbound::pipeline_workflows::router(
                    state.pipeline_workflow_state.clone(),
                ))
                .merge(crm_inbound::record_merge::router(state.merge_state.clone()))
                .merge(crm_inbound::mailbox_removal::router(
                    state.removal_state.clone(),
                )),
        )
        .merge(
            bots_inbound::channel_webhook_router::channel_bot_webhook_router(
                state.channel_bot_webhook_state.clone(),
            ),
        )
        .nest(
            "/internal",
            internal::router(state.clone())
                .nest("/notifications", notification::router())
                .nest(
                    "/github",
                    github_inbound::pull_request_index_router::pull_request_index_router(
                        state.github_pull_request_index_state.clone(),
                    ),
                )
                .nest(
                    "/search",
                    hide_sign_in_emails_from_programs(
                        search_service_inbound::api::router().with_state(SearchHandlerState::<
                            DssSearchAdapters,
                        >::from_ref(
                            &state
                        )),
                        &state,
                    ),
                )
                .nest(
                    "/sync_service",
                    document_sync_inbound::axum_router::sync_service_router(
                        document_sync_inbound::axum_router::SyncServiceRouterState {
                            service: state.sync_service_client.clone(),
                            authorization_state: state.authorization_state.clone(),
                        },
                    ),
                )
                .layer(ServiceBuilder::new().layer(axum::middleware::from_fn(
                    rox_middleware::connection_drop_prevention_handler,
                ))),
        )
        .nest("/recents", recents::router())
        .nest("/saved_views", saved_views::router())
        .nest("/task_templates", task_templates::router())
        .nest("/project_templates", project_templates::router())
        .nest(
            "/passwords",
            passwords_inbound::router::router(state.passwords_state.clone()).merge(
                passwords_inbound::agent_router::review_router(state.passwords_agent_state.clone()),
            ),
        )
        .nest(
            "/passwords/agent",
            passwords_inbound::agent_router::agent_router(state.passwords_agent_state.clone()),
        )
        .nest(
            "/agent-approvals/agent",
            agent_approvals_inbound::router::agent_router(state.agent_approvals_state.clone()),
        )
        .nest(
            "/agent-requests/approvals",
            agent_approvals_inbound::router::card_router(state.agent_approvals_state.clone()),
        )
        .nest(
            "/agent-object-access/agent",
            agent_object_access_inbound::router::agent_router(
                state.agent_object_access_state.clone(),
            ),
        )
        .nest(
            "/agent-requests/object-access",
            agent_object_access_inbound::router::owner_router(
                state.agent_object_access_state.clone(),
            ),
        )
        .nest(
            "/extensions",
            extensions::inbound::http::router::router(state.extensions_state.clone()).merge(
                crate::extensions_runtime::router(state.extensions_runtime_state.clone()),
            ),
        )
        .nest(
            "/extensions/curator",
            extensions::inbound::http::curator_queue::curator_queue_router(
                state.extensions_curator_queue_state.clone(),
            ),
        )
        .nest(
            "/extensions/dictation",
            extensions::inbound::http::dictation::dictation_router(
                state.extensions_dictation_state.clone(),
            ),
        )
        .layer(axum::middleware::from_fn_with_state(
            (
                state.clone(),
                middleware::crm_access::SignalCache::default(),
            ),
            middleware::crm_access::handler,
        ))
        .with_state(state);
    let dss_router = Router::new()
        .nest("/{version}", internal_router.clone())
        .merge(internal_router)
        .merge(webhook_router)
        .merge(internal_call_router)
        .merge(health::router());

    Router::new()
        .merge(dss_router.clone())
        .nest("/dss", dss_router)
}
