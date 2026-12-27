//! Pausing and deleting across the domains that hold a bot's work.

use std::sync::Arc;

use super::*;
use crate::{
    ports::BotService,
    proposals::{BotChangeGate, PersonalBotChanges, RequestedChange},
};

/// How long a deletion is left to the request that began it.
const DELETION_GRACE: chrono::Duration = chrono::Duration::minutes(1);

/// Deletions one sweep finishes.
const DELETIONS_PER_SWEEP: u16 = 50;

/// Pauses and deletes bots through the services that hold their work.
pub struct BotLifecycleService<Bots, Repo> {
    bots: Bots,
    repo: Repo,
    runs: Arc<dyn BotRuns>,
    routines: Arc<dyn BotRoutineBlocks>,
    cleanup: Vec<Arc<dyn BotCleanupStep>>,
}

impl<Bots, Repo> BotLifecycleService<Bots, Repo> {
    /// Compose the services at the service root. `cleanup` lists what a
    /// deletion removes after the bot's runs are stopped.
    pub fn new(
        bots: Bots,
        repo: Repo,
        runs: Arc<dyn BotRuns>,
        routines: Arc<dyn BotRoutineBlocks>,
        cleanup: Vec<Arc<dyn BotCleanupStep>>,
    ) -> Self {
        Self {
            bots,
            repo,
            runs,
            routines,
            cleanup,
        }
    }
}

/// Log a failed part of a change that is itself stored, and answer that the
/// same request finishes it.
fn unfinished(part: &'static str, message: &'static str) -> impl Fn(anyhow::Error) -> BotError {
    move |error| {
        tracing::error!(error = ?error, part, "a bot lifecycle change is unfinished");
        BotError::Unavailable(message.to_owned())
    }
}

impl<Bots, Repo: BotLifecycleRepo> BotLifecycleService<Bots, Repo> {
    async fn stop_and_close(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error> {
        self.runs.stop(owner, bot_id, RunsToStop::All).await?;
        self.runs.close_chats(owner, bot_id).await
    }

    /// Remove what a deleted bot kept. A failed step does not hold back the
    /// others, except that nothing is removed under a run that still goes on.
    async fn clean_up(&self, deletion: &BotDeletion) -> Result<(), BotError> {
        const MESSAGE: &str =
            "The bot is deleted, but some of its data is still being removed. Try again to finish.";

        let owner = &deletion.user_id;
        let bot_id = deletion.bot_id;
        self.stop_and_close(owner, bot_id)
            .await
            .map_err(unfinished("runs", MESSAGE))?;

        let mut failed = None;
        for step in &self.cleanup {
            if let Err(error) = step.run(owner, bot_id).await {
                failed = Some(unfinished(step.name(), MESSAGE)(error));
            }
        }
        if let Some(failed) = failed {
            return Err(failed);
        }
        self.repo.finish_deletion(bot_id).await?;
        tracing::info!(%bot_id, "finished deleting a bot");
        Ok(())
    }
}

#[async_trait::async_trait]
impl<Bots, Repo> BotLifecycle for BotLifecycleService<Bots, Repo>
where
    Bots: BotService + BotChangeGate + PersonalBotChanges,
    Repo: BotLifecycleRepo,
{
    async fn pause(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        bot_id: BotId,
    ) -> Result<BotPause, BotError> {
        const MESSAGE: &str =
            "The bot is paused, but some of its work may still be stopping. Pause it again.";

        self.bots.personal_bot(user.clone(), bot_id).await?;
        // Stored first: from here on every action asks whether the bot is paused.
        let pause = self
            .repo
            .pause(bot_id, caller.into())
            .await?
            .ok_or_else(|| BotError::NotFound("bot not found".to_owned()))?;

        self.routines
            .set_bot_paused(&user, bot_id)
            .await
            .map_err(unfinished("routines", MESSAGE))?;
        // A bot that pauses itself from a chat still answers there; its next
        // action is refused like any other.
        let paused_itself = caller
            == BotCaller::Program {
                bot_id: Some(bot_id),
            };
        let runs = if paused_itself {
            RunsToStop::Unattended
        } else {
            RunsToStop::All
        };
        self.runs
            .stop(&user, bot_id, runs)
            .await
            .map_err(unfinished("runs", MESSAGE))?;
        Ok(pause)
    }

    async fn resume(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        bot_id: BotId,
    ) -> Result<(), BotError> {
        const MESSAGE: &str =
            "The bot works again, but its routines are still on hold. Resume it again.";

        if caller != BotCaller::Owner {
            return Err(BotError::OwnerOnly(
                "Only the owner of a bot can resume it. Tell them to resume it in the app.",
            ));
        }
        self.bots.personal_bot(user.clone(), bot_id).await?;
        self.repo.resume(bot_id).await?;
        self.routines
            .clear_bot_paused(&user, bot_id)
            .await
            .map_err(unfinished("routines", MESSAGE))
    }

    async fn delete(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        bot_id: BotId,
    ) -> Result<(), BotError> {
        // A deleted bot is gone for the gate and the bot service alike.
        let deleted = match self
            .bots
            .hold_for_owner(user.clone(), caller, RequestedChange::Delete(bot_id))
            .await
        {
            Ok(_) => self.bots.delete_bot(user.clone(), bot_id).await,
            Err(error) => Err(error),
        };
        let gone = match deleted {
            Ok(()) => None,
            Err(BotError::NotFound(message)) => Some(message),
            Err(error) => return Err(error),
        };
        match (self.repo.deletion(&user, bot_id).await?, gone) {
            (Some(deletion), _) if deletion.finished => Ok(()),
            (Some(deletion), _) => self.clean_up(&deletion).await,
            // A team's bot keeps nothing of its own elsewhere.
            (None, None) => Ok(()),
            (None, Some(message)) => Err(BotError::NotFound(message)),
        }
    }

    async fn finish_deletions(&self) -> Result<usize, BotError> {
        let deletions = self
            .repo
            .unfinished_deletions(Utc::now() - DELETION_GRACE, DELETIONS_PER_SWEEP)
            .await?;
        let mut finished = 0;
        for deletion in deletions {
            // Logged where it failed; the next sweep tries again.
            if self.clean_up(&deletion).await.is_ok() {
                finished += 1;
            }
        }
        Ok(finished)
    }
}
