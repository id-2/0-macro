//! Human approval remains distinct from a runtime forwarding a user's prompt.

use agent_runtime_protocol_core::action::{AgentAction, AgentActionId};
use entity_access_core::models::{EditAccessLevel, EntityAccessReceipt};
use rox_user_id::user_id::RoxUserIdStr;
use trigger_context::TriggerContext;

use super::error::{AgentSessionError, Result};
use super::model::UiClientId;
use super::ports::ControlEvent;

/// The authenticated principal, before an acting-user claim erases its origin.
pub enum ControlPrincipal {
    /// A user authenticated directly, including a user API key.
    User,
    /// A user's credential used by an agent's program: the user's authority,
    /// but no right to answer interactions or name an app tab.
    Program,
    /// A bot, daemon, or internal service, possibly forwarding a user's request.
    Runtime(Option<RoxUserIdStr<'static>>),
    /// The same at a personal bot, where no forwarded prompt counts as the
    /// owner's own words.
    RuntimeAtPersonalBot(Option<RoxUserIdStr<'static>>),
}

impl ControlPrincipal {
    /// Whether the user is acting directly, not through a program or runtime.
    #[must_use]
    pub fn is_direct_user(&self) -> bool {
        matches!(self, Self::User)
    }

    /// This principal at a personal bot, when it isn't the owner in person: an
    /// API key too is a program there. It may prompt, but starts no turn the
    /// owner asked for and answers nothing for them.
    #[must_use]
    pub fn at_personal_bot(self) -> Self {
        match self {
            Self::User | Self::Program => Self::Program,
            Self::Runtime(actor) | Self::RuntimeAtPersonalBot(actor) => {
                Self::RuntimeAtPersonalBot(actor)
            }
        }
    }

    /// Whose words a prompt from this principal are: a program's, or a
    /// person's (a runtime forwards a person's).
    #[must_use]
    pub fn prompter(&self) -> super::model::PrompterKind {
        match self {
            Self::Program | Self::RuntimeAtPersonalBot(_) => super::model::PrompterKind::Program,
            Self::User | Self::Runtime(_) => super::model::PrompterKind::User,
        }
    }

    /// The app tab a prompt from this principal is recorded against.
    ///
    /// Only the person typing in a tab may name it: a runtime forwarding a
    /// prompt has no tab, and naming one would let it steer whatever the turn
    /// shows into a tab it never saw, so it is refused. A program using a
    /// person's credential keeps the person's authority but not their tab, so
    /// its tab is dropped rather than refused.
    pub fn admit_client(&self, client: Option<UiClientId>) -> Result<Option<UiClientId>> {
        match (self, client) {
            (Self::User, client) => Ok(client),
            (Self::Program, _) | (Self::Runtime(_) | Self::RuntimeAtPersonalBot(_), None) => {
                Ok(None)
            }
            (Self::Runtime(_) | Self::RuntimeAtPersonalBot(_), Some(_)) => {
                Err(AgentSessionError::Forbidden)
            }
        }
    }
}

impl ControlEvent {
    /// Only a directly authenticated user with edit access may answer an interaction.
    /// Programs and runtimes may forward ordinary controls, but cannot use a
    /// user's identity to answer their own permission or elicitation.
    ///
    /// Trigger context is only accepted from a runtime forwarding a prompt it
    /// was triggered with. A user could otherwise tell an owner's agent that
    /// the owner asked for something.
    ///
    /// An app tab is only accepted from the person typing in it; see
    /// [`ControlPrincipal::admit_client`].
    pub fn authorized(
        action: AgentAction,
        action_id: Option<AgentActionId>,
        context: Option<TriggerContext>,
        client: Option<UiClientId>,
        principal: ControlPrincipal,
        access: EntityAccessReceipt<EditAccessLevel>,
    ) -> Result<Self> {
        // Notification metadata, and a prompt's withholding of its content from
        // traces, are authored inside the harness, never by API callers.
        if matches!(&action, AgentAction::Prompt(prompt) if prompt.notifications.is_some() || prompt.withhold_content)
        {
            return Err(AgentSessionError::Forbidden);
        }

        if !principal.is_direct_user()
            && matches!(
                action,
                AgentAction::RespondToPermission(_) | AgentAction::RespondElicitation(_)
            )
        {
            return Err(AgentSessionError::Forbidden);
        }

        if !principal.is_direct_user()
            && matches!(&action, AgentAction::Prompt(prompt) if prompt.turn_options.is_some())
        {
            return Err(AgentSessionError::Forbidden);
        }
        let client = principal.admit_client(client)?;
        let prompter = principal.prompter();
        let actor = match principal {
            ControlPrincipal::User | ControlPrincipal::Program if context.is_some() => {
                return Err(AgentSessionError::Forbidden);
            }
            ControlPrincipal::User | ControlPrincipal::Program => Some(
                access
                    .get_authenticated_user()
                    .map_err(|_| AgentSessionError::Forbidden)?
                    .clone(),
            ),
            ControlPrincipal::Runtime(actor) | ControlPrincipal::RuntimeAtPersonalBot(actor) => {
                actor
            }
        };
        Ok(Self {
            action,
            action_id,
            actor,
            context,
            client,
            prompter,
        })
    }
}

#[cfg(test)]
mod test;
