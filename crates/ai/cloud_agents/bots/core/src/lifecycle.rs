//! Pausing, resuming and deleting a personal bot.
//!
//! A deletion takes the bot out of use in one transaction, then removes what it
//! kept in other domains through a list of [`BotCleanupStep`]s. Until every
//! step succeeded the bot counts as being deleted, and both asking again and
//! [`BotLifecycle::finish_deletions`] pick the deletion up where it stopped.

mod service;

pub use service::BotLifecycleService;

use crate::{models::BotId, ports::BotError, proposals::BotCaller};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use std::future::Future;

/// Who paused a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BotPausedBy {
    /// Its owner in person.
    Owner,
    /// A program with the owner's access.
    Program {
        /// The agent it ran for, which can be the bot itself.
        bot_id: Option<BotId>,
    },
}

impl From<BotCaller> for BotPausedBy {
    fn from(caller: BotCaller) -> Self {
        match caller {
            BotCaller::Owner => Self::Owner,
            BotCaller::Program { bot_id } => Self::Program { bot_id },
        }
    }
}

/// A bot's pause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotPause {
    /// When it was paused.
    pub at: DateTime<Utc>,
    /// Who paused it.
    pub by: BotPausedBy,
}

/// Whether a bot may act. Checked right before every action with an effect
/// outside the bot's own chat, so a pause or a deletion stops the next one.
#[async_trait::async_trait]
pub trait BotPauses: Send + Sync + 'static {
    /// Whether the bot is paused, or deleted. A paused bot still answers in
    /// its chats. Built-in agents never are.
    async fn is_paused(&self, bot_id: BotId) -> Result<bool, BotError>;
}

/// A bot whose deletion has begun.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotDeletion {
    /// The bot.
    pub bot_id: BotId,
    /// Its owner.
    pub user_id: RoxUserIdStr<'static>,
    /// Whether everything it kept is removed.
    pub finished: bool,
}

/// Stored pauses and deletions.
pub trait BotLifecycleRepo: Send + Sync + 'static {
    /// Pause a live bot. A paused one keeps its first pause.
    fn pause(
        &self,
        bot_id: BotId,
        by: BotPausedBy,
    ) -> impl Future<Output = Result<Option<BotPause>, anyhow::Error>> + Send;

    /// End a bot's pause.
    fn resume(&self, bot_id: BotId) -> impl Future<Output = Result<(), anyhow::Error>> + Send;

    /// The user's deletion of this bot.
    fn deletion(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Option<BotDeletion>, anyhow::Error>> + Send;

    /// Deletions that began before `before` and have not finished, oldest first.
    fn unfinished_deletions(
        &self,
        before: DateTime<Utc>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<BotDeletion>, anyhow::Error>> + Send;

    /// Record that everything the bot kept is removed.
    fn finish_deletion(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;
}

/// Which of a bot's running work to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunsToStop {
    /// Everything, answers in its chats included.
    All,
    /// Only work nobody is waiting on in a chat.
    Unattended,
}

/// A personal bot's running work.
#[async_trait::async_trait]
pub trait BotRuns: Send + Sync + 'static {
    /// Stop the bot's running turns before their next step. What they already
    /// did stays, and the approvals they wait for are cancelled.
    async fn stop(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        runs: RunsToStop,
    ) -> Result<(), anyhow::Error>;

    /// Leave the bot's conversations readable and closed to new prompts.
    async fn close_chats(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error>;
}

/// Keeps a paused bot's routines from running. The pause is a reason of its
/// own: lifting it never turns on a routine that something else stopped.
#[async_trait::async_trait]
pub trait BotRoutineBlocks: Send + Sync + 'static {
    /// Block every routine of the bot because it is paused. Safe to repeat.
    async fn set_bot_paused(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error>;

    /// Lift that reason and no other. Safe to repeat.
    async fn clear_bot_paused(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error>;
}

/// Stands in where no routine belongs to a bot yet, so there is none to block.
pub struct NoBotRoutines;

#[async_trait::async_trait]
impl BotRoutineBlocks for NoBotRoutines {
    async fn set_bot_paused(
        &self,
        _: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error> {
        tracing::warn!(%bot_id, "paused a bot without blocking its routines: none are connected");
        Ok(())
    }

    async fn clear_bot_paused(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
    ) -> Result<(), anyhow::Error> {
        Ok(())
    }
}

/// Removes what a deleted bot kept in one domain. Steps run in the order they
/// were given, and again until all of them succeeded, so each must be safe to
/// repeat.
#[async_trait::async_trait]
pub trait BotCleanupStep: Send + Sync + 'static {
    /// What the step removes, for logs.
    fn name(&self) -> &'static str;

    /// Remove it.
    async fn run(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error>;
}

/// Pausing, resuming and deleting bots.
#[async_trait::async_trait]
pub trait BotLifecycle: Send + Sync + 'static {
    /// Stop the bot's work now and hold everything that would start later. A
    /// program may do this too.
    async fn pause(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        bot_id: BotId,
    ) -> Result<BotPause, BotError>;

    /// Let the bot work again. Only its owner in person may; runs missed while
    /// it was paused are not made up.
    async fn resume(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        bot_id: BotId,
    ) -> Result<(), BotError>;

    /// Delete a bot the user may delete, and everything it kept. Asking again
    /// finishes a deletion that failed part way, and is fine once it is done.
    async fn delete(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        bot_id: BotId,
    ) -> Result<(), BotError>;

    /// Finish deletions that stopped part way, returning how many were.
    async fn finish_deletions(&self) -> Result<usize, BotError>;
}
