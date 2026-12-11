//! Server module of `rox.ext.deepseek-chat-import` (D19: DeepSeek chat import).
//!
//! Imports DeepSeek website export ZIP archives (`export_format_version: 3`) into
//! a chosen Rox workspace with strict pre-inflation zip-slip & size guards,
//! SHA-256 content-hash deduplication, and cooperative cancellation on disable.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-deepseek-chat-import` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.ext.deepseek-chat-import/NOTICE`.

pub mod archive;
pub mod conversation;
pub mod format;
pub mod host;
pub mod importer;
pub mod previous;

#[cfg(test)]
mod test;

pub use archive::{ArchiveLimits, SafeZipArchive, is_safe_entry_path};
pub use conversation::{ConvertedConversation, ImportedMessage};
pub use host::{Host, Stored};
pub use importer::{ImportSummary, LedgerEntry};

use serde_json::Value;

pub const PACKAGE_ID: &str = "rox.ext.deepseek-chat-import";
pub const VERSION: &str = "0.1.1";
pub const VERSION_PREVIOUS: &str = previous::VERSION;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticProblem {
    pub code: String,
    pub message_key: String,
}

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub session_id: Option<String>,
    pub input: Value,
}

#[derive(Clone, Debug)]
pub struct TaskRun {
    pub contribution_id: String,
    pub run_id: String,
}

pub struct DeepseekChatImport;

impl DeepseekChatImport {
    pub const HANDLERS: &'static [&'static str] = &["toolImportStatus", "runImportTask"];

    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        importer::dispatch_tool(host, &call).await
    }

    pub async fn run_task<H: Host>(host: &H, run: TaskRun) -> Result<(), PackageError> {
        if run.contribution_id == "import-gc" && !host.aborted() {
            // Reclaim stale active lock if a worker died unexpectedly.
            if let Ok(Some(active)) = host.storage_get("run/active").await
                && active.value.get("status").and_then(Value::as_str) == Some("stale")
            {
                let _ = host.storage_delete("run/active").await;
            }
        }
        Ok(())
    }

    pub async fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
        importer::diagnose(host).await
    }

    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        importer::delete_data(host).await
    }
}
