pub use super::archive::{ArchiveLimits, SafeZipArchive, is_safe_entry_path};
pub use super::conversation::{ConvertedConversation, ImportedMessage};
pub use super::host::{Host, Stored};
use super::importer;
pub use super::importer::{ImportSummary, LedgerEntry};
use super::previous;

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
