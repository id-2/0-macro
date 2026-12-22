//! Holding the requests of bots' programs to their owners' choices.

use std::sync::Arc;

use agent_correlation_core::program_actions::{
    ProgramActions, ProgramRefusal, ProgramRequest, ProgramVerdict,
};
use ai_toolset::action_policy::Action;
use ai_usage_core::BotSessions;
use async_trait::async_trait;
use bots_core::action_modes::{ActionModes, Origin, Review, ports::ActionModesRepo};
use rootcause::Report;
use scheduled_action_core::run_lifecycle::RunLog;
use sqlx::PgPool;

use super::{PgActionModes, RoutineRuns};
use crate::pg_bots_repo::PgBotsRepo;

/// [`ProgramActions`] over the bots' action modes.
pub struct BotProgramActions<Repo>(pub Arc<ActionModes<Repo>>);

/// Action modes over a service's database. The routine runs behind the bots'
/// sessions are another domain's, so the service hands them over.
#[must_use]
pub fn action_modes(
    pool: &PgPool,
    sessions: Arc<dyn BotSessions>,
    runs: Arc<dyn RunLog>,
) -> ActionModes<PgActionModes> {
    ActionModes::new(
        PgActionModes::new(pool.clone()),
        Arc::new(RoutineRuns::new(sessions, runs)),
        Arc::new(PgBotsRepo::new(pool.clone())),
    )
}

/// What a service asks about each request of a personal bot's code:
/// [`action_modes`], erased.
#[must_use]
pub fn program_actions(
    pool: &PgPool,
    sessions: Arc<dyn BotSessions>,
    runs: Arc<dyn RunLog>,
) -> Arc<dyn ProgramActions> {
    Arc::new(BotProgramActions(Arc::new(action_modes(
        pool, sessions, runs,
    ))))
}

#[async_trait]
impl<Repo: ActionModesRepo> ProgramActions for BotProgramActions<Repo> {
    async fn review(&self, request: ProgramRequest<'_>) -> Result<ProgramVerdict, Report> {
        let action = Action::request(request.method, request.path, request.query, request.body);
        let review = self
            .0
            .review(request.session, &action, Origin::Program)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())?;
        Ok(match review {
            Review::Run(permit) => {
                self.0
                    .begin(&permit)
                    .await
                    .map_err(|error| rootcause::report!(error).into_dynamic())?;
                if permit.request().is_some() {
                    ProgramVerdict::Approved
                } else if permit.is_owners() {
                    ProgramVerdict::AllowAsOwner
                } else {
                    ProgramVerdict::Allow
                }
            }
            Review::Ask(asked) => ProgramVerdict::Refuse(ProgramRefusal {
                code: "owner_approval_required",
                message: format!(
                    "Nothing was done: the owner has to approve this first ({}). End the program \
                     here. You will be told their answer; once they approve, send exactly the same \
                     request again. Any change to it needs a new approval.",
                    asked.summary
                ),
                request_id: Some(asked.id),
            }),
            Review::Stop(stop) => ProgramVerdict::Refuse(ProgramRefusal {
                code: stop.code,
                message: stop.message,
                request_id: None,
            }),
            // The credential says it is a personal bot's, so it was one when
            // the program started. It has no owner's choice to go by now.
            Review::NotPersonal => ProgramVerdict::Refuse(ProgramRefusal {
                code: "bot_changed",
                message: "This agent changed while its program ran; nothing was done. Run the \
                          program again."
                    .to_owned(),
                request_id: None,
            }),
        })
    }
}
