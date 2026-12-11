//! DeepSeek chat export (`export_format_version: 3`) schemas.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-deepseek-chat-import`
//! (`packages/experimental/deepseek-chat-import/src/format.ts`, rev
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`, MIT, Copyright (c) 2026 DeepSeek).
//! Notices: `extensions/rox.ext.deepseek-chat-import/NOTICE`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Only `manifest.json` export format version supported by this importer.
pub const SUPPORTED_EXPORT_FORMAT_VERSION: u32 = 3;

#[derive(Clone, Debug, Deserialize)]
pub struct ExportManifest {
    pub export_format_version: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExportSessionIndexRow {
    pub id: String,
    pub inserted_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExportSessionFile {
    pub id: String,
    pub title: Option<String>,
    #[serde(default)]
    pub current_message_id: Option<u64>,
    pub inserted_at: String,
    pub messages: Vec<ExportMessage>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExportMessage {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub role: ExportRole,
    pub status: String,
    pub inserted_at: String,
    pub fragments: Vec<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum ExportRole {
    USER,
    ASSISTANT,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SearchResultItem {
    pub url: String,
    pub title: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ReadLinkItem {
    pub url: Option<String>,
    pub title: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExportFileEntry {
    pub id: String,
    pub file_name: String,
    #[serde(default)]
    pub file_size: u64,
    pub is_image: bool,
    pub export_path: Option<String>,
}

/// Basic RFC3339 timestamp sanity check (`YYYY-MM-DDTHH:MM:SS...Z`).
pub fn is_valid_timestamp(raw: &str) -> bool {
    let s = raw.trim();
    s.len() >= 20
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && (s.as_bytes()[10] == b'T' || s.as_bytes()[10] == b't' || s.as_bytes()[10] == b' ')
        && s.as_bytes()[13] == b':'
        && s.as_bytes()[16] == b':'
}
