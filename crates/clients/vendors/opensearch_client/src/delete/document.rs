use opensearch_types::SearchIndex;

use super::by_query::{MissingIndex, delete_matching, delete_refreshed};
use crate::{Result, error::OpensearchOperation};

/// Deletes all document nodes with the specified document_id
#[tracing::instrument(skip(client))]
pub async fn delete_document_by_id(
    client: &opensearch::OpenSearch,
    document_id: &str,
    index_override: Option<&str>,
) -> Result<()> {
    delete_document_nodes(
        client,
        serde_json::json!({ "term": { "entity_id": document_id } }),
        OpensearchOperation::DeleteDocumentById,
        index_override,
    )
    .await
}

/// Deletes the chunks of `document_id` other than the ones keyed by
/// `node_ids`, the chunks a reindex just wrote; the parent stays.
#[tracing::instrument(skip(client, node_ids), fields(kept = node_ids.len()), err)]
pub async fn delete_document_chunks_except(
    client: &opensearch::OpenSearch,
    document_id: &str,
    node_ids: &[&str],
    index_override: Option<&str>,
) -> Result<()> {
    let kept: Vec<String> = std::iter::once(document_id.to_owned())
        .chain(
            node_ids
                .iter()
                .map(|node_id| format!("{document_id}:{node_id}")),
        )
        .collect();
    delete_document_nodes(
        client,
        serde_json::json!({ "bool": {
            "filter": [{ "term": { "entity_id": document_id } }],
            "must_not": [{ "ids": { "values": kept } }]
        } }),
        OpensearchOperation::DeleteStaleDocumentChunks,
        index_override,
    )
    .await
}

async fn delete_document_nodes(
    client: &opensearch::OpenSearch,
    query: serde_json::Value,
    operation: OpensearchOperation,
    index_override: Option<&str>,
) -> Result<()> {
    delete_refreshed(
        client,
        index_override.unwrap_or(SearchIndex::Documents.as_ref()),
        query,
        operation,
        MissingIndex::Fail,
    )
    .await
}

/// Deletes every document owned by `owner_id`.
///
/// Only parent docs carry `owner_id`, so chunks are matched by their parent's,
/// and go first: once a parent is gone nothing finds its chunks.
#[tracing::instrument(skip(client))]
pub async fn delete_document_by_owner_id(
    client: &opensearch::OpenSearch,
    owner_id: &str,
) -> Result<()> {
    let index = SearchIndex::Documents.as_ref();
    let owned = serde_json::json!({ "term": { "owner_id": owner_id } });
    delete_matching(
        client,
        index,
        serde_json::json!({ "has_parent": { "parent_type": "document", "query": owned } }),
        OpensearchOperation::DeleteDocumentByOwnerId,
    )
    .await?;
    delete_matching(
        client,
        index,
        owned,
        OpensearchOperation::DeleteDocumentByOwnerId,
    )
    .await
}
