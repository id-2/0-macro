//! Runs that wait for their owner, and trials.

use super::*;
use crate::block_reasons::{BlockReason, BotRoutine};
use crate::dry_run::NewDryRun;
use crate::event_runs::{FinalizationResult, FinalizeEventRun};
use crate::ports::WaitingRoutineRun;
use crate::waiting_runs::{
    AskedAction, OwnerAnswer, OwnerAnswers, RunContinuations, TakenRun, WaitingRun, WaitingRuns,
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
    finalized: Mutex<Vec<FinalizeEventRun>>,
    observed: Mutex<Vec<WaitingRoutineRun>>,
}

use crate::event_runs::EventRunKey;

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
            info: run.info,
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
        Ok(())
    }
}

impl RoutineRunObserver for Waits {
    fn run_finished(&self, _: FinishedRoutineRun) {}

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
async fn start_waiting(
    executor: &InProcessExecutor<Repo, Live, Runner>,
    action: &ScheduledAction,
    waits: &Waits,
) {
    executor.execute_action(action.clone()).await.unwrap();
    drain(executor).await;
    executor.tracker.reopen();
    assert_eq!(waits.waiting.lock().unwrap().len(), 1);
}

async fn take_up(executor: &InProcessExecutor<Repo, Live, Runner>, waits: &Arc<Waits>) {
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
#[tokio::test]
async fn an_approved_action_goes_on_in_a_routine_that_also_runs_code() {
    let code =
        json!({ "type": "code", "title": "File it", "source": "export async function main() {}" });
    let ask = json!({
        "type": "agent",
        "agent": { "bot_id": bot_id::ROX_NEW_BOT_ID },
        "instructions": "Send it",
    });
    for (steps, place, error) in [
        (json!([code, ask]), "1", None),
        // Its results are gone with the process that waited, so the rest of
        // its steps can't run. Its owner is told rather than left to think so.
        (
            json!([ask, code]),
            "0",
            Some("The steps after it didn't run"),
        ),
    ] {
        let (waits, log) = (
            Arc::new(Waits::default()),
            Log::answering(BeginRun::Started, false),
        );
        let mixed = ScheduledAction {
            task: json!({ "steps": steps }),
            ..action()
        };
        let executor = asking(&waits, &log, &mixed);
        start_waiting(&executor, &mixed, &waits).await;

        *waits.asked.lock().unwrap() = vec![asked(OwnerAnswer::Approved)];
        take_up(&executor, &waits).await;

        assert_eq!(waits.told.lock().unwrap().len(), 1);
        let records = executor.repo.records.lock().unwrap();
        assert_eq!(records[0].is_success, error.is_none());
        assert_eq!(records[0].result["steps"][0]["path"], place);
        let said = records[0].result["error"].as_str().unwrap_or_default();
        assert!(said.contains(error.unwrap_or_default()), "{said}");
        assert!(executor.repo.claim.lock().unwrap().is_none());
    }
}

/// What trials allowed.
#[derive(Default)]
struct Allowed(Mutex<Vec<(Uuid, Option<Uuid>)>>);

#[async_trait::async_trait]
impl crate::dry_run::RoutinePermissions for Allowed {
    async fn drafts(&self, _: Uuid) -> Result<Vec<crate::dry_run::DraftedAction>> {
        unimplemented!()
    }

    async fn allow(
        &self,
        owner: &RoxUserIdStr<'static>,
        _: bot_id::BotId,
        routine: Uuid,
        run: Option<Uuid>,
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
async fn an_owners_trial_of_a_routine_that_is_on_allows_what_it_showed() {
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
            .then_some((action.id.unwrap(), Some(run)))
            .into_iter()
            .collect();
        assert_eq!(*allowed.0.lock().unwrap(), expected);
    }
}
