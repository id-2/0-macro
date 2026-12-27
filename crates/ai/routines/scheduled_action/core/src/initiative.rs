//! Lets a personal bot look around on its own and bring its owner proposals.
//!
//! Its owner turns this on for each bot. Once each working morning the bot
//! looks through what its owner's services hold with tools that can only read,
//! and posts what it proposes in its chat. Nothing it proposes happens until
//! the owner asks for it there, in a turn like any other.
//!
//! It is the first thing to stop as the owner's daily limit runs out: from the
//! warning on none starts, and one in progress ends at its next step.

use std::sync::Arc;

use ai_admission::bot_limit::{BotLimitReached, LimitLevel, Reserved, StopsAt};
use anyhow::Result;
use bot_id::BotId;
use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc, Weekday};
use chrono_tz::Tz;
use futures::StreamExt;
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::bot_limits::BotLimitKeeper;
use crate::models::Requester;

#[cfg(test)]
mod test;

/// The hours of a working morning, in the owner's time zone. One that could
/// not start at once still starts before noon.
const MORNING: std::ops::Range<u32> = 9..12;
/// How long one may look around.
pub const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// How many look around at once in one process.
const AT_ONCE: usize = 4;

/// Whether a bot brings proposals, and what it did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Initiative {
    /// Its owner has it on.
    pub enabled: bool,
    /// The owner's day it last looked on.
    #[schema(value_type = Option<String>, format = Date)]
    pub last_day: Option<NaiveDate>,
    /// When it last posted proposals.
    #[schema(value_type = Option<String>, format = DateTime)]
    pub last_proposed_at: Option<DateTime<Utc>>,
}

/// A bot whose owner lets it bring proposals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitiativeBot {
    /// The bot.
    pub bot_id: BotId,
    /// Whose bot it is.
    pub owner: RoxUserIdStr<'static>,
    /// Its name.
    pub name: String,
    /// What its owner told it to be.
    pub instructions: String,
    /// The owner's day it last looked on.
    pub last_day: Option<NaiveDate>,
    /// What it last proposed.
    pub last_proposal: Option<String>,
}

/// Why a request about a bot's initiative is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InitiativeError {
    /// A program asked to turn it on.
    #[error("only the owner can let a bot bring proposals")]
    OnlyOwner,
    /// The user has no such personal bot.
    #[error("no such bot")]
    UnknownBot,
}

/// Why a look around ends before it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InitiativeStopped {
    /// The owner's daily limit reached its warning.
    #[error("the owner's daily limit for bots is running out")]
    LimitRunsOut,
    /// It spent what it could.
    #[error("it reached the most one run may spend")]
    CapReached,
    /// It was turned off, or its bot was paused or deleted.
    #[error("it was turned off")]
    TurnedOff,
}

/// Keeps which bots bring proposals. Only personal bots that weren't deleted
/// are found.
#[async_trait::async_trait]
pub trait InitiativeStore: Send + Sync + 'static {
    /// `owner`'s bot's initiative. `None` when they have no such bot.
    async fn get(&self, owner: &RoxUserIdStr<'static>, bot: BotId) -> Result<Option<Initiative>>;

    /// Turn it on or off. `None` when they have no such bot.
    async fn set_enabled(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        enabled: bool,
    ) -> Result<Option<Initiative>>;

    /// The bots it is on for, without paused ones.
    async fn enabled(&self) -> Result<Vec<InitiativeBot>>;

    /// Take `day` for `bot`, unless it was taken, the initiative is off or
    /// the bot is paused.
    async fn take_day(&self, bot: BotId, day: NaiveDate) -> Result<bool>;

    /// Whether it is still on and the bot isn't paused.
    async fn is_on(&self, bot: BotId) -> Result<bool>;

    /// Keep what `bot` proposed at `at`.
    async fn proposed(&self, bot: BotId, proposal: &str, at: DateTime<Utc>) -> Result<()>;
}

/// Looks around for a bot with tools that can only read.
#[async_trait::async_trait]
pub trait ProposalWriter: Send + Sync + 'static {
    /// What `bot` proposes to its owner, `None` when nothing is worth their
    /// time. Asks `run` before each step whether to go on.
    async fn write(&self, bot: &InitiativeBot, run: &InitiativeRun) -> Result<Option<String>>;
}

/// The chats of bots with their owners.
#[async_trait::async_trait]
pub trait BotChats: Send + Sync + 'static {
    /// Post `text` as `bot` in its chat with its owner.
    async fn post(&self, bot: &InitiativeBot, text: &str) -> Result<()>;
}

/// The time zones owners work in.
#[async_trait::async_trait]
pub trait OwnerZones: Send + Sync + 'static {
    /// `owner`'s IANA zone, when their calendar names one.
    async fn time_zone(&self, owner: &RoxUserIdStr<'static>) -> Option<String>;
}

/// Turns bots' initiative on and off.
#[derive(Clone)]
pub struct InitiativeSettings {
    store: Arc<dyn InitiativeStore>,
}

impl InitiativeSettings {
    /// Keep the settings in `store`.
    pub fn new(store: Arc<dyn InitiativeStore>) -> Self {
        Self { store }
    }

    /// `owner`'s bot's initiative.
    pub async fn get(&self, owner: &RoxUserIdStr<'static>, bot: BotId) -> Result<Initiative> {
        let found = self.store.get(owner, bot).await?;
        found.ok_or_else(|| InitiativeError::UnknownBot.into())
    }

    /// Turn it on or off. Only a person turns it on; a program may turn it
    /// off, as it may pause a bot.
    pub async fn set(
        &self,
        requester: Requester,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        enabled: bool,
    ) -> Result<Initiative> {
        if enabled && requester != Requester::Person {
            return Err(InitiativeError::OnlyOwner.into());
        }
        let changed = self.store.set_enabled(owner, bot, enabled).await?;
        changed.ok_or_else(|| InitiativeError::UnknownBot.into())
    }
}

/// One look around in progress, held to what it may spend.
pub struct InitiativeRun {
    store: Arc<dyn InitiativeStore>,
    limits: Arc<BotLimitKeeper>,
    owner: RoxUserIdStr<'static>,
    bot: BotId,
    /// What the bot may have spent today when it ends.
    until_micros: i64,
}

impl InitiativeRun {
    /// Start one for `bot` when its owner's limit and its own caps leave room.
    async fn start(
        store: Arc<dyn InitiativeStore>,
        limits: Arc<BotLimitKeeper>,
        bot: &InitiativeBot,
    ) -> Result<Self> {
        let day = limits.today(&bot.owner).await?;
        if day.level() != LimitLevel::Open {
            return Err(InitiativeStopped::LimitRunsOut.into());
        }
        // A bot the limit doesn't know was deleted meanwhile.
        let today = day
            .bot(bot.bot_id.as_uuid())
            .ok_or(InitiativeStopped::TurnedOff)?;
        let cap = day
            .allot(today, StopsAt::Warning, Reserved::default())
            .map_err(|reached| match reached {
                BotLimitReached::BotCap => InitiativeStopped::CapReached,
                _ => InitiativeStopped::LimitRunsOut,
            })?;
        Ok(Self {
            store,
            limits,
            owner: bot.owner.clone(),
            bot: bot.bot_id,
            until_micros: today.spent_micros.saturating_add(cap),
        })
    }

    /// Whether it may take another step. Unlike an automation's run, one in
    /// progress doesn't go on past the limit's warning.
    pub async fn goes_on(&self) -> Result<()> {
        if !self.store.is_on(self.bot).await? {
            return Err(InitiativeStopped::TurnedOff.into());
        }
        let day = self.limits.today(&self.owner).await?;
        if day.level() != LimitLevel::Open {
            return Err(InitiativeStopped::LimitRunsOut.into());
        }
        // The bot's other work today counts too: that stops it early, never
        // late.
        let today = day
            .bot(self.bot.as_uuid())
            .ok_or(InitiativeStopped::TurnedOff)?;
        if today.spent_micros >= self.until_micros {
            return Err(InitiativeStopped::CapReached.into());
        }
        Ok(())
    }
}

/// Lets the bots it is on for look around each working morning.
pub struct Initiatives {
    store: Arc<dyn InitiativeStore>,
    limits: Arc<BotLimitKeeper>,
    zones: Arc<dyn OwnerZones>,
    writer: Arc<dyn ProposalWriter>,
    chats: Arc<dyn BotChats>,
}

impl Initiatives {
    /// Run them over these ports.
    pub fn new(
        store: Arc<dyn InitiativeStore>,
        limits: Arc<BotLimitKeeper>,
        zones: Arc<dyn OwnerZones>,
        writer: Arc<dyn ProposalWriter>,
        chats: Arc<dyn BotChats>,
    ) -> Self {
        Self {
            store,
            limits,
            zones,
            writer,
            chats,
        }
    }

    /// Let every bot whose owner's morning it is at `now` look around, once
    /// that day. One that fails doesn't hold up the others.
    #[tracing::instrument(name = "bot_initiative.run_due", skip_all, err)]
    pub async fn run_due(&self, now: DateTime<Utc>) -> Result<()> {
        let bots = self.store.enabled().await?;
        futures::stream::iter(bots)
            .for_each_concurrent(AT_ONCE, |bot| async move {
                match self.run(&bot, now).await {
                    Ok(()) => {}
                    Err(error) if error.is::<InitiativeStopped>() => {
                        tracing::info!(bot_id = %bot.bot_id, %error, "a bot's initiative stopped");
                    }
                    Err(error) => {
                        tracing::warn!(bot_id = %bot.bot_id, ?error, "a bot's initiative failed");
                    }
                }
            })
            .await;
        Ok(())
    }

    async fn run(&self, bot: &InitiativeBot, now: DateTime<Utc>) -> Result<()> {
        let Some(day) = self.morning(&bot.owner, now).await else {
            return Ok(());
        };
        if bot.last_day.is_some_and(|last| last >= day) {
            return Ok(());
        }

        // Checked before the day is taken: a limit raised before noon still
        // lets it look.
        let run =
            InitiativeRun::start(Arc::clone(&self.store), Arc::clone(&self.limits), bot).await?;
        if !self.store.take_day(bot.bot_id, day).await? {
            return Ok(());
        }
        let written = tokio::time::timeout(TIME_LIMIT, self.writer.write(bot, &run)).await;
        // What it spent may stop the owner's automations. The review's span
        // records a failure.
        let _ = self.limits.review(&bot.owner).await;
        let written = written??;
        let Some(proposal) = written.filter(|text| !text.trim().is_empty()) else {
            return Ok(());
        };
        // It may have been turned off since the last step.
        if !self.store.is_on(bot.bot_id).await? {
            return Err(InitiativeStopped::TurnedOff.into());
        }
        self.chats.post(bot, proposal.trim()).await?;
        self.store
            .proposed(bot.bot_id, proposal.trim(), Utc::now())
            .await
    }

    /// `owner`'s day when it is a working morning for them at `now`.
    async fn morning(
        &self,
        owner: &RoxUserIdStr<'static>,
        now: DateTime<Utc>,
    ) -> Option<NaiveDate> {
        let zone = self.zones.time_zone(owner).await;
        let zone: Tz = zone.and_then(|zone| zone.parse().ok()).unwrap_or(Tz::UTC);
        let local = now.with_timezone(&zone);
        let works = !matches!(local.weekday(), Weekday::Sat | Weekday::Sun);
        (works && MORNING.contains(&local.hour())).then(|| local.date_naive())
    }
}
