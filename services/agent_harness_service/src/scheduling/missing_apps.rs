//! Holds a bot's automation whose app is no longer connected, instead of
//! letting it come up and be refused time after time. Its owner is told by the
//! refused run's notification, and it goes on once they connect the app
//! (`scheduled_action_core::missing_apps`).

use std::sync::Arc;

use scheduled_action_core::block_reasons::{BlockReason, BlockScope, BotRoutineRepo};
use scheduled_action_core::ports::{FinishedRoutineRun, RoutineRunObserver};
use tokio_util::task::TaskTracker;
use tracing::Instrument;

#[cfg(test)]
mod test;

/// Sets [`BlockReason::MissingConnection`] after a run refused for want of an
/// app.
pub(super) struct HoldUntilConnected {
    pub(super) routines: Arc<dyn BotRoutineRepo>,
    pub(super) tracker: TaskTracker,
}

impl RoutineRunObserver for HoldUntilConnected {
    fn run_finished(&self, run: FinishedRoutineRun) {
        if run.bot.is_none() || run.apps_to_connect.is_empty() {
            return;
        }
        let routines = Arc::clone(&self.routines);
        self.tracker.spawn(
            async move {
                let scope = BlockScope::Routine(run.routine_id);
                let held = routines
                    .add_reason(&scope, BlockReason::MissingConnection)
                    .await;
                // Its next run is refused and held again.
                if let Err(error) = held {
                    tracing::warn!(?error, "could not hold a routine whose app is missing");
                }
            }
            .in_current_span(),
        );
    }
}
