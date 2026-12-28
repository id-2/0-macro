//! Events that tell other services what an account deletion purged.

use ai_chat_core::events::{ChatMacroEvent, ChatPermanentlyDeletedMetadata};
use documents_core::events::{DocumentMacroEvent, DocumentPurgedMetadata};
use entity_registry_core::Owner;
use folder_core::events::{ProjectMacroEvent, ProjectPermanentlyDeletedMetadata};
use rox_event_broker_core::{EventBrokerError, RoxEventBroker};

#[cfg(test)]
mod test;

/// Announce the purged rows, so no consumer keeps them: search holds their
/// names and text until told. The rows are gone, so a failure is only logged.
pub(super) fn publish_purged_items<B: RoxEventBroker>(
    broker: &B,
    owner: &Owner,
    document_ids: &[String],
    chat_ids: Vec<String>,
    project_ids: Vec<String>,
) {
    let log_failure = |id: &str, error: EventBrokerError| {
        tracing::error!(?error, %id, "unable to enqueue purge event of a deleted account's item");
    };
    for document_id in document_ids {
        let event = DocumentMacroEvent::purged(
            document_id.clone(),
            DocumentPurgedMetadata {
                document_id: document_id.clone(),
            },
        );
        if let Err(error) = broker.send_event(&event) {
            log_failure(document_id, error);
        }
    }
    for chat_id in chat_ids {
        let event = ChatMacroEvent::permanently_deleted(ChatPermanentlyDeletedMetadata {
            chat_id: chat_id.clone(),
            actor_user_id: None,
            project_id: None,
        });
        if let Err(error) = broker.send_event(&event) {
            log_failure(&chat_id, error);
        }
    }
    for project_id in project_ids {
        let event = ProjectMacroEvent::permanently_deleted(
            project_id.clone(),
            ProjectPermanentlyDeletedMetadata {
                project_id: project_id.clone(),
                owner: owner.clone(),
                actor_user_id: None,
                parent_project_id: None,
                purged_project_ids: vec![project_id.clone()],
                purged_document_ids: Vec::new(),
                purged_chat_ids: Vec::new(),
            },
        );
        if let Err(error) = broker.send_event(&event) {
            log_failure(&project_id, error);
        }
    }
}
