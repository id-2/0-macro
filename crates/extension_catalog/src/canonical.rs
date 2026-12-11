//! Canonical serialization of every document the catalog writes.
//!
//! Object keys are sorted by byte order at every level, indentation is two spaces, the file ends
//! with one LF, and numbers are integers. The same value always gives the same bytes, so `pack`
//! run twice gives a byte-identical `release.json` and CI can compare committed files byte for
//! byte. Signatures cover these bytes through their SHA-256.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::CatalogError;

/// Canonical bytes of `value`.
pub fn to_canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, CatalogError> {
    let tree = serde_json::to_value(value)
        .map_err(|err| CatalogError::Internal(format!("serialize: {err}")))?;
    let sorted = sort_keys(tree)?;

    let mut bytes = serde_json::to_vec_pretty(&sorted)
        .map_err(|err| CatalogError::Internal(format!("serialize: {err}")))?;
    bytes.push(b'\n');

    Ok(bytes)
}

/// Decodes a catalog document. Unknown members fail through `deny_unknown_fields`; the error
/// names the JSON path and never echoes the value.
pub fn from_json<T: DeserializeOwned>(bytes: &[u8], what: &str) -> Result<T, CatalogError> {
    serde_json::from_slice(bytes)
        .map_err(|err| CatalogError::SchemaInvalid(format!("{what}: {err}")))
}

// Rebuilds every object with its keys inserted in sorted order. This gives sorted output both
// with serde_json's default BTreeMap and with its `preserve_order` feature, which some other
// workspace crate may enable.
fn sort_keys(value: Value) -> Result<Value, CatalogError> {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));

            let mut sorted = Map::new();
            for (key, child) in entries {
                sorted.insert(key, sort_keys(child)?);
            }

            Ok(Value::Object(sorted))
        }
        Value::Array(items) => items
            .into_iter()
            .map(sort_keys)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::Number(number) if number.is_f64() => Err(CatalogError::Internal(format!(
            "catalog documents hold integers only, found {number}"
        ))),
        other => Ok(other),
    }
}
