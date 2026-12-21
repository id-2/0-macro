//! Routines that belong to a personal bot, and what keeps them from running.
//!
//! `ScheduledAction::enabled` holds only what the owner chose. Everything else
//! that stops a bot's routine is a [`BlockReason`] of its own: a run is
//! admitted when the routine is enabled and has none. Each reason is lifted by
//! whatever set it, so lifting one never undoes another or the owner's choice.

use std::sync::Arc;

use anyhow::Result;
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::models::ActionPolicyError;
use super::ports::{ScheduledActionRepo, SubRoutines};
use super::run_stops::RunStops;

/// Why a bot's routine doesn't run although its owner has it on.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    ToSchema,
    strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum BlockReason {
    /// Its bot is paused.
    BotPaused,
    /// Its last runs failed one after another. Only a person lifts it.
    Failures,
    /// The owner's daily limit for bots is spent.
    DailyLimit,
    /// Its bot's own daily cap is spent.
    BotCap,
    /// A service it needs is not connected.
    MissingConnection,
    /// Its bot has to be signed in to a site again.
    NeedsLogin,
    /// The owner's plan allows no more active routines.
    PlanLimit,
    /// Its owner hasn't tried it out as it is now.
    AwaitingDryRun,
}

impl BlockReason {
    /// The reason as it is stored and sent.
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

/// Which of a bot's routines stop first as the owner's daily limit runs out.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    ToSchema,
    strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum RoutinePriority {
    /// Stops at the warning.
    #[default]
    Normal,
    /// Runs until the limit is spent.
    Important,
}

/// How a routine belongs to its owner's personal bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BotRoutine {
    /// The bot. It runs the routine's only step.
    #[schema(value_type = String, format = Uuid)]
    pub bot_id: BotId,
    /// Which routines stop first as the owner's daily limit runs out.
    pub priority: RoutinePriority,
    /// Successful runs send no notification; failures always do.
    pub quiet: bool,
    /// What keeps it from running now; it runs only when this is empty.
    pub block_reasons: Vec<BlockReason>,
}

impl BotRoutine {
    /// A routine of `bot_id` that nothing blocks.
    pub fn new(bot_id: BotId) -> Self {
        Self {
            bot_id,
            priority: RoutinePriority::default(),
            quiet: false,
            block_reasons: Vec::new(),
        }
    }

    /// Whether `reason` keeps it from running.
    pub fn is_blocked_by(&self, reason: BlockReason) -> bool {
        self.block_reasons.contains(&reason)
    }
}

/// The preferences of a bot's routine an owner changes; absent ones stay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RoutinePreferences {
    /// Which routines stop first as the daily limit runs out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub priority: Option<RoutinePriority>,
    /// Whether successful runs send no notification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub quiet: Option<bool>,
}

/// The bots' routines a reason is set on or lifted from. A routine that
/// belongs to no bot is never among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockScope {
    /// One routine.
    Routine(Uuid),
    /// Every routine of one bot.
    Bot {
        /// Whose bot it is.
        owner: RoxUserIdStr<'static>,
        /// The bot.
        bot_id: BotId,
    },
    /// The routines of all of an owner's bots.
    Owner {
        /// Whose bots they are.
        owner: RoxUserIdStr<'static>,
        /// Only routines of this priority; all of them without one.
        priority: Option<RoutinePriority>,
    },
}

/// Stores the bot side of routines. Object-safe, so services hold it erased.
#[async_trait::async_trait]
pub trait BotRoutineRepo: Send + Sync + 'static {
    /// Add `reason` to every routine in `scope`. The ones that didn't have it.
    async fn add_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>>;

    /// Remove `reason` from every routine in `scope`. The ones that had it. A
    /// routine left with no reason starts from now: firings and events it
    /// missed are not made up for. Removing [`BlockReason::Failures`] also
    /// restarts the count of failures.
    async fn clear_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>>;

    /// Change a bot's routine's preferences. `false` when `id` isn't one.
    async fn set_preferences(&self, id: Uuid, preferences: RoutinePreferences) -> Result<bool>;

    /// `owner`'s routines that belong to `bot_id`.
    async fn routines_of_bot(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<Vec<Uuid>>;
}

/// Tells personal bots apart from every other agent. Object-safe, as above.
#[async_trait::async_trait]
pub trait PersonalBots: Send + Sync + 'static {
    /// Whether `bot_id` is one of `owner`'s personal bots.
    async fn is_personal(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<bool>;

    /// The personal bot agent session `session` runs, if it runs one.
    async fn of_session(&self, session: Uuid) -> Result<Option<BotId>>;
}

/// Stops, resumes and removes bots' routines for whatever watches the bots:
/// their pause, limits, connections and deletion. Needs no scheduler, so any
/// process with the store can hold one; a change takes effect at the next
/// firing.
pub struct BotRoutines<Repo> {
    routines: Arc<Repo>,
    bots: Arc<dyn BotRoutineRepo>,
    stops: RunStops,
}

impl<Repo: ScheduledActionRepo + SubRoutines> BotRoutines<Repo> {
    /// `stops` ends the run in progress of a routine that is deleted.
    pub fn new(routines: Arc<Repo>, bots: Arc<dyn BotRoutineRepo>, stops: RunStops) -> Self {
        Self {
            routines,
            bots,
            stops,
        }
    }

    /// Keep the routines in `scope` from starting for `reason`. A run in
    /// progress goes on. The routines that didn't have the reason yet, so a
    /// caller tells their owner once.
    #[tracing::instrument(name = "routine.block", skip_all, fields(reason = reason.as_str()), err)]
    pub async fn add_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        self.bots.add_reason(scope, reason).await
    }

    /// Lift `reason` from the routines in `scope`, leaving their other
    /// reasons and their owner's choice. Repeated failures are the owner's to
    /// lift, by switching the routine on, so they are refused here.
    #[tracing::instrument(name = "routine.unblock", skip_all, fields(reason = reason.as_str()), err)]
    pub async fn clear_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        if reason == BlockReason::Failures {
            return Err(ActionPolicyError::NeedsOwner(OwnerDecision::ResumeRoutine).into());
        }
        self.bots.clear_reason(scope, reason).await
    }

    /// Delete every routine of `owner`'s bot, ending runs in progress. Safe
    /// to repeat after a failure. How many this call deleted.
    #[tracing::instrument(name = "routine.delete_all_for_bot", skip_all, fields(%bot_id), err)]
    pub async fn delete_all_for_bot(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<usize> {
        let routines = self.bots.routines_of_bot(owner, bot_id).await?;

        for id in &routines {
            // Stopped before its row goes: a repeat after a failure still
            // finds the run through it.
            if let Some(run) = self.routines.running_run(id).await? {
                self.stops.request(run.run_id).await?;
            }
            self.routines.delete_action(id).await?;
        }
        Ok(routines.len())
    }
}

/// A change to a personal bot's routines that a program asked for and only
/// their owner may make.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OwnerDecision {
    /// Create a routine that isn't the bot's own.
    CreateRoutine,
    /// Change what a routine that isn't the bot's own does, or when.
    ChangeRoutine,
    /// Switch a routine on.
    EnableRoutine,
    /// Resume a routine stopped after repeated failures.
    ResumeRoutine,
    /// Change its priority or whether it is quiet.
    ChangePreferences,
}

impl std::fmt::Display for OwnerDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CreateRoutine => {
                "only the owner can create this routine: a bot creates routines for itself, with \
                 one Ask AI step run by its own bot id"
            }
            Self::ChangeRoutine => {
                "only the owner can change what this routine does: it isn't the bot's own"
            }
            Self::EnableRoutine => "only the owner can switch this routine on",
            Self::ResumeRoutine => {
                "only the owner can resume a routine that stopped after repeated failures"
            }
            Self::ChangePreferences => {
                "only the owner can change this routine's priority and notifications"
            }
        })
    }
}
