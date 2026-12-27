//! The routine domain as document storage uses it for personal bots.
//!
//! Routines run in the agent harness service, which finds a change made here
//! in the database at its next poll, so nothing here starts a run.

use std::{collections::BTreeSet, sync::Arc};

use agent_session_core::routines::RoutineSessionError;
use ai_billing_outbound::composition::pg_entitlement_source;
use anyhow::{Context, bail};
use bots_core::proposals::BotRoutineChanges;
use bots_outbound::{
    action_modes::{RoutineActionModes, action_modes},
    approved_changes::ApprovedRoutines,
    pg_bots_repo::PgBotsRepo,
    routine_holds::RoutineHolds,
};
use connectors_core::{
    models::{ConnectorKey, Status},
    service::ConnectionManagementService,
};
use entity_access_core::ports::{EntityAccessService, ScheduledActionGrants};
use entity_registry_core::OwnerGrantPolicy;
use entity_registry_db_utils::OwnedEntityRegistrar;
use github_outbound::pg_installation_claims::PgGithubInstallationClaims;
use routine_program::RoutineProgram;
use rox_env::Environment;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::{
    block_reasons::BotRoutines,
    dry_run::{DryRunEvents, DryRuns},
    event_rollout::{EventRoutineRollout, FlaggedEventRoutines},
    event_runs::AuthorizedEventRun,
    knob_entities::UnusableKnob,
    models::{InProgressExecution, ScheduledAction},
    ports::{ScheduledActionExecutor, TaskTargetValidator},
    run_stops::RunStops,
    service::ScheduledActionServiceImpl,
    target_validation::TargetValidationError,
};
use scheduled_action_outbound::{
    PgBotSessions, pg_bot_routines::PgBotRoutines, pg_run_log::PgRunLog, pg_run_stops::PgStopRelay,
    pg_scheduled_action_repo::PgScheduledActionRepo, routine_plans::EntitlementRoutinePlans,
};
use serde_json::Value;
use sqlx::PgPool;
use teams_outbound::team_repo::TeamRepositoryImpl;
use tokio::sync::mpsc;

/// Unread notices of changed routines kept before a change waits.
const NOTICE_BUFFER: usize = 16;

/// The stored routines.
pub(crate) type RoutineRepo = PgScheduledActionRepo<PgBotsRepo>;

/// Read and write routines in `db`.
pub(crate) fn routine_repo(db: &PgPool) -> Arc<RoutineRepo> {
    Arc::new(PgScheduledActionRepo::new(
        db.clone(),
        OwnedEntityRegistrar::new(OwnerGrantPolicy::new(PgBotsRepo::new(db.clone()))),
    ))
}

/// Holds the routines of paused bots and deletes those of deleted ones.
pub(crate) fn routine_holds(db: &PgPool) -> RoutineHolds<RoutineRepo> {
    RoutineHolds(BotRoutines::new(
        routine_repo(db),
        Arc::new(PgBotRoutines::new(db.clone())),
        RunStops::new(Some(Arc::new(PgStopRelay::new(db.clone())))),
    ))
}

/// Which event triggers each owner may use, as the harness service decides it.
pub(crate) fn event_routine_rollout<Flags>(
    flags: Flags,
    environment: Environment,
) -> FlaggedEventRoutines<Flags> {
    let in_development = matches!(environment, Environment::Develop | Environment::Local);
    FlaggedEventRoutines::new(flags)
        .with_email_labels_without_flag(in_development)
        .with_task_dates_without_flag(in_development)
}

/// Changes a bot's routine as its owner, who approved it, by the rules the
/// harness service holds them to in the app.
pub(crate) fn approved_routines<Access, Rollout, Connections>(
    db: &PgPool,
    access: Arc<Access>,
    rollout: Rollout,
    connections: Option<Connections>,
) -> Arc<dyn BotRoutineChanges>
where
    Access: EntityAccessService + ScheduledActionGrants,
    Rollout: EventRoutineRollout,
    Connections: ConnectionManagementService,
{
    // The service tells its scheduler about every change. This process has
    // none, so the notices are only taken off the queue.
    let (notices, mut unread) = mpsc::channel(NOTICE_BUFFER);
    tokio::spawn(async move { while unread.recv().await.is_some() {} });

    let bots = Arc::new(PgBotRoutines::new(db.clone()));
    let runs = Arc::new(PgRunLog::new(db.clone()));
    // Switching a routine on allows it what its trial drafted.
    let trials = DryRuns {
        records: runs.clone(),
        permissions: Arc::new(RoutineActionModes(Arc::new(action_modes(
            db,
            Arc::new(PgBotSessions::new(db.clone())),
            runs,
        )))),
        events: Arc::new(RunsElsewhere),
    };
    let service = ScheduledActionServiceImpl::new(
        routine_repo(db),
        Arc::new(RunsElsewhere),
        notices,
        access.clone(),
    )
    .with_event_routines(rollout)
    .with_routine_plans(EntitlementRoutinePlans::new(pg_entitlement_source(
        db.clone(),
        TeamRepositoryImpl::new(db.clone()),
    ))
    .with_terms(Arc::new(ai_billing_outbound::PgPlanTerms::new(db.clone()))))
    // Saving a condition is what the harness decides; one that is stored may
    // be switched on.
    .with_conditions_enabled(true)
    .with_target_validation(BotTargets { connections })
    .with_personal_bots(bots.clone(), bots)
    .with_dry_runs(trials)
    .with_github_links(PgGithubInstallationClaims::new(db.clone()));
    Arc::new(ApprovedRoutines::new(
        Arc::new(service),
        access.as_ref().clone(),
    ))
}

/// The apps `user` has connected, by slug.
pub(crate) async fn connected_apps(
    connections: &impl ConnectionManagementService,
    user: &RoxUserIdStr<'static>,
) -> anyhow::Result<BTreeSet<String>> {
    let listed = connections
        .list(user)
        .await
        .context("failed to list connections")?;
    Ok(listed
        .iter()
        .filter(|connector| connector.status() == Status::Connected)
        .filter_map(|connector| match connector.key() {
            ConnectorKey::App(app) => Some(app.to_string()),
            ConnectorKey::Server(_) => None,
        })
        .collect())
}

/// Stands in for the executor of a service that starts no run.
struct RunsElsewhere;

impl ScheduledActionExecutor for RunsElsewhere {
    async fn execute_action(&self, _: ScheduledAction) -> anyhow::Result<InProgressExecution> {
        bail!("routines run in the agent harness service")
    }
}

/// No trial starts here, so none needs an event.
#[async_trait::async_trait]
impl DryRunEvents for RunsElsewhere {
    async fn last_matching(
        &self,
        _: &ScheduledAction,
    ) -> anyhow::Result<Option<AuthorizedEventRun>> {
        Ok(None)
    }
}

/// Accepts the task of a personal bot's routine: its bot is its owner's own,
/// so only the apps it requires can be out of reach.
struct BotTargets<Connections> {
    /// `None` where no app can be connected.
    connections: Option<Connections>,
}

impl<Connections: ConnectionManagementService> TaskTargetValidator for BotTargets<Connections> {
    async fn validate_task(
        &self,
        task: &Value,
        owner: &RoxUserIdStr<'static>,
    ) -> anyhow::Result<()> {
        let program =
            RoutineProgram::from_task(task).map_err(|_| TargetValidationError::InvalidTask)?;
        program.validate().map_err(TargetValidationError::from)?;
        if program.mcp_servers.is_empty() {
            return Ok(());
        }

        let connected = match &self.connections {
            Some(connections) => connected_apps(connections, owner).await?,
            None => BTreeSet::new(),
        };
        let all_connected = program
            .mcp_servers
            .iter()
            .all(|app| connected.contains(&app.app_slug));
        if !all_connected {
            return Err(RoutineSessionError::AppNotConnected.into());
        }
        Ok(())
    }

    /// Only code steps have knobs, and a bot's routine has none.
    async fn unusable_knobs(
        &self,
        _: &Value,
        _: &RoxUserIdStr<'static>,
    ) -> anyhow::Result<Vec<UnusableKnob>> {
        Ok(Vec::new())
    }
}
