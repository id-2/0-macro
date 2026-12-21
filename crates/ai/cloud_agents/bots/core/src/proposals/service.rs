//! Answering proposals.

use std::sync::Arc;

use super::*;
use crate::ports::BotService;

/// Stores proposals and carries out the ones the owner applies.
pub struct BotProposalService<Bots, Repo> {
    bots: Bots,
    repo: Repo,
    skills: Arc<dyn BotSkillChanges>,
    routines: Arc<dyn BotRoutineChanges>,
}

impl<Bots, Repo> BotProposalService<Bots, Repo> {
    /// Compose the services a proposal's change belongs to.
    pub fn new(
        bots: Bots,
        repo: Repo,
        skills: Arc<dyn BotSkillChanges>,
        routines: Arc<dyn BotRoutineChanges>,
    ) -> Self {
        Self {
            bots,
            repo,
            skills,
            routines,
        }
    }
}

fn require_owner(caller: BotCaller) -> Result<(), BotError> {
    match caller {
        BotCaller::Owner => Ok(()),
        BotCaller::Program { .. } => Err(BotError::OwnerOnly(
            "Only the owner of a bot can answer its proposals. Tell them it is waiting in the bot's chat.",
        )),
    }
}

fn not_found() -> BotError {
    BotError::NotFound("proposal not found".to_owned())
}

/// The bot a stored change is about.
fn target(proposal: &BotProposal) -> Result<BotId, BotError> {
    proposal
        .bot_id
        .ok_or_else(|| BotError::Repo(anyhow::anyhow!("proposal {} names no bot", proposal.id)))
}

impl<Bots, Repo> BotProposalService<Bots, Repo>
where
    Bots: BotService + PersonalBotChanges,
    Repo: BotProposalRepo,
{
    async fn stored(
        &self,
        user: &RoxUserIdStr<'static>,
        id: Uuid,
    ) -> Result<StoredProposal, BotError> {
        self.repo.proposal(user, id).await?.ok_or_else(not_found)
    }

    /// Carry the change out, returning the bot it created.
    async fn carry_out(
        &self,
        user: &RoxUserIdStr<'static>,
        stored: &StoredProposal,
    ) -> Result<Option<BotId>, BotError> {
        let proposal = &stored.proposal;
        let version = stored.object_version.as_deref();
        match &proposal.change {
            ProposedChange::EditBot(edit) => {
                self.bots
                    .edit_personal_bot(user.clone(), target(proposal)?, edit.clone(), version)
                    .await?;
            }
            ProposedChange::CreateBot(bot) => {
                let created = self
                    .bots
                    .create_agent(user.clone(), bot.clone().into())
                    .await?;
                return Ok(Some(created.bot.id));
            }
            ProposedChange::JoinChannel { channel_id } => {
                self.bots
                    .join_channel(user.clone(), target(proposal)?, *channel_id)
                    .await?;
            }
            ProposedChange::EnableSkill { skill_id } => {
                let bot_id = target(proposal)?;
                let now = self.skills.skill(user, bot_id, *skill_id).await?;
                require_version(&now, version)?;
                self.skills.enable_skill(user, bot_id, *skill_id).await?;
            }
            ProposedChange::EnableRoutine { routine_id } => {
                self.change_routine(user, proposal, version, *routine_id, RoutineChange::Enable)
                    .await?;
            }
            ProposedChange::SetRoutinePriority {
                routine_id,
                priority,
            } => {
                let change = RoutineChange::SetPriority(*priority);
                self.change_routine(user, proposal, version, *routine_id, change)
                    .await?;
            }
        }
        Ok(None)
    }

    async fn change_routine(
        &self,
        user: &RoxUserIdStr<'static>,
        proposal: &BotProposal,
        version: Option<&str>,
        routine_id: Uuid,
        change: RoutineChange,
    ) -> Result<(), BotError> {
        let bot_id = target(proposal)?;
        let now = self.routines.routine(user, bot_id, routine_id).await?;
        require_version(&now, version)?;
        self.routines
            .change_routine(user, bot_id, routine_id, change)
            .await
    }

    /// Close a proposal whose object changed, and say what the object is now.
    async fn close_stale(
        &self,
        user: &RoxUserIdStr<'static>,
        proposal: &BotProposal,
    ) -> Result<BotError, BotError> {
        self.repo
            .resolve_proposal(user, proposal.id, ProposalStatus::Stale, None)
            .await?;
        let current = match &proposal.change {
            ProposedChange::EditBot(edit) => {
                let agent = self
                    .bots
                    .personal_bot(user.clone(), target(proposal)?)
                    .await?;
                Some(BotEdit::current(&agent).limited_to(edit))
            }
            _ => None,
        };
        Ok(BotError::Proposal(Box::new(ProposalRefusal::Stale {
            current,
        })))
    }
}

fn require_version(now: &ProposalSubject, proposed: Option<&str>) -> Result<(), BotError> {
    if now.version.as_deref() == proposed {
        Ok(())
    } else {
        Err(BotError::ChangedSince)
    }
}

#[async_trait::async_trait]
impl<Bots, Repo> BotProposals for BotProposalService<Bots, Repo>
where
    Bots: BotService + PersonalBotChanges,
    Repo: BotProposalRepo,
{
    async fn propose(
        &self,
        user: RoxUserIdStr<'static>,
        proposed_by: Option<BotId>,
        bot_id: BotId,
        request: ProposeBotChangeRequest,
    ) -> Result<BotProposal, BotError> {
        self.bots.personal_bot(user.clone(), bot_id).await?;
        let subject = match &request {
            ProposeBotChangeRequest::EnableSkill { skill_id } => {
                self.skills.skill(&user, bot_id, *skill_id).await?
            }
            ProposeBotChangeRequest::EnableRoutine { routine_id }
            | ProposeBotChangeRequest::SetRoutinePriority { routine_id, .. } => {
                self.routines.routine(&user, bot_id, *routine_id).await?
            }
        };
        let proposal = NewProposal {
            user_id: user,
            bot_id: Some(bot_id),
            proposed_by,
            change: request.into(),
            previous: None,
            subject: subject.name,
            object_version: subject.version,
            expires_at: Utc::now() + PROPOSAL_LIFETIME,
        };
        Ok(self.repo.save_proposal(proposal).await?)
    }

    async fn pending(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: Option<BotId>,
    ) -> Result<Vec<BotProposal>, BotError> {
        Ok(self.repo.pending_proposals(&user, bot_id).await?)
    }

    async fn apply(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        id: Uuid,
    ) -> Result<BotProposal, BotError> {
        require_owner(caller)?;
        let stored = self.stored(&user, id).await?;
        match stored.proposal.status {
            ProposalStatus::Pending => {}
            ProposalStatus::Applied => return Ok(stored.proposal),
            closed => {
                return Err(BotError::Proposal(Box::new(ProposalRefusal::Closed(
                    closed,
                ))));
            }
        }

        let refusal = match self.carry_out(&user, &stored).await {
            Ok(created_bot) => {
                self.repo
                    .resolve_proposal(&user, id, ProposalStatus::Applied, created_bot)
                    .await?;
                return Ok(self.stored(&user, id).await?.proposal);
            }
            Err(refusal) => refusal,
        };

        // A second tap finds the change made: its version moved, or its handle
        // was taken by the bot the first tap created.
        let now = self.stored(&user, id).await?.proposal;
        if now.status == ProposalStatus::Applied {
            return Ok(now);
        }
        if matches!(refusal, BotError::ChangedSince) {
            return Err(self.close_stale(&user, &now).await?);
        }
        Err(refusal)
    }

    async fn reject(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        id: Uuid,
    ) -> Result<BotProposal, BotError> {
        require_owner(caller)?;
        self.stored(&user, id).await?;
        self.repo
            .resolve_proposal(&user, id, ProposalStatus::Rejected, None)
            .await?;
        let proposal = self.stored(&user, id).await?.proposal;
        if proposal.status == ProposalStatus::Applied {
            return Err(BotError::Proposal(Box::new(ProposalRefusal::Closed(
                ProposalStatus::Applied,
            ))));
        }
        Ok(proposal)
    }
}
