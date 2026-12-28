//! What a personal bot may do without its owner.
//!
//! The owner picks a mode for each type of action
//! ([`ai_toolset::action_policy`] decides by it). [`ActionModes::review`] is
//! asked about every tool a personal bot calls and every request its code
//! sends. Other agents are answered [`Review::NotPersonal`] and stay as they
//! are.
//!
//! An approval is for exactly what was asked: it is stored with a hash of the
//! content, is good for one time and for [`REQUEST_LIFETIME`]. Changing the
//! content makes a new request.
//!
//! A tool call in a conversation waits for its answer. An automation's doesn't:
//! its turn ends, and its run goes on once the owner answered
//! ([`ActionModes::questions`]).

/// What the owner chose, what the bot asked, and what it did.
pub mod models;
/// What action modes need from outside.
pub mod ports;

#[cfg(test)]
mod test;

use crate::{lifecycle::BotPauses, personal_settings::every_mode};
use ai_toolset::action_policy::{
    self, Action, ActionClass, ActionDetails, ActionMode, ActionType, Circumstances, Decision,
    HandOver, HardAction, Refusal, RunMode, Wording, normalize_recipient,
};
use async_trait::async_trait;
use bot_id::{BotId, is_system_bot};
use chrono::{DateTime, Utc};
use models::{
    ActionGrant, ActionModeSetting, ActionOutcome, ActionRequest, AutomationAction, Caller,
    ExternalAction, NewActionRequest, REQUEST_LIFETIME, RequestStatus, SessionBot,
};
use ports::{ActionModesRepo, AutomationRuns, BotRun, HeldCalls, Skills, mode_or_default};
use rootcause::Report;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{borrow::Cow, sync::Arc};
use system_properties_core::model::SystemPropertyKey;
use thiserror::Error;
use uuid::Uuid;

/// Why a change to a bot's permissions was refused.
#[derive(Debug, Error)]
pub enum ActionModesError {
    /// No such personal bot, grant or request of this owner.
    #[error("not found")]
    NotFound,
    /// Only a person may let a bot do more, take a grant back, or approve.
    #[error("Only you can do this, not an agent or a program.")]
    PersonOnly,
    /// The request was answered or withdrawn before.
    #[error("This request was already answered.")]
    AlreadyAnswered,
    /// The request ran out.
    #[error("This request expired after 24 hours; nothing was done.")]
    Expired,
    /// Storage or a neighbour failed.
    #[error("internal error")]
    Internal(Report),
}

impl From<Report> for ActionModesError {
    fn from(report: Report) -> Self {
        Self::Internal(report)
    }
}

type Result<T> = std::result::Result<T, ActionModesError>;

/// The largest content the owner is asked about. It is stored and shown whole:
/// they approve what they can see.
const LARGEST_QUESTION_BYTES: usize = 1024 * 1024;

/// An action that may happen once it is recorded with [`ActionModes::begin`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permit {
    session: Uuid,
    bot_id: BotId,
    action_type: Option<ActionType>,
    kind: &'static str,
    summary: String,
    details: ActionDetails,
    recipients: Vec<String>,
    external: bool,
    in_automation: bool,
    grant: Option<Uuid>,
    request: Option<Uuid>,
    /// What a draft would have sent.
    content: Option<Value>,
}

impl Permit {
    /// A permit given by the approval `request`, or without one, for the
    /// tests of hosts that hold calls.
    #[cfg(any(test, feature = "test-utils"))]
    #[must_use]
    pub fn testing(request: Option<Uuid>) -> Self {
        Self {
            session: Uuid::nil(),
            bot_id: BotId::new_from_uuid(Uuid::nil()),
            action_type: None,
            kind: "other",
            summary: String::new(),
            details: ActionDetails::default(),
            recipients: Vec::new(),
            external: true,
            in_automation: false,
            grant: None,
            request,
            content: None,
        }
    }

    /// Whether the owner allowed this very action, by approving it or by what
    /// they chose for a type that reaches beyond their workspace.
    #[must_use]
    pub fn is_owners(&self) -> bool {
        self.external || self.request.is_some()
    }

    /// The approval that allowed it.
    #[must_use]
    pub fn request(&self) -> Option<Uuid> {
        self.request
    }
}

/// An action that does not happen, with what the model is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    /// A stable name for the reason.
    pub code: &'static str,
    /// What the model should know and do.
    pub message: String,
}

/// What becomes of an action.
#[derive(Clone, Debug, PartialEq)]
pub enum Review {
    /// The session's agent is not a personal bot.
    NotPersonal,
    /// It may happen.
    Run(Box<Permit>),
    /// The owner has to approve this request first.
    Ask(Box<ActionRequest>),
    /// It does not happen.
    Stop(Stop),
}

/// Who asks: a tool call that waits for the answer, or a program's request,
/// which is answered at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A tool call.
    Tool,
    /// A request of the bot's code.
    Program,
}

/// The owner's answer to a held request, as its hold heard it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldAnswer {
    /// Do it.
    Approved,
    /// Don't.
    Denied,
    /// The turn ended or was stopped before an answer.
    Withdrawn,
    /// Nobody answered.
    Unanswered,
}

/// The action modes of personal bots.
pub struct ActionModes<Repo> {
    repo: Repo,
    runs: Arc<dyn AutomationRuns>,
    pauses: Arc<dyn BotPauses>,
    skills: Option<Arc<dyn Skills>>,
    held: Option<Arc<dyn HeldCalls>>,
}

/// What the hosts of bots' sessions need of [`ActionModes`]. Object-safe, so
/// a gate holds it without knowing the store; each method is documented on
/// the type.
#[async_trait]
pub trait BotActions: Send + Sync + 'static {
    /// See [`ActionModes::is_personal`].
    async fn is_personal(&self, session: Uuid) -> Result<bool>;
    /// See [`ActionModes::review`].
    async fn review(&self, session: Uuid, action: &Action, origin: Origin) -> Result<Review>;
    /// See [`ActionModes::answer_to`].
    async fn answer_to(&self, request: &ActionRequest) -> Result<Option<HeldAnswer>>;
    /// See [`ActionModes::set_waiting`].
    async fn set_waiting(&self, session: Uuid, waiting: bool) -> Result<()>;
    /// See [`ActionModes::answered`].
    async fn answered(
        &self,
        session: Uuid,
        action: &Action,
        request: &ActionRequest,
        answer: HeldAnswer,
    ) -> Result<Review>;
    /// See [`ActionModes::begin`].
    async fn begin(&self, permit: &Permit) -> Result<()>;
    /// See [`ActionModes::program_requests`].
    async fn program_requests(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>>;
    /// See [`ActionModes::resolve_request`].
    async fn resolve_request(&self, request: &ActionRequest, answer: HeldAnswer) -> Result<()>;
}

#[async_trait]
impl<Repo: ActionModesRepo> BotActions for ActionModes<Repo> {
    async fn is_personal(&self, session: Uuid) -> Result<bool> {
        ActionModes::is_personal(self, session).await
    }

    async fn review(&self, session: Uuid, action: &Action, origin: Origin) -> Result<Review> {
        ActionModes::review(self, session, action, origin).await
    }

    async fn answer_to(&self, request: &ActionRequest) -> Result<Option<HeldAnswer>> {
        ActionModes::answer_to(self, request).await
    }

    async fn set_waiting(&self, session: Uuid, waiting: bool) -> Result<()> {
        ActionModes::set_waiting(self, session, waiting).await
    }

    async fn answered(
        &self,
        session: Uuid,
        action: &Action,
        request: &ActionRequest,
        answer: HeldAnswer,
    ) -> Result<Review> {
        ActionModes::answered(self, session, action, request, answer).await
    }

    async fn begin(&self, permit: &Permit) -> Result<()> {
        ActionModes::begin(self, permit).await
    }

    async fn program_requests(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>> {
        ActionModes::program_requests(self, session, since).await
    }

    async fn resolve_request(&self, request: &ActionRequest, answer: HeldAnswer) -> Result<()> {
        ActionModes::resolve_request(self, request, answer).await
    }
}

impl<Repo: ActionModesRepo> ActionModes<Repo> {
    /// Action modes over their store, the automations' runs and the pauses.
    pub fn new(repo: Repo, runs: Arc<dyn AutomationRuns>, pauses: Arc<dyn BotPauses>) -> Self {
        Self {
            repo,
            runs,
            pauses,
            skills: None,
            held: None,
        }
    }

    /// Let `held` hear what the owner answers through
    /// [`Self::answer_request`]. The host that takes those answers needs it,
    /// or a turn that waits for one goes on waiting.
    #[must_use]
    pub fn with_held_calls(mut self, held: Arc<dyn HeldCalls>) -> Self {
        self.held = Some(held);
        self
    }

    /// Refuse whatever a bot does with a skill turned off for it, and ask
    /// before it changes or copies any other. A skill is a document, so
    /// without this a bot that has its id treats it as one. Only hosts that
    /// serve documents need it.
    #[must_use]
    pub fn with_turned_off_skills(mut self, skills: Arc<dyn Skills>) -> Self {
        self.skills = Some(skills);
        self
    }

    /// Whether `session` runs a personal bot.
    pub async fn is_personal(&self, session: Uuid) -> Result<bool> {
        Ok(self.repo.session_bot(session).await?.is_some())
    }

    /// The language `owner` is written to in.
    pub async fn wording(
        &self,
        owner: &rox_user_id::user_id::RoxUserIdStr<'static>,
    ) -> Result<Wording> {
        Ok(self.repo.wording(owner).await?)
    }

    /// What `session` is carrying out now.
    pub async fn run_of(&self, session: Uuid) -> Result<BotRun> {
        Ok(self.runs.run_of(session).await?)
    }

    /// Decide what becomes of `action` in `session`. A permit still has to
    /// pass [`Self::begin`] before the action happens.
    pub async fn review(&self, session: Uuid, action: &Action, origin: Origin) -> Result<Review> {
        let Some(bot) = self.repo.session_bot(session).await? else {
            return Ok(Review::NotPersonal);
        };
        if bot.deleted {
            return Ok(Review::Stop(Stop {
                code: "bot_deleted",
                message: "Nothing was done: this bot was deleted. Stop here.".to_owned(),
            }));
        }
        if self.uses_turned_off_skill(&bot, action).await? {
            return Ok(Review::Stop(Stop {
                code: "skill_turned_off",
                message: format!(
                    "{} turned this skill off for this bot. Go on without it.",
                    bot.owner.email_str()
                ),
            }));
        }
        let run = self.runs.run_of(session).await?;
        let (action, decision) = self.decide(&bot, run, action).await?;
        let action = action.as_ref();
        if decision != Decision::Ask {
            // A trial opens web pages rather than draft them, so they are
            // put on its automation's card here.
            if run.mode == RunMode::Draft
                && action.opens_address()
                && matches!(decision, Decision::Run { .. })
            {
                self.save_draft(session, &bot, run, action).await?;
            }
            return self.settle(session, &bot, run, action, decision).await;
        }

        // The owner may have approved this content after the call that asked
        // stopped waiting; that approval is good for one time.
        let now = Utc::now();
        let digest = digest(action);
        if let Some(request) = self
            .repo
            .claim_approval(bot.bot_id, &digest, None, now)
            .await?
        {
            let permit = self
                .permit(session, &bot, run, action, None, Some(request))
                .await?;
            return Ok(Review::Run(permit));
        }
        if action.content.to_string().len() > LARGEST_QUESTION_BYTES {
            return Ok(Review::Stop(Stop {
                code: "too_large_to_approve",
                message: format!(
                    "Nothing was done: {} has to approve this first, and it is too large to show \
                     them. Make it smaller, or tell them what you wanted to do.",
                    bot.owner.email_str()
                ),
            }));
        }
        let request = self
            .repo
            .ask(NewActionRequest {
                id: Uuid::now_v7(),
                bot_id: bot.bot_id,
                owner: bot.owner.clone(),
                session_id: session,
                summary: action.summary(self.repo.wording(&bot.owner).await?),
                action: action.clone(),
                digest,
                from_program: origin == Origin::Program,
                created_at: now,
                expires_at: now + REQUEST_LIFETIME,
            })
            .await?;
        // Holding a run's turn open for up to a day would hold its process
        // and use up its time.
        if is_run_turn(&bot, run) && origin == Origin::Tool {
            return Ok(Review::Stop(Stop {
                code: "waiting_for_owner",
                message: format!(
                    "Nothing was done yet: {} was asked to approve this. Do whatever else doesn't \
                     depend on it, then end your turn. You will be told their answer here; do not \
                     ask again or try another way.",
                    bot.owner.email_str()
                ),
            }));
        }
        Ok(Review::Ask(Box::new(request)))
    }

    /// How `request` ended, once it did: its owner may answer between the
    /// question and the moment a call waits on it.
    pub async fn answer_to(&self, request: &ActionRequest) -> Result<Option<HeldAnswer>> {
        let stored = self.repo.request(request.bot_id, request.id).await?;
        Ok(match stored.map(|stored| stored.status) {
            Some(RequestStatus::Pending) => None,
            Some(RequestStatus::Approved) => Some(HeldAnswer::Approved),
            Some(RequestStatus::Denied) => Some(HeldAnswer::Denied),
            Some(RequestStatus::Expired) => Some(HeldAnswer::Unanswered),
            // Executed: another call of the same content used the approval up.
            Some(RequestStatus::Executed | RequestStatus::Cancelled) | None => {
                Some(HeldAnswer::Withdrawn)
            }
        })
    }

    /// Say that a tool call began or stopped waiting for its owner.
    pub async fn set_waiting(&self, session: Uuid, waiting: bool) -> Result<()> {
        if self.runs.run_of(session).await?.automation.is_some() {
            self.runs.set_waiting(session, waiting).await?;
        }
        Ok(())
    }

    /// Take the owner's `answer` to `request`, which held `action`. What they
    /// chose while it waited counts: a bot paused meanwhile still stops.
    pub async fn answered(
        &self,
        session: Uuid,
        action: &Action,
        request: &ActionRequest,
        answer: HeldAnswer,
    ) -> Result<Review> {
        let now = Utc::now();
        let Some(bot) = self
            .repo
            .session_bot(session)
            .await?
            .filter(|bot| !bot.deleted)
        else {
            return Ok(Review::Stop(Stop {
                code: "bot_deleted",
                message: "Nothing was done: this is no longer the owner's bot. Stop here."
                    .to_owned(),
            }));
        };
        let status = match answer {
            HeldAnswer::Approved => RequestStatus::Approved,
            HeldAnswer::Denied => RequestStatus::Denied,
            HeldAnswer::Withdrawn => RequestStatus::Cancelled,
            // It can still be approved until its time runs out.
            HeldAnswer::Unanswered => {
                return Ok(Review::Stop(Stop {
                    code: "owner_approval_required",
                    message: format!(
                        "{} did not approve this in time, so nothing was done. They can still \
                         approve exactly this until {}; stop here, and do not try another way.",
                        bot.owner.email_str(),
                        request.expires_at.format("%Y-%m-%d %H:%M UTC"),
                    ),
                }));
            }
        };
        self.record_answer(request, status, Some(&bot.owner), now)
            .await?;
        if answer != HeldAnswer::Approved {
            return Ok(Review::Stop(Stop {
                code: "owner_declined",
                message: format!(
                    "{} did not approve this, so nothing was done. Do not try another way.",
                    bot.owner.email_str()
                ),
            }));
        }

        let run = self.runs.run_of(session).await?;
        let (action, decision) = self.decide(&bot, run, action).await?;
        let action = action.as_ref();
        if !matches!(decision, Decision::Ask | Decision::Run { .. }) {
            return self.settle(session, &bot, run, action, decision).await;
        }
        let claimed = self
            .repo
            .claim_approval(bot.bot_id, &digest(action), Some(request.id), now)
            .await?;
        Ok(match claimed {
            Some(id) => Review::Run(
                self.permit(session, &bot, run, action, None, Some(id))
                    .await?,
            ),
            None => Review::Stop(Stop {
                code: "approval_expired",
                message: "The approval expired or was for something else; nothing was done."
                    .to_owned(),
            }),
        })
    }

    /// Record that the permitted action is about to happen. Don't act when
    /// this fails.
    pub async fn begin(&self, permit: &Permit) -> Result<()> {
        if !permit.external {
            return Ok(());
        }
        // The run's own record first: it is what keeps a repeat of the run
        // from acting twice.
        if permit.in_automation {
            self.runs
                .record_external_action(permit.session, permit.kind, &permit.summary)
                .await?;
        }
        self.repo
            .record(&external_action(permit, ActionOutcome::Executed))
            .await?;
        Ok(())
    }

    /// What programs of `session` asked since `since` and nobody answered, for
    /// the turn to wait for. None of an automation's: it doesn't wait.
    pub async fn program_requests(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>> {
        let run = self.runs.run_of(session).await?;
        let bot = self.repo.session_bot(session).await?;
        if bot.is_some_and(|bot| is_run_turn(&bot, run)) {
            return Ok(Vec::new());
        }
        Ok(self.repo.program_requests(session, since).await?)
    }

    /// What `session` asked that the owner can still answer, and what they
    /// answered since `since` that it hasn't used, oldest first. One whose
    /// time ran out since is [`RequestStatus::Expired`].
    pub async fn questions(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>> {
        let now = Utc::now();
        let mut requests = self.repo.questions(session, since).await?;
        for request in &mut requests {
            let unused = matches!(
                request.status,
                RequestStatus::Pending | RequestStatus::Approved
            );
            if unused && request.expires_at <= now {
                request.status = RequestStatus::Expired;
            }
        }
        Ok(requests)
    }

    /// Record the owner's answer to a request that no call is waiting on. An
    /// approved one is done when the bot asks for exactly it again.
    pub async fn resolve_request(&self, request: &ActionRequest, answer: HeldAnswer) -> Result<()> {
        let status = match answer {
            HeldAnswer::Approved => RequestStatus::Approved,
            HeldAnswer::Denied => RequestStatus::Denied,
            HeldAnswer::Withdrawn => RequestStatus::Cancelled,
            HeldAnswer::Unanswered => return Ok(()),
        };
        let owner = self.repo.owner_of(request.bot_id).await?;
        self.record_answer(request, status, owner.as_ref(), Utc::now())
            .await
    }

    /// Record how the call that waited on `request` ended. Without the owner's
    /// yes it also ends an approval given through the request meanwhile, which
    /// would let the next such call through unasked.
    async fn record_answer(
        &self,
        request: &ActionRequest,
        status: RequestStatus,
        by: Option<&rox_user_id::user_id::RoxUserIdStr<'static>>,
        now: DateTime<Utc>,
    ) -> Result<()> {
        if status == RequestStatus::Approved {
            self.repo.resolve(request.id, status, by, now).await?;
        } else {
            self.repo.take_back(request.id, status, by, now).await?;
        }
        Ok(())
    }

    /// The mode of every type of action.
    pub async fn modes(&self, caller: &Caller, bot: BotId) -> Result<Vec<ActionModeSetting>> {
        self.require_owner(caller, bot).await?;
        let chosen = self.repo.modes(bot).await?;
        Ok(every_mode(&chosen))
    }

    /// Choose a mode. A program may only make the bot do less.
    pub async fn set_mode(
        &self,
        caller: &Caller,
        bot: BotId,
        setting: ActionModeSetting,
    ) -> Result<()> {
        self.require_owner(caller, bot).await?;
        let changed = self
            .repo
            .set_mode(bot, &caller.user, setting, caller.is_program)
            .await?;
        if changed {
            Ok(())
        } else {
            Err(ActionModesError::PersonOnly)
        }
    }

    /// The standing permissions the owner gave.
    pub async fn grants(&self, caller: &Caller, bot: BotId) -> Result<Vec<ActionGrant>> {
        let owner = self.require_owner(caller, bot).await?;
        Ok(self.repo.grants(bot, &owner).await?)
    }

    /// Take a standing permission back, from the next action on.
    pub async fn revoke_grant(&self, caller: &Caller, bot: BotId, grant: Uuid) -> Result<()> {
        self.require_owner(caller, bot).await?;
        require_person(caller)?;
        if self.repo.revoke_grant(bot, grant, &caller.user).await? {
            Ok(())
        } else {
            Err(ActionModesError::NotFound)
        }
    }

    /// The owner enabled `automation` from its card: let it do exactly what
    /// the card shows, in place of anything it was allowed before.
    pub async fn grant_automation(
        &self,
        caller: &Caller,
        bot: BotId,
        automation: Uuid,
        actions: &[AutomationAction],
    ) -> Result<()> {
        self.require_owner(caller, bot).await?;
        require_person(caller)?;
        self.repo
            .replace_automation_grants(bot, automation, &caller.user, &one_per_type(actions))
            .await?;
        Ok(())
    }

    /// The owner saw `automation`, which is on, do `actions` too: let it, and
    /// leave it all it was allowed before.
    pub async fn extend_automation(
        &self,
        caller: &Caller,
        bot: BotId,
        automation: Uuid,
        actions: &[AutomationAction],
    ) -> Result<()> {
        self.require_owner(caller, bot).await?;
        require_person(caller)?;
        self.repo
            .add_automation_grants(bot, automation, &caller.user, &one_per_type(actions))
            .await?;
        Ok(())
    }

    /// End everything `automation` is allowed: it was changed, disabled or
    /// deleted. This only narrows, so a program may do it.
    pub async fn revoke_automation(
        &self,
        caller: &Caller,
        bot: BotId,
        automation: Uuid,
    ) -> Result<()> {
        self.require_owner(caller, bot).await?;
        self.repo
            .replace_automation_grants(bot, automation, &caller.user, &[])
            .await?;
        Ok(())
    }

    /// What the bot waits for its owner to approve.
    pub async fn open_requests(&self, caller: &Caller, bot: BotId) -> Result<Vec<ActionRequest>> {
        self.require_owner(caller, bot).await?;
        Ok(self.repo.open_requests(bot, Utc::now()).await?)
    }

    /// Answer a request, and let the call that waits on it go on. Only a
    /// person approves; a program may decline.
    pub async fn answer_request(
        &self,
        caller: &Caller,
        bot: BotId,
        id: Uuid,
        approve: bool,
    ) -> Result<()> {
        self.require_owner(caller, bot).await?;
        if approve {
            require_person(caller)?;
        }
        let now = Utc::now();
        let request = self
            .repo
            .request(bot, id)
            .await?
            .ok_or(ActionModesError::NotFound)?;
        if request.status == RequestStatus::Expired
            || (request.status == RequestStatus::Pending && request.expires_at <= now)
        {
            self.repo
                .resolve(id, RequestStatus::Expired, None, now)
                .await?;
            return Err(ActionModesError::Expired);
        }
        let status = if approve {
            RequestStatus::Approved
        } else {
            RequestStatus::Denied
        };
        let answered = self
            .repo
            .resolve(id, status, Some(&caller.user), now)
            .await?;
        // The same answer again reaches a call that missed it the first time.
        if (answered || request.status == status)
            && let Some(held) = &self.held
        {
            held.answer(&request, approve, &caller.user).await?;
        }
        if answered {
            Ok(())
        } else {
            Err(ActionModesError::AlreadyAnswered)
        }
    }

    /// Withdraw everything the bot still waits for, as a pause does.
    pub async fn cancel_open_requests(&self, bot: BotId) -> Result<u64> {
        Ok(self.repo.cancel_open(bot).await?)
    }

    /// What the bot did outside the workspace, newest first.
    pub async fn external_actions(
        &self,
        caller: &Caller,
        bot: BotId,
        limit: u16,
    ) -> Result<Vec<ExternalAction>> {
        self.require_owner(caller, bot).await?;
        Ok(self.repo.external_actions(bot, limit).await?)
    }

    /// What the trial run in `session` drafted, for its automation's card.
    pub async fn drafts(&self, session: Uuid) -> Result<Vec<ExternalAction>> {
        Ok(self.repo.drafts(session).await?)
    }

    async fn require_owner(
        &self,
        caller: &Caller,
        bot: BotId,
    ) -> Result<rox_user_id::user_id::RoxUserIdStr<'static>> {
        self.repo
            .owner_of(bot)
            .await?
            .filter(|owner| *owner == caller.user)
            .ok_or(ActionModesError::NotFound)
    }

    /// Decide `action`, and say what it is: a message or an edit that starts
    /// another agent is decided, asked about and recorded as that. What the
    /// owner chose for it as a message or an edit still holds it back.
    async fn decide<'a>(
        &self,
        bot: &SessionBot,
        run: BotRun,
        action: &'a Action,
    ) -> Result<(Cow<'a, Action>, Decision)> {
        let decision = self.decide_as_named(bot, run, action).await?;
        let goes_on = matches!(
            decision,
            Decision::Run { .. } | Decision::Ask | Decision::Draft
        );
        if goes_on && self.starts_agent(bot, action).await? {
            let work = action.starting_agent();
            let decision = self.decide_as_named(bot, run, &work).await?;
            return Ok((Cow::Owned(work), decision));
        }
        Ok((Cow::Borrowed(action), decision))
    }

    /// Whether `action` hands work to an agent without saying so: a message
    /// that mentions one or goes to its chat, an agent put in Assignees, and
    /// a task that gets one from its project or its template.
    async fn starts_agent(&self, bot: &SessionBot, action: &Action) -> Result<bool> {
        let is_message = match action.class {
            ActionClass::Typed(ActionType::SendMessage | ActionType::ShareAccess) => true,
            ActionClass::Typed(ActionType::EditWorkspace) => false,
            _ => return Ok(false),
        };
        let mut ids = action.named_ids();
        if is_message {
            // A message never wakes its own author.
            ids.remove(&bot.bot_id.as_uuid());
        }
        if ids.is_empty() {
            return Ok(false);
        }
        let assigns = ids.contains(&SystemPropertyKey::ASSIGNEES_UUID);
        let joins_project = ids.contains(&SystemPropertyKey::PROJECT_UUID);
        let built_in = ids
            .iter()
            .any(|id| is_system_bot(BotId::new_from_uuid(*id)));
        let ids: Vec<Uuid> = ids.into_iter().collect();

        if (is_message || assigns) && (built_in || self.repo.any_agent(&ids).await?) {
            return Ok(true);
        }
        if is_message {
            return Ok(self.repo.any_agent_chat(&ids, bot.bot_id).await?);
        }
        if joins_project && self.repo.any_agent_project(&ids).await? {
            return Ok(true);
        }
        Ok(self.repo.any_agent_template(&ids).await?)
    }

    /// Decide `action` as the type the tables give it.
    async fn decide_as_named(
        &self,
        bot: &SessionBot,
        run: BotRun,
        action: &Action,
    ) -> Result<Decision> {
        // The session's own parts are the busiest, and no choice bears on them.
        if action.class == ActionClass::Session {
            return Ok(Decision::Run { grant: None });
        }
        let stored = match action.mode_type() {
            Some(action_type) => {
                self.repo
                    .policy(bot.bot_id, &bot.owner, action_type)
                    .await?
            }
            None => models::StoredPolicy::default(),
        };
        let now = Circumstances {
            mode: action
                .mode_type()
                .map_or(ActionMode::AskFirst, |action_type| {
                    mode_or_default(stored.mode, action_type)
                }),
            run: run.mode,
            paused: self
                .pauses
                .is_paused(bot.bot_id)
                .await
                .map_err(|error| rootcause::report!(error).into_dynamic())?,
            asked_by_owner: bot.asked_by_owner,
            automation: run.automation,
            sub_routine: run.sub_routine,
            owner_addresses: stored.owner_addresses,
            grants: stored.grants,
        };
        let decision = action_policy::decide(action, &now);
        // The bots service turns a program's change to the owner's personal
        // bot into a proposal. It does nothing of the sort for other agents.
        if action.class == ActionClass::BotSettings
            && matches!(decision, Decision::Run { .. })
            && !self.is_own_bot(bot, action.agent).await?
        {
            return Ok(Decision::Ask);
        }
        if action.action_type() == Some(ActionType::EditWorkspace)
            && matches!(decision, Decision::Run { .. })
            && self.names_a_skill(action).await?
        {
            return Ok(Decision::Ask);
        }
        Ok(decision)
    }

    /// Whether `action` does anything with a skill that is off, other than
    /// change whether it is.
    async fn uses_turned_off_skill(&self, bot: &SessionBot, action: &Action) -> Result<bool> {
        let Some(skills) = &self.skills else {
            return Ok(false);
        };
        if matches!(
            action.class,
            ActionClass::Session | ActionClass::Memory | ActionClass::BotSettings
        ) {
            return Ok(false);
        }
        let turned_off = skills.turned_off(bot.bot_id).await?;
        if turned_off.is_empty() {
            return Ok(false);
        }
        Ok(!turned_off.is_disjoint(&action.named_ids()))
    }

    /// Whether `action`, a change to the owner's items, names a skill.
    async fn names_a_skill(&self, action: &Action) -> Result<bool> {
        let Some(skills) = &self.skills else {
            return Ok(false);
        };
        let ids: Vec<Uuid> = action.named_ids().into_iter().collect();
        Ok(!ids.is_empty() && skills.any_skill(&ids).await?)
    }

    /// Keep `action` as what the trial in `session` would do.
    async fn save_draft(
        &self,
        session: Uuid,
        bot: &SessionBot,
        run: BotRun,
        action: &Action,
    ) -> Result<()> {
        let mut permit = self.permit(session, bot, run, action, None, None).await?;
        // Larger than the owner would be shown: its summary stands.
        permit.content = Some(&action.content)
            .filter(|content| content.to_string().len() <= LARGEST_QUESTION_BYTES)
            .cloned();
        self.repo
            .record(&external_action(&permit, ActionOutcome::Draft))
            .await?;
        Ok(())
    }

    async fn permit(
        &self,
        session: Uuid,
        bot: &SessionBot,
        run: BotRun,
        action: &Action,
        grant: Option<Uuid>,
        request: Option<Uuid>,
    ) -> Result<Box<Permit>> {
        /// The kind recorded for an action no type names.
        const OTHER: &str = "other";
        let external = action.is_external();
        // Only what goes on the owner's record is put in words.
        let summary = if external || run.mode == RunMode::Draft {
            action.summary(self.repo.wording(&bot.owner).await?)
        } else {
            String::new()
        };
        Ok(Box::new(Permit {
            session,
            bot_id: bot.bot_id,
            action_type: action.action_type(),
            kind: action.action_type().map_or(OTHER, ActionType::as_str),
            summary,
            details: action.details(),
            recipients: action.recipients.names().to_vec(),
            external,
            in_automation: run.automation.is_some() && run.mode == RunMode::Execute,
            grant,
            request,
            content: None,
        }))
    }

    async fn is_own_bot(&self, bot: &SessionBot, changed: Option<Uuid>) -> Result<bool> {
        let Some(changed) = changed else {
            return Ok(false);
        };
        let owner = self.repo.owner_of(BotId::new_from_uuid(changed)).await?;
        Ok(owner.as_ref() == Some(&bot.owner))
    }

    /// Turn a decision other than [`Decision::Ask`] into its outcome.
    async fn settle(
        &self,
        session: Uuid,
        bot: &SessionBot,
        run: BotRun,
        action: &Action,
        decision: Decision,
    ) -> Result<Review> {
        let stop = |code, message: String| Ok(Review::Stop(Stop { code, message }));
        let owner = bot.owner.email_str();
        match decision {
            Decision::Run { grant } => {
                let permit = self.permit(session, bot, run, action, grant, None).await?;
                Ok(Review::Run(permit))
            }
            Decision::Draft => {
                self.save_draft(session, bot, run, action).await?;
                stop(
                    "draft_saved",
                    "Draft saved. This is a trial run, so nothing was sent or changed. Treat this \
                     step as done and go on with the rest."
                        .to_owned(),
                )
            }
            Decision::HandOver(reason) => {
                let what = match reason {
                    HandOver::Hard(HardAction::Payment) => "Payments are",
                    HandOver::Hard(HardAction::PasswordChange) => "Passwords are",
                    HandOver::Hard(HardAction::IrreversibleDeletion) => {
                        "Deleting something for good is"
                    }
                    HandOver::Hard(HardAction::OwnerDecision) => {
                        "Signing in, credentials and approvals are"
                    }
                    HandOver::Mode => "This kind of action is",
                };
                stop(
                    "handed_to_owner",
                    format!(
                        "Nothing was done. {what} left to {owner}: tell them what is needed and \
                         where to do it, and do not try another way."
                    ),
                )
            }
            Decision::Refuse(Refusal::Paused) => stop(
                "bot_paused",
                format!(
                    "Nothing was done: {owner} paused this bot. You can read and answer, but not \
                     act until they resume it."
                ),
            ),
            Decision::Refuse(Refusal::DraftMemory) => stop(
                "draft_memory",
                "This is a trial run, so memory was not changed. Go on without it.".to_owned(),
            ),
            Decision::Ask => Err(ActionModesError::Internal(rootcause::report!(
                "an action that waits for its owner has no outcome yet"
            ))),
        }
    }
}

/// Whether the turn in progress is an automation's, not the owner's own words
/// in the session its run left.
fn is_run_turn(bot: &SessionBot, run: BotRun) -> bool {
    run.automation.is_some() && !bot.asked_by_owner
}

/// `actions` with those of one type put together, their recipients normalized.
fn one_per_type(actions: &[AutomationAction]) -> Vec<AutomationAction> {
    let mut merged: Vec<AutomationAction> = Vec::new();
    for action in actions {
        let recipients = action
            .recipients
            .iter()
            .map(|name| normalize_recipient(name));
        match merged
            .iter_mut()
            .find(|known| known.action_type == action.action_type)
        {
            Some(known) => known.recipients.extend(recipients),
            None => merged.push(AutomationAction {
                action_type: action.action_type,
                recipients: recipients.collect(),
            }),
        }
    }
    for action in &mut merged {
        action.recipients.sort();
        action.recipients.dedup();
    }
    merged
}

fn require_person(caller: &Caller) -> Result<()> {
    if caller.is_program {
        return Err(ActionModesError::PersonOnly);
    }
    Ok(())
}

fn external_action(permit: &Permit, outcome: ActionOutcome) -> ExternalAction {
    ExternalAction {
        id: Uuid::now_v7(),
        bot_id: permit.bot_id,
        session_id: permit.session,
        action_type: permit.action_type,
        summary: permit.summary.clone(),
        details: permit.details.clone(),
        recipients: permit.recipients.clone(),
        outcome,
        grant_id: permit.grant,
        request_id: permit.request,
        content: permit.content.clone(),
        created_at: Utc::now(),
    }
}

/// Fields of Rox's own requests that name an attempt, not what it does. The
/// SDK mints them afresh, so with them no repeat would match its approval.
const ATTEMPT_FIELDS: [&str; 6] = [
    "nonce",
    "idempotencyKey",
    "idempotency_key",
    "operationId",
    "requestKey",
    "userConfirmation",
];

/// The hash of everything `action` does. What a connected app means by a field
/// is its own business, so all of its arguments count. A step in the bot's
/// browser counts by its site and what it names there, so that reading the page
/// again doesn't undo its approval.
fn digest(action: &Action) -> String {
    let mut content = action.content.clone();
    if !action.connected {
        drop_attempt_fields(&mut content);
        if let Some(body) = content.get_mut("body") {
            drop_attempt_fields(body);
        }
    }
    if let Some(fields) = content.as_object_mut() {
        for place in action.place_fields() {
            fields.remove(*place);
        }
    }

    let mut hash = Sha256::new();
    hash.update(action.operation.as_bytes());
    hash.update([0]);
    hash.update(canonical(&content).to_string().as_bytes());
    hex::encode(hash.finalize())
}

fn drop_attempt_fields(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|name, _| !ATTEMPT_FIELDS.contains(&name.as_str()));
    }
}

/// `value` with every object's fields in one order.
fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.iter().collect();
            fields.sort_by_key(|(name, _)| *name);
            fields
                .into_iter()
                .map(|(name, value)| (name.clone(), canonical(value)))
                .collect()
        }
        Value::Array(items) => items.iter().map(canonical).collect(),
        other => other.clone(),
    }
}
