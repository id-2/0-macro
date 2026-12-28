//! Routines of personal bots: which bot a saved routine belongs to, and what a
//! program may do to it.
//!
//! A bot's routine starts off, waiting to be tried out, whoever saves it, and
//! goes back to that when what it does changes. A program prepares it and may
//! switch it off. Its owner tries it out and switches it on, changes its
//! priority and resumes it after failures.
//! A program that acts for a personal bot is held to the same for every
//! routine of the owner, or the bot could act through one that isn't its own.
//!
//! What a run of a routine makes is part of that routine: its owner agreed to
//! it with its parent ([`Consent::WithParent`]), so it runs without a trial of
//! its own. It gets no further than its parent: each of its actions goes by
//! the bot's action modes and what the parent is allowed.

use super::*;
use crate::block_reasons::{
    BlockReason, BlockScope, BotRoutine, BotRoutineRepo, OwnerDecision, PersonalBots,
    RoutinePreferences,
};
use bot_id::BotId;

/// Finds personal bots and keeps their routines' bot side.
#[derive(Clone)]
pub(super) struct BotStores {
    pub(super) personal: Arc<dyn PersonalBots>,
    pub(super) routines: Arc<dyn BotRoutineRepo>,
}

impl BotStores {
    /// The first of `agents` that is `owner`'s personal bot.
    async fn personal_among(
        &self,
        owner: &RoxUserIdStr<'static>,
        agents: &[BotId],
    ) -> Result<Option<BotId>> {
        for agent in agents {
            if self.personal.is_personal(owner, *agent).await? {
                return Ok(Some(*agent));
            }
        }
        Ok(None)
    }
}

/// Who asks for a write, once the agent behind the request is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Actor {
    /// The owner in the app.
    Person,
    /// The owner's API key or another credential that names no program: the
    /// owner for any routine but one that runs a personal bot.
    Credential,
    /// A program: an agent's or routine's run, or an internal caller.
    Program,
    /// A program that acts for one of the owner's personal bots.
    PersonalBot,
    /// An account manager. It may do no more than a program, and nothing to a
    /// routine that writes as the owner except switch it off.
    AccountManager {
        /// Whether the request also acts for one of the owner's personal bots,
        /// which holds it to what such a bot may do.
        personal_bot: bool,
    },
}

impl Actor {
    pub(super) fn is_person(self) -> bool {
        self == Self::Person
    }

    pub(super) fn is_account_manager(self) -> bool {
        matches!(self, Self::AccountManager { .. })
    }

    /// Whether the request acts for one of the owner's personal bots.
    fn is_personal_bot(self) -> bool {
        matches!(
            self,
            Self::PersonalBot | Self::AccountManager { personal_bot: true }
        )
    }

    /// Whether a routine that runs no personal bot takes this for its owner.
    pub(super) fn speaks_for_owner(self) -> bool {
        matches!(self, Self::Person | Self::Credential)
    }

    fn without_bot(requester: Requester) -> Self {
        match requester {
            Requester::Person => Self::Person,
            Requester::Credential => Self::Credential,
            Requester::Program => Self::Program,
            Requester::AccountManager => Self::AccountManager {
                personal_bot: false,
            },
        }
    }

    fn with_bot(requester: Requester) -> Self {
        match requester {
            Requester::AccountManager => Self::AccountManager { personal_bot: true },
            Requester::Person | Requester::Credential | Requester::Program => Self::PersonalBot,
        }
    }
}

/// Where the owner agreed to what a saved routine does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Consent {
    /// Nowhere yet: a bot's routine starts off, waiting to be tried out.
    Needed,
    /// With the routine whose run makes this one its sub-routine.
    WithParent,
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
    consent: Consent,
) -> Result<(Option<BotRoutine>, bool)> {
    let Some(bot) = bot else {
        if actor.is_personal_bot() {
            return Err(needs_owner(OwnerDecision::CreateRoutine));
        }
        return Ok((None, enabled));
    };
    let mut binding = BotRoutine::new(bot);
    if consent == Consent::WithParent {
        return Ok((Some(binding), enabled));
    }
    // Its owner tries it out and then switches it on.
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
    consent: Consent,
) -> Result<Option<BotRoutine>> {
    let mut binding = stored.or_else(|| bot.map(BotRoutine::new));
    if consent == Consent::WithParent {
        return Ok(binding);
    }
    let person = actor.is_person();
    let guarded = !person && (binding.is_some() || actor.is_personal_bot());

    if guarded && change.enables {
        return Err(needs_owner(OwnerDecision::EnableRoutine));
    }
    let waits = |binding: &BotRoutine| binding.is_blocked_by(BlockReason::AwaitingDryRun);
    if change.enables && !change.work && binding.as_ref().is_some_and(waits) {
        return Err(ActionPolicyError::NotTriedOut.into());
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

/// Refuse a `task` for a personal bot that names a model, which would only be
/// ignored when it runs: a program should know. The app sends none, and what a
/// saved routine's own steps make for the bot goes on as before.
pub(super) fn refuse_model(actor: Actor, task: &serde_json::Value, consent: Consent) -> Result<()> {
    let of_saved_steps = consent == Consent::WithParent && !actor.is_personal_bot();
    if actor.is_person() || of_saved_steps {
        return Ok(());
    }
    if TaskAgents::of(task).is_some_and(|agents| agents.names_model) {
        return Err(ActionPolicyError::BotModelIsRoxs.into());
    }
    Ok(())
}

/// A preview can only use the bound bot's draft-only channel. Never
/// dispatch code, a direct model prompt, another bot or a child definition.
pub(super) fn check_trial_target(action: &ScheduledAction) -> Result<()> {
    let bot = action
        .bot
        .as_ref()
        .ok_or(ActionPolicyError::NotBotRoutine)?;
    let agents = TaskAgents::of(&action.task).ok_or(ActionPolicyError::BotRoutineOnlyAsksBot)?;
    if agents.other_work || agents.bots.as_slice() != [bot.bot_id] {
        return Err(ActionPolicyError::BotRoutineOnlyAsksBot.into());
    }
    Ok(())
}

/// The agents a task's steps run, its sub-routines' included, and whether any
/// of its steps is code or a model prompted directly.
struct TaskAgents {
    bots: Vec<BotId>,
    other_work: bool,
    /// Whether a step that runs an agent names a model for it.
    names_model: bool,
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
            names_model: false,
        };

        for step in steps {
            match step {
                Step::Agent(step) => match &step.agent {
                    Some(agent) => {
                        agents.bots.push(BotId::new_from_uuid(agent.bot_id));
                        agents.names_model |= step.model.is_some();
                    }
                    None => agents.other_work = true,
                },
                Step::Code(_) => agents.other_work = true,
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
            return Ok(Actor::without_bot(caller.requester));
        };
        if let Some(agent) = caller.agent
            && bots.personal.is_personal(owner, agent).await?
        {
            return Ok(Actor::with_bot(caller.requester));
        }
        let session = match (&self.run_sessions, caller.correlation) {
            (Some(sessions), Some(correlation)) => sessions.session_of(correlation).await?,
            _ => None,
        };
        if let Some(session) = session
            && bots.personal.of_session(session).await?.is_some()
        {
            return Ok(Actor::with_bot(caller.requester));
        }
        Ok(Actor::without_bot(caller.requester))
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
            None => Ok(Actor::without_bot(caller.requester)),
        }
    }

    /// Whether `action` runs one of its owner's personal bots, also as one
    /// step among others in a routine that belongs to no bot.
    pub(super) async fn runs_personal_bot(&self, action: &ScheduledAction) -> Result<bool> {
        if action.bot.is_some() {
            return Ok(true);
        }
        let (Some(bots), Some(agents)) = (&self.bots, TaskAgents::of(&action.task)) else {
            return Ok(false);
        };
        let personal = bots
            .personal_among(action.owner_user()?, &agents.bots)
            .await?;
        Ok(personal.is_some())
    }

    /// The personal bot of `owner`'s that a routine with `task` belongs to.
    /// `stored` is the routine it replaces: one that belongs to a bot stays
    /// that bot's, and one that already mixed a personal bot with other steps
    /// stays as it was, without a bot. So does one made by a routine that did.
    pub(super) async fn bot_of_task(
        &self,
        owner: &RoxUserIdStr<'static>,
        task: &serde_json::Value,
        stored: Option<&ScheduledAction>,
        consent: Consent,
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

        let Some(personal) = bots.personal_among(owner, &agents.bots).await? else {
            return Ok(None);
        };
        if !agents.other_work && agents.bots.iter().all(|bot| *bot == personal) {
            return Ok(Some(personal));
        }
        let mixed_before = stored
            .and_then(|action| TaskAgents::of(&action.task))
            .is_some_and(|before| before.other_work && before.bots.contains(&personal));
        if mixed_before || consent == Consent::WithParent {
            return Ok(None);
        }
        Err(ActionPolicyError::BotRoutineOnlyAsksBot.into())
    }

    /// Whether the owner agreed to `task` with `parent`, whose run `run` makes
    /// it a sub-routine. A personal bot's own words stand for its parent's only
    /// while they ask nobody but the bot itself: another agent, or code, would
    /// act by other permissions.
    pub(super) async fn consent_of_parent(
        &self,
        parent: &ScheduledAction,
        run: &RunningRun,
        task: &serde_json::Value,
        actor: Actor,
    ) -> Result<Consent> {
        let untried = |bot: &BotRoutine| bot.is_blocked_by(BlockReason::AwaitingDryRun);
        if parent.bot.as_ref().is_some_and(untried) {
            return Ok(Consent::Needed);
        }
        if !actor.is_personal_bot() {
            return Ok(Consent::WithParent);
        }

        // A run's id is its session's.
        let bot = match &self.bots {
            Some(bots) => bots.personal.of_session(run.run_id).await?,
            None => None,
        };
        let only_itself = TaskAgents::of(task).is_some_and(|agents| {
            !agents.other_work && agents.bots.iter().all(|asked| Some(*asked) == bot)
        });
        Ok(if only_itself {
            Consent::WithParent
        } else {
            Consent::Needed
        })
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
