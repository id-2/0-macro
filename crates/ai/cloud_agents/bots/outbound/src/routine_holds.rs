//! What pausing, resuming and deleting a bot does to its routines.

use bot_id::BotId;
use bots_core::lifecycle::{BotCleanupStep, BotRoutineBlocks};
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::{
    block_reasons::{BlockReason, BlockScope, BotRoutines},
    ports::{ScheduledActionRepo, SubRoutines},
};

/// The routines of deleted and paused bots, as the routine domain keeps them.
pub struct RoutineHolds<Repo>(pub BotRoutines<Repo>);

fn of_bot(owner: &RoxUserIdStr<'static>, bot_id: BotId) -> BlockScope {
    BlockScope::Bot {
        owner: owner.clone(),
        bot_id,
    }
}

#[async_trait::async_trait]
impl<Repo: ScheduledActionRepo + SubRoutines> BotRoutineBlocks for RoutineHolds<Repo> {
    async fn set_bot_paused(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error> {
        self.0
            .add_reason(&of_bot(owner, bot_id), BlockReason::BotPaused)
            .await?;
        Ok(())
    }

    async fn clear_bot_paused(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error> {
        self.0
            .clear_reason(&of_bot(owner, bot_id), BlockReason::BotPaused)
            .await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl<Repo: ScheduledActionRepo + SubRoutines> BotCleanupStep for RoutineHolds<Repo> {
    fn name(&self) -> &'static str {
        "routines"
    }

    async fn run(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0.delete_all_for_bot(owner, bot_id).await?;
        Ok(())
    }
}
