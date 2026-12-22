//! Server handlers for `rox.forage`.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const PACKAGE_ID: &str = "rox.forage";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolSearch", "toolFetch", "toolDiff"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: String,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

/// Strictly validates absolute `https://` URLs with no userinfo or control chars.
pub fn validate_https_url(url: &str) -> Result<(), PackageError> {
    if url.len() > 2048 {
        return Err(PackageError::new("invalid_input", "url too long"));
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(PackageError::new(
            "invalid_input",
            "url contains invalid characters",
        ));
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(PackageError::new(
            "invalid_input",
            "only https:// urls are allowed",
        ));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(PackageError::new("invalid_input", "invalid url authority"));
    }
    Ok(())
}

/// Computes a hex-encoded SHA-256 content hash prefix.
pub fn hash_content(body: &str) -> String {
    let digest = Sha256::digest(body.as_bytes());
    hex::encode(digest)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    pub url: String,
    pub content_hash: String,
    pub body: String,
}

#[derive(Default)]
pub struct Forage {
    snapshots: BTreeMap<String, Snapshot>,
    seq: u64,
}

impl Forage {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn store_snapshot(&mut self, url: &str, body: &str) -> Result<Snapshot, PackageError> {
        validate_https_url(url)?;
        self.seq += 1;
        let snap = Snapshot {
            id: format!("snap-{}", self.seq),
            url: url.to_owned(),
            content_hash: hash_content(body),
            body: body.to_owned(),
        };
        self.snapshots.insert(snap.id.clone(), snap.clone());
        Ok(snap)
    }

    pub fn tool_search(&self, input: &Value) -> Result<Value, PackageError> {
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing query"))?;
        let needle = query.to_lowercase();
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(10)
            .min(25) as usize;
        let hits: Vec<Value> = self
            .snapshots
            .values()
            .filter(|s| {
                s.url.to_lowercase().contains(&needle) || s.body.to_lowercase().contains(&needle)
            })
            .take(limit)
            .map(|s| {
                json!({
                    "id": s.id,
                    "url": s.url,
                    "contentHash": s.content_hash,
                })
            })
            .collect();
        Ok(json!({ "query": query, "results": hits }))
    }

    pub fn tool_fetch(&mut self, input: &Value) -> Result<Value, PackageError> {
        let url = input
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing url"))?;
        validate_https_url(url)?;
        let snap = self.store_snapshot(url, "")?;
        serde_json::to_value(snap).map_err(|e| PackageError::new("internal", e.to_string()))
    }

    pub fn tool_diff(&self, input: &Value) -> Result<Value, PackageError> {
        let before_id = input
            .get("beforeSnapshotId")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing beforeSnapshotId"))?;
        let after_id = input
            .get("afterSnapshotId")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing afterSnapshotId"))?;
        let before = self
            .snapshots
            .get(before_id)
            .ok_or_else(|| PackageError::new("not_found", "before snapshot not found"))?;
        let after = self
            .snapshots
            .get(after_id)
            .ok_or_else(|| PackageError::new("not_found", "after snapshot not found"))?;

        let old_lines: Vec<&str> = before.body.lines().collect();
        let new_lines: Vec<&str> = after.body.lines().collect();
        let max_len = old_lines.len().max(new_lines.len());
        let mut lines = vec![
            format!("--- a/{before_id}.txt"),
            format!("+++ b/{after_id}.txt"),
        ];
        let mut additions = 0usize;
        let mut deletions = 0usize;
        for idx in 0..max_len {
            let a = old_lines.get(idx).copied();
            let b = new_lines.get(idx).copied();
            if a == b {
                if let Some(line) = a {
                    lines.push(format!(" {line}"));
                }
            } else {
                if let Some(line) = a {
                    lines.push(format!("-{line}"));
                    deletions += 1;
                }
                if let Some(line) = b {
                    lines.push(format!("+{line}"));
                    additions += 1;
                }
            }
        }
        Ok(json!({
            "beforeSnapshotId": before_id,
            "afterSnapshotId": after_id,
            "additions": additions,
            "deletions": deletions,
            "patch": lines.join("\n"),
        }))
    }
}
