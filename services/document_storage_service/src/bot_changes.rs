//! Answering proposals to change a personal bot, and pausing and deleting it,
//! over the services that hold what the bot has.

use std::{sync::Arc, time::Duration};

use agent_session_core::tool_actions::SessionActions;
use agent_session_outbound::bot_runs::BotSessionRuns;
use bot_id::BotId;
use bots_core::{
    lifecycle::{BotCleanupStep, BotLifecycle, BotLifecycleService, NoBotRoutines},
    ports::BotError,
    proposals::{
        BotProposalService, BotProposals, BotSkillChanges, ProposalSubject,
        RoutineChangesUnavailable,
    },
};
use bots_outbound::pg_bots_repo::PgBotsRepo;
use memory_core::BotMemoryRepo;
use memory_outbound::pg_memory_repo::PgMemoryRepo;
use rox_user_id::user_id::RoxUserIdStr;
use skills_core::{
    model::{SkillError, SkillSetCaller, SkillSetError},
    ports::{BotSkillSetRepo, BotSkillSetService},
};
use skills_outbound::pg_bot_skill_sets::PgBotSkillSets;
use sqlx::PgPool;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::api::context::DssBotService;

#[cfg(test)]
mod test;

/// How often deletions that stopped part way are taken up again.
const DELETION_SWEEP_INTERVAL: Duration = Duration::from_secs(60);

/// What the bot routes need beyond the bot service itself.
pub(crate) struct BotChanges {
    pub(crate) proposals: Arc<dyn BotProposals>,
    pub(crate) lifecycle: Arc<dyn BotLifecycle>,
}

/// Compose them. A domain that keeps something for a bot adds its step here.
pub(crate) fn compose<Skills: BotSkillSetService>(
    db: &PgPool,
    bots: DssBotService,
    skills: Arc<Skills>,
    sessions: Arc<dyn SessionActions>,
) -> BotChanges {
    let repo = PgBotsRepo::new(db.clone());
    let cleanup: Vec<Arc<dyn BotCleanupStep>> = vec![
        Arc::new(BotMemoryCleanup(PgMemoryRepo::new(db.clone()))),
        Arc::new(BotSkillCleanup(Arc::new(PgBotSkillSets::new(db.clone())))),
    ];
    BotChanges {
        proposals: Arc::new(BotProposalService::new(
            bots.clone(),
            repo.clone(),
            Arc::new(ApprovedSkills(skills)),
            Arc::new(RoutineChangesUnavailable),
        )),
        lifecycle: Arc::new(BotLifecycleService::new(
            bots,
            repo,
            Arc::new(BotSessionRuns::new(db.clone(), sessions)),
            Arc::new(NoBotRoutines),
            cleanup,
        )),
    }
}

/// Finish deletions that stopped part way until the service shuts down.
pub(crate) async fn finish_deletions(
    lifecycle: Arc<dyn BotLifecycle>,
    cancellation: CancellationToken,
) {
    let mut interval = tokio::time::interval(DELETION_SWEEP_INTERVAL);
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return,
            _ = interval.tick() => {}
        }

        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return,
            result = lifecycle.finish_deletions() => {
                let _ = result.inspect_err(|error| {
                    tracing::warn!(error = ?error, "finishing bot deletions failed");
                });
            }
        }
    }
}

/// Turns a skill on as the owner, who approved it in person.
struct ApprovedSkills<Skills>(Arc<Skills>);

fn skill_error(error: SkillError) -> BotError {
    match error {
        SkillError::AccessDenied(_) | SkillError::NotASkill => {
            BotError::NotFound("skill not found".to_owned())
        }
        error => BotError::Repo(error.into()),
    }
}

fn skill_set_error(error: SkillSetError) -> BotError {
    match error {
        SkillSetError::BotNotFound => BotError::NotFound("bot not found".to_owned()),
        SkillSetError::Skill(error) => skill_error(error),
        error @ (SkillSetError::EnableNeedsOwner { .. } | SkillSetError::Storage(_)) => {
            BotError::Repo(error.into())
        }
    }
}

#[async_trait::async_trait]
impl<Skills: BotSkillSetService> BotSkillChanges for ApprovedSkills<Skills> {
    async fn skill(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        skill_id: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        let set = self
            .0
            .skill_set(user, bot_id)
            .await
            .map_err(skill_set_error)?;
        let content = self
            .0
            .read_skill(user, skill_id)
            .await
            .map_err(skill_error)?;
        Ok(ProposalSubject {
            name: Some(content.name),
            version: set
                .into_iter()
                .find(|skill| skill.skill_id == skill_id)
                .map(|skill| skill.updated_at.to_rfc3339()),
        })
    }

    async fn enable_skill(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        skill_id: Uuid,
    ) -> Result<(), BotError> {
        self.0
            .set_skill(user, SkillSetCaller::Owner, bot_id, skill_id, true)
            .await
            .map(drop)
            .map_err(skill_set_error)
    }
}

/// Removes a deleted bot's own memory. The user's shared memory stays.
struct BotMemoryCleanup<Memory>(Memory);

#[async_trait::async_trait]
impl<Memory: BotMemoryRepo> BotCleanupStep for BotMemoryCleanup<Memory> {
    fn name(&self) -> &'static str {
        "memory"
    }

    async fn run(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0
            .delete_all_for_bot(owner, bot_id)
            .await
            .map(drop)
            .map_err(|error| anyhow::anyhow!("failed to delete the bot's memory: {error:?}"))
    }
}

/// Removes a deleted bot's skill set. The skills themselves stay.
struct BotSkillCleanup(Arc<dyn BotSkillSetRepo>);

#[async_trait::async_trait]
impl BotCleanupStep for BotSkillCleanup {
    fn name(&self) -> &'static str {
        "skills"
    }

    async fn run(&self, _: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), anyhow::Error> {
        self.0.delete_all_for_bot(bot_id).await?;
        Ok(())
    }
}
