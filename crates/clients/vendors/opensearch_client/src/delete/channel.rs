use opensearch_types::SearchIndex;

use super::by_query::{MissingIndex, delete_refreshed};
use crate::{Result, error::OpensearchOperation};

/// Deletes all channel messages with the specified channel_id
#[tracing::instrument(skip(client))]
pub async fn delete_channel_by_id(
    client: &opensearch::OpenSearch,
    channel_id: &str,
    index_override: Option<&str>,
) -> Result<()> {
    delete_refreshed(
        client,
        index_override.unwrap_or(SearchIndex::Channels.as_ref()),
        serde_json::json!({ "term": { "entity_id": channel_id } }),
        OpensearchOperation::DeleteChannelById,
        MissingIndex::Fail,
    )
    .await
}

/// Deletes a particular channel message with the specified channel_id and channel_message_id
#[tracing::instrument(skip(client))]
pub async fn delete_channel_message_by_id(
    client: &opensearch::OpenSearch,
    channel_id: &str,
    channel_message_id: &str,
    index_override: Option<&str>,
) -> Result<()> {
    delete_refreshed(
        client,
        index_override.unwrap_or(SearchIndex::Channels.as_ref()),
        serde_json::json!({ "bool": { "must": [
            { "term": { "entity_id": channel_id } },
            { "term": { "message_id": channel_message_id } }
        ] } }),
        OpensearchOperation::DeleteChannelMessageById,
        MissingIndex::Fail,
    )
    .await
}
