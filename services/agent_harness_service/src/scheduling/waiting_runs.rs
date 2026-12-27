//! Goes on with bots' runs and conversations once their owners answered what
//! they asked.

use std::sync::Arc;

use agent_runtime_protocol_core::action::{
    AgentAction, AgentActionId, SponsoredQueueRefused, SponsorshipBindingToken,
};
use agent_session_core::error::AgentSessionError;
use agent_session_core::model::{AgentSessionId, PrompterKind};
use agent_session_core::ports::{
    AgentSessionNotificationRecipient, ControlDisposition, ControlEvent,
};
use agent_session_core::routines::{RoutineSessionAction, RoutineSessionError};
use bots_outbound::browser_sessions::{EndedRequest, PgBrowserSessions, RequestEnd};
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

/// The most conversations one look tells about their browsers.
const TOLD_PER_PASS: u16 = 20;

/// What a bot is told in a conversation once its owner is done in its browser.
fn browser_prompt(ended: &EndedRequest) -> String {
    if ended.is_to_watch() {
        return if ended.end == RequestEnd::Completed {
            format!(
                "The owner watches your browser on {} now. Go to the address again with \
                 browser-read and go on: you work there only while they watch.",
                ended.site
            )
        } else {
            format!(
                "Your browser closed before the owner came to watch it on {}. Tell them what is \
                 left; don't open it again unless they ask.",
                ended.site
            )
        };
    }
    let outcome = match ended.end {
        RequestEnd::Completed => {
            "they are done and the browser is yours again. Read the page anew and go on"
        }
        RequestEnd::Cancelled => "they won't do it. Don't ask again or do it another way",
        RequestEnd::Interrupted | RequestEnd::Expired => {
            "the browser closed before they were done. Tell them what is left; don't open it again \
             unless they ask"
        }
    };
    format!(
        "The owner answered your request for help in your browser on {}: {outcome}.",
        ended.site
    )
}

/// Tell the conversations whose bots asked for help in their browsers how that
/// ended. Routines' runs hear of theirs as they go on.
pub(super) async fn tell_conversations(browsers: &PgBrowserSessions, replies: &dyn SessionReplies) {
    let ended = match browsers.take_ended(TOLD_PER_PASS).await {
        Ok(ended) => ended,
        Err(error) => {
            tracing::error!(?error, "could not read what owners did in bots' browsers");
            return;
        }
    };
    for request in ended {
        let to = RoutineSessionAction {
            owner: request.owner.clone(),
            bot_id: request.bot,
            session_id: AgentSessionId::new_from_uuid(request.agent_session),
            action_id: AgentActionId::mint(),
        };
        // Never sent again: it may have arrived.
        if let Err(error) = replies.reply(to, browser_prompt(&request), None).await {
            tracing::error!(?error, session = %request.agent_session, "a bot wasn't told its browser is free");
        }
    }
}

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
