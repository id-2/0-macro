//! Answering proposals to change a personal bot, and pausing and deleting it,
//! over the services that hold what the bot has.

use std::{sync::Arc, time::Duration};

use agent_session_core::tool_actions::SessionActions;
use agent_session_outbound::bot_runs::BotSessionRuns;
use bot_id::BotId;
use bots_core::{
    browser_access::ports::BrowserAccessRepo,
    lifecycle::{BotCleanupStep, BotLifecycle, BotLifecycleService, BotRuns, RunsToStop},
    ports::BotService,
    proposals::{
        BotChangeGate, BotProposalService, BotProposals, BotRoutineChanges, PersonalBotChanges,
    },
};
use bots_outbound::{
    approved_changes::ApprovedSkills, browser_access::PgBrowserAccess, pg_bots_repo::PgBotsRepo,
};
use memory_core::BotMemoryRepo;
use memory_outbound::pg_memory_repo::PgMemoryRepo;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_outbound::pg_initiatives::PgInitiatives;
use skills_core::ports::{BotSkillSetRepo, BotSkillSetService};
use skills_outbound::pg_bot_skill_sets::PgBotSkillSets;
use sqlx::PgPool;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use crate::outbound::bot_routines::routine_holds;

#[cfg(test)]
mod test;

/// How often deletions that stopped part way are taken up again.
const DELETION_SWEEP_INTERVAL: Duration = Duration::from_secs(60);

/// How long a deletion waits for the bot's sessions to stop: longer than a
/// routine's run may take. A session that can't be stopped by then has nothing
/// left that would stop it.
const STOP_PATIENCE: chrono::Duration = chrono::Duration::hours(1);

/// Which bots are personal, for the built-in responder.
pub(crate) struct PersonalBotLookup(pub(crate) PgBotsRepo);

#[async_trait::async_trait]
impl channel_bots_core::ports::PersonalBots for PersonalBotLookup {
    async fn is_personal(&self, bot: BotId) -> Result<bool, rootcause::Report> {
        let owner = self
            .0
            .personal_owner(bot)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())?;
        Ok(owner.is_some())
    }
}

/// What the bot routes need beyond the bot service itself.
pub(crate) struct BotChanges {
    pub(crate) proposals: Arc<dyn BotProposals>,
    pub(crate) lifecycle: Arc<dyn BotLifecycle>,
}

/// Compose them. A domain that keeps something for a bot adds its step here.
pub(crate) fn compose<Bots, Skills>(
    db: &PgPool,
    bots: Bots,
    skills: Arc<Skills>,
    routines: Arc<dyn BotRoutineChanges>,
    sessions: Arc<dyn SessionActions>,
) -> BotChanges
where
    Bots: BotService + BotChangeGate + PersonalBotChanges + Clone,
    Skills: BotSkillSetService,
{
    let repo = PgBotsRepo::new(db.clone());
    let routine_holds = Arc::new(routine_holds(db));
    let cleanup: Vec<Arc<dyn BotCleanupStep>> = vec![
        routine_holds.clone(),
        Arc::new(BotMemoryCleanup(PgMemoryRepo::new(db.clone()))),
        Arc::new(BotSkillCleanup(Arc::new(PgBotSkillSets::new(db.clone())))),
        Arc::new(BotBrowserCleanup(PgBrowserAccess::new(db.clone()))),
        Arc::new(BotInitiativeCleanup(PgInitiatives::new(db.clone()))),
    ];
    BotChanges {
        proposals: Arc::new(BotProposalService::new(
            bots.clone(),
            repo.clone(),
            Arc::new(ApprovedSkills(skills)),
            routines,
        )),
        lifecycle: Arc::new(BotLifecycleService::new(
            bots,
            repo,
            Arc::new(RunsOfBots {
                runs: BotSessionRuns::new(db.clone(), sessions),
                db: db.clone(),
            }),
            routine_holds,
            cleanup,
        )),
    }
}

/// Finish deletions that stopped part way until the service shuts down.
pub(crate) async fn finish_deletions(
    lifecycle: Arc<dyn BotLifecycle>,
    cancellation: CancellationToken,
) {
    let mut interval = tokio::time::interval(DELETION_SWEEP_INTERVAL);
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return,
            _ = interval.tick() => {}
        }

        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return,
            result = lifecycle.finish_deletions() => {
                let _ = result.inspect_err(|error| {
                    tracing::warn!(error = ?error, "finishing bot deletions failed");
                });
            }
        }
    }
}

/// A bot's sessions, whose failure to stop holds a deletion up only for
/// [`STOP_PATIENCE`]: one whose runtime is gone never confirms it, and the
/// bot's data would stay for ever. A deleted bot's action is refused whatever
/// its session does.
struct RunsOfBots {
    runs: BotSessionRuns,
    db: PgPool,
}

impl RunsOfBots {
    async fn has_waited_enough(&self, bot_id: BotId) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM bot_deletions WHERE bot_id = $1 AND started_at < $2
            ) AS "waited!"
            "#,
            bot_id.as_uuid(),
            chrono::Utc::now() - STOP_PATIENCE,
        )
        .fetch_one(&self.db)
        .await
    }
}

#[async_trait::async_trait]
impl BotRuns for RunsOfBots {
    async fn stop(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        runs: RunsToStop,
    ) -> Result<(), anyhow::Error> {
        let Err(error) = self.runs.stop(owner, bot_id, runs).await else {
            return Ok(());
        };
        if !self.has_waited_enough(bot_id).await? {
            return Err(error);
        }
        tracing::warn!(?error, %bot_id, "deleting a bot whose sessions never stopped");
        Ok(())
    }

    async fn close_chats(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error> {
        self.runs.close_chats(owner, bot_id).await
    }
}

/// Removes a deleted bot's own memory. The user's shared memory stays.
struct BotMemoryCleanup<Memory>(Memory);

#[async_trait::async_trait]
impl<Memory: BotMemoryRepo> BotCleanupStep for BotMemoryCleanup<Memory> {
    fn name(&self) -> &'static str {
        "memory"
    }

    async fn run(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0
            .delete_all_for_bot(owner, bot_id)
            .await
            .map(drop)
            .map_err(|error| anyhow::anyhow!("failed to delete the bot's memory: {error:?}"))
    }
}

/// Removes a deleted bot's skill set. The skills themselves stay.
struct BotSkillCleanup(Arc<dyn BotSkillSetRepo>);

#[async_trait::async_trait]
impl BotCleanupStep for BotSkillCleanup {
    fn name(&self) -> &'static str {
        "skills"
    }

    async fn run(&self, _: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0.delete_all_for_bot(bot_id).await?;
        Ok(())
    }
}

/// Removes a deleted bot's logins and the list of sites its browser visited.
struct BotBrowserCleanup<Access>(Access);

#[async_trait::async_trait]
impl<Access: BrowserAccessRepo> BotCleanupStep for BotBrowserCleanup<Access> {
    fn name(&self) -> &'static str {
        "browser"
    }

    async fn run(&self, _: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0
            .delete_all_for_bot(bot_id)
            .await
            .map_err(|error| anyhow::anyhow!("failed to delete the bot's logins: {error:?}"))
    }
}

/// Removes whether a deleted bot brought proposals, and what it proposed.
struct BotInitiativeCleanup(PgInitiatives);

#[async_trait::async_trait]
impl BotCleanupStep for BotInitiativeCleanup {
    fn name(&self) -> &'static str {
        "initiative"
    }

    async fn run(&self, _: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0.delete_for_bot(bot_id).await
    }
}
