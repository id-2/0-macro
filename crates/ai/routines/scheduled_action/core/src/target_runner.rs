//! Run a routine's agent step without taking over session authorization or runtime policy.

use std::{sync::Arc, time::Duration};

use agent_runtime_protocol_core::action::AgentActionId;
use agent_session_core::{
    model::{AgentSessionId, SessionSource},
    routines::{
        PrepareRoutineSession, PromptRoutineSession, RoutineActionStatus, RoutinePendingReason,
        RoutineSessionAction, RoutineSessionError, RoutineSessions, ValidateRoutineSession,
    },
};
use ai_admission::bot_runs::in_session;
use anyhow::{Context, Result};
use bot_id::BotId;
use bots_core::models::AgentMcpServer;
use chrono::{DateTime, Utc};
use routine_program::AgentStep;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use trigger_context::{TriggerContext, TriggerOrigin};

use super::{
    bot_limits::BotLimitKeeper,
    execution::ExecutionHandle,
    models::{
        ExecutionResource, ExecutionResourceType, MAX_ACTION_TIME, ResolvedTaskTarget,
        RoutineAppsError, RoutineToolsUnavailable, ScheduledAction,
    },
    ports::{RoutineAgents, RoutineExtensionTools, RoutineSkills},
    run_lifecycle::{NoRunLog, RunHalted, RunLog},
    sponsorship::{BindingSigner, SponsoredRun, SponsoredRuns, SponsorshipBindingToken},
    waiting_runs::{OwnerAnswers, RunContinuations, SessionReplies, WaitsForOwner},
};

const INITIAL_POLL_DELAY: Duration = Duration::from_secs(1);
const MAX_POLL_DELAY: Duration = Duration::from_secs(10);
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_STATUS_FAILURES: u8 = 5;

/// Executes agent steps through the agent-session domain.
/// The shared executor bounds preparation and polling by its original deadline,
/// drops in-flight reads on timeout/shutdown, and invokes `cancel` separately.
pub struct TargetRunner<Sessions> {
    sessions: Arc<Sessions>,
    sponsored: Option<SponsoredRunBinder>,
    runs: Arc<dyn RunLog>,
    limits: Option<Arc<BotLimitKeeper>>,
    answers: Option<Arc<dyn OwnerAnswers>>,
    skills: Option<Arc<dyn RoutineSkills>>,
    tools: Option<Arc<dyn RoutineExtensionTools>>,
}

/// Where a sponsored step's run is recorded as open, and what signs the
/// binding its brain calls present.
struct SponsoredRunBinder {
    runs: Arc<dyn SponsoredRuns>,
    signer: BindingSigner,
}

impl<Sessions> TargetRunner<Sessions> {
    /// A runner that cannot run sponsored steps: one refuses rather than
    /// letting its brain calls fall back to another payer.
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self {
            sessions,
            sponsored: None,
            runs: Arc::new(NoRunLog),
            limits: None,
            answers: None,
            skills: None,
            tools: None,
        }
    }

    /// Let agent steps call the extension tools they name, checked against
    /// what `tools` lists for the owner before each step's session opens.
    /// Without it a step that names a tool fails.
    #[must_use]
    pub fn with_extension_tools(mut self, tools: Arc<dyn RoutineExtensionTools>) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Say in `runs` when a run waits for its owner's answer.
    #[must_use]
    pub fn with_run_log(mut self, runs: Arc<dyn RunLog>) -> Self {
        self.runs = runs;
        self
    }

    /// End a run whose agent asked its owner something as waiting for the
    /// answer, which `answers` finds.
    #[must_use]
    pub fn with_owner_answers(mut self, answers: Arc<dyn OwnerAnswers>) -> Self {
        self.answers = Some(answers);
        self
    }

    /// Stop a run that `limits` admitted once it spent what was set aside for
    /// it.
    #[must_use]
    pub fn with_bot_limits(mut self, limits: Arc<BotLimitKeeper>) -> Self {
        self.limits = Some(limits);
        self
    }

    /// Give each agent step the skills bound to its routine, resolved when
    /// the step's session is prepared.
    #[must_use]
    pub fn with_skills(mut self, skills: Arc<dyn RoutineSkills>) -> Self {
        self.skills = Some(skills);
        self
    }

    /// Charge sponsored steps' brain calls to their schedule's payer: each
    /// such step opens a server-side run record in `runs` for its deadline,
    /// hands its runtime a binding `signer` mints for that run, and closes
    /// the record once the step ends or is cancelled.
    #[must_use]
    pub fn with_sponsored_runs(
        mut self,
        runs: Arc<dyn SponsoredRuns>,
        signer: BindingSigner,
    ) -> Self {
        self.sponsored = Some(SponsoredRunBinder { runs, signer });
        self
    }
}

impl<Sessions: RoutineSessions> RoutineAgents for TargetRunner<Sessions> {
    async fn prepare(
        &self,
        action: &ScheduledAction,
        step: &AgentStep,
        apps: &[AgentMcpServer],
        handle: &mut ExecutionHandle,
    ) -> Result<()> {
        let owner = action.owner_user()?;
        let (bot_id, model) = ResolvedTaskTarget::of(step)?.session_target();
        // Before any session: a tool the owner no longer has fails the step.
        self.require_tools(owner, step).await?;
        // Recorded before any await, so cleanup reaches a partially prepared session.
        handle.agent = Some(bot_id);
        let identity = session_action(owner, handle, bot_id);
        // Resolved now, not when the routine was saved: the run uses the
        // bindings as they stand, and a skill failing its digest check or
        // turned off for the bot is left out. Nothing is prepared when they
        // cannot be read.
        let instructions = match (&self.skills, action.id) {
            (Some(skills), Some(routine)) => skills
                .bound_instructions(owner, bot_id, routine)
                .await
                .context("could not resolve the routine's bound skills")?,
            _ => None,
        };
        let session = PrepareRoutineSession {
            parent_session_id: None,
            reasoning_effort: None,
            billing: Default::default(),
            instructions,
            selection: ValidateRoutineSession {
                owner: identity.owner.clone(),
                bot_id,
                model: model.map(str::to_owned),
                mcp_servers: apps.to_vec(),
            },
            session_id: identity.session_id,
            source: SessionSource::Routine,
            visibility: action.run_visibility.into(),
            origin: match (action.id, handle.firing) {
                (Some(routine), Some(firing)) => TriggerOrigin::Routine { routine, firing },
                _ => TriggerOrigin::Unknown,
            },
        };
        let prepared = in_session(handle.session_id, self.sessions.prepare(session)).await;
        match prepared {
            Ok(prepared) if prepared.session_id == identity.session_id => {
                retain_resource(handle);
                // A routine session is offered only the extension tools bound
                // here; with none bound it gets none. A failed bind leaves the
                // session to the executor's cleanup.
                if let Some(tools) = self.tools.as_ref().filter(|_| !step.tools.is_empty()) {
                    tools
                        .bind(identity.session_id.as_uuid(), &step.tools)
                        .await
                        .context("could not bind the step's extension tools")?;
                }
                Ok(())
            }
            Ok(_) => Err(RoutineSessionError::SessionMismatch.into()),
            // A definitive admission refusal created no session. Preserve the
            // shared type for HTTP mapping and resource-free executor cleanup.
            Err(RoutineSessionError::Admission(error)) => Err(error.into()),
            // Refused over the routine's apps, before any session: name them.
            Err(RoutineSessionError::AppNotConnected) => {
                Err(RoutineAppsError::NotConnected(app_names(apps)).into())
            }
            Err(RoutineSessionError::AppsUnsupported) => {
                Err(RoutineAppsError::Unsupported(app_names(apps)).into())
            }
            Err(error) => {
                // ModelMismatch proves the requested owner/session was established.
                // Other ambiguous failures may have persisted it too; a safe,
                // owner-checked snapshot can establish existence, never replay prepare.
                let uncertain = matches!(
                    error,
                    RoutineSessionError::OperationFailed
                        | RoutineSessionError::RuntimeUnavailable
                        | RoutineSessionError::SessionMismatch
                );
                if error == RoutineSessionError::ModelMismatch
                    || (uncertain
                        && matches!(
                            tokio::time::timeout(STATUS_TIMEOUT, self.sessions.status(identity))
                                .await,
                            Ok(Ok(_))
                        ))
                {
                    retain_resource(handle);
                }
                Err(error.into())
            }
        }
    }

    async fn run(
        &self,
        owner: &RoxUserIdStr<'static>,
        handle: &ExecutionHandle,
        prompt: String,
        context: Option<TriggerContext>,
    ) -> Result<()> {
        let bot_id = handle.agent.context("agent session was not prepared")?;
        let resource = handle
            .resource
            .as_ref()
            .context("agent session was not prepared")?;
        anyhow::ensure!(
            resource.resource_type == ExecutionResourceType::Agent
                && resource.id == handle.session_id.to_string(),
            "expected prepared agent session"
        );
        let identity = session_action(owner, handle, bot_id);
        let Some(binding) = self.open_sponsored_run(handle, bot_id).await? else {
            return self.deliver(identity, handle, prompt, context, None).await;
        };
        let result = self
            .deliver(identity, handle, prompt, context, Some(binding))
            .await;
        // Ended either way: unbound brain calls for this agent go back to
        // their ordinary payer. A run cut short is closed by `cancel`.
        self.close_sponsored_run(handle).await;
        result
    }

    async fn cancel(&self, owner: &RoxUserIdStr<'static>, handle: &ExecutionHandle) -> Result<()> {
        // Also stop partially prepared sessions; resource may still be None.
        let Some(bot_id) = handle.agent else {
            return Ok(());
        };
        let stopped = self
            .sessions
            .cancel(session_action(owner, handle, bot_id))
            .await;
        // After the stop, so no brain call of the stopped turn outlives its
        // record; closed even when the stop failed.
        self.close_sponsored_run(handle).await;
        stopped?;
        Ok(())
    }
}

impl<Sessions> TargetRunner<Sessions> {
    /// Every extension tool `step` names must be listed for `owner` now:
    /// installed, enabled and granted. Otherwise the step fails with the
    /// missing ones named. Each call is checked again when it runs.
    async fn require_tools(&self, owner: &RoxUserIdStr<'static>, step: &AgentStep) -> Result<()> {
        if step.tools.is_empty() {
            return Ok(());
        }
        let available = match &self.tools {
            Some(tools) => tools
                .available(owner, &step.tools)
                .await
                .context("could not list the owner's extension tools")?,
            None => Vec::new(),
        };
        let missing: Vec<String> = step
            .tools
            .iter()
            .filter(|tool| !available.contains(tool))
            .cloned()
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(RoutineToolsUnavailable(missing).into())
        }
    }
}

impl<Sessions: RoutineSessions> TargetRunner<Sessions> {
    /// Deliver the step's one prompt, with its payer binding when sponsored,
    /// and wait for its outcome.
    async fn deliver(
        &self,
        identity: RoutineSessionAction,
        handle: &ExecutionHandle,
        prompt: String,
        context: Option<TriggerContext>,
        sponsorship_binding: Option<SponsorshipBindingToken>,
    ) -> Result<()> {
        // Read before the agent starts: a run whose cap is unknown never does.
        let run_id = identity.session_id.as_uuid();
        let cap = self.cap(run_id).await?;
        let prompt = PromptRoutineSession {
            action: identity.clone(),
            prompt,
            context,
            withhold_content: false,
            sponsorship_binding,
        };
        let accepted = in_session(run_id, self.sessions.prompt(prompt)).await?;
        if accepted.action_id != identity.action_id {
            return Err(RoutineSessionError::PromptDeliveryUnknown.into());
        }
        self.await_completion(identity, cap, handle.turn_started_at)
            .await
    }

    /// The most run `run_id` may spend; `None` without a limit.
    async fn cap(&self, run_id: Uuid) -> Result<Option<i64>> {
        match &self.limits {
            Some(limits) => limits.run_cap(run_id).await,
            None => Ok(None),
        }
    }

    /// The wait of a run whose turn, started at `since`, ended with something
    /// its owner has to answer or its agent has to hear.
    async fn wait_for_owner(
        &self,
        run_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Option<WaitsForOwner>> {
        let Some(answers) = &self.answers else {
            return Ok(None);
        };
        let asked = tokio::time::timeout(STATUS_TIMEOUT, answers.of_run(run_id, since))
            .await
            .context("reading what a run asked timed out")??;
        Ok(WaitsForOwner::of(&asked))
    }

    /// Whether a run whose bot is paused is between two steps: `begun` keeps
    /// the tool calls made by when the pause was seen, and a later one means
    /// the step in progress then is over. That later call acts on nothing: a
    /// paused bot is refused everything but reading.
    async fn at_paused_boundary(
        &self,
        identity: &RoutineSessionAction,
        begun: &mut Option<u32>,
    ) -> bool {
        let run_id = identity.session_id.as_uuid();
        let paused = tokio::time::timeout(STATUS_TIMEOUT, self.runs.is_bot_paused(run_id));
        if !matches!(paused.await, Ok(Ok(true))) {
            *begun = None;
            return false;
        }
        let Ok(activity) = self.sessions.activity(identity.clone()).await else {
            return false;
        };
        activity.tool_calls > *begun.get_or_insert(activity.tool_calls)
    }

    /// Record a sponsored step's run as open until its deadline and mint its
    /// binding; `None` for a step no sponsorship pays for.
    async fn open_sponsored_run(
        &self,
        handle: &ExecutionHandle,
        bot_id: BotId,
    ) -> Result<Option<SponsorshipBindingToken>> {
        let Some(grant) = &handle.sponsorship else {
            return Ok(None);
        };
        let binder = self
            .sponsored
            .as_ref()
            .context("sponsored routine steps cannot be bound to their payer here")?;
        let run = SponsoredRun {
            run_id: handle.session_id,
            scheduled_action_id: grant.job_id,
            bot_id,
            payer: grant.payer_user_id.to_string(),
            terms_version: grant.terms_version,
            membership_generation: grant.membership_generation,
            expires_at: handle
                .deadline
                .unwrap_or_else(|| Utc::now() + MAX_ACTION_TIME),
        };
        binder
            .runs
            .open(&run)
            .await
            .context("could not open the sponsored run")?;
        Ok(Some(binder.signer.mint(&run)))
    }

    /// Close the sponsored run a step opened, if it is one. A failure leaves
    /// the record to lapse at its deadline.
    async fn close_sponsored_run(&self, handle: &ExecutionHandle) {
        let (Some(binder), Some(_)) = (&self.sponsored, &handle.sponsorship) else {
            return;
        };
        if let Err(error) = binder.runs.close(handle.session_id).await {
            tracing::warn!(?error, run_id = %handle.session_id, "could not close a sponsored run");
        }
    }

    /// Record whether the run waits for its owner; the next poll tries again
    /// when that fails. Whether it was recorded.
    async fn say_waiting(&self, identity: &RoutineSessionAction, waiting: bool) -> bool {
        // A run's id is its session's.
        let run_id = identity.session_id.as_uuid();
        let said = tokio::time::timeout(STATUS_TIMEOUT, self.runs.set_waiting(run_id, waiting));
        match said.await {
            Ok(Ok(())) => true,
            _ => {
                tracing::warn!(%run_id, waiting, "could not record that a run waits for its owner");
                false
            }
        }
    }

    /// Whether run `run_id` spent its `cap`. Usage is recorded as each of the
    /// agent's steps ends, so this turns true between steps.
    async fn cap_reached(&self, run_id: Uuid, cap: i64) -> Result<bool> {
        let limits = self.limits.as_ref().context("a capped run has a limit")?;
        let spent = tokio::time::timeout(STATUS_TIMEOUT, limits.spent(run_id))
            .await
            .context("reading what a run spent timed out")??;
        Ok(spent >= cap)
    }

    /// Wait for the action to end, stopping at `cap` when the run has one and
    /// after the step in progress when its bot is paused. An action whose
    /// agent asked its owner something since `since` ends as
    /// [`WaitsForOwner`].
    async fn await_completion(
        &self,
        identity: RoutineSessionAction,
        cap: Option<i64>,
        since: DateTime<Utc>,
    ) -> Result<()> {
        let mut delay = INITIAL_POLL_DELAY;
        let mut failures = 0;
        let mut unread_spend = 0;
        let mut waiting = false;
        let mut calls_when_paused = None;
        loop {
            // Snapshot immediately: a fast runtime may finish before prompt returns.
            // No detached tasks or fresh execution deadline: the executor's remaining
            // budget bounds this entire loop, including each read and backoff sleep.
            let status =
                tokio::time::timeout(STATUS_TIMEOUT, self.sessions.status(identity.clone()))
                    .await
                    .unwrap_or(Err(RoutineSessionError::OperationFailed));
            match status {
                Ok(RoutineActionStatus::Succeeded) => {
                    match self
                        .wait_for_owner(identity.session_id.as_uuid(), since)
                        .await
                    {
                        Ok(None) => return Ok(()),
                        Ok(Some(wait)) => return Err(wait.into()),
                        Err(error) => {
                            failures += 1;
                            if failures >= MAX_STATUS_FAILURES {
                                return Err(error);
                            }
                        }
                    }
                }
                Ok(RoutineActionStatus::Failed(reason)) => {
                    anyhow::bail!("initial agent action failed: {reason:?}");
                }
                Ok(RoutineActionStatus::Pending(reason)) => {
                    failures = 0;
                    let waits = matches!(
                        reason,
                        RoutinePendingReason::Permission | RoutinePendingReason::Elicitation
                    );
                    if waits != waiting && self.say_waiting(&identity, waits).await {
                        waiting = waits;
                    }
                    if self
                        .at_paused_boundary(&identity, &mut calls_when_paused)
                        .await
                    {
                        return Err(RunHalted::BotPaused.into());
                    }
                    if let Some(cap) = cap {
                        match self.cap_reached(identity.session_id.as_uuid(), cap).await {
                            Ok(true) => return Err(RunHalted::SpendCapReached.into()),
                            Ok(false) => unread_spend = 0,
                            // A run nobody can hold to its cap doesn't go on.
                            Err(error) => {
                                unread_spend += 1;
                                if unread_spend >= MAX_STATUS_FAILURES {
                                    return Err(error);
                                }
                            }
                        }
                    }
                }
                Err(error) => {
                    failures += 1;
                    if !matches!(
                        error,
                        RoutineSessionError::OperationFailed
                            | RoutineSessionError::RuntimeUnavailable
                    ) || failures >= MAX_STATUS_FAILURES
                    {
                        return Err(error.into());
                    }
                }
            }
            tokio::time::sleep(delay).await;
            delay = (delay * 2).min(MAX_POLL_DELAY);
        }
    }
}

/// Goes on with runs' sessions through the runner that started them.
pub struct SessionContinuations<Sessions> {
    pub runner: Arc<TargetRunner<Sessions>>,
    pub replies: Arc<dyn SessionReplies>,
}

impl<Sessions: RoutineSessions> RunContinuations for SessionContinuations<Sessions> {
    async fn go_on(
        &self,
        action: &ScheduledAction,
        handle: &ExecutionHandle,
        text: String,
    ) -> Result<()> {
        let bot_id = handle.agent.context("the run has no agent")?;
        let identity = session_action(action.owner_user()?, handle, bot_id);
        let run_id = identity.session_id.as_uuid();
        let cap = self.runner.cap(run_id).await?;
        let binding = self.runner.open_sponsored_run(handle, bot_id).await?;
        let result = async {
            in_session(run_id, self.replies.reply(identity.clone(), text, binding)).await?;
            self.runner
                .await_completion(identity, cap, handle.turn_started_at)
                .await
        }
        .await;
        self.runner.close_sponsored_run(handle).await;
        result
    }
}

fn session_action(
    owner: &RoxUserIdStr<'static>,
    handle: &ExecutionHandle,
    bot_id: BotId,
) -> RoutineSessionAction {
    RoutineSessionAction {
        owner: owner.clone(),
        bot_id,
        session_id: AgentSessionId::new_from_uuid(handle.session_id),
        action_id: AgentActionId::from_uuid(handle.action_id),
    }
}

/// Each app's name once: a routine can require two apps of one name
/// (`slack` and its alias `slack_v2`).
fn app_names(apps: &[AgentMcpServer]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for app in apps {
        if !names.contains(&app.server_name) {
            names.push(app.server_name.clone());
        }
    }
    names
}

fn retain_resource(handle: &mut ExecutionHandle) {
    handle.resource = Some(ExecutionResource {
        resource_type: ExecutionResourceType::Agent,
        id: handle.session_id.to_string(),
    });
}

#[cfg(test)]
mod test;
