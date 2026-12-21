//! Bot ports.

use super::models::{
    Agent, AuthenticatedBot, Bot, BotChannel, BotChannelListCaller, BotId, BotOwner,
    BotOwnerProfile, BotProfile, BotToken, BotTokenCandidate, ChannelBot, CreateAgentRequest,
    CreateBotRequest, CreateBotTokenRequest, CreateBotTokenResponse, CreateChannelScopedBotRequest,
    CreateChannelScopedBotResponse, DefaultBotClaim, DefaultBotStatus, DeletedHarnessAgents,
    HarnessFacts, HarnessId, MAX_PERSONAL_BOTS, PatchAgentRequest, PatchBotRequest, ReplacedAgent,
    UpdateAgentRequest,
};
use crate::proposals::{NewPersonalBot, ProposalRefusal};
use ai_toolset::action_policy::Wording;
use bearer_token::HashedBotToken;
use chrono::{DateTime, Utc};
use entity_access_core::models::{EntityAccessReceipt, MemberParticipantRole};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use std::{collections::HashMap, future::Future};
use uuid::Uuid;

/// Bot repository.
#[cfg_attr(any(test, feature = "test-utils"), mockall::automock(type Err = anyhow::Error;))]
pub trait BotRepo: Send + Sync + 'static {
    /// Repository error.
    type Err: Into<anyhow::Error> + Send;

    /// Create an owned agent and its selected channel memberships atomically,
    /// with `has_agent` enabled. A personal bot past its owner's limit, or
    /// with a handle that is taken, fails with [`PersonalBotRefusal`].
    fn create_agent(
        &self,
        owner: BotOwner,
        created_by: RoxUserIdStr<'static>,
        req: CreateAgentRequest,
    ) -> impl Future<Output = Result<Agent, Self::Err>> + Send;

    /// Replace an owned agent and its selected channel memberships atomically,
    /// enabling `has_agent` even if it was previously disabled. Making it a
    /// personal bot, or giving a personal bot a new handle, is checked as
    /// [`Self::create_agent`] is.
    /// The direct agent conversations it takes part in are not among them and
    /// are left as they are.
    ///
    /// With `expected`, the bot's `updated_at` must still be that, or the
    /// update fails with [`BotError::ChangedSince`].
    fn update_agent(
        &self,
        bot_id: BotId,
        owner: BotOwner,
        req: UpdateAgentRequest,
        expected: Option<DateTime<Utc>>,
    ) -> impl Future<Output = Result<Option<ReplacedAgent>, Self::Err>> + Send;

    /// Create a personal bot of `user_id` under the id `bot_id`, checked as
    /// [`Self::create_agent`] is, unless that id is in use. Concurrent
    /// requests create one.
    fn create_personal_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: CreateAgentRequest,
    ) -> impl Future<Output = Result<KeyedCreation, Self::Err>> + Send;

    /// Give `user_id` their default bot, created from `req` for the language
    /// they read, with a free handle, unless they were given one before or
    /// already have a personal bot. Concurrent requests create one.
    fn claim_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
        req: fn(Wording) -> CreateAgentRequest,
    ) -> impl Future<Output = Result<DefaultBotClaim, Self::Err>> + Send;

    /// Record that nothing is left to do for the user's default bot.
    fn complete_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;

    /// Name `user_id`'s default bot `name`, unless anything about it was
    /// changed since it was created. Returns the bot, and when it was renamed,
    /// if it was.
    fn rename_untouched_default_bot(
        &self,
        user_id: &RoxUserIdStr<'static>,
        name: &str,
    ) -> impl Future<Output = Result<Option<(BotId, DateTime<Utc>)>, Self::Err>> + Send;

    /// List active agents the caller can manage or start a managed session as.
    ///
    /// Own and team-owned agents are included, plus selected-channel agents
    /// installed in a channel the caller belongs to — the same personas they
    /// can `@` mention there. A direct agent conversation is not such a
    /// channel.
    fn list_manageable_agents(
        &self,
        caller: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Vec<Agent>, Self::Err>> + Send;

    /// Check whether the caller is an active member of every supplied channel.
    /// A direct agent conversation never counts: it is not a channel to select.
    fn user_has_channels(
        &self,
        caller: RoxUserIdStr<'static>,
        channel_ids: &[Uuid],
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Create an owned bot.
    fn create_owned_bot(
        &self,
        owner: BotOwner,
        created_by: RoxUserIdStr<'static>,
        req: CreateBotRequest,
    ) -> impl Future<Output = Result<Bot, Self::Err>> + Send;

    /// Create an owned bot, add it to a channel, and persist a hashed token atomically.
    fn create_channel_scoped_bot(
        &self,
        owner: BotOwner,
        created_by: RoxUserIdStr<'static>,
        channel_id: Uuid,
        token: HashedBotToken,
        req: CreateChannelScopedBotRequest,
    ) -> impl Future<Output = Result<(Bot, BotToken), Self::Err>> + Send;

    /// List active bots manageable by a caller.
    fn list_manageable_bots(
        &self,
        caller: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Vec<Bot>, Self::Err>> + Send;

    /// Get an active bot by id.
    fn get_bot(&self, bot_id: BotId)
    -> impl Future<Output = Result<Option<Bot>, Self::Err>> + Send;

    /// Get presentation profiles for the requested bots.
    ///
    /// Historical profiles remain available after a bot is soft-deleted.
    fn get_bot_profiles(
        &self,
        bot_ids: &[BotId],
    ) -> impl Future<Output = Result<HashMap<BotId, BotProfile>, Self::Err>> + Send;

    /// Load owner profiles, including soft-deleted rows.
    fn get_owner_profiles(
        &self,
        bot_ids: &[BotId],
    ) -> impl Future<Output = Result<HashMap<BotId, BotOwnerProfile>, Self::Err>> + Send;

    /// Users who see the bot's name and picture: its owner, its team's
    /// members, and the people in the channels it takes part in. For a
    /// deleted bot, those channels are the ones its deletion removed it from.
    fn bot_audience(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Vec<RoxUserIdStr<'static>>, Self::Err>> + Send;

    /// Get an active persisted agent by bot id. Its channels are the ones it
    /// was put in, without the direct agent conversations it takes part in.
    fn get_agent(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Option<Agent>, Self::Err>> + Send;

    /// Whether a persisted bot is a personal one, soft-deleted bots included.
    /// None when no bot has the id.
    fn is_personal(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Option<bool>, Self::Err>> + Send;

    /// Check team membership.
    fn user_has_team(
        &self,
        caller: RoxUserIdStr<'static>,
        team_id: Uuid,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Whether a team's every member may use a harness.
    fn harness_granted_to_team(
        &self,
        harness_id: HarnessId,
        team_id: Uuid,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Whether a user may run agents on a harness: its owner, or a user through
    /// a live grant. Readers may not.
    fn user_may_use_harness(
        &self,
        harness_id: HarnessId,
        user_id: &str,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Get the permission capabilities of an active registered harness.
    fn get_harness_facts(
        &self,
        harness_id: HarnessId,
    ) -> impl Future<Output = Result<Option<HarnessFacts>, Self::Err>> + Send;

    /// Check whether a bot is an active channel participant. A direct agent
    /// conversation counts: a mention in one of its threads still reaches
    /// the persona.
    fn bot_active_in_channel(
        &self,
        channel_id: Uuid,
        bot_id: BotId,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Check whether a bot may post in a channel on its own: it is an active
    /// participant, and the channel is not a direct agent conversation. Its
    /// owner or any member of its team holds the bot's tokens, not just the
    /// person a direct conversation is with.
    fn bot_may_post_in_channel(
        &self,
        channel_id: Uuid,
        bot_id: BotId,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Whether the user and bot share at least one active channel, other than a
    /// direct agent conversation: only the people a persona already serves
    /// have one, so it never makes the persona available.
    fn user_shares_channel_with_bot(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Check whether a user is an administrator or owner of a team.
    fn user_can_administer_team(
        &self,
        caller: RoxUserIdStr<'static>,
        team_id: Uuid,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Check whether a user owns a team.
    fn user_owns_team(
        &self,
        caller: RoxUserIdStr<'static>,
        team_id: Uuid,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Patch an active bot. A personal bot's new handle is checked as
    /// [`Self::create_agent`] does.
    fn patch_bot(
        &self,
        bot_id: BotId,
        req: PatchBotRequest,
    ) -> impl Future<Output = Result<Option<Bot>, Self::Err>> + Send;

    /// Soft-delete an active bot and take it out of its channels, returning
    /// the channels it left, or `None` when no active bot has that id. A
    /// user's own bot is recorded as being deleted until what it kept
    /// elsewhere is removed; its proposals go at once.
    fn delete_bot(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Option<Vec<Uuid>>, Self::Err>> + Send;

    /// Soft-delete every active agent bound to `harness` in one transaction,
    /// returning the deleted bots, their owners and the channels they left.
    fn delete_harness_agents(
        &self,
        harness: HarnessId,
    ) -> impl Future<Output = Result<DeletedHarnessAgents, Self::Err>> + Send;

    /// The stored names of the channels that exist among `channel_ids`
    /// (`None` for a channel without one, such as a direct message).
    fn channel_names(
        &self,
        channel_ids: &[Uuid],
    ) -> impl Future<Output = Result<Vec<(Uuid, Option<String>)>, Self::Err>> + Send;

    /// Add bot reach to a channel.
    fn add_bot_to_channel(
        &self,
        channel_id: Uuid,
        bot_id: BotId,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;

    /// Remove bot reach from a channel. A direct agent conversation keeps its
    /// persona, so removing it from one finds nothing to remove.
    fn remove_bot_from_channel(
        &self,
        channel_id: Uuid,
        bot_id: BotId,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// List active channels containing a bot, without the direct agent
    /// conversations it takes part in.
    fn list_bot_channels(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Vec<BotChannel>, Self::Err>> + Send;

    /// List active bots in a channel.
    fn list_channel_bots(
        &self,
        channel_id: Uuid,
    ) -> impl Future<Output = Result<Vec<ChannelBot>, Self::Err>> + Send;

    /// Persist a hashed token. The raw secret must not be passed here.
    fn create_token(
        &self,
        bot_id: BotId,
        token: HashedBotToken,
        req: CreateBotTokenRequest,
    ) -> impl Future<Output = Result<BotToken, Self::Err>> + Send;

    /// List active token metadata.
    fn list_tokens(
        &self,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Vec<BotToken>, Self::Err>> + Send;

    /// Revoke a token.
    fn revoke_token(
        &self,
        bot_id: BotId,
        token_id: Uuid,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;

    /// Lookup a token candidate by hashing the presented raw token.
    fn token_candidate(
        &self,
        token: &str,
    ) -> impl Future<Output = Result<Option<BotTokenCandidate>, Self::Err>> + Send;

    /// Lookup a channel-scoped token candidate by hashing the presented raw token.
    /// A direct agent conversation accepts no token.
    fn channel_token_candidate(
        &self,
        channel_id: Uuid,
        token: &str,
    ) -> impl Future<Output = Result<Option<BotTokenCandidate>, Self::Err>> + Send;

    /// Mark a token as used.
    fn mark_token_used(&self, token_id: Uuid)
    -> impl Future<Output = Result<(), Self::Err>> + Send;
}

/// What became of creating a personal bot under an id its caller chose.
#[derive(Debug, Clone)]
pub enum KeyedCreation {
    /// It was created now.
    Created(Agent),
    /// The user's live bot already had the id.
    Existing(Agent),
    /// The id belongs to a deleted bot or to one that is not the user's.
    IdTaken,
}

/// Creating a personal bot under an id its caller chose, so that repeating an
/// operation finds the bot it already made.
///
/// Trusted in-process callers only: no route may take the id from a request.
pub trait KeyedPersonalBots: Send + Sync + 'static {
    /// The user's personal bot `bot_id`, created from `bot` when there is
    /// none. A bot that exists is returned as it is now. An id that was used
    /// for another bot, or for one since deleted, is [`BotError::NotFound`].
    fn create_personal_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
        bot_id: BotId,
        bot: NewPersonalBot,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;
}

/// Durable record of who has been given their default bot.
pub trait DefaultBotRecords: Send + Sync + 'static {
    /// Give the user their default bot unless they were given one before or
    /// already have a personal bot, and say what is left to finish.
    fn claim_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<DefaultBotClaim, BotError>> + Send;

    /// Record that nothing is left to do for the user's default bot.
    fn complete_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<(), BotError>> + Send;

    /// Name the user's default bot in `language`, a BCP 47 tag. One its owner
    /// renamed or edited stays as it is, and so does the handle of any.
    fn name_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
        language: &str,
    ) -> impl Future<Output = Result<(), BotError>> + Send;
}

/// Gives every user a personal bot to start with.
#[async_trait::async_trait]
pub trait DefaultBots: Send + Sync + 'static {
    /// Make sure the user was given their default bot and that each of their
    /// personal bots has a pinned direct chat. Safe to repeat: it finishes
    /// what an earlier call left undone, and never recreates a deleted bot.
    async fn ensure_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> Result<DefaultBotStatus, BotError>;
}

/// Eligibility for private conversations with an agent persona.
pub trait AgentDmEligibility: Send + Sync + 'static {
    /// Require a runnable persona owned by the caller or their current team.
    /// Channel placement does not confer or restrict private DM eligibility.
    fn authorize_agent_dm(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<(), BotError>> + Send;
}

/// Bot service.
#[cfg_attr(feature = "test-utils", mockall::automock)]
pub trait BotService: Send + Sync + 'static {
    /// Create an agent owned by the caller or a team they administer.
    fn create_agent(
        &self,
        caller: RoxUserIdStr<'static>,
        req: CreateAgentRequest,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;

    /// Replace the editable configuration of a manageable agent.
    fn update_agent(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: UpdateAgentRequest,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;

    /// A live agent the caller may change: their own, or their team's. For
    /// settings kept beside the agent, such as its API key.
    fn manageable_agent(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;

    /// Change part of a manageable agent's instructions or settings, keeping
    /// everything the patch leaves unnamed - owner and profile included.
    fn patch_agent(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: PatchAgentRequest,
    ) -> impl Future<Output = Result<Agent, BotError>> + Send;

    /// List agents the caller can manage or start a managed session as.
    fn list_agents(
        &self,
        caller: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Vec<Agent>, BotError>> + Send;

    /// Create a bot owned by the caller or a team they administer.
    fn create_bot(
        &self,
        caller: RoxUserIdStr<'static>,
        req: CreateBotRequest,
    ) -> impl Future<Output = Result<Bot, BotError>> + Send;

    /// Create a bot owned by the caller or a team they administer and scoped to a channel.
    fn create_channel_scoped_bot(
        &self,
        caller: RoxUserIdStr<'static>,
        channel_id: Uuid,
        req: CreateChannelScopedBotRequest,
    ) -> impl Future<Output = Result<CreateChannelScopedBotResponse, BotError>> + Send;

    /// List bots manageable by the caller.
    fn list_bots(
        &self,
        caller: RoxUserIdStr<'static>,
    ) -> impl Future<Output = Result<Vec<Bot>, BotError>> + Send;

    /// Get a manageable bot.
    fn get_bot(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Bot, BotError>> + Send;

    /// Load owner profiles in request order.
    fn get_owner_profiles(
        &self,
        ids: &[BotId],
    ) -> impl Future<Output = Result<Vec<BotOwnerProfile>, BotError>> + Send;

    /// Get the authenticated bot's own record.
    fn get_self(&self, bot_id: BotId) -> impl Future<Output = Result<Bot, BotError>> + Send;

    /// Patch a manageable bot.
    fn patch_bot(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: PatchBotRequest,
    ) -> impl Future<Output = Result<Bot, BotError>> + Send;

    /// Delete a manageable bot.
    fn delete_bot(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<(), BotError>> + Send;

    /// Add an owned/team-available bot to a channel.
    fn add_bot_to_channel(
        &self,
        access: EntityAccessReceipt<MemberParticipantRole>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<(), BotError>> + Send;

    /// Remove a bot from a channel.
    fn remove_bot_from_channel(
        &self,
        caller: RoxUserIdStr<'static>,
        channel_id: Uuid,
        bot_id: BotId,
    ) -> impl Future<Output = Result<(), BotError>> + Send;

    /// List active channels containing a manageable bot, the calling bot itself,
    /// or a bot requested by an authenticated internal service.
    fn list_bot_channels(
        &self,
        caller: BotChannelListCaller,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Vec<BotChannel>, BotError>> + Send;

    /// List channel bots.
    fn list_channel_bots(
        &self,
        channel_id: Uuid,
    ) -> impl Future<Output = Result<Vec<ChannelBot>, BotError>> + Send;

    /// Create a token for a manageable bot.
    fn create_token(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: CreateBotTokenRequest,
    ) -> impl Future<Output = Result<CreateBotTokenResponse, BotError>> + Send;

    /// List token metadata for a manageable bot.
    fn list_tokens(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> impl Future<Output = Result<Vec<BotToken>, BotError>> + Send;

    /// Revoke a token for a manageable bot.
    fn revoke_token(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
        token_id: Uuid,
    ) -> impl Future<Output = Result<(), BotError>> + Send;

    /// Ensure that a bot may post in a channel on its own: it is an active
    /// participant, and the channel is not a direct agent conversation.
    fn ensure_bot_in_channel(
        &self,
        bot_id: BotId,
        channel_id: Uuid,
    ) -> impl Future<Output = Result<(), BotError>> + Send;

    /// Authorize an autonomous bot's channel messages using its active channel
    /// membership alone. The receipt names no acting user and reaches no other entity.
    /// A direct agent conversation authorizes none, and is refused as a
    /// channel the bot is not in.
    fn channel_message_access(
        &self,
        bot_id: BotId,
        channel_id: Uuid,
    ) -> impl Future<
        Output = Result<EntityAccessReceipt<messages_core::service::MessageWrite>, BotError>,
    > + Send;

    /// Authenticate a raw bearer token.
    fn authenticate_token(
        &self,
        token: &str,
    ) -> impl Future<Output = Result<AuthenticatedBot, BotError>> + Send;

    /// Authenticate a raw bot token scoped to a channel.
    fn authenticate_channel_token(
        &self,
        channel_id: Uuid,
        token: &str,
    ) -> impl Future<Output = Result<AuthenticatedBot, BotError>> + Send;
}

/// Whether a connector catalog slug is one an agent may pin.
///
/// The catalog is Pipedream's app directory plus the apps overlaid onto the
/// native MCP stack. `Ok(false)` is a definite miss. `Err` means the catalog
/// could not be asked, and the slug must not be stored.
pub trait McpAppCatalog: Send + Sync + 'static {
    /// `true` when `slug` is a connectable catalog app.
    fn is_connectable_app(&self, slug: &str)
    -> impl Future<Output = Result<bool, BotError>> + Send;
}

/// Every bot a team has owned, for removing the team.
///
/// `bots.team_id` is the only link from a team bot to its team, and it
/// cascades when the team row is deleted, so ask before deleting the team.
pub trait TeamBotRoster: Send + Sync + 'static {
    /// The bots of `team_id` in id order, soft-deleted bots included. An
    /// unknown team has none.
    fn team_bot_ids(
        &self,
        team_id: Uuid,
    ) -> impl Future<Output = Result<Vec<BotId>, Report>> + Send;
}

/// Pushes a bot's current profile to the people who see it, so their open
/// views show its new name and picture without a reload.
pub trait BotProfilePublisher: Send + Sync + 'static {
    /// Send `profile` to every user in `recipients`.
    fn publish_profile(
        &self,
        profile: BotOwnerProfile,
        recipients: Vec<RoxUserIdStr<'static>>,
    ) -> impl Future<Output = Result<(), Report>> + Send;
}

/// The harness an agent was being bound to was deleted first, e.g. by its
/// Macro computer's release. Repositories return it inside their error.
#[derive(Debug, thiserror::Error)]
#[error("that runtime was removed; choose another one")]
pub struct HarnessRemoved;

/// Why a personal bot was not saved. Repositories return it inside their error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PersonalBotRefusal {
    /// The owner has as many personal bots as one person may.
    #[error(
        "you already have {MAX_PERSONAL_BOTS} or more personal bots; delete one to create another"
    )]
    LimitReached,
    /// Another personal bot of the owner, or a bot of their team, has it.
    #[error("that handle is already taken")]
    HandleTaken,
}

/// Bot service error.
#[derive(Debug, thiserror::Error)]
pub enum BotError {
    /// Bad request.
    #[error("{0}")]
    BadRequest(String),
    /// Not found.
    #[error("{0}")]
    NotFound(String),
    /// Unauthorized.
    #[error("unauthorized")]
    Unauthorized,
    /// The harness is an agent teammate's computer. People message the agent;
    /// no other agent runs there.
    #[error("This computer belongs to an agent teammate. Message them instead.")]
    AgentTeammateComputer,
    /// A personal bot broke its owner's limit or took a handle in use.
    #[error(transparent)]
    PersonalBotRefused(PersonalBotRefusal),
    /// Only the bot's owner in person may do this, and it cannot be proposed.
    #[error("{0}")]
    OwnerOnly(&'static str),
    /// The bot, skill or routine is no longer what the change was made for.
    /// Repositories return it inside their error.
    #[error("this was changed in the meantime")]
    ChangedSince,
    /// A proposal cannot be answered.
    #[error(transparent)]
    Proposal(Box<ProposalRefusal>),
    /// The MCP app directory could not answer, so a slug was not stored.
    #[error("{0}")]
    Unavailable(String),
    /// Repository error.
    #[error(transparent)]
    Repo(#[from] anyhow::Error),
}

/// Trusted deletion of the agents bound to a harness that is going away, so
/// none is left pointing at a machine that no longer exists.
///
/// Trusted in-process callers only (the hosted runtime control plane): it
/// checks no caller and must never back a route.
pub trait HarnessAgentDeletion: Send + Sync {
    /// Delete every agent bound to `harness`, recording `actor` as the user
    /// on whose behalf they went. Returns how many were deleted; none is fine.
    fn delete_harness_agents(
        &self,
        actor: RoxUserIdStr<'static>,
        harness: HarnessId,
    ) -> impl Future<Output = Result<usize, BotError>> + Send;
}

/// Trusted runtime-routing lookups for agent harness assignments.
pub trait HarnessAssignments: Send + Sync {
    /// Lookup the registered harness selected by an agent.
    fn harness_for(
        &self,
        bot: BotId,
    ) -> impl Future<Output = Result<Option<HarnessId>, Self::Err>> + Send;
    /// List every agent assigned to a harness, including retired bots.
    fn bots_on_harness(
        &self,
        harness: HarnessId,
    ) -> impl Future<Output = Result<Vec<BotId>, Self::Err>> + Send;
    /// Persistence failure.
    type Err: std::error::Error + Send + Sync + 'static;
}
