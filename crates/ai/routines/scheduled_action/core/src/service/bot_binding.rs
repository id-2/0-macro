//! Routines of personal bots: which bot a saved routine belongs to, and what a
//! program may do to it.
//!
//! A program prepares a personal bot's routine and may switch it off. Its
//! owner switches it on, changes its priority and resumes it after failures.
//! A program that acts for a personal bot is held to the same for every
//! routine of the owner, or the bot could act through one that isn't its own.

use super::*;
use crate::block_reasons::{
    BlockReason, BlockScope, BotRoutine, BotRoutineRepo, OwnerDecision, PersonalBots,
    RoutinePreferences,
};
use bot_id::BotId;

/// What a run of a personal bot's routine may spend, which switching the
/// routine on agrees to pay.
pub const DEFAULT_RUN_CAP_MICRO_USD: i64 = 5_000_000;

/// Finds personal bots and keeps their routines' bot side.
#[derive(Clone)]
pub(super) struct BotStores {
    pub(super) personal: Arc<dyn PersonalBots>,
    pub(super) routines: Arc<dyn BotRoutineRepo>,
}

/// Who asks for a write, once the agent behind the request is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Actor {
    /// The owner in the app.
    Person,
    /// A program: an agent's or routine's run, or an internal caller.
    Program,
    /// A program that acts for one of the owner's personal bots.
    PersonalBot,
}

impl Actor {
    pub(super) fn is_person(self) -> bool {
        self == Self::Person
    }
}

/// A change a write makes to a stored routine.
#[derive(Debug, Clone, Copy)]
pub(super) struct RoutineChange {
    /// Its task or trigger changes.
    pub(super) work: bool,
    /// It goes from off to on.
    pub(super) enables: bool,
}

/// Every refusal of a program ends here, so what it asked for can be kept as a
/// proposal for the owner instead.
pub(super) fn needs_owner(decision: OwnerDecision) -> anyhow::Error {
    ActionPolicyError::NeedsOwner(decision).into()
}

/// The bot side of a routine `actor` creates, and whether it is saved on.
/// `bot` is the personal bot its task runs, if any.
pub(super) fn new_binding(
    actor: Actor,
    bot: Option<BotId>,
    enabled: bool,
) -> Result<(Option<BotRoutine>, bool)> {
    let Some(bot) = bot else {
        if actor == Actor::PersonalBot {
            return Err(needs_owner(OwnerDecision::CreateRoutine));
        }
        return Ok((None, enabled));
    };
    let mut binding = BotRoutine::new(bot);

    if actor.is_person() {
        return Ok((Some(binding), enabled));
    }
    // A program's draft: its owner tries it out and switches it on.
    binding.block_reasons = vec![BlockReason::AwaitingDryRun];
    Ok((Some(binding), false))
}

/// The bot side of a stored routine after `actor`'s `change`; `bot` is the
/// personal bot its task runs once changed.
pub(super) fn changed_binding(
    actor: Actor,
    stored: Option<BotRoutine>,
    bot: Option<BotId>,
    change: RoutineChange,
) -> Result<Option<BotRoutine>> {
    let mut binding = stored.or_else(|| bot.map(BotRoutine::new));
    if actor.is_person() {
        return Ok(binding);
    }
    let guarded = binding.is_some() || actor == Actor::PersonalBot;

    if guarded && change.enables {
        return Err(needs_owner(OwnerDecision::EnableRoutine));
    }
    if change.work {
        match &mut binding {
            // What the owner tried out is no longer what it does.
            Some(binding) if !binding.is_blocked_by(BlockReason::AwaitingDryRun) => {
                binding.block_reasons.push(BlockReason::AwaitingDryRun);
            }
            Some(_) => {}
            None if guarded => return Err(needs_owner(OwnerDecision::ChangeRoutine)),
            None => {}
        }
    }
    Ok(binding)
}

/// The agents a task's steps run, its sub-routines' included, and whether any
/// of its steps is code or a model prompted directly.
struct TaskAgents {
    bots: Vec<BotId>,
    other_work: bool,
}

impl TaskAgents {
    fn of(task: &serde_json::Value) -> Option<Self> {
        use routine_program::Step;

        let program = RoutineProgram::from_task(task).ok()?;
        let steps = program.steps.iter().chain(
            program
                .sub_routines
                .iter()
                .flat_map(|routine| &routine.steps),
        );
        let mut agents = Self {
            bots: Vec::new(),
            other_work: !program.sub_routines.is_empty(),
        };

        for step in steps {
            match step {
                Step::Agent(step) if step.agent.is_some() => agents.bots.extend(
                    step.agent
                        .as_ref()
                        .map(|agent| BotId::new_from_uuid(agent.bot_id)),
                ),
                Step::Agent(_) | Step::Code(_) => agents.other_work = true,
            }
        }
        Some(agents)
    }
}

impl<Rpo: ScheduledActionRepo, Exe, Grants, Targets, Github, Code, Upgrades, Rollout, Plans>
    ScheduledActionServiceImpl<Rpo, Exe, Grants, Targets, Github, Code, Upgrades, Rollout, Plans>
{
    /// Let routines belong to their owners' personal bots, found through
    /// `personal`, with their bot side kept in `routines`. Without it no agent
    /// is a personal bot.
    pub fn with_personal_bots(
        mut self,
        personal: Arc<dyn PersonalBots>,
        routines: Arc<dyn BotRoutineRepo>,
    ) -> Self {
        self.bots = Some(BotStores { personal, routines });
        self
    }

    /// Who is behind `caller`'s request about `owner`'s routines: the agent an
    /// internal service names, or the one its code-mode invocation runs.
    pub(super) async fn actor(
        &self,
        owner: &RoxUserIdStr<'static>,
        caller: RunCaller,
    ) -> Result<Actor> {
        if caller.requester == Requester::Person {
            return Ok(Actor::Person);
        }
        let Some(bots) = &self.bots else {
            return Ok(Actor::Program);
        };
        if let Some(agent) = caller.agent
            && bots.personal.is_personal(owner, agent).await?
        {
            return Ok(Actor::PersonalBot);
        }
        let session = match (&self.run_sessions, caller.correlation) {
            (Some(sessions), Some(correlation)) => sessions.session_of(correlation).await?,
            _ => None,
        };
        if let Some(session) = session
            && bots.personal.of_session(session).await?.is_some()
        {
            return Ok(Actor::PersonalBot);
        }
        Ok(Actor::Program)
    }

    /// Who is behind `caller`'s request to create a routine for `principal`.
    /// An owner that isn't a user has no personal bots.
    pub(super) async fn creator(
        &self,
        principal: &CreationPrincipal,
        caller: RunCaller,
    ) -> Result<Actor> {
        match principal.owner().as_user() {
            Some(owner) => self.actor(owner, caller).await,
            None if caller.requester == Requester::Person => Ok(Actor::Person),
            None => Ok(Actor::Program),
        }
    }

    /// The personal bot of `owner`'s that a routine with `task` belongs to.
    /// `stored` is the routine it replaces: one that belongs to a bot stays
    /// that bot's, and one that already mixed a personal bot with other steps
    /// stays as it was, without a bot.
    pub(super) async fn bot_of_task(
        &self,
        owner: &RoxUserIdStr<'static>,
        task: &serde_json::Value,
        stored: Option<&ScheduledAction>,
    ) -> Result<Option<BotId>> {
        let (Some(bots), Some(agents)) = (&self.bots, TaskAgents::of(task)) else {
            return Ok(None);
        };
        if let Some(bound) = stored.and_then(|action| action.bot.as_ref()) {
            if agents.bots.iter().any(|bot| *bot != bound.bot_id) {
                return Err(ActionPolicyError::BelongsToOtherBot.into());
            }
            if agents.other_work || agents.bots.is_empty() {
                return Err(ActionPolicyError::BotRoutineOnlyAsksBot.into());
            }
            return Ok(Some(bound.bot_id));
        }

        let mut personal = None;
        for bot in &agents.bots {
            if bots.personal.is_personal(owner, *bot).await? {
                personal = Some(*bot);
                break;
            }
        }
        let Some(personal) = personal else {
            return Ok(None);
        };
        if !agents.other_work && agents.bots.iter().all(|bot| *bot == personal) {
            return Ok(Some(personal));
        }
        let mixed_before = stored
            .and_then(|action| TaskAgents::of(&action.task))
            .is_some_and(|before| before.other_work && before.bots.contains(&personal));
        if mixed_before {
            return Ok(None);
        }
        Err(ActionPolicyError::BotRoutineOnlyAsksBot.into())
    }

    /// Record that the owner, switching `action` on, agrees to pay for its
    /// runs. When that can't be recorded it is switched off again and the
    /// error says why.
    pub(super) async fn consent_to_runs(&self, action: &ScheduledAction) -> Result<()> {
        let request = ConfirmSponsorshipRequest {
            ceiling_micro_usd: DEFAULT_RUN_CAP_MICRO_USD,
            ends_at: None,
        };
        let confirmed = self
            .sponsorship
            .confirm_sponsorship(action, action.owner_user()?, request)
            .await;

        if let Err(error) = confirmed {
            // The gate pauses a routine it finds no consent for.
            if let Err(paused) = self.sponsorship.authorize_queue_start(action).await
                && !paused.is::<SponsorshipDenied>()
            {
                tracing::warn!(error = ?paused, "could not pause a routine nobody agreed to pay for");
            }
            return Err(error);
        }
        Ok(())
    }

    /// Lift the stop repeated failures put on `action`, if it has a bot, and
    /// restart their count.
    pub(super) async fn forgive_failures(&self, action: &ScheduledAction) -> Result<()> {
        if let (Some(bots), Some(_), Some(id)) = (&self.bots, &action.bot, action.id) {
            bots.routines
                .clear_reason(&BlockScope::Routine(id), BlockReason::Failures)
                .await?;
        }
        Ok(())
    }

    /// Change the preferences of a bot's routine, for its owner alone.
    pub(super) async fn change_preferences(
        &self,
        action: ScheduledAction,
        preferences: RoutinePreferences,
        actor: Actor,
    ) -> Result<ScheduledAction> {
        let (Some(bots), Some(id)) = (&self.bots, action.id) else {
            return Err(ActionPolicyError::NotBotRoutine.into());
        };
        if !actor.is_person() {
            return Err(needs_owner(OwnerDecision::ChangePreferences));
        }
        if !bots.routines.set_preferences(id, preferences).await? {
            return Err(ActionPolicyError::NotBotRoutine.into());
        }
        self.repo
            .get_action(&id)
            .await?
            .ok_or_else(|| ActionPolicyError::NotFound.into())
    }
}
