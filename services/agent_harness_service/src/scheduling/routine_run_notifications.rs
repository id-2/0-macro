//! Tells a routine's owner about every run it finishes: one
//! `routine_run_finished` notification per run, saying whether it succeeded or
//! failed, unless they stopped it. A run refused because an app the routine
//! requires is disconnected names the apps to reconnect. These land in the inbox only: the app never
//! pops them up as alerts, and they send no phone push.
//!
//! A run that asks its owner to approve something says so with a `ping` that
//! also reaches their phone, and a bot's automation that stopped after repeated
//! failures with one that says why, in place of its last run's own. The owner
//! follows a trial as it runs, so those send nothing.

#[cfg(test)]
pub(super) mod test;

use std::collections::HashSet;
use std::sync::Arc;

use bot_id::BotId;
use entity_kind::EntityType;
use model_notifications::{PingMetadata, RoutineRunFinishedMetadata, RoutineRunOutcome};
use notification_core::models::SendNotificationRequestBuilder;
use notification_core::service::NotificationIngress;
use tokio_util::task::TaskTracker;
use tracing::Instrument;
use {
    scheduled_action_core::ports::FinishedRoutineRun,
    scheduled_action_core::ports::RoutineRunObserver, scheduled_action_core::ports::RunEnd,
    scheduled_action_core::ports::WaitingRoutineRun,
    scheduled_action_core::run_lifecycle::FAILURES_BEFORE_STOP,
};

use super::readers::{Readers, Wording};
use super::run_results::shortened;

/// The most of an error a notice quotes; the run's history holds it whole.
const LONGEST_ERROR: usize = 300;

/// Sends routine run notifications through the notification ingress.
pub(super) struct RoutineRunNotifications<Ingress> {
    ingress: Arc<Ingress>,
    readers: Arc<dyn Readers>,
    tracker: TaskTracker,
}

impl<Ingress> Clone for RoutineRunNotifications<Ingress> {
    fn clone(&self) -> Self {
        Self {
            ingress: Arc::clone(&self.ingress),
            readers: Arc::clone(&self.readers),
            tracker: self.tracker.clone(),
        }
    }
}

impl<Ingress: NotificationIngress> RoutineRunNotifications<Ingress> {
    /// Sends run on `tracker`, so shutdown waits for them.
    pub(super) fn new(
        ingress: Arc<Ingress>,
        readers: Arc<dyn Readers>,
        tracker: TaskTracker,
    ) -> Self {
        Self {
            ingress,
            readers,
            tracker,
        }
    }

    /// What a notice from `bot`, if there is one, says about `routine`.
    async fn ping(&self, body: String, routine: String, bot: Option<BotId>) -> PingMetadata {
        PingMetadata {
            body,
            entity_name: Some(routine),
            agent: match bot {
                Some(bot) => self.readers.bot(bot).await,
                None => None,
            },
            message: None,
        }
    }

    #[tracing::instrument(name = "routine.notify_stopped", skip_all, fields(routine_id = %run.routine_id))]
    async fn say_stopped(&self, run: FinishedRoutineRun, error: String) {
        let error = shortened(error.trim_end_matches('.'), LONGEST_ERROR);
        let name = &run.routine_name;
        let body = match self.readers.wording(&run.owner).await {
            Wording::English => format!(
                "{name} stopped after {FAILURES_BEFORE_STOP} failed runs in a row. Last error: \
                 {error}. Fix it, then switch the automation on again."
            ),
            Wording::Russian => format!(
                "Автоматизация «{name}» остановлена: {FAILURES_BEFORE_STOP} неудачных запуска \
                 подряд. Последняя ошибка: {error}. Устраните причину и включите автоматизацию \
                 снова."
            ),
        };
        let request = SendNotificationRequestBuilder {
            notification_entity: EntityType::ScheduledAction
                .with_entity_string(run.routine_id.to_string()),
            secondary_notification_entity: None,
            notification: self.ping(body, run.routine_name, run.bot).await,
            sender_id: None,
            recipient_ids: HashSet::from([run.owner]),
        }
        .into_request()
        .with_conn_gateway();
        let _ = self
            .ingress
            .send_notification(request)
            .await
            .inspect_err(|error| {
                tracing::warn!(?error, "failed to tell an owner that a routine stopped");
            });
    }

    #[tracing::instrument(name = "routine.notify_run", skip_all, fields(routine_id = %run.routine_id))]
    async fn notify(&self, run: FinishedRoutineRun) {
        let outcome = match run.end {
            RunEnd::Succeeded => RoutineRunOutcome::Succeeded,
            RunEnd::Failed | RunEnd::Interrupted | RunEnd::AiLimitReached => {
                RoutineRunOutcome::Failed
            }
            // The owner stopped it themselves; telling them it failed would be wrong.
            RunEnd::Stopped => return,
        };
        let request = SendNotificationRequestBuilder {
            notification_entity: EntityType::ScheduledAction
                .with_entity_string(run.routine_id.to_string()),
            secondary_notification_entity: None,
            notification: RoutineRunFinishedMetadata {
                routine_id: run.routine_id,
                // A sub-routine's run names the routine it follows.
                routine_name: match run.parent_name {
                    Some(parent) => format!("{} · from {parent}", run.routine_name),
                    None => run.routine_name,
                },
                outcome,
                apps_to_connect: run.apps_to_connect,
            },
            sender_id: None,
            recipient_ids: HashSet::from([run.owner]),
        }
        .into_request()
        .with_conn_gateway();
        let _ = self
            .ingress
            .send_notification(request)
            .await
            .inspect_err(|error| {
                tracing::warn!(?error, routine_id = %run.routine_id, "failed to enqueue a routine run notification");
            });
    }
}

impl<Ingress: NotificationIngress> RoutineRunNotifications<Ingress> {
    #[tracing::instrument(name = "routine.notify_waiting", skip_all, fields(routine_id = %run.routine_id, run_id = %run.run_id))]
    async fn ask(&self, run: WaitingRoutineRun) {
        let name = &run.routine_name;
        let body = match self.readers.wording(&run.owner).await {
            Wording::English => {
                format!("{name} needs your approval to go on. It waits for up to 24 hours.")
            }
            Wording::Russian => format!(
                "Автоматизации «{name}» нужно ваше разрешение, чтобы продолжить. Она ждёт до 24 \
                 часов."
            ),
        };
        let request = SendNotificationRequestBuilder {
            notification_entity: EntityType::AgentSession
                .with_entity_string(run.run_id.to_string()),
            secondary_notification_entity: Some(
                EntityType::ScheduledAction.with_entity_string(run.routine_id.to_string()),
            ),
            notification: self.ping(body, run.routine_name, run.bot).await,
            sender_id: None,
            recipient_ids: HashSet::from([run.owner]),
        }
        .into_request()
        .with_apns()
        .with_conn_gateway();
        let _ = self
            .ingress
            .send_notification(request)
            .await
            .inspect_err(|error| {
                tracing::warn!(?error, "failed to tell an owner that a run waits for them");
            });
    }
}

impl<Ingress: NotificationIngress> RoutineRunObserver for RoutineRunNotifications<Ingress> {
    fn run_waits(&self, run: WaitingRoutineRun) {
        let notifications = self.clone();
        self.tracker
            .spawn(async move { notifications.ask(run).await }.in_current_span());
    }

    fn stopped_after_failures(&self, run: FinishedRoutineRun, error: String) {
        let notifications = self.clone();
        self.tracker
            .spawn(async move { notifications.say_stopped(run, error).await }.in_current_span());
    }

    fn run_finished(&self, run: FinishedRoutineRun) {
        if run.dry_run {
            return;
        }
        let notifications = self.clone();
        // Parent on the run's span so the send stays in the run's trace.
        self.tracker
            .spawn(async move { notifications.notify(run).await }.in_current_span());
    }
}
