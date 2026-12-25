use super::*;
use crate::processing::{PROCESSING_CONFIG_ID, Processing};

const PINNED_MODEL: &str = "anthropic/claude-sonnet-5-5";

fn set_processing(session: &SessionId, processing: Processing) -> SetSessionConfigOptionRequest {
    SetSessionConfigOptionRequest::new(session.clone(), PROCESSING_CONFIG_ID, processing.as_str())
}

fn processing_value(options: &[SessionConfigOption]) -> Option<String> {
    options.iter().find_map(|option| {
        if option.id.to_string() != PROCESSING_CONFIG_ID {
            return None;
        }
        let agent_client_protocol::schema::v1::SessionConfigKind::Select(select) = &option.kind
        else {
            return None;
        };
        Some(select.current_value.to_string())
    })
}

/// A client that skips the composer cannot move a pinned conversation to
/// another model; its turns run on the pinned one with no helper models.
#[tokio::test]
async fn a_pinned_session_refuses_another_model() {
    let engine = Arc::new(ScriptedEngine::new(vec![]));
    let (_, initial, (pinned, changed)) =
        with_agent(Arc::clone(&engine), async |connection, session| {
            let pinned = connection
                .send_request(set_processing(&session, Processing::Pinned))
                .block_task()
                .await
                .expect("a selected model can be pinned");
            let changed = connection
                .send_request(SetSessionConfigOptionRequest::new(
                    session.clone(),
                    MODEL_CONFIG_ID,
                    "other-model",
                ))
                .block_task()
                .await;
            prompt(&connection, &session, "hello").await;
            (pinned.config_options, changed)
        })
        .await;

    assert_eq!(
        processing_value(&initial).as_deref(),
        Some(Processing::Helpers.as_str())
    );
    assert_eq!(
        processing_value(&pinned).as_deref(),
        Some(Processing::Pinned.as_str())
    );
    let refused = changed.expect_err("a pinned model does not change");
    assert_eq!(
        refused.data.as_ref().and_then(|data| data.get("code")),
        Some(&serde_json::json!("processing_pinned"))
    );
    let turns = engine.requests();
    assert_eq!(turns[0].model, PINNED_MODEL);
    assert_eq!(turns[0].processing, Processing::Pinned);
}

#[tokio::test]
async fn unpinning_lets_the_model_change_again() {
    let engine = Arc::new(ScriptedEngine::new(vec![]));
    with_agent(Arc::clone(&engine), async |connection, session| {
        for processing in [Processing::Pinned, Processing::Helpers] {
            connection
                .send_request(set_processing(&session, processing))
                .block_task()
                .await
                .expect("processing changes");
        }
        connection
            .send_request(SetSessionConfigOptionRequest::new(
                session.clone(),
                MODEL_CONFIG_ID,
                "other-model",
            ))
            .block_task()
            .await
            .expect("an unpinned model changes");
        prompt(&connection, &session, "hello").await;
    })
    .await;

    let turns = engine.requests();
    assert_eq!(turns[0].model, "other-model");
    assert_eq!(turns[0].processing, Processing::Helpers);
}

/// Auto picks a model per turn, so there is no one model to pin to.
#[tokio::test]
async fn auto_cannot_be_pinned() {
    let engine = Arc::new(ScriptedEngine::new(vec![]));
    let (_, _, refused) = with_admission(
        Arc::clone(&engine),
        Arc::new(DisabledAiAdmissionService),
        async |connection, session, state| {
            use_model(&state, crate::models::AUTO_MODEL);
            let refused = connection
                .send_request(set_processing(&session, Processing::Pinned))
                .block_task()
                .await;
            (refused.is_err(), state.processing())
        },
    )
    .await;

    assert_eq!(refused, (true, Processing::Helpers));
}

/// A pinned conversation is summarized by its own model, never by the
/// summary model Rox otherwise uses.
#[tokio::test]
async fn a_pinned_session_summarizes_on_its_own_model() {
    let engine = Arc::new(CondensingEngine::new());
    with_summaries(Arc::clone(&engine), async |connection, session, state| {
        use_model(&state, "other-model");
        connection
            .send_request(set_processing(&session, Processing::Pinned))
            .block_task()
            .await
            .expect("a selected model can be pinned");
        // 84,000 tokens: past the summary's share of the 128k fallback window.
        for _ in 0..7 {
            prompt(&connection, &session, &big(36_000)).await;
        }
        summary_settled(&state).await;
    })
    .await;

    let summaries = engine.summaries.requests();
    assert!(!summaries.is_empty(), "the conversation was summarized");
    for summary in &summaries {
        assert_eq!(summary.model, "other-model");
        assert_eq!(summary.processing, Processing::Pinned);
    }
}

/// A plan change while the session was closed does not move a pinned
/// conversation to the free model: its turns are refused instead.
#[tokio::test]
async fn a_pinned_model_that_became_unavailable_fails_instead_of_moving() {
    let engine = Arc::new(ScriptedEngine::new(vec![]));
    let (_, _, (resumed, prompted)) = with_model_access(
        Arc::clone(&engine),
        Arc::new(DisabledAiAdmissionService),
        Arc::new(crate::testing::TestModelAccess::new(
            crate::model_access::ModelAccess::Free,
        )),
        async |connection, session, state| {
            {
                let mut session = state.store.get_mut(&state.session_id).expect("session");
                session.model = PINNED_MODEL.to_owned();
                session.processing = Processing::Pinned;
            }
            let resumed = connection
                .send_request(ResumeSessionRequest::new(session.clone(), "/"))
                .block_task()
                .await
                .expect("the session resumes");
            let prompted = connection
                .send_request(text_prompt(&session, "hello"))
                .block_task()
                .await;
            (resumed.config_options.unwrap_or_default(), prompted)
        },
    )
    .await;

    assert_eq!(
        processing_value(&resumed).as_deref(),
        Some(Processing::Pinned.as_str())
    );
    assert!(prompted.is_err(), "the pinned model is not available");
    assert!(engine.requests().is_empty(), "no other model ran the turn");
}

/// Answers conversation turns, and holds every helper call open.
struct HeldHelpers {
    turns: ScriptedEngine,
    helpers: ScriptedEngine,
    asked: tokio::sync::mpsc::UnboundedSender<()>,
    held: std::sync::Mutex<
        Vec<tokio::sync::mpsc::Sender<Result<StreamPart, agent_loop::AgentError>>>,
    >,
}

impl TurnEngine for HeldHelpers {
    fn supported_models(&self) -> &[&str] {
        crate::testing::TEST_MODELS
    }

    fn run_turn(
        &self,
        request: TurnRequest,
    ) -> tokio::sync::mpsc::Receiver<Result<StreamPart, agent_loop::AgentError>> {
        if request.purpose == TurnPurpose::Conversation {
            return self.turns.run_turn(request);
        }
        drop(self.helpers.run_turn(request));
        let (parts, receiver) = tokio::sync::mpsc::channel(1);
        self.held.lock().unwrap().push(parts);
        self.asked.send(()).unwrap();
        receiver
    }
}

/// Once a pin is confirmed the summary a helper was writing has stopped, and
/// the images still waiting to be read for it were never sent.
#[tokio::test]
async fn a_pin_is_confirmed_once_the_helpers_have_stopped() {
    let (asked, mut asks) = tokio::sync::mpsc::unbounded_channel();
    let engine = Arc::new(HeldHelpers {
        turns: ScriptedEngine::new(vec![StreamPart::Content("ok".into())]),
        helpers: ScriptedEngine::new(vec![]),
        asked,
        held: std::sync::Mutex::default(),
    });
    let recorded = with_summaries(Arc::clone(&engine), async |connection, session, state| {
        use_model(&state, "other-model");
        // Seven images are 11,200 tokens, under a long message; the seventh
        // message starts a summary, and does not wait for it.
        for message in 0..7 {
            show_images(&connection, &session, message * 7, 7).await;
        }
        for _ in 0..4 {
            asks.recv().await.expect("an image is being read");
        }
        let settled = state
            .store
            .get(&state.session_id)
            .and_then(|session| Some(session.summarizing.pending.as_ref()?.settled.clone()))
            .expect("a summary is being written");
        connection
            .send_request(set_processing(&session, Processing::Pinned))
            .block_task()
            .await
            .expect("a selected model can be pinned");
        settled.has_changed().is_err()
    })
    .await;

    assert!(
        recorded.out,
        "the summary stopped before the pin was confirmed"
    );
    assert_eq!(
        engine.helpers.requests().len(),
        4,
        "no further image went to the helper model"
    );
}
