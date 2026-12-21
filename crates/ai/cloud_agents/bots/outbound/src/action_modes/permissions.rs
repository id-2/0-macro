//! Action modes as the routines of bots need them: what a trial drafted, what
//! switching a routine on allows, and what a run's owner answered.

use std::sync::Arc;

use ai_toolset::action_policy::Wording;
use anyhow::{Result, anyhow};
use async_trait::async_trait;
use bot_id::BotId;
use bots_core::action_modes::{
    ActionModes, ActionModesError,
    models::{AutomationAction, Caller, RequestStatus},
    ports::ActionModesRepo,
};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::{
    dry_run::{DraftDetails, DraftedAction, RoutinePermissions},
    waiting_runs::{AskedAction, OwnerAnswer, OwnerAnswers, RoutineEdited},
};
use uuid::Uuid;

/// The routine side of [`ActionModes`].
pub struct RoutineActionModes<Repo>(pub Arc<ActionModes<Repo>>);

impl<Repo: ActionModesRepo> RoutineActionModes<Repo> {
    /// What trial `run` drafted, as a routine is allowed it. An action no type
    /// names is asked about every time.
    async fn shown_by(&self, run: Uuid) -> Result<Vec<AutomationAction>> {
        let drafts = self.0.drafts(run).await.map_err(failed)?;
        Ok(drafts
            .into_iter()
            .filter_map(|draft| {
                Some(AutomationAction {
                    action_type: draft.action_type?,
                    recipients: draft.recipients,
                })
            })
            .collect())
    }
}

fn person(owner: &RoxUserIdStr<'static>) -> Caller {
    Caller {
        user: owner.clone(),
        is_program: false,
    }
}

fn failed(error: ActionModesError) -> anyhow::Error {
    match error {
        ActionModesError::Internal(report) => anyhow!("action modes failed: {report}"),
        error => error.into(),
    }
}

#[async_trait]
impl<Repo: ActionModesRepo> RoutinePermissions for RoutineActionModes<Repo> {
    async fn drafts(&self, run: Uuid) -> Result<Vec<DraftedAction>> {
        let drafts = self.0.drafts(run).await.map_err(failed)?;
        Ok(drafts
            .into_iter()
            .map(|draft| DraftedAction {
                action_type: draft
                    .action_type
                    .map(|action_type| action_type.as_str().to_owned()),
                summary: draft.summary,
                details: DraftDetails {
                    special: draft
                        .details
                        .special
                        .map(|special| special.as_str().to_owned()),
                    tool: draft.details.tool,
                    subject: draft.details.subject,
                },
                recipients: draft.recipients,
                content: draft.content,
            })
            .collect())
    }

    async fn allow(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        routine: Uuid,
        run: Option<Uuid>,
    ) -> Result<()> {
        let actions = match run {
            Some(run) => self.shown_by(run).await?,
            None => Vec::new(),
        };
        self.0
            .grant_automation(&person(owner), bot, routine, &actions)
            .await
            .map_err(failed)
    }

    async fn allow_also(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        routine: Uuid,
        run: Uuid,
    ) -> Result<()> {
        let actions = self.shown_by(run).await?;
        self.0
            .extend_automation(&person(owner), bot, routine, &actions)
            .await
            .map_err(failed)
    }

    async fn end(&self, owner: &RoxUserIdStr<'static>, bot: BotId, routine: Uuid) -> Result<()> {
        // It only narrows, so it doesn't matter who changed the routine.
        let caller = Caller {
            user: owner.clone(),
            is_program: true,
        };
        self.0
            .revoke_automation(&caller, bot, routine)
            .await
            .map_err(failed)
    }
}

#[async_trait]
impl<Repo: ActionModesRepo> OwnerAnswers for RoutineActionModes<Repo> {
    async fn of_run(&self, run: Uuid, since: DateTime<Utc>) -> Result<Vec<AskedAction>> {
        let questions = self.0.questions(run, since).await.map_err(failed)?;
        Ok(questions
            .into_iter()
            .filter_map(|request| {
                let answer = match request.status {
                    RequestStatus::Pending => OwnerAnswer::Waiting,
                    RequestStatus::Approved => OwnerAnswer::Approved,
                    RequestStatus::Denied => OwnerAnswer::Declined,
                    RequestStatus::Expired => OwnerAnswer::Expired,
                    RequestStatus::Cancelled | RequestStatus::Executed => return None,
                };
                Some(AskedAction {
                    summary: request.summary,
                    answer,
                    expires_at: request.expires_at,
                })
            })
            .collect())
    }

    async fn routine_edited(&self, owner: &RoxUserIdStr<'static>) -> Result<RoutineEdited> {
        let message = match self.0.wording(owner).await.map_err(failed)? {
            Wording::English => {
                "The automation was changed while this run waited for your answer, so the steps \
                 after the bot didn't run."
            }
            Wording::Russian => {
                "Пока запуск ждал вашего ответа, автоматизацию изменили, поэтому шаги после бота \
                 не выполнены."
            }
        };
        Ok(RoutineEdited(message.to_owned()))
    }
}
