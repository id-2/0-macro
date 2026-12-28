use std::sync::Mutex;

use ai_billing_core::AiAdmissionError;
use rox_user_id::cowlike::CowLike as _;
use serde_json::{Value, json};

use super::*;
use crate::drafts::finding::DraftCallError;

/// Answers every call with `answer`, failing without one, or never when it
/// `hangs`. The port has no way to give it tools.
#[derive(Default)]
struct Model {
    refuses: bool,
    hangs: bool,
    answer: Option<String>,
    prompts: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl DraftModel for Model {
    async fn admit(&self, _: &RoxUserIdStr<'static>) -> Result<(), AiAdmissionError> {
        if self.refuses {
            return Err(AiAdmissionError::Unavailable);
        }
        Ok(())
    }

    async fn complete(
        &self,
        _: &RoxUserIdStr<'static>,
        call: DraftCall<'_>,
    ) -> Result<String, DraftCallError> {
        self.prompts.lock().unwrap().push(call.prompt.to_owned());
        if self.hangs {
            std::future::pending::<()>().await;
        }
        self.answer
            .clone()
            .ok_or_else(|| DraftCallError(rootcause::report!("no answer")))
    }
}

async fn preview(model: Arc<Model>, task: &str) -> anyhow::Result<PlanPreview> {
    let owner = RoxUserIdStr::parse_from_str("macro|owner@example.com")
        .unwrap()
        .into_owned();
    TaskPlans::new(model)
        .preview(&owner, PreviewTaskPlanRequest { task: task.into() })
        .await
}

/// What comes of a model that answers `answer`.
async fn answered(answer: impl ToString) -> anyhow::Result<PlanPreview> {
    let model = Arc::new(Model {
        answer: Some(answer.to_string()),
        ..Model::default()
    });
    let result = preview(Arc::clone(&model), " Summarize open tasks ").await;
    // One call, whatever it answers: a refused answer isn't asked for again.
    assert_eq!(*model.prompts.lock().unwrap(), ["Summarize open tasks"]);
    result
}

fn plan(steps: Value) -> Value {
    json!({ "outcome": "plan", "goal": "A summary exists.", "steps": steps })
}

fn step(uses: Value) -> Value {
    json!({ "title": "Read", "description": "Read the tasks.", "uses": uses })
}

#[tokio::test]
async fn returns_each_outcome_in_one_call() {
    let question = json!({ "outcome": "clarification", "question": "Which project?" });
    assert_eq!(
        answered(question).await.unwrap(),
        PlanPreview::Clarification {
            question: "Which project?".into()
        }
    );

    let blocked = json!({
        "outcome": "blocked",
        "reason": "needs_owner_decision",
        "explanation": "You choose who pays.",
    });
    assert_eq!(
        answered(blocked).await.unwrap(),
        PlanPreview::Blocked {
            reason: BlockedReason::NeedsOwnerDecision,
            explanation: "You choose who pays.".into(),
        }
    );

    // Models fence JSON even when told not to.
    let steps = json!([step(json!([])), step(json!([0]))]);
    let planned = answered(format!("```json\n{}\n```", plan(steps)))
        .await
        .unwrap();
    let PlanPreview::Plan(planned) = planned else {
        panic!("expected a plan, got {planned:?}");
    };
    assert_eq!(planned.goal, "A summary exists.");
    assert_eq!(planned.steps[0].uses, Vec::<u8>::new());
    assert_eq!(planned.steps[1].uses, [0]);
}

#[tokio::test]
async fn refuses_invalid_answers() {
    let mut paying = plan(json!([step(json!([]))]));
    paying["payer"] = json!("team");
    let mut scheduled = plan(json!([step(json!([]))]));
    scheduled["schedule"] = json!("0 0 9 * * *");
    let mut granting = step(json!([]));
    granting["permissions"] = json!(["send_email"]);
    let question = |text: &str| json!({ "outcome": "clarification", "question": text });

    let cases = [
        (json!("I made the plan."), InvalidAnswer::Shape),
        (json!({ "outcome": "done" }), InvalidAnswer::Shape),
        (json!({ "outcome": "clarification" }), InvalidAnswer::Shape),
        (
            json!({ "outcome": "blocked", "reason": "tired", "explanation": "No." }),
            InvalidAnswer::Shape,
        ),
        (
            json!({ "outcome": "clarification", "question": "Which?", "steps": [] }),
            InvalidAnswer::Shape,
        ),
        (paying, InvalidAnswer::Shape),
        (scheduled, InvalidAnswer::Shape),
        (plan(json!([granting])), InvalidAnswer::Shape),
        (plan(json!([step(json!([-1]))])), InvalidAnswer::Shape),
        (question("  "), InvalidAnswer::Text),
        (question("Which\u{0}?"), InvalidAnswer::Text),
        (question(&"x".repeat(1_001)), InvalidAnswer::Text),
        (plan(json!([])), InvalidAnswer::StepCount),
        (
            plan(json!(vec![step(json!([])); 9])),
            InvalidAnswer::StepCount,
        ),
        (plan(json!([step(json!([0]))])), InvalidAnswer::StepOrder),
        (
            plan(json!([step(json!([])), step(json!([0, 0]))])),
            InvalidAnswer::StepOrder,
        ),
    ];
    for (answer, expected) in cases {
        let error = answered(&answer).await.unwrap_err();
        assert!(
            matches!(
                error.downcast_ref(),
                Some(TaskPlanError::InvalidAnswer(invalid)) if *invalid == expected
            ),
            "{answer}: {error:?}"
        );
    }
}

#[tokio::test]
async fn calls_no_model_for_a_task_it_cannot_read_or_admit() {
    let model = Arc::new(Model::default());
    for task in [" ".to_owned(), "x".repeat(4_001)] {
        let error = preview(Arc::clone(&model), &task).await.unwrap_err();
        assert!(matches!(
            error.downcast_ref(),
            Some(TaskPlanError::InvalidTask(_))
        ));
    }
    assert!(model.prompts.lock().unwrap().is_empty());

    let refusing = Arc::new(Model {
        refuses: true,
        ..Model::default()
    });
    let error = preview(Arc::clone(&refusing), "Plan it").await.unwrap_err();
    assert!(error.is::<AiAdmissionError>());
    assert!(refusing.prompts.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_model_that_fails_or_hangs_is_unavailable() {
    let hanging = Model {
        hangs: true,
        ..Model::default()
    };
    for model in [Model::default(), hanging] {
        let error = preview(Arc::new(model), "Plan it").await.unwrap_err();
        assert!(matches!(
            error.downcast_ref(),
            Some(TaskPlanError::ModelUnavailable)
        ));
    }
}
