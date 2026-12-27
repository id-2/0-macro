use std::{future::Future, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use axum::Router;
use bots_outbound::browser_sessions::{AnswersAndBrowsers, PgBrowserSessions};
use bots_outbound::pg_bots_repo::PgBotsRepo;
use chrono::Utc;
use connection_gateway_client::client::ConnectionGatewayClient;
use entity_access_core::service::EntityAccessServiceImpl;
use entity_access_outbound::PgAccessRepository;
use entity_registry_core::OwnerGrantPolicy;
use entity_registry_db_utils::OwnedEntityRegistrar;
use github_outbound::pg_installation_claims::PgGithubInstallationClaims;
use jev_classifier_core::JevClassifier;
use rox_auth::middleware::decode_jwt::JwtValidationArgs;
use rox_user_id::user_id::RoxUserIdStr;
use service_urls::{ConnectionGatewayUrl, LexicalServiceUrl};
use {
    integrations_core::service::ConnectionManagementService,
    integrations_core::service::McpConnectionsService,
};
use {
    rox_authorization_core::models::InternalAuthConfig,
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::PgUserApiKeyAuthorizationRepo,
    rox_authorization_outbound::PgUserApiKeyAuthorizer,
    rox_authorization_outbound::RoxAuthJwtValidator,
};
mod bot_limit_notices;
pub mod config;
mod initiative;
mod missing_apps;
mod readers;
mod release_notice;
pub mod in_process;
mod routine_analytics;
mod routine_drafting;
mod routine_run_notifications;
pub mod routine_suggestions;
mod run_results;
mod task_dates;
mod waiting_runs;
use config::Config;
use scheduled_action_core::bot_limits::{BotLimitGate, BotLimitKeeper};
use scheduled_action_core::code_upgrade;
use scheduled_action_core::drafts::finding::DraftFinding;
use scheduled_action_core::drafts::jobs::DraftJobs;
use scheduled_action_core::dry_run::{DryRuns, RecordedEvents};
use scheduled_action_core::event_rollout::FlaggedEventRoutines;
use scheduled_action_core::initiative::{InitiativeSettings, Initiatives};
use scheduled_action_core::models::CreatedItem;
use scheduled_action_core::ports::DraftModel;
use scheduled_action_core::program_runner::ProgramRunner;
use scheduled_action_core::run_lifecycle::RunLog;
use scheduled_action_core::run_stops::RunStops;
use scheduled_action_core::service::ScheduledActionServiceImpl;
use scheduled_action_core::target_runner::{SessionContinuations, TargetRunner};
use scheduled_action_core::target_validation::TargetValidation;
use scheduled_action_core::task_plan::TaskPlans;
use scheduled_action_core::templates::RoutineTemplateServiceImpl;
use scheduled_action_core::usage::RoutineUsageServiceImpl;
use scheduled_action_core::waiting_runs::SessionReplies;
use scheduled_action_inbound::bot_limit_router::{BotLimitRouterState, bot_limit_router};
use scheduled_action_inbound::event_run_worker::run_event_worker;
use scheduled_action_inbound::initiative_router::{InitiativeRouterState, initiative_router};
use scheduled_action_inbound::kafka_consumer::run_scheduled_action_event_consumer;
use scheduled_action_inbound::swagger::ApiDoc;
use scheduled_action_inbound::task_dates::RoutineTaskDates;
use scheduled_action_inbound::usage_router::{RoutineUsageRouterState, routine_usage_router};
use scheduled_action_outbound::conn_gateway_live_updates::ConnGatewayLiveUpdates;
use scheduled_action_outbound::email_owner_inboxes::EmailOwnerInboxes;
use scheduled_action_outbound::event_access::EventAccessAdapter;
use scheduled_action_outbound::event_content::EventContentAdapter;
use scheduled_action_outbound::inprocess_executor::InProcessExecutor;
use scheduled_action_outbound::knob_entities::KnobEntityAccess;
use scheduled_action_outbound::pg_bot_routines::PgBotRoutines;
use scheduled_action_outbound::pg_bot_run_ledger::{PgBotRunLedger, listen_for_limit_changes};
use scheduled_action_outbound::pg_code_upgrades::PgCodeUpgrades;
use scheduled_action_outbound::pg_draft_hand_backs::PgDraftHandBacks;
use scheduled_action_outbound::pg_event_run_repo::PgEventRunRepo;
use scheduled_action_outbound::pg_inbox_delegates::PgInboxDelegates;
use scheduled_action_outbound::pg_initiatives::PgInitiatives;
use scheduled_action_outbound::pg_payer_resolver::PgPayerResolver;
use scheduled_action_outbound::pg_routine_template_repo::PgRoutineTemplateRepo;
use scheduled_action_outbound::pg_routine_usage::PgRoutineUsage;
use scheduled_action_outbound::pg_run_log::PgRunLog;
use scheduled_action_outbound::pg_scheduled_action_repo::PgScheduledActionRepo;
use scheduled_action_outbound::pg_sponsored_runs::PgSponsoredRuns;
use scheduled_action_outbound::pg_sponsorship_repo::PgSponsorshipRepo;
use scheduled_action_outbound::pg_suggestion_repo::PgSuggestionRepo as PgRoutineSuggestionRepo;
use scheduled_action_outbound::pg_waiting_runs::PgWaitingRuns;
use scheduled_action_outbound::routine_plans::EntitlementRoutinePlans;
use suggestion_generation_core::audience::PaidAudience;
use suggestion_generation_core::model::GenerationAgent;
use suggestion_generation_core::service::GenerationService;
use suggestion_generation_outbound::pg_generation_repo::PgGenerationRepo;
use suggestions_core::resolution::SuggestionResolution;
use suggestions_core::service::SuggestionService;
use suggestions_inbound::kafka_consumer::run_suggestion_resolution_consumer;
use suggestions_inbound::run_consumer::run_suggestion_runs_consumer;
use suggestions_outbound::email_drafts::EmailSuggestionDrafts;
use suggestions_outbound::pg_suggestion_repo::PgSuggestionRepo;
use suggestions_outbound::reply_waits::ItemReplyWaits;
use suggestions_outbound::suggestion_access::EntitySuggestionAccess;
use task_date_firings_core::schedule::DateSchedule;
use task_date_firings_core::sweep::FiringSweep;
use task_date_firings_inbound::kafka_consumer::run_task_date_consumer;
use task_date_firings_inbound::sweeper::run_task_date_sweeper;
use task_date_firings_outbound::pg_firing_repo::PgFiringRepo;
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use {scheduled_action_core::drafts::DraftAgent, scheduled_action_core::drafts::RoutineDrafts};
use {
    scheduled_action_core::event_runs::EventIngestion, scheduled_action_core::event_runs::PageSize,
    scheduled_action_core::event_runs::admission::EventAdmissionService,
    scheduled_action_core::event_runs::condition::ConditionGate,
    scheduled_action_core::event_runs::dispatch::EventDispatchService,
};
use {
    scheduled_action_core::ports::DraftHandBacks, scheduled_action_core::ports::DraftJobStore,
    scheduled_action_core::ports::KnobEntities, scheduled_action_core::ports::KnownPeople,
    scheduled_action_core::ports::LiveItems, scheduled_action_core::ports::RequestSessions,
    scheduled_action_core::ports::ScheduledActionDispatcher,
    scheduled_action_core::ports::SessionCreations,
};
use {
    scheduled_action_core::ports::FinishedRoutineRun,
    scheduled_action_core::ports::RoutineRunObserver, scheduled_action_core::ports::RunEnd,
    scheduled_action_core::ports::WaitingRoutineRun,
};
use {
    scheduled_action_core::suggestions::RoutineBriefing,
    scheduled_action_core::suggestions::RoutineSuggestionService,
    scheduled_action_core::suggestions::StoredSuggestionOrigins,
};
use {
    scheduled_action_inbound::axum_router::ScheduledActionRouterState,
    scheduled_action_inbound::axum_router::scheduled_action_router,
};
use {
    scheduled_action_inbound::draft_job_router::RoutineDraftJobRouterState,
    scheduled_action_inbound::draft_job_router::routine_draft_job_router,
};
use {
    scheduled_action_inbound::draft_router::RoutineDraftRouterState,
    scheduled_action_inbound::draft_router::routine_draft_router,
    scheduled_action_inbound::task_plan_router::TaskPlanRouterState,
    scheduled_action_inbound::task_plan_router::task_plan_router,
};
use {
    scheduled_action_inbound::suggestion_router::RoutineSuggestionRouterState,
    scheduled_action_inbound::suggestion_router::routine_suggestion_router,
};
use {
    scheduled_action_inbound::template_router::RoutineTemplateRouterState,
    scheduled_action_inbound::template_router::routine_template_router,
};
use {
    scheduled_action_outbound::pg_polling_dispatcher::PgPollingDispatcher,
    scheduled_action_outbound::pg_polling_dispatcher::PgPollingDispatcherLifecycle,
};
use {
    scheduled_action_outbound::pg_run_stops::PgStopRelay,
    scheduled_action_outbound::pg_run_stops::listen_for_stops,
};
use {
    suggestion_generation_inbound::router::GenerationRouterState,
    suggestion_generation_inbound::router::generation_router,
};
use {
    suggestions_inbound::router::SuggestionRouterState,
    suggestions_inbound::router::suggestion_router,
};

#[cfg(test)]
mod test;

// ECS stopTimeout is ten seconds. One shared budget includes HTTP, all
// dispatch/execution bookkeeping, leaving two seconds.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(8);
const CONSUMER_RESTART_DELAY: Duration = Duration::from_secs(5);
// Keep event agent work well below the shared pool's connection limit, leaving
// headroom for HTTP/cron and tool calls (not a per-tool connection reservation).
const EVENT_CONCURRENCY: u16 = 2;
const ADMISSION_PAGE_SIZE: u16 = 100;
const GATEWAY_PATH_PREFIX: &str = "/scheduled-action";
/// How often drafts a stopped process left behind are cleaned up.
const DRAFT_SWEEP_INTERVAL: Duration = Duration::from_secs(60);
/// How often expired sponsorship holds are forfeited so they stop counting
/// toward the payer's ceiling.
const HOLD_SWEEP_INTERVAL: Duration = Duration::from_secs(60);
/// Holds forfeited per sweep, so one worker's pass stays bounded.
const HOLD_SWEEP_LIMIT: i64 = 100;
/// How often owners whose bots' automations a limit stopped are checked, so
/// they resume within a minute of midnight UTC.
const BOT_LIMIT_SWEEP_INTERVAL: Duration = Duration::from_secs(60);
/// How often bots' automations that wait for an app are checked, for how long
/// one stays stopped after its owner connected it.
const MISSING_APP_SWEEP_INTERVAL: Duration = Duration::from_secs(60);
/// How often routines saved without their personal bot are looked for: the
/// release this one replaces saves them so while both run.
const UNBOUND_SWEEP_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// How often the generation sweep marks generations whose process died
/// interrupted and deletes the sessions left behind.
const GENERATION_SWEEP_INTERVAL: Duration = Duration::from_secs(60);
/// How often unsettled background runs of suggestions are checked, for the
/// session events a run missed and the runs over their time.
const SUGGESTION_RUN_RECONCILE_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// How often people in their night are checked for a nightly generation.
const NIGHTLY_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// What a session's programs created, from the activity recorded for its
/// code-mode invocations.
struct ActivityCreations(activity_outbound::pg_activity_repo::PgActivityRepo);

/// Activity rows read per page; a session creates a handful of items.
const SESSION_ACTIVITY_PAGE: u32 = 100;
/// Pages of a session's activity read at most.
const SESSION_ACTIVITY_PAGES: usize = 10;

#[async_trait::async_trait]
impl SessionCreations for ActivityCreations {
    /// Each item the session created, once, newest first.
    async fn created_by(&self, session: uuid::Uuid) -> Result<Vec<CreatedItem>> {
        use activity_core::ports::AgentActivityReads as _;
        use {activity_core::models::Action, activity_core::models::RecordedAction};
        let limit = std::num::NonZeroU32::new(SESSION_ACTIVITY_PAGE).context("page size")?;
        let mut created = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut cursor = None;
        for _ in 0..SESSION_ACTIVITY_PAGES {
            let page = self
                .0
                .agent_activity(session, None, cursor, limit)
                .await
                .map_err(|error| anyhow::anyhow!("could not read a session's activity: {error}"))?;
            for record in page.records {
                if !matches!(record.action, RecordedAction::Known(Action::Created)) {
                    continue;
                }
                let item = CreatedItem {
                    entity_type: record.entity_type,
                    entity_id: record.entity_id,
                };
                if seen.insert(item.clone()) {
                    created.push(item);
                }
            }
            match page.next {
                Some(next) => cursor = Some(next),
                None => return Ok(created),
            }
        }
        tracing::warn!(
            agent.session.id = %session,
            pages = SESSION_ACTIVITY_PAGES,
            "session activity read only in part"
        );
        Ok(created)
    }
}

/// The agent session behind a code-mode request, from the invocation its
/// credential names.
struct CorrelationSessions(agent_correlation_outbound::PgCorrelationRepository);

#[async_trait::async_trait]
impl RequestSessions for CorrelationSessions {
    async fn session_of(&self, correlation: uuid::Uuid) -> Result<Option<uuid::Uuid>> {
        use agent_correlation_core::CorrelationRepository as _;
        Ok(self
            .0
            .find(correlation)
            .await
            .map_err(|error| anyhow::anyhow!("could not read a code-mode invocation: {error}"))?
            .map(|correlation| correlation.session_id))
    }
}

/// Leaves out the successful runs of quiet routines: their owner still hears
/// of every failure and of a routine that stopped.
struct QuietSuccesses<Observer>(Observer);

impl<Observer: RoutineRunObserver> RoutineRunObserver for QuietSuccesses<Observer> {
    fn run_finished(&self, run: FinishedRoutineRun) {
        self.0.run_finished(run);
    }

    fn quiet_run_finished(&self, run: FinishedRoutineRun) {
        if run.end != RunEnd::Succeeded {
            self.0.run_finished(run);
        }
    }

    fn run_waits(&self, run: WaitingRoutineRun) {
        self.0.run_waits(run);
    }

    fn stopped_after_failures(&self, run: FinishedRoutineRun, error: String) {
        self.0.stopped_after_failures(run, error);
    }
}

/// Paid plans, as AI billing sees them: a paid seat or an enterprise team.
pub(crate) struct EntitlementPlans(
    pub(crate)  ai_billing_outbound::composition::PgEntitlementSource<
        teams_outbound::team_repo::TeamRepositoryImpl,
    >,
);

impl EntitlementPlans {
    async fn is_paid(
        &self,
        user: &rox_user_id::user_id::RoxUserIdStr<'static>,
    ) -> Result<bool, rootcause::Report> {
        use ai_billing_core::EntitlementSource as _;
        let entitlement = self
            .0
            .entitlement(user)
            .await
            .map_err(|error| rootcause::report!("{error:?}"))?;
        Ok(entitlement.unlimited || entitlement.tier.is_paid())
    }
}

#[async_trait::async_trait]
impl email_reply_writer_core::PaidPlans for EntitlementPlans {
    async fn paid(
        &self,
        user: &rox_user_id::user_id::RoxUserIdStr<'static>,
    ) -> Result<bool, rootcause::Report> {
        self.is_paid(user).await
    }
}

#[async_trait::async_trait]
impl suggestion_generation_core::ports::Plans for EntitlementPlans {
    async fn paid(
        &self,
        user: &rox_user_id::user_id::RoxUserIdStr<'static>,
    ) -> Result<bool, rootcause::Report> {
        self.is_paid(user).await
    }
}

#[async_trait::async_trait]
impl suggestions_core::ports::RequestSessions for CorrelationSessions {
    async fn session_of(
        &self,
        correlation: uuid::Uuid,
    ) -> Result<Option<uuid::Uuid>, rootcause::Report> {
        RequestSessions::session_of(self, correlation)
            .await
            .map_err(|error| rootcause::report!("{error:?}"))
    }
}

/// Agent sessions as the session store has them, to tell a generation session
/// that is gone from one that couldn't be deleted.
struct StoredAgentSessions<Stored>(Stored);

#[async_trait::async_trait]
impl<Stored> suggestion_generation_core::ports::StoredSessions for StoredAgentSessions<Stored>
where
    Stored: agent_session_core::ports::AgentSessionRepo,
{
    async fn exists(
        &self,
        session: agent_session_core::model::AgentSessionId,
    ) -> Result<bool, rootcause::Report> {
        self.0
            .find(session)
            .await
            .map(|found| found.is_some())
            .map_err(|error| rootcause::report!("{error:?}"))
    }
}

/// Paid draft-finding model calls gated on a live eligible payer (R24-R26).
/// A draft is manual work for its owner, so the gate is payer eligibility
/// plus a readable membership generation — not a sponsorship object, which
/// only scheduled actions carry. It runs before queue start (`admit`) and
/// before each paid model call (`complete`), and fails closed: an ineligible
/// payer or an unreadable generation refuses before any model call.
pub(crate) struct SponsoredDraftModel {
    inner: routine_drafting::RouterDraftModels,
    payer: Arc<PgPayerResolver>,
}

impl SponsoredDraftModel {
    pub(crate) fn new(
        inner: routine_drafting::RouterDraftModels,
        payer: Arc<PgPayerResolver>,
    ) -> Self {
        Self { inner, payer }
    }

    async fn check(
        &self,
        owner: &RoxUserIdStr<'static>,
    ) -> Result<(), ai_billing_core::AiAdmissionError> {
        use ai_billing_core::{AiAdmissionError, DenyReason};
        let context = self
            .payer
            .payer_context(owner, None, None)
            .await
            .map_err(|_| AiAdmissionError::Unavailable)?;
        if !context.payer_eligible {
            return Err(AiAdmissionError::Denied(DenyReason::AllowanceExhausted));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl scheduled_action_core::ports::DraftModel for SponsoredDraftModel {
    async fn admit(
        &self,
        owner: &RoxUserIdStr<'static>,
    ) -> Result<(), ai_billing_core::AiAdmissionError> {
        self.check(owner).await?;
        self.inner.admit(owner).await
    }

    async fn complete(
        &self,
        owner: &RoxUserIdStr<'static>,
        call: scheduled_action_core::drafts::finding::DraftCall<'_>,
    ) -> Result<String, scheduled_action_core::drafts::finding::DraftCallError> {
        use rootcause::compat::IntoRootcause as _;
        use scheduled_action_core::drafts::finding::DraftCallError;
        self.check(owner).await.map_err(|error| {
            DraftCallError(anyhow::anyhow!("draft payer ineligible: {error:?}").into_rootcause())
        })?;
        self.inner.complete(owner, call).await
    }
}

/// Nightly-generation model calls gated on the generation owner's live team
/// membership (R26). The call itself is `NonBillable` — recorded, never
/// billed — so no sponsorship consent applies; but a generation for someone
/// whose membership drifted (or whose payer is gone) must not start. Lookup
/// failures fail open with a warning here (nothing is billed), while an
/// explicitly ineligible payer fails closed.
pub(crate) struct SponsoredWorkModel {
    inner: routine_suggestions::RouterWorkModel,
    payer: Arc<PgPayerResolver>,
}

impl SponsoredWorkModel {
    pub(crate) fn new(
        inner: routine_suggestions::RouterWorkModel,
        payer: Arc<PgPayerResolver>,
    ) -> Self {
        Self { inner, payer }
    }
}

#[async_trait::async_trait]
impl scheduled_action_core::suggestions::ports::WorkModel for SponsoredWorkModel {
    async fn complete(
        &self,
        user: &RoxUserIdStr<'static>,
        session: uuid::Uuid,
        model: &str,
        prompt: String,
        schema: serde_json::Value,
    ) -> Result<serde_json::Value> {
        match self.payer.payer_context(user, None, None).await {
            Ok(context) if !context.payer_eligible => {
                anyhow::bail!("generation payer is ineligible")
            }
            Ok(_) => {
                self.inner
                    .complete(user, session, model, prompt, schema)
                    .await
            }
            Err(error) => {
                tracing::warn!(error = ?error, "generation payer unreadable; proceeding unbilled");
                self.inner
                    .complete(user, session, model, prompt, schema)
                    .await
            }
        }
    }
}

/// Background runs of suggestions: hidden sessions of the person's, with the full
/// toolset, billed as their agent usage. The in-process agent takes no
/// permission prompts; the run's prompt says what, if anything, it sends.
struct SuggestionRunSessions<Sessions, Stored> {
    sessions: Arc<Sessions>,
    creations: ActivityCreations,
    /// The stored sessions, to tell a missing session from one that can't
    /// be read.
    stored: Stored,
    /// Live payer check before queue start: payer eligibility plus the
    /// current membership generation (R26). Suggestion runs are
    /// user-accepted (manual, R24) — the acceptance is the consent — so no
    /// sponsorship object applies, but a run for an ineligible payer never
    /// starts.
    payer: Option<Arc<PgPayerResolver>>,
}

impl<Sessions, Stored> SuggestionRunSessions<Sessions, Stored> {
    pub(crate) fn with_payer(mut self, payer: Arc<PgPayerResolver>) -> Self {
        self.payer = Some(payer);
        self
    }
}

impl<Sessions, Stored> SuggestionRunSessions<Sessions, Stored> {
    fn action(
        run: &suggestions_core::model::StoredRun,
    ) -> agent_session_core::routines::RoutineSessionAction {
        agent_session_core::routines::RoutineSessionAction {
            owner: run.user.clone(),
            bot_id: bot_id::BotId::new_from_uuid(run.agent),
            session_id: agent_session_core::model::AgentSessionId::new_from_uuid(run.session),
            action_id: agent_runtime_protocol_core::action::AgentActionId::from_uuid(run.action),
        }
    }
}

#[async_trait::async_trait]
impl<Sessions, Stored> suggestions_core::ports::RunSessions
    for SuggestionRunSessions<Sessions, Stored>
where
    Sessions: agent_session_core::routines::RoutineSessions,
    Stored: agent_session_core::ports::AgentSessionRepo,
{
    async fn start(
        &self,
        run: &suggestions_core::model::StoredRun,
        prompt: &str,
    ) -> Result<(), suggestions_core::model::RunStartError> {
        use suggestions_core::model::RunStartError;
        use {
            agent_session_core::routines::PrepareRoutineSession,
            agent_session_core::routines::PromptRoutineSession,
            agent_session_core::routines::RoutineSessionError,
            agent_session_core::routines::RoutineSessions as _,
            agent_session_core::routines::ValidateRoutineSession,
        };
        let action = Self::action(run);
        // R24/R26: the run's user is the initiator — a person accepting
        // their suggestion into their own hidden session — never a
        // creator/owner fallback. Refuse before queue start when the live
        // payer is ineligible; the harness then admits the prompt itself
        // under the same initiator identity.
        if let Some(payer) = &self.payer {
            let context = payer
                .payer_context(&run.user, None, None)
                .await
                .map_err(|error| RunStartError::NotStarted(rootcause::report!("{error:?}")))?;
            if !context.payer_eligible {
                return Err(RunStartError::NotStarted(rootcause::report!(
                    "suggestion payer is ineligible"
                )));
            }
        }
        self.sessions
            .prepare(PrepareRoutineSession {
                parent_session_id: None,
                reasoning_effort: None,
                selection: ValidateRoutineSession {
                    owner: action.owner.clone(),
                    bot_id: action.bot_id,
                    model: None,
                    mcp_servers: Vec::new(),
                },
                session_id: action.session_id,
                // The person's own session, hidden: the suggestion's card shows it.
                source: agent_session_core::model::SessionSource::User,
                visibility: agent_session_core::model::SessionVisibility::Hidden,
                origin: trigger_context::TriggerOrigin::Requested {
                    by: action.owner.clone(),
                },
                billing: agent_session_core::model::SessionBilling::Billable,
                instructions: None,
            })
            .await
            .map_err(|error| RunStartError::NotStarted(rootcause::report!("{error:?}")))?;
        match self
            .sessions
            .prompt(PromptRoutineSession {
                action: action.clone(),
                prompt: prompt.to_owned(),
                context: None,
                withhold_content: false,
                sponsorship_binding: None,
            })
            .await
        {
            Ok(_) => Ok(()),
            // It may be running: never prompt it again.
            Err(RoutineSessionError::PromptDeliveryUnknown) => Err(RunStartError::Uncertain(
                rootcause::report!("{:?}", RoutineSessionError::PromptDeliveryUnknown),
            )),
            // Refused outright: nothing runs once the session is gone.
            Err(error) => match self.sessions.delete(action).await {
                Ok(()) => Err(RunStartError::NotStarted(rootcause::report!("{error:?}"))),
                Err(delete) => Err(RunStartError::Uncertain(rootcause::report!(
                    "prompt refused ({error:?}); its session wasn't deleted ({delete:?})"
                ))),
            },
        }
    }

    async fn state(
        &self,
        run: &suggestions_core::model::StoredRun,
    ) -> Result<suggestions_core::model::SessionState, suggestions_core::model::SessionReadError>
    {
        use {
            agent_session_core::routines::RoutineActionStatus,
            agent_session_core::routines::RoutinePendingReason,
            agent_session_core::routines::RoutineSessions as _,
        };
        use {suggestions_core::model::SessionReadError, suggestions_core::model::SessionState};
        let status = match self.sessions.status(Self::action(run)).await {
            Ok(status) => status,
            // A failed read says nothing about whether the session exists:
            // only the stored sessions do.
            Err(error) => {
                let id = agent_session_core::model::AgentSessionId::new_from_uuid(run.session);
                return Err(match self.stored.find(id).await {
                    Ok(None) => SessionReadError::Missing,
                    Ok(Some(_)) => SessionReadError::Unreadable(rootcause::report!("{error:?}")),
                    Err(lookup) => SessionReadError::Unreadable(rootcause::report!(
                        "{error:?}; looking the session up failed too: {lookup:?}"
                    )),
                });
            }
        };
        Ok(match status {
            RoutineActionStatus::Succeeded => SessionState::Finished,
            RoutineActionStatus::Failed(_) => SessionState::Failed,
            RoutineActionStatus::Pending(RoutinePendingReason::Permission) => {
                SessionState::NeedsApproval
            }
            RoutineActionStatus::Pending(RoutinePendingReason::Elicitation) => {
                SessionState::NeedsInput
            }
            RoutineActionStatus::Pending(RoutinePendingReason::AwaitingPrompt) => {
                SessionState::AwaitingPrompt
            }
            RoutineActionStatus::Pending(RoutinePendingReason::Running) => SessionState::Running,
            RoutineActionStatus::Pending(RoutinePendingReason::Disconnected) => {
                SessionState::Disconnected
            }
        })
    }

    async fn stop(
        &self,
        run: &suggestions_core::model::StoredRun,
    ) -> Result<(), rootcause::Report> {
        use agent_session_core::routines::RoutineSessions as _;
        self.sessions
            .cancel(Self::action(run))
            .await
            .map_err(|error| rootcause::report!("{error:?}"))
    }

    async fn delete(
        &self,
        run: &suggestions_core::model::StoredRun,
    ) -> Result<(), rootcause::Report> {
        use agent_session_core::routines::RoutineSessions as _;
        self.sessions
            .delete(Self::action(run))
            .await
            .map_err(|error| rootcause::report!("{error:?}"))
    }

    async fn produced(
        &self,
        run: &suggestions_core::model::StoredRun,
    ) -> Result<Vec<suggestions_core::model::Target>, rootcause::Report> {
        let created = self
            .creations
            .created_by(run.session)
            .await
            .map_err(|error| rootcause::report!("{error:?}"))?;
        Ok(created
            .into_iter()
            .map(|item| suggestions_core::model::Target {
                entity_type: item.entity_type,
                entity_id: item.entity_id,
                part_id: None,
            })
            .collect())
    }
}

/// A routine suggestion's card, through the routine suggestions service: it
/// is dismissed by dismissing its routine suggestion, which dismisses both
/// together, and reads as its drafted routine.
struct RoutineCards<S>(Arc<S>);

#[async_trait::async_trait]
impl<S> suggestions_core::ports::RoutineSuggestions for RoutineCards<S>
where
    S: scheduled_action_core::suggestions::ports::RoutineSuggestionApi,
{
    async fn dismiss_suggestion(
        &self,
        user: &rox_user_id::user_id::RoxUserIdStr<'static>,
        suggestion: uuid::Uuid,
    ) -> Result<bool, rootcause::Report> {
        match self.0.dismiss(user, suggestion).await {
            Ok(()) => Ok(true),
            Err(error)
                if matches!(
                    error.downcast_ref::<scheduled_action_core::models::ActionPolicyError>(),
                    Some(scheduled_action_core::models::ActionPolicyError::NotFound)
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(rootcause::report!("{error:?}")),
        }
    }

    async fn texts(
        &self,
        user: &rox_user_id::user_id::RoxUserIdStr<'static>,
        suggestions: &[uuid::Uuid],
        timezone: chrono_tz::Tz,
    ) -> Result<Vec<(uuid::Uuid, suggestions_core::model::RoutineText)>, rootcause::Report> {
        self.0
            .texts(user, suggestions, timezone)
            .await
            .map_err(|error| rootcause::report!("{error:?}"))
    }
}

/// People an entity knob may name: Macro users, as notifications find them.
struct RoutinePeople(notification_outbound::user_existence_checker::DbUserExistenceChecker);

impl KnownPeople for RoutinePeople {
    async fn exists(&self, user: &RoxUserIdStr<'_>) -> Result<bool, rootcause::Report> {
        use notification_core::models::email_notification_digest::ports::UserExistenceChecker as _;
        self.0.user_exists(user.clone()).await
    }
}

/// Whether an item an entity knob names is out of the trash, and a task
/// still a task, from the domains that own each kind.
struct RoutineLiveItems {
    documents: documents_outbound::pg_document_repo::PgDocumentRepo<PgBotsRepo>,
    projects: folder_outbound::pg_project_repo::PgProjectRepo<PgBotsRepo>,
    chats: ai_chat_outbound::postgres::PgChatRepo<PgBotsRepo>,
}

impl LiveItems for RoutineLiveItems {
    async fn live(&self, item: &routine_program::EntityValue) -> Result<bool, rootcause::Report> {
        use ai_chat_core::ports::ChatRepo as _;
        use documents_core::ports::DocumentRepo as _;
        use folder_core::ports::ProjectRepo as _;
        use routine_program::EntityKind;
        let id = item.id.as_str();
        match item.kind {
            EntityKind::Document | EntityKind::Task => {
                match self.documents.get_basic_document(id).await {
                    Ok(document) => Ok(document.deleted_at.is_none()
                        && (item.kind != EntityKind::Task
                            || document.sub_type
                                == Some(document_sub_type::DocumentSubType::Task))),
                    Err(sqlx::Error::RowNotFound) => Ok(false),
                    Err(error) => Err(live_check_error(&error)),
                }
            }
            EntityKind::Project => match self.projects.get_basic_project(id).await {
                Ok(project) => Ok(project.is_some_and(|project| project.deleted_at.is_none())),
                Err(error) => Err(live_check_error(&error)),
            },
            EntityKind::Chat => match self.chats.get_metadata(id).await {
                Ok(chat) => Ok(chat.deleted_at.is_none()),
                Err(ai_chat_core::models::ChatErr::NotFound) => Ok(false),
                Err(error) => Err(live_check_error(&error)),
            },
            // Deleted outright: the access check already found it gone.
            EntityKind::Channel
            | EntityKind::Database
            | EntityKind::User
            | EntityKind::EmailThread
            | EntityKind::CrmCompany
            | EntityKind::CrmContact
            | EntityKind::Initiative => Ok(true),
        }
    }
}

/// A failed lookup's error for its report, which `routine.unusable_knobs`
/// records on its span. A stored owner that doesn't parse is left out:
/// [`model_owner::OwnerParseError`] carries the raw principal, an email for a
/// person.
fn live_check_error(error: &(dyn std::error::Error + 'static)) -> rootcause::Report {
    let mut cause = Some(error);
    while let Some(current) = cause {
        if current.is::<model_owner::OwnerParseError>() {
            return rootcause::report!("the item's stored owner doesn't parse");
        }
        cause = current.source();
    }
    rootcause::report!("{error:?}")
}

/// Scheduling routes and workers owned by the harness process.
pub struct SchedulingRuntime {
    pub router: Router,
    /// Shared sponsorship gate, also used by the gateway to reserve holds.
    pub sponsorship: Arc<dyn scheduled_action_core::sponsorship::ScheduledSponsorshipGate>,
    /// Signs and verifies sponsored routine steps' payer bindings; the
    /// gateway verifies with the same key the runner mints with.
    pub binding_signer: scheduled_action_core::sponsorship::BindingSigner,
    /// Open sponsored runs, which the gateway checks every binding against.
    pub sponsored_runs: Arc<dyn scheduled_action_core::sponsorship::SponsoredRuns>,
    waiting_runs: waiting_runs::Pass,
    initiatives: initiative::Compose,
    result_chats: Arc<std::sync::OnceLock<Arc<dyn run_results::ResultChats>>>,
    ready: tokio::sync::watch::Receiver<bool>,
    /// In-process routine CRUD adapter shared by harness tools, public MCP,
    /// and cognition routes without loopback HTTP.
    pub routine_service: Arc<dyn routines_core::RoutineService>,
    lifecycle: ServiceLifecycle,
}

impl SchedulingRuntime {
    /// Go on with bots' runs once their owners answer what they asked, telling
    /// their sessions through `controls`, and close those nobody answers.
    /// Without it they wait until their routines' slots lapse.
    pub fn go_on_with_waiting_runs(
        &self,
        controls: impl agent_session_core::ports::AgentSessionNotificationRecipient,
    ) {
        let replies: Arc<dyn scheduled_action_core::waiting_runs::SessionReplies> =
            Arc::new(waiting_runs::ControlledSessions(controls));
        let pass = Arc::clone(&self.waiting_runs);
        spawn_ticker(
            &self.lifecycle,
            self.ready.clone(),
            waiting_runs::INTERVAL,
            move || pass(Arc::clone(&replies)),
        );
    }

    /// Let the bots whose owners allow it look around each working morning,
    /// reading with `tools`, and post what they propose, and what their
    /// automations found, in their chats through `messages`. Without it none
    /// does.
    pub fn bring_proposals(
        &self,
        pool: &sqlx::PgPool,
        tools: agent_tools::ToolServiceContext,
        messages: Arc<dyn messages_core::api::MessageCommands>,
    ) -> Result<()> {
        let chats = Arc::new(initiative::DirectChats {
            channels: channels_outbound::pg_channels_repo::PgChannelsRepo::new(pool.clone()),
            messages,
            access: Arc::new(EntityAccessServiceImpl::new(PgAccessRepository::new(
                pool.clone(),
            ))),
        });
        let _ = self.result_chats.set(chats.clone());
        let writer = initiative::ReadingWriter::new(tools)?;
        let initiatives = Arc::new((self.initiatives)(Arc::new(writer), chats));
        let stop = self.lifecycle.stop_workers.clone();
        spawn_ticker(
            &self.lifecycle,
            self.ready.clone(),
            initiative::INTERVAL,
            move || {
                let (initiatives, stop) = (Arc::clone(&initiatives), stop.clone());
                async move {
                    // Its span records a failure; the next pass tries again.
                    let _ = stop
                        .run_until_cancelled(initiatives.run_due(Utc::now()))
                        .await;
                }
            },
        );
        Ok(())
    }

    pub fn stop(&self) {
        self.lifecycle.stop();
    }
    pub async fn shutdown(self) {
        self.lifecycle.stop();
        if tokio::time::timeout(SHUTDOWN_TIMEOUT, self.lifecycle.drain())
            .await
            .is_err()
        {
            tracing::warn!("scheduler shutdown deadline reached");
        }
    }
}

/// Compose routine scheduling and event workers alongside the harness API.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate resource the composition root shares with scheduling; bundling them only moves the list"
)]
pub async fn build<Ingress, S, Sessions>(
    config: Config,
    db: sqlx::PgPool,
    code: Option<crate::routine_code::SdkRoutineCode>,
    ready: tokio::sync::watch::Receiver<bool>,
    notifications: Arc<Ingress>,
    search: Arc<dyn document_storage_rpc::DynSearch>,
    connectors: Arc<S>,
    owner_zones: Arc<dyn crate::routine_code::OwnerTimeZones>,
    sessions: Arc<Sessions>,
    extension_tools: Arc<dyn scheduled_action_core::ports::RoutineExtensionTools>,
    auth_rpc_client: authentication_service_rpc::client::AuthRpcClient,
    email_rpc_client: email_service_rpc::client::EmailRpcClient,
) -> Result<SchedulingRuntime>
where
    Ingress: notification_core::service::NotificationIngress,
    S: McpConnectionsService + ConnectionManagementService,
    Sessions: agent_session_core::routines::RoutineSessions,
{
    let environment = config.environment;
    let lifecycle = ServiceLifecycle::default();
    let generation_ready = ready.clone();

    let secretsmanager_client = secretsmanager_client::SecretsManager::new(
        aws_sdk_secretsmanager::Client::new(&rox_aws_config::get_macro_aws_config().await),
    );
    let conn_gateway_client = Arc::new(ConnectionGatewayClient::new(
        config.internal_api_key.to_string(),
        ConnectionGatewayUrl::new()?.to_string(),
    ));
    let live_updates = Arc::new(ConnGatewayLiveUpdates::new(Arc::clone(
        &conn_gateway_client,
    )));
    let draft_updates = Arc::clone(&live_updates);

    let registrar = OwnedEntityRegistrar::new(OwnerGrantPolicy::new(PgBotsRepo::new(db.clone())));
    let repo = Arc::new(PgScheduledActionRepo::new(db.clone(), registrar.clone()));

    let event_repo = Arc::new(PgEventRunRepo::new(db.clone()));
    let access = Arc::new(EntityAccessServiceImpl::new(PgAccessRepository::new(
        db.clone(),
    )));
    // The items routines' entity knobs name, checked as the owner on save
    // and before each code step that uses one, each item once a run.
    let knob_entities: Arc<dyn KnobEntities> = Arc::new(KnobEntityAccess::new(
        access.as_ref().clone(),
        RoutinePeople(
            notification_outbound::user_existence_checker::DbUserExistenceChecker::new(db.clone()),
        ),
        RoutineLiveItems {
            documents: documents_outbound::pg_document_repo::PgDocumentRepo::new(
                db.clone(),
                registrar.clone(),
            ),
            projects: folder_outbound::pg_project_repo::PgProjectRepo::new(
                db.clone(),
                registrar.clone(),
            ),
            chats: ai_chat_outbound::postgres::PgChatRepo::new(db.clone(), registrar.clone()),
        },
    ));
    let event_access = Arc::new(EventAccessAdapter::new(
        access.as_ref().clone(),
        PgGithubInstallationClaims::new(db.clone()),
    ));
    let inbox_delegates = Arc::new(PgInboxDelegates::new(db.clone()));
    let ai_admission = ai_billing_outbound::composition::pg_admission_service(
        db.clone(),
        teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
        config.enable_ai_usage_enforcement,
        config.ai_pricing(),
        scheduled_action_outbound::pg_sponsorship_repo::pg_routine_consents(
            db.clone(),
            registrar.clone(),
        ),
        agent_session_outbound::pinned_sessions::pg_pinned_sessions(db.clone()),
    );
    let sessions = Arc::new(crate::routine_sessions::BoundedRoutineSessions::new(
        sessions,
    ));
    // Conditions and decisions share one classifier, the only model work this
    // process meters (agent targets are funded by the harness); both are off
    // without a TypeSafe key. Counted usage asks the authentication service to
    // settle the payer, as every other host does.
    let typesafe = config
        .typesafe_api_key
        .value()
        .map(crate::typesafe_jev)
        .transpose()
        .context("invalid TYPESAFE_API_KEY")?;
    let conditions_enabled = typesafe.is_some();
    let classifier = typesafe.map(|provider| {
        Arc::new(JevClassifier::new(
            provider,
            ai_billing_outbound::composition::pg_settling_recorder(
                db.clone(),
                teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
                config.enable_ai_usage_enforcement,
                config.ai_pricing(),
                config.settlement_route(auth_rpc_client.clone()),
            ),
        ))
    });
    // Trigger content is read for templates and the agent's account of the
    // event whether or not there is a classifier.
    let event_content = Arc::new(event_content(
        &db,
        &registrar,
        Arc::clone(&access),
        &config,
    )?);
    // Tool and code steps run in this process, as the owner; agent steps
    // still go through the routine-session operations.
    let code = Arc::new(code);
    let upgrades = Arc::new(PgCodeUpgrades::new(db.clone()));
    // After a release, bring routines' code to the new SDK before their runs
    // need it; a run still upgrades its own code if this hasn't reached it.
    {
        let (code, upgrades, repo) = (Arc::clone(&code), Arc::clone(&upgrades), Arc::clone(&repo));
        let stop = lifecycle.stop_workers.clone();
        let mut ready = ready.clone();
        lifecycle.workers.spawn(async move {
            tokio::select! {
                biased;
                _ = stop.cancelled() => return,
                result = ready.wait_for(|ready| *ready) => if result.is_err() { return; },
            }
            if let Err(error) =
                code_upgrade::sweep(code.as_ref(), upgrades.as_ref(), repo.as_ref(), &stop).await
            {
                tracing::warn!(error = ?error, "routine code sweep stopped");
            }
        });
    }
    // R25/R26: paid background work starts only under a confirmed
    // sponsorship bound to immutable terms plus the active membership
    // generation, re-checked before queue start and before each paid send.
    let sponsorship_repo = Arc::new(PgSponsorshipRepo::new(db.clone(), Arc::clone(&repo)));
    let sponsorship =
        scheduled_action_core::sponsorship::RepositorySponsorshipGate::new(sponsorship_repo);
    // A personal bot's runs need no sponsorship: the same gate holds them to
    // their owner's daily limit instead, whatever the AI usage switches say.
    let bot_routines = PgBotRoutines::new(db.clone());
    let readers: Arc<dyn readers::Readers> = Arc::new(readers::PgReaders(db.clone()));
    {
        let routines = bot_routines.clone();
        spawn_sweep(&lifecycle, UNBOUND_SWEEP_INTERVAL, move || {
            let routines = routines.clone();
            async move {
                if let Ok(bound @ 1..) = routines.bind_unbound().await {
                    tracing::info!(bound, "bound routines to their personal bots");
                }
            }
        });
    }
    {
        let (db, ingress) = (db.clone(), Arc::clone(&notifications));
        let readers = Arc::clone(&readers);
        spawn_sweep(&lifecycle, release_notice::INTERVAL, move || {
            let (db, ingress) = (db.clone(), Arc::clone(&ingress));
            let readers = Arc::clone(&readers);
            async move {
                // Its span records a failure; the next pass tries again.
                let _ = release_notice::send_due(&db, ingress.as_ref(), &readers).await;
            }
        });
    }
    let bot_limits = Arc::new(BotLimitKeeper::new(
        crate::bot_turn_context::bot_limits(&db),
        Arc::new(PgBotRunLedger::new(db.clone())),
        Arc::new(bot_routines.clone()),
        Arc::new(bot_limit_notices::IngressBotLimitNotices {
            ingress: Arc::clone(&notifications),
            readers: Arc::clone(&readers),
        }),
    ));
    let sponsorship: Arc<dyn scheduled_action_core::sponsorship::ScheduledSponsorshipGate> =
        Arc::new(BotLimitGate::new(
            Arc::new(sponsorship),
            Arc::clone(&bot_limits),
        ));
    // A new day lifts what the last one's limit stopped, and an owner admin's
    // change of a limit applies at once.
    {
        let bot_limits = Arc::clone(&bot_limits);
        spawn_sweep(&lifecycle, BOT_LIMIT_SWEEP_INTERVAL, move || {
            let bot_limits = Arc::clone(&bot_limits);
            async move {
                let _ = bot_limits.review_owners(true).await;
            }
        });
    }
    listen_for_limit_changes(
        db.clone(),
        Arc::clone(&bot_limits),
        &lifecycle.workers,
        lifecycle.stop_workers.clone(),
    );
    {
        let routines = bot_routines.clone();
        let apps = crate::routine_sessions::RoutineConnectedApps::new(Arc::clone(&connectors));
        spawn_sweep(&lifecycle, MISSING_APP_SWEEP_INTERVAL, move || {
            let (routines, apps) = (routines.clone(), apps.clone());
            async move {
                // Its span records a failure; the next pass tries again.
                let _ = scheduled_action_core::missing_apps::resume_connected(
                    &routines, &routines, &apps,
                )
                .await;
            }
        });
    }
    // Expired holds stop counting toward the payer's ceiling even when the
    // provider send that reserved them never settled or released.
    {
        let sponsorship = Arc::clone(&sponsorship);
        spawn_sweep(&lifecycle, HOLD_SWEEP_INTERVAL, move || {
            let sponsorship = Arc::clone(&sponsorship);
            async move {
                match sponsorship
                    .forfeit_expired_holds(Utc::now(), HOLD_SWEEP_LIMIT)
                    .await
                {
                    Ok(0) => {}
                    Ok(count) => tracing::info!(count, "forfeited expired sponsorship holds"),
                    Err(error) => tracing::warn!(?error, "sponsorship hold sweep failed"),
                }
            }
        });
    }
    // A sponsored agent step's brain calls are charged to the schedule's
    // payer only under a binding to a run recorded open here. Domain
    // separation inside the signer keeps its key distinct from the service
    // key it derives from.
    let binding_key: &str = config.authentication_service_secret_key.as_ref();
    let binding_signer = scheduled_action_core::sponsorship::BindingSigner::new(binding_key);
    let sponsored_runs: Arc<dyn scheduled_action_core::sponsorship::SponsoredRuns> =
        Arc::new(PgSponsoredRuns::new(db.clone()));
    // Every run under what started it, so one firing runs once, and what it
    // did outside Rox, so a repeat doesn't act twice.
    let run_log: Arc<dyn RunLog> = Arc::new(PgRunLog::new(db.clone()));
    // What bots' trials drafted, what switching a routine on allows and what
    // owners answered runs, by their bots' action modes.
    let bot_permissions = Arc::new(bots_outbound::action_modes::RoutineActionModes(
        crate::action_modes::action_modes(&db),
    ));
    // Those answers, and what owners did in their bots' browsers.
    let bot_browsers = PgBrowserSessions::new(db.clone());
    let owner_answers = Arc::new(AnswersAndBrowsers {
        actions: Arc::clone(&bot_permissions),
        browsers: bot_browsers.clone(),
    });
    let dry_runs = DryRuns {
        records: Arc::new(PgRunLog::new(db.clone())),
        permissions: bot_permissions.clone(),
        events: Arc::new(RecordedEvents {
            events: Arc::clone(&event_repo),
            access: Arc::clone(&event_access),
        }),
    };
    let target_runner = Arc::new(
        TargetRunner::new(Arc::clone(&sessions))
            .with_sponsored_runs(Arc::clone(&sponsored_runs), binding_signer.clone())
            .with_run_log(Arc::clone(&run_log))
            .with_owner_answers(owner_answers.clone())
            .with_bot_limits(Arc::clone(&bot_limits))
            .with_extension_tools(extension_tools)
            .with_skills(Arc::new(
                scheduled_action_outbound::registry_routine_skills::RegistryRoutineSkills::new(
                    agent_tools::build_skills_registry_tool_context(db.clone()).service,
                ),
            )),
    );
    let runner = Arc::new(
        ProgramRunner::new(Arc::clone(&target_runner), Arc::clone(&event_content))
            .with_code(Arc::clone(&code), Arc::clone(&upgrades))
            .with_knob_entities(Arc::clone(&knob_entities))
            .with_sponsorship(Arc::clone(&sponsorship)),
    );
    // A stop of a run can reach any instance; every instance hears it through
    // Postgres and the one running the run ends it.
    let run_stops = RunStops::new(Some(Arc::new(PgStopRelay::new(db.clone()))));
    listen_for_stops(
        db.clone(),
        run_stops.clone(),
        &lifecycle.workers,
        lifecycle.stop_workers.clone(),
    )
    .await;
    let result_chats = Arc::new(std::sync::OnceLock::new());
    let run_results = run_results::RunResults {
        answers: Arc::new(run_results::SessionAnswers(
            agent_session_outbound::postgres::PgAgentSessionRepo::new(
                db.clone(),
                registrar.clone(),
            ),
        )),
        readers: Arc::clone(&readers),
        chats: Arc::clone(&result_chats),
        tracker: lifecycle.executions.clone(),
    };
    let dispatcher_executor = InProcessExecutor::new(
        Arc::clone(&repo),
        runner,
        live_updates,
        lifecycle.executions.clone(),
        lifecycle.stop_executions.clone(),
    )
    .with_stops(run_stops.clone())
    .with_run_log(run_log)
    .with_permissions(bot_permissions)
    .with_waiting_runs(Arc::new(PgWaitingRuns::new(db.clone())), owner_answers)
    .with_admission(Arc::clone(&ai_admission))
    .with_sponsorship(Arc::clone(&sponsorship))
    .with_observer(Arc::new((
<<<<<<< HEAD
        (
            routine_analytics::RoutineAnalytics(
                agent_harness_service::product_analytics::ProductAnalytics::new(
                    config.posthog_api_key.value(),
                    config.posthog_host.value(),
                    environment,
                    &db,
                ),
            ),
            (
                bot_limit_notices::ReviewLimitAfterRuns {
                    limits: Arc::clone(&bot_limits),
                    tracker: lifecycle.executions.clone(),
                },
                missing_apps::HoldUntilConnected {
                    routines: Arc::new(bot_routines.clone()),
                    tracker: lifecycle.executions.clone(),
                },
||||||| 969dd62ca1
        routine_analytics::RoutineAnalytics(
            agent_harness_service::product_analytics::ProductAnalytics::new(
                config.posthog_api_key.value(),
                config.posthog_host.value(),
                environment,
                &db,
=======
        routine_analytics::RoutineAnalytics(
            agent_harness_service::product_analytics::ProductAnalytics::new(
                config.posthog_api_key.value(),
                service_urls::PosthogUrl::new()?,
                environment,
                &db,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
            ),
        ),
        (
            run_results,
            QuietSuccesses(routine_run_notifications::RoutineRunNotifications::new(
                notifications,
                readers,
                lifecycle.executions.clone(),
            )),
        ),
    )));
    let service_executor = Arc::new(dispatcher_executor.clone());
    let waiting_runs: waiting_runs::Pass = {
        let executor = Arc::clone(&service_executor);
        Arc::new(move |replies: Arc<dyn SessionReplies>| {
            let executor = Arc::clone(&executor);
            let browsers = bot_browsers.clone();
            let sessions = Arc::new(SessionContinuations {
                runner: Arc::clone(&target_runner),
                replies: Arc::clone(&replies),
            });
            Box::pin(async move {
                waiting_runs::tell_conversations(&browsers, replies.as_ref()).await;
                // Its span records a failure; the next pass tries again.
                let _ = executor.take_up_waiting(&sessions).await;
            })
        })
    };
    let waiting_ready = ready.clone();
    let initiative_store: Arc<dyn scheduled_action_core::initiative::InitiativeStore> =
        Arc::new(PgInitiatives::new(db.clone()));
    let initiatives: initiative::Compose = {
        let (store, limits) = (Arc::clone(&initiative_store), Arc::clone(&bot_limits));
        let zones = Arc::new(initiative::CalendarZones(Arc::clone(&owner_zones)));
        Arc::new(move |writer, chats| {
            Initiatives::new(
                Arc::clone(&store),
                Arc::clone(&limits),
                Arc::clone(&zones) as _,
                writer,
                chats,
            )
        })
    };

    let jwt_args = JwtValidationArgs::new_with_secret_manager(environment, &secretsmanager_client)
        .await
        .context("failed to build jwt validation args")?;

    let authorization_service = RoxAuthorizationServiceImpl::new(
        RoxAuthJwtValidator::new(jwt_args),
        InternalAuthConfig {
            api_key: config.internal_api_key.to_string(),
            default_user_id: None,
        },
        rox_authorization_core::ports::NoBotAuthorizer,
        PgUserApiKeyAuthorizer::new(PgUserApiKeyAuthorizationRepo::new(db.clone())),
    );
    let authorization_state = RoxAuthorizationState::new(Arc::new(authorization_service));

    // Finish fallible startup before launching intake or claiming any work.

    let dispatcher = PgPollingDispatcher::new(Arc::clone(&repo), dispatcher_executor)
        .with_lifecycle(
            PgPollingDispatcherLifecycle::new(
                lifecycle.stop_workers.clone(),
                lifecycle.workers.clone(),
            )
            .with_readiness(ready.clone()),
        );
    let (dispatcher_tx, execution_rx) = dispatcher.begin_dispatch_loop();
    // No subscriber consumes these notifications; don't let a full channel
    // eventually block cron dispatch or its shutdown.
    drop(execution_rx);

    let conditions = classifier.map(|classifier| ConditionGate::new(event_content, classifier));
<<<<<<< HEAD
    let routine_flags = config
        .posthog_api_key
        .value()
        .map(|key| {
            feature_flags_outbound::posthog::PostHogFeatureFlags::new(
                config
                    .posthog_host
                    .value()
                    .unwrap_or("https://us.i.posthog.com"),
                key.to_owned(),
                Duration::from_secs(3),
                config.environment,
            )
        })
        .transpose()
        .map_err(|error| anyhow::anyhow!("invalid routine feature flag configuration: {error}"))?;
    // Event routines are on unless PostHog answers `false` for the owner;
    // without PostHog every owner has them, so the event intake below starts
    // on every host. `email.labeled`, `task.due` and `task.starting` are on in
    // development until PostHog has their flags. Sub-routines are on without
    // their flag only locally: a shared environment rolls out over replicas,
    // and one older than sub-routines refuses a task holding them.
    let in_development = matches!(
||||||| 969dd62ca1
    let routine_flags = config
        .posthog_api_key
        .value()
        .map(|key| {
            feature_flags_outbound::posthog::PostHogFeatureFlags::new(
                config
                    .posthog_host
                    .value()
                    .unwrap_or("https://us.i.posthog.com"),
                key.to_owned(),
                Duration::from_secs(3),
                config.environment,
            )
        })
        .transpose()
        .map_err(|error| anyhow::anyhow!("invalid routine feature flag configuration: {error}"))?;
    // Event routines follow each owner's PostHog flag; without PostHog no one has it.
    // `email.labeled`, `task.due` and `task.starting` are on in development
    // until PostHog has their flags. Sub-routines are on without their flag
    // only locally: a shared environment rolls out over replicas, and one
    // older than sub-routines refuses a task holding them.
    let in_development = matches!(
=======
    let flag_settings = feature_flags_outbound::FlagSettings::new(
        config.feature_flags_source,
        config.feature_flags_refresh_secs,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        config.environment,
    )
    .map_err(|error| anyhow::anyhow!("invalid feature flag configuration: {error}"))?;
    let flag_refresh = flag_settings.refresh();
    // The schedule worker's Doppler configs (agent-schedule-service) have no
    // PostHog key, so its flags are optional: without one they read off.
    let routine_flags = feature_flags_outbound::FeatureFlagsClient::optional(
        &flag_settings,
        config.posthog_api_key.value(),
        Duration::from_secs(3),
    )
    .map_err(|error| anyhow::anyhow!("invalid routine feature flag configuration: {error}"))?;
    // Event routines follow each owner's flag; with PostHog and no key no one has it.
    // Hosted dev reads the trigger flags' `dev` values from feature-flags.json.
    let event_routines = routine_flags.clone().map(FlaggedEventRoutines::new);
    let event_dispatch = EventDispatchService::new(
        Arc::clone(&event_repo),
        Arc::clone(&event_access),
        Arc::clone(&service_executor),
        event_routines.clone(),
    )
    .with_conditions(Arc::new(conditions))
    .with_sponsorship(Arc::clone(&sponsorship));
    let brokers = config.kafka_brokers.to_string();
    let suggestions_brokers = brokers.clone();
    start_task_dates(
        event_routines.is_some(),
        &lifecycle,
        TaskDateTimer {
            db: db.clone(),
            registrar: registrar.clone(),
            brokers: brokers.clone(),
            ready: ready.clone(),
            admission: EventAdmissionService::new(
                Arc::clone(&event_repo),
                Arc::clone(&event_access),
                Arc::clone(&inbox_delegates),
                PageSize::try_from(ADMISSION_PAGE_SIZE).expect("valid admission bound"),
            ),
            owner_zones,
            whole_days: properties_outbound::whole_day_dates::whole_day_dates(
                routine_flags.clone(),
                flag_refresh,
            ),
        },
    );
    let suggestions_ready = ready.clone();
    let intake_shutdown = lifecycle.stop_consumers.clone();
    let mut worker_ready = ready.clone();
    let worker_shutdown = lifecycle.stop_workers.clone();
    let executions = lifecycle.executions.clone();
    start_event_tasks(
        &lifecycle,
        move || {
            let mut ready = ready.clone();
            let admission = EventAdmissionService::new(
                Arc::clone(&event_repo),
                Arc::clone(&event_access),
                Arc::clone(&inbox_delegates),
                PageSize::try_from(ADMISSION_PAGE_SIZE).expect("valid admission bound"),
            );
            let brokers = brokers.clone();
            let shutdown = intake_shutdown.clone();
            async move {
                tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => return Ok(()),
                    result = ready.wait_for(|ready| *ready) => if result.is_err() { return Ok(()); },
                }
                run_scheduled_action_event_consumer(&brokers, admission, shutdown.cancelled()).await
            }
        },
        async move {
            tokio::select! {
                biased;
                _ = worker_shutdown.cancelled() => return,
                result = worker_ready.wait_for(|ready| *ready) => if result.is_err() { return; },
            }
            run_event_worker(
                event_dispatch,
                worker_shutdown,
                executions,
                PageSize::try_from(EVENT_CONCURRENCY).expect("valid worker bound"),
            )
            .await
        },
    );

    let suggestion_code = Arc::clone(&code);
    let draft_code = Arc::clone(&code);
    // A draft's row: the check a session drafter hands back, and a
    // background draft's state, so any replica can read either.
    let draft_rows = Arc::new(PgDraftHandBacks::new(db.clone()));
    let hand_backs: Arc<dyn DraftHandBacks> = Arc::clone(&draft_rows) as _;
    // Which agent session a code-mode request came from, for drafts' checks
    // and suggestion sessions' suggestions.
    let correlation_sessions = Arc::new(CorrelationSessions(
        agent_correlation_outbound::PgCorrelationRepository(db.clone()),
    ));
    let request_sessions: Arc<dyn RequestSessions> = correlation_sessions.clone();
    let suggestion_repo = Arc::new(PgRoutineSuggestionRepo::new(db.clone()));
    let service = Arc::new(
        ScheduledActionServiceImpl::new(
            Arc::clone(&repo),
            service_executor,
            dispatcher_tx,
            access.clone(),
        )
        .with_event_routines(event_routines)
        .with_run_stops(run_stops)
        .with_routine_plans(EntitlementRoutinePlans::new(
            ai_billing_outbound::composition::pg_entitlement_source(
                db.clone(),
                teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
            ),
        ))
        .with_conditions_enabled(conditions_enabled)
        .with_target_validation(
            TargetValidation::new(Arc::clone(&sessions)).with_knob_entities(knob_entities),
        )
        .with_draft_hand_backs(Arc::clone(&hand_backs), Arc::clone(&request_sessions))
        .with_run_sessions(Arc::clone(&request_sessions))
        .with_personal_bots(Arc::new(bot_routines.clone()), Arc::new(bot_routines))
        .with_dry_runs(dry_runs)
        .with_bot_limits(Arc::clone(&bot_limits))
        .with_suggestion_origins(Arc::new(StoredSuggestionOrigins(Arc::clone(
            &suggestion_repo,
        ))))
        .with_owner_inboxes(Arc::new(EmailOwnerInboxes(
            email_outbound::EmailPgRepo::new(
                db.clone(),
                Arc::new(entity_access_outbound::PgAccessRepository::new(db.clone())),
            ),
        )))
        .with_github_links(PgGithubInstallationClaims::new(db.clone()))
        .with_code(code, upgrades)
        .with_sponsorship(Arc::clone(&sponsorship)),
    );
    let draft_model: Arc<dyn DraftModel> = Arc::new(SponsoredDraftModel::new(
        routine_drafting::RouterDraftModels {
            admission: Arc::clone(&ai_admission),
            recorder: ai_billing_outbound::composition::pg_settling_recorder(
                db.clone(),
                teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
                config.enable_ai_usage_enforcement,
                config.ai_pricing(),
                config.settlement_route()?,
            ),
        },
        Arc::new(PgPayerResolver::new(db.clone())),
    ));
    // AI drafts routines in a hidden session of the in-process Rox agent.
    // Before it starts, a fast call names the items the request refers to and
    // the SDK areas it needs, and the existing name search finds those of
    // the kinds it covers, so the session is given them and the reference
    // it needs and writes one program that ends with the check; it looks up
    // names of other kinds itself. The fast call is admitted
    // and billed as the person's automation usage.
    let drafts = Arc::new(
        RoutineDrafts::new(
            draft_code,
            Arc::clone(&sessions),
            hand_backs,
            DraftAgent {
                bot: bot_id::ROX_NEW_BOT_ID,
                // Generated from the SDK at build time, so it is always there.
                guide: agent_code_mode_core::entity_guide("routines").unwrap_or_default(),
            },
        )
        .with_session_creations(Arc::new(ActivityCreations(
            activity_outbound::pg_activity_repo::PgActivityRepo::new(db.clone()),
        )))
        .with_conditions_enabled(conditions_enabled)
        // A routine's draft may require the apps its owner connected,
        // counted as saving and every run count them.
        .with_apps(Arc::new(
            crate::routine_sessions::RoutineConnectedApps::new(Arc::clone(&connectors)),
        ))
        .with_finding(DraftFinding {
<<<<<<< HEAD
            model: Arc::clone(&draft_model),
||||||| 969dd62ca1
            model: Arc::new(routine_drafting::RouterDraftModels {
                admission: Arc::clone(&ai_admission),
                recorder: ai_billing_outbound::composition::pg_settling_recorder(
                    db.clone(),
                    teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
                    config.enable_ai_usage_enforcement,
                    config.ai_pricing(),
                    config.settlement_route()?,
                ),
            }),
=======
            model: Arc::new(routine_drafting::RouterDraftModels {
                admission: Arc::clone(&ai_admission),
                recorder: ai_billing_outbound::composition::pg_settling_recorder(
                    db.clone(),
                    teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
                    config.enable_ai_usage_enforcement,
                    config.ai_pricing(),
                    config.settlement_route(auth_rpc_client.clone()),
                ),
            }),
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
            names: Arc::new(routine_drafting::SearchNames::new(search)),
        }),
    );
    // Background drafts run here, on the replica they were started on, and
    // keep their state on the same row, so a reload or any replica reads
    // it. Shutdown fails the ones still drafting as interrupted.
    let draft_jobs = Arc::new(DraftJobs::new(
        Arc::clone(&drafts),
        draft_rows as Arc<dyn DraftJobStore>,
        draft_updates,
        lifecycle.workers.clone(),
        lifecycle.stop_workers.clone(),
    ));
    // Drafts a stopped process left behind lose their session and row, and
    // background drafts whose drafter stopped fail. Each sweep has a worker
    // of its own, so one that stalls holds up no other. Logged by the sweeps'
    // spans.
    {
        let drafts = Arc::clone(&drafts);
        spawn_sweep(&lifecycle, DRAFT_SWEEP_INTERVAL, move || {
            let drafts = Arc::clone(&drafts);
            async move {
                let _ = drafts.sweep().await;
            }
        });
        let draft_jobs = Arc::clone(&draft_jobs);
        spawn_sweep(&lifecycle, DRAFT_SWEEP_INTERVAL, move || {
            let draft_jobs = Arc::clone(&draft_jobs);
            async move {
                let _ = draft_jobs.sweep().await;
            }
        });
    }
    // Generations: hidden sessions of the in-process Rox agent on the free
    // tier's model, at onboarding and in each person's night, opened
    // non-billable (`SessionBilling::NonBillable`), so their usage is
    // recorded, never billed. Suggestions sessions write through `macro.suggestions.*`;
    // routines sessions through `macro.routines.suggest`, reading the newest
    // mail through email_service, which reads it from the provider. With
    // `routine-suggestions-find-work` on, onboarding first finds the work in
    // the person's month of mail in one model call, recorded with the
    // first drafting session's usage.
    let generations = Arc::new(PgGenerationRepo::new(db.clone()));
    let plans: Arc<dyn suggestion_generation_core::ports::Plans> = Arc::new(EntitlementPlans(
        ai_billing_outbound::composition::pg_entitlement_source(
            db.clone(),
            teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
        ),
    ));
    let suggestions = Arc::new(
        RoutineSuggestionService::new(
            Arc::clone(&service),
            suggestion_repo,
            Arc::new(routine_suggestions::HarnessSuggestionSources {
                email: email_rpc_client,
                apps: crate::routine_sessions::RoutineConnectedApps::new(connectors),
                teams: entity_access_outbound::PgAccessRepository::new(db.clone()),
                crm: crm_outbound::companies_repo::CompaniesRepositoryImpl::new(db.clone()),
            }),
            suggestion_code,
            request_sessions,
            generations.clone(),
            generations.clone(),
            routine_flags.clone(),
            RoutineBriefing {
                guide: agent_code_mode_core::entity_guide("routines").unwrap_or_default(),
                agent_model: ai_chat_core::models::FREE_MODEL.to_owned(),
                conditions: conditions_enabled,
            },
        )
        .with_work_model(Arc::new(SponsoredWorkModel::new(
            routine_suggestions::RouterWorkModel {
                recorder: ai_billing_outbound::composition::pg_settling_recorder(
                    db.clone(),
                    teams_outbound::team_repo::TeamRepositoryImpl::new(db.clone()),
                    config.enable_ai_usage_enforcement,
                    config.ai_pricing(),
                    config.settlement_route(auth_rpc_client),
                ),
            },
            Arc::new(PgPayerResolver::new(db.clone())),
        ))),
    );
    let feed_repo = Arc::new(PgSuggestionRepo::new(db.clone()));
    let suggestion_access = Arc::new(EntitySuggestionAccess {
        access: access.as_ref().clone(),
        pool: db.clone(),
    });
    // Reply suggestions' drafts are the person's own unsent email drafts, as the
    // email domain's repository keeps them.
    let feed = Arc::new(
        SuggestionService::new(
            Arc::clone(&feed_repo),
            Arc::clone(&suggestion_access),
            Arc::new(EmailSuggestionDrafts(email_outbound::EmailPgRepo::new(
                db.clone(),
                Arc::new(entity_access_outbound::PgAccessRepository::new(db.clone())),
            ))),
            correlation_sessions,
            generations.clone(),
            // Reading the feed counts paid readers in for nightly runs.
            Arc::new(PaidAudience::new(generations.clone(), Arc::clone(&plans))),
            Arc::new(RoutineCards(Arc::clone(&suggestions))),
            routine_flags.clone(),
        )
        .with_flag_refresh(flag_refresh)
        // Accepting a background prompt suggestion runs it in a hidden session of the
        // in-process Rox agent, as the person, billed as their agent usage.
        .with_runs(
            Arc::new(
                SuggestionRunSessions {
                    sessions: Arc::clone(&sessions),
                    creations: ActivityCreations(
                        activity_outbound::pg_activity_repo::PgActivityRepo::new(db.clone()),
                    ),
                    stored: agent_session_outbound::postgres::PgAgentSessionRepo::new(
                        db.clone(),
                        registrar.clone(),
                    ),
                    payer: None,
                }
                .with_payer(Arc::new(PgPayerResolver::new(db.clone()))),
            ),
            bot_id::ROX_NEW_BOT_ID.as_uuid(),
        )
        .with_sdk_reference(agent_code_mode_core::index_digest(
            suggestions_core::prompt::SYMBOLS,
            suggestions_core::prompt::FIELDS_OF,
        ))
        .with_checker_model(ai_chat_core::models::FREE_MODEL.to_owned())
        // A reply suggestion shows who its email thread or channel message waits
        // on the person for, read when a session writes it.
        .with_reply_waits(Arc::new(ItemReplyWaits {
            email: email_outbound::EmailPgRepo::new(
                db.clone(),
                std::sync::Arc::new(entity_access_outbound::PgAccessRepository::new(db.clone())),
            ),
            pool: db.clone(),
        })),
    );
    let generation = Arc::new(
        GenerationService::new(
            generations,
            sessions,
            Arc::clone(&suggestions),
            Arc::clone(&feed),
            routine_flags.clone(),
            GenerationAgent {
                bot: bot_id::ROX_NEW_BOT_ID,
                model: ai_chat_core::models::FREE_MODEL.to_owned(),
            },
            lifecycle.workers.clone(),
            lifecycle.stop_workers.clone(),
        )
        // Nightly runs are for paid plans; onboarding and manual ones run
        // for everyone.
        .with_plans(plans)
        // A generation session that couldn't be deleted may be gone already.
        .with_stored_sessions(Arc::new(StoredAgentSessions(
            agent_session_outbound::postgres::PgAgentSessionRepo::new(
                db.clone(),
                registrar.clone(),
            ),
        ))),
    );
    // Once ready, each periodic job runs on its own task, so a slow nightly
    // tick never holds up the sweep or settling runs. Each is logged by its
    // own span.
    {
        let generation = Arc::clone(&generation);
        spawn_ticker(
            &lifecycle,
            generation_ready.clone(),
            GENERATION_SWEEP_INTERVAL,
            move || {
                let generation = Arc::clone(&generation);
                async move {
                    let _ = generation.sweep().await;
                }
            },
        );
    }
    {
        let generation = Arc::clone(&generation);
        spawn_ticker(
            &lifecycle,
            generation_ready.clone(),
            NIGHTLY_INTERVAL,
            move || {
                let generation = Arc::clone(&generation);
                async move {
                    let _ = generation.nightly().await;
                }
            },
        );
    }
    {
        let settling = Arc::clone(&feed);
        spawn_ticker(
            &lifecycle,
            generation_ready,
            SUGGESTION_RUN_RECONCILE_INTERVAL,
            move || {
                let settling = Arc::clone(&settling);
                async move {
                    let _ =
                        suggestions_core::ports::SuggestionRuns::reconcile_runs(settling.as_ref())
                            .await;
                }
            },
        );
    }
    let suggestion_state = RoutineSuggestionRouterState {
        service: suggestions,
        authorization_state: authorization_state.clone(),
    };
    // Suggestions: written and managed by generation sessions through
    // `macro.suggestions.*`, read and acted on by the person. Served here, under
    // the scheduler's prefix, next to the routine suggestions they share
    // generations with.
    let runs = Arc::clone(&feed);
    let feed_state = SuggestionRouterState {
        service: feed,
        authorization_state: authorization_state.clone(),
    };
    let generation_state = GenerationRouterState {
        service: generation,
        authorization_state: authorization_state.clone(),
    };
    // Between generations, suggestions end by events: the person's own reply, a
    // deleted item, lost access. Its own consumer group, started with the
    // other consumers once the listener is ready.
    let resolution = SuggestionResolution::new(feed_repo, suggestion_access);
    let (resolution_ready, resolution_brokers) =
        (suggestions_ready.clone(), suggestions_brokers.clone());
    let suggestions_shutdown = lifecycle.stop_consumers.clone();
    lifecycle.consumers.spawn(supervise_consumer(
        move || {
            let mut ready = resolution_ready.clone();
            let brokers = resolution_brokers.clone();
            let resolution = resolution.clone();
            let shutdown = suggestions_shutdown.clone();
            async move {
                tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => return Ok(()),
                    result = ready.wait_for(|ready| *ready) => if result.is_err() { return Ok(()); },
                }
                run_suggestion_resolution_consumer(&brokers, resolution, shutdown.cancelled()).await
            }
        },
        lifecycle.stop_consumers.clone(),
        CONSUMER_RESTART_DELAY,
    ));
    // Background runs move as their sessions go: a settled turn, a question, a
    // deleted session. Its own consumer group; the reconcile sweep covers what
    // it misses.
    let runs_shutdown = lifecycle.stop_consumers.clone();
    lifecycle.consumers.spawn(supervise_consumer(
        move || {
            let mut ready = suggestions_ready.clone();
            let brokers = suggestions_brokers.clone();
            let runs = Arc::clone(&runs);
            let shutdown = runs_shutdown.clone();
            async move {
                tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => return Ok(()),
                    result = ready.wait_for(|ready| *ready) => if result.is_err() { return Ok(()); },
                }
                run_suggestion_runs_consumer(&brokers, runs, shutdown.cancelled()).await
            }
        },
        lifecycle.stop_consumers.clone(),
        CONSUMER_RESTART_DELAY,
    ));
    let template_state = RoutineTemplateRouterState {
        service: Arc::new(RoutineTemplateServiceImpl::new(
            Arc::clone(&service),
            Arc::new(PgRoutineTemplateRepo::new(db.clone())),
        )),
        access_service: Arc::clone(&access),
        authorization_state: authorization_state.clone(),
    };
    let usage_state = RoutineUsageRouterState {
        service: Arc::new(RoutineUsageServiceImpl::new(
            Arc::clone(&repo),
            Arc::new(PgRoutineUsage::new(db.clone())),
        )),
        access_service: Arc::clone(&access),
        authorization_state: authorization_state.clone(),
    };
    let draft_state = RoutineDraftRouterState {
        service: drafts,
        authorization_state: authorization_state.clone(),
    };
    let task_plan_state = TaskPlanRouterState {
        plans: TaskPlans::new(draft_model),
        authorization_state: authorization_state.clone(),
    };
    let draft_job_state = RoutineDraftJobRouterState {
        service: draft_jobs,
        authorization_state: authorization_state.clone(),
    };
<<<<<<< HEAD
    let bot_limit_state = BotLimitRouterState {
        limits: bot_limits,
        authorization_state: authorization_state.clone(),
    };
    let initiative_state = InitiativeRouterState {
        settings: InitiativeSettings::new(initiative_store),
        authorization_state: authorization_state.clone(),
    };
    // Skill changes are proposed by the skill routes, not by these.
    let routine_proposals = bots_core::proposals::BotProposalService::new(
        bots_core::service::BotServiceImpl::new(
            PgBotsRepo::new(db.clone()),
            rox_event_broker_core::NoopMacroEventBroker,
            crate::computers::harness_service(&db),
        ),
        PgBotsRepo::new(db.clone()),
        Arc::new(bots_core::proposals::SkillChangesUnavailable),
        Arc::new(bots_outbound::approved_changes::ApprovedRoutines::new(
            Arc::clone(&service),
            access.as_ref().clone(),
        )),
||||||| 969dd62ca1
=======
    let routine_service: Arc<dyn routines_core::RoutineService> = Arc::new(
        in_process::InProcessRoutineService::new(Arc::clone(&service), Arc::clone(&access)),
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    );
    let state = ScheduledActionRouterState {
        service,
        access_service: access,
        authorization_state,
        proposals: Some(Arc::new(routine_proposals)),
    };
    let authed_routes = scheduled_action_router::<_, _, _, ()>(state)
        .merge(routine_template_router::<_, _, _, ()>(template_state))
        .merge(routine_usage_router::<_, _, _, ()>(usage_state))
        .merge(bot_limit_router::<_, ()>(bot_limit_state))
        .merge(initiative_router::<_, ()>(initiative_state))
        .merge(routine_draft_router::<_, _, ()>(draft_state))
        .merge(task_plan_router::<_, ()>(task_plan_state))
        .merge(routine_draft_job_router::<_, _, ()>(draft_job_state))
        .merge(routine_suggestion_router::<_, _, ()>(suggestion_state))
        .merge(suggestion_router::<_, _, ()>(feed_state))
        .merge(generation_router::<_, _, ()>(generation_state));

    let router = mount_router(authed_routes)
        .layer(rox_cors::cors_layer())
        .layer(
            rox_tower_layers::RoxRequestIdAndTracingLayer::new(Duration::from_millis(200))
                .into_inner(),
        );
    Ok(SchedulingRuntime {
        router,
<<<<<<< HEAD
        waiting_runs,
        initiatives,
        result_chats,
        ready: waiting_ready,
        lifecycle,
        sponsorship,
        binding_signer,
        sponsored_runs,
||||||| 969dd62ca1
    Ok(SchedulingRuntime { router, lifecycle })
=======
        routine_service,
        lifecycle,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
    })
}

fn mount_router(routes: Router) -> Router {
    Router::new().nest(GATEWAY_PATH_PREFIX, routes).merge(
        SwaggerUi::new("/scheduled-action/docs")
            .url("/scheduled-action/api-doc/openapi.json", openapi()),
    )
}

/// The scheduler's OpenAPI, with the suggestions routes it also serves, as
/// `scheduling_openapi` prints it.
fn openapi() -> utoipa::openapi::OpenApi {
    let mut openapi = ApiDoc::openapi();
    openapi.merge(suggestions_inbound::swagger::SuggestionsApiDoc::openapi());
    openapi.merge(suggestion_generation_inbound::swagger::GenerationApiDoc::openapi());
    openapi
}

/// Read-only views of the domains whose events can trigger a routine, for
/// trigger conditions, code and the agent's account of the event. None of
/// these reads notify, publish or enqueue; routine writes go through code
/// steps' SDK calls or the agent.
fn event_content(
    db: &sqlx::PgPool,
    registrar: &OwnedEntityRegistrar<PgBotsRepo>,
    access: Arc<EntityAccessServiceImpl<PgAccessRepository>>,
    config: &Config,
) -> Result<
    impl scheduled_action_core::event_runs::condition::EventContentReader
    + scheduled_action_core::ports::RoutineEventReader
    + use<>,
> {
    Ok(EventContentAdapter::new(
        email_core::service::EmailServiceImpl::new(
            email_outbound::EmailPgRepo::new(
                db.clone(),
                std::sync::Arc::new(entity_access_outbound::PgAccessRepository::new(db.clone())),
            ),
            frecency_core::services::FrecencyQueryServiceImpl::new(
                frecency_outbound::postgres::FrecencyPgStorage::new(db.clone()),
            ),
            email_core::ports::NoOpEnqueuer,
            crm_core::service::NoOpCrmService,
            entity_access_management_core::service::EntityAccessManagementServiceImpl::new(
                entity_access_management_outbound::PgRepository::new(db.clone()),
            ),
            0,
        ),
        messages_core::service::MessageService::new(
            messages_outbound::pg_message_repo::PgMessageRepository::new(db.clone()),
            messages_core::ports::NoMessageEventPublisher,
        ),
        channels_core::service::ChannelServiceImpl::new(
            channels_outbound::pg_channels_repo::PgChannelsRepo::new(db.clone()),
        ),
        documents_outbound::pg_document_repo::PgDocumentRepo::new(db.clone(), registrar.clone()),
        properties_core::PropertiesServiceImpl::new(
            properties_outbound::properties_pg_repo::PropertiesPgRepo::new(db.clone()),
            Some(
                properties_outbound::permission_service::PermissionServiceImpl::new(
                    db.clone(),
                    access,
                ),
            ),
            None::<NoTaskNotifications>,
        )
        .with_agent_assignees(Arc::new(
            bots_core::assignee_agents::BotRepoAgentAssignees::new(
                bots_outbound::pg_bots_repo::PgBotsRepo::new(db.clone()),
            ),
        )),
        call_core::service::CallRecordQueryServiceImpl::new(
            call_outbound::pg_call_repo::PgCallRepo::new(
                db.clone(),
                std::sync::Arc::new(channels_outbound::channel_name::PgChannelNames::new(
                    db.clone(),
                )),
            ),
        ),
        lexical_client::LexicalClient::new(
            config.internal_api_key.to_string(),
            LexicalServiceUrl::new()?.to_string(),
        ),
    ))
}

/// Event content only reads properties; it never assigns tasks.
struct NoTaskNotifications;

impl properties_core::NotificationService for NoTaskNotifications {
    type Err = anyhow::Error;

    async fn send_task_assigned<'a>(
        &self,
        _: properties_core::model::TaskAssignedNotification<'a>,
    ) -> Result<(), Self::Err> {
        Ok(())
    }
}

#[derive(Default)]
struct ServiceLifecycle {
    stop_consumers: CancellationToken,
    stop_workers: CancellationToken,
    stop_executions: CancellationToken,
    consumers: TaskTracker,
    workers: TaskTracker,
    executions: TaskTracker,
}

impl ServiceLifecycle {
    fn stop(&self) {
        self.stop_consumers.cancel();
        self.stop_workers.cancel();
        self.stop_executions.cancel();
        self.consumers.close();
        self.workers.close();
        self.executions.close();
    }

    async fn drain(&self) {
        // Workers may still be completing a committed claim. Wait for them
        // before considering the execution tracker permanently empty.
        tokio::join!(self.consumers.wait(), self.workers.wait());
        self.executions.wait().await;
    }
}

/// Run `tick` every `every` on the workers once the harness is `ready`,
/// until they stop.
fn spawn_ticker<F, Fut>(
    lifecycle: &ServiceLifecycle,
    mut ready: tokio::sync::watch::Receiver<bool>,
    every: Duration,
    mut tick: F,
) where
    F: FnMut() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send,
{
    let stop = lifecycle.stop_workers.clone();
    lifecycle.workers.spawn(async move {
        tokio::select! {
            biased;
            _ = stop.cancelled() => return,
            result = ready.wait_for(|ready| *ready) => if result.is_err() { return; },
        }
        let mut ticks = tokio::time::interval(every);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                _ = stop.cancelled() => return,
                _ = ticks.tick() => tick().await,
            }
        }
    });
}

/// What the task date timer runs on.
struct TaskDateTimer<A> {
    db: sqlx::PgPool,
    registrar: OwnedEntityRegistrar<PgBotsRepo>,
    brokers: String,
    ready: tokio::sync::watch::Receiver<bool>,
    admission: A,
    owner_zones: Arc<dyn crate::routine_code::OwnerTimeZones>,
    whole_days: Arc<dyn properties_core::ports::WholeDayDates>,
}

/// The task date timer: a consumer that keeps the schedule of task dates
/// from property events, and a sweep that hands each date that arrives to
/// routines' event admission as `task.due` or `task.starting`. On with event
/// intake, as only event routines read what it admits. Both wait for the
/// listener, like intake.
fn start_task_dates<A: EventIngestion>(
    enabled: bool,
    lifecycle: &ServiceLifecycle,
    timer: TaskDateTimer<A>,
) {
    if !enabled {
        return;
    }
    let wake = Arc::new(tokio::sync::Notify::new());
    let schedule = Arc::new(DateSchedule::new(
        PgFiringRepo::new(timer.db.clone()),
        Arc::clone(&wake),
    ));
    let consumer_ready = timer.ready.clone();
    let shutdown = lifecycle.stop_consumers.clone();
    let brokers = timer.brokers;
    lifecycle.consumers.spawn(supervise_consumer(
        move || {
            let schedule = Arc::clone(&schedule);
            let brokers = brokers.clone();
            let shutdown = shutdown.clone();
            let mut ready = consumer_ready.clone();
            async move {
                tokio::select! {
                    biased;
                    _ = shutdown.cancelled() => return Ok(()),
                    result = ready.wait_for(|ready| *ready) => if result.is_err() { return Ok(()); },
                }
                run_task_date_consumer(&brokers, &schedule, shutdown.cancelled()).await
            }
        },
        lifecycle.stop_consumers.clone(),
        CONSUMER_RESTART_DELAY,
    ));

    let sweep = FiringSweep::new(
        PgFiringRepo::new(timer.db.clone()),
        task_dates::PgCurrentTasks::new(
            documents_outbound::pg_document_repo::PgDocumentRepo::new(
                timer.db.clone(),
                timer.registrar,
            ),
            properties_outbound::properties_pg_repo::PropertiesPgRepo::new(timer.db),
        ),
        task_dates::CalendarOwnerZones(timer.owner_zones),
        RoutineTaskDates::new(timer.admission),
    )
    .with_whole_day_dates(timer.whole_days);
    let stop = lifecycle.stop_workers.clone();
    let mut ready = timer.ready;
    lifecycle.workers.spawn(async move {
        tokio::select! {
            biased;
            _ = stop.cancelled() => return,
            result = ready.wait_for(|ready| *ready) => if result.is_err() { return; },
        }
        run_task_date_sweeper(sweep, wake, stop).await;
    });
}

fn start_event_tasks<C, F>(
    lifecycle: &ServiceLifecycle,
    consumer: C,
    worker: impl Future<Output = ()> + Send + 'static,
) where
    C: FnMut() -> F + Send + 'static,
    F: Future<Output = Result<(), rootcause::Report>> + Send + 'static,
{
    lifecycle.consumers.spawn(supervise_consumer(
        consumer,
        lifecycle.stop_consumers.clone(),
        CONSUMER_RESTART_DELAY,
    ));
    lifecycle.workers.spawn(worker);
}

/// Run `sweep` at once and then every `interval` on a worker of its own
/// until workers stop; a sweep under way finishes first. One that overran
/// its ticks is followed by one late sweep, then a full interval.
fn spawn_sweep<S, F>(lifecycle: &ServiceLifecycle, interval: Duration, mut sweep: S)
where
    S: FnMut() -> F + Send + 'static,
    F: Future<Output = ()> + Send + 'static,
{
    let stop = lifecycle.stop_workers.clone();
    lifecycle.workers.spawn(async move {
        let mut every = tokio::time::interval(interval);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                _ = stop.cancelled() => return,
                _ = every.tick() => {}
            }
            sweep().await;
        }
    });
}

async fn supervise_consumer<F: Future<Output = Result<(), rootcause::Report>>>(
    mut consume: impl FnMut() -> F,
    shutdown: CancellationToken,
    restart_delay: Duration,
) {
    loop {
        tokio::select! {
            biased;
            _ = shutdown.cancelled() => return,
            result = consume() => {
                // Do not log admission reports, which can contain event data.
                tracing::warn!(failed = result.is_err(), "event consumer exited; restarting with a fresh consumer");
            }
        }
        // Even an unexpected successful exit must not silently disable intake.
        // A new consumer restores committed offsets; never reuse its position.
        tokio::select! {
            biased;
            _ = shutdown.cancelled() => return,
            _ = tokio::time::sleep(restart_delay) => {},
        }
    }
}
