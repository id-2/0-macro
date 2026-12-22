//! Tells a user about their bots' daily limit: a `ping` from Rox when it is
//! nearly spent and one naming the stopped automations when it is spent. They
//! land in the inbox only, as routine run notifications do.

#[cfg(test)]
mod test;

use std::collections::HashSet;
use std::sync::Arc;

use ai_admission::bot_limit::{LimitDay, LimitNotice, WARNING_PERCENT};
use entity_kind::EntityType;
use model_notifications::{PingAgent, PingMetadata};
use notification_core::models::SendNotificationRequestBuilder;
use notification_core::service::NotificationIngress;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::bot_limits::{BotLimitKeeper, BotLimitNotices, LimitedRoutine};
use scheduled_action_core::ports::{FinishedRoutineRun, RoutineRunObserver};
use tokio_util::task::TaskTracker;
use tracing::Instrument;
use uuid::Uuid;

use super::readers::{Readers, Wording};

/// The namespace the messages' ids are derived in, so sending one again
/// creates no second one. Fixed forever.
const NOTIFICATION_ID_NAMESPACE: Uuid = Uuid::from_u128(0x6b1d_52f0_8c3e_4a7b_9f04_d1e6_27ab_53c8);

/// Automations a message names; the rest are counted.
const NAMED: usize = 10;

/// Sends limit messages through the notification ingress, in their readers'
/// languages.
pub(super) struct IngressBotLimitNotices<Ingress> {
    pub(super) ingress: Arc<Ingress>,
    pub(super) readers: Arc<dyn Readers>,
}

#[async_trait::async_trait]
impl<Ingress: NotificationIngress> BotLimitNotices for IngressBotLimitNotices<Ingress> {
    #[tracing::instrument(name = "bot_limit.notify", skip_all, fields(notice = ?notice), err)]
    async fn send(
        &self,
        owner: &RoxUserIdStr<'static>,
        notice: LimitNotice,
        day: &LimitDay,
        stopped: &[LimitedRoutine],
    ) -> anyhow::Result<()> {
        // Opens an automation it is about, or else the user's own profile.
        let entity = match stopped.first() {
            Some(routine) => EntityType::ScheduledAction.with_entity_string(routine.id.to_string()),
            None => EntityType::User.with_entity_string(owner.to_string()),
        };
        let kind: &str = notice.into();
        let id = Uuid::new_v5(
            &NOTIFICATION_ID_NAMESPACE,
            format!("{owner}:{}:{kind}", day.day).as_bytes(),
        );
        let request = SendNotificationRequestBuilder {
            notification_entity: entity,
            secondary_notification_entity: None,
            notification: PingMetadata {
                body: body(self.readers.wording(owner).await, notice, day, stopped),
                entity_name: None,
                agent: Some(PingAgent {
                    id: bot_id::ROX_NEW_BOT_ID.as_uuid(),
                    name: "Rox".to_owned(),
                    avatar_url: None,
                }),
                message: None,
            },
            sender_id: None,
            recipient_ids: HashSet::from([owner.clone()]),
        }
        .into_request_with_id(id)
        .with_conn_gateway();
        self.ingress
            .send_notification(request)
            .await
            .map_err(|error| anyhow::anyhow!("could not send a bot limit message: {error}"))?;
        Ok(())
    }
}

fn body(
    wording: Wording,
    notice: LimitNotice,
    day: &LimitDay,
    stopped: &[LimitedRoutine],
) -> String {
    let limit = dollars(day.limit.micros);
    let spent = dollars(day.spent_micros);
    let mut body = match (wording, notice) {
        (Wording::English, LimitNotice::Warning) => format!(
            "Your bots have used {spent} of today's {limit} limit, more than {WARNING_PERCENT}%. \
             Important automations keep running until it is used up."
        ),
        (Wording::English, LimitNotice::Spent) => {
            format!("Your bots have used up today's {limit} limit.")
        }
        (Wording::Russian, LimitNotice::Warning) => format!(
            "Ваши боты израсходовали {spent} из дневного лимита {limit}, больше \
             {WARNING_PERCENT}%. Важные автоматизации работают, пока лимит не кончится."
        ),
        (Wording::Russian, LimitNotice::Spent) => {
            format!("Ваши боты израсходовали дневной лимит {limit}.")
        }
    };
    let (paused, and_more) = match wording {
        Wording::English => (" Paused until midnight UTC: ", ("and", "more")),
        Wording::Russian => (" Остановлены до полуночи UTC: ", ("и ещё", "")),
    };
    if !stopped.is_empty() {
        let names: Vec<&str> = stopped
            .iter()
            .take(NAMED)
            .map(|routine| routine.name.as_str())
            .collect();
        body.push_str(paused);
        body.push_str(&names.join(", "));
        if stopped.len() > NAMED {
            let (and, more) = and_more;
            let rest = format!(" {and} {} {more}", stopped.len() - NAMED);
            body.push_str(rest.trim_end());
        }
        body.push('.');
    }
    body
}

/// Whole cents, rounded down.
fn dollars(micros: i64) -> String {
    let cents = micros / 10_000;
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// Reviews a routine's owner's limit after each run, once its spend is known.
pub struct ReviewLimitAfterRuns {
    pub limits: Arc<BotLimitKeeper>,
    pub tracker: TaskTracker,
}

impl RoutineRunObserver for ReviewLimitAfterRuns {
    fn run_finished(&self, run: FinishedRoutineRun) {
        let limits = Arc::clone(&self.limits);
        self.tracker.spawn(
            async move {
                // Its span records a failure; the next run is still checked.
                let _ = limits.review(&run.owner).await;
            }
            .in_current_span(),
        );
    }
}
