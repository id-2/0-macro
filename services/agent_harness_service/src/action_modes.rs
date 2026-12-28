//! Composition of personal bots' action modes with the runs of their routines.

use std::sync::Arc;

use agent_correlation_core::SessionScope;
use bots_core::action_modes::{
    ActionModes,
    ports::{ActionModesRepo, HeldCalls},
};
use bots_outbound::action_modes::{BotSkillSets, PgActionModes};
use sqlx::PgPool;

use crate::code_mode::SessionScopes;

#[cfg(test)]
mod test;

/// The action modes of every personal bot in `pool`, for a host that takes no
/// answers from their owners.
pub fn action_modes(pool: &PgPool) -> Arc<ActionModes<PgActionModes>> {
    Arc::new(modes(pool))
}

/// The action modes of every personal bot in `pool`, for the host that takes
/// their owners' answers: each reaches the turn that waits for it in `held`.
pub fn answering_action_modes(
    pool: &PgPool,
    held: Arc<dyn HeldCalls>,
) -> Arc<ActionModes<PgActionModes>> {
    Arc::new(modes(pool).with_held_calls(held))
}

fn modes(pool: &PgPool) -> ActionModes<PgActionModes> {
    bots_outbound::action_modes::action_modes(
        pool,
        Arc::new(scheduled_action_outbound::PgBotSessions::new(pool.clone())),
        Arc::new(scheduled_action_outbound::pg_run_log::PgRunLog::new(
            pool.clone(),
        )),
    )
    .with_turned_off_skills(Arc::new(BotSkillSets(Arc::new(
        skills_outbound::pg_bot_skill_sets::PgBotSkillSets::new(pool.clone()),
    ))))
}

/// How long a personal bot's question waits: as long as an approval of it is
/// good for.
pub fn question_timing() -> agent_egress_core::approval::HoldTiming {
    agent_egress_core::approval::HoldTiming {
        limit_with_progress: bots_core::action_modes::models::REQUEST_LIFETIME
            .to_std()
            .unwrap_or(agent_egress_core::approval::HOLD_LIMIT_WITH_PROGRESS),
        ..Default::default()
    }
}

/// Puts the code of personal bots in their own scope, so every service asks
/// their owner's modes about each request; other sessions are `inner`'s. A
/// personal bot's scope comes first: it asks about more than any other.
pub struct PersonalBotScopes {
    pub bots: PgActionModes,
    pub inner: Arc<dyn SessionScopes>,
}

#[async_trait::async_trait]
impl SessionScopes for PersonalBotScopes {
    async fn scope(&self, session: uuid::Uuid) -> Result<Option<SessionScope>, rootcause::Report> {
        if self.bots.session_bot(session).await?.is_some() {
            return Ok(Some(SessionScope::PersonalBot));
        }
        self.inner.scope(session).await
    }
}
