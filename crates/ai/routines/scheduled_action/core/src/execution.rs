#[cfg(test)]
mod test;
mod waiting;

use std::{sync::Arc, time::Duration};

use ai_admission::bot_limit::BotLimitReached;
use ai_billing_core::{AiAdmissionError, AiAdmissionService, DisabledAiAdmissionService};
use ai_usage_core::AiFeature;
use anyhow::{Context, Result};
use bot_id::BotId;
use chrono::{DateTime, Utc};
use routine_program::{RoutineProgram, StepRecord};
use rox_uuid::{Uuid, generate_uuid_v7};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::Instrument;

use crate::dry_run::{
    DefinitionDigest, DryRun, NewDryRun, RoutinePermissions, TrialAdmission, TrialRequest,
};
use crate::event_runs::{
    ClaimToken, ClaimedEventRun, ConfigurationRevision, EventExecutionResult, EventExecutor,
    EventRunOutcome, Unfinished,
};
use crate::event_trigger::EventReference;
use crate::models::{
    ActionExecutionRecord, ActionPolicyError, AlreadyRunningError, ExecutionResource,
    ExecutionResult, InProgressExecution, MAX_ACTION_TIME, ResolvedTaskTarget, RoutineAppsError,
    RunHistory, RunInfo, ScheduledAction, ScheduledActionUpdate,
};
use crate::ports::{
    FinishedRoutineRun, RoutineRun, RoutineRunObserver, RunEnd, RunTarget, RunTrigger,
    ScheduledActionExecutor, ScheduledActionLiveUpdate, ScheduledActionRepo, ScheduledAgentRunner,
};
use crate::run_lifecycle::{
    AlreadyActed, BeginRun, ExternalAction, NewRun, NoRunLog, POSTPONED_FOR, RunHalted, RunKey,
    RunLog, RunStatus,
};
use crate::run_stops::{RunStops, StopWatch};
use crate::sponsorship::{
    DisabledSponsorshipGate, ScheduledSponsorshipGate, SponsorshipDenied, SponsorshipGrant,
};
use crate::waiting_runs::{OwnerAnswers, WaitingRuns, WaitsForOwner};

/// Run identity allocated before any awaited preparation. Runners can cancel
/// partially created remote sessions even when preparation never returns.
#[derive(Debug)]
pub struct ExecutionHandle {
    /// The run's id, available before preparation starts: the id of the agent
    /// session its Ask AI step opens and of its history record. A claimed run
    /// uses its claim's token ([`Self::for_run`]), so a routine created from
    /// that session or by the run's code can be traced to the run while the
    /// claim is held.
    pub session_id: Uuid,
    /// Caller-generated initial action ID for prompt delivery and status checks.
    pub action_id: Uuid,
    /// Set as soon as resource existence is established, even if preparation later fails.
    /// Runs whose steps never reach an agent have no transcript.
    pub resource: Option<ExecutionResource>,
    /// The persona whose session this run opened or tried to open, for cleanup.
    /// At most one agent runs per run, under the preallocated ids above.
    pub agent: Option<BotId>,
    /// What each step did so far, kept even when the run fails or is cut short.
    pub steps: Vec<StepRecord>,
    /// What the run's code reads about it, once its agent started and code
    /// follows: kept with a run that waits.
    pub code_context: Option<serde_json::Value>,
    /// The routine's configuration the steps are from, once a run has one.
    pub configuration_revision: Option<ConfigurationRevision>,
    /// The routine's earlier runs, as its code reads them.
    pub history: RunHistory,
    /// What started this run and when, once the runner knows.
    pub run: Option<RunInfo>,
    /// What fired the routine, for the session this run opens.
    pub firing: Option<trigger_context::origin::RoutineCause>,
    /// The other events the run takes, for its agent.
    pub joined_events: Vec<EventReference>,
    /// Verified sponsorship terms grant bound at queue start and re-checked
    /// before sends. This proves consent, scope, and membership, not spending
    /// headroom: the provider gateway reserves the actual hold per send.
    pub sponsorship: Option<SponsorshipGrant>,
    /// When the executor stops the run, once it knows: what a sponsored
    /// step's payer binding may outlive at most.
    pub deadline: Option<DateTime<Utc>>,
    /// The run is a trial: what it would send is only drafted.
    pub dry_run: bool,
    // The routine's owner started the trial themselves.
    tried_by_owner: bool,
    /// The trial of a routine that waits for an event has none to run on, so
    /// its agent makes one up.
    pub sample_event: bool,
    /// When the turn in progress started: what the owner answers after it is
    /// news to its agent.
    pub turn_started_at: DateTime<Utc>,
    // Cancellation during admission must not contact a runner that never started.
    preparation_started: bool,
    // Started was published, so Stopped must follow even without a transcript.
    announced: bool,
}

impl Default for ExecutionHandle {
    fn default() -> Self {
        Self {
            session_id: generate_uuid_v7(),
            action_id: generate_uuid_v7(),
            resource: None,
            agent: None,
            steps: Vec::new(),
            code_context: None,
            configuration_revision: None,
            history: RunHistory::default(),
            run: None,
            firing: None,
            joined_events: Vec::new(),
            sponsorship: None,
            deadline: None,
            dry_run: false,
            tried_by_owner: false,
            sample_event: false,
            turn_started_at: Utc::now(),
            preparation_started: false,
            announced: false,
        }
    }
}

impl ExecutionHandle {
    /// The handle of the run that holds claim `token`.
    pub fn for_run(token: ClaimToken) -> Self {
        Self {
            session_id: token.as_uuid(),
            ..Self::default()
        }
    }
}

/// Shared execution path. Cron/manual calls return after tracked preparation;
/// event workers await it and own atomic event/history finalization and release.
pub struct InProcessExecutor<Rpo, Live, Runner> {
    repo: Arc<Rpo>,
    live_updates: Arc<Live>,
    runner: Arc<Runner>,
    admission: Arc<dyn AiAdmissionService>,
    sponsorship: Arc<dyn ScheduledSponsorshipGate>,
    observer: Arc<dyn RoutineRunObserver>,
    runs: Arc<dyn RunLog>,
    waiting: Option<WaitingStores>,
    permissions: Option<Arc<dyn RoutinePermissions>>,
    stops: RunStops,
    tracker: TaskTracker,
    cancellation: CancellationToken,
}

/// Where runs wait for their owners, and what the owners answered.
#[derive(Clone)]
struct WaitingStores {
    runs: Arc<dyn WaitingRuns>,
    answers: Arc<dyn OwnerAnswers>,
}

impl<Rpo, Live, Runner> Clone for InProcessExecutor<Rpo, Live, Runner> {
    fn clone(&self) -> Self {
        Self {
            repo: self.repo.clone(),
            live_updates: self.live_updates.clone(),
            runner: self.runner.clone(),
            admission: self.admission.clone(),
            sponsorship: self.sponsorship.clone(),
            observer: self.observer.clone(),
            runs: self.runs.clone(),
            waiting: self.waiting.clone(),
            permissions: self.permissions.clone(),
            stops: self.stops.clone(),
            tracker: self.tracker.clone(),
            cancellation: self.cancellation.clone(),
        }
    }
}

impl<Rpo, Live, Runner> InProcessExecutor<Rpo, Live, Runner>
where
    Rpo: ScheduledActionRepo,
    Live: ScheduledActionLiveUpdate,
    Runner: ScheduledAgentRunner,
{
    /// Admission defaults off for compatibility; production must configure it
    /// with `with_admission` using the shared enforcement policy.
    pub fn new(
        repo: Arc<Rpo>,
        runner: Arc<Runner>,
        live_updates: Arc<Live>,
        tracker: TaskTracker,
        cancellation: CancellationToken,
    ) -> Self {
        Self {
            repo,
            runner,
            live_updates,
            admission: Arc::new(DisabledAiAdmissionService),
            sponsorship: Arc::new(DisabledSponsorshipGate),
            observer: Arc::new(()),
            runs: Arc::new(NoRunLog),
            waiting: None,
            permissions: None,
            stops: RunStops::default(),
            tracker,
            cancellation,
        }
    }

    /// Configure model admission. Agent funding and admission belong to the
    /// session/harness service, not to the scheduler's model policy.
    pub fn with_admission(mut self, admission: Arc<dyn AiAdmissionService>) -> Self {
        self.admission = admission;
        self
    }

    /// Enforce scheduled sponsorship consent, scope, and membership before
    /// queue start and before each paid send. This gate checks eligibility
    /// only and does not prove or reserve ceiling headroom; the provider
    /// gateway reserves the actual hold for each paid send.
    pub fn with_sponsorship(mut self, sponsorship: Arc<dyn ScheduledSponsorshipGate>) -> Self {
        self.sponsorship = sponsorship;
        self
    }

    /// Tell `observer` about every run that starts and then ends.
    pub fn with_observer(mut self, observer: Arc<dyn RoutineRunObserver>) -> Self {
        self.observer = observer;
        self
    }

    /// Record every run in `runs`, so one firing runs once. Without it nothing
    /// tells a repeated firing from a new one.
    pub fn with_run_log(mut self, runs: Arc<dyn RunLog>) -> Self {
        self.runs = runs;
        self
    }

    /// Let runs wait in `runs` for the answers `answers` finds
    /// ([`crate::waiting_runs`]). Without it a run that would wait fails.
    pub fn with_waiting_runs(
        mut self,
        runs: Arc<dyn WaitingRuns>,
        answers: Arc<dyn OwnerAnswers>,
    ) -> Self {
        self.waiting = Some(WaitingStores { runs, answers });
        self
    }

    /// Let a routine that is on do what its owner's trial of it drafted, kept
    /// in `permissions`. One that is off gets that when it is switched on.
    pub fn with_permissions(mut self, permissions: Arc<dyn RoutinePermissions>) -> Self {
        self.permissions = Some(permissions);
        self
    }

    /// Hear stop requests for runs in progress through `stops`, shared with
    /// the service that sends them. Without it, no stop reaches its runs.
    pub fn with_stops(mut self, stops: RunStops) -> Self {
        self.stops = stops;
        self
    }

    /// Admit Macro-funded model work (a model agent), open a leading agent's
    /// transcript, and announce the run. Programs without a leading agent
    /// start with none. Code's own AI calls are admitted by the API they call.
    async fn prepare(
        &self,
        action: &ScheduledAction,
        handle: &mut ExecutionHandle,
    ) -> Result<Option<ExecutionResource>> {
        let owner = action.owner_user()?.clone();
        let action_id = action.id.context("persisted action required")?;
        let program =
            RoutineProgram::from_task(&action.task).context("invalid routine task definition")?;
        // Eligibility re-check only: consent, scope, and membership. Spending
        // holds are reserved per provider send in the gateway, not here.
        handle.sponsorship = self
            .sponsorship
            .authorize_paid_send(action, handle.sponsorship.as_ref())
            .await?;
        let runs_model = program.agent_steps().into_iter().any(|step| {
            matches!(
                ResolvedTaskTarget::of(step),
                Ok(ResolvedTaskTarget::Model { .. })
            )
        });
        if runs_model {
            self.admission.admit(&owner, AiFeature::Automation).await?;
        }
        // Code reads when the routine last ran; without it, it reads none.
        handle.history = self
            .repo
            .run_history(&action_id)
            .await
            .inspect_err(|error| tracing::warn!(?error, "routine run history unavailable"))
            .unwrap_or_default();
        handle.preparation_started = true;
        self.runner.prepare(action, handle).await?;
        // Retain the resource even if publishing Started stalls or is cancelled.
        let resource = handle.resource.clone();
        handle.announced = true;
        self.live_updates
            .publish_update(ScheduledActionUpdate::Started {
                owner,
                action_id,
                chat_id: resource.as_ref().and_then(ExecutionResource::chat_id),
                resource: resource.clone(),
            })
            .await;
        Ok(resource)
    }

    async fn cancel(
        &self,
        action: &ScheduledAction,
        handle: &ExecutionHandle,
        error: &anyhow::Error,
    ) {
        if !handle.preparation_started
            || (handle.resource.is_none()
                && (error.is::<AiAdmissionError>() || error.is::<SponsorshipDenied>()))
        {
            return;
        }
        match tokio::time::timeout(CANCELLATION_TIMEOUT, self.runner.cancel(action, handle)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::warn!(?error, action_id=?action.id, "runner cancellation failed")
            }
            Err(error) => {
                tracing::warn!(?error, action_id=?action.id, "runner cancellation timed out")
            }
        }
    }

    /// The name of the routine a sub-routine follows, for its run's
    /// notification. A failed read only leaves the name out.
    async fn parent_name(&self, action: &ScheduledAction) -> Option<String> {
        let parent = action.parent_id()?;
        let read = tokio::time::timeout(BOOKKEEPING_TIMEOUT, self.repo.get_action(&parent)).await;
        match read {
            Ok(Ok(parent)) => parent.map(|parent| parent.name),
            Ok(Err(error)) => {
                tracing::warn!(?error, "could not read a sub-routine's parent");
                None
            }
            Err(_) => None,
        }
    }

    /// Record that run `run_id` of `action` starts under `key`.
    async fn begin(
        &self,
        action_id: Uuid,
        key: RunKey,
        run_id: Uuid,
        started_at: DateTime<Utc>,
        dry_run: Option<DryRun>,
    ) -> Result<BeginRun> {
        let run = NewRun {
            action_id,
            key,
            run_id,
            started_at,
            dry_run,
        };
        tokio::time::timeout(BOOKKEEPING_TIMEOUT, self.runs.begin(run))
            .await
            .context("recording a routine run timed out")?
    }

    /// The refusal of run `run_id` of `action`, which began and did nothing
    /// yet, once it was put off because its owner's runs in progress may still
    /// spend what is left of their daily limit. `None` when it goes on: it was
    /// admitted, or is refused for good when it is prepared.
    async fn put_off(&self, action: &ScheduledAction, run_id: Uuid) -> Option<anyhow::Error> {
        action.bot.as_ref()?;
        let refusal = self
            .sponsorship
            .authorize_paid_send(action, None)
            .await
            .err()?;
        if !matches!(refusal.downcast_ref(), Some(BotLimitReached::Reserved)) {
            return None;
        }

        let postponed = self.runs.postpone(run_id, Utc::now() + POSTPONED_FOR);
        match tokio::time::timeout(BOOKKEEPING_TIMEOUT, postponed).await {
            Ok(Ok(())) => Some(refusal),
            Ok(Err(error)) => {
                tracing::error!(?error, %run_id, "could not put a run off");
                None
            }
            Err(_) => {
                tracing::error!(%run_id, "putting a run off timed out");
                None
            }
        }
    }

    /// Record how the run ended and tell the observer. A store that fails
    /// leaves the run open until the routine's next one closes it.
    async fn finish(
        &self,
        action: &ScheduledAction,
        run_id: Uuid,
        finished: Option<FinishedRoutineRun>,
        result: &Result<()>,
    ) {
        let status = match result {
            Err(error) if error.is::<ExecutionCancelled>() || error.is::<RunStopped>() => {
                RunStatus::Cancelled
            }
            result => RunStatus::of(result),
        };
        let closed = self.runs.finish(run_id, status, Utc::now());
        let stopped = match tokio::time::timeout(BOOKKEEPING_TIMEOUT, closed).await {
            Ok(Ok(stopped)) => stopped,
            Ok(Err(error)) => {
                tracing::error!(?error, action_id = ?action.id, "failed to record how a run ended");
                false
            }
            Err(_) => {
                tracing::error!(action_id = ?action.id, "recording how a run ended timed out");
                false
            }
        };
        let Some(finished) = finished else {
            return;
        };
        match result {
            Err(error) if stopped => self
                .observer
                .stopped_after_failures(finished, error.to_string()),
            _ if action.bot.as_ref().is_some_and(|bot| bot.quiet) => {
                self.observer.quiet_run_finished(finished);
            }
            _ => self.observer.run_finished(finished),
        }
    }

    /// The owner's trial `run` of `action` ran to the end: a routine that is on
    /// already, such as one from before trials, may also do what it showed. It
    /// loses nothing: a trial shows one case, and the routine works by the
    /// others too. The claim is still held, so `action` is what it does.
    async fn allow_what_was_tried(&self, action: &ScheduledAction, run: Uuid) {
        let (Some(permissions), Some(bot), Some(id), true, Ok(owner)) = (
            &self.permissions,
            &action.bot,
            action.id,
            action.enabled,
            action.owner_user(),
        ) else {
            return;
        };
        let allowed = permissions.allow_also(owner, bot.bot_id, id, run);
        match tokio::time::timeout(BOOKKEEPING_TIMEOUT, allowed).await {
            Ok(Ok(())) => {}
            // It goes on asking, and another trial allows it.
            Ok(Err(error)) => tracing::error!(?error, action_id = %id, "could not allow a trial"),
            Err(_) => tracing::error!(action_id = %id, "allowing a trial timed out"),
        }
    }

    /// Give back a claim whose run never started.
    async fn give_back(&self, action_id: Uuid, token: ClaimToken) {
        let release = self.repo.release_action(&action_id, token);
        if !matches!(
            tokio::time::timeout(BOOKKEEPING_TIMEOUT, release).await,
            Ok(Ok(()))
        ) {
            tracing::error!(%action_id, "failed to release action claim");
        }
    }

    /// Stop what a failed run left behind and record how the run ended,
    /// everywhere but its history: that is returned.
    async fn settle(
        &self,
        action: &ScheduledAction,
        handle: &ExecutionHandle,
        trigger: RunTrigger,
        started_at: DateTime<Utc>,
        result: &Result<()>,
    ) -> ActionExecutionRecord {
        if let Err(error) = result {
            self.cancel(action, handle, error).await;
        }
        let parent_name = self.parent_name(action).await;
        let finished = finished_run(action, handle, parent_name, trigger, started_at, result);
        // Before the next firing is computed: the ones that came due
        // meanwhile are recorded from the stored one.
        self.finish(action, handle.session_id, finished, result)
            .await;
        execution_record(action, handle, started_at, result)
    }

    /// Close a run no event worker finalizes: how it ended, its history, the
    /// routine's next firing and the claim on the routine.
    async fn conclude(
        &self,
        action: &ScheduledAction,
        (id, token): (Uuid, ClaimToken),
        handle: &ExecutionHandle,
        trigger: RunTrigger,
        started_at: DateTime<Utc>,
        result: &Result<()>,
    ) {
        let record = self
            .settle(action, handle, trigger, started_at, result)
            .await;
        let end_time = record.end_time;
        let bookkeeping =
            async {
                let _ = self
                    .repo
                    .create_execution_record(record)
                    .await
                    .inspect_err(|error| {
                        tracing::error!(?error, action_id=?id, "failed to save execution record");
                    });
                let _ = self.repo.update_last_executed(&id, end_time).await.inspect_err(|error| {
                tracing::error!(?error, action_id=?id, "failed to update last executed time");
            });
                // A trial took no firing, so the next one stays as it was.
                if handle.dry_run {
                    return;
                }
                let _ = self
                    .repo
                    .update_next_run_at(&id)
                    .await
                    .inspect_err(|error| {
                        tracing::error!(?error, action_id=?id, "failed to update next run time");
                    });
            };
        if tokio::time::timeout(BOOKKEEPING_TIMEOUT, bookkeeping)
            .await
            .is_err()
        {
            tracing::error!(action_id=?id, "execution bookkeeping timed out");
        }
        // Always attempt fenced release, even after failed preparation or
        // stalled history persistence. Never retry model/tool execution.
        let release = self.repo.release_action(&id, token);
        match tokio::time::timeout(BOOKKEEPING_TIMEOUT, release).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::error!(?error, action_id=?id, "failed to release action claim")
            }
            Err(error) => tracing::error!(?error, action_id=?id, "claim release timed out"),
        }
        let _ = tokio::time::timeout(
            BOOKKEEPING_TIMEOUT,
            self.stopped(action, handle, result.is_ok()),
        )
        .await;
    }

    /// Close a run that was announced or established a transcript.
    async fn stopped(&self, action: &ScheduledAction, handle: &ExecutionHandle, is_success: bool) {
        if !handle.announced && handle.resource.is_none() {
            return;
        }
        if let (Ok(owner), Some(action_id)) = (action.owner_user(), action.id) {
            let resource = handle.resource.clone();
            self.live_updates
                .publish_update(ScheduledActionUpdate::Stopped {
                    owner: owner.clone(),
                    action_id,
                    chat_id: resource.as_ref().and_then(ExecutionResource::chat_id),
                    resource,
                    is_success,
                })
                .await;
        }
    }
}

const BOOKKEEPING_TIMEOUT: Duration = Duration::from_secs(10);
const CANCELLATION_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
#[error("scheduled action cancelled")]
struct ExecutionCancelled;

/// An event's run was put off: its events are pending again.
#[derive(Debug, thiserror::Error)]
#[error("the run was put off")]
struct PutOff;

/// What a stopped run's history says.
#[derive(Debug, thiserror::Error)]
#[error("Stopped")]
struct RunStopped;

/// Fail a run whose firing had already acted outside Rox, saying what it did.
fn refuse_repeat(acted_before: Vec<ExternalAction>) -> Result<()> {
    if acted_before.is_empty() {
        return Ok(());
    }
    Err(AlreadyActed(acted_before).into())
}

/// End `operation` as [`RunStopped`] once `watch` hears a stop of `run`.
/// Dropping it triggers local session guards, as a deadline does; the
/// caller cancels the runner's remote work separately.
async fn stoppable<T>(
    watch: StopWatch,
    run: Uuid,
    operation: impl Future<Output = Result<T>> + Send,
) -> Result<T> {
    tokio::select! {
        biased;
        () = watch.stopped(run) => Err(RunStopped.into()),
        result = operation => result,
    }
}

/// Bound preparation and execution by the claim's original deadline. Dropping
/// the operation triggers local session guards; bounded remote cancellation is
/// attempted separately before bookkeeping.
async fn bounded<T>(
    deadline: DateTime<Utc>,
    cancellation: impl Future<Output = ()> + Send,
    operation: impl Future<Output = Result<T>> + Send,
) -> Result<T> {
    let remaining = (deadline - Utc::now()).to_std().unwrap_or_default();
    anyhow::ensure!(!remaining.is_zero(), "scheduled action deadline exceeded");
    tokio::select! {
        biased;
        _ = cancellation => Err(ExecutionCancelled.into()),
        _ = tokio::time::sleep(remaining) => anyhow::bail!("scheduled action deadline exceeded"),
        result = operation => result,
    }
}

fn finished_run(
    action: &ScheduledAction,
    handle: &ExecutionHandle,
    parent_name: Option<String>,
    trigger: RunTrigger,
    started_at: DateTime<Utc>,
    result: &Result<()>,
) -> Option<FinishedRoutineRun> {
    let program = RoutineProgram::from_task(&action.task);
    let target = match &program {
        Ok(program) => match program.agent_steps().first() {
            Some(step) => match ResolvedTaskTarget::of(step) {
                Ok(ResolvedTaskTarget::Model { .. }) => RunTarget::Model,
                Ok(ResolvedTaskTarget::Agent { .. }) => RunTarget::Agent,
                Err(_) => RunTarget::Unknown,
            },
            None => RunTarget::Steps,
        },
        Err(_) => RunTarget::Unknown,
    };
    let end = match result {
        Ok(()) => RunEnd::Succeeded,
        Err(error) if error.is::<ExecutionCancelled>() => RunEnd::Interrupted,
        Err(error) if error.is::<RunStopped>() => RunEnd::Stopped,
        // Its owner paused the bot themselves.
        Err(error) if matches!(error.downcast_ref(), Some(RunHalted::BotPaused)) => RunEnd::Stopped,
        Err(error) => match error.downcast_ref::<AiAdmissionError>() {
            Some(AiAdmissionError::Denied(_)) => RunEnd::AiLimitReached,
            // Sponsorship denial pauses the paid schedule at the gate and
            // ends this run as an AI limit outcome.
            _ if error.is::<SponsorshipDenied>() => RunEnd::AiLimitReached,
            _ if error.is::<BotLimitReached>() => RunEnd::AiLimitReached,
            _ if matches!(error.downcast_ref(), Some(RunHalted::SpendCapReached)) => {
                RunEnd::AiLimitReached
            }
            _ => RunEnd::Failed,
        },
    };
    let apps_to_connect = match result {
        Err(error) => match error.downcast_ref::<RoutineAppsError>() {
            Some(RoutineAppsError::NotConnected(apps)) => apps.clone(),
            _ => Vec::new(),
        },
        Ok(()) => Vec::new(),
    };
    Some(FinishedRoutineRun {
        owner: action.owner_user().ok()?.clone(),
        routine_id: action.id?,
        run_id: handle.session_id,
        bot: action.bot.as_ref().map(|bot| bot.bot_id),
        routine_name: action.name.clone(),
        parent_name,
        trigger,
        target,
        end,
        error: result.as_ref().err().map(ToString::to_string),
        duration: Utc::now() - started_at,
        apps_to_connect,
        dry_run: handle.dry_run,
    })
}

fn execution_record(
    action: &ScheduledAction,
    handle: &ExecutionHandle,
    started_at: DateTime<Utc>,
    result: &Result<()>,
) -> ActionExecutionRecord {
    let resource = handle.resource.clone();
    let end_time = Utc::now();
    ActionExecutionRecord {
        id: Some(handle.session_id),
        action_id: action.id.expect("claimed actions are persisted"),
        resource_id: resource.as_ref().map(|resource| resource.id.clone()),
        start_time: started_at,
        end_time,
        is_success: result.is_ok(),
        result: serde_json::to_value(
            ExecutionResult::new(resource, result.as_ref().err().map(ToString::to_string))
                .with_steps(
                    handle.steps.clone(),
                    handle
                        .configuration_revision
                        .unwrap_or(action.configuration_revision),
                )
                .with_run(handle.run.clone())
                .with_stopped(result.as_ref().is_err_and(|error| error.is::<RunStopped>())),
        )
        .expect("execution metadata is JSON serializable"),
        created_at: end_time,
    }
}

impl<Rpo, Live, Runner> ScheduledActionExecutor for InProcessExecutor<Rpo, Live, Runner>
where
    Rpo: ScheduledActionRepo,
    Live: ScheduledActionLiveUpdate,
    Runner: ScheduledAgentRunner,
{
    async fn execute_action(&self, action: ScheduledAction) -> Result<InProgressExecution> {
        self.start(action, Start::Now).await
    }

    async fn execute_confirmed(
        &self,
        action: ScheduledAction,
        confirmation: Uuid,
    ) -> Result<InProgressExecution> {
        self.start(action, Start::Confirmed(confirmation)).await
    }

    async fn execute_trial(
        &self,
        action: ScheduledAction,
        trial: NewDryRun,
        request: TrialRequest,
    ) -> Result<InProgressExecution> {
        if request.expected_revision != action.configuration_revision {
            return Err(ActionPolicyError::UpdateConflict.into());
        }
        anyhow::ensure!(!trial.by_person, "preview cannot grant consent");
        self.start(action, Start::Trial(Box::new(trial), Some(request)))
            .await
    }

    async fn execute_dry_run(
        &self,
        action: ScheduledAction,
        dry_run: NewDryRun,
    ) -> Result<InProgressExecution> {
        self.start(action, Start::Trial(Box::new(dry_run), None))
            .await
    }
}

/// How a run that no event started was asked for.
enum Start {
    /// It is due, or its owner started it by hand.
    Now,
    Trial(Box<NewDryRun>, Option<TrialRequest>),
    /// Its owner confirmed its plan under this id.
    Confirmed(Uuid),
}

impl<Rpo, Live, Runner> InProcessExecutor<Rpo, Live, Runner>
where
    Rpo: ScheduledActionRepo,
    Live: ScheduledActionLiveUpdate,
    Runner: ScheduledAgentRunner,
{
    /// Return once a versioned preview is admitted, or another run is prepared.
    async fn start(&self, action: ScheduledAction, start: Start) -> Result<InProgressExecution> {
        let (trial, confirmation, request) = match start {
            Start::Now => (None, None, None),
            Start::Trial(trial, request) => (Some(trial), None, request),
            Start::Confirmed(confirmation) => (None, Some(confirmation), None),
        };
        action.owner_user()?;
        anyhow::ensure!(!self.cancellation.is_cancelled(), "executor is stopping");
        let id = action.id.context("persisted action required")?;
        let initial_grant = self.sponsorship.authorize_queue_start(&action).await?;
        let start_time = Utc::now();
        let deadline = start_time + MAX_ACTION_TIME;
        // The claim is fenced to `next_run_at`, so a run started once it is
        // due consumes that firing, whoever started it.
        // One its owner confirmed is that confirmation's run and no firing's.
        let due = action
            .next_run_at
            .filter(|at| *at <= start_time && confirmation.is_none());
        let dry_run = match &trial {
            Some(trial) => Some(DryRun {
                by_person: trial.by_person,
                definition: DefinitionDigest::of(&action.task, &action.trigger)?,
            }),
            None => None,
        };

        // Track preparation too: cancellation of an HTTP request must not leak
        // a claim or abandon a run after creating its resource.
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let executor = self.clone();
        // The run outlives the request that started it; keep it on that trace.
        let span = tracing::info_span!("routine.execute", action_id = %id);
        let run = async move {
            let firing = match (&trial, due) {
                // A trial takes no firing, whatever is due.
                (Some(trial), _) => match &trial.event {
                    Some(event) => RoutineRun::Event(event),
                    None => RoutineRun::Manual {
                        requested_at: start_time,
                    },
                },
                (None, Some(scheduled_for)) => RoutineRun::Scheduled { scheduled_for },
                (None, None) => RoutineRun::Manual {
                    requested_at: start_time,
                },
            };
            // Listen before claiming: a stop can name the run once its claim
            // is stored.
            let watch = executor.stops.watch();
            let claim = bounded(deadline, executor.cancellation.cancelled(), async {
                if let Some(trial) = dry_run {
                    if let Some(request) = request {
                        return executor
                            .repo
                            .admit_trial(id, request, trial.definition, start_time)
                            .await;
                    }
                    return executor
                        .repo
                        .claim_dry_run(&id, action.configuration_revision)
                        .await
                        .map(TrialAdmission::Started);
                }
                executor
                    .repo
                    .claim_action(&id, action.configuration_revision, action.next_run_at)
                    .await
                    .map(TrialAdmission::Started)
            })
            .await;
            let receipt = |run_id| InProgressExecution {
                action_id: id,
                chat_id: None,
                resource: None,
                run_id: Some(run_id),
            };
            let token = match claim {
                Ok(TrialAdmission::Started(token)) => token,
                Ok(TrialAdmission::Replay(run_id)) => {
                    let _ = ready_tx.send(Ok(receipt(run_id)));
                    return;
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            // Recorded before the firing is consumed: a firing given back is
            // taken over by its next attempt, and one that ran is not run again.
            let key = match (dry_run, confirmation) {
                // A trial on an event is not that event's run.
                (Some(_), _) => RunKey::Manual(token.as_uuid()),
                (None, Some(confirmation)) => RunKey::Confirmed(confirmation),
                (None, None) => RunKey::of(&firing, token.as_uuid()),
            };
            // Versioned previews were recorded atomically with their claim.
            let begun = if request.is_some() {
                Ok(BeginRun::Started)
            } else {
                executor
                    .begin(id, key, token.as_uuid(), start_time, dry_run)
                    .await
            };
            let acted_before = match begun {
                Ok(BeginRun::Started) => Vec::new(),
                Ok(BeginRun::ActedBefore(actions)) => actions,
                Ok(BeginRun::AlreadyRan) if confirmation.is_some() => {
                    executor.give_back(id, token).await;
                    let _ = ready_tx.send(Err(ActionPolicyError::PlanAlreadyRan.into()));
                    return;
                }
                Ok(BeginRun::AlreadyRan) => {
                    // Its time was never moved on; do that now.
                    if let Err(error) = executor.repo.update_next_run_at(&id).await {
                        tracing::error!(?error, action_id = %id, "failed to pass a firing that ran");
                    }
                    executor.give_back(id, token).await;
                    let _ = ready_tx.send(Err(AlreadyRunningError { action_id: id }.into()));
                    return;
                }
                Err(error) => {
                    tracing::error!(?error, action_id = %id, "failed to record a run");
                    executor.give_back(id, token).await;
                    let _ = ready_tx.send(Err(anyhow::anyhow!(
                        "Couldn't start this run; it will be retried if it was scheduled."
                    )));
                    return;
                }
            };
            // Put off before its firing is consumed: it is tried again soon.
            if matches!(firing, RoutineRun::Scheduled { .. })
                && acted_before.is_empty()
                && let Some(refusal) = executor.put_off(&action, token.as_uuid()).await
            {
                let _ = ready_tx.send(Err(refusal));
                return;
            }
            // Consume a scheduled firing before anything runs. If this process
            // dies mid-run, its claim goes stale and the poller would otherwise
            // find the same firing due and repeat every step's side effects;
            // a lost firing beats a doubled one.
            if matches!(firing, RoutineRun::Scheduled { .. }) {
                let consumed = tokio::time::timeout(
                    BOOKKEEPING_TIMEOUT,
                    executor.repo.update_next_run_at(&id),
                )
                .await;
                if !matches!(consumed, Ok(Ok(()))) {
                    // Running anyway would leave the firing due, so a failed
                    // run bookkeeping later could repeat every step. Give the
                    // claim back untouched; the poller retries the firing.
                    tracing::error!(action_id = %id, "failed to consume the scheduled firing");
                    executor.give_back(id, token).await;
                    let _ = ready_tx.send(Err(anyhow::anyhow!(
                        "Couldn't start this scheduled run; it will be retried."
                    )));
                    return;
                }
            }
            // Return the durable id before preparation. Even a preparation
            // failure is then inspectable and retrying cannot run it twice.
            let mut ready_tx = if request.is_some() {
                let _ = ready_tx.send(Ok(receipt(token.as_uuid())));
                None
            } else {
                Some(ready_tx)
            };
            let waits_for_events =
                action.trigger.event_filters().is_some() && !action.trigger.has_schedule();
            let mut handle = ExecutionHandle {
                firing: Some(match dry_run {
                    Some(_) => trigger_context::origin::RoutineCause::Manual,
                    None => firing.cause(),
                }),
                configuration_revision: Some(action.configuration_revision),
                dry_run: dry_run.is_some(),
                tried_by_owner: dry_run.is_some_and(|trial| trial.by_person),
                sample_event: dry_run.is_some() && waits_for_events && firing.event().is_none(),
                turn_started_at: start_time,
                sponsorship: initial_grant,
                deadline: Some(deadline),
                ..ExecutionHandle::for_run(token)
            };
            let execution = async {
                refuse_repeat(acted_before)?;
                let resource = executor.prepare(&action, &mut handle).await?;
                if let Some(ready_tx) = ready_tx.take() {
                    let _ = ready_tx.send(Ok(InProgressExecution {
                        action_id: id,
                        chat_id: resource.as_ref().and_then(ExecutionResource::chat_id),
                        resource,
                        run_id: Some(token.as_uuid()),
                    }));
                }
                // Eligibility re-check only; the gateway reserves the hold for
                // each provider send itself.
                handle.sponsorship = executor
                    .sponsorship
                    .authorize_paid_send(&action, handle.sponsorship.as_ref())
                    .await?;
                executor.runner.run(&action, &mut handle, firing).await
            };
            let result = bounded(
                deadline,
                executor.cancellation.cancelled(),
                stoppable(watch, token.as_uuid(), execution),
            )
            .await;
            let Some(result) = executor.unless_it_waits(&action, &handle, result).await else {
                return;
            };
            let trigger = match firing {
                RoutineRun::Scheduled { .. } => RunTrigger::Scheduled,
                _ => RunTrigger::Manual,
            };
            if result.is_ok() && handle.tried_by_owner {
                executor
                    .allow_what_was_tried(&action, token.as_uuid())
                    .await;
            }
            executor
                .conclude(&action, (id, token), &handle, trigger, start_time, &result)
                .await;
            if let Err(error) = result {
                // The error can quote step content; it is kept in the
                // owner's run history, not in logs.
                tracing::error!(action_id = %id, "scheduled action execution failed");
                if let Some(ready_tx) = ready_tx {
                    let _ = ready_tx.send(Err(error));
                }
            }
        };
        self.tracker.spawn(run.instrument(span));
        ready_rx
            .await
            .context("failed to prepare scheduled action resource")?
    }
}

impl<Rpo, Live, Runner> EventExecutor for InProcessExecutor<Rpo, Live, Runner>
where
    Rpo: ScheduledActionRepo,
    Live: ScheduledActionLiveUpdate,
    Runner: ScheduledAgentRunner,
{
    async fn execute(
        &self,
        run: &ClaimedEventRun,
        cancellation: impl Future<Output = ()> + Send,
    ) -> EventExecutionResult {
        let deadline = run.deadline.min(run.started_at + MAX_ACTION_TIME);
        let mut handle = ExecutionHandle {
            firing: Some(RoutineRun::Event(&run.run).cause()),
            configuration_revision: Some(run.action.configuration_revision),
            joined_events: run.joined.clone(),
            deadline: Some(deadline),
            turn_started_at: run.started_at,
            ..ExecutionHandle::for_run(run.token)
        };
        let shutdown = async {
            tokio::select! {
                _ = self.cancellation.cancelled() => {},
                _ = cancellation => {},
            }
        };
        let execution = async {
            let begun = self
                .begin(
                    run.run.pending.action_id,
                    RunKey::of(&RoutineRun::Event(&run.run), run.token.as_uuid()),
                    run.token.as_uuid(),
                    run.started_at,
                    None,
                )
                .await?;
            match begun {
                BeginRun::Started => {
                    if self
                        .put_off(&run.action, run.token.as_uuid())
                        .await
                        .is_some()
                    {
                        return Err(PutOff.into());
                    }
                }
                BeginRun::ActedBefore(actions) => refuse_repeat(actions)?,
                BeginRun::AlreadyRan => anyhow::bail!("this event already ran its routine"),
            }
            handle.sponsorship = self.sponsorship.authorize_queue_start(&run.action).await?;
            self.prepare(&run.action, &mut handle).await?;
            // Eligibility re-check only; provider sends reserve their own holds.
            handle.sponsorship = self
                .sponsorship
                .authorize_paid_send(&run.action, handle.sponsorship.as_ref())
                .await?;
            self.runner
                .run(&run.action, &mut handle, RoutineRun::Event(&run.run))
                .await
        };
        let result = bounded(
            deadline,
            shutdown,
            stoppable(self.stops.watch(), run.token.as_uuid(), execution),
        )
        .await;
        let unfinished = |unfinished| EventExecutionResult {
            outcome: EventRunOutcome::Interrupted,
            record: None,
            unfinished: Some(unfinished),
        };
        if result.as_ref().is_err_and(|error| error.is::<PutOff>()) {
            return unfinished(Unfinished::Postponed);
        }
        let Some(result) = self.unless_it_waits(&run.action, &handle, result).await else {
            return unfinished(Unfinished::WaitsForOwner);
        };
        let trigger = RunTrigger::Event(run.run.pending.event.event_name());
        let record = self
            .settle(&run.action, &handle, trigger, run.started_at, &result)
            .await;
        let _ = tokio::time::timeout(
            BOOKKEEPING_TIMEOUT,
            self.stopped(&run.action, &handle, result.is_ok()),
        )
        .await;
        // No claim/release or history writes here: the worker finalizes with
        // run.token in the same transaction as the terminal queue transition.
        event_result(&result, record)
    }
}

/// How an event's run that ended with `result` is finalized.
fn event_result(result: &Result<()>, record: ActionExecutionRecord) -> EventExecutionResult {
    EventExecutionResult {
        outcome: match result {
            Ok(()) => EventRunOutcome::Succeeded,
            // A stop ends the event's run for good, as an interruption
            // does; replicas built before stops read the same outcome.
            Err(error) if error.is::<ExecutionCancelled>() || error.is::<RunStopped>() => {
                EventRunOutcome::Interrupted
            }
            Err(_) => EventRunOutcome::Failed,
        },
        record: Some(record),
        unfinished: None,
    }
}
