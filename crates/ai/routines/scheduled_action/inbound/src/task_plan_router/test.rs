use std::sync::Arc;

use ai_billing_core::AiAdmissionError;
use axum::http::StatusCode;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::drafts::finding::{DraftCall, DraftCallError};
use scheduled_action_core::ports::DraftModel;
use serde_json::json;

use super::*;
use crate::axum_router::test::{FakeAuth, request};

/// Answers a task with the task itself.
struct Echo;

#[async_trait::async_trait]
impl DraftModel for Echo {
    async fn admit(&self, _: &RoxUserIdStr<'static>) -> Result<(), AiAdmissionError> {
        Ok(())
    }

    async fn complete(
        &self,
        _: &RoxUserIdStr<'static>,
        call: DraftCall<'_>,
    ) -> Result<String, DraftCallError> {
        Ok(call.prompt.to_owned())
    }
}

#[tokio::test]
async fn previews_for_the_signed_in_user_and_refuses_what_it_cannot_read() {
    let app: Router = task_plan_router(TaskPlanRouterState {
        plans: TaskPlans::new(Arc::new(Echo)),
        authorization_state: RoxAuthorizationState::new(Arc::new(FakeAuth)),
    });
    let path = "/scheduled-actions/task-plans/preview";
    let question = json!({ "outcome": "clarification", "question": "Which project?" });
    let asked = json!({ "task": question.to_string() });

    let (status, body) = request(&app, "POST", path, "owner", asked.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, question);

    for (user, body, expected) in [
        ("invalid", asked, StatusCode::UNAUTHORIZED),
        ("owner", json!({ "task": " " }), StatusCode::BAD_REQUEST),
        (
            "owner",
            json!({ "task": "Plan it", "run": true }),
            StatusCode::BAD_REQUEST,
        ),
        (
            "owner",
            json!({ "task": "Plan it" }),
            StatusCode::BAD_GATEWAY,
        ),
    ] {
        assert_eq!(request(&app, "POST", path, user, body).await.0, expected);
    }
}
