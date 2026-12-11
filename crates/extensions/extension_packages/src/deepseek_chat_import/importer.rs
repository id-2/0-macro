//! Deduplicating ZIP importer with cooperative cancellation for D19.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::archive::{ArchiveLimits, SafeZipArchive};
use super::conversation::convert_conversation;
use super::format::{
    ExportManifest, ExportSessionFile, ExportSessionIndexRow, SUPPORTED_EXPORT_FORMAT_VERSION,
};
use super::host::Host;
use super::{DiagnosticProblem, PackageError, ToolCall};

const RUN_LOCK_KEY: &str = "run/active";
const LAST_RUN_KEY: &str = "run/last";

/// One entry in the deduplication ledger (`ledger/<workspace>/<conversationId>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntry {
    pub workspace_id: String,
    pub conversation_id: String,
    pub content_hash: String,
    pub chat_id: String,
    pub title: String,
    pub imported_at_ms: i64,
}

/// Summary returned after an import run completes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub workspace_id: String,
    pub status: String,
    pub total: usize,
    pub imported: usize,
    pub already_imported: usize,
    pub skipped: usize,
    pub chat_ids: Vec<String>,
}

fn read_limits<H: Host>(host: &H) -> (ArchiveLimits, usize, usize) {
    let defaults = ArchiveLimits::default();
    let max_upload_bytes = host
        .setting("max-upload-bytes")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(defaults.max_upload_bytes);
    let max_entry_bytes = host
        .setting("max-entry-bytes")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(defaults.max_entry_bytes);
    let max_zip_entries = host
        .setting("max-zip-entries")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(defaults.max_zip_entries);
    let max_sessions = host
        .setting("max-sessions")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(1000);
    let max_title_chars = host
        .setting("max-title-chars")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(100);
    (
        ArchiveLimits {
            max_upload_bytes,
            max_entry_bytes,
            max_zip_entries,
        },
        max_sessions,
        max_title_chars,
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn ledger_key(workspace_id: &str, conversation_id: &str) -> String {
    format!("ledger/{workspace_id}/{conversation_id}")
}

/// Import a DeepSeek export ZIP archive into `workspace_id`.
///
/// Guarantees:
/// - Rejects oversized archives and zip-slip path traversal BEFORE inflating any entry.
/// - Deduplicates via `(workspace_id, conversation_id, content_hash)` ledger so re-importing
///   the same archive creates zero duplicate chats.
/// - Checks `host.aborted()` before each conversation so disabling mid-run cancels cleanly,
///   marks the run record `cancelled`, and preserves already-imported chats.
pub async fn import_archive<H: Host>(
    host: &H,
    workspace_id: &str,
    zip_bytes: &[u8],
) -> Result<ImportSummary, PackageError> {
    if host.aborted() {
        return Err(PackageError::new("deactivated", "extension is inactive"));
    }
    if !host.has_permission("files.read") {
        return Err(PackageError::new(
            "permission_denied",
            "files.read is required",
        ));
    }

    let workspace_id = workspace_id.trim();
    if workspace_id.is_empty() {
        return Err(PackageError::new(
            "deepseek-import/target-not-found",
            "workspace id is empty",
        ));
    }

    // Step 1: Validate archive bounds + entire Central Directory BEFORE inflating anything.
    let (limits, max_sessions, max_title_chars) = read_limits(host);
    let mut archive = SafeZipArchive::open(zip_bytes, limits)?;

    if !host.workspace_exists(workspace_id).await? {
        return Err(PackageError::new(
            "deepseek-import/target-not-found",
            format!("workspace {workspace_id} not found"),
        ));
    }

    // Concurrency guard: only one import run per profile at a time.
    if let Some(active) = host.storage_get(RUN_LOCK_KEY).await?
        && active.value.get("status").and_then(Value::as_str) == Some("running")
    {
        return Err(PackageError::new(
            "deepseek-import/busy",
            "another import is already running",
        ));
    }

    if !archive.has_entry("manifest.json") {
        return Err(PackageError::new(
            "deepseek-import/missing-manifest",
            "archive has no manifest.json",
        ));
    }
    if !archive.has_entry("chat_session_index.json") {
        return Err(PackageError::new(
            "deepseek-import/missing-index",
            "archive has no chat_session_index.json",
        ));
    }

    let manifest_bytes = archive.read_entry("manifest.json")?;
    let manifest: ExportManifest = serde_json::from_slice(&manifest_bytes).map_err(|_| {
        PackageError::new(
            "deepseek-import/unreadable-archive",
            "manifest.json is malformed",
        )
    })?;
    if manifest.export_format_version != SUPPORTED_EXPORT_FORMAT_VERSION {
        return Err(PackageError::new(
            "deepseek-import/unsupported-version",
            format!(
                "unsupported export_format_version {}",
                manifest.export_format_version
            ),
        ));
    }

    let index_bytes = archive.read_entry("chat_session_index.json")?;
    let mut index: Vec<ExportSessionIndexRow> =
        serde_json::from_slice(&index_bytes).map_err(|_| {
            PackageError::new(
                "deepseek-import/unreadable-archive",
                "chat_session_index.json is malformed",
            )
        })?;
    if index.is_empty() {
        return Err(PackageError::new(
            "deepseek-import/no-conversations",
            "export lists no conversations",
        ));
    }
    // Most recently updated first, bounded by max_sessions.
    index.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    index.truncate(max_sessions);

    host.storage_set(
        RUN_LOCK_KEY,
        json!({ "status": "running", "workspaceId": workspace_id, "total": index.len(), "done": 0 }),
        None,
    )
    .await?;

    let mut imported = 0usize;
    let mut already_imported = 0usize;
    let mut skipped = 0usize;
    let mut chat_ids = Vec::new();

    for (pos, row) in index.iter().enumerate() {
        if host.aborted() {
            let summary = ImportSummary {
                workspace_id: workspace_id.to_owned(),
                status: "cancelled".to_owned(),
                total: index.len(),
                imported,
                already_imported,
                skipped,
                chat_ids,
            };
            let _ = host
                .storage_set(
                    LAST_RUN_KEY,
                    serde_json::to_value(&summary).unwrap_or(Value::Null),
                    None,
                )
                .await;
            let _ = host.storage_delete(RUN_LOCK_KEY).await;
            return Err(PackageError::new(
                "deepseek-import/cancelled",
                "import cancelled because extension was disabled",
            ));
        }

        let entry_path = format!("chat_sessions/{}.json", row.id);
        if !archive.has_entry(&entry_path) {
            skipped += 1;
            continue;
        }
        let conv_bytes = archive.read_entry(&entry_path)?;
        let content_hash = sha256_hex(&conv_bytes);

        // Deduplication check: same (workspace, conversationId, contentHash) -> skip without creating duplicate.
        let key = ledger_key(workspace_id, &row.id);
        if let Some(existing) = host.storage_get(&key).await?
            && let Ok(entry) = serde_json::from_value::<LedgerEntry>(existing.value)
            && entry.content_hash == content_hash
        {
            already_imported += 1;
            chat_ids.push(entry.chat_id);
            continue;
        }

        let session_file: ExportSessionFile = match serde_json::from_slice(&conv_bytes) {
            Ok(sf) => sf,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        let converted = match convert_conversation(&session_file, max_title_chars) {
            Ok(c) => c,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        let chat_id = host.create_chat(workspace_id, &converted).await?;
        let ledger = LedgerEntry {
            workspace_id: workspace_id.to_owned(),
            conversation_id: row.id.clone(),
            content_hash,
            chat_id: chat_id.clone(),
            title: converted.title,
            imported_at_ms: host.now_ms(),
        };
        host.storage_set(
            &key,
            serde_json::to_value(&ledger).unwrap_or(Value::Null),
            None,
        )
        .await?;
        imported += 1;
        chat_ids.push(chat_id);

        let _ = host
            .storage_set(
                RUN_LOCK_KEY,
                json!({ "status": "running", "workspaceId": workspace_id, "total": index.len(), "done": pos + 1 }),
                None,
            )
            .await;
    }

    let summary = ImportSummary {
        workspace_id: workspace_id.to_owned(),
        status: "completed".to_owned(),
        total: index.len(),
        imported,
        already_imported,
        skipped,
        chat_ids,
    };
    host.storage_set(
        LAST_RUN_KEY,
        serde_json::to_value(&summary).unwrap_or(Value::Null),
        None,
    )
    .await?;
    host.storage_delete(RUN_LOCK_KEY).await?;
    Ok(summary)
}

/// Agent tool (`import-status`): reports last import run and ledger count.
pub async fn dispatch_tool<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    if host.aborted() {
        return Err(PackageError::new("deactivated", "extension is inactive"));
    }
    match call.contribution_id.as_str() {
        "import-status" => {
            let last = host
                .storage_get(LAST_RUN_KEY)
                .await?
                .map(|s| s.value)
                .unwrap_or(Value::Null);
            let ledger_keys = host.storage_list("ledger/", 1000).await?;
            let text = format!("Recorded imported conversations: {}", ledger_keys.len());
            Ok(json!({
                "text": text,
                "data": { "ledgerCount": ledger_keys.len(), "lastRun": last }
            }))
        }
        other => Err(PackageError::new(
            "not_found",
            format!("unknown tool {other}"),
        )),
    }
}

pub async fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
    let mut out = Vec::new();
    if !host.has_permission("files.read") {
        out.push(DiagnosticProblem {
            code: "missing_files_read".to_owned(),
            message_key: "perm_files_read_reason".to_owned(),
        });
    }
    if let Ok(Some(active)) = host.storage_get(RUN_LOCK_KEY).await
        && active.value.get("status").and_then(Value::as_str) == Some("running")
    {
        out.push(DiagnosticProblem {
            code: "import_busy".to_owned(),
            message_key: "error_busy".to_owned(),
        });
    }
    out
}

/// Clears extension ledger & run state; already-imported Rox chats stay untouched.
pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
    let keys = host.storage_list("", 10_000).await?;
    let mut removed = 0usize;
    for key in keys {
        host.storage_delete(&key).await?;
        removed += 1;
    }
    Ok(removed)
}
