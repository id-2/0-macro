use super::*;
use agent_session_core::model::SessionVisibility;
use agent_session_core::routines::{
    PreparedRoutineSession, RoutineFailureReason, RoutinePromptAccepted, ValidatedRoutineSession,
};
use chrono::Utc;
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::generate_uuid_v7;
use serde_json::json;
use std::{collections::VecDeque, sync::Mutex};
use tokio::time::Instant;

use crate::{
    event_runs::{
        AuthorizedEventRun, ClaimToken, ClaimedEventRun, ConfigurationRevision,
        EventAccessCapability, EventExecutor, EventRunOutcome, PendingEventRun,
    },
    event_trigger::EventReference,
    execution::InProcessExecutor,
    models::{
        ActionExecutionRecord, ActionKind, ExecutionResult, RunVisibility, ScheduledAction,
        ScheduledActionUpdate,
    },
    ports::{ScheduledActionLiveUpdate, ScheduledActionRepo, ScheduledAgentRunner},
    program_runner::{ProgramRunner, test as program},
    waiting_runs::{AskedAction, OwnerAnswer},
};
use entity_access_core::models::{EntityAccessReceipt, ViewAccessLevel};
use entity_kind::EntityType;
use routine_program::RoutineProgram;
use rox_uuid::Uuid;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

const USER: &str = "macro|routine@rox.one";

struct NoModelAdmission;

impl ai_billing_core::AiAdmissionService for NoModelAdmission {
    fn admit<'a>(
        &'a self,
        _: &'a RoxUserIdStr<'_>,
        _: ai_usage_core::AiFeature,
    ) -> ai_billing_core::AdmissionFuture<'a> {
        panic!("agent funding must be decided by the session/harness service")
    }
}

#[tokio::test]
async fn agent_targets_delegate_admission_and_never_apply_the_model_gate() {
    use ai_billing_core::{AiAdmissionError, DenyReason};

    for admission_error in [
        None,
        Some(AiAdmissionError::Denied(DenyReason::AllowanceExhausted)),
        Some(AiAdmissionError::Unavailable),
    ] {
        let (sessions, runner) = program_runner(Sessions {
            prepare_error: admission_error.map(RoutineSessionError::Admission),
            statuses: Mutex::new([Ok(RoutineActionStatus::Succeeded)].into()),
            ..Default::default()
        });
        let live = Arc::new(Live::default());
        let executor = InProcessExecutor::new(
            Arc::new(UnusedRepo),
            runner,
            live.clone(),
            TaskTracker::new(),
            CancellationToken::new(),
        )
        .with_admission(Arc::new(NoModelAdmission));
        let run = event_run();
        let result = executor.execute(&run, std::future::pending()).await;
        let record = result.record.unwrap();
        let preparations = sessions.preparations.lock().unwrap();
        assert_eq!(preparations.len(), 1);
        assert_eq!(
            &preparations[0].selection.owner,
            run.action.owner_user().unwrap()
        );
        if let Some(error) = admission_error {
            assert_eq!(result.outcome, EventRunOutcome::Failed);
            assert!(!record.is_success);
            assert!(record.resource_id.is_none());
            assert_eq!(record.result["error"], error.to_string());
            assert!(sessions.prompts.lock().unwrap().is_empty());
            assert!(sessions.reads.lock().unwrap().is_empty());
            assert!(live.0.lock().unwrap().is_empty());
            // An admission refusal created no session, so there is none to stop.
            assert!(sessions.stops.lock().unwrap().is_empty());
        } else {
            assert_eq!(result.outcome, EventRunOutcome::Succeeded);
            assert!(record.is_success);
            assert_eq!(sessions.prompts.lock().unwrap().len(), 1);
            assert!(sessions.stops.lock().unwrap().is_empty());
        }
    }
}

#[tokio::test]
async fn agent_preparation_preserves_typed_admission_failures() {
    use ai_billing_core::{AiAdmissionError, DenyReason};
    for error in [
        AiAdmissionError::Denied(DenyReason::AllowanceExhausted),
        AiAdmissionError::Unavailable,
    ] {
        let runner = runner(Sessions {
            prepare_error: Some(RoutineSessionError::Admission(error)),
            ..Default::default()
        });
        let mut handle = ExecutionHandle::default();
        let returned = runner
            .prepare(&action(), &step(&action()), &[], &mut handle)
            .await
            .unwrap_err();
        assert_eq!(returned.downcast_ref::<AiAdmissionError>(), Some(&error));
        assert!(handle.resource.is_none());
        assert!(runner.sessions.reads.lock().unwrap().is_empty());
    }
}

#[derive(Default)]
struct Sessions {
    preparations: Mutex<Vec<PrepareRoutineSession>>,
    prompts: Mutex<Vec<PromptRoutineSession>>,
    reads: Mutex<Vec<(Instant, RoutineSessionAction)>>,
    stops: Mutex<Vec<RoutineSessionAction>>,
    statuses: Mutex<VecDeque<std::result::Result<RoutineActionStatus, RoutineSessionError>>>,
    prepare_error: Option<RoutineSessionError>,
    prompt_error: Option<RoutineSessionError>,
    wrong_session: bool,
    wrong_action: bool,
    stall_prepare: bool,
    stall_status: bool,
    /// The tool calls the session has made at each reading; the last stays.
    tool_calls: Mutex<VecDeque<u32>>,
}

impl RoutineSessions for Sessions {
    async fn activity(
        &self,
        _: RoutineSessionAction,
    ) -> std::result::Result<agent_session_core::routines::RoutineActivity, RoutineSessionError>
    {
        let mut calls = self.tool_calls.lock().unwrap();
        let tool_calls = match calls.len() {
            0 => 0,
            1 => calls[0],
            _ => calls.pop_front().unwrap_or_default(),
        };
        Ok(agent_session_core::routines::RoutineActivity {
            tool_calls,
            turns: 1,
        })
    }
    async fn validate(
        &self,
        _: ValidateRoutineSession,
    ) -> std::result::Result<ValidatedRoutineSession, RoutineSessionError> {
        panic!("preparation reauthorizes; runner must not preflight validation")
    }
    async fn prepare(
        &self,
        command: PrepareRoutineSession,
    ) -> std::result::Result<PreparedRoutineSession, RoutineSessionError> {
        self.preparations.lock().unwrap().push(command.clone());
        if self.stall_prepare {
            std::future::pending::<()>().await;
        }
        if let Some(error) = self.prepare_error {
            return Err(error);
        }
        let session_id = if self.wrong_session {
            AgentSessionId::new_from_uuid(generate_uuid_v7())
        } else {
            command.session_id
        };
        Ok(PreparedRoutineSession {
            reasoning_effort_applied: false,
            session_id,
        })
    }
    async fn prompt(
        &self,
        command: PromptRoutineSession,
    ) -> std::result::Result<RoutinePromptAccepted, RoutineSessionError> {
        self.prompts.lock().unwrap().push(command.clone());
        if let Some(error) = self.prompt_error {
            return Err(error);
        }
        let action_id = if self.wrong_action {
            AgentActionId::mint()
        } else {
            command.action.action_id
        };
        Ok(RoutinePromptAccepted {
            action_id,
            queued: true,
        })
    }
    async fn status(
        &self,
        command: RoutineSessionAction,
    ) -> std::result::Result<RoutineActionStatus, RoutineSessionError> {
        self.reads.lock().unwrap().push((Instant::now(), command));
        if self.stall_status {
            std::future::pending::<()>().await;
        }
        self.statuses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(RoutineActionStatus::Pending(
                RoutinePendingReason::Running,
            )))
    }
    async fn cancel(
        &self,
        command: RoutineSessionAction,
    ) -> std::result::Result<(), RoutineSessionError> {
        self.stops.lock().unwrap().push(command);
        Ok(())
    }
}

fn action() -> ScheduledAction {
    ScheduledAction {
        id: Some(generate_uuid_v7()),
        owner: Owner::User(RoxUserIdStr::parse_from_str(USER).unwrap()),
        name: "routine".into(),
        trigger: serde_json::from_value(
            json!({"type":"cron", "schedule":"0 0 * * * *", "timezone":"UTC"}),
        )
        .unwrap(),
        kind: ActionKind::Agent,
        task: json!({"agent":{"bot_id":generate_uuid_v7()}, "model":"runtime/model", "prompt":"Keep these instructions", "user_prompt":"Do this task"}),
        enabled: true,
        next_run_at: Some(Utc::now()),
        claimed: None,
        configuration_revision: ConfigurationRevision::INITIAL,
        event_activated_at: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
        run_visibility: RunVisibility::Unlisted,
        template_id: None,
        appearance: entity_kind::EntityAppearance::default(),
        suggestion_id: None,
        description: String::new(),
        sub_routine: None,
        bot: None,
    }
}

fn runner(sessions: Sessions) -> TargetRunner<Sessions> {
    TargetRunner::new(Arc::new(sessions))
}

/// What the executor runs: the program runner, handing agent steps to the
/// target runner under test.
type Program = ProgramRunner<TargetRunner<Sessions>, program::Content>;

fn program_runner(sessions: Sessions) -> (Arc<Sessions>, Arc<Program>) {
    let sessions = Arc::new(sessions);
    let runner = ProgramRunner::new(
        Arc::new(TargetRunner::new(Arc::clone(&sessions))),
        Arc::new(program::Content(Ok(json!({})), None)),
    );
    (sessions, Arc::new(runner))
}

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(USER).unwrap()
}

/// The routine's only step: its agent.
fn step(action: &ScheduledAction) -> AgentStep {
    RoutineProgram::from_task(&action.task)
        .unwrap()
        .agent_steps()[0]
        .clone()
}

/// The owner's extension tools as listed now, and what was bound.
#[derive(Default)]
struct Tools {
    available: Vec<String>,
    bound: Mutex<Vec<(Uuid, Vec<String>)>>,
}

#[async_trait::async_trait]
impl RoutineExtensionTools for Tools {
    async fn available(
        &self,
        user: &RoxUserIdStr<'static>,
        wanted: &[String],
    ) -> Result<Vec<String>> {
        assert_eq!(user, &owner());
        Ok(wanted
            .iter()
            .filter(|tool| self.available.contains(tool))
            .cloned()
            .collect())
    }

    async fn bind(&self, session: Uuid, tools: &[String]) -> Result<()> {
        self.bound.lock().unwrap().push((session, tools.to_vec()));
        Ok(())
    }
}

/// A routine whose agent step names `tools`.
fn action_with_tools(tools: &[&str]) -> ScheduledAction {
    ScheduledAction {
        task: json!({"steps": [{
            "type": "agent",
            "agent": {"bot_id": generate_uuid_v7()},
            "model": "runtime/model",
            "instructions": "Do this task",
            "tools": tools,
        }]}),
        ..action()
    }
}

#[tokio::test]
async fn a_step_gets_exactly_the_extension_tools_it_names_when_its_owner_has_them() {
    let tools = Arc::new(Tools {
        available: vec![
            "ext__acme__weekly_report".to_owned(),
            "ext__acme__other".to_owned(),
        ],
        ..Default::default()
    });
    let runner = runner(Sessions::default()).with_extension_tools(tools.clone());
    let action = action_with_tools(&["ext__acme__weekly_report"]);
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    assert_eq!(
        *tools.bound.lock().unwrap(),
        [(
            handle.session_id,
            vec!["ext__acme__weekly_report".to_owned()]
        )]
    );
}

#[tokio::test]
async fn a_step_whose_extension_tool_was_turned_off_or_revoked_fails_before_its_session() {
    let tools = Arc::new(Tools {
        available: vec!["ext__acme__other".to_owned()],
        ..Default::default()
    });
    let action = action_with_tools(&["ext__acme__other", "ext__acme__weekly_report"]);
    for runner in [
        runner(Sessions::default()).with_extension_tools(tools.clone()),
        // A host that composes no extension platform has none to give.
        runner(Sessions::default()),
    ] {
        let mut handle = ExecutionHandle::default();
        let error = runner
            .prepare(&action, &step(&action), &[], &mut handle)
            .await
            .unwrap_err();
        let refusal = error.downcast_ref::<RoutineToolsUnavailable>().unwrap();
        assert!(refusal.0.contains(&"ext__acme__weekly_report".to_owned()));
        assert!(refusal.to_string().starts_with("Permission denied"));
        assert!(runner.sessions.preparations.lock().unwrap().is_empty());
        assert!(handle.resource.is_none() && handle.agent.is_none());
    }
    assert!(tools.bound.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_step_naming_no_extension_tool_binds_none() {
    let tools = Arc::new(Tools::default());
    let runner = runner(Sessions::default()).with_extension_tools(tools.clone());
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action(), &step(&action()), &[], &mut handle)
        .await
        .unwrap();
    assert!(tools.bound.lock().unwrap().is_empty());
}

const PROMPT: &str = "Routine instructions\nDo this task";

fn assert_identity(
    identity: &RoutineSessionAction,
    action: &ScheduledAction,
    handle: &ExecutionHandle,
) {
    assert_eq!(&identity.owner, action.owner_user().unwrap());
    assert_eq!(identity.session_id.as_uuid(), handle.session_id);
    assert_eq!(identity.action_id.as_uuid(), handle.action_id);
    assert_eq!(
        serde_json::to_value(identity.bot_id).unwrap(),
        action
            .task
            .get("agent")
            .filter(|agent| !agent.is_null())
            .map(|agent| agent["bot_id"].clone())
            .unwrap_or_else(|| json!(bot_id::ROX_NEW_BOT_ID))
    );
}

#[tokio::test]
async fn model_targets_use_macro_sessions_with_the_selected_model() {
    {
        let runner = runner(Sessions {
            statuses: Mutex::new([Ok(RoutineActionStatus::Succeeded)].into()),
            ..Default::default()
        });
        let mut action = action();
        action.task.as_object_mut().unwrap().remove("agent");
        action.run_visibility = RunVisibility::Listed;
        let mut handle = ExecutionHandle::default();
        runner
            .prepare(&action, &step(&action), &[], &mut handle)
            .await
            .unwrap();
        let context = TriggerContext::Routine(trigger_context::RoutineContext {
            routine_id: action.id.unwrap(),
            name: action.name.clone(),
            owner: trigger_context::ContextPerson {
                id: USER.into(),
                name: "routine@rox.one".into(),
                email: Some("routine@rox.one".into()),
            },
            instructions: "Do this task".into(),
            triggers: Vec::new(),
            firing: trigger_context::RoutineFiring::Manual {
                requested_at: Utc::now(),
            },
        });
        runner
            .run(&owner(), &handle, PROMPT.into(), Some(context.clone()))
            .await
            .unwrap();
        runner.cancel(&owner(), &handle).await.unwrap();

        let preparations = runner.sessions.preparations.lock().unwrap();
        assert_eq!(preparations.len(), 1);
        assert_eq!(preparations[0].selection.bot_id, bot_id::ROX_NEW_BOT_ID);
        assert_eq!(
            preparations[0].selection.model.as_deref(),
            Some("runtime/model")
        );
        assert_eq!(
            &preparations[0].selection.owner,
            action.owner_user().unwrap()
        );
        assert_eq!(preparations[0].session_id.as_uuid(), handle.session_id);
        // The session records that a routine started it, and is listed the
        // way the routine says.
        assert_eq!(preparations[0].source, SessionSource::Routine);
        assert_eq!(preparations[0].visibility, SessionVisibility::Listed);

        let prompts = runner.sessions.prompts.lock().unwrap();
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0].prompt, PROMPT);
        assert_eq!(prompts[0].context, Some(context));
        let identity = &prompts[0].action;
        assert_eq!(identity.bot_id, bot_id::ROX_NEW_BOT_ID);
        assert_eq!(identity.session_id.as_uuid(), handle.session_id);
        assert_eq!(identity.action_id.as_uuid(), handle.action_id);
        assert_eq!(&identity.owner, action.owner_user().unwrap());
        assert_identity(
            &runner.sessions.reads.lock().unwrap()[0].1,
            &action,
            &handle,
        );
        assert_identity(&runner.sessions.stops.lock().unwrap()[0], &action, &handle);
        let resource = handle.resource.unwrap();
        assert_eq!(resource.resource_type, ExecutionResourceType::Agent);
        assert_eq!(resource.id, handle.session_id.to_string());
    }
}

#[tokio::test(start_paused = true)]
async fn fast_completion_keeps_owner_override_and_ids_in_one_prompt() {
    let runner = runner(Sessions {
        statuses: Mutex::new([Ok(RoutineActionStatus::Succeeded)].into()),
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    let start = Instant::now();
    runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap();
    assert_eq!(Instant::now(), start);
    let preparations = runner.sessions.preparations.lock().unwrap();
    assert_eq!(preparations.len(), 1);
    assert_eq!(
        preparations[0].selection.model.as_deref(),
        Some("runtime/model")
    );
    assert_eq!(
        &preparations[0].selection.owner,
        action.owner_user().unwrap()
    );
    let prompts = runner.sessions.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 1);
    assert_identity(&prompts[0].action, &action, &handle);
    assert_eq!(prompts[0].prompt, PROMPT);
    assert_eq!(
        handle.resource.unwrap().resource_type,
        ExecutionResourceType::Agent
    );
    assert!(runner.sessions.stops.lock().unwrap().is_empty());
}

#[tokio::test]
async fn omitted_override_preserves_persona_default() {
    let runner = runner(Sessions::default());
    let mut action = action();
    action.task.as_object_mut().unwrap().remove("model");
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    assert_eq!(
        runner.sessions.preparations.lock().unwrap()[0]
            .selection
            .model,
        None
    );
}

#[tokio::test(start_paused = true)]
async fn safe_reads_back_off_and_recover_without_replaying_prompt() {
    let runner = runner(Sessions {
        statuses: Mutex::new(
            [
                Err(RoutineSessionError::OperationFailed),
                Err(RoutineSessionError::RuntimeUnavailable),
                Ok(RoutineActionStatus::Pending(
                    RoutinePendingReason::Permission,
                )),
                Ok(RoutineActionStatus::Pending(
                    RoutinePendingReason::Elicitation,
                )),
                Ok(RoutineActionStatus::Pending(
                    RoutinePendingReason::Disconnected,
                )),
                Ok(RoutineActionStatus::Succeeded),
            ]
            .into(),
        ),
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap();
    let reads = runner.sessions.reads.lock().unwrap();
    let delays: Vec<_> = reads
        .windows(2)
        .map(|pair| (pair[1].0 - pair[0].0).as_secs())
        .collect();
    assert_eq!(delays, [1, 2, 4, 8, 10]);
    for (_, identity) in reads.iter() {
        assert_identity(identity, &action, &handle);
    }
    assert_eq!(runner.sessions.prompts.lock().unwrap().len(), 1);
}

/// Keeps when runs were said to wait; saying it fails the first time. The
/// flag says that the runs' bot is paused.
#[derive(Default)]
struct WaitLog(Mutex<Vec<(Uuid, bool)>>, bool);

#[async_trait::async_trait]
impl RunLog for WaitLog {
    async fn begin(
        &self,
        _: crate::run_lifecycle::NewRun,
    ) -> Result<crate::run_lifecycle::BeginRun> {
        unimplemented!()
    }

    async fn postpone(&self, _: Uuid, _: chrono::DateTime<Utc>) -> Result<()> {
        unimplemented!()
    }

    async fn finish(
        &self,
        _: Uuid,
        _: crate::run_lifecycle::RunStatus,
        _: chrono::DateTime<Utc>,
    ) -> Result<bool> {
        unimplemented!()
    }

    async fn set_waiting(&self, run_id: Uuid, waiting: bool) -> Result<()> {
        let mut said = self.0.lock().unwrap();
        said.push((run_id, waiting));
        anyhow::ensure!(said.len() > 1, "the store is unreachable");
        Ok(())
    }

    async fn is_dry_run(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn is_bot_paused(&self, _: Uuid) -> Result<bool> {
        Ok(self.1)
    }

    async fn record_external_action(
        &self,
        _: Uuid,
        _: &str,
        _: &str,
    ) -> std::result::Result<(), crate::run_lifecycle::RecordActionError> {
        unimplemented!()
    }
}

/// A run whose first turn is over, against `runner`.
async fn run_once(runner: &TargetRunner<Sessions>) -> (ExecutionHandle, Result<()>) {
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    let result = runner.run(&owner(), &handle, PROMPT.into(), None).await;
    (handle, result)
}

/// A pause lets the step in progress finish: the run stops once its agent
/// goes on to the next one, and not before.
#[tokio::test(start_paused = true)]
async fn pausing_a_bot_stops_its_run_after_the_step_in_progress() {
    let pause = Arc::new(WaitLog(Mutex::default(), true));
    let halted = runner(Sessions {
        tool_calls: Mutex::new([3, 3, 3, 4].into()),
        ..Default::default()
    })
    .with_run_log(pause.clone());
    let (_, result) = run_once(&halted).await;
    assert_eq!(
        result.unwrap_err().downcast_ref(),
        Some(&RunHalted::BotPaused)
    );
    assert_eq!(halted.sessions.reads.lock().unwrap().len(), 4);

    // One that ends with the step it was at just ends.
    let ended = runner(Sessions {
        tool_calls: Mutex::new([3].into()),
        statuses: Mutex::new(
            [
                Ok(RoutineActionStatus::Pending(RoutinePendingReason::Running)),
                Ok(RoutineActionStatus::Succeeded),
            ]
            .into(),
        ),
        ..Default::default()
    })
    .with_run_log(pause);
    run_once(&ended).await.1.unwrap();
}

/// What a run asked, once unreadable.
struct Asked(Mutex<Vec<Result<Vec<AskedAction>>>>);

#[async_trait::async_trait]
impl OwnerAnswers for Asked {
    async fn of_run(&self, _: Uuid, _: chrono::DateTime<Utc>) -> Result<Vec<AskedAction>> {
        self.0.lock().unwrap().remove(0)
    }

    async fn routine_edited(
        &self,
        _: &RoxUserIdStr<'static>,
    ) -> Result<crate::waiting_runs::RoutineEdited> {
        unimplemented!()
    }
}

#[derive(Default)]
struct Replies(Mutex<Vec<(RoutineSessionAction, Option<SponsorshipBindingToken>)>>);

#[async_trait::async_trait]
impl SessionReplies for Replies {
    async fn reply(
        &self,
        to: RoutineSessionAction,
        _: String,
        binding: Option<SponsorshipBindingToken>,
    ) -> Result<()> {
        self.0.lock().unwrap().push((to, binding));
        Ok(())
    }
}

#[tokio::test(start_paused = true)]
async fn a_turn_that_asked_the_owner_ends_as_a_wait_and_goes_on_in_the_same_session() {
    let until = Utc::now() + chrono::Duration::hours(24);
    let question = AskedAction {
        summary: "Send email".into(),
        answer: OwnerAnswer::Waiting,
        expires_at: until,
    };
    let runner = Arc::new(
        runner(Sessions {
            statuses: Mutex::new(vec![Ok(RoutineActionStatus::Succeeded); 3].into()),
            ..Default::default()
        })
        .with_owner_answers(Arc::new(Asked(Mutex::new(vec![
            Err(anyhow::anyhow!("the store is unreachable")),
            Ok(vec![question]),
            Ok(Vec::new()),
        ])))),
    );
    let (handle, result) = run_once(&runner).await;
    assert_eq!(
        result.unwrap_err().downcast_ref(),
        Some(&WaitsForOwner::until(until))
    );

    let replies = Arc::new(Replies::default());
    let sessions = SessionContinuations {
        runner: runner.clone(),
        replies: replies.clone(),
    };
    let mut next = ExecutionHandle::default();
    next.session_id = handle.session_id;
    next.agent = handle.agent;
    sessions
        .go_on(&action(), &next, "approved".into())
        .await
        .unwrap();

    let told = replies.0.lock().unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0.session_id.as_uuid(), handle.session_id);
    // A prompt of its own: its end is not the first one's.
    assert_ne!(told[0].0.action_id.as_uuid(), handle.action_id);
    assert!(told[0].1.is_none());
    assert_eq!(runner.sessions.prompts.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_run_is_recorded_as_waiting_only_while_its_owner_is_asked() {
    let pending = |reason| Ok(RoutineActionStatus::Pending(reason));
    let log = Arc::new(WaitLog::default());
    let runner = runner(Sessions {
        statuses: Mutex::new(
            [
                pending(RoutinePendingReason::Running),
                pending(RoutinePendingReason::Permission),
                pending(RoutinePendingReason::Elicitation),
                pending(RoutinePendingReason::Permission),
                pending(RoutinePendingReason::Running),
                Ok(RoutineActionStatus::Succeeded),
            ]
            .into(),
        ),
        ..Default::default()
    })
    .with_run_log(log.clone());
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap();

    // Said again after the failure, then not repeated while it still waits.
    let run_id = handle.session_id;
    assert_eq!(
        *log.0.lock().unwrap(),
        [(run_id, true), (run_id, true), (run_id, false)]
    );
}

#[tokio::test(start_paused = true)]
async fn repeated_status_failures_are_bounded() {
    let runner = runner(Sessions {
        statuses: Mutex::new(vec![Err(RoutineSessionError::OperationFailed); 10].into()),
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    let error = runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref(),
        Some(&RoutineSessionError::OperationFailed)
    );
    assert_eq!(
        runner.sessions.reads.lock().unwrap().len(),
        usize::from(MAX_STATUS_FAILURES)
    );
    assert_eq!(runner.sessions.prompts.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn stalled_status_reads_are_bounded_too() {
    let runner = runner(Sessions {
        stall_status: true,
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    assert!(
        runner
            .run(&owner(), &handle, PROMPT.into(), None)
            .await
            .is_err()
    );
    assert_eq!(
        runner.sessions.reads.lock().unwrap().len(),
        usize::from(MAX_STATUS_FAILURES)
    );
}

#[tokio::test]
async fn ambiguous_prompt_is_never_retried_and_keeps_resource_for_failed_history() {
    let runner = runner(Sessions {
        prompt_error: Some(RoutineSessionError::PromptDeliveryUnknown),
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    assert!(
        runner
            .run(&owner(), &handle, PROMPT.into(), None)
            .await
            .is_err()
    );
    runner.cancel(&owner(), &handle).await.unwrap();
    assert_eq!(runner.sessions.prompts.lock().unwrap().len(), 1);
    assert!(runner.sessions.reads.lock().unwrap().is_empty());
    assert_identity(&runner.sessions.stops.lock().unwrap()[0], &action, &handle);
    assert_eq!(handle.resource.unwrap().id, handle.session_id.to_string());
}

#[tokio::test]
async fn offline_byoa_and_rejected_overrides_never_fall_back() {
    for error in [
        RoutineSessionError::RuntimeUnavailable,
        RoutineSessionError::ModelMismatch,
        RoutineSessionError::Forbidden,
        RoutineSessionError::PersonaUnavailable,
    ] {
        let runner = runner(Sessions {
            prepare_error: Some(error),
            statuses: Mutex::new([Err(RoutineSessionError::OperationFailed)].into()),
            ..Default::default()
        });
        let action = action();
        let mut handle = ExecutionHandle::default();
        assert_eq!(
            runner
                .prepare(&action, &step(&action), &[], &mut handle)
                .await
                .unwrap_err()
                .downcast_ref(),
            Some(&error)
        );
        assert_eq!(
            handle.resource.is_some(),
            error == RoutineSessionError::ModelMismatch
        );
        runner.cancel(&owner(), &handle).await.unwrap();
        assert_identity(&runner.sessions.stops.lock().unwrap()[0], &action, &handle);
        assert!(runner.sessions.prompts.lock().unwrap().is_empty());
        assert_eq!(runner.sessions.preparations.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn ambiguous_prepare_can_establish_resource_with_safe_read_but_never_prompts() {
    let runner = runner(Sessions {
        prepare_error: Some(RoutineSessionError::OperationFailed),
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    assert!(
        runner
            .prepare(&action, &step(&action), &[], &mut handle)
            .await
            .is_err()
    );
    assert_eq!(handle.resource.unwrap().id, handle.session_id.to_string());
    assert_eq!(runner.sessions.reads.lock().unwrap().len(), 1);
    assert!(runner.sessions.prompts.lock().unwrap().is_empty());
}

#[tokio::test]
async fn mismatched_session_or_action_never_reports_success() {
    let action = action();
    for wrong_session in [true, false] {
        let runner = runner(Sessions {
            wrong_session,
            wrong_action: !wrong_session,
            ..Default::default()
        });
        let mut handle = ExecutionHandle::default();
        let prepared = runner
            .prepare(&action, &step(&action), &[], &mut handle)
            .await;
        if wrong_session {
            assert!(prepared.is_err());
            assert!(handle.resource.is_none());
            assert!(runner.sessions.prompts.lock().unwrap().is_empty());
        } else {
            prepared.unwrap();
            assert!(
                runner
                    .run(&owner(), &handle, PROMPT.into(), None)
                    .await
                    .is_err()
            );
        }
        assert!(runner.sessions.reads.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn all_terminal_failures_and_authorization_errors_fail_without_retry() {
    let statuses = [
        Ok(RoutineActionStatus::Failed(RoutineFailureReason::Cancelled)),
        Ok(RoutineActionStatus::Failed(RoutineFailureReason::Refusal)),
        Ok(RoutineActionStatus::Failed(RoutineFailureReason::MaxTokens)),
        Ok(RoutineActionStatus::Failed(
            RoutineFailureReason::MaxTurnRequests,
        )),
        Ok(RoutineActionStatus::Failed(
            RoutineFailureReason::RuntimeError,
        )),
        Ok(RoutineActionStatus::Failed(
            RoutineFailureReason::UnknownStopReason,
        )),
        Err(RoutineSessionError::Forbidden),
        Err(RoutineSessionError::SessionMismatch),
    ];
    for status in statuses {
        let runner = runner(Sessions {
            statuses: Mutex::new([status].into()),
            ..Default::default()
        });
        let action = action();
        let mut handle = ExecutionHandle::default();
        runner
            .prepare(&action, &step(&action), &[], &mut handle)
            .await
            .unwrap();
        assert!(
            runner
                .run(&owner(), &handle, PROMPT.into(), None)
                .await
                .is_err()
        );
        assert_eq!(runner.sessions.reads.lock().unwrap().len(), 1);
    }
}

// Event execution never writes to the cron repository: the worker owns finalization.
struct UnusedRepo;
impl ScheduledActionRepo for UnusedRepo {
    async fn set_appearance(
        &self,
        _change: crate::appearance::ChangeAppearance,
    ) -> Result<crate::appearance::AppearanceSet> {
        anyhow::bail!("appearance writes are not supported by this execution-only adapter")
    }

    async fn create_action(
        &self,
        _: ScheduledAction,
        _: Option<crate::routine_limit::RoutineLimit>,
    ) -> Result<ScheduledAction> {
        unimplemented!()
    }
    async fn get_owned_actions(&self, _: &RoxUserIdStr<'static>) -> Result<Vec<ScheduledAction>> {
        unimplemented!()
    }
    async fn get_actions_by_ids(&self, _: &[Uuid]) -> Result<Vec<ScheduledAction>> {
        unimplemented!()
    }
    async fn get_action(&self, _: &Uuid) -> Result<Option<ScheduledAction>> {
        unimplemented!()
    }
    async fn get_next_unclaimed_actions(&self, _: i64) -> Result<Vec<ScheduledAction>> {
        unimplemented!()
    }
    async fn update_action(
        &self,
        _: ScheduledAction,
        _: Option<crate::routine_limit::RoutineLimit>,
        _: Option<Uuid>,
    ) -> Result<ScheduledAction> {
        unimplemented!()
    }
    async fn delete_action(&self, _: &Uuid) -> Result<()> {
        unimplemented!()
    }
    async fn claim_action(
        &self,
        _: &Uuid,
        _: ConfigurationRevision,
        _expected_next_run_at: Option<chrono::DateTime<chrono::Utc>>,
    ) -> Result<ClaimToken> {
        unimplemented!()
    }
    async fn claim_dry_run(&self, _: &Uuid, _: ConfigurationRevision) -> Result<ClaimToken> {
        unimplemented!()
    }
    async fn release_action(&self, _: &Uuid, _: ClaimToken) -> Result<()> {
        unimplemented!()
    }
    async fn create_execution_record(&self, _: ActionExecutionRecord) -> Result<()> {
        unimplemented!()
    }
    async fn get_execution_records(&self, _: &Uuid) -> Result<Vec<ActionExecutionRecord>> {
        unimplemented!()
    }
    async fn last_runs(
        &self,
        _: &[Uuid],
    ) -> Result<std::collections::HashMap<Uuid, ActionExecutionRecord>> {
        unimplemented!()
    }
    async fn update_next_run_at(&self, _: &Uuid) -> Result<()> {
        unimplemented!()
    }
    async fn update_last_executed(&self, _: &Uuid, _: chrono::DateTime<Utc>) -> Result<()> {
        unimplemented!()
    }
}

#[derive(Default)]
struct Live(Mutex<Vec<ScheduledActionUpdate>>);
impl ScheduledActionLiveUpdate for Live {
    async fn publish_update(&self, update: ScheduledActionUpdate) {
        self.0.lock().unwrap().push(update);
    }
}

fn event_run() -> ClaimedEventRun {
    let mut action = action();
    action.trigger = serde_json::from_value(json!({
        "type":"events", "filters":[{"events":["document.updated"]}],
    }))
    .unwrap();
    let event: EventReference = serde_json::from_value(json!({
        "event_id":generate_uuid_v7(), "event_name":"document.updated",
        "entity_id":generate_uuid_v7(), "message_id":null,
    }))
    .unwrap();
    ClaimedEventRun {
        run: AuthorizedEventRun {
            access: EventAccessCapability::Document(
                EntityAccessReceipt::<ViewAccessLevel>::dangerously_assert_authenticated_user(
                    RoxUserIdStr::parse_from_str(USER).unwrap(),
                    &event.entity_id().unwrap().to_string(),
                    EntityType::Document,
                ),
            ),
            pending: PendingEventRun {
                action_id: action.id.unwrap(),
                revision: action.configuration_revision,
                event,
                retried_since: Utc::now(),
                condition_met: false,
                traceparent: None,
            },
        },
        joined: Vec::new(),
        action,
        token: ClaimToken::generate(),
        started_at: Utc::now(),
        deadline: Utc::now() + chrono::Duration::seconds(3),
    }
}

#[tokio::test(start_paused = true)]
async fn executor_deadline_stops_preallocated_session_even_during_preparation() {
    for stall_prepare in [true, false] {
        let (sessions, runner) = program_runner(Sessions {
            stall_prepare,
            stall_status: true,
            ..Default::default()
        });
        let live = Arc::new(Live::default());
        let executor = InProcessExecutor::new(
            Arc::new(UnusedRepo),
            runner,
            live.clone(),
            TaskTracker::new(),
            CancellationToken::new(),
        );
        let run = event_run();
        let result = executor.execute(&run, std::future::pending()).await;
        assert_eq!(result.outcome, EventRunOutcome::Failed);
        let record = result.record.unwrap();
        assert!(!record.is_success);
        let result: ExecutionResult = serde_json::from_value(record.result).unwrap();
        assert_eq!(result.resource.is_some(), !stall_prepare);
        let preparations = sessions.preparations.lock().unwrap();
        let stops = sessions.stops.lock().unwrap();
        assert_eq!(stops.len(), 1);
        assert_eq!(stops[0].session_id, preparations[0].session_id);
        assert_eq!(&stops[0].owner, run.action.owner_user().unwrap());
        if let Some(resource) = result.resource {
            assert_eq!(resource.resource_type, ExecutionResourceType::Agent);
            assert_eq!(resource.id, stops[0].session_id.to_string());
            let updates = live.0.lock().unwrap();
            assert!(matches!(
                &updates[..],
                [
                    ScheduledActionUpdate::Started { chat_id: None, .. },
                    ScheduledActionUpdate::Stopped {
                        chat_id: None,
                        is_success: false,
                        ..
                    },
                ]
            ));
        }
    }
}

#[tokio::test]
async fn executor_failed_model_prompt_keeps_session_history_and_stops_once() {
    let (sessions, runner) = program_runner(Sessions {
        prompt_error: Some(RoutineSessionError::PromptDeliveryUnknown),
        ..Default::default()
    });
    let executor = InProcessExecutor::new(
        Arc::new(UnusedRepo),
        runner,
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    );
    let mut run = event_run();
    run.action.task.as_object_mut().unwrap().remove("agent");
    let result = executor.execute(&run, std::future::pending()).await;
    assert_eq!(result.outcome, EventRunOutcome::Failed);
    let record = result.record.unwrap();
    let metadata: ExecutionResult = serde_json::from_value(record.result).unwrap();
    let resource = metadata.resource.unwrap();
    assert_eq!(resource.resource_type, ExecutionResourceType::Agent);
    assert_eq!(record.resource_id, Some(resource.id));
    assert_eq!(sessions.prompts.lock().unwrap().len(), 1);
    assert_eq!(sessions.stops.lock().unwrap().len(), 1);
    assert_eq!(
        sessions.stops.lock().unwrap()[0].bot_id,
        bot_id::ROX_NEW_BOT_ID
    );
}

#[tokio::test]
async fn executor_failed_prompt_finalizes_agent_history_and_stops_once() {
    use ai_billing_core::{AiAdmissionError, DenyReason};
    for error in [
        RoutineSessionError::PromptDeliveryUnknown,
        RoutineSessionError::Admission(AiAdmissionError::Denied(DenyReason::AllowanceExhausted)),
        RoutineSessionError::Admission(AiAdmissionError::Unavailable),
    ] {
        let (sessions, runner) = program_runner(Sessions {
            prompt_error: Some(error),
            ..Default::default()
        });
        let live = Arc::new(Live::default());
        let executor = InProcessExecutor::new(
            Arc::new(UnusedRepo),
            runner,
            live.clone(),
            TaskTracker::new(),
            CancellationToken::new(),
        );
        let result = executor.execute(&event_run(), std::future::pending()).await;
        assert_eq!(result.outcome, EventRunOutcome::Failed);
        let record = result.record.unwrap();
        let metadata: ExecutionResult = serde_json::from_value(record.result).unwrap();
        let resource = metadata.resource.unwrap();
        assert_eq!(resource.resource_type, ExecutionResourceType::Agent);
        assert_eq!(record.resource_id, Some(resource.id));
        assert_eq!(metadata.error, Some(error.to_string()));
        assert_eq!(
            serde_json::to_value(&metadata.steps).unwrap(),
            json!([{ "path": "0", "kind": "agent", "error": error.to_string() }])
        );
        assert_eq!(sessions.prompts.lock().unwrap().len(), 1);
        assert_eq!(sessions.stops.lock().unwrap().len(), 1);
        assert!(matches!(
            live.0.lock().unwrap().as_slice(),
            [
                ScheduledActionUpdate::Started { .. },
                ScheduledActionUpdate::Stopped {
                    is_success: false,
                    ..
                },
            ]
        ));
    }
}

#[tokio::test]
async fn invalid_targets_and_non_user_owners_never_reach_sessions() {
    let (sessions, runner) = program_runner(Sessions::default());
    let mut action = action();
    action.owner = Owner::Team(generate_uuid_v7());
    assert!(
        runner
            .prepare(&action, &mut ExecutionHandle::default())
            .await
            .is_err()
    );
    action.owner = Owner::User(RoxUserIdStr::parse_from_str(USER).unwrap());
    for value in [
        json!({}),
        json!({"model":" ", "prompt":"", "user_prompt":""}),
    ] {
        action.task = value;
        assert!(
            runner
                .prepare(&action, &mut ExecutionHandle::default())
                .await
                .is_err()
        );
    }
    assert!(sessions.preparations.lock().unwrap().is_empty());
}

#[tokio::test]
async fn preparation_carries_the_routine_apps_and_fails_when_one_is_disconnected() {
    let apps = [bots_core::models::AgentMcpServer {
        app_slug: "linear".into(),
        server_name: "Linear".into(),
    }];
    let connected = runner(Sessions::default());
    let action = action();
    let mut handle = ExecutionHandle::default();
    connected
        .prepare(&action, &step(&action), &apps, &mut handle)
        .await
        .unwrap();
    assert_eq!(
        connected.sessions.preparations.lock().unwrap()[0]
            .selection
            .mcp_servers,
        apps
    );

    let disconnected = runner(Sessions {
        prepare_error: Some(RoutineSessionError::AppNotConnected),
        ..Default::default()
    });
    let mut handle = ExecutionHandle::default();
    let error = disconnected
        .prepare(&action, &step(&action), &apps, &mut handle)
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref(),
        Some(&RoutineAppsError::NotConnected(vec!["Linear".into()]))
    );
    assert!(handle.resource.is_none());
}

#[tokio::test]
async fn a_run_refused_over_its_apps_says_which_apps_to_fix() {
    let mut action = action();
    action.task["mcp_servers"] = json!([
        {"app_slug": "github", "server_name": "GitHub"},
        {"app_slug": "slack", "server_name": "Slack"},
        {"app_slug": "slack_v2", "server_name": "Slack"},
    ]);
    for (refusal, expected) in [
        (
            RoutineSessionError::AppNotConnected,
            RoutineAppsError::NotConnected(vec!["GitHub".into(), "Slack".into()]),
        ),
        (
            RoutineSessionError::AppsUnsupported,
            RoutineAppsError::Unsupported(vec!["GitHub".into(), "Slack".into()]),
        ),
    ] {
        let (_, runner) = program_runner(Sessions {
            prepare_error: Some(refusal),
            ..Default::default()
        });
        let error = runner
            .prepare(&action, &mut ExecutionHandle::default())
            .await
            .unwrap_err();
        assert_eq!(error.downcast_ref(), Some(&expected));
        // What the run's history shows.
        let message = error.to_string();
        assert!(
            message.contains("GitHub and Slack"),
            "{message} names the apps"
        );
    }
}

#[tokio::test]
async fn a_program_hands_its_apps_to_the_agent_it_opens_up_front() {
    let (sessions, runner) = program_runner(Sessions::default());
    let mut action = action();
    action.task["mcp_servers"] = json!([{"app_slug": "linear", "server_name": "Linear"}]);
    runner
        .prepare(&action, &mut ExecutionHandle::default())
        .await
        .unwrap();
    assert_eq!(
        sessions.preparations.lock().unwrap()[0]
            .selection
            .mcp_servers,
        vec![bots_core::models::AgentMcpServer {
            app_slug: "linear".into(),
            server_name: "Linear".into(),
        }]
    );
}

/// Open and closed sponsored runs, as the gateway's store would hold them.
#[derive(Default)]
struct Runs {
    opened: Mutex<Vec<SponsoredRun>>,
    closed: Mutex<Vec<Uuid>>,
}

impl SponsoredRuns for Runs {
    fn open<'a>(&'a self, run: &'a SponsoredRun) -> futures::future::BoxFuture<'a, Result<()>> {
        self.opened.lock().unwrap().push(run.clone());
        Box::pin(async { Ok(()) })
    }
    fn close(&self, run_id: Uuid) -> futures::future::BoxFuture<'_, Result<()>> {
        self.closed.lock().unwrap().push(run_id);
        Box::pin(async { Ok(()) })
    }
    fn open_for_bot(
        &self,
        _: BotId,
    ) -> futures::future::BoxFuture<'_, Result<Option<SponsoredRun>>> {
        panic!("the runner never looks runs up")
    }
    fn get(&self, _: Uuid) -> futures::future::BoxFuture<'_, Result<Option<SponsoredRun>>> {
        panic!("the runner never looks runs up")
    }
}

const BINDING_KEY: &str = "test binding key";

fn sponsored_runner(sessions: Sessions) -> (TargetRunner<Sessions>, Arc<Runs>) {
    let runs = Arc::new(Runs::default());
    let runner = runner(sessions)
        .with_sponsored_runs(Arc::clone(&runs) as _, BindingSigner::new(BINDING_KEY));
    (runner, runs)
}

fn grant(action: &ScheduledAction) -> crate::sponsorship::SponsorshipGrant {
    crate::sponsorship::SponsorshipGrant {
        job_id: action.id.unwrap(),
        terms_version: 3,
        scope_digest: "scope".into(),
        terms_digest: "terms".into(),
        configuration_revision: 1,
        payer_user_id: RoxUserIdStr::parse_from_str("macro|payer@rox.one").unwrap(),
        payer_account_id: None,
        membership_generation: 7,
        team_id: None,
        ceiling_micro_usd: 5_000_000,
        term: crate::sponsorship::SponsorshipTerm {
            starts_at: Utc::now(),
            ends_at: None,
        },
    }
}

/// A prepared handle of a run its schedule's consented sponsorship pays for.
async fn sponsored_handle(
    runner: &TargetRunner<Sessions>,
    action: &ScheduledAction,
) -> ExecutionHandle {
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(action, &step(action), &[], &mut handle)
        .await
        .unwrap();
    handle.sponsorship = Some(grant(action));
    handle.deadline = Some(Utc::now() + chrono::Duration::minutes(10));
    handle
}

/// A sponsored step's prompt carries a binding to a run recorded open for
/// exactly that step, its schedule, payer, terms and membership generation
/// until its deadline; the record closes once the step ends.
#[tokio::test]
async fn a_sponsored_step_binds_its_prompt_to_its_open_run_and_closes_it() {
    let (runner, runs) = sponsored_runner(Sessions {
        statuses: Mutex::new([Ok(RoutineActionStatus::Succeeded)].into()),
        ..Default::default()
    });
    let action = action();
    let handle = sponsored_handle(&runner, &action).await;
    runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap();

    let opened = runs.opened.lock().unwrap().clone();
    let prompts = runner.sessions.prompts.lock().unwrap();
    let grant = handle.sponsorship.as_ref().unwrap();
    assert_eq!(
        opened,
        [SponsoredRun {
            run_id: handle.session_id,
            scheduled_action_id: action.id.unwrap(),
            bot_id: prompts[0].action.bot_id,
            payer: grant.payer_user_id.to_string(),
            terms_version: 3,
            membership_generation: 7,
            expires_at: handle.deadline.unwrap(),
        }]
    );
    let binding = prompts[0]
        .sponsorship_binding
        .as_ref()
        .expect("a sponsored step's prompt carries its binding");
    let claims = BindingSigner::new(BINDING_KEY)
        .verify(binding.expose_secret())
        .unwrap();
    assert_eq!(claims.run_id, handle.session_id);
    assert_eq!(claims.bot_id, prompts[0].action.bot_id);
    assert_eq!(*runs.closed.lock().unwrap(), [handle.session_id]);
}

/// After its owner answered, the run's next turn is its payer's too: bound to
/// the same run, opened again until the new deadline and closed after it.
#[tokio::test]
async fn an_answered_sponsored_run_goes_on_bound_to_its_payer() {
    let (runner, runs) = sponsored_runner(Sessions {
        statuses: Mutex::new([Ok(RoutineActionStatus::Succeeded)].into()),
        ..Default::default()
    });
    let action = action();
    let handle = sponsored_handle(&runner, &action).await;
    let replies = Arc::new(Replies::default());
    let sessions = SessionContinuations {
        runner: Arc::new(runner),
        replies: replies.clone(),
    };

    sessions
        .go_on(&action, &handle, "approved".into())
        .await
        .unwrap();

    let opened = runs.opened.lock().unwrap();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].run_id, handle.session_id);
    assert_eq!(opened[0].payer, "macro|payer@rox.one");
    assert_eq!(opened[0].expires_at, handle.deadline.unwrap());
    let told = replies.0.lock().unwrap();
    let binding = told[0].1.as_ref().expect("its payer's binding");
    let claims = BindingSigner::new(BINDING_KEY)
        .verify(binding.expose_secret())
        .unwrap();
    assert_eq!(claims.run_id, handle.session_id);
    assert_eq!(*runs.closed.lock().unwrap(), [handle.session_id]);
}

/// A step no sponsorship pays for keeps its ordinary payer: no run record,
/// no binding.
#[tokio::test]
async fn an_ordinary_step_opens_no_run_and_carries_no_binding() {
    let (runner, runs) = sponsored_runner(Sessions {
        statuses: Mutex::new([Ok(RoutineActionStatus::Succeeded)].into()),
        ..Default::default()
    });
    let action = action();
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();
    runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap();
    runner.cancel(&owner(), &handle).await.unwrap();

    assert!(
        runner.sessions.prompts.lock().unwrap()[0]
            .sponsorship_binding
            .is_none()
    );
    assert!(runs.opened.lock().unwrap().is_empty());
    assert!(runs.closed.lock().unwrap().is_empty());
}

/// A refused or failed sponsored step closes its run too, so the agent's
/// later unbound calls are no longer held to it.
#[tokio::test]
async fn a_refused_sponsored_step_still_closes_its_run() {
    let (runner, runs) = sponsored_runner(Sessions {
        prompt_error: Some(RoutineSessionError::SponsoredQueueRefused),
        ..Default::default()
    });
    let action = action();
    let handle = sponsored_handle(&runner, &action).await;
    let error = runner
        .run(&owner(), &handle, PROMPT.into(), None)
        .await
        .unwrap_err();

    assert_eq!(
        error.downcast_ref::<RoutineSessionError>(),
        Some(&RoutineSessionError::SponsoredQueueRefused)
    );
    assert_eq!(runs.opened.lock().unwrap().len(), 1);
    assert_eq!(*runs.closed.lock().unwrap(), [handle.session_id]);
}

/// A step cut short by its deadline or a stop never reaches its own close:
/// the executor's cancellation stops the session and closes the run.
#[tokio::test(start_paused = true)]
async fn cancelling_a_cut_short_sponsored_step_closes_its_run() {
    let (runner, runs) = sponsored_runner(Sessions::default());
    let action = action();
    let handle = sponsored_handle(&runner, &action).await;
    assert!(
        tokio::time::timeout(
            Duration::from_secs(60),
            runner.run(&owner(), &handle, PROMPT.into(), None),
        )
        .await
        .is_err()
    );
    assert!(runs.closed.lock().unwrap().is_empty());

    runner.cancel(&owner(), &handle).await.unwrap();
    assert_eq!(runner.sessions.stops.lock().unwrap().len(), 1);
    assert_eq!(*runs.closed.lock().unwrap(), [handle.session_id]);
}

/// Without a binding store a sponsored step is refused before its prompt:
/// its brain calls never fall back to the routine's owner.
#[tokio::test]
async fn a_sponsored_step_is_refused_where_it_cannot_be_bound() {
    let runner = runner(Sessions::default());
    let action = action();
    let handle = sponsored_handle(&runner, &action).await;
    assert!(
        runner
            .run(&owner(), &handle, PROMPT.into(), None)
            .await
            .is_err()
    );
    assert!(runner.sessions.prompts.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_bots_run_stops_once_it_spent_what_was_set_aside_for_it() {
    use crate::block_reasons::RoutinePriority;
    use crate::bot_limits::fakes::{DOLLAR, World};

    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Normal);
    let limits = world.keeper();
    let runner = runner(Sessions::default()).with_bot_limits(limits.clone());
    let action = action();
    let mut handle = ExecutionHandle::default();
    world.start_as(routine, handle.session_id);
    limits.admit(routine).await.unwrap();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();

    world.spend_in_run(bot, handle.session_id, 5 * DOLLAR - 1);
    let owner = owner();
    let mut run = Box::pin(runner.run(&owner, &handle, PROMPT.into(), None));
    let still_running = tokio::time::timeout(Duration::from_secs(60), &mut run).await;
    assert!(still_running.is_err(), "it is below its cap");

    world.spend_in_run(bot, handle.session_id, 1);
    let halted = run.await.unwrap_err();
    assert!(matches!(
        halted.downcast_ref(),
        Some(RunHalted::SpendCapReached)
    ));
}

#[tokio::test(start_paused = true)]
async fn a_bots_run_whose_spend_cannot_be_read_does_not_go_on() {
    use crate::block_reasons::RoutinePriority;
    use crate::bot_limits::fakes::World;
    use std::sync::atomic::Ordering;

    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Normal);
    let limits = world.keeper();
    let runner = runner(Sessions::default()).with_bot_limits(limits.clone());
    let action = action();
    let mut handle = ExecutionHandle::default();
    world.start_as(routine, handle.session_id);
    limits.admit(routine).await.unwrap();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();

    let owner = owner();
    let mut run = Box::pin(runner.run(&owner, &handle, PROMPT.into(), None));
    let still_running = tokio::time::timeout(Duration::from_secs(60), &mut run).await;
    assert!(still_running.is_err());
    world.unreadable.store(true, Ordering::SeqCst);
    assert!(run.await.is_err());

    // Before the agent starts, one failed read is enough.
    let refused = runner.run(&owner, &handle, PROMPT.into(), None).await;
    assert!(refused.is_err());
    assert_eq!(runner.sessions.prompts.lock().unwrap().len(), 1);
}

/// The skills bound to one routine, or a registry that cannot be read.
struct Skills {
    routine: rox_uuid::Uuid,
    bound: std::result::Result<Option<String>, &'static str>,
    asked: Mutex<Vec<(BotId, rox_uuid::Uuid)>>,
}

#[async_trait::async_trait]
impl crate::ports::RoutineSkills for Skills {
    async fn bound_instructions(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        routine: rox_uuid::Uuid,
    ) -> anyhow::Result<Option<String>> {
        assert_eq!(owner.to_string(), USER);
        self.asked.lock().unwrap().push((bot, routine));
        match &self.bound {
            Ok(bound) if routine == self.routine => Ok(bound.clone()),
            Ok(_) => Ok(None),
            Err(error) => Err(anyhow::anyhow!(*error)),
        }
    }
}

#[tokio::test]
async fn a_routines_bound_skills_become_its_sessions_instructions() {
    let action = action();
    let skills = Arc::new(Skills {
        routine: action.id.unwrap(),
        bound: Ok(Some("<bound_skills>pinned</bound_skills>".into())),
        asked: Mutex::default(),
    });
    let runner = runner(Sessions::default()).with_skills(skills.clone());
    let mut handle = ExecutionHandle::default();
    runner
        .prepare(&action, &step(&action), &[], &mut handle)
        .await
        .unwrap();

    let preparations = runner.sessions.preparations.lock().unwrap();
    assert_eq!(
        *skills.asked.lock().unwrap(),
        [(preparations[0].selection.bot_id, action.id.unwrap())]
    );
    assert_eq!(
        preparations[0].instructions.as_deref(),
        Some("<bound_skills>pinned</bound_skills>")
    );
}

#[tokio::test]
async fn a_routine_whose_skills_cannot_be_read_prepares_no_session() {
    let action = action();
    let runner = runner(Sessions::default()).with_skills(Arc::new(Skills {
        routine: action.id.unwrap(),
        bound: Err("registry unavailable"),
        asked: Mutex::default(),
    }));
    let mut handle = ExecutionHandle::default();

    assert!(
        runner
            .prepare(&action, &step(&action), &[], &mut handle)
            .await
            .is_err()
    );
    assert!(runner.sessions.preparations.lock().unwrap().is_empty());
    assert!(handle.resource.is_none());
}
