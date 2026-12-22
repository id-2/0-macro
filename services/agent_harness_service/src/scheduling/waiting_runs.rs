//! Goes on with bots' runs once their owners answered what they asked.

use std::sync::Arc;

use agent_runtime_protocol_core::action::{
    AgentAction, SponsoredQueueRefused, SponsorshipBindingToken,
};
use agent_session_core::error::AgentSessionError;
use agent_session_core::model::PrompterKind;
use agent_session_core::ports::{
    AgentSessionNotificationRecipient, ControlDisposition, ControlEvent,
};
use agent_session_core::routines::{RoutineSessionAction, RoutineSessionError};
use futures::future::BoxFuture;
use scheduled_action_core::waiting_runs::SessionReplies;

#[cfg(test)]
mod test;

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
    async fn reply(
        &self,
        to: RoutineSessionAction,
        text: String,
        binding: Option<SponsorshipBindingToken>,
    ) -> anyhow::Result<()> {
        let sponsored = binding.is_some();
        let mut action = AgentAction::prompt(text);
        if let AgentAction::Prompt(prompt) = &mut action {
            // In memory only: the action's serialized forms skip it.
            prompt.set_sponsorship_binding(binding);
        }
        let accepted = self
            .0
            .control_event(
                to.session_id,
                ControlEvent {
                    action,
                    action_id: Some(to.action_id),
                    actor: Some(to.owner.clone()),
                    context: None,
                    client: None,
                    // The owner answered a question; these words aren't theirs.
                    prompter: PrompterKind::Program,
                },
            )
            .await
            .map_err(|error| match error {
                AgentSessionError::Admission(refusal) => RoutineSessionError::Admission(refusal),
                AgentSessionError::Unknown(error) if error.is::<SponsoredQueueRefused>() => {
                    RoutineSessionError::SponsoredQueueRefused
                }
                error => {
                    tracing::error!(?error, "could not tell a session its owner's answer");
                    RoutineSessionError::PromptDeliveryUnknown
                }
            })?;
        if accepted.action_id != to.action_id {
            return Err(RoutineSessionError::PromptDeliveryUnknown.into());
        }
        // Dispatched later it would run without its binding, at another's cost.
        if sponsored && accepted.disposition == ControlDisposition::Queued {
            let withdrawn = self
                .0
                .remove_queued_control(to.session_id, to.action_id, Some(to.owner))
                .await;
            if let Err(error) = withdrawn {
                tracing::warn!(?error, "could not withdraw a queued sponsored prompt");
            }
            return Err(RoutineSessionError::SponsoredQueueRefused.into());
        }
        Ok(())
    }
}
