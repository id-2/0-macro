//! The tags and fields of a document's blocks, read from the records the web
//! editor keeps in each block's node state the way the editor reads them:
//! `blockTag-…` and `blockField-…` keys whose values are JSON
//! `[position, value]` pairs, ordered by position.

use std::collections::HashSet;

use lexical_client::types::PropertyBlock;
use opensearch_client::block::{IndexedBlock, IndexedBlockField};
use serde_json::Value;

#[cfg(test)]
mod test;

const TAG_GROUP: &str = "blockTag-";
const FIELD_GROUP: &str = "blockField-";
/// Lengths the editor's schema allows, in UTF-16 code units as it counts.
const MAX_NAME_UNITS: usize = 80;
const MAX_VALUE_UNITS: usize = 2048;
const MAX_NODE_ID_CHARS: usize = 64;
/// `Number.MAX_SAFE_INTEGER`: the editor ignores records placed further out.
const MAX_SAFE_POSITION: i64 = (1 << 53) - 1;
const FIELD_TYPES: [&str; 7] = [
    "text", "number", "date", "checkbox", "location", "relation", "rollup",
];
/// A field naming other blocks: their object ids, separated by spaces.
const RELATION: &str = "relation";
/// The most blocks one relation names, as the editor allows.
const MAX_RELATED_BLOCKS: usize = 64;

/// The block's tags and fields, or `None` when it has neither, its id cannot
/// name an object, or a record is malformed: the editor then shows the block
/// without properties, so it is not indexed either.
pub fn index_block(block: &PropertyBlock) -> Option<IndexedBlock> {
    if !valid_node_id(&block.node_id) {
        return None;
    }
    let tags: Vec<String> = records(block, TAG_GROUP)?
        .into_iter()
        .map(|value| value.as_str().and_then(name).map(str::to_owned))
        .collect::<Option<_>>()?;
    let fields: Vec<IndexedBlockField> = records(block, FIELD_GROUP)?
        .into_iter()
        .map(field)
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .flat_map(per_related_block)
        .collect();
    if tags.is_empty() && fields.is_empty() {
        return None;
    }
    Some(IndexedBlock {
        node_id: block.node_id.clone(),
        kind: block.kind.clone(),
        text: block.text.trim().to_owned(),
        tags,
        fields,
    })
}

fn valid_node_id(id: &str) -> bool {
    (1..=MAX_NODE_ID_CHARS).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// The values of a record group in their order, or `None` when one is
/// malformed.
fn records(block: &PropertyBlock, group: &str) -> Option<Vec<Value>> {
    let mut items: Vec<(i64, &str, Value)> = Vec::new();
    for (key, raw) in block
        .records
        .iter()
        .filter(|(key, _)| key.starts_with(group))
    {
        let Ok(Value::Array(mut pair)) = serde_json::from_str::<Value>(raw) else {
            return None;
        };
        if pair.len() != 2 {
            return None;
        }
        let position = pair[0]
            .as_i64()
            .filter(|position| (-MAX_SAFE_POSITION..=MAX_SAFE_POSITION).contains(position))?;
        items.push((position, key, pair.pop()?));
    }
    items.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    Some(items.into_iter().map(|(_, _, value)| value).collect())
}

fn utf16_len(value: &str) -> usize {
    value.encode_utf16().count()
}

fn name(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && utf16_len(value) <= MAX_NAME_UNITS).then_some(value)
}

/// A relation as one field per block it names, so that a query for one of
/// them matches. Other fields, and an empty relation, stay as they are.
fn per_related_block(field: IndexedBlockField) -> Vec<IndexedBlockField> {
    if field.kind != RELATION || field.value.trim().is_empty() {
        return vec![field];
    }
    let mut seen = HashSet::new();
    field
        .value
        .split_whitespace()
        .filter(|target| seen.insert(*target))
        .take(MAX_RELATED_BLOCKS)
        .map(|target| IndexedBlockField {
            value: target.to_owned(),
            ..field.clone()
        })
        .collect()
}

fn field(value: Value) -> Option<IndexedBlockField> {
    let object = value.as_object()?;
    if object.len() != 3 {
        return None;
    }
    let kind = object.get("type")?.as_str()?;
    let value = object.get("value")?.as_str()?;
    if !FIELD_TYPES.contains(&kind) || utf16_len(value) > MAX_VALUE_UNITS {
        return None;
    }
    Some(IndexedBlockField {
        name: name(object.get("name")?.as_str()?)?.to_owned(),
        kind: kind.to_owned(),
        value: value.to_owned(),
    })
}
