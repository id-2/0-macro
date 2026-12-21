//! Each bot's own selection from its owner's skills.

use std::collections::HashSet;

use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::SkillServiceImpl;
use crate::model::{BotSkill, SkillError, SkillSetCaller, SkillSetError, SkillSummary};
use crate::ports::{BotSkillSetService, SkillLister, SkillReader, SkillSearcher};

impl<S, L, R> SkillServiceImpl<S, L, R> {
    /// The skills turned off for the acting bot. A failed read is an error,
    /// never an empty set: the bot must not get back what its owner took away.
    pub(super) async fn acting_turned_off(&self) -> Result<HashSet<Uuid>, SkillError> {
        let Some(bot) = self.skill_sets.acting else {
            return Ok(HashSet::new());
        };
        self.skill_sets
            .repo
            .turned_off(bot)
            .await
            .map_err(|error| SkillError::SkillSetUnavailable(error.into()))
    }

    pub(super) async fn leave_out_turned_off(
        &self,
        skills: &mut Vec<SkillSummary>,
    ) -> Result<(), SkillError> {
        let turned_off = self.acting_turned_off().await?;
        skills.retain(|skill| !turned_off.contains(&skill.document_id));
        Ok(())
    }

    async fn require_owner(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<(), SkillSetError> {
        if self.skill_sets.repo.owns_bot(owner, bot).await? {
            Ok(())
        } else {
            Err(SkillSetError::BotNotFound)
        }
    }
}

impl<S, L, R> BotSkillSetService for SkillServiceImpl<S, L, R>
where
    S: SkillSearcher + Clone,
    L: SkillLister + Clone,
    R: SkillReader + Clone,
{
    fn for_bot(&self, bot: BotId) -> Self {
        let mut service = self.clone();
        // First-party bots have no owner to choose their skills.
        service.skill_sets.acting = (!bot_id::is_system_bot(bot)).then_some(bot);
        service
    }

    async fn turned_off(&self) -> Result<HashSet<Uuid>, SkillError> {
        self.acting_turned_off().await
    }

    #[tracing::instrument(skip(self), err)]
    async fn skill_set(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<Vec<BotSkill>, SkillSetError> {
        self.require_owner(owner, bot).await?;
        self.skill_sets.repo.entries(bot).await
    }

    #[tracing::instrument(skip(self), err)]
    async fn set_skill(
        &self,
        owner: &RoxUserIdStr<'_>,
        caller: SkillSetCaller,
        bot: BotId,
        skill_id: Uuid,
        enabled: bool,
    ) -> Result<BotSkill, SkillSetError> {
        self.require_owner(owner, bot).await?;
        if enabled && caller == SkillSetCaller::Program {
            return Err(SkillSetError::EnableNeedsOwner {
                bot_id: bot,
                skill_id,
            });
        }

        // A mistyped id must not look like a skill that is now off.
        self.find_skill(owner, skill_id).await?;
        self.skill_sets.repo.set(bot, skill_id, enabled).await
    }
}
