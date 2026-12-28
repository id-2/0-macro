use std::future::Future;

use documents_core::models::DocumentError;
use documents_core::storage_usage::StoredVersion;
use shared_types::document::DocumentBasic;

/// Document metadata lookup needed by the upload finalization use case.
pub trait DocumentUploadMetadataPort: Send + Sync {
    /// Fetch the basic document context for a document id.
    fn get_basic_document(
        &self,
        document_id: &str,
    ) -> impl Future<Output = Result<Option<DocumentBasic>, DocumentError>> + Send;

    /// Count a stored version towards its owner's storage.
    fn record_stored_version(
        &self,
        document_id: &str,
        version: StoredVersion,
        size_bytes: i64,
    ) -> impl Future<Output = Result<(), DocumentError>> + Send;
}

/// Object storage read operations needed by the upload finalization use case.
pub trait DocumentObjectReader: Send + Sync {
    /// Read an object as UTF-8 text.
    fn read_utf8_object(
        &self,
        bucket: &str,
        key: &str,
    ) -> impl Future<Output = Result<String, anyhow::Error>> + Send;
}
