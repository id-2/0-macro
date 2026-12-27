use std::sync::Mutex;
use std::sync::atomic::Ordering;

use ai_admission::bot_limit::BotLimitReached;
use futures::future::BoxFuture;

use super::fakes::*;
use super::*;
use crate::models::{ActionPolicyError, ScheduledAction};
use crate::sponsorship::{
    ConfirmSponsorshipRequest, DisabledSponsorshipGate, RevokeSponsorshipRequest,
    ScheduledSponsorshipGate, SponsorshipDenied, SponsorshipGrant, SponsorshipPauseReason,
    SponsorshipStatus, SponsorshipView,
};

fn reached(error: &anyhow::Error) -> Option<BotLimitReached> {
    error.downcast_ref().copied()
}

fn is_unavailable(error: &anyhow::Error) -> bool {
    matches!(error.downcast_ref(), Some(AiAdmissionError::Unavailable))
}

/// Refuses every run it is asked about, and counts them.
#[derive(Default)]
struct NoConsent {
    asked: Mutex<Vec<&'static str>>,
}

impl NoConsent {
    fn refuse<T>(&self, call: &'static str) -> Result<T> {
        self.asked.lock().unwrap().push(call);
        Err(SponsorshipDenied::from(SponsorshipPauseReason::MissingConsent).into())
    }
}

impl ScheduledSponsorshipGate for NoConsent {
    fn authorize_queue_start<'a>(
        &'a self,
        _: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { self.refuse("queue_start") })
    }

    fn authorize_queued_action_id(
        &self,
        _: Uuid,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { self.refuse("queued") })
    }

    fn authorize_spending(
        &self,
        _: Uuid,
        _: Option<u16>,
    ) -> BoxFuture<'_, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { self.refuse("spending") })
    }

    fn authorize_paid_send<'a>(
        &'a self,
        _: &'a ScheduledAction,
        _: Option<&'a SponsorshipGrant>,
    ) -> BoxFuture<'a, Result<Option<SponsorshipGrant>>> {
        Box::pin(async { self.refuse("paid_send") })
    }

    fn view_sponsorship<'a>(
        &'a self,
        action: &'a ScheduledAction,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        DisabledSponsorshipGate.view_sponsorship(action)
    }

    fn confirm_sponsorship<'a>(
        &'a self,
        _: &'a ScheduledAction,
        _: &'a RoxUserIdStr<'static>,
        _: ConfirmSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async { self.refuse("confirm") })
    }

    fn revoke_sponsorship<'a>(
        &'a self,
        _: &'a ScheduledAction,
        _: &'a RoxUserIdStr<'static>,
        _: RevokeSponsorshipRequest,
    ) -> BoxFuture<'a, Result<SponsorshipView>> {
        Box::pin(async { self.refuse("revoke") })
    }

    fn handle_scope_change<'a>(&'a self, _: &'a ScheduledAction) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { self.refuse("scope_change") })
    }
}

#[tokio::test]
async fn a_bots_run_needs_no_consent_and_every_other_paid_run_does() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Normal);
    let run = world.start(routine);
    let consent = Arc::new(NoConsent::default());
    let gate = BotLimitGate::new(Arc::clone(&consent) as _, world.keeper());
    let action = action_of(&world, routine);

    assert!(gate.authorize_queue_start(&action).await.unwrap().is_none());
    assert!(
        gate.authorize_queued_action_id(routine)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(world.reserved_for(run), None, "asking sets nothing aside");
    assert!(
        gate.authorize_spending(routine, Some(0))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        world.reserved_for(run),
        Some(5 * DOLLAR),
        "code that turns out to spend is held to the limit"
    );
    assert!(
        gate.authorize_paid_send(&action, None)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(world.reserved_for(run), Some(5 * DOLLAR));
    gate.handle_scope_change(&action).await.unwrap();
    let view = gate.view_sponsorship(&action).await.unwrap();
    assert_eq!(view.status, SponsorshipStatus::NotRequired);
    assert_eq!(view.enabled, action.enabled);
    let revoked = gate
        .revoke_sponsorship(&action, &owner(), RevokeSponsorshipRequest::default())
        .await;
    assert!(matches!(
        revoked.unwrap_err().downcast_ref(),
        Some(ActionPolicyError::InvalidSponsorshipTerms(_))
    ));
    assert!(consent.asked.lock().unwrap().is_empty());

    let other = unbound(Uuid::from_u128(9));
    for refused in [
        gate.authorize_queue_start(&other).await,
        gate.authorize_queued_action_id(Uuid::from_u128(9)).await,
        gate.authorize_spending(Uuid::from_u128(9), Some(0)).await,
        gate.authorize_paid_send(&other, None).await,
    ] {
        assert!(refused.unwrap_err().is::<SponsorshipDenied>());
    }
    assert_eq!(
        *consent.asked.lock().unwrap(),
        ["queue_start", "queued", "spending", "paid_send"]
    );
}

#[tokio::test]
async fn a_bots_run_is_refused_while_its_limit_cannot_be_read() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Important);
    let run = world.start(routine);
    let consent = Arc::new(NoConsent::default());
    let gate = BotLimitGate::new(Arc::clone(&consent) as _, world.keeper());
    let action = action_of(&world, routine);
    world.unreadable.store(true, Ordering::SeqCst);

    for refused in [
        gate.authorize_queue_start(&action).await,
        gate.authorize_queued_action_id(routine).await,
        gate.authorize_spending(routine, Some(0)).await,
        gate.authorize_paid_send(&action, None).await,
    ] {
        assert!(is_unavailable(&refused.unwrap_err()));
    }
    assert_eq!(world.reserved_for(run), None);

    // Nor without a run on record to set anything aside for.
    world.unreadable.store(false, Ordering::SeqCst);
    world.runs.lock().unwrap().clear();
    let refused = gate.authorize_paid_send(&action, None).await;
    assert!(is_unavailable(&refused.unwrap_err()));

    // Nor for a bot that is gone.
    world.start(routine);
    world.caps.lock().unwrap().clear();
    let refused = gate.authorize_paid_send(&action, None).await;
    assert!(is_unavailable(&refused.unwrap_err()));
}

#[tokio::test]
async fn runs_that_start_together_stay_within_the_limit() {
    let world = Arc::new(World::default());
    world.sizes.lock().unwrap().user = Some(12 * DOLLAR);
    let bot = world.bot();
    let keeper = world.keeper();
    let runs: Vec<_> = (0..4)
        .map(|n| {
            let routine = world.routine(&n.to_string(), bot, RoutinePriority::Important);
            (routine, world.start(routine))
        })
        .collect();

    let admitted =
        futures::future::join_all(runs.iter().map(|(routine, _)| keeper.admit(*routine))).await;

    let set_aside: Vec<_> = runs
        .iter()
        .map(|(_, run)| world.reserved_for(*run))
        .collect();
    assert_eq!(
        set_aside,
        [Some(5 * DOLLAR), Some(5 * DOLLAR), Some(2 * DOLLAR), None]
    );
    let refused = admitted[3].as_ref().unwrap_err();
    assert_eq!(reached(refused), Some(BotLimitReached::Reserved));

    // What a run spent is spent, not set aside as well.
    world.spend_in_run(bot, runs[0].1, 4 * DOLLAR);
    let refused = keeper.admit(runs[3].0).await.unwrap_err();
    assert_eq!(reached(&refused), Some(BotLimitReached::Reserved));
    // One that ended gives back what it didn't spend.
    world
        .runs
        .lock()
        .unwrap()
        .retain(|(_, run)| run.run_id != runs[0].1);
    keeper.admit(runs[3].0).await.unwrap();
    assert_eq!(world.reserved_for(runs[3].1), Some(DOLLAR));
}

#[tokio::test]
async fn an_admitted_run_goes_on_to_its_own_cap_whatever_the_limit_does() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Normal);
    let run = world.start(routine);
    let keeper = world.keeper();
    keeper.admit(routine).await.unwrap();

    world.spend(bot, 50 * DOLLAR);
    world.sizes.lock().unwrap().user = Some(0);
    world.spend_in_run(bot, run, 5 * DOLLAR - 1);
    keeper.admit(routine).await.unwrap();

    world.spend_in_run(bot, run, 1);
    let halted = keeper.admit(routine).await.unwrap_err();
    assert!(matches!(
        halted.downcast_ref(),
        Some(RunHalted::SpendCapReached)
    ));
}

/// A browser and the runs of one owner share the day: what is set aside for
/// one is out of the other's reach.
#[tokio::test]
async fn a_browser_counts_toward_the_day_and_a_runs_browser_toward_its_run() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Normal);
    let keeper = world.keeper();
    world.sizes.lock().unwrap().user = Some(DOLLAR);
    let hour = DOLLAR / 10;

    let talk = world.browser(bot);
    assert_eq!(keeper.admit_browser(talk, None, hour).await.unwrap(), hour);
    let run = world.start(routine);
    keeper.admit(routine).await.unwrap();
    assert_eq!(world.reserved_for(run), Some(DOLLAR - hour));

    let refused = world.browser(bot);
    let error = keeper.admit_browser(refused, None, hour).await.unwrap_err();
    assert_eq!(reached(&error), Some(BotLimitReached::Reserved));

    // The run's own browser takes from what is the run's already, less what
    // the run's other browser may still use.
    let own = world.browser(bot);
    world.spend_in_run(bot, run, DOLLAR - hour - 12);
    let other_may_use = |micros| {
        let mut browsers = world.browsers.lock().unwrap();
        let asking = browsers.iter_mut().find(|browser| browser.run_id == own);
        asking.unwrap().run_browsers_micros = micros;
    };
    other_may_use(12);
    let error = keeper
        .admit_browser(own, Some(run), hour)
        .await
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref(),
        Some(RunHalted::SpendCapReached)
    ));
    other_may_use(7);
    assert_eq!(keeper.admit_browser(own, Some(run), hour).await.unwrap(), 5);
    world.spend_in_run(bot, run, 5);
    let error = keeper
        .admit_browser(own, Some(run), hour)
        .await
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref(),
        Some(RunHalted::SpendCapReached)
    ));

    world.unreadable.store(true, Ordering::SeqCst);
    let error = keeper.admit_browser(refused, None, hour).await.unwrap_err();
    assert!(is_unavailable(&error));
}

#[tokio::test]
async fn ordinary_automations_stop_at_the_warning_and_all_at_the_limit() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let normal = world.routine("Digest", bot, RoutinePriority::Normal);
    let important = world.routine("Standup", bot, RoutinePriority::Important);
    let keeper = world.keeper();
    let check = async |routine| {
        let (owner, bot) = keeper.bot_routine(routine).await.unwrap().unwrap();
        keeper.check(&owner, &bot).await
    };

    world.spend(bot, 40 * DOLLAR - 1);
    check(normal).await.unwrap();
    assert!(world.told.lock().unwrap().is_empty());

    world.spend(bot, 1);
    let refused = check(normal).await.unwrap_err();
    assert_eq!(reached(&refused), Some(BotLimitReached::DailyLimit));
    check(important).await.unwrap();
    assert_eq!(world.reasons(normal), [BlockReason::DailyLimit]);
    assert_eq!(world.reasons(important), []);

    world.spend(bot, 10 * DOLLAR);
    let refused = check(important).await.unwrap_err();
    assert_eq!(reached(&refused), Some(BotLimitReached::DailyLimit));
    assert_eq!(world.reasons(important), [BlockReason::DailyLimit]);
    keeper.review(&owner()).await.unwrap();
    assert_eq!(
        *world.told.lock().unwrap(),
        ["warning: Digest", "spent: Digest, Standup"],
        "each told once"
    );
}

#[tokio::test]
async fn a_new_day_or_a_higher_limit_lifts_only_the_limits_own_stop() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let normal = world.routine("Digest", bot, RoutinePriority::Normal);
    let failing = world.routine("Broken", bot, RoutinePriority::Important);
    let keeper = world.keeper();
    world
        .add_reason(&BlockScope::Routine(failing), BlockReason::Failures)
        .await
        .unwrap();
    world.spend(bot, 50 * DOLLAR);
    keeper.review(&owner()).await.unwrap();
    assert_eq!(
        world.reasons(failing),
        [BlockReason::Failures, BlockReason::DailyLimit]
    );

    // Between the warning and the limit now: only the important one resumes.
    world.sizes.lock().unwrap().user = Some(60 * DOLLAR);
    keeper.review_owners(false).await.unwrap();
    assert_eq!(world.reasons(normal), [BlockReason::DailyLimit]);
    assert_eq!(world.reasons(failing), [BlockReason::Failures]);

    // A day begins with nothing spent.
    world.bot_spend.lock().unwrap().clear();
    keeper.review_owners(true).await.unwrap();
    assert_eq!(world.reasons(normal), []);
    assert_eq!(world.reasons(failing), [BlockReason::Failures]);

    // Set below what is spent: stopped at once.
    world.spend(bot, 5 * DOLLAR);
    world.sizes.lock().unwrap().user = Some(4 * DOLLAR);
    keeper.review_owners(false).await.unwrap();
    assert_eq!(world.reasons(normal), [BlockReason::DailyLimit]);
}

#[tokio::test]
async fn a_spent_cap_stops_only_its_bot() {
    let world = Arc::new(World::default());
    let (capped, free) = (world.bot(), world.bot());
    let stopped = world.routine("Digest", capped, RoutinePriority::Important);
    let runs = world.routine("Standup", free, RoutinePriority::Normal);
    let keeper = world.keeper();
    world.spend(capped, 3 * DOLLAR);

    let cap = |micros| BotCapsChange {
        daily_cap_micros: Some(micros),
        run_cap_micros: None,
    };
    keeper
        .set_caps(&owner(), capped, cap(Some(3 * DOLLAR)))
        .await
        .unwrap();
    assert_eq!(world.reasons(stopped), [BlockReason::BotCap]);
    assert_eq!(world.reasons(runs), []);
    world.start(stopped);
    let refused = keeper.admit(stopped).await.unwrap_err();
    assert_eq!(reached(&refused), Some(BotLimitReached::BotCap));
    world.start(runs);
    keeper.admit(runs).await.unwrap();

    keeper.set_caps(&owner(), capped, cap(None)).await.unwrap();
    assert_eq!(world.reasons(stopped), []);
    let unknown = BotId::new_from_uuid(Uuid::from_u128(77));
    let refused = keeper.set_caps(&owner(), unknown, cap(None)).await;
    assert!(matches!(
        refused.unwrap_err().downcast_ref(),
        Some(BotLimitError::UnknownBot)
    ));
}

#[tokio::test]
async fn a_message_that_could_not_be_sent_is_sent_later() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    world.routine("Digest", bot, RoutinePriority::Normal);
    let keeper = world.keeper();
    world.spend(bot, 45 * DOLLAR);

    world.notices_down.store(true, Ordering::SeqCst);
    keeper.review(&owner()).await.unwrap();
    assert!(world.told.lock().unwrap().is_empty());
    world.notices_down.store(false, Ordering::SeqCst);
    keeper.review(&owner()).await.unwrap();
    keeper.review(&owner()).await.unwrap();
    assert_eq!(*world.told.lock().unwrap(), ["warning: Digest"]);
}
