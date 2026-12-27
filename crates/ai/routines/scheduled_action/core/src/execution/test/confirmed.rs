//! A confirmed two-step plan, run by the real executor and program runner over
//! fixed step results: only storage, the code sandbox and the agent are fakes.

use std::collections::HashMap;

use futures::future::BoxFuture;
use serde_json::Value;

use super::*;
use crate::code_upgrade::NoCodeUpgrades;
use crate::ports::CodeOutcome;
use crate::program_runner::ProgramRunner;
use crate::program_runner::test::{Agents, Code, Content};
use crate::sponsorship::{
    ConfirmSponsorshipRequest, RevokeSponsorshipRequest, SponsorshipPauseReason, SponsorshipView,
};

type Steps = ProgramRunner<Agents, Content, Code>;

/// Keeps one run per key, as the store does.
#[derive(Default)]
struct Keys(Mutex<HashMap<String, (Uuid, Option<RunStatus>)>>);

#[async_trait::async_trait]
impl RunLog for Keys {
    async fn begin(&self, run: NewRun) -> Result<BeginRun> {
        let mut runs = self.0.lock().unwrap();
        let key = run.key.to_string();
        if let Some((_, status)) = runs.get(&key)
            && (status.is_some() || !run.key.may_restart())
        {
            return Ok(BeginRun::AlreadyRan);
        }
        runs.insert(key, (run.run_id, None));
        Ok(BeginRun::Started)
    }

    async fn postpone(&self, _: Uuid, _: DateTime<Utc>) -> Result<()> {
        unimplemented!()
    }

    async fn finish(&self, run_id: Uuid, status: RunStatus, _: DateTime<Utc>) -> Result<bool> {
        let mut runs = self.0.lock().unwrap();
        let run = runs.values_mut().find(|(id, _)| *id == run_id).unwrap();
        run.1 = Some(status);
        Ok(false)
    }

    async fn set_waiting(&self, _: Uuid, _: bool) -> Result<()> {
        unimplemented!()
    }

    async fn is_dry_run(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn is_bot_paused(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn record_external_action(
        &self,
        _: Uuid,
        _: &str,
        _: &str,
    ) -> Result<(), crate::run_lifecycle::RecordActionError> {
        unimplemented!()
    }
}

/// Lets a run spend until its first step ran, then refuses with `reason`.
struct RefusesAfterCode {
    code: Arc<Code>,
    reason: SponsorshipPauseReason,
}

impl ScheduledSponsorshipGate for RefusesAfterCode {
    fn authorize_queue_start<'a>(
        &'a self,
        _: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { Ok(None) })
    }

    fn authorize_queued_action_id(
        &self,
        _: Uuid,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        unimplemented!()
    }

    fn authorize_spending(
        &self,
        _: Uuid,
        _: Option<u16>,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        unimplemented!()
    }

    fn authorize_paid_send<'a>(
        &'a self,
        _: &'a ScheduledAction,
        _: Option<&'a SponsorshipGrant>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        let ran = !self.code.runs.lock().unwrap().is_empty();
        Box::pin(async move {
            if ran {
                return Err(SponsorshipDenied::from(self.reason).into());
            }
            Ok(None)
        })
    }

    fn view_sponsorship<'a>(
        &'a self,
        _: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        unimplemented!()
    }

    fn confirm_sponsorship<'a>(
        &'a self,
        _: &'a ScheduledAction,
        _: &'a RoxUserIdStr<'static>,
        _: ConfirmSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        unimplemented!()
    }

    fn revoke_sponsorship<'a>(
        &'a self,
        _: &'a ScheduledAction,
        _: &'a RoxUserIdStr<'static>,
        _: RevokeSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        unimplemented!()
    }

    fn handle_scope_change<'a>(&'a self, _: &'a ScheduledAction) -> BoxFuture<'a, Result<()>> {
        unimplemented!()
    }
}

struct Plan {
    executor: InProcessExecutor<Repo, Live, Steps>,
    agents: Arc<Agents>,
    code: Arc<Code>,
    log: Arc<Keys>,
}

/// A host whose code step gives `outcome` each time it runs.
fn host(outcome: std::result::Result<Value, &str>) -> Plan {
    let outcome = CodeOutcome {
        result: outcome.map_err(ToOwned::to_owned),
        calls: Vec::new(),
        calls_truncated: false,
        waited_ms: None,
    };
    let code = Arc::new(Code::answering([outcome.clone(), outcome]));
    let agents = Arc::new(Agents::default());
    let log = Arc::new(Keys::default());
    Plan {
        executor: over(runner(&agents, &code), &log),
        agents,
        code,
        log,
    }
}

fn runner(agents: &Arc<Agents>, code: &Arc<Code>) -> Steps {
    let content = Content(Err("no event started this"), None);
    ProgramRunner::new(Arc::clone(agents), Arc::new(content))
        .with_code(Arc::clone(code), Arc::new(NoCodeUpgrades))
}

fn over(steps: Steps, log: &Arc<Keys>) -> InProcessExecutor<Repo, Live, Steps> {
    InProcessExecutor::new(
        Arc::new(Repo::default()),
        Arc::new(steps),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
    .with_run_log(log.clone())
}

fn two_steps() -> ScheduledAction {
    ScheduledAction {
        task: json!({ "steps": [
            { "type": "code", "id": "count", "title": "Count invoices", "source": "export async function main() {}" },
            { "type": "agent", "model": "m", "instructions": "Write the summary" },
        ] }),
        enabled: false,
        ..action()
    }
}

/// What the only run in history says each step did.
fn recorded_steps(executor: &InProcessExecutor<Repo, Live, Steps>) -> Value {
    let records = executor.repo.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    records[0].result["steps"].clone()
}

#[tokio::test]
async fn a_confirmed_plan_does_what_running_the_routine_directly_does() {
    let confirmed = host(Ok(json!({ "unpaid": 7341 })));
    let direct = host(Ok(json!({ "unpaid": 7341 })));
    let routine = two_steps();

    let started = confirmed
        .executor
        .execute_confirmed(routine.clone(), Uuid::from_u128(1))
        .await
        .unwrap();
    // Not due, so running it directly is a run by hand too.
    let by_hand = ScheduledAction {
        next_run_at: None,
        ..routine
    };
    direct.executor.execute_action(by_hand).await.unwrap();
    drain(&confirmed.executor).await;
    drain(&direct.executor).await;

    let prompts = confirmed.agents.prompts.lock().unwrap().clone();
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("7341"), "{}", prompts[0]);
    assert_eq!(prompts, *direct.agents.prompts.lock().unwrap());
    let steps = recorded_steps(&confirmed.executor);
    assert_eq!(steps[0]["output"], json!({ "unpaid": 7341 }));
    assert_eq!(steps, recorded_steps(&direct.executor));
    let records = confirmed.executor.repo.records.lock().unwrap();
    assert!(records[0].is_success);
    // The agent's session, where its answer is, is reached from history: the
    // start is answered before it exists, and names the record instead.
    assert!(started.resource.is_none());
    assert_eq!(started.run_id, records[0].id);
    assert!(records[0].resource_id.is_some());
    assert_eq!(records[0].result["run"]["started_by"]["kind"], "manual");
}

#[tokio::test]
async fn a_failed_first_step_starts_no_agent() {
    let plan = host(Err("the search is down"));

    // Code runs after the start is answered, so its failure is in history.
    plan.executor
        .execute_confirmed(two_steps(), Uuid::from_u128(1))
        .await
        .unwrap();
    drain(&plan.executor).await;

    assert!(plan.agents.prepared.lock().unwrap().is_empty());
    assert!(plan.agents.prompts.lock().unwrap().is_empty());
    assert!(!plan.executor.repo.records.lock().unwrap()[0].is_success);
    assert_eq!(
        recorded_steps(&plan.executor).as_array().unwrap().len(),
        1,
        "only the step that ran"
    );
}

#[tokio::test]
async fn authority_or_budget_lost_after_the_first_step_starts_no_agent() {
    for reason in [
        SponsorshipPauseReason::ConsentRevoked,
        SponsorshipPauseReason::MembershipChanged,
        SponsorshipPauseReason::CeilingReached,
    ] {
        let Plan {
            agents, code, log, ..
        } = host(Ok(json!({ "unpaid": 7341 })));
        let steps = runner(&agents, &code).with_sponsorship(Arc::new(RefusesAfterCode {
            code: Arc::clone(&code),
            reason,
        }));
        let executor = over(steps, &log);

        executor
            .execute_confirmed(two_steps(), Uuid::from_u128(1))
            .await
            .unwrap();
        drain(&executor).await;

        assert_eq!(code.runs.lock().unwrap().len(), 1);
        assert!(agents.prepared.lock().unwrap().is_empty(), "{reason:?}");
        assert!(agents.prompts.lock().unwrap().is_empty(), "{reason:?}");
        assert!(!executor.repo.records.lock().unwrap()[0].is_success);
    }
}

#[tokio::test]
async fn a_used_up_allowance_starts_neither_step() {
    let plan = host(Ok(Value::Null));
    let denied = AiAdmissionError::Denied(ai_billing_core::DenyReason::AllowanceExhausted);
    let executor = plan.executor.with_admission(admission(Err(denied)));

    let refused = executor
        .execute_confirmed(two_steps(), Uuid::from_u128(1))
        .await
        .unwrap_err();

    assert!(refused.is::<AiAdmissionError>());
    drain(&executor).await;
    assert!(plan.code.runs.lock().unwrap().is_empty());
    assert!(plan.agents.prompts.lock().unwrap().is_empty());
}

#[tokio::test]
async fn one_confirmation_is_one_run() {
    let plan = host(Ok(json!({ "unpaid": 7341 })));
    let routine = two_steps();
    let confirmation = Uuid::from_u128(1);
    let confirm = || {
        plan.executor
            .execute_confirmed(routine.clone(), confirmation)
    };

    // Sent twice at once, then again after the run.
    let (first, second) = tokio::join!(confirm(), confirm());
    assert_eq!(
        [first.is_ok(), second.is_ok()]
            .iter()
            .filter(|ok| **ok)
            .count(),
        1
    );
    drain(&plan.executor).await;
    let again = confirm().await.unwrap_err();
    assert!(matches!(
        again.downcast_ref(),
        Some(ActionPolicyError::PlanAlreadyRan)
    ));

    assert_eq!(plan.code.runs.lock().unwrap().len(), 1);
    assert_eq!(plan.agents.prompts.lock().unwrap().len(), 1);
    assert_eq!(plan.executor.repo.records.lock().unwrap().len(), 1);
    // The refused one left the routine free, and a new confirmation runs.
    assert!(plan.executor.repo.claim.lock().unwrap().is_none());
    plan.executor
        .execute_confirmed(routine.clone(), Uuid::from_u128(2))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_confirmed_run_is_no_firings_run() {
    let plan = host(Ok(Value::Null));
    let due = two_steps();
    assert!(due.next_run_at.is_some_and(|at| at <= Utc::now()));

    plan.executor
        .execute_confirmed(due, Uuid::from_u128(1))
        .await
        .unwrap();
    drain(&plan.executor).await;

    let runs = plan.log.0.lock().unwrap();
    let keys: Vec<&str> = runs.keys().map(String::as_str).collect();
    assert_eq!(keys, ["plan:00000000-0000-0000-0000-000000000001"]);
}
