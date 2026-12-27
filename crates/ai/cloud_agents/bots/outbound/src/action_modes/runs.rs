//! The routine runs behind bots' sessions.

use std::sync::Arc;

use ai_toolset::action_policy::RunMode;
use ai_usage_core::BotSessions;
use async_trait::async_trait;
use bots_core::action_modes::ports::{AutomationRuns, BotRun};
use rootcause::Report;
use scheduled_action_core::run_lifecycle::RunLog;
use uuid::Uuid;

/// [`AutomationRuns`] over the routines' own record of their runs.
pub struct RoutineRuns {
    sessions: Arc<dyn BotSessions>,
    log: Arc<dyn RunLog>,
}

impl RoutineRuns {
    /// Runs as `sessions` finds them and `log` records them.
    pub fn new(sessions: Arc<dyn BotSessions>, log: Arc<dyn RunLog>) -> Self {
        Self { sessions, log }
    }
}

fn report(error: anyhow::Error) -> Report {
    rootcause::report!("{error:#}").into_dynamic()
}

#[async_trait]
impl AutomationRuns for RoutineRuns {
    async fn run_of(&self, session: Uuid) -> Result<BotRun, Report> {
        let running = self
            .sessions
            .find(session)
            .await
            .map_err(report)?
            .and_then(|session| session.running);
        Ok(BotRun {
            // The part of a routine an automation's card describes is the
            // whole of it, so a sub-routine acts under its parent's card, and
            // under its own when its owner tried it out by itself.
            automation: running.map(|run| run.root_id),
            sub_routine: running
                .filter(|run| run.routine_id != run.root_id)
                .map(|run| run.routine_id),
            mode: match running {
                Some(_) if self.log.is_dry_run(session).await.map_err(report)? => RunMode::Draft,
                _ => RunMode::Execute,
            },
        })
    }

    async fn record_external_action(
        &self,
        run: Uuid,
        kind: &str,
        summary: &str,
    ) -> Result<(), Report> {
        self.log
            .record_external_action(run, kind, summary)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())
    }

    async fn set_waiting(&self, run: Uuid, waiting: bool) -> Result<(), Report> {
        self.log.set_waiting(run, waiting).await.map_err(report)
    }
}
