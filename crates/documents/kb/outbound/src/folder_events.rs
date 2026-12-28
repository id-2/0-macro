//! Announces Knowledge Base folders on the shared event broker as the folder
//! service announces its own.

use folder_core::events::{ProjectCreatedMetadata, ProjectMacroEvent};
use kb_core::ports::{KbFolderCreated, KbFolderEvents};
use model_owner::Owner;
use rox_event_broker_core::RoxEventBroker;

#[cfg(test)]
mod test;

/// [`KbFolderEvents`] over the host's shared broker.
pub struct BrokerKbFolderEvents<B> {
    broker: B,
}

impl<B> BrokerKbFolderEvents<B> {
    /// Compose from the host's shared broker.
    pub fn new(broker: B) -> Self {
        Self { broker }
    }
}

impl<B: RoxEventBroker> KbFolderEvents for BrokerKbFolderEvents<B> {
    fn folder_created(&self, folder: KbFolderCreated) {
        let project_id = folder.project_id;
        let owner = match Owner::from_principal_str(&folder.owner_user_id) {
            Ok(owner) => owner,
            Err(error) => {
                tracing::error!(?error, %project_id, "kb folder owner is not a principal");
                return;
            }
        };
        let event = ProjectMacroEvent::created(
            project_id.clone(),
            ProjectCreatedMetadata {
                project_id: project_id.clone(),
                owner,
                name: folder.name,
                parent_project_id: folder.parent_project_id,
                created_at: Some(folder.created_at),
            },
        );
        // Delivery continues in the broker's task, which logs its failures.
        if let Err(error) = self.broker.send_event(&event) {
            tracing::error!(?error, %project_id, "unable to enqueue kb folder created event");
        }
    }
}
