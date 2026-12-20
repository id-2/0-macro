//! Desktop Tauri commands for registering, listing, and incrementally rescanning
//! external local folders in place for Knowledge Base indexing.
//!
//! Mirroring `upload_files`, webview JavaScript never passes arbitrary raw filesystem
//! paths over IPC: only folders explicitly selected by the user through the native OS
//! folder dialog are registered under an opaque `kb-folder-<uuid>` token.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use kb_capture::{LocalFolderIndex, LocalIndexConfig, LocalIndexDelta};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use uuid::Uuid;

const FOLDER_TOKEN_PREFIX: &str = "kb-folder-";

/// Managed Tauri desktop state tracking user-authorized indexed local folders.
#[derive(Clone, Default)]
pub(crate) struct DesktopKbLocalIndexes {
    inner: Arc<Mutex<HashMap<String, RegisteredKbFolder>>>,
}

struct RegisteredKbFolder {
    folder_name: String,
    index: LocalFolderIndex,
}

/// Summary metadata for a registered local folder indexed in place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KbLocalFolderSummary {
    pub folder_id: String,
    pub folder_name: String,
    pub root_path: String,
    pub file_count: usize,
    pub scanned_at_ms: u64,
}

/// Initial registration or incremental rescan report returned to the desktop frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KbLocalFolderScanResult {
    pub summary: KbLocalFolderSummary,
    pub deltas: Vec<LocalIndexDelta>,
}

impl DesktopKbLocalIndexes {
    pub(crate) fn register_path(&self, path: &Path) -> Result<KbLocalFolderScanResult, String> {
        let (index, deltas) = LocalFolderIndex::scan_initial(path, LocalIndexConfig::default())
            .map_err(|err| format!("failed to scan local folder: {err}"))?;
        let canonical = index.root_path().to_path_buf();
        let folder_name = canonical
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("Indexed Folder")
            .to_string();

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "local folder index state poisoned".to_string())?;

        // If the user picks an already-registered directory, reuse its folder ID and replace snapshot.
        let folder_id = guard
            .iter()
            .find_map(|(id, entry)| (entry.index.root_path() == canonical).then(|| id.clone()))
            .unwrap_or_else(|| format!("{FOLDER_TOKEN_PREFIX}{}", Uuid::new_v4()));

        let summary = KbLocalFolderSummary {
            folder_id: folder_id.clone(),
            folder_name: folder_name.clone(),
            root_path: canonical.to_string_lossy().into_owned(),
            file_count: index.snapshot().files.len(),
            scanned_at_ms: index.snapshot().scanned_at_ms,
        };

        guard.insert(folder_id, RegisteredKbFolder { folder_name, index });

        Ok(KbLocalFolderScanResult { summary, deltas })
    }

    pub(crate) fn rescan(&self, folder_id: &str) -> Result<KbLocalFolderScanResult, String> {
        if !folder_id.starts_with(FOLDER_TOKEN_PREFIX) {
            return Err("invalid local folder identifier".to_string());
        }

        let mut working = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| "local folder index state poisoned".to_string())?;
            let entry = guard
                .get(folder_id)
                .ok_or_else(|| "registered local folder not found".to_string())?;
            (entry.folder_name.clone(), entry.index.clone())
        };

        let deltas = working
            .1
            .rescan()
            .map_err(|err| format!("failed to rescan local folder: {err}"))?;

        let summary = KbLocalFolderSummary {
            folder_id: folder_id.to_string(),
            folder_name: working.0.clone(),
            root_path: working.1.root_path().to_string_lossy().into_owned(),
            file_count: working.1.snapshot().files.len(),
            scanned_at_ms: working.1.snapshot().scanned_at_ms,
        };

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "local folder index state poisoned".to_string())?;
        if let Some(slot) = guard.get_mut(folder_id) {
            slot.index = working.1;
        }

        Ok(KbLocalFolderScanResult { summary, deltas })
    }

    pub(crate) fn list(&self) -> Result<Vec<KbLocalFolderSummary>, String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| "local folder index state poisoned".to_string())?;
        let mut summaries: Vec<KbLocalFolderSummary> = guard
            .iter()
            .map(|(id, entry)| KbLocalFolderSummary {
                folder_id: id.clone(),
                folder_name: entry.folder_name.clone(),
                root_path: entry.index.root_path().to_string_lossy().into_owned(),
                file_count: entry.index.snapshot().files.len(),
                scanned_at_ms: entry.index.snapshot().scanned_at_ms,
            })
            .collect();
        summaries.sort_by(|a, b| {
            a.folder_name
                .cmp(&b.folder_name)
                .then(a.folder_id.cmp(&b.folder_id))
        });
        Ok(summaries)
    }

    pub(crate) fn unregister(&self, folder_id: &str) -> Result<bool, String> {
        if !folder_id.starts_with(FOLDER_TOKEN_PREFIX) {
            return Err("invalid local folder identifier".to_string());
        }
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "local folder index state poisoned".to_string())?;
        Ok(guard.remove(folder_id).is_some())
    }
}

/// Open the native OS directory picker, index the chosen folder in place, and return
/// its registration summary and initial `Added` deltas.
#[tauri::command]
#[tracing::instrument(name = "desktop.kb_local_index.pick", skip_all, err)]
pub(crate) async fn pick_kb_local_folder<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::Window<R>,
) -> Result<Option<KbLocalFolderScanResult>, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let picked: Option<PathBuf> = rfd::AsyncFileDialog::new()
            .set_parent(&window)
            .pick_folder()
            .await
            .map(|handle| handle.path().to_path_buf());
        let Some(folder_path) = picked else {
            return Ok(None);
        };
        let state = app.state::<DesktopKbLocalIndexes>().inner().clone();
        let scan = tauri::async_runtime::spawn_blocking(move || state.register_path(&folder_path))
            .await
            .map_err(|err| format!("local folder indexing task failed: {err}"))??;
        Ok(Some(scan))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (app, window);
        Err("native folder picker is only supported on macOS and Windows".to_string())
    }
}

/// Rescan a previously registered local folder in place and return `Added`, `Modified`, and `Removed` deltas.
#[tauri::command]
#[tracing::instrument(name = "desktop.kb_local_index.rescan", skip_all, err)]
pub(crate) async fn rescan_kb_local_folder<R: Runtime>(
    app: AppHandle<R>,
    folder_id: String,
) -> Result<KbLocalFolderScanResult, String> {
    let state = app.state::<DesktopKbLocalIndexes>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.rescan(&folder_id))
        .await
        .map_err(|err| format!("local folder rescan task failed: {err}"))?
}

/// List all local folders currently registered for in-place Knowledge Base indexing.
#[tauri::command]
pub(crate) fn list_kb_local_folders<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<KbLocalFolderSummary>, String> {
    app.state::<DesktopKbLocalIndexes>().list()
}

/// Unregister a previously indexed local folder without modifying or deleting any files on disk.
#[tauri::command]
pub(crate) fn unregister_kb_local_folder<R: Runtime>(
    app: AppHandle<R>,
    folder_id: String,
) -> Result<bool, String> {
    app.state::<DesktopKbLocalIndexes>().unregister(&folder_id)
}

#[cfg(test)]
mod test;
