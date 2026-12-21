use std::sync::Mutex;

use ai_admission::bot_limit::LimitSizes;
use notification_core::models::request::NotificationResult;
use notification_core::models::{Notification, SendNotificationRequest};
use notification_core::service::SendNotificationError;
use rootcause::Report;
use scheduled_action_core::block_reasons::BotRoutine;
use serde::Serialize;

use super::super::readers::test::Reading;
use super::*;

const OWNER: &str = "macro|owner@example.com";

#[derive(Default)]
struct CapturingIngress(Mutex<Vec<serde_json::Value>>);

impl NotificationIngress for CapturingIngress {
    async fn send_notification<
        'a,
        T: Notification + Clone + 'static,
        U: Serialize + Send + Sync + 'static,
    >(
        &'a self,
        req: SendNotificationRequest<'a, T, U>,
    ) -> Result<Option<NotificationResult<'a>>, Report<SendNotificationError>> {
        self.0
            .lock()
            .unwrap()
            .push(serde_json::to_value(&req).expect("request serializes"));
        Ok(None)
    }
}

fn day(spent_micros: i64) -> LimitDay {
    LimitDay {
        day: chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
        limit: LimitSizes::default().resolve(),
        spent_micros,
        bots: Vec::new(),
    }
}

fn routines(count: usize) -> Vec<LimitedRoutine> {
    (1..=count)
        .map(|n| LimitedRoutine {
            id: Uuid::from_u128(n as u128),
            name: format!("Routine {n}"),
            enabled: true,
            bot: BotRoutine::new(bot_id::ROX_NEW_BOT_ID),
        })
        .collect()
}

#[tokio::test]
async fn a_spent_limit_names_what_it_stopped_in_the_inbox_only() {
    let ingress = Arc::new(CapturingIngress::default());
    let notices = IngressBotLimitNotices {
        ingress: Arc::clone(&ingress),
        readers: Arc::new(Reading(Wording::English)),
    };
    let owner = RoxUserIdStr::parse_from_str(OWNER).unwrap();

    notices
        .send(&owner, LimitNotice::Spent, &day(50_000_000), &routines(2))
        .await
        .unwrap();

    let sent = ingress.0.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let request = &sent[0]["req"];
    assert_eq!(request["recipient_ids"], serde_json::json!([OWNER]));
    assert_eq!(request["notification"]["tag"], "ping");
    assert_eq!(
        request["notification"]["content"]["body"],
        "Your bots have used up today's $50.00 limit. \
         Paused until midnight UTC: Routine 1, Routine 2."
    );
    assert!(sent[0]["build_apns"].is_null(), "no phone push");
}

#[test]
fn a_message_counts_the_automations_it_does_not_name() {
    let warning =
        |wording, spent, stopped: &[_]| body(wording, LimitNotice::Warning, &day(spent), stopped);
    let english = warning(Wording::English, 41_239_999, &routines(12));
    assert!(english.contains("$41.23 of today's $50.00"), "{english}");
    assert!(english.ends_with("Routine 10 and 2 more."), "{english}");
    let russian = warning(Wording::Russian, 41_239_999, &routines(12));
    assert!(
        russian.contains("$41.23 из дневного лимита $50.00"),
        "{russian}"
    );
    assert!(russian.ends_with("Routine 10 и ещё 2."), "{russian}");
    let nothing_stopped = warning(Wording::English, 41_000_000, &[]);
    assert!(!nothing_stopped.contains("Paused"));
}
