use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::block_reasons::{BlockReason, RoutinePriority};
use crate::bot_limits::fakes::{DOLLAR, World, owner};

const ZONE: &str = "America/New_York";

/// 10:00 in New York on a Tuesday.
fn morning() -> DateTime<Utc> {
    "2026-09-22T14:00:00Z".parse().unwrap()
}

/// One bot's initiative, and what it wrote and posted.
struct Bots {
    world: Arc<World>,
    bot: BotId,
    enabled: AtomicBool,
    paused: AtomicBool,
    last_day: Mutex<Option<NaiveDate>>,
    last_proposal: Mutex<Option<String>>,
    /// What the writer proposes.
    proposes: Mutex<Option<String>>,
    /// Runs between the writer's two steps.
    between: Mutex<Option<Box<dyn Fn(&Bots) + Send>>>,
    looks: Mutex<usize>,
    /// Whether the writer got to its last step.
    finished: AtomicBool,
    posted: Mutex<Vec<String>>,
}

fn bots() -> Arc<Bots> {
    let world = Arc::new(World::default());
    Arc::new(Bots {
        bot: world.bot(),
        world,
        enabled: AtomicBool::new(true),
        paused: AtomicBool::new(false),
        last_day: Mutex::default(),
        last_proposal: Mutex::default(),
        proposes: Mutex::new(Some("1. Answer Ada about the contract.".into())),
        between: Mutex::default(),
        looks: Mutex::default(),
        finished: AtomicBool::new(false),
        posted: Mutex::default(),
    })
}

impl Bots {
    fn initiatives(self: &Arc<Self>) -> Initiatives {
        Initiatives::new(
            Arc::clone(self) as _,
            self.world.keeper(),
            Arc::clone(self) as _,
            Arc::clone(self) as _,
            Arc::clone(self) as _,
        )
    }

    async fn look(self: &Arc<Self>, now: DateTime<Utc>) {
        self.initiatives().run_due(now).await.unwrap();
    }

    fn looks(&self) -> usize {
        *self.looks.lock().unwrap()
    }

    fn posted(&self) -> Vec<String> {
        self.posted.lock().unwrap().clone()
    }

    fn view(&self) -> Initiative {
        Initiative {
            enabled: self.enabled.load(Ordering::SeqCst),
            last_day: *self.last_day.lock().unwrap(),
            last_proposed_at: None,
        }
    }
}

#[async_trait::async_trait]
impl InitiativeStore for Bots {
    async fn get(&self, _: &RoxUserIdStr<'static>, bot: BotId) -> Result<Option<Initiative>> {
        Ok((bot == self.bot).then(|| self.view()))
    }

    async fn set_enabled(
        &self,
        _: &RoxUserIdStr<'static>,
        bot: BotId,
        enabled: bool,
    ) -> Result<Option<Initiative>> {
        if bot != self.bot {
            return Ok(None);
        }
        self.enabled.store(enabled, Ordering::SeqCst);
        Ok(Some(self.view()))
    }

    async fn enabled(&self) -> Result<Vec<InitiativeBot>> {
        if !self.is_on(self.bot).await? {
            return Ok(Vec::new());
        }
        Ok(vec![InitiativeBot {
            bot_id: self.bot,
            owner: owner(),
            name: "Ada".into(),
            instructions: String::new(),
            last_day: *self.last_day.lock().unwrap(),
            last_proposal: self.last_proposal.lock().unwrap().clone(),
        }])
    }

    async fn take_day(&self, _: BotId, day: NaiveDate) -> Result<bool> {
        let mut last = self.last_day.lock().unwrap();
        let new = last.is_none_or(|last| last < day);
        if new {
            *last = Some(day);
        }
        Ok(new)
    }

    async fn is_on(&self, _: BotId) -> Result<bool> {
        Ok(self.enabled.load(Ordering::SeqCst) && !self.paused.load(Ordering::SeqCst))
    }

    async fn proposed(&self, _: BotId, proposal: &str, _: DateTime<Utc>) -> Result<()> {
        *self.last_proposal.lock().unwrap() = Some(proposal.to_owned());
        Ok(())
    }
}

#[async_trait::async_trait]
impl ProposalWriter for Bots {
    async fn write(&self, _: &InitiativeBot, run: &InitiativeRun) -> Result<Option<String>> {
        *self.looks.lock().unwrap() += 1;
        run.goes_on().await?;
        if let Some(happens) = &*self.between.lock().unwrap() {
            happens(self);
        }
        run.goes_on().await?;
        self.finished.store(true, Ordering::SeqCst);
        Ok(self.proposes.lock().unwrap().clone())
    }
}

#[async_trait::async_trait]
impl BotChats for Bots {
    async fn post(&self, bot: &InitiativeBot, text: &str) -> Result<()> {
        assert_eq!((bot.bot_id, &bot.owner), (self.bot, &owner()));
        self.posted.lock().unwrap().push(text.to_owned());
        Ok(())
    }
}

#[async_trait::async_trait]
impl OwnerZones for Bots {
    async fn time_zone(&self, _: &RoxUserIdStr<'static>) -> Option<String> {
        Some(ZONE.to_owned())
    }
}

#[tokio::test]
async fn proposals_arrive_in_the_bots_chat_once_each_working_morning() {
    let bots = bots();
    bots.look(morning()).await;
    assert_eq!(bots.posted(), ["1. Answer Ada about the contract."]);
    assert_eq!(
        bots.last_proposal.lock().unwrap().as_deref(),
        Some("1. Answer Ada about the contract.")
    );

    bots.look(morning() + chrono::Duration::hours(1)).await;
    assert_eq!(bots.looks(), 1, "once a day");
    bots.look(morning() + chrono::Duration::days(1)).await;
    assert_eq!(bots.looks(), 2);
}

#[tokio::test]
async fn it_looks_only_on_the_owners_working_mornings() {
    let bots = bots();
    for (when, now) in [
        // 07:00 and 12:00 in New York, whatever the hour in UTC.
        ("before the morning", "2026-09-22T11:00:00Z"),
        ("after it", "2026-09-22T16:00:00Z"),
        ("on a Saturday", "2026-09-26T14:00:00Z"),
        ("on a Sunday", "2026-09-27T14:00:00Z"),
    ] {
        bots.look(now.parse().unwrap()).await;
        assert_eq!(bots.looks(), 0, "{when}");
    }
}

#[tokio::test]
async fn nothing_to_propose_posts_nothing() {
    let bots = bots();
    for nothing in [None, Some("  \n".to_owned())] {
        *bots.proposes.lock().unwrap() = nothing;
        *bots.last_day.lock().unwrap() = None;
        bots.look(morning()).await;
    }
    assert_eq!(bots.looks(), 2);
    assert!(bots.posted().is_empty());
}

#[tokio::test]
async fn only_a_person_turns_it_on() {
    let bots = bots();
    bots.enabled.store(false, Ordering::SeqCst);
    let settings = InitiativeSettings::new(Arc::clone(&bots) as _);
    let error = settings
        .set(Requester::Program, &owner(), bots.bot, true)
        .await
        .unwrap_err();
    assert_eq!(error.downcast_ref(), Some(&InitiativeError::OnlyOwner));
    assert!(!settings.get(&owner(), bots.bot).await.unwrap().enabled);
    bots.look(morning()).await;
    assert_eq!(bots.looks(), 0);

    let on = settings
        .set(Requester::Person, &owner(), bots.bot, true)
        .await
        .unwrap();
    assert!(on.enabled);
    // A program may still stop it.
    let off = settings
        .set(Requester::Program, &owner(), bots.bot, false)
        .await
        .unwrap();
    assert!(!off.enabled);

    let unknown = settings
        .set(
            Requester::Person,
            &owner(),
            BotId::new_from_uuid(rox_uuid::Uuid::nil()),
            true,
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.downcast_ref(), Some(&InitiativeError::UnknownBot));
}

#[tokio::test]
async fn at_the_warning_it_stops_and_important_automations_go_on() {
    let bots = bots();
    let important = bots
        .world
        .routine("Digest", bots.bot, RoutinePriority::Important);
    // 80% of the default 50 dollars.
    bots.world.spend(bots.bot, 40 * DOLLAR);
    bots.look(morning()).await;
    assert_eq!(bots.looks(), 0);
    assert_eq!(*bots.last_day.lock().unwrap(), None, "the day isn't taken");

    bots.world.keeper().review(&owner()).await.unwrap();
    assert!(
        !bots
            .world
            .reasons(important)
            .contains(&BlockReason::DailyLimit)
    );
}

#[tokio::test]
async fn one_in_progress_ends_at_its_next_step() {
    // An automation's run in progress goes on past the warning; this doesn't.
    // Another bot's spend, so only the owner's limit can stop this one.
    let to_the_warning: fn(&Bots) = |bots| {
        let other = bots.world.bot();
        bots.world.spend(other, 40 * DOLLAR);
    };
    // The most one run may spend without a cap of the bot's own.
    let its_cap: fn(&Bots) = |bots| bots.world.spend(bots.bot, 5 * DOLLAR);
    let turned_off: fn(&Bots) = |bots| bots.enabled.store(false, Ordering::SeqCst);
    let paused: fn(&Bots) = |bots| bots.paused.store(true, Ordering::SeqCst);
    for (what, happens) in [
        ("the limit's warning", to_the_warning),
        ("its cap", its_cap),
        ("turned off", turned_off),
        ("the bot is paused", paused),
    ] {
        let bots = bots();
        *bots.between.lock().unwrap() = Some(Box::new(happens));
        bots.look(morning()).await;
        assert_eq!(bots.looks(), 1, "{what}");
        assert!(!bots.finished.load(Ordering::SeqCst), "{what}");
        assert!(bots.posted().is_empty(), "{what}");
    }
}

#[tokio::test]
async fn a_limit_that_cannot_be_read_refuses() {
    let bots = bots();
    bots.world.unreadable.store(true, Ordering::SeqCst);
    bots.look(morning()).await;
    assert_eq!(bots.looks(), 0);
}
