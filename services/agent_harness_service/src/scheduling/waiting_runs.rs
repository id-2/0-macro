//! Goes on with bots' runs once their owners answered what they asked.

use std::sync::Arc;

use agent_runtime_protocol_core::action::AgentAction;
use agent_session_core::error::AgentSessionError;
use agent_session_core::model::PrompterKind;
use agent_session_core::ports::{AgentSessionNotificationRecipient, ControlEvent};
use agent_session_core::routines::{RoutineSessionAction, RoutineSessionError};
use futures::future::BoxFuture;
use scheduled_action_core::waiting_runs::SessionReplies;

/// How often runs whose owner answered are looked for: how long an answer
/// takes to reach its bot at most.
pub(super) const INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

/// One look for runs to go on with, whose sessions are told through the given
/// replies.
pub(super) type Pass = Arc<dyn Fn(Arc<dyn SessionReplies>) -> BoxFuture<'static, ()> + Send + Sync>;

/// Prompts sessions through the harness's own controls, as the run's first
/// prompt was.
pub(super) struct ControlledSessions<Controls>(pub(super) Controls);

#[async_trait::async_trait]
impl<Controls: AgentSessionNotificationRecipient> SessionReplies for ControlledSessions<Controls> {
    async fn reply(&self, to: RoutineSessionAction, text: String) -> anyhow::Result<()> {
        let accepted = self
            .0
            .control_event(
                to.session_id,
                ControlEvent {
                    action: AgentAction::prompt(text),
                    action_id: Some(to.action_id),
                    actor: Some(to.owner),
                    context: None,
                    client: None,
                    // The owner answered a question; these words aren't theirs.
                    prompter: PrompterKind::Program,
                },
            )
            .await
            .map_err(|error| match error {
                AgentSessionError::Admission(refusal) => RoutineSessionError::Admission(refusal),
                error => {
                    tracing::error!(?error, "could not tell a session its owner's answer");
                    RoutineSessionError::PromptDeliveryUnknown
                }
            })?;
        if accepted.action_id != to.action_id {
            return Err(RoutineSessionError::PromptDeliveryUnknown.into());
        }
        Ok(())
    }
}
