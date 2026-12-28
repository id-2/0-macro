use std::sync::{Arc, Mutex};

use chrono::Utc;
use kb_core::ports::{KbFolderCreated, KbFolderEvents as _};
use rox_event_broker_core::{EventBrokerError, RoxEvent, RoxEventBroker};

use super::BrokerKbFolderEvents;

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

fn folder(owner: &str) -> KbFolderCreated {
    KbFolderCreated {
        project_id: "folder-1".to_owned(),
        owner_user_id: owner.to_owned(),
        name: "Research".to_owned(),
        parent_project_id: Some("root-1".to_owned()),
        created_at: Utc::now(),
    }
}

#[tokio::test]
async fn a_folder_is_announced_as_a_created_project() {
    let broker = RecordingBroker::default();

    BrokerKbFolderEvents::new(broker.clone()).folder_created(folder("macro|a@example.com"));

    let sent = broker.0.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["event_type"], "project.created");
    assert_eq!(sent[0]["metadata"]["project_id"], "folder-1");
    assert_eq!(sent[0]["metadata"]["name"], "Research");
    assert_eq!(sent[0]["metadata"]["parent_project_id"], "root-1");
}

#[tokio::test]
async fn an_owner_that_is_no_principal_is_not_announced() {
    let broker = RecordingBroker::default();

    BrokerKbFolderEvents::new(broker.clone()).folder_created(folder("nobody"));

    assert!(broker.0.lock().unwrap().is_empty());
}
