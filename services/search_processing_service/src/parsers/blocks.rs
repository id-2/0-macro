//! The blocks of a markdown document that carry tags or fields, read from the
//! editor's JSON the way the web editor reads them: each block keeps its
//! records in its node state (`$`) as `blockTag-…` and `blockField-…` keys
//! whose values are JSON `[position, value]` pairs.

use opensearch_client::block::{IndexedBlock, IndexedBlockField};
use serde_json::{Map, Value};

#[cfg(test)]
mod test;

const TAG_GROUP: &str = "blockTag-";
const FIELD_GROUP: &str = "blockField-";
const MAX_NAME_CHARS: usize = 80;
const MAX_VALUE_CHARS: usize = 2048;
const MAX_NODE_ID_CHARS: usize = 64;
const FIELD_TYPES: [&str; 4] = ["text", "number", "date", "checkbox"];

/// The blocks with tags or fields inside the serialized node `raw_content`
/// and its descendants, in document order. Content that is not editor JSON
/// has none.
pub fn extract_blocks(raw_content: &str) -> Vec<IndexedBlock> {
    let mut blocks = Vec::new();
    if let Ok(node) = serde_json::from_str::<Value>(raw_content) {
        collect(&node, &mut blocks);
    }
    blocks
}

fn collect(node: &Value, blocks: &mut Vec<IndexedBlock>) {
    if let Some(block) = block(node) {
        blocks.push(block);
    }
    for child in children(node) {
        collect(child, blocks);
    }
}

fn children(node: &Value) -> &[Value] {
    node.get("children")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn block(node: &Value) -> Option<IndexedBlock> {
    let state = node.get("$")?.as_object()?;
    let node_id = state.get("id")?.as_str().filter(|id| valid_node_id(id))?;
    // The editor drops both groups when either is malformed; so do we.
    let tags: Vec<String> = records(state, TAG_GROUP)?
        .into_iter()
        .map(|value| value.as_str().and_then(name).map(str::to_owned))
        .collect::<Option<_>>()?;
    let fields: Vec<IndexedBlockField> = records(state, FIELD_GROUP)?
        .into_iter()
        .map(field)
        .collect::<Option<_>>()?;
    if tags.is_empty() && fields.is_empty() {
        return None;
    }
    let mut text = String::new();
    own_text(node, &mut text);
    Some(IndexedBlock {
        node_id: node_id.to_owned(),
        kind: node
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        text: text.trim().to_owned(),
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
fn records<'a>(state: &'a Map<String, Value>, group: &str) -> Option<Vec<Value>> {
    let mut items: Vec<(i64, &'a str, Value)> = Vec::new();
    for (key, raw) in state.iter().filter(|(key, _)| key.starts_with(group)) {
        let raw = match raw {
            Value::Null => continue,
            Value::String(raw) if raw.is_empty() => continue,
            Value::String(raw) => raw,
            _ => return None,
        };
        let Ok(Value::Array(mut pair)) = serde_json::from_str::<Value>(raw) else {
            return None;
        };
        if pair.len() != 2 {
            return None;
        }
        let position = pair[0].as_i64()?;
        items.push((position, key, pair.pop()?));
    }
    items.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    Some(items.into_iter().map(|(_, _, value)| value).collect())
}

fn name(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && value.chars().count() <= MAX_NAME_CHARS).then_some(value)
}

fn field(value: Value) -> Option<IndexedBlockField> {
    let object = value.as_object()?;
    if object.len() != 3 {
        return None;
    }
    let kind = object.get("type")?.as_str()?;
    let value = object.get("value")?.as_str()?;
    if !FIELD_TYPES.contains(&kind) || value.chars().count() > MAX_VALUE_CHARS {
        return None;
    }
    Some(IndexedBlockField {
        name: name(object.get("name")?.as_str()?)?.to_owned(),
        kind: kind.to_owned(),
        value: value.to_owned(),
    })
}

/// The block's own text: its descendants' text without nested lists, which
/// are blocks of their own.
fn own_text(node: &Value, text: &mut String) {
    for child in children(node) {
        match child.get("type").and_then(Value::as_str) {
            Some("list") => {}
            Some("linebreak") => text.push(' '),
            _ => {
                if let Some(part) = child.get("text").and_then(Value::as_str) {
                    text.push_str(part);
                }
                own_text(child, text);
            }
        }
    }
}
