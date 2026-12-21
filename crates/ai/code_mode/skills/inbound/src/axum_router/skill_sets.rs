//! `GET /bots/{bot_id}/skills` and `PUT /bots/{bot_id}/skills/{skill_id}`: the
//! skills an owner turned on or off for one of their bots.

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use bot_id::BotId;
use bots_core::proposals::{BotChangeProposed, ProposeBotChangeRequest};
use chrono::{DateTime, Utc};
use rox_authorization_core::models::RoxAuthorization;
use rox_authorization_core::ports::RoxAuthorizationService;
use rox_authorization_inbound::{
    ActingUser, ActingUserAuthorization, RoxAuthorizationExtractor, is_program_run,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use skills_core::model::{BotSkill, SkillSetCaller, SkillSetError};
use skills_core::ports::BotSkillSetService;

use super::{SkillErrorBody, SkillFailure, SkillRouterState};

/// One skill turned on or off for a bot.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotSkillEntry {
    /// The skill's id, as `GET /skills` returns it.
    pub skill_id: Uuid,
    /// Whether the bot may use the skill.
    pub enabled: bool,
    /// When this last changed.
    pub updated_at: DateTime<Utc>,
}

impl From<BotSkill> for BotSkillEntry {
    fn from(skill: BotSkill) -> Self {
        Self {
            skill_id: skill.skill_id,
            enabled: skill.enabled,
            updated_at: skill.updated_at,
        }
    }
}

/// A bot's skill set.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BotSkillsResponse {
    /// Skills turned on or off for the bot. A skill that is not here is on.
    pub skills: Vec<BotSkillEntry>,
}

/// Whether the bot may use the skill.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SetBotSkillRequest {
    /// `true` turns the skill on, which only the owner in person may do.
    pub enabled: bool,
}

impl From<SkillSetError> for SkillFailure {
    fn from(error: SkillSetError) -> Self {
        match error {
            SkillSetError::Skill(error) => error.into(),
            SkillSetError::BotNotFound => {
                Self::new(StatusCode::NOT_FOUND, "bot_not_found", error.to_string())
            }
            SkillSetError::EnableNeedsOwner { .. } => Self::new(
                StatusCode::FORBIDDEN,
                "enable_needs_owner",
                error.to_string(),
            ),
            SkillSetError::Storage(_) => {
                tracing::error!(error = ?error, "skill set request failed");
                Self::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "skill_set_unavailable",
                    error.to_string(),
                )
            }
        }
    }
}

/// The bot a request comes from: the one its token is signed for, or the one
/// whose own credential it carries.
pub(super) fn acting_bot(caller: &ActingUserAuthorization) -> Option<BotId> {
    caller
        .principal
        .bot()
        .map(|bot| bot.bot_id)
        .or(caller.user.agent_id)
}

/// Only a user's own credential, signed for no program, speaks for the owner:
/// a bot's or harness's credential names the owner as its acting user too.
fn skill_set_caller(caller: &ActingUserAuthorization, headers: &HeaderMap) -> SkillSetCaller {
    let is_user = matches!(caller.principal, RoxAuthorization::User(_));
    if is_user && !is_program_run(caller.user.attribution(), headers) {
        SkillSetCaller::Owner
    } else {
        SkillSetCaller::Program
    }
}

/// List the skills turned on or off for one of the caller's bots.
#[utoipa::path(
    get,
    path = "/bots/{bot_id}/skills",
    operation_id = "list_bot_skills",
    tag = "skills",
    params(("bot_id" = Uuid, Path, description = "The bot's id")),
    responses(
        (status = 200, description = "The bot's skill set; a skill not listed is on", body = BotSkillsResponse),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "The caller owns no such bot", body = SkillErrorBody),
        (status = 500, description = "Reading failed", body = SkillErrorBody),
    )
)]
pub async fn list_bot_skills_handler<Svc, Auth>(
    caller: RoxAuthorizationExtractor<Auth, ActingUser>,
    State(state): State<SkillRouterState<Svc, Auth>>,
    Path(bot_id): Path<BotId>,
) -> Result<Json<BotSkillsResponse>, SkillFailure>
where
    Svc: BotSkillSetService,
    Auth: RoxAuthorizationService,
{
    let skills = state
        .service
        .skill_set(&caller.authorization.user.rox_user_id, bot_id)
        .await?;
    Ok(Json(BotSkillsResponse {
        skills: skills.into_iter().map(BotSkillEntry::from).collect(),
    }))
}

/// Turn one skill on or off for one of the caller's bots. An agent's program
/// may only turn skills off.
#[utoipa::path(
    put,
    path = "/bots/{bot_id}/skills/{skill_id}",
    operation_id = "set_bot_skill",
    tag = "skills",
    params(
        ("bot_id" = Uuid, Path, description = "The bot's id"),
        ("skill_id" = Uuid, Path, description = "The skill's id"),
    ),
    request_body = SetBotSkillRequest,
    responses(
        (status = 200, description = "The skill is now on or off for the bot", body = BotSkillEntry),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "A program asked to turn a skill on: nothing changed, and the change waits for the bot's owner", body = BotChangeProposed),
        (status = 404, description = "The caller owns no such bot or can view no such skill", body = SkillErrorBody),
        (status = 500, description = "Saving failed", body = SkillErrorBody),
        (status = 503, description = "Access check unavailable", body = SkillErrorBody),
    )
)]
pub async fn set_bot_skill_handler<Svc, Auth>(
    caller: RoxAuthorizationExtractor<Auth, ActingUser>,
    State(state): State<SkillRouterState<Svc, Auth>>,
    Path((bot_id, skill_id)): Path<(BotId, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<SetBotSkillRequest>,
) -> Result<Json<BotSkillEntry>, SkillFailure>
where
    Svc: BotSkillSetService,
    Auth: RoxAuthorizationService,
{
    let caller = &caller.authorization;
    let set = state
        .service
        .set_skill(
            &caller.user.rox_user_id,
            skill_set_caller(caller, &headers),
            bot_id,
            skill_id,
            request.enabled,
        )
        .await;
    match set {
        Ok(entry) => Ok(Json(entry.into())),
        Err(refusal @ SkillSetError::EnableNeedsOwner { .. }) => Err(state
            .propose_enabling(caller, bot_id, skill_id, refusal)
            .await),
        Err(error) => Err(error.into()),
    }
}

impl<Svc, Auth> SkillRouterState<Svc, Auth> {
    /// Leave turning the skill on to the bot's owner. When it cannot be
    /// proposed, the program gets the refusal itself.
    async fn propose_enabling(
        &self,
        caller: &ActingUserAuthorization,
        bot_id: BotId,
        skill_id: Uuid,
        refusal: SkillSetError,
    ) -> SkillFailure {
        let Some(proposals) = &self.proposals else {
            return refusal.into();
        };
        let proposed = proposals
            .propose(
                caller.user.rox_user_id.clone(),
                acting_bot(caller),
                bot_id,
                ProposeBotChangeRequest::EnableSkill { skill_id },
            )
            .await;
        match proposed {
            Ok(proposal) => SkillFailure::Proposed(Box::new(BotChangeProposed::from(proposal))),
            Err(error) => {
                tracing::warn!(error = ?error, "could not propose turning a skill on");
                refusal.into()
            }
        }
    }
}
