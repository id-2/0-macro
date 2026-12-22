//! Making a change to a bot's skills or routines once its owner approved it,
//! through the services that own them and as the owner in person.

use std::sync::Arc;

use agent_session_core::routines::RoutineSessionError;
use bot_id::BotId;
use bots_core::{
    ports::BotError,
    proposals::{
        BotRoutineChanges, BotRoutinePriority, BotSkillChanges, ProposalSubject, RoutineChange,
    },
};
use entity_access_core::{
    models::{
        AccessError, EditAccessLevel, EntityAccessReceipt, EntityType, OwnerAccessLevel,
        RequiredPermission,
    },
    ports::EntityAccessService,
};
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::{
    block_reasons::{RoutinePreferences, RoutinePriority},
    models::{ActionPolicyError, Requester, ScheduledAction},
    ports::ScheduledActionService,
    target_validation::TargetValidationError,
};
use skills_core::{
    model::{SkillError, SkillSetCaller, SkillSetError},
    ports::BotSkillSetService,
};
use uuid::Uuid;

/// Turns a skill on through the skill service.
pub struct ApprovedSkills<Skills>(pub Arc<Skills>);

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

/// Changes a routine through the routine service, which checks what it checks
/// when the owner makes the change in the app: their plan's limit, the
/// trigger, and the reasons that keep the routine from running.
pub struct ApprovedRoutines<Routines, Access> {
    routines: Arc<Routines>,
    access: Access,
}

impl<Routines, Access> ApprovedRoutines<Routines, Access> {
    /// Compose the routine service with the access checks its calls need.
    pub fn new(routines: Arc<Routines>, access: Access) -> Self {
        Self { routines, access }
    }
}

fn routine_not_found() -> BotError {
    BotError::NotFound("routine not found".to_owned())
}

fn access_error(error: AccessError) -> BotError {
    match error {
        AccessError::Unauthorized
        | AccessError::UnauthorizedWithMessage(_)
        | AccessError::NotFound(_)
        | AccessError::BadRequest(_) => routine_not_found(),
        error @ (AccessError::Unavailable(_) | AccessError::Internal(_)) => {
            BotError::Repo(error.into())
        }
    }
}

/// What the routine's owner can do something about is told to them; the rest
/// is a failure.
fn routine_error(error: anyhow::Error) -> BotError {
    if let Some(policy) = error.downcast_ref::<ActionPolicyError>() {
        return match policy {
            ActionPolicyError::NotFound => routine_not_found(),
            ActionPolicyError::UpdateConflict => BotError::Unavailable(
                "The routine is running or was just changed. Try again when its run is over."
                    .to_owned(),
            ),
            policy => BotError::BadRequest(policy.for_caller()),
        };
    }
    if let Some(target) = error.downcast_ref::<TargetValidationError>() {
        return BotError::BadRequest(target.to_string());
    }
    match error.downcast_ref::<RoutineSessionError>() {
        Some(
            session @ (RoutineSessionError::InvalidCommand
            | RoutineSessionError::ModelMismatch
            | RoutineSessionError::PersonaUnavailable
            | RoutineSessionError::Forbidden
            | RoutineSessionError::AppNotConnected
            | RoutineSessionError::AppsUnsupported),
        ) => BotError::BadRequest(session.to_string()),
        _ => BotError::Repo(error),
    }
}

impl<Routines: ScheduledActionService, Access: EntityAccessService>
    ApprovedRoutines<Routines, Access>
{
    /// The routine and the user's access to it, when it is one of this bot's.
    async fn of_bot<Level: RequiredPermission>(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        routine_id: Uuid,
    ) -> Result<(EntityAccessReceipt<Level>, ScheduledAction), BotError> {
        let receipt = self
            .access
            .generate_entity_access_receipt::<Level>(
                user,
                None,
                &routine_id.to_string(),
                EntityType::ScheduledAction,
            )
            .await
            .map_err(access_error)?;
        let routine = self
            .routines
            .get_action(&receipt)
            .await
            .map_err(routine_error)?;
        let is_the_bots = routine.bot.as_ref().is_some_and(|bot| bot.bot_id == bot_id);
        if !is_the_bots {
            return Err(routine_not_found());
        }
        Ok((receipt, routine))
    }
}

#[async_trait::async_trait]
impl<Routines: ScheduledActionService, Access: EntityAccessService> BotRoutineChanges
    for ApprovedRoutines<Routines, Access>
{
    async fn routine(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        routine_id: Uuid,
    ) -> Result<ProposalSubject, BotError> {
        let (_, routine) = self
            .of_bot::<EditAccessLevel>(user, bot_id, routine_id)
            .await?;
        let priority: &str = routine
            .bot
            .map(|bot| bot.priority)
            .unwrap_or_default()
            .into();
        // The priority is stored beside the configuration, without a revision.
        let version = format!("{}/{priority}", routine.configuration_revision.get());
        Ok(ProposalSubject {
            name: Some(routine.name),
            version: Some(version),
        })
    }

    async fn change_routine(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
        routine_id: Uuid,
        change: RoutineChange,
    ) -> Result<(), BotError> {
        let changed = match change {
            RoutineChange::Enable => {
                let (receipt, _) = self
                    .of_bot::<EditAccessLevel>(user, bot_id, routine_id)
                    .await?;
                self.routines
                    .set_enabled(receipt, true, Requester::Person)
                    .await
            }
            RoutineChange::SetPriority(priority) => {
                let (receipt, _) = self
                    .of_bot::<OwnerAccessLevel>(user, bot_id, routine_id)
                    .await?;
                let preferences = RoutinePreferences {
                    priority: Some(match priority {
                        BotRoutinePriority::Normal => RoutinePriority::Normal,
                        BotRoutinePriority::Important => RoutinePriority::Important,
                    }),
                    quiet: None,
                };
                self.routines
                    .set_preferences(receipt, preferences, Requester::Person)
                    .await
            }
        };
        changed.map(drop).map_err(routine_error)
    }
}
