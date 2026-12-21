use std::sync::Mutex;

use notification_core::models::request::NotificationResult;
use notification_core::service::SendNotificationError;
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use serde::Serialize;
use serde_json::json;
use {notification_core::models::Notification, notification_core::models::SendNotificationRequest};
use {scheduled_action_core::ports::RunTarget, scheduled_action_core::ports::RunTrigger};

use super::super::readers::test::Reading;
use super::*;

const OWNER: &str = "macro|owner@example.com";

#[derive(Default)]
pub(in crate::scheduling) struct CapturingIngress(
    pub(in crate::scheduling) Mutex<Vec<serde_json::Value>>,
);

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

fn notifications(
    ingress: &Arc<CapturingIngress>,
    tracker: &TaskTracker,
    wording: Wording,
) -> RoutineRunNotifications<CapturingIngress> {
    RoutineRunNotifications::new(
        Arc::clone(ingress),
        Arc::new(Reading(wording)),
        tracker.clone(),
    )
}

fn finished() -> FinishedRoutineRun {
    FinishedRoutineRun {
        owner: RoxUserIdStr::parse_from_str(OWNER).unwrap(),
        routine_id: uuid::Uuid::nil(),
        run_id: uuid::Uuid::from_u128(7),
        bot: Some(bot_id::ROX_NEW_BOT_ID),
        routine_name: "Morning brief".to_string(),
        parent_name: None,
        trigger: RunTrigger::Scheduled,
        target: RunTarget::Agent,
        end: RunEnd::Succeeded,
        error: None,
        duration: chrono::Duration::seconds(3),
        apps_to_connect: Vec::new(),
        dry_run: false,
    }
}

/// Report a run that ended with `end`, and return what was sent once the
/// send settles.
async fn sent(end: RunEnd) -> Vec<serde_json::Value> {
    sent_for(end, None).await
}

/// The same, for a run of a routine `parent` created.
async fn sent_for(end: RunEnd, parent: Option<&str>) -> Vec<serde_json::Value> {
    sent_with(end, parent, Vec::new()).await
}

/// The same, for a run refused because `apps_to_connect` are needed.
async fn sent_with(
    end: RunEnd,
    parent: Option<&str>,
    apps_to_connect: Vec<String>,
) -> Vec<serde_json::Value> {
    let ingress = Arc::new(CapturingIngress::default());
    let tracker = TaskTracker::new();
    let notifications = notifications(&ingress, &tracker, Wording::English);

    notifications.run_finished(FinishedRoutineRun {
        parent_name: parent.map(str::to_owned),
        end,
        apps_to_connect,
        ..finished()
    });
    tracker.close();
    tracker.wait().await;

    ingress.0.lock().unwrap().clone()
}

/// The owner is told at once that a run waits for them, on their phone too:
/// it goes no further without them. The notice is from the bot and opens the
/// session that asked. A trial, which they watch, sends nothing.
#[tokio::test]
async fn a_run_that_waits_asks_its_owner_and_a_trial_is_silent() {
    let ingress = Arc::new(CapturingIngress::default());
    let tracker = TaskTracker::new();
    let notifications = notifications(&ingress, &tracker, Wording::English);
    let run_id = uuid::Uuid::from_u128(7);
    let owner = RoxUserIdStr::parse_from_str(OWNER).unwrap();

    notifications.run_finished(FinishedRoutineRun {
        dry_run: true,
        ..finished()
    });
    notifications.run_waits(WaitingRoutineRun {
        owner,
        routine_id: uuid::Uuid::nil(),
        routine_name: "Morning brief".to_string(),
        run_id,
        bot: Some(bot_id::ROX_NEW_BOT_ID),
    });
    tracker.close();
    tracker.wait().await;

    let sent = ingress.0.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let request = &sent[0]["req"];
    assert_eq!(request["recipient_ids"], json!([OWNER]));
    assert_eq!(request["notification"]["tag"], "ping");
    assert_eq!(request["notification"]["content"]["agent"]["name"], "Max");
    let entity = &request["notification_entity"];
    assert_eq!(entity["entity_id"], json!(run_id));
    assert_ne!(sent[0]["build_apns"], json!(null));
}

/// One message in place of the run's own, with what to do about it.
#[tokio::test]
async fn an_automation_that_stopped_says_why_in_its_owners_language() {
    for (wording, says) in [
        (
            Wording::English,
            "Morning brief stopped after 3 failed runs in a row. Last error: the mailbox is \
             away. Fix it, then switch the automation on again.",
        ),
        (
            Wording::Russian,
            "Автоматизация «Morning brief» остановлена: 3 неудачных запуска подряд. Последняя \
             ошибка: the mailbox is away. Устраните причину и включите автоматизацию снова.",
        ),
    ] {
        let ingress = Arc::new(CapturingIngress::default());
        let tracker = TaskTracker::new();
        let failed = FinishedRoutineRun {
            end: RunEnd::Failed,
            ..finished()
        };
        notifications(&ingress, &tracker, wording)
            .stopped_after_failures(failed, "the mailbox is away.".to_owned());
        tracker.close();
        tracker.wait().await;

        let sent = ingress.0.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["req"]["notification"]["content"]["body"], says);
    }
}

#[tokio::test]
async fn a_successful_run_notifies_its_owner_in_the_inbox_only() {
    let sent = sent(RunEnd::Succeeded).await;

    assert_eq!(sent.len(), 1);
    let request = &sent[0];
    assert_eq!(request["req"]["recipient_ids"], json!([OWNER]));
    assert_eq!(request["req"]["sender_id"], json!(null));
    assert_eq!(
        request["req"]["notification"]["tag"],
        "routine_run_finished"
    );
    assert_eq!(
        request["req"]["notification"]["content"],
        json!({
            "routineId": uuid::Uuid::nil(),
            "routineName": "Morning brief",
            "outcome": "succeeded",
        })
    );
    assert_eq!(request["build_apns"], json!(null), "no phone push");
}

#[tokio::test]
async fn every_run_that_did_not_succeed_notifies_as_failed() {
    for end in [RunEnd::Failed, RunEnd::Interrupted, RunEnd::AiLimitReached] {
        let sent = sent(end).await;
        assert_eq!(sent.len(), 1, "{end:?}");
        assert_eq!(
            sent[0]["req"]["notification"]["content"]["outcome"], "failed",
            "{end:?}"
        );
    }
}

#[tokio::test]
async fn a_sub_routines_run_names_the_routine_that_created_it() {
    let sent = sent_for(RunEnd::Succeeded, Some("Weekly planning")).await;

    assert_eq!(
        sent[0]["req"]["notification"]["content"]["routineName"],
        "Morning brief · from Weekly planning"
    );
}

#[tokio::test]
async fn a_run_its_owner_stopped_sends_nothing() {
    assert!(sent(RunEnd::Stopped).await.is_empty());
}

#[tokio::test]
async fn a_run_refused_for_a_disconnected_app_names_the_apps_to_reconnect() {
    let sent = sent_with(RunEnd::Failed, None, vec!["Linear".to_string()]).await;

    assert_eq!(sent.len(), 1, "one notification per run, no extra one");
    assert_eq!(
        sent[0]["req"]["notification"]["content"],
        json!({
            "routineId": uuid::Uuid::nil(),
            "routineName": "Morning brief",
            "outcome": "failed",
            "appsToConnect": ["Linear"],
        })
    );
    assert_eq!(sent[0]["build_apns"], json!(null), "no phone push");
}
