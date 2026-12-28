//! Relays content uploads to document storage, which publishes the event that
//! search indexing reads.

use std::time::Duration;

use anyhow::Context as _;
use document_storage_service_client::DocumentStorageServiceClient;
use lambda_runtime::tracing;
use s3_key::DocumentKey;

#[cfg(test)]
mod test;

/// The worker handles one upload at a time, so a request that hangs would hold
/// every later one.
const RELAY_TIMEOUT: Duration = Duration::from_secs(30);

/// Tells document storage that an object with a document's content was stored.
pub struct ContentUploadRelay {
    documents: DocumentStorageServiceClient,
    timeout: Duration,
}

impl ContentUploadRelay {
    /// Relay through `documents`.
    pub fn new(documents: DocumentStorageServiceClient) -> Self {
        Self {
            documents,
            timeout: RELAY_TIMEOUT,
        }
    }

    /// Relay the object stored under `key` when it is a document's content.
    /// Repeating it is safe: indexing rereads the document's content.
    #[tracing::instrument(name = "document_upload.relay_content", skip_all, err)]
    pub async fn relay(&self, key: &str) -> Result<(), anyhow::Error> {
        tokio::time::timeout(self.timeout, self.relay_content(key))
            .await
            .context("document storage did not answer in time")?
    }

    async fn relay_content(&self, key: &str) -> Result<(), anyhow::Error> {
        // The finalizer already logged a key it cannot parse.
        let Ok(document_key) = DocumentKey::from_s3_key(key) else {
            return Ok(());
        };
        if !document_key.is_content() {
            return Ok(());
        }
        let Some(document_id) = document_key.document_id() else {
            return Ok(());
        };
        let Some(document) = self.documents.get_document_basic(document_id).await? else {
            tracing::warn!(%document_id, "uploaded document no longer exists; not relayed");
            return Ok(());
        };
        let Some(file_type) = document.try_file_type() else {
            return Ok(());
        };
        self.documents
            .publish_document_content_uploaded(
                document_id,
                file_type,
                document_key.version_id_string(),
            )
            .await?;
        tracing::info!(%document_id, "relayed document content upload");
        Ok(())
    }
}
