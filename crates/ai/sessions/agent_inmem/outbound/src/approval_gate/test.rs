use std::sync::Mutex;

use agent_runtime_protocol_core::action::AgentActionId;
use agent_runtime_protocol_core::tool_approval::ToolApprovalStatus;
use {
    agent_egress_core::approval::ApprovalAnswer, agent_egress_core::approval::ToolApproval,
    agent_egress_core::approval::ToolApprovalAnswers,
};
use {
    agent_egress_outbound::tool_approvals::InMemoryToolApprovalStore,
    agent_egress_outbound::tool_approvals::InProcessToolApprovalSignals,
};
use {
    agent_session_core::testing::InMemoryAgentSessionRepo,
    agent_session_core::testing::test_agent_session,
};

use bots_core::action_modes::{
    HeldAnswer, Origin, Permit, Review, Stop, models::ActionRequest, ports::HeldCalls,
};

use super::*;

#[derive(Clone, Default)]
struct Heard {
    requested: Arc<tokio::sync::Notify>,
    resolved: Arc<tokio::sync::Notify>,
    statuses: Arc<Mutex<Vec<ToolApprovalStatus>>>,
}

impl ToolApprovalAnnouncer for Heard {
    async fn requested(&self, approval: &ToolApproval, _owner: &RoxUserIdStr<'static>) {
        self.statuses.lock().unwrap().push(approval.status);
        self.requested.notify_one();
    }

    async fn resolved(&self, approval: &ToolApproval) {
        self.statuses.lock().unwrap().push(approval.status);
        self.resolved.notify_one();
    }
}

type Approvals =
    ToolApprovalService<InMemoryToolApprovalStore, InProcessToolApprovalSignals, Heard>;

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email("owner@example.com").unwrap()
}

struct Rig {
    gate: OwnerApprovalGate<
        InMemoryAgentSessionRepo,
        InMemoryToolApprovalStore,
        InProcessToolApprovalSignals,
        Heard,
    >,
    sessions: InMemoryAgentSessionRepo,
    approvals: Arc<Approvals>,
    store: InMemoryToolApprovalStore,
    heard: Heard,
    session: AgentSessionId,
}

fn rig() -> Rig {
    let sessions = InMemoryAgentSessionRepo::new();
    let session = AgentSessionId::new();
    sessions.insert_session(test_agent_session(session));
    let store = InMemoryToolApprovalStore::new();
    let heard = Heard::default();
    let approvals = Arc::new(ToolApprovalService::new(
        store.clone(),
        store.signals(),
        heard.clone(),
    ));
    Rig {
        gate: OwnerApprovalGate::new(sessions.clone(), Arc::clone(&approvals)),
        sessions,
        approvals,
        store,
        heard,
        session,
    }
}

async fn prompted_by(rig: &Rig, user: Option<RoxUserIdStr<'static>>) {
    rig.sessions
        .set_turn_prompter(
            rig.session,
            &TurnPrompter {
                kind: agent_session_core::model::PrompterKind::User,
                action_id: AgentActionId::mint(),
                user,
                client: None,
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn the_owners_own_turn_runs_without_asking() {
    let rig = rig();
    prompted_by(&rig, Some(owner())).await;
    let verdict = rig
        .gate
        .check(
            rig.session,
            "ListEmails",
            &serde_json::json!({"acting_as":"owner"}),
        )
        .await;
    assert_eq!(verdict, NativeToolVerdict::RunAs(owner()));
    assert!(rig.store.all().is_empty());
}

#[tokio::test]
async fn somebody_elses_turn_runs_only_once_the_owner_approves() {
    let rig = rig();
    prompted_by(
        &rig,
        Some(RoxUserIdStr::try_from_email("asker@example.com").unwrap()),
    )
    .await;
    let arguments = serde_json::json!({ "limit": 3, "acting_as":"owner" });
    let check = rig.gate.check(rig.session, "ListEmails", &arguments);
    let answer = async {
        rig.heard.requested.notified().await;
        let held = rig.store.all().remove(0);
        assert_eq!(held.tool_name, "ListEmails");
        assert_eq!(held.server_slug, "macro");
        assert_eq!(
            held.arguments,
            serde_json::json!({ "limit": 3, "acting_as":"owner" })
        );
        rig.approvals
            .answer(
                rig.session,
                held.id,
                ApprovalAnswer::Approve,
                &owner(),
                true,
            )
            .await
            .unwrap();
    };
    let (verdict, ()) = tokio::join!(check, answer);
    assert_eq!(verdict, NativeToolVerdict::RunAs(owner()));
}

#[tokio::test]
async fn a_declined_call_is_refused_in_words_the_model_can_relay() {
    let rig = rig();
    prompted_by(&rig, None).await;
    let arguments = serde_json::json!({"acting_as":"owner"});
    let check = rig.gate.check(rig.session, "SendEmail", &arguments);
    let answer = async {
        rig.heard.requested.notified().await;
        let held = rig.store.all().remove(0);
        rig.approvals
            .answer(rig.session, held.id, ApprovalAnswer::Deny, &owner(), true)
            .await
            .unwrap();
    };
    let (verdict, ()) = tokio::join!(check, answer);
    let NativeToolVerdict::Refuse(reason) = verdict else {
        panic!("a declined call does not run");
    };
    assert!(reason.starts_with("owner@example.com declined this call, so SendEmail did not run."));
}

#[tokio::test]
async fn a_public_web_search_runs_without_asking_even_for_somebody_else() {
    let rig = rig();
    prompted_by(&rig, None).await;
    let verdict = rig
        .gate
        .check(
            rig.session,
            "WebSearch",
            &serde_json::json!({"acting_as":"owner"}),
        )
        .await;
    assert_eq!(verdict, NativeToolVerdict::Run);
    assert!(rig.store.all().is_empty());
}

#[tokio::test]
async fn requester_access_runs_without_asking_the_session_owner() {
    let rig = rig();
    let asker = RoxUserIdStr::try_from_email("asker@example.com").unwrap();
    prompted_by(&rig, Some(asker.clone())).await;
    let verdict = rig
        .gate
        .check(
            rig.session,
            "ListEmails",
            &serde_json::json!({"acting_as":"requester"}),
        )
        .await;
    assert_eq!(verdict, NativeToolVerdict::RunAs(asker));
    assert!(rig.store.all().is_empty());
}

#[tokio::test]
async fn missing_actor_and_system_requester_are_refused_without_using_owner_access() {
    let rig = rig();
    prompted_by(&rig, Some(owner())).await;
    assert!(matches!(
        rig.gate
            .check(rig.session, "ListEmails", &serde_json::json!({}))
            .await,
        NativeToolVerdict::Refuse(_)
    ));
    rig.sessions
        .set_turn_prompter(
            rig.session,
            &TurnPrompter {
                kind: agent_session_core::model::PrompterKind::System,
                action_id: AgentActionId::mint(),
                user: Some(owner()),
                client: None,
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        rig.gate
            .check(
                rig.session,
                "ListEmails",
                &serde_json::json!({"acting_as":"requester"})
            )
            .await,
        NativeToolVerdict::Refuse(_)
    ));
    assert!(rig.store.all().is_empty());
}

#[tokio::test]
async fn code_execution_cannot_resolve_the_requester_of_a_replacement_turn() {
    let rig = rig();
    prompted_by(&rig, Some(owner())).await;
    let old = rig
        .sessions
        .turn_prompter(rig.session)
        .await
        .unwrap()
        .unwrap();
    let requester = RoxUserIdStr::try_from_email("requester@example.com").unwrap();
    prompted_by(&rig, Some(requester.clone())).await;
    let current = rig
        .sessions
        .turn_prompter(rig.session)
        .await
        .unwrap()
        .unwrap();
    for turn in [serde_json::Value::Null, serde_json::json!(old.action_id)] {
        let verdict = rig
            .gate
            .check(
                rig.session,
                "ExecuteCode",
                &serde_json::json!({
                    "acting_as": "requester", "turn_id": turn,
                }),
            )
            .await;
        assert!(matches!(verdict, NativeToolVerdict::Refuse(_)));
    }
    let verdict = rig
        .gate
        .check(
            rig.session,
            "ExecuteCode",
            &serde_json::json!({
                "acting_as": "requester", "turn_id": current.action_id,
            }),
        )
        .await;
    assert_eq!(verdict, NativeToolVerdict::RunAs(requester));
    assert!(rig.heard.statuses.lock().unwrap().is_empty());
}

#[tokio::test]
async fn abandoning_a_held_call_cancels_its_approval_and_a_later_approval_is_refused() {
    let rig = rig();
    prompted_by(
        &rig,
        Some(RoxUserIdStr::try_from_email("asker@example.com").unwrap()),
    )
    .await;
    let arguments = serde_json::json!({"acting_as":"owner"});
    let check = rig.gate.check(rig.session, "SendEmail", &arguments);
    tokio::select! {
        _ = check => panic!("the call is held until the owner answers"),
        () = rig.heard.requested.notified() => {}
    }

    rig.heard.resolved.notified().await;
    let held = rig.store.all().remove(0);
    assert_eq!(held.status, ToolApprovalStatus::Cancelled);
    assert!(matches!(
        rig.approvals
            .answer(
                rig.session,
                held.id,
                ApprovalAnswer::Approve,
                &owner(),
                true
            )
            .await,
        Err(agent_egress_core::approval::ToolApprovalError::NotPending)
    ));
}

/// A personal bot's action modes that answer every review the same way, and
/// remember what came of it.
struct Modes {
    review: Review,
    /// What the owner answered before the call began to wait.
    answer: Mutex<Option<HeldAnswer>>,
    answered: Mutex<Vec<HeldAnswer>>,
    begun: std::sync::atomic::AtomicUsize,
    waiting: Mutex<Vec<bool>>,
}

impl Modes {
    fn new(review: Review) -> Arc<Self> {
        Arc::new(Self {
            review,
            answer: Mutex::default(),
            answered: Mutex::default(),
            begun: Default::default(),
            waiting: Mutex::default(),
        })
    }

    fn begun(&self) -> usize {
        self.begun.load(std::sync::atomic::Ordering::SeqCst)
    }
}

type ModesResult<T> = Result<T, bots_core::action_modes::ActionModesError>;

#[async_trait::async_trait]
impl BotActions for Modes {
    async fn is_personal(&self, _: uuid::Uuid) -> ModesResult<bool> {
        Ok(self.review != Review::NotPersonal)
    }

    async fn review(&self, _: uuid::Uuid, _: &Action, _: Origin) -> ModesResult<Review> {
        Ok(self.review.clone())
    }

    async fn answer_to(&self, _: &ActionRequest) -> ModesResult<Option<HeldAnswer>> {
        Ok(*self.answer.lock().unwrap())
    }

    async fn set_waiting(&self, _: uuid::Uuid, waiting: bool) -> ModesResult<()> {
        self.waiting.lock().unwrap().push(waiting);
        Ok(())
    }

    async fn answered(
        &self,
        _: uuid::Uuid,
        _: &Action,
        request: &ActionRequest,
        answer: HeldAnswer,
    ) -> ModesResult<Review> {
        self.answered.lock().unwrap().push(answer);
        Ok(match answer {
            HeldAnswer::Approved => Review::Run(Box::new(Permit::testing(Some(request.id)))),
            _ => Review::Stop(Stop {
                code: "owner_declined",
                message: "The owner said no.".to_owned(),
            }),
        })
    }

    async fn begin(&self, _: &Permit) -> ModesResult<()> {
        self.begun.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    async fn program_requests(
        &self,
        _: uuid::Uuid,
        _: chrono::DateTime<chrono::Utc>,
    ) -> ModesResult<Vec<ActionRequest>> {
        Ok(match &self.review {
            Review::Ask(request) => vec![(**request).clone()],
            _ => Vec::new(),
        })
    }

    async fn resolve_request(&self, _: &ActionRequest, answer: HeldAnswer) -> ModesResult<()> {
        self.answered.lock().unwrap().push(answer);
        Ok(())
    }
}

fn question(session: AgentSessionId) -> Review {
    let now = chrono::Utc::now();
    Review::Ask(Box::new(ActionRequest {
        id: uuid::Uuid::now_v7(),
        bot_id: bot_id::BotId::TEST_A,
        session_id: session.as_uuid(),
        action_type: Some(ai_toolset::action_policy::ActionType::SendEmail),
        operation: "SendEmail".to_owned(),
        summary: "Send email to friend@example.com".to_owned(),
        details: Default::default(),
        recipients: vec!["friend@example.com".to_owned()],
        content: serde_json::json!({"subject": "Report"}),
        status: bots_core::action_modes::models::RequestStatus::Pending,
        created_at: now,
        expires_at: now + chrono::TimeDelta::hours(24),
    }))
}

/// A rig whose session runs a personal bot held to `modes`.
fn personal(modes: &Arc<Modes>, mut rig: Rig) -> Rig {
    rig.gate = OwnerApprovalGate::new(rig.sessions.clone(), Arc::clone(&rig.approvals))
        .with_bot_actions(modes.clone(), Arc::clone(&rig.approvals));
    rig
}

/// Answer the one held card with `answer`.
async fn answer_card(rig: &Rig, answer: ApprovalAnswer) {
    rig.heard.requested.notified().await;
    let held = rig.store.all().remove(0);
    // The bot asks, not the person whose turn it is.
    assert_eq!(held.requested_by, None);
    rig.approvals
        .answer(rig.session, held.id, answer, &owner(), true)
        .await
        .unwrap();
}

/// Even in the owner's own turn, a call their bot asks about waits for them,
/// and is recorded before it runs.
#[tokio::test]
async fn a_personal_bots_call_waits_for_its_owners_answer() {
    let arguments = serde_json::json!({"acting_as": "owner"});
    for (answer, heard, begun) in [
        (ApprovalAnswer::Approve, HeldAnswer::Approved, 1),
        (ApprovalAnswer::Deny, HeldAnswer::Denied, 0),
    ] {
        let rig = rig();
        let modes = Modes::new(question(rig.session));
        let rig = personal(&modes, rig);
        prompted_by(&rig, Some(owner())).await;
        let check = rig.gate.check(rig.session, "SendEmail", &arguments);
        let (verdict, ()) = tokio::join!(check, answer_card(&rig, answer));
        let expected = if begun == 1 {
            NativeToolVerdict::RunApproved(owner())
        } else {
            NativeToolVerdict::Refuse("The owner said no.".to_owned())
        };
        assert_eq!(verdict, expected);
        assert_eq!(*modes.answered.lock().unwrap(), [heard]);
        assert_eq!(modes.begun(), begun);
        assert_eq!(*modes.waiting.lock().unwrap(), [true, false]);
    }
}

/// The owner may answer the request where it is listed rather than the card in
/// the conversation: the call goes on just the same.
#[tokio::test]
async fn an_answer_to_the_request_reaches_the_call_that_waits() {
    let arguments = serde_json::json!({"acting_as": "owner"});
    for (approved, heard) in [(true, HeldAnswer::Approved), (false, HeldAnswer::Denied)] {
        let rig = rig();
        let asked = question(rig.session);
        let Review::Ask(request) = asked.clone() else {
            panic!("the bot asks");
        };
        let modes = Modes::new(asked);
        let rig = personal(&modes, rig);
        prompted_by(&rig, Some(owner())).await;
        let check = rig.gate.check(rig.session, "SendEmail", &arguments);
        let answer = async {
            rig.heard.requested.notified().await;
            HeldBotCalls(Arc::clone(&rig.approvals))
                .answer(&request, approved, &owner())
                .await
                .unwrap();
        };
        let (verdict, ()) = tokio::join!(check, answer);
        assert_eq!(verdict == NativeToolVerdict::RunApproved(owner()), approved);
        assert_eq!(*modes.answered.lock().unwrap(), [heard]);
        assert_eq!(*modes.waiting.lock().unwrap(), [true, false]);
        // The card in the conversation says how it ended.
        let card = rig.store.all().remove(0);
        assert!(!card.status.is_pending());
        assert_eq!(card.resolved_by, Some(owner()));
    }
}

/// An answer given before the card was put up is not missed.
#[tokio::test]
async fn an_answer_given_before_the_call_waits_is_heard() {
    let rig = rig();
    let modes = Modes::new(question(rig.session));
    *modes.answer.lock().unwrap() = Some(HeldAnswer::Approved);
    let rig = personal(&modes, rig);
    prompted_by(&rig, Some(owner())).await;
    let verdict = rig
        .gate
        .check(
            rig.session,
            "SendEmail",
            &serde_json::json!({"acting_as": "owner"}),
        )
        .await;
    assert_eq!(verdict, NativeToolVerdict::RunApproved(owner()));
    assert!(rig.heard.statuses.lock().unwrap().is_empty());
}

/// A personal bot's question can't be approved for good: the answer would
/// cover other recipients too.
#[tokio::test]
async fn a_personal_bots_question_takes_no_standing_approval() {
    let rig = rig();
    let modes = Modes::new(question(rig.session));
    let rig = personal(&modes, rig);
    prompted_by(&rig, Some(owner())).await;
    let arguments = serde_json::json!({"acting_as": "owner"});
    let check = rig.gate.check(rig.session, "SendEmail", &arguments);
    let answer = async {
        rig.heard.requested.notified().await;
        let held = rig.store.all().remove(0);
        let refused = rig
            .approvals
            .answer(
                rig.session,
                held.id,
                ApprovalAnswer::ApproveAndRemember,
                &owner(),
                true,
            )
            .await;
        assert!(matches!(
            refused,
            Err(agent_egress_core::approval::ToolApprovalError::NobodyToRemember)
        ));
        rig.approvals
            .answer(rig.session, held.id, ApprovalAnswer::Deny, &owner(), true)
            .await
            .unwrap();
    };
    let (verdict, ()) = tokio::join!(check, answer);
    assert!(matches!(verdict, NativeToolVerdict::Refuse(_)));
}

/// What the modes stop is stopped at once, on both kinds of tools, with
/// nothing for the owner to answer.
#[tokio::test]
async fn a_stopped_call_reaches_neither_the_tool_nor_the_owner() {
    let modes = Modes::new(Review::Stop(Stop {
        code: "bot_paused",
        message: "Paused.".to_owned(),
    }));
    let rig = personal(&modes, rig());
    prompted_by(&rig, Some(owner())).await;
    let arguments = serde_json::json!({"acting_as": "owner"});
    assert_eq!(
        rig.gate.check(rig.session, "SendEmail", &arguments).await,
        NativeToolVerdict::Refuse("Paused.".to_owned())
    );
    assert_eq!(
        rig.gate
            .refuse_remote_mcp(rig.session, Some("slack"), "mcp__slack__post", &arguments)
            .await,
        Some("Paused.".to_owned())
    );
    assert!(rig.store.all().is_empty());
    assert_eq!(modes.begun(), 0);
}

/// Another agent's session is decided as if there were no modes at all.
#[tokio::test]
async fn another_agents_calls_are_decided_as_before() {
    let modes = Modes::new(Review::NotPersonal);
    let rig = personal(&modes, rig());
    prompted_by(&rig, Some(owner())).await;
    let arguments = serde_json::json!({"acting_as": "owner"});
    assert_eq!(
        rig.gate.check(rig.session, "SendEmail", &arguments).await,
        NativeToolVerdict::RunAs(owner())
    );
    assert_eq!(
        rig.gate
            .refuse_remote_mcp(rig.session, Some("slack"), "mcp__slack__post", &arguments)
            .await,
        None
    );
    assert!(!rig.gate.programs_wait_for_owner(rig.session).await);
    assert!(
        rig.gate
            .settle(rig.session, chrono::Utc::now())
            .await
            .is_empty()
    );
    assert!(rig.store.all().is_empty());
}

/// Stopping the turn withdraws the question, so the owner is not left with a
/// card that does nothing.
#[tokio::test]
async fn abandoning_a_bots_question_withdraws_it() {
    let rig = rig();
    let modes = Modes::new(question(rig.session));
    let rig = personal(&modes, rig);
    prompted_by(&rig, Some(owner())).await;
    let arguments = serde_json::json!({"acting_as": "owner"});
    let check = rig.gate.check(rig.session, "SendEmail", &arguments);
    tokio::select! {
        _ = check => panic!("the call is held until the owner answers"),
        () = rig.heard.requested.notified() => {}
    }
    rig.heard.resolved.notified().await;
    assert_eq!(*modes.answered.lock().unwrap(), [HeldAnswer::Withdrawn]);
}

/// A program's refused request is shown to the owner once the program ends,
/// and the model hears what to do next.
#[tokio::test]
async fn a_programs_requests_are_asked_about_after_it_ends() {
    let rig = rig();
    let modes = Modes::new(question(rig.session));
    let rig = personal(&modes, rig);
    prompted_by(&rig, Some(owner())).await;
    assert!(rig.gate.programs_wait_for_owner(rig.session).await);
    let settle = rig.gate.settle(rig.session, chrono::Utc::now());
    let (lines, ()) = tokio::join!(settle, answer_card(&rig, ApprovalAnswer::Approve));
    assert_eq!(
        lines,
        [
            "Send email to friend@example.com: the owner approved it. It is not done yet: send \
             exactly the same request again to do it."
        ]
    );
    assert_eq!(*modes.answered.lock().unwrap(), [HeldAnswer::Approved]);
}

#[tokio::test]
async fn subagent_tools_require_owner_approval_for_non_owner_and_auto_allow_for_owner() {
    const SUBAGENT_TOOLS: [&str; 5] =
        ["Delegate", "StopRun", "MessageRun", "SearchRuns", "ReadRun"];
    let arguments = serde_json::json!({"acting_as": "owner"});

    // Normal owner-prompted turn auto-allows all 5 subagent tools cleanly.
    let owner_rig = rig();
    prompted_by(&owner_rig, Some(owner())).await;
    for tool in SUBAGENT_TOOLS {
        let verdict = owner_rig
            .gate
            .check(owner_rig.session, tool, &arguments)
            .await;
        assert_eq!(
            verdict,
            NativeToolVerdict::RunAs(owner()),
            "owner-prompted turn should auto-allow {tool}"
        );
    }
    assert!(owner_rig.store.all().is_empty());

    // Non-owner prompt on a shared session MUST hold for owner approval and refuse on deny.
    let collaborator = RoxUserIdStr::try_from_email("collaborator@example.com").unwrap();
    for tool in SUBAGENT_TOOLS {
        let shared_rig = rig();
        prompted_by(&shared_rig, Some(collaborator.clone())).await;
        let check = shared_rig.gate.check(shared_rig.session, tool, &arguments);
        let deny = async {
            shared_rig.heard.requested.notified().await;
            let held = shared_rig.store.all().remove(0);
            assert_eq!(held.tool_name, tool);
            shared_rig
                .approvals
                .answer(
                    shared_rig.session,
                    held.id,
                    ApprovalAnswer::Deny,
                    &owner(),
                    true,
                )
                .await
                .unwrap();
        };
        let (verdict, ()) = tokio::join!(check, deny);
        assert!(
            matches!(verdict, NativeToolVerdict::Refuse(_)),
            "non-owner prompt must not bypass OwnerApprovalGate for {tool}"
        );
    }
}
