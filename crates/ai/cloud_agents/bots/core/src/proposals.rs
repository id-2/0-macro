//! Changes to a personal bot that a program asks for and only the bot's owner
//! may apply.

mod service;

pub use service::BotProposalService;

use crate::{
    models::{
        Agent, AgentChannelScope, AgentChannelSelection, AgentMcpServers, BotId,
        CreateAgentRequest, CreateBotRequest, PERSONAL_BOT_HARNESS, PERSONAL_BOT_MODEL,
        PatchAgentRequest, PatchBotRequest, UpdateAgentRequest,
    },
    ports::BotError,
};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use std::future::Future;
use uuid::Uuid;

/// How long the owner has to answer a proposal.
pub const PROPOSAL_LIFETIME: chrono::Duration = chrono::Duration::days(7);

/// What a program is told when its change became a proposal.
pub const PROPOSED_NOT_APPLIED: &str = "Nothing changed yet: only the owner of a personal bot can make this change. It is saved as a proposal in the bot's chat, where they can apply or reject it. Tell them it is waiting, and do not try another way.";

/// Who asks to change a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotCaller {
    /// The user in person.
    Owner,
    /// A program with the user's access: an agent's tool call, an SDK program
    /// or a routine step.
    Program {
        /// The agent it runs for, when its credential says which.
        bot_id: Option<BotId>,
    },
}

/// A change to a personal bot waiting for its owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProposedChange {
    /// Change the bot's profile, instructions or settings.
    EditBot(BotEdit),
    /// Create another personal bot.
    CreateBot(NewPersonalBot),
    /// Add the bot to a channel.
    JoinChannel {
        /// The channel.
        channel_id: Uuid,
    },
    /// Turn a skill on for the bot.
    EnableSkill {
        /// The skill.
        skill_id: Uuid,
    },
    /// Turn one of the bot's routines on.
    EnableRoutine {
        /// The routine.
        routine_id: Uuid,
    },
    /// Change which of the bot's routines stop first as the daily limit runs out.
    SetRoutinePriority {
        /// The routine.
        routine_id: Uuid,
        /// Its new priority.
        priority: BotRoutinePriority,
    },
}

/// Which of a bot's routines stop first as its owner's daily limit runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotRoutinePriority {
    /// Stops first.
    Normal,
    /// Keeps running until the limit is spent.
    Important,
}

/// A request to propose something a bot may only be given by its owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProposeBotChangeRequest {
    /// Turn a skill on for the bot.
    EnableSkill {
        /// The skill.
        skill_id: Uuid,
    },
    /// Turn one of the bot's routines on.
    EnableRoutine {
        /// The routine.
        routine_id: Uuid,
    },
    /// Change the priority of one of the bot's routines.
    SetRoutinePriority {
        /// The routine.
        routine_id: Uuid,
        /// Its new priority.
        priority: BotRoutinePriority,
    },
}

impl From<ProposeBotChangeRequest> for ProposedChange {
    fn from(request: ProposeBotChangeRequest) -> Self {
        match request {
            ProposeBotChangeRequest::EnableSkill { skill_id } => Self::EnableSkill { skill_id },
            ProposeBotChangeRequest::EnableRoutine { routine_id } => {
                Self::EnableRoutine { routine_id }
            }
            ProposeBotChangeRequest::SetRoutinePriority {
                routine_id,
                priority,
            } => Self::SetRoutinePriority {
                routine_id,
                priority,
            },
        }
    }
}

/// The parts of a personal bot a proposal changes; an absent one stays as it
/// is. Its model and runtime are not among them: Rox chooses those.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotEdit {
    /// Display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Mention handle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// Description. Empty for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Avatar URL. Empty for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    /// Instructions, whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// Where the bot can be mentioned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<AgentChannelSelection>,
    /// Which connected apps its sessions get.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<AgentMcpServers>,
    /// Whether its sessions approve permission requests without asking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_accept_permissions: Option<bool>,
    /// Whether it works in a repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_coding: Option<bool>,
}

impl From<&PatchAgentRequest> for BotEdit {
    fn from(patch: &PatchAgentRequest) -> Self {
        Self {
            instructions: patch.instructions.clone(),
            channels: patch.channels.clone(),
            mcp: patch.mcp.clone(),
            auto_accept_permissions: patch.auto_accept_permissions,
            is_coding: patch.is_coding,
            ..Self::default()
        }
    }
}

impl From<&PatchBotRequest> for BotEdit {
    fn from(patch: &PatchBotRequest) -> Self {
        Self {
            name: patch.name.clone(),
            handle: patch.handle.clone(),
            description: patch.description.clone(),
            avatar_url: patch.avatar_url.clone(),
            ..Self::default()
        }
    }
}

impl BotEdit {
    /// Whether the edit names nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Every editable part of the bot as it is now.
    #[must_use]
    pub fn current(agent: &Agent) -> Self {
        Self {
            name: Some(agent.bot.name.clone()),
            handle: Some(agent.bot.handle.clone()),
            description: Some(agent.bot.description.clone().unwrap_or_default()),
            avatar_url: Some(agent.bot.avatar_url.clone().unwrap_or_default()),
            instructions: Some(agent.instructions.clone()),
            channels: Some(AgentChannelSelection {
                channel_scope: agent.channel_scope,
                channel_ids: agent.channel_ids.clone(),
            }),
            mcp: Some(agent.mcp.clone()),
            auto_accept_permissions: Some(agent.auto_accept_permissions.unwrap_or(false)),
            is_coding: Some(agent.is_coding),
        }
    }

    /// What a whole replacement would leave the bot with.
    #[must_use]
    pub fn requested(request: &UpdateAgentRequest) -> Self {
        Self {
            name: Some(request.name.clone()),
            handle: Some(request.handle.clone()),
            description: Some(request.description.clone().unwrap_or_default()),
            avatar_url: Some(request.avatar_url.clone().unwrap_or_default()),
            instructions: Some(request.instructions.clone()),
            channels: Some(AgentChannelSelection {
                channel_scope: request.channel_scope,
                channel_ids: request.channel_ids.clone(),
            }),
            mcp: Some(request.mcp.clone()),
            auto_accept_permissions: Some(request.auto_accept_permissions.unwrap_or(false)),
            is_coding: Some(request.is_coding),
        }
    }

    /// Only the parts whose value differs from `current`.
    #[must_use]
    pub fn differing_from(self, current: &Self) -> Self {
        fn changed<T: PartialEq>(new: Option<T>, old: &Option<T>) -> Option<T> {
            new.filter(|new| Some(new) != old.as_ref())
        }

        Self {
            name: changed(self.name, &current.name),
            handle: changed(self.handle, &current.handle),
            description: changed(self.description, &current.description),
            avatar_url: changed(self.avatar_url, &current.avatar_url),
            instructions: changed(self.instructions, &current.instructions),
            channels: changed(self.channels, &current.channels),
            mcp: changed(self.mcp, &current.mcp),
            auto_accept_permissions: changed(
                self.auto_accept_permissions,
                &current.auto_accept_permissions,
            ),
            is_coding: changed(self.is_coding, &current.is_coding),
        }
    }

    /// Only the parts `named` also has, with the values they have here.
    #[must_use]
    pub fn limited_to(self, named: &Self) -> Self {
        Self {
            name: self.name.filter(|_| named.name.is_some()),
            handle: self.handle.filter(|_| named.handle.is_some()),
            description: self.description.filter(|_| named.description.is_some()),
            avatar_url: self.avatar_url.filter(|_| named.avatar_url.is_some()),
            instructions: self.instructions.filter(|_| named.instructions.is_some()),
            channels: self.channels.filter(|_| named.channels.is_some()),
            mcp: self.mcp.filter(|_| named.mcp.is_some()),
            auto_accept_permissions: self
                .auto_accept_permissions
                .filter(|_| named.auto_accept_permissions.is_some()),
            is_coding: self.is_coding.filter(|_| named.is_coding.is_some()),
        }
    }

    /// The full replacement `agent` becomes once this edit is applied.
    #[must_use]
    pub fn apply_to(self, agent: &Agent) -> UpdateAgentRequest {
        let patch = PatchAgentRequest {
            instructions: self.instructions,
            harness: None,
            default_model: None,
            channels: self.channels,
            mcp: self.mcp,
            auto_accept_permissions: self.auto_accept_permissions,
            is_coding: self.is_coding,
        };
        let mut request = patch.apply_to(agent);
        if let Some(name) = self.name {
            request.name = name;
        }
        if let Some(handle) = self.handle {
            request.handle = handle;
        }
        if self.description.is_some() {
            request.description = self.description;
        }
        if self.avatar_url.is_some() {
            request.avatar_url = self.avatar_url;
        }
        request
    }
}

/// A personal bot to create.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct NewPersonalBot {
    /// Display name.
    pub name: String,
    /// Mention handle.
    pub handle: String,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
    /// Avatar URL.
    #[serde(default)]
    pub avatar_url: Option<String>,
    /// Instructions.
    pub instructions: String,
    /// Where the bot can be mentioned.
    pub channels: AgentChannelSelection,
    /// Which connected apps its sessions get.
    pub mcp: AgentMcpServers,
    /// Whether its sessions approve permission requests without asking.
    #[serde(default)]
    pub auto_accept_permissions: Option<bool>,
    /// Whether it works in a repository.
    pub is_coding: bool,
}

impl From<&CreateAgentRequest> for NewPersonalBot {
    fn from(request: &CreateAgentRequest) -> Self {
        Self {
            name: request.name.clone(),
            handle: request.handle.clone(),
            description: request.description.clone(),
            avatar_url: request.avatar_url.clone(),
            instructions: request.instructions.clone(),
            channels: AgentChannelSelection {
                channel_scope: request.channel_scope,
                channel_ids: request.channel_ids.clone(),
            },
            mcp: request.mcp.clone(),
            auto_accept_permissions: request.auto_accept_permissions,
            is_coding: request.is_coding,
        }
    }
}

impl From<&CreateBotRequest> for NewPersonalBot {
    fn from(request: &CreateBotRequest) -> Self {
        Self {
            name: request.name.clone(),
            handle: request.handle.clone(),
            description: request.description.clone(),
            avatar_url: request.avatar_url.clone(),
            instructions: String::new(),
            channels: AgentChannelSelection {
                channel_scope: AgentChannelScope::All,
                channel_ids: Vec::new(),
            },
            mcp: AgentMcpServers::OwnerConnections,
            auto_accept_permissions: None,
            is_coding: false,
        }
    }
}

impl From<NewPersonalBot> for CreateAgentRequest {
    fn from(bot: NewPersonalBot) -> Self {
        Self {
            team_id: None,
            harness_id: None,
            name: bot.name,
            handle: bot.handle,
            description: bot.description,
            avatar_url: bot.avatar_url,
            instructions: bot.instructions,
            harness: PERSONAL_BOT_HARNESS.to_owned(),
            default_model: PERSONAL_BOT_MODEL.to_owned(),
            channel_scope: bot.channels.channel_scope,
            channel_ids: bot.channels.channel_ids,
            mcp: bot.mcp,
            auto_accept_permissions: bot.auto_accept_permissions,
            is_coding: bot.is_coding,
        }
    }
}

/// What became of a proposal.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    strum::EnumString,
    strum::IntoStaticStr,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ProposalStatus {
    /// Waiting for the owner.
    Pending,
    /// The owner applied it.
    Applied,
    /// The owner rejected it.
    Rejected,
    /// What it changes was changed first, so it can no longer apply.
    Stale,
    /// The owner did not answer in time.
    Expired,
}

/// A change waiting for, or answered by, the owner of the bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotProposal {
    /// Proposal id.
    pub id: Uuid,
    /// The bot to change. Null for a new bot until it is created.
    pub bot_id: Option<BotId>,
    /// The agent whose program asked, when that is known.
    pub proposed_by: Option<BotId>,
    /// The change.
    pub change: ProposedChange,
    /// The values an edit replaces.
    pub previous: Option<BotEdit>,
    /// The name of the skill, routine or channel the change is about.
    pub subject: Option<String>,
    /// What became of it.
    pub status: ProposalStatus,
    /// When it was proposed.
    pub created_at: DateTime<Utc>,
    /// When it can no longer be applied.
    pub expires_at: DateTime<Utc>,
}

/// How a route answers a program that asked for a change only the bot's owner
/// can make. Nothing changed; the change waits as a proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotChangeProposed {
    /// What happened and what to do next.
    pub message: String,
    /// The proposal the owner can apply or reject.
    pub proposal: BotProposal,
}

impl From<BotProposal> for BotChangeProposed {
    fn from(proposal: BotProposal) -> Self {
        Self {
            message: PROPOSED_NOT_APPLIED.to_owned(),
            proposal,
        }
    }
}

/// A proposal to store.
#[derive(Debug, Clone)]
pub struct NewProposal {
    /// The bot's owner.
    pub user_id: RoxUserIdStr<'static>,
    /// The bot to change, none for a new one.
    pub bot_id: Option<BotId>,
    /// The agent whose program asked.
    pub proposed_by: Option<BotId>,
    /// The change.
    pub change: ProposedChange,
    /// The values an edit replaces.
    pub previous: Option<BotEdit>,
    /// The name of what the change is about.
    pub subject: Option<String>,
    /// The version of what the change edits.
    pub object_version: Option<String>,
    /// When it can no longer be applied.
    pub expires_at: DateTime<Utc>,
}

/// A stored proposal with the version it was made against.
#[derive(Debug, Clone)]
pub struct StoredProposal {
    /// The proposal.
    pub proposal: BotProposal,
    /// The version of what the change edits.
    pub object_version: Option<String>,
}

/// The version of a bot's profile and settings a proposal is made against.
#[must_use]
pub fn bot_version(agent: &Agent) -> String {
    agent
        .bot
        .updated_at
        .to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
}

/// A change someone asks for, before it is known whether they may make it.
#[derive(Debug, Clone, Copy)]
pub enum RequestedChange<'a> {
    /// Change part of an agent's settings.
    Configure(BotId, &'a PatchAgentRequest),
    /// Replace an agent.
    Replace(BotId, &'a UpdateAgentRequest),
    /// Change a bot's profile.
    Profile(BotId, &'a PatchBotRequest),
    /// Create an agent.
    CreateAgent(&'a CreateAgentRequest),
    /// Create a bot.
    CreateBot(&'a CreateBotRequest),
    /// Add a bot to a channel.
    JoinChannel(BotId, Uuid),
    /// Delete a bot.
    Delete(BotId),
}

/// The line between what a program may do to a user's personal bots and what
/// only the user may. Every route and tool that changes a bot asks here first.
pub trait BotChangeGate: Send + Sync + 'static {
    /// None when the caller may make the change now. For a program, a change
    /// to a personal bot that its owner has to approve is stored instead, and
    /// one that cannot be proposed fails with [`BotError::OwnerOnly`]. Team
    /// agents, and private agents on other runtimes, are not held back.
    fn hold_for_owner(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        change: RequestedChange<'_>,
    ) -> impl Future<Output = Result<Option<BotProposal>, BotError>> + Send;
}

/// Applying approved changes to personal bots. The caller must have checked
/// that the owner approved them in person.
pub trait PersonalBotChanges: Send + Sync + 'static {
    /// The user's own live personal bot.
    fn personal_bot(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;

    /// Apply an edit made against `version`; [`BotError::ChangedSince`] when
    /// the bot has changed since.
    fn edit_personal_bot(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: BotId,
        edit: BotEdit,
        version: Option<&str>,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;

    /// Add the bot to a channel the user is in.
    fn join_channel(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: BotId,
        channel_id: Uuid,
    ) -> impl Future<Output = Result<(), BotError>> + Send;
}

/// Stored proposals.
pub trait BotProposalRepo: Send + Sync + 'static {
    /// Store a proposal. Asking again for a change that is still waiting
    /// renews that proposal instead of adding another.
    fn save_proposal(
        &self,
        proposal: NewProposal,
    ) -> impl Future<Output = Result<BotProposal, anyhow::Error>> + Send;

    /// One of the user's proposals.
    fn proposal(
        &self,
        user: &RoxUserIdStr<'static>,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<StoredProposal>, anyhow::Error>> + Send;

    /// The user's waiting proposals, newest first. With a bot, those that
    /// change it or that its programs made, and new bots asked for outside any
    /// personal bot's work, which have no other chat to show in.
    fn pending_proposals(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: Option<BotId>,
    ) -> impl Future<Output = Result<Vec<BotProposal>, anyhow::Error>> + Send;

    /// Record the answer to a waiting proposal, and the bot it created. An
    /// applied change is recorded whatever the proposal says by then.
    fn resolve_proposal(
        &self,
        user: &RoxUserIdStr<'static>,
        id: Uuid,
        status: ProposalStatus,
        created_bot: Option<BotId>,
    ) -> impl Future<Output = Result<(), anyhow::Error>> + Send;
}

/// A skill or routine a proposal is about, as it is now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProposalSubject {
    /// Its name, for the owner to recognize it.
    pub name: Option<String>,
    /// Changes whenever what a proposal would change does. None for something
    /// that was never set.
    pub version: Option<String>,
}

/// Turning a bot's skills on once its owner approved it.
#[async_trait::async_trait]
pub trait BotSkillChanges: Send + Sync + 'static {
    /// The skill as it is for the bot now; an error when the user owns no such
    /// bot or can use no such skill.
    async fn skill(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        skill_id: Uuid,
    ) -> Result<ProposalSubject, BotError>;

    /// Turn the skill on. Safe to repeat.
    async fn enable_skill(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        skill_id: Uuid,
    ) -> Result<(), BotError>;
}

/// A change to one of a bot's routines that its owner approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineChange {
    /// Turn it on.
    Enable,
    /// Give it another priority.
    SetPriority(BotRoutinePriority),
}

/// Changing a bot's routines once its owner approved it.
#[async_trait::async_trait]
pub trait BotRoutineChanges: Send + Sync + 'static {
    /// The routine as it is now; an error when it is not one of this bot's.
    async fn routine(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        routine_id: Uuid,
    ) -> Result<ProposalSubject, BotError>;

    /// Make the change as the owner in person. Safe to repeat.
    async fn change_routine(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        routine_id: Uuid,
        change: RoutineChange,
    ) -> Result<(), BotError>;
}

/// Stands in where the routine service is not connected: a routine change can
/// be neither proposed nor applied.
pub struct RoutineChangesUnavailable;

#[async_trait::async_trait]
impl BotRoutineChanges for RoutineChangesUnavailable {
    async fn routine(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        Err(BotError::Unavailable(
            "routines cannot be changed through a proposal here".to_owned(),
        ))
    }

    async fn change_routine(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
        _: RoutineChange,
    ) -> Result<(), BotError> {
        Err(BotError::Unavailable(
            "routines cannot be changed through a proposal here".to_owned(),
        ))
    }
}

/// Stands in where the skill service is not connected: a skill change can be
/// neither proposed nor applied.
pub struct SkillChangesUnavailable;

#[async_trait::async_trait]
impl BotSkillChanges for SkillChangesUnavailable {
    async fn skill(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        Err(BotError::Unavailable(
            "skills cannot be changed through a proposal here".to_owned(),
        ))
    }

    async fn enable_skill(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
    ) -> Result<(), BotError> {
        Err(BotError::Unavailable(
            "skills cannot be changed through a proposal here".to_owned(),
        ))
    }
}

/// Proposals as their owner and the owner's programs use them.
#[async_trait::async_trait]
pub trait BotProposals: Send + Sync + 'static {
    /// Propose turning on a skill or routine, or a routine's priority.
    async fn propose(
        &self,
        user: RoxUserIdStr<'static>,
        proposed_by: Option<BotId>,
        bot_id: BotId,
        request: ProposeBotChangeRequest,
    ) -> Result<BotProposal, BotError>;

    /// The proposals waiting for the user; see
    /// [`BotProposalRepo::pending_proposals`].
    async fn pending(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: Option<BotId>,
    ) -> Result<Vec<BotProposal>, BotError>;

    /// Make the proposed change. Only the owner in person may. Applying an
    /// applied proposal again changes nothing.
    async fn apply(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        id: Uuid,
    ) -> Result<BotProposal, BotError>;

    /// Turn the proposal down. Only the owner in person may.
    async fn reject(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        id: Uuid,
    ) -> Result<BotProposal, BotError>;
}

/// Why a proposal could not be answered.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProposalRefusal {
    /// What it changes was changed after it was proposed.
    #[error("this was changed after the proposal was made, so the proposal no longer applies")]
    Stale {
        /// The bot's present values of what the proposal would have edited.
        current: Option<BotEdit>,
    },
    /// It was answered before, or its time ran out.
    #[error("this proposal is no longer waiting for an answer")]
    Closed(ProposalStatus),
}
