//! Letting a run wait for its owner, and taking it up again.

use routine_program::{StepPath, StepResult};

use super::*;
use crate::block_reasons::BlockReason;
use crate::event_runs::FinalizeEventRun;
use crate::models::{ExecutionResourceType, RunStart};
use crate::ports::WaitingRoutineRun;
use crate::sponsorship::SponsorshipPauseReason;
use crate::waiting_runs::{
    OwnerAnswer, RUNS_PER_PASS, RunContinuations, RunSoFar, TakenRun, WaitingRun, WaitingTrial,
    answers_prompt,
};

impl<Rpo, Live, Runner> InProcessExecutor<Rpo, Live, Runner>
where
    Rpo: ScheduledActionRepo,
    Live: ScheduledActionLiveUpdate,
    Runner: ScheduledAgentRunner,
{
    /// `result` of a run that is over; `None` once a run that isn't waits for
    /// its owner. One that can't be left waiting fails instead.
    pub(super) async fn unless_it_waits(
        &self,
        action: &ScheduledAction,
        handle: &ExecutionHandle,
        result: Result<()>,
    ) -> Option<Result<()>> {
        let wait = match &result {
            Err(error) => error.downcast_ref::<WaitsForOwner>().copied(),
            Ok(()) => None,
        };
        let Some(wait) = wait else {
            return Some(result);
        };

        let error = match self.wait(action, handle, wait).await {
            Ok(()) => return None,
            Err(error) => error,
        };
        tracing::error!(?error, action_id = ?action.id, "could not let a run wait for its owner");
        Some(Err(anyhow::anyhow!(
            "This run needed your approval and couldn't wait for it."
        )))
    }

    async fn wait(
        &self,
        action: &ScheduledAction,
        handle: &ExecutionHandle,
        wait: WaitsForOwner,
    ) -> Result<()> {
        let waiting = self.waiting.as_ref().context("nowhere to wait")?;
        let routine_id = action.id.context("persisted action required")?;
        let run = WaitingRun {
            run_id: handle.session_id,
            action_id: routine_id,
            until: wait.until,
            so_far: RunSoFar {
                info: handle.run.clone(),
                // Its agent's own step isn't over.
                steps: handle
                    .steps
                    .iter()
                    .filter(|step| !matches!(step.result, StepResult::Agent { .. }))
                    .cloned()
                    .collect(),
                code_context: handle.code_context.clone(),
                configuration_revision: handle.configuration_revision,
                sponsorship: handle.sponsorship.clone(),
                trial: handle.dry_run.then_some(WaitingTrial {
                    by_person: handle.tried_by_owner,
                    sample_event: handle.sample_event,
                }),
            },
        };
        tokio::time::timeout(BOOKKEEPING_TIMEOUT, waiting.runs.wait(run))
            .await
            .context("recording a wait timed out")??;
        if wait.owner_told {
            return Ok(());
        }
        self.observer.run_waits(WaitingRoutineRun {
            owner: action.owner_user()?.clone(),
            routine_id,
            routine_name: action.name.clone(),
            run_id: handle.session_id,
            bot: handle.agent,
        });
        Ok(())
    }

    /// Take up the waiting runs whose wait is over, each on a task of its own:
    /// go on with the ones their owners answered, through `sessions`, and
    /// close the rest. One that can't be taken up stays for the next pass.
    #[tracing::instrument(name = "routine.take_up_waiting", skip_all, err)]
    pub async fn take_up_waiting<Sessions: RunContinuations>(
        &self,
        sessions: &Arc<Sessions>,
    ) -> Result<()> {
        let Some(waiting) = &self.waiting else {
            return Ok(());
        };
        for run_id in waiting.runs.due(Utc::now(), RUNS_PER_PASS).await? {
            if self.cancellation.is_cancelled() {
                return Ok(());
            }
            // Listen before the run is in progress again, as a new run does.
            let watch = self.stops.watch();
            let now = Utc::now();
            let taken = match waiting.runs.take(run_id, now).await {
                Ok(Some(taken)) => taken,
                Ok(None) => continue,
                Err(error) => {
                    tracing::error!(?error, %run_id, "could not take up a waiting run");
                    continue;
                }
            };
            let span = tracing::info_span!("routine.go_on", %run_id, action_id = ?taken.action.id);
            let (executor, sessions) = (self.clone(), Arc::clone(sessions));
            let answers = Arc::clone(&waiting.answers);
            self.tracker.spawn(
                async move {
                    let closed = executor
                        .go_on(taken, now, watch, sessions.as_ref(), answers.as_ref())
                        .await;
                    if let Err(error) = closed {
                        tracing::error!(?error, "could not close a run that waited");
                    }
                }
                .instrument(span),
            );
        }
        Ok(())
    }

    /// Tell `run`'s agent the owner's answers and, once it is done, run the
    /// steps after it. Nothing starts a taken run again: one whose process
    /// dies here ends there, as any other, so no action or step is repeated.
    async fn go_on<Sessions: RunContinuations>(
        &self,
        run: TakenRun,
        now: DateTime<Utc>,
        watch: StopWatch,
        sessions: &Sessions,
        answers: &dyn OwnerAnswers,
    ) -> Result<()> {
        let TakenRun {
            run_id,
            agent,
            action,
            started_at,
            turn_started_at,
            event,
            so_far,
            stop_requested,
        } = run;
        let id = action.id.context("persisted action required")?;
        let token = ClaimToken::try_from(run_id)?;
        let deadline = now + MAX_ACTION_TIME;
        let mut handle = ExecutionHandle {
            agent,
            resource: Some(ExecutionResource {
                resource_type: ExecutionResourceType::Agent,
                id: run_id.to_string(),
            }),
            steps: so_far.steps,
            code_context: so_far.code_context,
            configuration_revision: so_far.configuration_revision,
            run: so_far.info,
            sponsorship: so_far.sponsorship,
            dry_run: so_far.trial.is_some(),
            tried_by_owner: so_far.trial.is_some_and(|trial| trial.by_person),
            sample_event: so_far.trial.is_some_and(|trial| trial.sample_event),
            deadline: Some(deadline),
            turn_started_at: now,
            // Both happened before it waited.
            preparation_started: true,
            announced: true,
            ..ExecutionHandle::for_run(token)
        };

        // Its records are of the steps it began, which the routine may have
        // lost, moved or gained others among.
        let edited = handle.configuration_revision != Some(action.configuration_revision);
        // Every step before the agent left a record.
        let agent_step = handle.steps.len();
        let agent_record = |error: Option<String>| StepRecord {
            path: StepPath::root(agent_step),
            result: StepResult::Agent { error },
        };
        let turn = async {
            if stop_requested {
                return Err(RunStopped.into());
            }
            let paused =
                |bot: &crate::block_reasons::BotRoutine| bot.is_blocked_by(BlockReason::BotPaused);
            if action.bot.as_ref().is_some_and(paused) {
                return Err(RunHalted::BotPaused.into());
            }

            let asked = answers.of_run(run_id, turn_started_at).await?;
            let any = |answer| asked.iter().any(|asked| asked.answer == answer);
            if !asked.iter().any(|asked| asked.answer.is_given()) {
                return Err(match WaitsForOwner::of(&asked) {
                    Some(still) => still.into(),
                    None if any(OwnerAnswer::NeverCame) => RunHalted::NeedsLogin.into(),
                    None if any(OwnerAnswer::Expired) => RunHalted::ApprovalExpired.into(),
                    // What it asked was withdrawn, as when its bot is paused.
                    None => RunStopped.into(),
                });
            }
            // It goes on within the cap it was admitted with, and at the cost of
            // who paid for it so far.
            let grant = self
                .sponsorship
                .authorize_paid_send(&action, handle.sponsorship.as_ref())
                .await?;
            if grant.is_some() != handle.sponsorship.is_some() {
                return Err(SponsorshipDenied::from(SponsorshipPauseReason::ScopeChanged).into());
            }
            handle.sponsorship = grant;
            sessions
                .go_on(&action, &handle, answers_prompt(&asked))
                .await?;
            handle.steps.push(agent_record(None));
            if !edited {
                return self.runner.run_rest(&action, &mut handle).await;
            }
            // Kept only when code follows the agent.
            if handle.code_context.is_none() {
                return Ok(());
            }
            Err(answers.routine_edited(action.owner_user()?).await?.into())
        };
        let result = bounded(
            deadline,
            self.cancellation.cancelled(),
            stoppable(watch, run_id, turn),
        )
        .await;
        let Some(result) = self.unless_it_waits(&action, &handle, result).await else {
            return Ok(());
        };

        if handle.steps.len() == agent_step {
            let error = result.as_ref().err().map(ToString::to_string);
            handle.steps.push(agent_record(error));
        }
        let trigger = match handle.dry_run {
            true => RunTrigger::Manual,
            false => trigger(handle.run.as_ref()),
        };
        let Some(event) = event else {
            if result.is_ok() && handle.tried_by_owner && !edited {
                self.allow_what_was_tried(&action, run_id).await;
            }
            self.conclude(&action, (id, token), &handle, trigger, started_at, &result)
                .await;
            return Ok(());
        };
        let record = self
            .settle(&action, &handle, trigger, started_at, &result)
            .await;
        let _ = tokio::time::timeout(
            BOOKKEEPING_TIMEOUT,
            self.stopped(&action, &handle, result.is_ok()),
        )
        .await;
        self.waiting
            .as_ref()
            .context("nowhere to wait")?
            .runs
            .finalize_event(FinalizeEventRun {
                key: event,
                token,
                finished_at: Utc::now(),
                execution: event_result(&result, record),
            })
            .await?;
        Ok(())
    }
}

/// What started a run, from what its history says.
fn trigger(info: Option<&RunInfo>) -> RunTrigger {
    match info.map(|info| &info.started_by) {
        Some(RunStart::Schedule { .. }) => RunTrigger::Scheduled,
        Some(RunStart::Event { event, .. }) => {
            serde_json::from_value(serde_json::Value::String(event.clone()))
                .map_or(RunTrigger::Manual, RunTrigger::Event)
        }
        Some(RunStart::Manual { .. }) | None => RunTrigger::Manual,
    }
}
