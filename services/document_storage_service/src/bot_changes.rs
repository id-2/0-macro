//! Answering proposals to change a personal bot, and pausing and deleting it,
//! over the services that hold what the bot has.

use std::{sync::Arc, time::Duration};

use agent_session_core::tool_actions::SessionActions;
use agent_session_outbound::bot_runs::BotSessionRuns;
use bot_id::BotId;
use bots_core::{
    browser_access::ports::{BrowserAccessRepo, OpenBrowsers},
    lifecycle::{BotCleanupStep, BotLifecycle, BotLifecycleService, BotRuns, RunsToStop},
    ports::BotService,
    proposals::{
        BotChangeGate, BotProposalService, BotProposals, BotRoutineChanges, PersonalBotChanges,
    },
};
use bots_outbound::{
    approved_changes::ApprovedSkills, browser_access::PgBrowserAccess,
    browser_sessions::PgBrowserSessions, pg_bots_repo::PgBotsRepo,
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
/// `browsers` closes what a bot has open; `None` where bots have no browsers.
pub(crate) fn compose<Bots, Skills>(
    db: &PgPool,
    bots: Bots,
    skills: Arc<Skills>,
    routines: Arc<dyn BotRoutineChanges>,
    sessions: Arc<dyn SessionActions>,
    browsers: Option<Arc<dyn OpenBrowsers>>,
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
        Arc::new(BotBrowserCleanup {
            access: PgBrowserAccess::new(db.clone()),
            sessions: PgBrowserSessions::new(db.clone()),
            open: browsers.clone(),
        }),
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
                browsers,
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
///
/// What a stopped bot has open in its browsers is closed with its runs. Its
/// owner's pause doesn't fail over one that can't be closed now: a paused
/// bot's browsers are closed again until they are.
struct RunsOfBots {
    runs: BotSessionRuns,
    db: PgPool,
    browsers: Option<Arc<dyn OpenBrowsers>>,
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
        let stopped = self.runs.stop(owner, bot_id, runs).await;
        if let Some(browsers) = &self.browsers
            && let Err(error) = browsers.close_all(bot_id).await
        {
            tracing::warn!(error = ?error, %bot_id, "a stopped bot's browsers are still open");
        }
        let Err(error) = stopped else {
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

/// Closes a deleted bot's browsers and removes its logins and the list of sites
/// they visited. What it spent in them stays in its owner's usage.
struct BotBrowserCleanup<Access> {
    access: Access,
    sessions: PgBrowserSessions,
    open: Option<Arc<dyn OpenBrowsers>>,
}

#[async_trait::async_trait]
impl<Access: BrowserAccessRepo> BotCleanupStep for BotBrowserCleanup<Access> {
    fn name(&self) -> &'static str {
        "browser"
    }

    async fn run(&self, _: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        if let Some(open) = &self.open {
            open.close_all(bot_id).await.map_err(|error| {
                anyhow::anyhow!("failed to close the bot's browsers: {error:?}")
            })?;
        }
        self.sessions
            .delete_finished(bot_id)
            .await
            .map_err(|error| anyhow::anyhow!("failed to delete the bot's browsers: {error:?}"))?;
        self.access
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
