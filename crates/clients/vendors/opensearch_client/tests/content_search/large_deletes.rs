//! A delete reaches everything it matches however much that is. OpenSearch
//! adds response headers for every thousand documents one delete-by-query goes
//! through, and past about 50,000 the HTTP client refused the response, though
//! the server had deleted.

use opensearch::{
    BulkParts, OpenSearch,
    indices::{IndicesCreateParts, IndicesDeleteParts},
};
use opensearch_client::{
    OpensearchClient, date_format::EpochMillis, upsert::document::UpsertDocumentArgs,
};
use uuid::Uuid;

use crate::{SEARCH_INDICES, UPDATED_AT_MILLIS, count_documents, refresh, test_clients};

const DOCUMENTS: &str = "documents";
const CHANNEL: &str = "large-delete-channel";
const OTHER_CHANNEL: &str = "large-delete-other-channel";
const OWNER: &str = "macro|large-delete-owner@example.com";

/// Enough that one request's response would carry more than the 100 headers
/// the HTTP client reads.
const CHANNEL_MESSAGES: usize = 60_000;

/// More than one request deletes, so the chunks go in several.
const DOCUMENT_CHUNKS: usize = 10_500;

#[tokio::test]
async fn a_channel_of_sixty_thousand_messages_is_deleted_whole() -> anyhow::Result<()> {
    let (client, raw, _) = test_clients()?;
    let index = format!("large-delete-{}", Uuid::now_v7());
    raw.indices()
        .create(IndicesCreateParts::Index(&index))
        .body(serde_json::json!({
            "settings": { "number_of_shards": 3, "number_of_replicas": 0 },
            "mappings": { "properties": { "entity_id": { "type": "keyword" } } }
        }))
        .send()
        .await?
        .error_for_status_code()?;

    let left = delete_large_channel(&client, &raw, &index).await;
    raw.indices()
        .delete(IndicesDeleteParts::Index(&[&index]))
        .send()
        .await?
        .error_for_status_code()?;
    assert_eq!(left?, (0, 1), "(deleted channel, other channel)");
    Ok(())
}

/// Delete the large channel, returning how many messages it and the other
/// channel have left.
async fn delete_large_channel(
    client: &OpensearchClient,
    raw: &OpenSearch,
    index: &str,
) -> anyhow::Result<(u64, u64)> {
    let mut channels = vec![CHANNEL; CHANNEL_MESSAGES];
    channels.push(OTHER_CHANNEL);
    for batch in channels.chunks(10_000) {
        let body: Vec<String> = batch
            .iter()
            .flat_map(|channel| {
                [
                    serde_json::json!({ "index": {} }).to_string(),
                    serde_json::json!({ "entity_id": channel }).to_string(),
                ]
            })
            .collect();
        raw.bulk(BulkParts::Index(index))
            .body(body)
            .send()
            .await?
            .error_for_status_code()?;
    }
    refresh(raw, index).await?;
    anyhow::ensure!(
        messages_of(raw, index, CHANNEL).await? == CHANNEL_MESSAGES as u64,
        "every message is indexed before the delete"
    );

    client.delete_channel(CHANNEL, Some(index)).await?;
    Ok((
        messages_of(raw, index, CHANNEL).await?,
        messages_of(raw, index, OTHER_CHANNEL).await?,
    ))
}

async fn messages_of(raw: &OpenSearch, index: &str, channel: &str) -> anyhow::Result<u64> {
    count_documents(
        raw,
        index,
        serde_json::json!({ "term": { "entity_id": channel } }),
    )
    .await
}

/// Only a document's parent names its owner, so a delete that took the parent
/// before the last of its chunks would leave chunks nothing finds.
#[tokio::test]
async fn deleting_an_owner_leaves_no_chunk_of_a_large_document() -> anyhow::Result<()> {
    let _one_at_a_time = SEARCH_INDICES.lock().await;
    let (client, raw, _) = test_clients()?;
    let document_id = Uuid::now_v7().to_string();
    let chunks: Vec<_> = (0..DOCUMENT_CHUNKS)
        .map(|n| chunk(&document_id, n))
        .collect::<anyhow::Result<_>>()?;

    let counts = delete_owner_of(&client, &raw, &document_id, &chunks).await;
    // The other tests need empty indices, so nothing stays whatever happened.
    refresh(&raw, DOCUMENTS).await?;
    client.delete_document(&document_id, None).await?;
    assert_eq!(counts?, (DOCUMENT_CHUNKS as u64 + 1, 0));
    Ok(())
}

/// Index the document and delete its owner's documents, returning how many of
/// its search documents there were before and after.
async fn delete_owner_of(
    client: &OpensearchClient,
    raw: &OpenSearch,
    document_id: &str,
    chunks: &[UpsertDocumentArgs],
) -> anyhow::Result<(u64, u64)> {
    let of_document = serde_json::json!({ "term": { "entity_id": document_id } });
    client.bulk_upsert_documents(chunks, None).await?;
    refresh(raw, DOCUMENTS).await?;
    let indexed = count_documents(raw, DOCUMENTS, of_document.clone()).await?;
    client.delete_documents_by_owner_id(OWNER).await?;
    let left = count_documents(raw, DOCUMENTS, of_document).await?;
    Ok((indexed, left))
}

fn chunk(document_id: &str, n: usize) -> anyhow::Result<UpsertDocumentArgs> {
    Ok(UpsertDocumentArgs {
        document_id: document_id.to_owned(),
        node_id: format!("node-{n}"),
        document_name: "A large document".to_owned(),
        file_type: "md".to_owned(),
        owner_id: OWNER.to_owned(),
        raw_content: None,
        content: "a chunk".to_owned(),
        updated_at_millis: EpochMillis::new(UPDATED_AT_MILLIS)?,
        sub_type: None,
        properties: Vec::new(),
        is_email_attachment: false,
    })
}
