//! A task's plan, previewed before anything runs. One model call without tools
//! reads the person's words and answers with a question, why the task can't be
//! done, or the steps it would take. A preview holds no session, routine or
//! schedule and stores no plan; it grants nothing, and the call is billed as
//! the person's automation usage, as a routine draft's is.
//!
//! The model's answer is untrusted: only the exact shape of [`PlanPreview`]
//! within its limits is returned, and anything else is refused
//! ([`TaskPlanError::InvalidAnswer`]) rather than repaired or asked for again.

use std::sync::Arc;
use std::time::Duration;

use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::drafts::finding::{DraftCall, json_answer};
use super::ports::DraftModel;

#[cfg(test)]
mod test;

/// What the model is told.
const INSTRUCTIONS: &str = include_str!("task_plan/preview.md");
/// The longest the model may take.
const PREVIEW_TIMEOUT: Duration = Duration::from_secs(30);
/// The longest task it plans, in characters.
const MAX_TASK_CHARS: usize = 4_000;
/// The most steps a plan has.
const MAX_STEPS: usize = 8;
/// The longest step title, in characters.
const MAX_TITLE_CHARS: usize = 120;
/// The longest question, explanation, goal or step description, in characters.
const MAX_TEXT_CHARS: usize = 1_000;

/// A task to plan, in the person's words.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewTaskPlanRequest {
    /// What they want done.
    pub task: String,
}

/// What came of planning a task. None of it has happened or been allowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "outcome", rename_all = "snake_case", deny_unknown_fields)]
pub enum PlanPreview {
    /// The task can't be planned until the person answers.
    Clarification {
        /// The one thing to ask them.
        question: String,
    },
    /// The task can't be done as asked.
    Blocked {
        /// What kind of thing stops it.
        reason: BlockedReason,
        /// What stops it, for the person.
        explanation: String,
    },
    /// The steps it would take.
    Plan(TaskPlan),
}

/// Why a task can't be done as asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlockedReason {
    /// Rox has no way to do it.
    Unsupported,
    /// It asks for something a plan can't decide, such as who pays or what
    /// Rox may do without asking.
    NeedsOwnerDecision,
    /// It would harm someone or break the law.
    NotAllowed,
}

/// The steps a task would take, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskPlan {
    /// What is true once every step is done.
    pub goal: String,
    pub steps: Vec<PlanStep>,
}

/// One step of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanStep {
    /// A few words naming it.
    pub title: String,
    /// What it would do and what it results in.
    pub description: String,
    /// The earlier steps whose results it reads, by place from zero.
    pub uses: Vec<u8>,
}

/// Why a task wasn't planned.
#[derive(Debug, thiserror::Error)]
pub enum TaskPlanError {
    /// The task can't be read; written for its caller.
    #[error("{0}")]
    InvalidTask(String),
    /// The model failed or took too long.
    #[error("Couldn’t plan this task right now. Please try again.")]
    ModelUnavailable,
    /// The model answered something that isn't a valid [`PlanPreview`].
    #[error("AI answered with a plan Rox can’t read. Please try again.")]
    InvalidAnswer(#[source] InvalidAnswer),
}

/// What is wrong with a model's answer. It never quotes the answer, so it can
/// be logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidAnswer {
    /// No object, or one of another shape.
    #[error("the answer has another shape")]
    Shape,
    /// A text is blank, too long or holds control characters.
    #[error("a text of the answer is blank, too long or not plain")]
    Text,
    /// No steps, or too many.
    #[error("the plan has no steps or too many")]
    StepCount,
    /// A step reads its own or a later step's result, or one twice.
    #[error("a step uses a result it can't have")]
    StepOrder,
}

/// Previews plans with a model that is given no tools.
#[derive(Clone)]
pub struct TaskPlans {
    model: Arc<dyn DraftModel>,
}

impl TaskPlans {
    /// Plan with `model`, which admits and bills each call as its owner's.
    pub fn new(model: Arc<dyn DraftModel>) -> Self {
        Self { model }
    }

    /// Plan `request`'s task for `owner` in one model call. A refused
    /// admission keeps its own error type; the rest are [`TaskPlanError`]s.
    // The task and the answer are the person's content: the span has only
    // sizes and how it came out.
    #[tracing::instrument(name = "task_plan.preview", skip_all, fields(
        task_plan.task_chars = tracing::field::Empty,
        task_plan.outcome = tracing::field::Empty,
        task_plan.steps = tracing::field::Empty,
    ))]
    pub async fn preview(
        &self,
        owner: &RoxUserIdStr<'static>,
        request: PreviewTaskPlanRequest,
    ) -> anyhow::Result<PlanPreview> {
        let span = tracing::Span::current();
        let task = request.task.trim();
        let task_chars = task.chars().count();
        span.record("task_plan.task_chars", task_chars);
        if task.is_empty() {
            span.record("task_plan.outcome", "invalid_task");
            return Err(TaskPlanError::InvalidTask("Describe the task to plan.".into()).into());
        }
        if task_chars > MAX_TASK_CHARS {
            span.record("task_plan.outcome", "invalid_task");
            return Err(TaskPlanError::InvalidTask(format!(
                "Describe the task in at most {MAX_TASK_CHARS} characters."
            ))
            .into());
        }

        self.model.admit(owner).await.inspect_err(|_| {
            span.record("task_plan.outcome", "not_admitted");
        })?;
        let call = DraftCall {
            system: INSTRUCTIONS,
            prompt: task,
        };
        let answer = tokio::time::timeout(PREVIEW_TIMEOUT, self.model.complete(owner, call))
            .await
            .map_err(|_| {
                span.record("task_plan.outcome", "timeout");
                TaskPlanError::ModelUnavailable
            })?
            .map_err(|_| {
                // The provider's error can quote the task, so it isn't logged.
                span.record("task_plan.outcome", "model_failed");
                tracing::warn!("a task plan's model call failed");
                TaskPlanError::ModelUnavailable
            })?;
        let preview = read_answer(&answer).map_err(|invalid| {
            span.record("task_plan.outcome", "invalid_answer");
            tracing::warn!(error = %invalid, "a task plan's answer was refused");
            TaskPlanError::InvalidAnswer(invalid)
        })?;

        match &preview {
            PlanPreview::Clarification { .. } => {
                span.record("task_plan.outcome", "clarification");
            }
            PlanPreview::Blocked { .. } => {
                span.record("task_plan.outcome", "blocked");
            }
            PlanPreview::Plan(plan) => {
                span.record("task_plan.outcome", "plan");
                span.record("task_plan.steps", plan.steps.len());
            }
        }
        Ok(preview)
    }
}

/// The preview `answer` holds, or what is wrong with it.
fn read_answer(answer: &str) -> Result<PlanPreview, InvalidAnswer> {
    let value = json_answer(answer).ok_or(InvalidAnswer::Shape)?;
    let preview = serde_json::from_value(value).map_err(|_| InvalidAnswer::Shape)?;

    match &preview {
        PlanPreview::Clarification { question } => check_text(question, MAX_TEXT_CHARS)?,
        PlanPreview::Blocked { explanation, .. } => check_text(explanation, MAX_TEXT_CHARS)?,
        PlanPreview::Plan(plan) => check_plan(plan)?,
    }
    Ok(preview)
}

/// Refuse a plan whose steps can't be read or run in order.
fn check_plan(plan: &TaskPlan) -> Result<(), InvalidAnswer> {
    check_text(&plan.goal, MAX_TEXT_CHARS)?;
    if plan.steps.is_empty() || plan.steps.len() > MAX_STEPS {
        return Err(InvalidAnswer::StepCount);
    }

    for (index, step) in plan.steps.iter().enumerate() {
        check_text(&step.title, MAX_TITLE_CHARS)?;
        check_text(&step.description, MAX_TEXT_CHARS)?;
        let mut read = Vec::new();
        for used in &step.uses {
            if usize::from(*used) >= index || read.contains(used) {
                return Err(InvalidAnswer::StepOrder);
            }
            read.push(*used);
        }
    }
    Ok(())
}

/// Refuse a text a person can't read as plain text of at most `max` characters.
fn check_text(text: &str, max: usize) -> Result<(), InvalidAnswer> {
    let has_control = text
        .chars()
        .any(|character| character.is_control() && character != '\n');
    if text.trim().is_empty() || text.chars().count() > max || has_control {
        return Err(InvalidAnswer::Text);
    }
    Ok(())
}
