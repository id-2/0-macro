//! Runs that wait for their owner, and trials.

use super::*;
use crate::block_reasons::{BlockReason, BotRoutine};
use crate::code_upgrade::NoCodeUpgrades;
use crate::dry_run::NewDryRun;
use crate::event_runs::{FinalizationResult, FinalizeEventRun};
use crate::ports::{CodeOutcome, WaitingRoutineRun};
use crate::program_runner::test::{Agents, Code, Fixture};
use crate::sponsorship::{
    ConfirmSponsorshipRequest, RepositorySponsorshipGate, RevokeSponsorshipRequest,
    ScheduledSponsorshipGate, SponsorshipGrant,
};
use crate::waiting_runs::{
    AskedAction, OwnerAnswer, OwnerAnswers, RoutineEdited, RunContinuations, TakenRun, WaitingRun,
    WaitingRuns,
};

/// One run at a time that waits, what its owner answered, and what its agent
/// was told.
#[derive(Default)]
struct Waits {
    action: Mutex<Option<ScheduledAction>>,
    event: Option<EventRunKey>,
    waiting: Mutex<Vec<WaitingRun>>,
    stop_requested: Mutex<bool>,
    asked: Mutex<Vec<AskedAction>>,
    told: Mutex<Vec<String>>,
    /// Who paid for each of its agent's turns after an answer.
    payers: Mutex<Vec<Option<SponsorshipGrant>>>,
    /// How the turns of its agent after an answer end; well without any.
    turn_ends: Mutex<Vec<anyhow::Error>>,
    finalized: Mutex<Vec<FinalizeEventRun>>,
    observed: Mutex<Vec<WaitingRoutineRun>>,
    ended: Mutex<Vec<FinishedRoutineRun>>,
}

use crate::event_runs::EventRunKey;

/// What the owner reads of a routine edited while its run waited.
const EDITED: &str = "Автоматизацию изменили.";

#[async_trait::async_trait]
impl WaitingRuns for Waits {
    async fn wait(&self, run: WaitingRun) -> Result<()> {
        self.waiting.lock().unwrap().push(run);
        Ok(())
    }

    async fn due(&self, _: DateTime<Utc>, _: u16) -> Result<Vec<Uuid>> {
        let waiting = self.waiting.lock().unwrap();
        Ok(waiting.iter().map(|run| run.run_id).collect())
    }

    async fn take(&self, run: Uuid, now: DateTime<Utc>) -> Result<Option<TakenRun>> {
        let mut waiting = self.waiting.lock().unwrap();
        let Some(index) = waiting.iter().position(|waiting| waiting.run_id == run) else {
            return Ok(None);
        };
        let run = waiting.remove(index);
        Ok(Some(TakenRun {
            run_id: run.run_id,
            agent: Some(bot_id::ROX_NEW_BOT_ID),
            action: self.action.lock().unwrap().clone().unwrap(),
            started_at: now,
            turn_started_at: now,
            event: self.event,
            // As it comes back from where it was stored.
            so_far: serde_json::from_value(serde_json::to_value(run.so_far)?)?,
            stop_requested: *self.stop_requested.lock().unwrap(),
        }))
    }

    async fn finalize_event(&self, run: FinalizeEventRun) -> Result<FinalizationResult> {
        self.finalized.lock().unwrap().push(run);
        Ok(FinalizationResult::Finalized)
    }
}

#[async_trait::async_trait]
impl OwnerAnswers for Waits {
    async fn of_run(&self, _: Uuid, _: DateTime<Utc>) -> Result<Vec<AskedAction>> {
        Ok(self.asked.lock().unwrap().clone())
    }

    async fn routine_edited(&self, _: &RoxUserIdStr<'static>) -> Result<RoutineEdited> {
        Ok(RoutineEdited(EDITED.into()))
    }
}

/// The run's agent, told an answer, ends its turn.
impl RunContinuations for Waits {
    async fn go_on(
        &self,
        _: &ScheduledAction,
        handle: &ExecutionHandle,
        text: String,
    ) -> Result<()> {
        assert_eq!(handle.agent, Some(bot_id::ROX_NEW_BOT_ID));
        self.told.lock().unwrap().push(text);
        self.payers.lock().unwrap().push(handle.sponsorship.clone());
        self.turn_ends.lock().unwrap().pop().map_or(Ok(()), Err)
    }
}

impl RoutineRunObserver for Waits {
    fn run_finished(&self, run: FinishedRoutineRun) {
        self.ended.lock().unwrap().push(run);
    }

    fn run_waits(&self, run: WaitingRoutineRun) {
        self.observed.lock().unwrap().push(run);
    }
}

fn bots_action() -> ScheduledAction {
    ScheduledAction {
        bot: Some(BotRoutine::new(bot_id::ROX_NEW_BOT_ID)),
        ..action()
    }
}

fn asked(answer: OwnerAnswer) -> AskedAction {
    AskedAction {
        summary: "Send email to ada@example.com: Report".into(),
        answer,
        expires_at: Utc::now() + chrono::Duration::hours(24),
    }
}

/// An executor whose runs ask their owner something and then wait.
fn asking(
    waits: &Arc<Waits>,
    log: &Arc<Log>,
    action: &ScheduledAction,
) -> InProcessExecutor<Repo, Live, Runner> {
    *waits.action.lock().unwrap() = Some(action.clone());
    let runner = Runner {
        waits: Some(Utc::now() + chrono::Duration::hours(24)),
        ..Runner::default()
    };
    runner.finish.cancel();
    executor(Repo::default(), runner)
        .with_run_log(log.clone())
        .with_waiting_runs(waits.clone(), waits.clone())
        .with_observer(waits.clone())
}

/// Start a run and let it wait.
async fn start_waiting<Steps: ScheduledAgentRunner>(
    executor: &InProcessExecutor<Repo, Live, Steps>,
    action: &ScheduledAction,
    waits: &Waits,
) {
    executor.execute_action(action.clone()).await.unwrap();
    drain(executor).await;
    executor.tracker.reopen();
    assert_eq!(waits.waiting.lock().unwrap().len(), 1);
}

async fn take_up<Steps: ScheduledAgentRunner>(
    executor: &InProcessExecutor<Repo, Live, Steps>,
    waits: &Arc<Waits>,
) {
    executor.take_up_waiting(waits).await.unwrap();
    drain(executor).await;
    executor.tracker.reopen();
}

#[tokio::test]
async fn a_run_that_asked_waits_with_its_routine_held_and_nothing_running() {
    let (waits, log) = (
        Arc::new(Waits::default()),
        Log::answering(BeginRun::Started, false),
    );
    let action = bots_action();
    let executor = asking(&waits, &log, &action);

    start_waiting(&executor, &action, &waits).await;

    // Its task is over (drained), its claim is kept, and it hasn't ended.
    assert!(executor.repo.claim.lock().unwrap().is_some());
    assert!(log.finished.lock().unwrap().is_empty());
    assert!(executor.repo.records.lock().unwrap().is_empty());
    assert!(executor.runner.cancellations.lock().unwrap().is_empty());
    let told = waits.observed.lock().unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!(Some(told[0].routine_id), action.id);
}

#[tokio::test]
async fn an_answered_run_goes_on_in_its_session_and_completes() {
    for (answer, says) in [
        (OwnerAnswer::Approved, "approved. It is not done yet"),
        (OwnerAnswer::Declined, "declined. Do not do it another way"),
        (
            OwnerAnswer::Done,
            "the browser is yours again. Read the page anew",
        ),
    ] {
        let (waits, log) = (
            Arc::new(Waits::default()),
            Log::answering(BeginRun::Started, false),
        );
        let action = bots_action();
        let executor = asking(&waits, &log, &action);
        start_waiting(&executor, &action, &waits).await;
        let run_id = log.begun.lock().unwrap()[0].run_id;

        *waits.asked.lock().unwrap() = vec![asked(answer)];
        take_up(&executor, &waits).await;

        let told = waits.told.lock().unwrap();
        assert_eq!(told.len(), 1);
        assert!(told[0].contains(says), "{}", told[0]);
        assert_eq!(
            *log.finished.lock().unwrap(),
            [(run_id, RunStatus::Completed)]
        );
        let records = executor.repo.records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, Some(run_id));
        assert_eq!(records[0].resource_id, Some(run_id.to_string()));
        assert!(records[0].is_success);
        assert!(executor.repo.claim.lock().unwrap().is_none());
        // One run, begun and prepared once.
        assert_eq!(log.begun.lock().unwrap().len(), 1);
        assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn a_run_nobody_answers_expires_without_being_a_failure() {
    let (waits, log) = (
        Arc::new(Waits::default()),
        Log::answering(BeginRun::Started, false),
    );
    let action = bots_action();
    let executor = asking(&waits, &log, &action);
    start_waiting(&executor, &action, &waits).await;

    // Looked at too early, it only waits on.
    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Waiting)];
    take_up(&executor, &waits).await;
    assert_eq!(waits.waiting.lock().unwrap().len(), 1);
    assert!(log.finished.lock().unwrap().is_empty());

    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Expired)];
    take_up(&executor, &waits).await;

    assert!(waits.told.lock().unwrap().is_empty());
    assert_eq!(log.finished.lock().unwrap()[0].1, RunStatus::Expired);
    assert!(executor.repo.claim.lock().unwrap().is_none());
    assert!(!executor.repo.records.lock().unwrap()[0].is_success);
}

/// The owner was told when the bot asked, so the wait tells them nothing more.
/// When they don't come, the run ends as needing a sign-in and isn't a failure.
#[tokio::test]
async fn a_run_whose_owner_never_came_to_its_browser_ends_as_needing_a_sign_in() {
    let (waits, log) = (
        Arc::new(Waits::default()),
        Log::answering(BeginRun::Started, false),
    );
    let action = bots_action();
    let executor = asking(&waits, &log, &action);
    start_waiting(&executor, &action, &waits).await;
    let told = waits.observed.lock().unwrap().len();

    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::AtBrowser)];
    take_up(&executor, &waits).await;
    assert_eq!(waits.waiting.lock().unwrap().len(), 1);
    assert_eq!(waits.observed.lock().unwrap().len(), told);

    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::NeverCame)];
    take_up(&executor, &waits).await;
    assert!(waits.told.lock().unwrap().is_empty());
    assert_eq!(log.finished.lock().unwrap()[0].1, RunStatus::Expired);
    let records = executor.repo.records.lock().unwrap();
    assert!(!records[0].is_success);
    let ended = waits.ended.lock().unwrap();
    assert!(
        ended[0]
            .error
            .as_deref()
            .unwrap()
            .contains("Sign-in needed")
    );
}

#[tokio::test]
async fn a_waiting_run_ends_when_its_owner_stops_it_or_pauses_its_bot() {
    for paused in [false, true] {
        let (waits, log) = (
            Arc::new(Waits::default()),
            Log::answering(BeginRun::Started, false),
        );
        let action = bots_action();
        let executor = asking(&waits, &log, &action);
        start_waiting(&executor, &action, &waits).await;

        // Even answered: what the owner did last counts.
        *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
        if paused {
            let mut action = waits.action.lock().unwrap();
            let bot = action.as_mut().unwrap().bot.as_mut().unwrap();
            bot.block_reasons.push(BlockReason::BotPaused);
        } else {
            *waits.stop_requested.lock().unwrap() = true;
        }
        take_up(&executor, &waits).await;

        assert!(waits.told.lock().unwrap().is_empty());
        assert_eq!(log.finished.lock().unwrap()[0].1, RunStatus::Cancelled);
        assert!(executor.repo.claim.lock().unwrap().is_none());
    }
}

#[tokio::test]
async fn an_events_run_is_finalized_only_once_its_wait_is_over() {
    let run = event_run();
    let waits = Arc::new(Waits {
        event: Some(run.run.pending.key()),
        ..Waits::default()
    });
    let log = Log::answering(BeginRun::Started, false);
    let action = ScheduledAction {
        bot: bots_action().bot,
        ..run.action.clone()
    };
    let executor = asking(&waits, &log, &action);

    let result = executor.execute(&run, std::future::pending()).await;
    assert_eq!(result.unfinished, Some(Unfinished::WaitsForOwner));
    assert!(result.record.is_none());
    assert!(log.finished.lock().unwrap().is_empty());

    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
    take_up(&executor, &waits).await;

    let finalized = waits.finalized.lock().unwrap();
    assert_eq!(finalized.len(), 1);
    assert_eq!(finalized[0].key, run.run.pending.key());
    assert_eq!(finalized[0].token, run.token);
    assert_eq!(finalized[0].execution.outcome, EventRunOutcome::Succeeded);
    // The claim and the history are the event store's to write.
    assert!(executor.repo.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_trial_takes_no_firing_and_is_recorded_as_one() {
    let action = bots_action();
    assert!(action.next_run_at.is_some_and(|at| at <= Utc::now()));
    let log = Log::answering(BeginRun::Started, false);
    let runner = Runner::default();
    runner.finish.cancel();
    let (executor, observer) =
        observed(executor(Repo::default(), runner).with_run_log(log.clone()));

    executor
        .execute_dry_run(
            action.clone(),
            NewDryRun {
                by_person: true,
                event: None,
            },
        )
        .await
        .unwrap();
    drain(&executor).await;

    assert_eq!(executor.repo.dry_claims.load(Ordering::SeqCst), 1);
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 0);
    let begun = log.begun.lock().unwrap()[0];
    assert_eq!(begun.key, RunKey::Manual(begun.run_id));
    let trial = begun.dry_run.unwrap();
    assert!(trial.by_person);
    assert_eq!(
        trial.definition,
        DefinitionDigest::of(&action.task, &action.trigger).unwrap()
    );
    assert!(observer.0.lock().unwrap()[0].dry_run);
}

/// A routine from before bots had automations may have code around its bot, and
/// belongs to none: whose session waits is known from the session.
fn mixed_routine() -> ScheduledAction {
    let code = |id: &str| json!({ "type": "code", "id": id, "title": id, "source": "export async function main() {}" });
    let ask = json!({
        "type": "agent",
        "agent": { "bot_id": bot_id::ROX_NEW_BOT_ID },
        "instructions": "Send it",
    });
    ScheduledAction {
        task: json!({ "steps": [code("read"), code("check"), ask, code("file"), code("tell")] }),
        ..action()
    }
}

/// [`mixed_routine`]'s real steps: its first code step returns a total, the
/// others null, and its agent asks its owner something.
fn running_steps(
    waits: &Arc<Waits>,
    log: &Arc<Log>,
    code: &Arc<Code>,
) -> InProcessExecutor<Repo, Live, impl ScheduledAgentRunner> {
    *waits.action.lock().unwrap() = Some(mixed_routine());
    code.outcomes.lock().unwrap().push_back(CodeOutcome {
        result: Ok(json!({ "total": 42 })),
        calls: Vec::new(),
        calls_truncated: false,
        waited_ms: None,
    });
    let agents = Agents {
        waits: Some(Utc::now() + chrono::Duration::hours(24)),
        ..Agents::default()
    };
    let runner = Fixture::new(agents)
        .runner
        .with_code(code.clone(), Arc::new(NoCodeUpgrades));
    InProcessExecutor::new(
        Arc::new(Repo::default()),
        Arc::new(runner),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
    .with_run_log(log.clone())
    .with_waiting_runs(waits.clone(), waits.clone())
}

fn titles(code: &Code) -> Vec<String> {
    let runs = code.runs.lock().unwrap();
    runs.iter().map(|run| run.title.clone()).collect()
}

/// The steps after the agent go on as if it had never waited, however often it
/// did, and those before it don't run again.
#[tokio::test]
async fn the_steps_after_an_approved_action_run_once_on_what_came_before() {
    let (waits, log, code) = (
        Arc::new(Waits::default()),
        Log::answering(BeginRun::Started, false),
        Arc::new(Code::default()),
    );
    let executor = running_steps(&waits, &log, &code);
    start_waiting(&executor, &mixed_routine(), &waits).await;
    assert_eq!(titles(&code), ["read", "check"]);

    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
    let until = Utc::now() + chrono::Duration::hours(24);
    let asks_again = WaitsForOwner::until(until).into();
    waits.turn_ends.lock().unwrap().push(asks_again);
    take_up(&executor, &waits).await;
    assert_eq!(waits.waiting.lock().unwrap().len(), 1);
    assert_eq!(titles(&code), ["read", "check"]);
    assert!(executor.repo.records.lock().unwrap().is_empty());

    take_up(&executor, &waits).await;

    assert_eq!(waits.told.lock().unwrap().len(), 2);
    assert_eq!(titles(&code), ["read", "check", "file", "tell"]);
    let runs = code.runs.lock().unwrap();
    assert_eq!(
        runs[2].steps,
        json!({ "read": { "total": 42 }, "check": null })
    );
    assert_eq!(
        runs[3].steps,
        json!({ "read": { "total": 42 }, "check": null, "file": null })
    );
    assert_eq!(runs[3].context, runs[0].context);
    let records = executor.repo.records.lock().unwrap();
    assert!(records[0].is_success);
    let steps = records[0].result["steps"].as_array().unwrap();
    let shown: Vec<_> = steps
        .iter()
        .map(|step| {
            (
                step["path"].as_str().unwrap(),
                step["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("0", "code"),
            ("1", "code"),
            ("2", "agent"),
            ("3", "code"),
            ("4", "code")
        ]
    );
    assert!(steps.iter().all(|step| step["error"].is_null()));
    assert!(executor.repo.claim.lock().unwrap().is_none());
}

/// The steps of an edited routine are not the ones its run began: its agent does
/// what was approved, and the run ends there and says why.
#[tokio::test]
async fn no_step_runs_after_the_agent_of_a_routine_edited_meanwhile() {
    // A run that waited since before revisions were kept may have been edited.
    for revision_kept in [true, false] {
        let (waits, log, code) = (
            Arc::new(Waits::default()),
            Log::answering(BeginRun::Started, false),
            Arc::new(Code::default()),
        );
        let executor = running_steps(&waits, &log, &code);
        start_waiting(&executor, &mixed_routine(), &waits).await;

        if revision_kept {
            // Its first step is gone, so every other is one place earlier.
            let mut edited = mixed_routine();
            edited.task["steps"].as_array_mut().unwrap().remove(0);
            edited.configuration_revision = edited.configuration_revision.next().unwrap();
            *waits.action.lock().unwrap() = Some(edited);
        } else {
            waits.waiting.lock().unwrap()[0]
                .so_far
                .configuration_revision = None;
        }
        // Waiting once more doesn't make it the routine it began with.
        let until = Utc::now() + chrono::Duration::hours(24);
        let asks_again = WaitsForOwner::until(until).into();
        waits.turn_ends.lock().unwrap().push(asks_again);
        *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
        take_up(&executor, &waits).await;
        take_up(&executor, &waits).await;

        assert_eq!(waits.told.lock().unwrap().len(), 2);
        assert_eq!(titles(&code), ["read", "check"]);
        assert_eq!(log.finished.lock().unwrap()[0].1, RunStatus::Cancelled);
        let records = executor.repo.records.lock().unwrap();
        assert_eq!(records[0].result["error"], EDITED);
        let steps = records[0].result["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 3);
        assert!(steps[2]["error"].is_null());
        assert!(executor.repo.claim.lock().unwrap().is_none());
    }
}

/// With nothing left to run, an edit doesn't matter to a run. What a trial of
/// the routine as it was showed is not allowed to the edited one.
#[tokio::test]
async fn an_edited_routines_run_that_ends_with_its_agent_completes() {
    let (waits, log) = (
        Arc::new(Waits::default()),
        Log::answering(BeginRun::Started, false),
    );
    let action = bots_action();
    let allowed = Arc::new(Allowed::default());
    let executor = asking(&waits, &log, &action).with_permissions(allowed.clone());
    let trial = NewDryRun {
        by_person: true,
        event: None,
    };
    executor
        .execute_dry_run(action.clone(), trial)
        .await
        .unwrap();
    drain(&executor).await;
    executor.tracker.reopen();

    let configuration_revision = action.configuration_revision.next().unwrap();
    *waits.action.lock().unwrap() = Some(ScheduledAction {
        configuration_revision,
        ..action
    });
    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
    take_up(&executor, &waits).await;

    assert!(executor.repo.records.lock().unwrap()[0].is_success);
    assert!(allowed.0.lock().unwrap().is_empty());
}

/// Its cap holds across the wait: spent, the run ends with its agent.
#[tokio::test]
async fn nothing_runs_after_an_agent_that_reached_the_runs_cap() {
    let (waits, log, code) = (
        Arc::new(Waits::default()),
        Log::answering(BeginRun::Started, false),
        Arc::new(Code::default()),
    );
    let executor = running_steps(&waits, &log, &code);
    start_waiting(&executor, &mixed_routine(), &waits).await;

    *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
    let spent = RunHalted::SpendCapReached.into();
    waits.turn_ends.lock().unwrap().push(spent);
    take_up(&executor, &waits).await;

    assert_eq!(titles(&code), ["read", "check"]);
    assert_eq!(log.finished.lock().unwrap()[0].1, RunStatus::LimitReached);
    let records = executor.repo.records.lock().unwrap();
    let steps = records[0].result["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[2]["error"], "This run reached its spending cap.");
}

/// What trials allowed.
#[derive(Default)]
struct Allowed(Mutex<Vec<(Uuid, Uuid)>>);

#[async_trait::async_trait]
impl crate::dry_run::RoutinePermissions for Allowed {
    async fn drafts(&self, _: Uuid) -> Result<Vec<crate::dry_run::DraftedAction>> {
        unimplemented!()
    }

    /// It would take away what the routine does by itself already.
    async fn allow(
        &self,
        _: &RoxUserIdStr<'static>,
        _: bot_id::BotId,
        _: Uuid,
        _: Option<Uuid>,
    ) -> Result<()> {
        unimplemented!()
    }

    async fn allow_also(
        &self,
        owner: &RoxUserIdStr<'static>,
        _: bot_id::BotId,
        routine: Uuid,
        run: Uuid,
    ) -> Result<()> {
        assert_eq!(owner.as_ref(), USER);
        self.0.lock().unwrap().push((routine, run));
        Ok(())
    }

    async fn end(&self, _: &RoxUserIdStr<'static>, _: bot_id::BotId, _: Uuid) -> Result<()> {
        unimplemented!()
    }
}

/// A routine from before trials is on already: nobody will switch it on for
/// its owner's trial to count.
#[tokio::test]
async fn an_owners_trial_of_a_routine_that_is_on_also_allows_what_it_showed() {
    for (enabled, by_person, fails, allows) in [
        (true, true, false, true),
        (true, false, false, false),
        (true, true, true, false),
        // Switching it on does.
        (false, true, false, false),
    ] {
        let action = ScheduledAction {
            enabled,
            ..bots_action()
        };
        let runner = Runner {
            fail_run: fails,
            ..Runner::default()
        };
        runner.finish.cancel();
        let log = Log::answering(BeginRun::Started, false);
        let allowed = Arc::new(Allowed::default());
        let executor = executor(Repo::default(), runner)
            .with_run_log(log.clone())
            .with_permissions(allowed.clone());
        let trial = NewDryRun {
            by_person,
            event: None,
        };

        executor
            .execute_dry_run(action.clone(), trial)
            .await
            .unwrap();
        drain(&executor).await;

        let run = log.begun.lock().unwrap()[0].run_id;
        let expected: Vec<_> = allows
            .then_some((action.id.unwrap(), run))
            .into_iter()
            .collect();
        assert_eq!(*allowed.0.lock().unwrap(), expected);
    }
}

/// What the owner of a sponsored routine does while its run waits.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meanwhile {
    Nothing,
    Revokes,
    /// They agree to other terms, which this run didn't start under.
    AgreesAnew,
    /// The routine is no longer one that a sponsorship pays for.
    BecomesABots,
}

/// A sponsored routine's run goes on at its sponsor's cost or not at all.
#[tokio::test]
async fn a_sponsored_run_goes_on_only_under_the_terms_it_started_with() {
    use crate::bot_limits::{BotLimitGate, fakes::World};

    for meanwhile in [
        Meanwhile::Nothing,
        Meanwhile::Revokes,
        Meanwhile::AgreesAnew,
        Meanwhile::BecomesABots,
    ] {
        let (waits, log) = (
            Arc::new(Waits::default()),
            Log::answering(BeginRun::Started, false),
        );
        let world = Arc::new(World::default());
        let bot = world.bot();
        let bots_routine =
            world.routine("Digest", bot, crate::block_reasons::RoutinePriority::Normal);
        let action = ScheduledAction {
            id: Some(bots_routine),
            ..action()
        };
        let repo = Arc::new(InMemorySponsorshipRepo::active(action.clone()));
        let gate = Arc::new(BotLimitGate::new(
            Arc::new(RepositorySponsorshipGate::new(repo)),
            world.keeper(),
        ));
        let owner = action.owner_user().unwrap();
        let terms = || ConfirmSponsorshipRequest {
            ceiling_micro_usd: 5_000_000,
            ends_at: None,
            scope_digest: None,
        };
        gate.confirm_sponsorship(&action, owner, terms())
            .await
            .unwrap();
        // The limits know a run from its record.
        let executor = asking(&waits, &log, &action)
            .with_run_log(world.clone())
            .with_sponsorship(gate.clone());
        start_waiting(&executor, &action, &waits).await;

        match meanwhile {
            Meanwhile::Nothing => {}
            Meanwhile::Revokes => {
                let request = RevokeSponsorshipRequest::default();
                gate.revoke_sponsorship(&action, owner, request)
                    .await
                    .unwrap();
            }
            Meanwhile::AgreesAnew => {
                gate.confirm_sponsorship(&action, owner, terms())
                    .await
                    .unwrap();
            }
            Meanwhile::BecomesABots => {
                *waits.action.lock().unwrap() = Some(ScheduledAction {
                    bot: Some(BotRoutine::new(bot)),
                    ..action.clone()
                });
            }
        }
        *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
        take_up(&executor, &waits).await;

        let payers = waits.payers.lock().unwrap();
        let records = executor.repo.records.lock().unwrap();
        if meanwhile == Meanwhile::Nothing {
            let grant = payers[0].as_ref().expect("its sponsor pays");
            assert_eq!(&grant.payer_user_id, owner);
            assert_eq!(grant.terms_version, 1);
            assert!(records[0].is_success);
        } else {
            assert!(payers.is_empty(), "{meanwhile:?}");
            assert!(!records[0].is_success, "{meanwhile:?}");
            assert_eq!(waits.ended.lock().unwrap()[0].end, RunEnd::AiLimitReached);
        }
        assert!(executor.repo.claim.lock().unwrap().is_none());
    }
}

/// A trial that waited ends as one: nothing is told or counted as a run's, no
/// firing is taken, and what its owner's own trial showed is allowed.
#[tokio::test]
async fn a_trial_that_waited_is_a_trial_to_its_end() {
    for (by_person, answer, allows) in [
        (true, OwnerAnswer::Approved, true),
        (false, OwnerAnswer::Approved, false),
        (true, OwnerAnswer::Expired, false),
    ] {
        let (waits, log) = (
            Arc::new(Waits::default()),
            Log::answering(BeginRun::Started, false),
        );
        let action = bots_action();
        let allowed = Arc::new(Allowed::default());
        let executor = asking(&waits, &log, &action).with_permissions(allowed.clone());
        let trial = NewDryRun {
            by_person,
            event: None,
        };
        executor
            .execute_dry_run(action.clone(), trial)
            .await
            .unwrap();
        drain(&executor).await;
        executor.tracker.reopen();

        // It asks once more, and is still a trial after that.
        let until = Utc::now() + chrono::Duration::hours(24);
        *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
        let asks_again = WaitsForOwner::until(until).into();
        waits.turn_ends.lock().unwrap().push(asks_again);
        take_up(&executor, &waits).await;
        assert!(waits.ended.lock().unwrap().is_empty());
        *waits.asked.lock().unwrap() = vec![asked(answer)];
        take_up(&executor, &waits).await;

        let ended = waits.ended.lock().unwrap();
        assert_eq!(ended.len(), 1);
        assert!(ended[0].dry_run);
        assert_eq!(ended[0].trigger, RunTrigger::Manual);
        assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 0);
        assert!(executor.repo.claim.lock().unwrap().is_none());
        assert_eq!(executor.repo.records.lock().unwrap().len(), 1);
        let run = log.begun.lock().unwrap()[0].run_id;
        let expected: Vec<_> = allows
            .then_some((action.id.unwrap(), run))
            .into_iter()
            .collect();
        assert_eq!(*allowed.0.lock().unwrap(), expected);
    }
}
