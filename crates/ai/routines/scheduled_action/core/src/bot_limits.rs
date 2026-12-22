//! Holds personal bots' runs to their owner's daily limit.
//!
//! A run is admitted under a lock on its owner: what it may spend is set aside
//! on its record, next to what the owner's other runs in progress may still
//! spend, so runs that start together can't pass the limit between them. A run
//! that was admitted goes on until its own cap, whatever the limit does.
//!
//! As the limit runs out, routines get [`BlockReason::DailyLimit`]: ordinary
//! ones with the warning, important ones when it is spent. The reasons follow
//! what is spent now, so a new day or a higher limit lifts them.

use std::sync::Arc;

use ai_admission::bot_limit::{
    BotCapsChange, BotLimitError, BotLimits, LimitDay, LimitLevel, LimitNotice, Reserved, RunCosts,
    StopsAt,
};
use ai_billing_core::AiAdmissionError;
use anyhow::Result;
use bot_id::BotId;
use chrono::Utc;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;

use crate::block_reasons::{BlockReason, BlockScope, BotRoutine, BotRoutineRepo, RoutinePriority};
use crate::run_lifecycle::RunHalted;

#[cfg(any(test, feature = "test-utils"))]
#[doc(hidden)]
pub mod fakes;
mod gate;
#[cfg(test)]
mod test;

pub use gate::BotLimitGate;

/// The completed runs an automation's costs are read from.
const COSTED_RUNS: u16 = 30;

/// A bot's routine as the limit sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitedRoutine {
    pub id: Uuid,
    pub name: String,
    /// Its owner has it on.
    pub enabled: bool,
    pub bot: BotRoutine,
}

/// A run in progress that the limit admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmittedRun {
    pub run_id: Uuid,
    pub bot_id: BotId,
    /// What was set aside for it.
    pub reserved_micros: i64,
}

/// A run that asks to be admitted, and its owner's others in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskingRun {
    pub run_id: Uuid,
    pub owner: RoxUserIdStr<'static>,
    pub bot_id: BotId,
    pub priority: RoutinePriority,
    /// What was set aside for it, once it was admitted.
    pub reserved_micros: Option<i64>,
    pub others: Vec<AdmittedRun>,
    /// For a browser a run opens: what is set aside for that run's other open
    /// browsers and not charged yet.
    pub run_browsers_micros: i64,
}

/// [`AskingRun`] while no other run of its owner can be admitted. Dropping it
/// lets the next one ask.
#[async_trait::async_trait]
pub trait LockedRun: Send {
    fn run(&self) -> &AskingRun;

    /// Admit the run, setting `micros` aside for it.
    async fn admit(self: Box<Self>, micros: i64) -> Result<()>;
}

/// Bots' runs and routines, as the limit needs them. Object-safe, so services
/// hold it erased.
#[async_trait::async_trait]
pub trait BotRunLedger: Send + Sync + 'static {
    /// Lock the run in progress of `routine`. `None` when it has none, or
    /// doesn't belong to a personal bot of its owner.
    async fn lock(&self, routine: Uuid) -> Result<Option<Box<dyn LockedRun>>>;

    /// Lock browser `browser`, which asks for time as a run asks for money.
    /// `None` when it isn't there, or not a personal bot's of its owner.
    async fn lock_browser(&self, browser: Uuid) -> Result<Option<Box<dyn LockedRun>>>;

    /// What is set aside for `run` while it is in progress. `None` for a run
    /// the limit didn't admit, and for one that waits for its owner: what is
    /// said in its session then is no work of the run.
    async fn reserved(&self, run: Uuid) -> Result<Option<i64>>;

    /// Whose routine `id` is, and its bot side. `None` when it has no bot.
    async fn bot_routine(&self, id: Uuid) -> Result<Option<(RoxUserIdStr<'static>, BotRoutine)>>;

    /// Every routine of `owner`'s bots.
    async fn routines(&self, owner: &RoxUserIdStr<'static>) -> Result<Vec<LimitedRoutine>>;

    /// `owner`'s bot's routine's latest `limit` runs that completed.
    async fn completed_runs(
        &self,
        owner: &RoxUserIdStr<'static>,
        routine: Uuid,
        limit: u16,
    ) -> Result<Vec<Uuid>>;

    /// The owners of bots' routines: all with one switched on, or only those
    /// with one the limit or a cap stopped.
    async fn owners(&self, only_stopped: bool) -> Result<Vec<RoxUserIdStr<'static>>>;
}

/// Tells an owner about their limit.
#[async_trait::async_trait]
pub trait BotLimitNotices: Send + Sync + 'static {
    /// Send `owner` the day's `notice`. `stopped` are the automations that
    /// were on and are stopped now.
    async fn send(
        &self,
        owner: &RoxUserIdStr<'static>,
        notice: LimitNotice,
        day: &LimitDay,
        stopped: &[LimitedRoutine],
    ) -> Result<()>;
}

/// Admits bots' runs within their owners' limits, and stops and resumes their
/// routines as the limits run out and start again.
pub struct BotLimitKeeper {
    limits: BotLimits,
    ledger: Arc<dyn BotRunLedger>,
    routines: Arc<dyn BotRoutineRepo>,
    notices: Arc<dyn BotLimitNotices>,
    /// Held while a run is admitted: that takes a second connection while the
    /// lock holds one, so many at once could each wait for the other's.
    admitting: tokio::sync::Mutex<()>,
}

impl BotLimitKeeper {
    pub fn new(
        limits: BotLimits,
        ledger: Arc<dyn BotRunLedger>,
        routines: Arc<dyn BotRoutineRepo>,
        notices: Arc<dyn BotLimitNotices>,
    ) -> Self {
        Self {
            limits,
            ledger,
            routines,
            notices,
            admitting: tokio::sync::Mutex::new(()),
        }
    }

    /// Whether a run of `owner`'s `bot` may start by what is spent now. Asked
    /// before a firing is taken: one refused here stays for its routine, which
    /// is stopped by then, to drop.
    pub(crate) async fn check(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: &BotRoutine,
    ) -> Result<()> {
        let day = self.limits.day(owner, Utc::now()).await.map_err(closed)?;
        self.apply(owner, &day).await.map_err(closed)?;

        // A bot that isn't there is refused when the run is admitted, which
        // ends its firing; refused here it would come up at every poll.
        let Some(today) = day.bot(bot.bot_id.as_uuid()) else {
            return Ok(());
        };
        Ok(day.check(today, stops_at(bot.priority))?)
    }

    /// Admit the run in progress of `routine`, or check that it is still
    /// within the cap it was admitted with. Refuses when anything it needs
    /// can't be read.
    #[tracing::instrument(name = "bot_limit.admit", skip_all, fields(%routine))]
    pub(crate) async fn admit(&self, routine: Uuid) -> Result<()> {
        let _turn = self.admitting.lock().await;
        let locked = self.ledger.lock(routine).await.map_err(closed)?;
        let Some(locked) = locked else {
            tracing::error!("no run in progress of a personal bot to admit");
            return Err(AiAdmissionError::Unavailable.into());
        };
        let run = locked.run();

        if let Some(cap) = run.reserved_micros {
            let spent = self.spent(run.run_id).await?;
            return if spent >= cap {
                Err(RunHalted::SpendCapReached.into())
            } else {
                Ok(())
            };
        }

        let micros = self.allot(run).await?;
        locked
            .admit(micros)
            .await
            .map_err(|error| closed(error).into())
    }

    /// What `run` may spend of its owner's day.
    async fn allot(&self, run: &AskingRun) -> Result<i64> {
        // Read before the day's total: a call recorded in between counts
        // twice rather than not at all.
        let reserved = self.reserved_for_others(run).await?;
        let day = self
            .limits
            .day(&run.owner, Utc::now())
            .await
            .map_err(closed)?;
        let Some(bot) = day.bot(run.bot_id.as_uuid()) else {
            tracing::error!("the bot of a run to admit has no limit");
            return Err(AiAdmissionError::Unavailable.into());
        };
        Ok(day.allot(bot, stops_at(run.priority), reserved)?)
    }

    /// Set aside up to `micros` for browser `browser`, and say how much it
    /// got. One a run opens gets it out of what that run may still spend; any
    /// other counts toward its owner's day as a run does.
    #[tracing::instrument(name = "bot_limit.admit_browser", skip_all, fields(%browser))]
    pub async fn admit_browser(
        &self,
        browser: Uuid,
        run: Option<Uuid>,
        micros: i64,
    ) -> Result<i64> {
        let _turn = self.admitting.lock().await;
        let locked = self.ledger.lock_browser(browser).await.map_err(closed)?;
        let Some(locked) = locked else {
            tracing::error!("no browser of a personal bot to admit");
            return Err(AiAdmissionError::Unavailable.into());
        };

        let cap = match run {
            Some(run) => self.run_cap(run).await?.map(|cap| (run, cap)),
            None => None,
        };
        let left = match cap {
            // The time of its other browsers is spent once it passes.
            Some((run, cap)) => cap - self.spent(run).await? - locked.run().run_browsers_micros,
            None => self.allot(locked.run()).await?,
        };
        if left <= 0 {
            return Err(RunHalted::SpendCapReached.into());
        }
        let micros = micros.min(left);
        locked.admit(micros).await.map_err(closed)?;
        Ok(micros)
    }

    /// What `run`'s owner's other runs may still spend.
    async fn reserved_for_others(&self, run: &AskingRun) -> Result<Reserved> {
        let ids: Vec<Uuid> = run.others.iter().map(|other| other.run_id).collect();
        let spent = self
            .limits
            .store()
            .spent_by_runs(&ids)
            .await
            .map_err(closed)?;
        let mut reserved = Reserved::default();
        for other in &run.others {
            let spent: i64 = spent
                .iter()
                .filter(|(id, _)| *id == other.run_id)
                .map(|(_, micros)| micros)
                .sum();
            let left = (other.reserved_micros - spent).max(0);
            reserved.all_micros += left;
            if other.bot_id == run.bot_id {
                reserved.bot_micros += left;
            }
        }
        Ok(reserved)
    }

    /// The most `run` may spend, `None` when the limit doesn't hold it.
    pub(crate) async fn run_cap(&self, run: Uuid) -> Result<Option<i64>> {
        self.ledger
            .reserved(run)
            .await
            .map_err(|error| closed(error).into())
    }

    /// What `run` spent so far.
    pub(crate) async fn spent(&self, run: Uuid) -> Result<i64> {
        let spent = self
            .limits
            .store()
            .spent_by_runs(&[run])
            .await
            .map_err(closed)?;
        Ok(spent.iter().map(|(_, micros)| micros).sum())
    }

    /// Whose routine `id` is, and its bot side. `None` when it has no bot.
    pub(crate) async fn bot_routine(
        &self,
        id: Uuid,
    ) -> Result<Option<(RoxUserIdStr<'static>, BotRoutine)>> {
        self.ledger.bot_routine(id).await
    }

    /// `owner`'s limit and what was spent of it today.
    pub async fn today(&self, owner: &RoxUserIdStr<'static>) -> Result<LimitDay, BotLimitError> {
        self.limits.day(owner, Utc::now()).await
    }

    /// Change the caps of `owner`'s bot, and stop or resume its routines to
    /// match. Only for a request a person made.
    pub async fn set_caps(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        change: BotCapsChange,
    ) -> Result<LimitDay> {
        self.limits
            .set_caps(owner, bot_id.as_uuid(), change)
            .await?;
        let day = self.today(owner).await?;
        self.apply(owner, &day).await?;
        Ok(day)
    }

    /// What `owner`'s bot's `routine` cost a run. `None` without a completed
    /// run, or when it isn't their bot's routine.
    pub async fn run_costs(
        &self,
        owner: &RoxUserIdStr<'static>,
        routine: Uuid,
    ) -> Result<Option<RunCosts>> {
        let runs = self
            .ledger
            .completed_runs(owner, routine, COSTED_RUNS)
            .await?;
        let spent = self.limits.store().spent_by_runs(&runs).await?;
        // A run without recorded spend cost nothing.
        let cost = |run: &Uuid| {
            let costs = spent.iter().filter(|(id, _)| id == run);
            costs.map(|(_, micros)| micros).sum()
        };
        Ok(RunCosts::of(runs.iter().map(cost).collect()))
    }

    /// Stop or resume `owner`'s bots' routines by what is spent now.
    #[tracing::instrument(name = "bot_limit.review", skip_all, err)]
    pub async fn review(&self, owner: &RoxUserIdStr<'static>) -> Result<()> {
        // Most owners who run routines have no bot's.
        if self.ledger.routines(owner).await?.is_empty() {
            return Ok(());
        }
        let day = self.today(owner).await?;
        self.apply(owner, &day).await
    }

    /// [`Self::review`] every owner with a routine a limit stopped, or every
    /// owner of a bot's routine that is on. One that fails doesn't hold up the
    /// others.
    #[tracing::instrument(name = "bot_limit.review_owners", skip_all, fields(only_stopped), err)]
    pub async fn review_owners(&self, only_stopped: bool) -> Result<()> {
        for owner in self.ledger.owners(only_stopped).await? {
            // Its span records why it failed.
            let _ = self.review(&owner).await;
        }
        Ok(())
    }

    /// Make the reasons on `owner`'s bots' routines match `day`, and tell the
    /// owner what stopped.
    async fn apply(&self, owner: &RoxUserIdStr<'static>, day: &LimitDay) -> Result<()> {
        let routines = self.ledger.routines(owner).await?;
        let level = day.level();

        for priority in [RoutinePriority::Normal, RoutinePriority::Important] {
            let scope = BlockScope::Owner {
                owner: owner.clone(),
                priority: Some(priority),
            };
            let held = routines
                .iter()
                .filter(|routine| routine.bot.priority == priority);
            self.hold(scope, BlockReason::DailyLimit, stops(level, priority), held)
                .await?;
        }
        for bot in &day.bots {
            let bot_id = BotId::new_from_uuid(bot.bot_id);
            let scope = BlockScope::Bot {
                owner: owner.clone(),
                bot_id,
            };
            let held = routines
                .iter()
                .filter(|routine| routine.bot.bot_id == bot_id);
            self.hold(scope, BlockReason::BotCap, bot.cap_reached(), held)
                .await?;
        }
        self.tell(owner, day, &routines).await
    }

    /// Set or lift `reason` in `scope`, whose routines are `held`, unless they
    /// all stand as they should.
    async fn hold<'a>(
        &self,
        scope: BlockScope,
        reason: BlockReason,
        stops: bool,
        mut held: impl Iterator<Item = &'a LimitedRoutine>,
    ) -> Result<()> {
        if held.all(|routine| routine.bot.is_blocked_by(reason) == stops) {
            return Ok(());
        }
        if stops {
            self.routines.add_reason(&scope, reason).await?;
        } else {
            self.routines.clear_reason(&scope, reason).await?;
        }
        Ok(())
    }

    /// Send the day's message for its level, unless it was sent.
    async fn tell(
        &self,
        owner: &RoxUserIdStr<'static>,
        day: &LimitDay,
        routines: &[LimitedRoutine],
    ) -> Result<()> {
        let level = day.level();
        let notice = match level {
            LimitLevel::Warned => LimitNotice::Warning,
            // A limit of nothing isn't news.
            LimitLevel::Spent if day.spent_micros > 0 => LimitNotice::Spent,
            LimitLevel::Open | LimitLevel::Spent => return Ok(()),
        };
        let store = self.limits.store();
        if !store.claim_notice(owner, day.day, notice).await? {
            return Ok(());
        }

        let stopped: Vec<LimitedRoutine> = routines
            .iter()
            .filter(|routine| routine.enabled && stops(level, routine.bot.priority))
            .cloned()
            .collect();
        let sent = self.notices.send(owner, notice, day, &stopped).await;
        if let Err(error) = sent {
            // The next review tries again.
            tracing::warn!(?error, "could not tell an owner about their bots' limit");
            store.release_notice(owner, day.day, notice).await?;
        }
        Ok(())
    }
}

/// Whether routines of `priority` are stopped at `level`.
fn stops(level: LimitLevel, priority: RoutinePriority) -> bool {
    match stops_at(priority) {
        StopsAt::Warning => level != LimitLevel::Open,
        StopsAt::Limit => level == LimitLevel::Spent,
    }
}

fn stops_at(priority: RoutinePriority) -> StopsAt {
    match priority {
        RoutinePriority::Normal => StopsAt::Warning,
        RoutinePriority::Important => StopsAt::Limit,
    }
}

/// A limit that can't be read refuses, and why is logged here: callers only
/// learn that it is unavailable.
fn closed(error: impl std::fmt::Display) -> AiAdmissionError {
    tracing::error!(error = %format_args!("{error:#}"), "refusing a bot's run: its daily limit is unavailable");
    AiAdmissionError::Unavailable
}
