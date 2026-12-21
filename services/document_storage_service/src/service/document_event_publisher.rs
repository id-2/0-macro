#[cfg(test)]
mod test;

use {documents_core::events::DocumentMacroEvent, documents_core::events::DocumentPurgedMetadata};
use {rox_event_broker_core::EventBrokerError, rox_event_broker_core::RoxEventBroker};

/// Schedules a document-purged event for asynchronous broker delivery.
#[tracing::instrument(skip(event_broker), err)]
pub(crate) fn publish_document_purged_event<B: RoxEventBroker>(
    event_broker: &B,
    document_id: &str,
) -> Result<(), EventBrokerError> {
    let document_id = document_id.to_owned();
    let event =
        DocumentMacroEvent::purged(document_id.clone(), DocumentPurgedMetadata { document_id });

    drop(event_broker.send_event(&event)?);
    Ok(())
}
