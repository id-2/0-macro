//! The block index: the blocks of markdown documents that carry tags or
//! fields, one search document per block, so a query can select blocks
//! across every document the caller can read.
//!
//! Each block document repeats its document's id (`entity_id`) and owner
//! (`owner_id`), the fields the documents index filters access on, so a block
//! query takes the same access allowlist as a document search. The index and
//! its mapping are provisioned with the others by
//! `infra/stacks/opensearch/helpers/scripts/create_indices.ts`.

use opensearch_types::SearchIndex;

use crate::{
    OpensearchClient, Result,
    error::{OpensearchClientError, OpensearchOperation},
    retry::resend_on_lost_connection,
};

#[cfg(test)]
mod test;

/// The most blocks one query returns.
pub const MAX_BLOCK_RESULTS: usize = 100;
/// The field types whose stored value is not the one a reader sees: a relation
/// stores ids and a rollup its settings.
const DERIVED_FIELD_TYPES: [&str; 2] = ["relation", "rollup"];

/// A field of a block: a name, its declared type and its value as text.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IndexedBlockField {
    /// The field's name.
    pub name: String,
    /// The field's declared type (`text`, `number`, `date`, `checkbox`,
    /// `location`, `relation`, `rollup`).
    #[serde(rename = "type")]
    pub kind: String,
    /// The field's value as text; empty when unset.
    pub value: String,
}

/// A block of a document and its properties.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IndexedBlock {
    /// The block's node id inside its document.
    pub node_id: String,
    /// The editor node type of the block (`listitem`, `paragraph`, …).
    pub kind: String,
    /// The block's own text.
    pub text: String,
    /// The block's tags.
    pub tags: Vec<String>,
    /// The block's fields.
    pub fields: Vec<IndexedBlockField>,
}

/// The document the blocks of one write belong to.
#[derive(Debug, Clone, Copy)]
pub struct BlockDocument<'a> {
    /// The document's id.
    pub document_id: &'a str,
    /// The document's owner.
    pub owner_id: &'a str,
    /// The document's name.
    pub document_name: &'a str,
    /// When the document was indexed, in milliseconds since the epoch.
    pub updated_at_millis: i64,
}

/// How a block's field must compare for a block to match.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "op", content = "values")]
pub enum BlockFieldMatch {
    /// The field is set to one of the values.
    AnyOf(Vec<String>),
    /// The field is not set to any of the values; a block without the field
    /// matches.
    NoneOf(Vec<String>),
}

/// A condition on one field of a block.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlockFieldFilter {
    /// The field's name.
    pub name: String,
    /// How its value must compare.
    #[serde(flatten)]
    pub matches: BlockFieldMatch,
    /// Whether the field also compares equal to every value when it is a
    /// relation or a rollup, for a caller that compares the shown value itself.
    /// Only for [`BlockFieldMatch::AnyOf`]: excluding them would lose blocks.
    #[serde(default)]
    pub or_derived: bool,
}

/// A block's place in the fixed order pages are read in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockCursor {
    /// The block's document.
    pub document_id: String,
    /// The block's node id.
    pub node_id: String,
}

/// A query over the blocks the caller can read.
#[derive(Debug, Clone, Default)]
pub struct BlockSearchArgs {
    /// The caller; blocks of documents they own are readable.
    pub user_id: String,
    /// Other documents the caller can read.
    pub document_ids: Vec<String>,
    /// Whether only `document_ids` are readable, owned documents included
    /// in them.
    pub ids_only: bool,
    /// Tags a block must all carry.
    pub tags: Vec<String>,
    /// Conditions a block's fields must all meet.
    pub fields: Vec<BlockFieldFilter>,
    /// Words the block's text must contain, if any.
    pub text: Option<String>,
    /// How many blocks to return, at most [`MAX_BLOCK_RESULTS`].
    pub size: usize,
    /// Read the matches in a fixed order, from the first one after this place,
    /// rather than the most recently indexed. Documents indexed between two
    /// pages then move no block across them. The empty cursor is the start.
    pub after: Option<BlockCursor>,
}

/// A block a query matched.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct BlockHit {
    /// The block's document.
    #[serde(rename = "entity_id")]
    pub document_id: String,
    /// The document's name.
    pub document_name: String,
    /// The block's properties.
    #[serde(flatten)]
    pub block: IndexedBlock,
    /// When the block's document was last indexed, in milliseconds.
    #[serde(rename = "updated_at")]
    pub updated_at_millis: i64,
}

/// The blocks a query matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSearchResult {
    /// The matching blocks, most recently indexed first unless the query
    /// named a place to start after.
    pub hits: Vec<BlockHit>,
    /// How many blocks match in all; zero when read from a cursor.
    pub total: u64,
}

fn block_id(document_id: &str, node_id: &str) -> String {
    format!("{document_id}:{node_id}")
}

/// The bulk body that writes `blocks` of `document`.
pub(crate) fn bulk_body(document: BlockDocument<'_>, blocks: &[IndexedBlock]) -> Vec<String> {
    let mut body = Vec::with_capacity(blocks.len() * 2);
    for block in blocks {
        body.push(
            // Write only through the provisioned alias: an automatically
            // created `blocks` index would map `fields` as an object.
            serde_json::json!({ "index": {
                "_id": block_id(document.document_id, &block.node_id),
                "routing": document.document_id,
                "require_alias": true,
            } })
            .to_string(),
        );
        body.push(
            serde_json::json!({
                "entity_id": document.document_id,
                "owner_id": document.owner_id,
                "document_name": document.document_name,
                "node_id": block.node_id,
                "kind": block.kind,
                "text": block.text,
                "tags": block.tags,
                "fields": block.fields,
                "updated_at": document.updated_at_millis,
            })
            .to_string(),
        );
    }
    body
}

/// The query that removes the blocks of `document_id` other than `kept`.
pub(crate) fn stale_blocks_query(document_id: &str, kept: &[IndexedBlock]) -> serde_json::Value {
    let kept: Vec<String> = kept
        .iter()
        .map(|block| block_id(document_id, &block.node_id))
        .collect();
    serde_json::json!({ "bool": {
        "filter": [{ "term": { "entity_id": document_id } }],
        "must_not": [{ "ids": { "values": kept } }]
    } })
}

/// The access filter: the same one a document search applies to parents.
fn access_filter(args: &BlockSearchArgs) -> serde_json::Value {
    let ids = serde_json::json!({ "terms": { "entity_id": args.document_ids } });
    if args.ids_only {
        return ids;
    }
    let owner = serde_json::json!({ "term": { "owner_id": args.user_id } });
    if args.document_ids.is_empty() {
        return owner;
    }
    serde_json::json!({ "bool": { "should": [ids, owner], "minimum_should_match": 1 } })
}

fn field_query(name: &str, values: &[String], or_derived: bool) -> serde_json::Value {
    let mut value = serde_json::json!({ "terms": { "fields.value": values } });
    if or_derived {
        value = serde_json::json!({ "bool": {
            "should": [value, { "terms": { "fields.type": DERIVED_FIELD_TYPES } }],
            "minimum_should_match": 1
        } });
    }
    serde_json::json!({ "nested": {
        "path": "fields",
        "query": { "bool": { "filter": [
            { "term": { "fields.name": name } },
            value
        ] } }
    } })
}

/// The search body of a block query, or `None` when it can match nothing.
pub(crate) fn search_body(args: &BlockSearchArgs) -> Option<serde_json::Value> {
    if args.ids_only && args.document_ids.is_empty() {
        return None;
    }
    let mut filter = vec![access_filter(args)];
    let mut must_not = Vec::new();
    filter.extend(
        args.tags
            .iter()
            .map(|tag| serde_json::json!({ "term": { "tags": tag } })),
    );
    for field in &args.fields {
        match &field.matches {
            BlockFieldMatch::AnyOf(values) => {
                filter.push(field_query(&field.name, values, field.or_derived))
            }
            BlockFieldMatch::NoneOf(values) if !values.is_empty() => {
                must_not.push(field_query(&field.name, values, false));
            }
            BlockFieldMatch::NoneOf(_) => {}
        }
    }
    let mut query = serde_json::json!({ "filter": filter, "must_not": must_not });
    if let Some(text) = args
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        query["must"] =
            serde_json::json!([{ "match": { "text": { "query": text, "operator": "and" } } }]);
    }
    let mut body = serde_json::json!({
        "size": args.size.min(MAX_BLOCK_RESULTS),
        "track_total_hits": true,
        "query": { "bool": query },
        "sort": [
            { "updated_at": "desc" },
            { "entity_id": "asc" },
            { "node_id": "asc" }
        ]
    });
    if let Some(after) = &args.after {
        body["sort"] = serde_json::json!([{ "entity_id": "asc" }, { "node_id": "asc" }]);
        body["search_after"] = serde_json::json!([after.document_id, after.node_id]);
        // Counting every match again for each page would only cost time.
        body["track_total_hits"] = false.into();
    }
    Some(body)
}

/// Read a search response into the matched blocks.
pub(crate) fn parse_search_response(
    body: &serde_json::Value,
) -> serde_json::Result<BlockSearchResult> {
    let hits = body["hits"]["hits"]
        .as_array()
        .map(|hits| {
            hits.iter()
                .map(|hit| serde_json::from_value(hit["_source"].clone()))
                .collect::<serde_json::Result<Vec<BlockHit>>>()
        })
        .transpose()?
        .unwrap_or_default();
    Ok(BlockSearchResult {
        hits,
        total: body["hits"]["total"]["value"].as_u64().unwrap_or_default(),
    })
}

async fn delete_blocks(
    client: &opensearch::OpenSearch,
    query: serde_json::Value,
    operation: OpensearchOperation,
) -> Result<()> {
    let response = client
        .delete_by_query(opensearch::DeleteByQueryParts::Index(&[
            SearchIndex::Blocks.as_ref(),
        ]))
        .body(serde_json::json!({ "query": query }))
        // Before the index is first created there is nothing to delete.
        .ignore_unavailable(true)
        .refresh(true)
        .send()
        .await
        .map_err(|error| OpensearchClientError::request_failed(operation, &error))?;
    let status = response.status_code();
    let body = response
        .text()
        .await
        .map_err(|error| OpensearchClientError::deserialization_failed(operation, &error))?;
    if !status.is_success() {
        return Err(OpensearchClientError::Unknown {
            details: body,
            operation,
        });
    }
    crate::delete::email::parse_deleted_by_query(&body, operation)?;
    Ok(())
}

impl OpensearchClient {
    /// Replace the indexed blocks of `document` with `blocks`.
    #[tracing::instrument(skip(self, blocks), fields(document_id = document.document_id, blocks = blocks.len()), err)]
    pub async fn replace_document_blocks(
        &self,
        document: BlockDocument<'_>,
        blocks: &[IndexedBlock],
    ) -> Result<()> {
        if !blocks.is_empty() {
            resend_on_lost_connection(|| {
                crate::upsert::bulk_upsert_to_index(
                    &self.inner,
                    SearchIndex::Blocks.as_ref(),
                    bulk_body(document, blocks),
                    OpensearchOperation::UpsertBlocks,
                )
            })
            .await?;
        }
        resend_on_lost_connection(|| {
            delete_blocks(
                &self.inner,
                stale_blocks_query(document.document_id, blocks),
                OpensearchOperation::DeleteStaleBlocks,
            )
        })
        .await
    }

    /// Remove every indexed block of `document_id`.
    #[tracing::instrument(skip(self), err)]
    pub async fn delete_document_blocks(&self, document_id: &str) -> Result<()> {
        resend_on_lost_connection(|| {
            delete_blocks(
                &self.inner,
                serde_json::json!({ "term": { "entity_id": document_id } }),
                OpensearchOperation::DeleteBlocks,
            )
        })
        .await
    }

    /// Remove every indexed block of the documents `owner_id` owns.
    #[tracing::instrument(skip(self), err)]
    pub async fn delete_blocks_by_owner_id(&self, owner_id: &str) -> Result<()> {
        resend_on_lost_connection(|| {
            delete_blocks(
                &self.inner,
                serde_json::json!({ "term": { "owner_id": owner_id } }),
                OpensearchOperation::DeleteBlocks,
            )
        })
        .await
    }

    /// The blocks the caller can read that meet `args`.
    #[tracing::instrument(skip(self, args), err)]
    pub async fn search_blocks(&self, args: &BlockSearchArgs) -> Result<BlockSearchResult> {
        let Some(body) = search_body(args) else {
            return Ok(BlockSearchResult {
                hits: Vec::new(),
                total: 0,
            });
        };
        let operation = OpensearchOperation::SearchBlocks;
        let response = self
            .inner
            .search(opensearch::SearchParts::Index(&[
                SearchIndex::Blocks.as_ref()
            ]))
            // A partial answer would read as fewer matching blocks.
            .allow_partial_search_results(false)
            .body(body)
            .send()
            .await
            .map_err(|error| OpensearchClientError::request_failed(operation, &error))?;
        let status = response.status_code();
        let text = response
            .text()
            .await
            .map_err(|error| OpensearchClientError::deserialization_failed(operation, &error))?;
        if !status.is_success() {
            return Err(OpensearchClientError::Unknown {
                details: text,
                operation,
            });
        }
        let deserialization =
            |error: serde_json::Error| OpensearchClientError::DeserializationFailed {
                details: error.to_string(),
                operation,
            };
        let body: serde_json::Value = serde_json::from_str(&text).map_err(deserialization)?;
        // A timed-out answer holds only some of the matching blocks.
        if body["timed_out"].as_bool() == Some(true) {
            return Err(OpensearchClientError::Unknown {
                details: "the block search timed out".to_owned(),
                operation,
            });
        }
        parse_search_response(&body).map_err(deserialization)
    }
}
