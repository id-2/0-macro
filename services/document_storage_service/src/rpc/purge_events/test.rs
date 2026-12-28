use std::sync::{Arc, Mutex};

use entity_registry_core::Owner;
use rox_event_broker_core::{EventBrokerError, RoxEvent, RoxEventBroker};

use super::publish_purged_items;

/// Records the wire form of every event it is given.
#[derive(Clone, Default)]
struct RecordingBroker(Arc<Mutex<Vec<serde_json::Value>>>);

impl RoxEventBroker for RecordingBroker {
    fn send_event<E: RoxEvent + ?Sized>(
        &self,
        event: &E,
    ) -> Result<tokio::task::JoinHandle<Result<(), EventBrokerError>>, EventBrokerError> {
        self.0
            .lock()
            .unwrap()
            .push(serde_json::to_value(event.event()).unwrap());
        Ok(tokio::spawn(async { Ok(()) }))
    }
}

#[tokio::test]
async fn every_deleted_item_is_announced_as_purged() {
    let broker = RecordingBroker::default();
    let owner = Owner::from_principal_str("macro|leaver@example.com").unwrap();

    publish_purged_items(
        &broker,
        &owner,
        &["doc-1".to_owned(), "doc-2".to_owned()],
        vec!["chat-1".to_owned()],
        vec!["folder-1".to_owned()],
    );

    let sent = broker.0.lock().unwrap().clone();
    let of_type = |event_type: &str| {
        sent.iter()
            .filter(|event| event["event_type"] == event_type)
            .map(|event| event["metadata"].clone())
            .collect::<Vec<_>>()
    };
    let documents = of_type("document.purged");
    assert_eq!(documents.len(), 2, "{sent:?}");
    assert_eq!(documents[0]["document_id"], "doc-1");
    assert_eq!(documents[1]["document_id"], "doc-2");
    assert_eq!(of_type("chat.permanently_deleted")[0]["chat_id"], "chat-1");
    assert_eq!(
        of_type("project.permanently_deleted")[0]["purged_project_ids"],
        serde_json::json!(["folder-1"])
    );
    assert_eq!(sent.len(), 4);
}
