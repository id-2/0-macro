//! `POST /search/blocks`: the blocks with tags or fields, across every
//! document the caller can read, that meet a query.
//!
//! The index query takes the caller's document allowlist, the same one a
//! document search takes. Every hit is then checked again against the
//! database before it is returned: its document must still exist, not be in
//! the trash, and be owned by or shared with the caller. A block the index
//! still holds for a document the caller lost access to is never returned.
//! The recheck reads the same replica and short-lived access cache document
//! search reads, so a revoked share or a trashed document drops out within
//! seconds, as it does from document search.
//!
//! A block is named by its document and node id, the natural key of the
//! document object registry; a caller resolves a block's object from those.

use std::collections::{HashMap, HashSet};

use axum::{
    Json,
    extract::{self, State},
};
use item_filters::DocumentFilters;
use opensearch_client::block::{
    BlockCursor, BlockFieldFilter, BlockFieldMatch, BlockHit, BlockSearchArgs, MAX_BLOCK_RESULTS,
};
use rox_authorization_inbound::{RoxAuthorizationExtractor, UserOnly};
use rox_db_client::document::get_document_history::DocumentHistoryInfo;
use rox_user_id::user_id::RoxUserIdStr;
use search_service_core::adapters::SearchAdapters;
use shared_types::item::{ShareableItem, ShareableItemType};
use shared_types::response::ErrorResponse;
use uuid::Uuid;

use crate::api::context::SearchHandlerState;
use crate::api::search::simple::{SearchError, simple_document::filter_documents};

#[cfg(test)]
mod test;

/// The most conditions of each kind one query takes.
const MAX_CONDITIONS: usize = 16;
/// The most values one field condition takes.
const MAX_VALUES: usize = 64;
/// The most folders one query is narrowed to.
const MAX_PROJECTS: usize = 32;
/// The longest text condition, in characters.
const MAX_TEXT_CHARS: usize = 256;
/// The longest id a cursor takes, in bytes.
const MAX_CURSOR_ID_BYTES: usize = 128;

/// How a field condition compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlockFieldOp {
    /// The field is set to one of the values.
    AnyOf,
    /// The field is set to none of the values, or not set.
    NoneOf,
}

/// A condition on one field of a block.
#[derive(Debug, Clone, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BlockFieldCondition {
    /// The field's name.
    pub name: String,
    /// How the field's value compares.
    pub op: BlockFieldOp,
    /// The values it compares with.
    pub values: Vec<String>,
    /// Whether a relation or rollup with this name matches whatever it stores.
    /// Its shown value depends on other blocks, so the caller compares it.
    /// Only `any_of` reads this.
    #[serde(default)]
    pub or_derived: bool,
}

/// A block's place in the fixed order pages are read in.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "camelCase")]
pub struct BlockQueryCursor {
    /// The block's document.
    pub document_id: String,
    /// The block's node id.
    pub node_id: String,
}

/// A query over blocks.
#[derive(Debug, Clone, Default, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BlockQueryRequest {
    /// Tags a block must all carry.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Conditions its fields must all meet.
    #[serde(default)]
    pub fields: Vec<BlockFieldCondition>,
    /// Words its text must contain.
    #[serde(default)]
    pub text: Option<String>,
    /// Only blocks of documents in these folders (and their subfolders).
    #[serde(default)]
    pub project_ids: Vec<String>,
    /// How many blocks to return, 1 to 100; 100 when left out.
    #[serde(default)]
    pub limit: Option<usize>,
    /// To read every match page by page: the `nextAfter` of the previous page,
    /// or empty ids for the first one. The blocks then come in a fixed order.
    #[serde(default)]
    pub after: Option<BlockQueryCursor>,
}

/// A field of a block.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct BlockFieldValue {
    /// The field's name.
    pub name: String,
    /// The field's type: `text`, `number`, `date`, `checkbox`,
    /// `location`, `relation` or `rollup`. A relation repeats, once per block
    /// it names.
    #[serde(rename = "type")]
    pub kind: String,
    /// The field's value; empty when unset.
    pub value: String,
}

/// A block a query matched.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BlockQueryItem {
    /// The document that holds the block.
    pub document_id: String,
    /// The document's name.
    pub document_name: String,
    /// The folder the document is in, if any.
    pub project_id: Option<String>,
    /// The block's node id inside the document.
    pub node_id: String,
    /// The editor node type of the block.
    pub kind: String,
    /// The block's text.
    pub text: String,
    /// The block's tags.
    pub tags: Vec<String>,
    /// The block's fields.
    pub fields: Vec<BlockFieldValue>,
}

/// The blocks a query matched.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BlockQueryResponse {
    /// The matching blocks the caller can read, most recently indexed first
    /// unless the request has a cursor.
    pub items: Vec<BlockQueryItem>,
    /// Where the next page starts, when the request has a cursor and there may
    /// be one. A page can hold fewer blocks than asked for and still not be
    /// the last.
    pub next_after: Option<BlockQueryCursor>,
}

fn trimmed(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The index arguments of a request, without the access allowlist.
pub(super) fn search_args(request: &BlockQueryRequest) -> Result<BlockSearchArgs, SearchError> {
    let limit = request.limit.unwrap_or(MAX_BLOCK_RESULTS);
    if !(1..=MAX_BLOCK_RESULTS).contains(&limit) {
        return Err(SearchError::InvalidPageSize);
    }
    if request.tags.len() > MAX_CONDITIONS
        || request.fields.len() > MAX_CONDITIONS
        || request.project_ids.len() > MAX_PROJECTS
        || request
            .text
            .as_deref()
            .is_some_and(|text| text.chars().count() > MAX_TEXT_CHARS)
        || request
            .fields
            .iter()
            .any(|field| field.values.len() > MAX_VALUES)
        || request.after.as_ref().is_some_and(|after| {
            after.document_id.len() > MAX_CURSOR_ID_BYTES
                || after.node_id.len() > MAX_CURSOR_ID_BYTES
        })
    {
        return Err(SearchError::TooManyTerms);
    }
    let fields = request
        .fields
        .iter()
        .filter(|field| !field.name.trim().is_empty())
        .map(|field| {
            let values = trimmed(&field.values);
            BlockFieldFilter {
                name: field.name.trim().to_owned(),
                matches: match field.op {
                    BlockFieldOp::AnyOf => BlockFieldMatch::AnyOf(values),
                    BlockFieldOp::NoneOf => BlockFieldMatch::NoneOf(values),
                },
                or_derived: field.or_derived,
            }
        })
        .collect();
    Ok(BlockSearchArgs {
        tags: trimmed(&request.tags),
        fields,
        text: request.text.clone(),
        size: limit,
        after: request.after.as_ref().map(|after| BlockCursor {
            document_id: after.document_id.clone(),
            node_id: after.node_id.clone(),
        }),
        ..Default::default()
    })
}

/// Where the page after `hits` starts, counting hits the caller may not see:
/// nowhere after a short page, or for a query without a cursor.
pub(super) fn next_after(args: &BlockSearchArgs, hits: &[BlockHit]) -> Option<BlockQueryCursor> {
    args.after.as_ref()?;
    let last = hits.last().filter(|_| hits.len() >= args.size)?;
    Some(BlockQueryCursor {
        document_id: last.document_id.clone(),
        node_id: last.block.node_id.clone(),
    })
}

/// The hits the caller may see: of documents that exist, are not in the
/// trash, and that the caller owns or was given access to.
pub(super) fn admit(
    hits: Vec<BlockHit>,
    user_id: &str,
    documents: &HashMap<String, DocumentHistoryInfo>,
    shared: &HashSet<String>,
) -> Vec<BlockQueryItem> {
    hits.into_iter()
        .filter_map(|hit| {
            let document = documents
                .get(&hit.document_id)
                .filter(|document| document.deleted_at.is_none())
                .filter(|document| {
                    document.owner == user_id || shared.contains(&hit.document_id)
                })?;
            Some(BlockQueryItem {
                document_name: document.file_name.clone(),
                project_id: document.project_id.clone(),
                document_id: hit.document_id,
                node_id: hit.block.node_id,
                kind: hit.block.kind,
                text: hit.block.text,
                tags: hit.block.tags,
                fields: hit
                    .block
                    .fields
                    .into_iter()
                    .map(|field| BlockFieldValue {
                        name: field.name,
                        kind: field.kind,
                        value: field.value,
                    })
                    .collect(),
            })
        })
        .collect()
}

/// Leaves out of `documents` the ones whose content their owners keep from the
/// agent `user_id` names. A block is content, whatever level the agent holds.
async fn drop_withheld_from_agent<Adapters: SearchAdapters>(
    adapters: &Adapters,
    user_id: &str,
    documents: &mut HashMap<String, DocumentHistoryInfo>,
) -> Result<(), SearchError> {
    let viewer = RoxUserIdStr::parse_from_str(user_id)
        .map_err(|error| SearchError::InternalError(error.into()))?;
    if !viewer.is_agent_account() || documents.is_empty() {
        return Ok(());
    }
    // Every document has a uuid; one that does not cannot be checked.
    documents.retain(|id, _| Uuid::parse_str(id).is_ok());
    let ids: Vec<Uuid> = documents
        .keys()
        .filter_map(|id| Uuid::parse_str(id).ok())
        .collect();
    let withheld = adapters
        .withheld_from_agent(&viewer, &ids, &[])
        .await
        .map_err(SearchError::InternalError)?;
    documents.retain(|id, _| Uuid::parse_str(id).is_ok_and(|id| !withheld.contains(&id)));
    Ok(())
}

/// Query the blocks with tags or fields across every document the caller can
/// read. Blocks of documents the caller cannot read, or that are in the
/// trash, are never returned.
#[utoipa::path(
    post,
    path = "/search/blocks",
    operation_id = "search_blocks",
    request_body = BlockQueryRequest,
    responses(
        (status = 200, body = BlockQueryResponse),
        (status = 400, body = ErrorResponse),
        (status = 401, body = ErrorResponse),
        (status = 500, body = ErrorResponse),
    )
)]
#[tracing::instrument(skip_all, err)]
pub async fn handler<Adapters: SearchAdapters>(
    State(ctx): State<SearchHandlerState<Adapters>>,
    authorization: RoxAuthorizationExtractor<Adapters::Authorization, UserOnly>,
    extract::Json(request): extract::Json<BlockQueryRequest>,
) -> Result<Json<BlockQueryResponse>, SearchError> {
    let user_id = authorization.authorization.user_context.user_id.as_str();
    if user_id.is_empty() {
        return Err(SearchError::NoUserId);
    }
    let mut args = search_args(&request)?;
    let allowed = filter_documents(
        &ctx,
        user_id,
        &DocumentFilters {
            project_ids: request.project_ids.clone(),
            ..Default::default()
        },
    )
    .await?;
    args.user_id = user_id.to_owned();
    args.document_ids = allowed.document_ids;
    args.ids_only = allowed.ids_only;
    let result = ctx.opensearch_client.search_blocks(&args).await?;

    let next_after = next_after(&args, &result.hits);

    let mut document_ids: Vec<String> = result
        .hits
        .iter()
        .map(|hit| hit.document_id.clone())
        .collect();
    document_ids.sort_unstable();
    document_ids.dedup();
    let mut documents = rox_db_client::document::get_document_history::get_document_history_info(
        &ctx.db,
        user_id,
        &document_ids,
    )
    .await?;
    let shared: HashSet<String> = rox_db_client::item_access::validate_user_accessible_items(
        &ctx.db,
        user_id,
        document_ids
            .iter()
            .map(|id| ShareableItem {
                item_id: id.clone(),
                item_type: ShareableItemType::Document,
            })
            .collect(),
    )
    .await?
    .into_iter()
    .map(|item| item.item_id)
    .collect();
    drop_withheld_from_agent(&ctx.adapters, user_id, &mut documents).await?;
    Ok(Json(BlockQueryResponse {
        items: admit(result.hits, user_id, &documents, &shared),
        next_after,
    }))
}
