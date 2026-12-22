//! One owner's limit, bots, routines and runs in memory, for tests.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use ai_admission::bot_limit::{BotCaps, BotLimitStore, LimitSizes};
use chrono::{DateTime, NaiveDate};
use serde_json::json;

use super::*;
use crate::block_reasons::RoutinePreferences;
use crate::models::ScheduledAction;
use crate::run_lifecycle::{BeginRun, NewRun, RecordActionError, RunLog, RunStatus};
use crate::service::test::USER;

pub const DOLLAR: i64 = 1_000_000;

/// One owner's bots, their routines and runs, and what they spent.
#[derive(Default)]
pub struct World {
    pub sizes: Mutex<LimitSizes>,
    pub caps: Mutex<Vec<(Uuid, BotCaps)>>,
    /// Today's spend by bot, apart from that of `run_spend`.
    pub bot_spend: Mutex<Vec<(Uuid, i64)>>,
    /// Spend by run and its bot.
    pub run_spend: Mutex<Vec<(Uuid, Uuid, i64)>>,
    pub routines: Mutex<Vec<LimitedRoutine>>,
    /// The runs in progress, each with its routine.
    pub runs: Mutex<Vec<(Uuid, AskingRun)>>,
    /// The browsers that are open outside a run.
    pub browsers: Mutex<Vec<AskingRun>>,
    pub unreadable: AtomicBool,
    pub notices_down: AtomicBool,
    claimed: Mutex<Vec<(NaiveDate, LimitNotice)>>,
    pub told: Mutex<Vec<String>>,
    /// How runs on record ended.
    pub ended: Mutex<Vec<RunStatus>>,
    /// The runs that were put off.
    pub postponed: Mutex<Vec<Uuid>>,
}

pub fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(USER).unwrap()
}

impl World {
    pub fn keeper(self: &Arc<Self>) -> Arc<BotLimitKeeper> {
        Arc::new(BotLimitKeeper::new(
            BotLimits::new(Arc::clone(self) as _),
            // The ledger's locks hold the world themselves.
            Arc::new(Arc::clone(self)),
            Arc::clone(self) as _,
            Arc::clone(self) as _,
        ))
    }

    /// Give the owner a bot.
    pub fn bot(&self) -> BotId {
        let id = rox_uuid::generate_uuid_v7();
        self.caps.lock().unwrap().push((id, BotCaps::default()));
        BotId::new_from_uuid(id)
    }

    /// Give `bot` a routine that is on.
    pub fn routine(&self, name: &str, bot: BotId, priority: RoutinePriority) -> Uuid {
        let id = rox_uuid::generate_uuid_v7();
        self.routines.lock().unwrap().push(LimitedRoutine {
            id,
            name: name.to_owned(),
            enabled: true,
            bot: BotRoutine {
                priority,
                ..BotRoutine::new(bot)
            },
        });
        id
    }

    /// Start a run of `routine`, not admitted yet.
    pub fn start(&self, routine: Uuid) -> Uuid {
        let run_id = rox_uuid::generate_uuid_v7();
        self.start_as(routine, run_id);
        run_id
    }

    pub fn start_as(&self, routine: Uuid, run_id: Uuid) {
        let routines = self.routines.lock().unwrap();
        let found = routines.iter().find(|found| found.id == routine).unwrap();
        let run = AskingRun {
            run_id,
            owner: owner(),
            bot_id: found.bot.bot_id,
            priority: found.bot.priority,
            reserved_micros: None,
            others: Vec::new(),
            run_browsers_micros: 0,
        };
        self.runs.lock().unwrap().push((routine, run));
    }

    /// Announce a browser of `bot`, not admitted yet.
    pub fn browser(&self, bot: BotId) -> Uuid {
        let id = rox_uuid::generate_uuid_v7();
        self.browsers.lock().unwrap().push(AskingRun {
            run_id: id,
            owner: owner(),
            bot_id: bot,
            priority: RoutinePriority::Important,
            reserved_micros: None,
            others: Vec::new(),
            run_browsers_micros: 0,
        });
        id
    }

    /// What is set aside for everything but `asking`.
    fn others(&self, asking: Uuid) -> Vec<AdmittedRun> {
        let runs = self.runs.lock().unwrap();
        let browsers = self.browsers.lock().unwrap();
        runs.iter()
            .map(|(_, run)| run)
            .chain(browsers.iter())
            .filter(|other| other.run_id != asking)
            .filter_map(|other| {
                Some(AdmittedRun {
                    run_id: other.run_id,
                    bot_id: other.bot_id,
                    reserved_micros: other.reserved_micros?,
                })
            })
            .collect()
    }

    pub fn spend(&self, bot: BotId, micros: i64) {
        self.bot_spend.lock().unwrap().push((bot.as_uuid(), micros));
    }

    pub fn spend_in_run(&self, bot: BotId, run: Uuid, micros: i64) {
        self.run_spend
            .lock()
            .unwrap()
            .push((run, bot.as_uuid(), micros));
    }

    pub fn reasons(&self, routine: Uuid) -> Vec<BlockReason> {
        let routines = self.routines.lock().unwrap();
        let found = routines.iter().find(|found| found.id == routine);
        found.unwrap().bot.block_reasons.clone()
    }

    pub fn reserved_for(&self, run: Uuid) -> Option<i64> {
        let runs = self.runs.lock().unwrap();
        let found = runs.iter().find(|(_, found)| found.run_id == run);
        found.unwrap().1.reserved_micros
    }

    fn read(&self) -> Result<(), BotLimitError> {
        if self.unreadable.load(Ordering::SeqCst) {
            return Err(BotLimitError::Internal(
                rootcause::report!("database down").into_dynamic(),
            ));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl BotLimitStore for World {
    async fn sizes(&self, _: &RoxUserIdStr<'static>) -> Result<LimitSizes, BotLimitError> {
        self.read()?;
        Ok(*self.sizes.lock().unwrap())
    }

    async fn caps(&self, _: &RoxUserIdStr<'static>) -> Result<Vec<(Uuid, BotCaps)>, BotLimitError> {
        Ok(self.caps.lock().unwrap().clone())
    }

    async fn spent_by_bot(
        &self,
        _: &RoxUserIdStr<'static>,
        _: DateTime<Utc>,
    ) -> Result<Vec<(Option<Uuid>, i64)>, BotLimitError> {
        self.read()?;
        let bots = self.bot_spend.lock().unwrap();
        let runs = self.run_spend.lock().unwrap();
        let bots = bots.iter().map(|(bot, micros)| (Some(*bot), *micros));
        let runs = runs.iter().map(|(_, bot, micros)| (Some(*bot), *micros));
        Ok(bots.chain(runs).collect())
    }

    async fn spent_by_runs(&self, runs: &[Uuid]) -> Result<Vec<(Uuid, i64)>, BotLimitError> {
        self.read()?;
        let spend = self.run_spend.lock().unwrap();
        let asked = spend.iter().filter(|(run, ..)| runs.contains(run));
        Ok(asked.map(|(run, _, micros)| (*run, *micros)).collect())
    }

    async fn set_caps(
        &self,
        _: &RoxUserIdStr<'static>,
        bot_id: Uuid,
        change: BotCapsChange,
    ) -> Result<bool, BotLimitError> {
        let mut caps = self.caps.lock().unwrap();
        let Some((_, caps)) = caps.iter_mut().find(|(bot, _)| *bot == bot_id) else {
            return Ok(false);
        };
        if let Some(daily) = change.daily_cap_micros {
            caps.daily_micros = daily;
        }
        Ok(true)
    }

    async fn claim_notice(
        &self,
        _: &RoxUserIdStr<'static>,
        day: NaiveDate,
        notice: LimitNotice,
    ) -> Result<bool, BotLimitError> {
        let mut claimed = self.claimed.lock().unwrap();
        let new = !claimed.contains(&(day, notice));
        if new {
            claimed.push((day, notice));
        }
        Ok(new)
    }

    async fn release_notice(
        &self,
        _: &RoxUserIdStr<'static>,
        day: NaiveDate,
        notice: LimitNotice,
    ) -> Result<(), BotLimitError> {
        let mut claimed = self.claimed.lock().unwrap();
        claimed.retain(|kept| *kept != (day, notice));
        Ok(())
    }
}

/// Records runs as the store does.
#[async_trait::async_trait]
impl RunLog for World {
    async fn begin(&self, run: NewRun) -> Result<BeginRun> {
        self.start_as(run.action_id, run.run_id);
        Ok(BeginRun::Started)
    }

    async fn postpone(&self, run_id: Uuid, _: DateTime<Utc>) -> Result<()> {
        self.runs
            .lock()
            .unwrap()
            .retain(|(_, run)| run.run_id != run_id);
        self.postponed.lock().unwrap().push(run_id);
        Ok(())
    }

    async fn finish(&self, run_id: Uuid, status: RunStatus, _: DateTime<Utc>) -> Result<bool> {
        let mut runs = self.runs.lock().unwrap();
        runs.retain(|(_, run)| run.run_id != run_id);
        self.ended.lock().unwrap().push(status);
        Ok(false)
    }

    async fn set_waiting(&self, _: Uuid, _: bool) -> Result<()> {
        Ok(())
    }

    async fn is_dry_run(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn is_bot_paused(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn record_external_action(
        &self,
        _: Uuid,
        _: &str,
        _: &str,
    ) -> Result<(), RecordActionError> {
        unimplemented!()
    }
}

struct Locked {
    world: Arc<World>,
    run: AskingRun,
}

impl World {
    fn locked(self: &Arc<Self>, run: AskingRun) -> Box<dyn LockedRun> {
        let run = AskingRun {
            others: self.others(run.run_id),
            ..run
        };
        Box::new(Locked {
            world: Arc::clone(self),
            run,
        })
    }
}

#[async_trait::async_trait]
impl LockedRun for Locked {
    fn run(&self) -> &AskingRun {
        &self.run
    }

    async fn admit(self: Box<Self>, micros: i64) -> Result<()> {
        let mut runs = self.world.runs.lock().unwrap();
        let mut browsers = self.world.browsers.lock().unwrap();
        let admitted = runs
            .iter_mut()
            .map(|(_, run)| run)
            .chain(browsers.iter_mut())
            .find(|run| run.run_id == self.run.run_id);
        admitted.unwrap().reserved_micros = Some(micros);
        Ok(())
    }
}

#[async_trait::async_trait]
impl BotRunLedger for Arc<World> {
    async fn lock(&self, routine: Uuid) -> Result<Option<Box<dyn LockedRun>>> {
        let asking = {
            let runs = self.runs.lock().unwrap();
            let found = runs.iter().find(|(of, _)| *of == routine);
            found.map(|(_, run)| run.clone())
        };
        Ok(asking.map(|run| self.locked(run)))
    }

    async fn lock_browser(&self, browser: Uuid) -> Result<Option<Box<dyn LockedRun>>> {
        let asking = {
            let browsers = self.browsers.lock().unwrap();
            let found = browsers.iter().find(|found| found.run_id == browser);
            found.cloned()
        };
        Ok(asking.map(|run| self.locked(run)))
    }

    async fn reserved(&self, run: Uuid) -> Result<Option<i64>> {
        self.read()?;
        let runs = self.runs.lock().unwrap();
        let found = runs.iter().find(|(_, found)| found.run_id == run);
        Ok(found.and_then(|(_, run)| run.reserved_micros))
    }

    async fn bot_routine(&self, id: Uuid) -> Result<Option<(RoxUserIdStr<'static>, BotRoutine)>> {
        let routines = self.routines.lock().unwrap();
        let found = routines.iter().find(|routine| routine.id == id);
        Ok(found.map(|routine| (owner(), routine.bot.clone())))
    }

    async fn routines(&self, _: &RoxUserIdStr<'static>) -> Result<Vec<LimitedRoutine>> {
        Ok(self.routines.lock().unwrap().clone())
    }

    async fn completed_runs(
        &self,
        _: &RoxUserIdStr<'static>,
        _: Uuid,
        _: u16,
    ) -> Result<Vec<Uuid>> {
        Ok(Vec::new())
    }

    async fn owners(&self, _: bool) -> Result<Vec<RoxUserIdStr<'static>>> {
        Ok(vec![owner()])
    }
}

impl World {
    fn in_scope(&self, scope: &BlockScope, change: impl Fn(&mut Vec<BlockReason>)) -> Vec<Uuid> {
        let mut routines = self.routines.lock().unwrap();
        let in_scope = routines.iter_mut().filter(|routine| match scope {
            BlockScope::Routine(id) => routine.id == *id,
            BlockScope::Bot { bot_id, .. } => routine.bot.bot_id == *bot_id,
            BlockScope::Owner { priority, .. } => {
                priority.is_none_or(|priority| routine.bot.priority == priority)
            }
        });
        in_scope
            .map(|routine| {
                change(&mut routine.bot.block_reasons);
                routine.id
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl BotRoutineRepo for World {
    async fn add_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        Ok(self.in_scope(scope, |reasons| {
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }))
    }

    async fn clear_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        Ok(self.in_scope(scope, |reasons| reasons.retain(|kept| *kept != reason)))
    }

    async fn set_preferences(&self, _: Uuid, _: RoutinePreferences) -> Result<bool> {
        unimplemented!()
    }

    async fn routines_of_bot(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<Vec<Uuid>> {
        unimplemented!()
    }
}

#[async_trait::async_trait]
impl BotLimitNotices for World {
    async fn send(
        &self,
        _: &RoxUserIdStr<'static>,
        notice: LimitNotice,
        _: &LimitDay,
        stopped: &[LimitedRoutine],
    ) -> Result<()> {
        anyhow::ensure!(!self.notices_down.load(Ordering::SeqCst), "queue down");
        let names: Vec<_> = stopped.iter().map(|routine| routine.name.clone()).collect();
        let kind: &str = notice.into();
        let message = format!("{kind}: {}", names.join(", "));
        self.told.lock().unwrap().push(message);
        Ok(())
    }
}

/// A paid routine of the owner's that belongs to no bot, due now.
pub fn unbound(id: Uuid) -> ScheduledAction {
    ScheduledAction {
        id: Some(id),
        owner: model_owner::Owner::User(owner()),
        name: "routine".into(),
        trigger: serde_json::from_value(
            json!({"type": "cron", "schedule": "0 0 * * * *", "timezone": "UTC"}),
        )
        .unwrap(),
        kind: crate::models::ActionKind::Agent,
        task: json!({"steps": [{
            "type": "agent",
            "agent": {"bot_id": Uuid::from_u128(8)},
            "instructions": "Summarize",
        }]}),
        enabled: true,
        next_run_at: Some(Utc::now()),
        claimed: None,
        configuration_revision: crate::event_runs::ConfigurationRevision::INITIAL,
        event_activated_at: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
        run_visibility: crate::models::RunVisibility::Unlisted,
        template_id: None,
        appearance: entity_kind::EntityAppearance::default(),
        suggestion_id: None,
        description: String::new(),
        sub_routine: None,
        bot: None,
    }
}

/// `routine` as the executor holds it.
pub fn action_of(world: &World, routine: Uuid) -> ScheduledAction {
    let routines = world.routines.lock().unwrap();
    let found = routines.iter().find(|found| found.id == routine).unwrap();
    ScheduledAction {
        bot: Some(found.bot.clone()),
        ..unbound(routine)
    }
}
