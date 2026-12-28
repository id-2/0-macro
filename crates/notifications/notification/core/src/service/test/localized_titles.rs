use super::*;
use crate::models::apple::{Alert, AlertDictionary, Aps};
use crate::models::queue_message::IngressQueueMessage;

/// A notification titled in English and Russian.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Settled {
    bot: String,
}

impl Notification for Settled {
    const TYPE_NAME: &'static str = "settled";
}

impl NotificationExtIos for Settled {
    type NotifData = Settled;

    fn collapse_key(&self, _entity: &Entity<'_>) -> NotifCollapseKey {
        NotifCollapseKey::new("settled")
    }

    fn as_apns<'a>(
        &self,
        _sender: Option<RoxUserIdStr<'a>>,
        _entity: &Entity<'_>,
        _notification_id: Uuid,
    ) -> Option<APNSPushNotification<Self::NotifData>> {
        Some(APNSPushNotification {
            aps: Aps {
                alert: Some(Alert::Dictionary(AlertDictionary {
                    title: Some(format!("{} finished", self.bot)),
                    body: Some("Tests pass.".to_string()),
                    ..Default::default()
                })),
                ..Default::default()
            },
            push_notification_data: self.clone(),
        })
    }

    fn localized_titles(&self) -> Vec<(Language, String)> {
        vec![(Language::Russian, format!("{} завершил работу", self.bot))]
    }
}

/// Records the title each device endpoint was sent.
#[derive(Default)]
struct RecordingMobileSender(Mutex<BTreeMap<String, Option<String>>>);

impl NotificationSender for RecordingMobileSender {
    async fn send_ios_push_notification<T: Serialize + Send + Sync>(
        &self,
        endpoint_arn: &str,
        notification: &APNSPushNotification<T>,
        _attributes: &crate::models::mobile::MessageAttributes,
    ) -> Result<String, Report> {
        let Some(Alert::Dictionary(alert)) = &notification.aps.alert else {
            return Err(report!("no alert"));
        };
        let title = alert.title.clone();
        self.0.lock().unwrap().insert(endpoint_arn.into(), title);
        Ok("ios-message".to_string())
    }

    async fn send_android_push_notification<T: Serialize + Send + Sync>(
        &self,
        endpoint_arn: &str,
        notification: &crate::models::android::FCMMessage<T>,
        _attributes: &crate::models::mobile::MessageAttributes,
    ) -> Result<String, Report> {
        let title = notification.title.clone();
        self.0.lock().unwrap().insert(endpoint_arn.into(), title);
        Ok("android-message".to_string())
    }
}

fn with_phones(repo: MockRepository, name: &str) -> MockRepository {
    let user = test_user_id(&format!("{name}@example.com"));
    repo.with_device_endpoint(user.clone(), DeviceEndpoint::Ios(format!("ios-{name}")))
        .with_device_endpoint(user, DeviceEndpoint::Android(format!("android-{name}")))
}

/// Sends one notification to `names` through both queues, as production does,
/// and returns the title each of their devices was sent.
async fn delivered_titles(
    repo: MockRepository,
    names: &[&str],
) -> BTreeMap<String, Option<String>> {
    let repo = names
        .iter()
        .fold(repo, |repo, name| with_phones(repo, name));
    let queue = Arc::new(MockQueue::new());
    let ingress = NotificationIngressService::new(repo, queue.clone(), MockStateMachine);
    let request = SendNotificationRequestBuilder {
        notification_entity: EntityType::Document.with_entity_str("session"),
        secondary_notification_entity: None,
        notification: Settled { bot: "Ada".into() },
        sender_id: None,
        recipient_ids: names
            .iter()
            .map(|name| test_user_id(&format!("{name}@example.com")))
            .collect(),
    }
    .into_request()
    .with_apns();
    let queued = IngressQueueMessage::from_request(&request).unwrap();
    ingress.process_from_queue(queued.request).await.unwrap();

    let egress = NotificationEgressService {
        queue: MockQueue::new(),
        repository: MockRepository::new(),
        realtime: MockRealtimeSender,
        mobile: RecordingMobileSender::default(),
        email: MockEmailSender,
        rate_limiter: allowing_rate_limiter(),
        state_machine: MockEgressStateMachine,
        digest_batcher: MockDigestBatcher,
    };
    for message in queue.get_published() {
        let message = serde_json::from_value(message).unwrap();
        let results = egress.deliver_notification(message).await;
        assert!(results.iter().all(Result::is_ok));
    }
    egress.mobile.0.into_inner().unwrap()
}

#[tokio::test]
async fn each_recipient_reads_the_title_in_their_own_language() {
    let repo = MockRepository::new()
        .with_language(test_user_id("rus@example.com"), Some(Language::Russian))
        .with_language(test_user_id("eng@example.com"), Some(Language::English))
        .with_language(test_user_id("ger@example.com"), Some(Language::German));

    let titles = delivered_titles(repo, &["rus", "eng", "ger", "unknown"]).await;

    let expected = [
        ("rus", "Ada завершил работу"),
        ("eng", "Ada finished"),
        // No German title is written, and no language is known for the last.
        ("ger", "Ada finished"),
        ("unknown", "Ada finished"),
    ]
    .iter()
    .flat_map(|(name, title)| {
        ["ios", "android"].map(|platform| (format!("{platform}-{name}"), Some(title.to_string())))
    })
    .collect::<BTreeMap<_, _>>();
    assert_eq!(titles, expected);
}

#[tokio::test]
async fn an_unreadable_language_still_sends_the_alert() {
    let repo = MockRepository::new().with_language(test_user_id("rus@example.com"), None);

    let titles = delivered_titles(repo, &["rus"]).await;

    assert_eq!(titles["ios-rus"].as_deref(), Some("Ada finished"));
    assert_eq!(titles["android-rus"].as_deref(), Some("Ada finished"));
}
