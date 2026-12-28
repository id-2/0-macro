//! What action modes need from outside.

use super::models::{
    ActionGrant, ActionModeSetting, ActionRequest, AutomationAction, ExternalAction,
    NewActionRequest, RequestStatus, SessionBot, StoredPolicy,
};
use ai_toolset::action_policy::{ActionMode, ActionType, RunMode, Wording};
use async_trait::async_trait;
use bot_id::BotId;
use chrono::{DateTime, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use std::collections::HashSet;
use uuid::Uuid;

/// Stored modes, grants, requests and the record of external actions. Every
/// read is of the present: nothing is cached, so a revoked grant stops the
/// next action.
pub trait ActionModesRepo: Send + Sync + 'static {
    /// The personal bot `session` runs, deleted or not, or `None` for any
    /// other session.
    fn session_bot(
        &self,
        session: Uuid,
    ) -> impl Future<Output = Result<Option<SessionBot>, Report>> + Send;

    /// The owner of a live personal bot, or `None` for any other bot.
    fn owner_of(
        &self,
        bot: BotId,
    ) -> impl Future<Output = Result<Option<RoxUserIdStr<'static>>, Report>> + Send;

    /// Whether any of `ids` is an agent of a person or a team. Agents that
    /// come with Rox have no row and are not looked up here.
    fn any_agent(&self, ids: &[Uuid]) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Whether any of `ids` is a chat a person has with another agent than
    /// `bot`, where every message is for that agent.
    fn any_agent_chat(
        &self,
        ids: &[Uuid],
        bot: BotId,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Whether any of `ids` is a project assigned to an agent, which the tasks
    /// that join it get.
    fn any_agent_project(&self, ids: &[Uuid]) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Whether any of `ids` is a template whose project or tasks are assigned
    /// to an agent.
    fn any_agent_template(&self, ids: &[Uuid])
    -> impl Future<Output = Result<bool, Report>> + Send;

    /// The language `owner` reads.
    fn wording(
        &self,
        owner: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Wording, Report>> + Send;

    /// What `owner` chose for `bot` about `action_type`.
    fn policy(
        &self,
        bot: BotId,
        owner: &RoxUserIdStr<'static>,
        action_type: ActionType,
    ) -> impl Future<Output = Result<StoredPolicy, Report>> + Send;

    /// The modes chosen for `bot`; a type without one is at its default.
    fn modes(
        &self,
        bot: BotId,
    ) -> impl Future<Output = Result<Vec<ActionModeSetting>, Report>> + Send;

    /// Choose a mode. With `only_narrow`, a mode that lets the bot do more
    /// than now changes nothing and answers `false`. A type that needs a
    /// grant gets the bot's own with [`ActionMode::DoIt`], and loses it with
    /// any other mode.
    fn set_mode(
        &self,
        bot: BotId,
        by: &RoxUserIdStr<'static>,
        setting: ActionModeSetting,
        only_narrow: bool,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// The live grants `owner` gave `bot`, newest first.
    fn grants(
        &self,
        bot: BotId,
        owner: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Vec<ActionGrant>, Report>> + Send;

    /// End a live grant of `bot`; whether there was one.
    fn revoke_grant(
        &self,
        bot: BotId,
        grant: Uuid,
        by: &RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Make `actions` everything `automation` is granted, ending what it had.
    fn replace_automation_grants(
        &self,
        bot: BotId,
        automation: Uuid,
        by: &RoxUserIdStr<'static>,
        actions: &[AutomationAction],
    ) -> impl Future<Output = Result<(), Report>> + Send;

    /// Grant `automation` each of `actions`, one of a type, besides what it is
    /// granted: a live grant of that type also reaches the new recipients.
    fn add_automation_grants(
        &self,
        bot: BotId,
        automation: Uuid,
        by: &RoxUserIdStr<'static>,
        actions: &[AutomationAction],
    ) -> impl Future<Output = Result<(), Report>> + Send;

    /// Store a request. One that is still waiting for the same content in the
    /// same session is returned in its place.
    fn ask(
        &self,
        request: NewActionRequest,
    ) -> impl Future<Output = Result<ActionRequest, Report>> + Send;

    /// One request of `bot`.
    fn request(
        &self,
        bot: BotId,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<ActionRequest>, Report>> + Send;

    /// The requests of `bot` its owner can still answer, newest first.
    fn open_requests(
        &self,
        bot: BotId,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<ActionRequest>, Report>> + Send;

    /// The requests programs of `session` made since `since` that wait for an
    /// answer, oldest first.
    fn program_requests(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<ActionRequest>, Report>> + Send;

    /// The requests of `session` that are pending, and those approved or
    /// denied since `since`, oldest first.
    fn questions(
        &self,
        session: Uuid,
        since: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<ActionRequest>, Report>> + Send;

    /// Move a request that is still pending to `status`; whether it was. One
    /// past its time only becomes [`RequestStatus::Expired`].
    fn resolve(
        &self,
        id: Uuid,
        status: RequestStatus,
        by: Option<&RoxUserIdStr<'static>>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Move a request that is pending, or approved and not used yet, to
    /// `status`: the call it was for ended without the owner's yes. One past
    /// its time only becomes [`RequestStatus::Expired`].
    fn take_back(
        &self,
        id: Uuid,
        status: RequestStatus,
        by: Option<&RoxUserIdStr<'static>>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), Report>> + Send;

    /// Use up one approval of exactly this content that is still in time,
    /// `id`'s or any. Of two calls at once one gets it.
    fn claim_approval(
        &self,
        bot: BotId,
        digest: &str,
        id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<Uuid>, Report>> + Send;

    /// Withdraw everything `bot` still waits for; how many there were.
    fn cancel_open(&self, bot: BotId) -> impl Future<Output = Result<u64, Report>> + Send;

    /// Record an external action.
    fn record(&self, action: &ExternalAction) -> impl Future<Output = Result<(), Report>> + Send;

    /// What `bot` did outside, newest first.
    fn external_actions(
        &self,
        bot: BotId,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<ExternalAction>, Report>> + Send;

    /// What the trial run in `session` drafted, in order.
    fn drafts(
        &self,
        session: Uuid,
    ) -> impl Future<Output = Result<Vec<ExternalAction>, Report>> + Send;
}

/// The run a session is carrying out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BotRun {
    /// The automation; `None` in a conversation.
    pub automation: Option<Uuid>,
    /// The sub-routine of it that runs, when one does: it may do what its
    /// parent may and what its owner's own trial of it showed.
    pub sub_routine: Option<Uuid>,
    /// Whether what it does takes effect.
    pub mode: RunMode,
}

/// The runs of bots' automations. A run's id is its session's. Object-safe:
/// the routines side implements it, and services hold it erased.
#[async_trait]
pub trait AutomationRuns: Send + Sync + 'static {
    /// What `session` is carrying out.
    async fn run_of(&self, session: Uuid) -> Result<BotRun, Report>;

    /// Record, before it happens, that `run` acts outside Rox. Don't act when
    /// this fails.
    async fn record_external_action(
        &self,
        run: Uuid,
        kind: &str,
        summary: &str,
    ) -> Result<(), Report>;

    /// Say whether `run` waits for its owner.
    async fn set_waiting(&self, run: Uuid, waiting: bool) -> Result<(), Report>;
}

/// The calls of bots' turns that wait for their owner. Object-safe: the host
/// of the turns implements it, and services hold it erased.
#[async_trait]
pub trait HeldCalls: Send + Sync + 'static {
    /// Let whatever call waits on `request` hear that its owner `by` approved
    /// or declined it. Nothing may be waiting; hearing it twice does nothing.
    async fn answer(
        &self,
        request: &ActionRequest,
        approved: bool,
        by: &RoxUserIdStr<'static>,
    ) -> Result<(), Report>;
}

/// Which items are skills, and which of them an owner turned off for a bot.
/// Object-safe: the skills side implements it, and services hold it erased.
#[async_trait]
pub trait Skills: Send + Sync + 'static {
    /// The skills turned off for `bot`.
    async fn turned_off(&self, bot: BotId) -> Result<HashSet<Uuid>, Report>;

    /// Whether any of `ids` is a skill, saved as a document or in the
    /// registry.
    async fn any_skill(&self, ids: &[Uuid]) -> Result<bool, Report>;
}

/// The mode a type has without the owner's choice.
#[must_use]
pub fn mode_or_default(chosen: Option<ActionMode>, action_type: ActionType) -> ActionMode {
    chosen.unwrap_or_else(|| action_type.default_mode())
}
