//! Current Markdown for reads an approved agent request opened.
use agent_object_access_core::ports::AccessError;
use agent_object_access_outbound::contents::LiveMarkdown;
use async_trait::async_trait;
use documents_core::text::LiveMarkdownReader;
use documents_outbound::clients::LexicalDocuments;

/// The lexical service, as agent object access reads it.
pub struct LexicalMarkdown(pub LexicalDocuments);

#[async_trait]
impl LiveMarkdown for LexicalMarkdown {
    async fn markdown(&self, document_id: &str) -> Result<String, AccessError> {
        LiveMarkdownReader::markdown(&self.0, document_id)
            .await
            .map_err(|_| {
                // The error can quote the document, so only the fact is logged.
                tracing::warn!(document_id, "document text unavailable for an agent read");
                AccessError::Unavailable
            })
    }
}
