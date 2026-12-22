//! Lifts [`BlockReason::MissingConnection`] once the owner of a bot's routine
//! connected every app the routine requires.
//!
//! Connections are stored by several sources and none tells the others, so the
//! routines that wait are looked at again and again.

use agent_session_core::routines::ConnectedApps;
use anyhow::Result;
use routine_program::RoutineProgram;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use serde_json::Value;

use crate::block_reasons::{BlockReason, BlockScope, BotRoutineRepo};

#[cfg(test)]
mod test;

/// A bot's routine blocked by [`BlockReason::MissingConnection`].
#[derive(Debug, Clone, PartialEq)]
pub struct WaitingForApps {
    /// The routine.
    pub id: Uuid,
    /// Whose connections it needs.
    pub owner: RoxUserIdStr<'static>,
    /// Its task, which names the apps it requires.
    pub task: Value,
}

/// Finds the routines that wait for an app.
#[async_trait::async_trait]
pub trait RoutinesWaitingForApps: Send + Sync + 'static {
    /// All of them, without those of deleted bots.
    async fn waiting_for_apps(&self) -> Result<Vec<WaitingForApps>>;
}

/// Lift the reason from every routine whose owner has all its apps connected
/// in `apps`. One that fails doesn't hold up the others.
#[tracing::instrument(name = "routine.resume_connected", skip_all, err)]
pub async fn resume_connected(
    waiting: &impl RoutinesWaitingForApps,
    routines: &impl BotRoutineRepo,
    apps: &impl ConnectedApps,
) -> Result<()> {
    for routine in waiting.waiting_for_apps().await? {
        let id = routine.id;
        if let Err(error) = resume(routine, routines, apps).await {
            tracing::warn!(?error, routine = %id, "could not check the apps a routine waits for");
        }
    }
    Ok(())
}

async fn resume(
    routine: WaitingForApps,
    routines: &impl BotRoutineRepo,
    apps: &impl ConnectedApps,
) -> Result<()> {
    let program = RoutineProgram::from_task(&routine.task)?;
    let required: Vec<&str> = program
        .mcp_servers
        .iter()
        .map(|app| app.app_slug.as_str())
        .collect();
    // Nothing says what it waits for, so no connection can be the one.
    if required.is_empty() || !apps.all_connected(&routine.owner, &required).await? {
        return Ok(());
    }

    routines
        .clear_reason(
            &BlockScope::Routine(routine.id),
            BlockReason::MissingConnection,
        )
        .await?;
    Ok(())
}
