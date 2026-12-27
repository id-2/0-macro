//! Previews a task's plan over HTTP, only when a person asks for one.

use ai_billing_inbound::admission::AiAdmissionErrorBody;
use axum::extract::{FromRef, State, rejection::JsonRejection};
use axum::routing::post;
use axum::{Json, Router};
use {
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationExtractor,
    rox_authorization_inbound::RoxAuthorizationState, rox_authorization_inbound::UserOnly,
};

use crate::axum_router::ScheduledActionApiError;
use scheduled_action_core::task_plan::{PlanPreview, PreviewTaskPlanRequest, TaskPlans};

#[cfg(test)]
mod test;

pub struct TaskPlanRouterState<Auth> {
    pub plans: TaskPlans,
    pub authorization_state: RoxAuthorizationState<Auth>,
}

impl<Auth> Clone for TaskPlanRouterState<Auth> {
    fn clone(&self) -> Self {
        Self {
            plans: self.plans.clone(),
            authorization_state: self.authorization_state.clone(),
        }
    }
}

impl<Auth> FromRef<TaskPlanRouterState<Auth>> for RoxAuthorizationState<Auth> {
    fn from_ref(state: &TaskPlanRouterState<Auth>) -> Self {
        state.authorization_state.clone()
    }
}

pub fn task_plan_router<Auth, St>(state: TaskPlanRouterState<Auth>) -> Router<St>
where
    Auth: RoxAuthorizationService,
    St: Send + Sync,
{
    Router::new()
        .route(
            "/scheduled-actions/task-plans/preview",
            post(preview_task_plan::<Auth>),
        )
        .with_state(state)
}

#[utoipa::path(
    post,
    path = "/scheduled-actions/task-plans/preview",
    tag = "scheduled actions",
    operation_id = "preview_task_plan",
    request_body = PreviewTaskPlanRequest,
    responses(
        (status = 200, body = PlanPreview, description = "A question, why the task can't be done, or the steps it would take; nothing was run, saved or allowed"),
        (status = 400, body = String),
        (status = 401, body = String),
        (status = 402, body = AiAdmissionErrorBody, description = "AI usage limit reached"),
        (status = 502, body = String, description = "AI failed, or its answer isn't a valid plan"),
        (status = 503, body = AiAdmissionErrorBody, description = "AI usage validation unavailable"),
        (status = 500, body = String),
    )
)]
pub async fn preview_task_plan<Auth>(
    State(state): State<TaskPlanRouterState<Auth>>,
    user: RoxAuthorizationExtractor<Auth, UserOnly>,
    request: Result<Json<PreviewTaskPlanRequest>, JsonRejection>,
) -> Result<Json<PlanPreview>, ScheduledActionApiError>
where
    Auth: RoxAuthorizationService,
{
    let Json(request) = request.map_err(ScheduledActionApiError::InvalidRequest)?;
    let preview = state
        .plans
        .preview(&user.authorization.rox_user_id, request)
        .await?;
    Ok(Json(preview))
}
