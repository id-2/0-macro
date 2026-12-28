//! Desktop Tauri commands for registering, watching, listing, and incrementally rescanning
//! external local folders in place for Knowledge Base indexing.
//!
//! Mirroring `upload_files`, webview JavaScript never passes arbitrary raw filesystem
//! paths over IPC: only folders explicitly selected by the user through the native OS
//! folder dialog are registered under an opaque `kb-folder-<uuid>` token.
//!
//! Each registered folder gets a native filesystem watcher (FSEvents on macOS,
//! `ReadDirectoryChangesW` on Windows, inotify on Linux). Changes are debounced, applied
//! to the in-memory index, and emitted to the webview as [`KB_LOCAL_INDEX_CHANGED_EVENT`]
//! so the frontend re-indexes the affected records. Registrations persist in the app data
//! directory and are restored, rescanned, and watched again on the next launch.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use kb_capture::watcher::{LocalFolderWatcher, watch_local_folder};
use kb_capture::{LocalFolderIndex, LocalIndexConfig, LocalIndexDelta, LocalIndexDeltaKind};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use uuid::Uuid;

const FOLDER_TOKEN_PREFIX: &str = "kb-folder-";

/// Webview event carrying a [`KbLocalFolderScanResult`] after a watched folder changed.
pub(crate) const KB_LOCAL_INDEX_CHANGED_EVENT: &str = "kb-local-index://changed";

/// Quiet period that coalesces a burst of filesystem events (editor saves, copies) into one update.
const WATCH_DEBOUNCE: Duration = Duration::from_millis(400);

/// Registry of watched folders, stored in the app data directory.
const REGISTRY_FILE_NAME: &str = "kb-local-folders.json";

/// Managed Tauri desktop state tracking user-authorized indexed local folders.
#[derive(Clone, Default)]
pub(crate) struct DesktopKbLocalIndexes {
    inner: Arc<Mutex<HashMap<String, RegisteredKbFolder>>>,
    /// Registrations whose folder could not be read at launch, such as one on a disconnected
    /// disk. They stay in the registry, so the next launch or picking the folder again resumes
    /// them under the same ID instead of indexing every file a second time.
    unavailable: Arc<Mutex<Vec<PersistedKbFolder>>>,
}

struct RegisteredKbFolder {
    folder_name: String,
    index: LocalFolderIndex,
    /// Dropping the watcher stops it and ends its debounce thread.
    watcher: Option<LocalFolderWatcher>,
}

/// Persisted registration restored on the next launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedKbFolder {
    folder_id: String,
    root_path: PathBuf,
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
    /// Whether the scan saw every file; only then does a missing file mean it was deleted.
    pub complete: bool,
}

/// Initial registration, incremental rescan, or watcher report returned to the desktop frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KbLocalFolderScanResult {
    pub summary: KbLocalFolderSummary,
    pub deltas: Vec<LocalIndexDelta>,
}

fn summarize(folder_id: &str, folder_name: &str, index: &LocalFolderIndex) -> KbLocalFolderSummary {
    KbLocalFolderSummary {
        folder_id: folder_id.to_string(),
        folder_name: folder_name.to_string(),
        root_path: index.root_path().to_string_lossy().into_owned(),
        file_count: index.snapshot().files.len(),
        scanned_at_ms: index.snapshot().scanned_at_ms,
        complete: index.snapshot().complete,
    }
}

fn validate_folder_id(folder_id: &str) -> Result<(), String> {
    if folder_id.starts_with(FOLDER_TOKEN_PREFIX) {
        Ok(())
    } else {
        Err("invalid local folder identifier".to_string())
    }
}

impl DesktopKbLocalIndexes {
    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, RegisteredKbFolder>>, String> {
        self.inner
            .lock()
            .map_err(|_| "local folder index state poisoned".to_string())
    }

    fn lock_unavailable(&self) -> Result<MutexGuard<'_, Vec<PersistedKbFolder>>, String> {
        self.unavailable
            .lock()
            .map_err(|_| "local folder registry state poisoned".to_string())
    }

    /// Keep a registration whose folder can't be read now.
    fn set_unavailable(&self, folder: PersistedKbFolder) -> Result<(), String> {
        self.lock()?.remove(&folder.folder_id);
        self.lock_unavailable()?.push(folder);
        Ok(())
    }

    /// Take back the ID kept for an unavailable folder with this root.
    fn take_unavailable(&self, root: &Path) -> Result<Option<String>, String> {
        let mut unavailable = self.lock_unavailable()?;
        let position = unavailable
            .iter()
            .position(|folder| folder.root_path == root);
        Ok(position.map(|index| unavailable.remove(index).folder_id))
    }

    /// Scan `path` in place and register it, reusing `folder_id` (restored registrations) or the
    /// ID of an already-registered folder with the same root, else minting a new token.
    pub(crate) fn register_path(
        &self,
        path: &Path,
        folder_id: Option<String>,
    ) -> Result<KbLocalFolderScanResult, String> {
        let (index, deltas) = LocalFolderIndex::scan_initial(path, LocalIndexConfig::default())
            .map_err(|err| format!("failed to scan local folder: {err}"))?;
        let canonical = index.root_path().to_path_buf();
        let folder_name = canonical
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("Indexed Folder")
            .to_string();

        let kept_id = self.take_unavailable(&canonical)?;
        let mut guard = self.lock()?;
        let folder_id = folder_id
            .or(kept_id)
            .or_else(|| {
                guard.iter().find_map(|(id, entry)| {
                    (entry.index.root_path() == canonical).then(|| id.clone())
                })
            })
            .unwrap_or_else(|| format!("{FOLDER_TOKEN_PREFIX}{}", Uuid::new_v4()));

        let summary = summarize(&folder_id, &folder_name, &index);
        // Re-picking a watched folder replaces its snapshot but keeps the running watcher.
        let watcher = guard.remove(&folder_id).and_then(|previous| previous.watcher);
        guard.insert(
            folder_id,
            RegisteredKbFolder {
                folder_name,
                index,
                watcher,
            },
        );

        Ok(KbLocalFolderScanResult { summary, deltas })
    }

    pub(crate) fn rescan(&self, folder_id: &str) -> Result<KbLocalFolderScanResult, String> {
        validate_folder_id(folder_id)?;
        self.update_index(folder_id, LocalFolderIndex::rescan)?
            .ok_or_else(|| "registered local folder not found".to_string())
    }

    /// Apply watcher paths to a registered folder; `None` when it was unregistered meanwhile.
    pub(crate) fn apply_paths(
        &self,
        folder_id: &str,
        paths: &[PathBuf],
    ) -> Result<Option<KbLocalFolderScanResult>, String> {
        self.update_index(folder_id, |index| index.apply_paths_event(paths))
    }

    /// Run `update` on a copy of the folder's index outside the lock, then store the result.
    fn update_index(
        &self,
        folder_id: &str,
        update: impl FnOnce(&mut LocalFolderIndex) -> Result<Vec<LocalIndexDelta>, kb_capture::KbCaptureError>,
    ) -> Result<Option<KbLocalFolderScanResult>, String> {
        let Some((folder_name, mut index)) = self
            .lock()?
            .get(folder_id)
            .map(|entry| (entry.folder_name.clone(), entry.index.clone()))
        else {
            return Ok(None);
        };

        let deltas =
            update(&mut index).map_err(|err| format!("failed to update local folder: {err}"))?;
        let summary = summarize(folder_id, &folder_name, &index);

        if let Some(slot) = self.lock()?.get_mut(folder_id) {
            slot.index = index;
        }
        Ok(Some(KbLocalFolderScanResult { summary, deltas }))
    }

    /// Every indexed file of a folder as `Added` deltas, for reconciling records after a restart.
    pub(crate) fn files(&self, folder_id: &str) -> Result<KbLocalFolderScanResult, String> {
        validate_folder_id(folder_id)?;
        let guard = self.lock()?;
        let entry = guard
            .get(folder_id)
            .ok_or_else(|| "registered local folder not found".to_string())?;
        let deltas = entry
            .index
            .snapshot()
            .files
            .values()
            .map(|file| LocalIndexDelta {
                kind: LocalIndexDeltaKind::Added,
                relative_path: file.relative_path.clone(),
                external_path: file.external_path.clone(),
                previous_sha256: None,
                file: Some(file.clone()),
            })
            .collect();
        Ok(KbLocalFolderScanResult {
            summary: summarize(folder_id, &entry.folder_name, &entry.index),
            deltas,
        })
    }

    pub(crate) fn list(&self) -> Result<Vec<KbLocalFolderSummary>, String> {
        let guard = self.lock()?;
        let mut summaries: Vec<KbLocalFolderSummary> = guard
            .iter()
            .map(|(id, entry)| summarize(id, &entry.folder_name, &entry.index))
            .collect();
        summaries.sort_by(|a, b| {
            a.folder_name
                .cmp(&b.folder_name)
                .then(a.folder_id.cmp(&b.folder_id))
        });
        Ok(summaries)
    }

    pub(crate) fn unregister(&self, folder_id: &str) -> Result<bool, String> {
        validate_folder_id(folder_id)?;
        Ok(self.lock()?.remove(folder_id).is_some())
    }

    fn set_watcher(&self, folder_id: &str, watcher: LocalFolderWatcher) -> Result<(), String> {
        if let Some(entry) = self.lock()?.get_mut(folder_id) {
            entry.watcher = Some(watcher);
        }
        Ok(())
    }

    fn is_watched(&self, folder_id: &str) -> Result<bool, String> {
        Ok(self
            .lock()?
            .get(folder_id)
            .is_some_and(|entry| entry.watcher.is_some()))
    }

    fn persisted(&self) -> Result<Vec<PersistedKbFolder>, String> {
        let guard = self.lock()?;
        let mut folders: Vec<PersistedKbFolder> = guard
            .iter()
            .map(|(id, entry)| PersistedKbFolder {
                folder_id: id.clone(),
                root_path: entry.index.root_path().to_path_buf(),
            })
            .collect();
        drop(guard);
        folders.extend(self.lock_unavailable()?.iter().cloned());
        folders.sort_by(|a, b| a.folder_id.cmp(&b.folder_id));
        Ok(folders)
    }
}

/// Start a native recursive watcher on a registered folder. Debounced batches of changed
/// paths are applied to the index and emitted to the webview when anything changed.
fn start_watcher<R: Runtime>(
    app: &AppHandle<R>,
    state: &DesktopKbLocalIndexes,
    folder_id: &str,
) -> Result<(), String> {
    if state.is_watched(folder_id)? {
        return Ok(());
    }
    let root = state
        .lock()?
        .get(folder_id)
        .map(|entry| entry.index.root_path().to_path_buf())
        .ok_or_else(|| "registered local folder not found".to_string())?;

    let app = app.clone();
    let thread_state = state.clone();
    let thread_folder_id = folder_id.to_string();
    let watcher = watch_local_folder(&root, WATCH_DEBOUNCE, move |paths| {
        apply_watch_batch(&app, &thread_state, &thread_folder_id, &paths)
    })
    .map_err(|err| format!("failed to watch local folder: {err}"))?;

    state.set_watcher(folder_id, watcher)
}

/// Apply one watcher batch; stops the watcher thread once the folder is no longer registered.
fn apply_watch_batch<R: Runtime>(
    app: &AppHandle<R>,
    state: &DesktopKbLocalIndexes,
    folder_id: &str,
    paths: &[PathBuf],
) -> ControlFlow<()> {
    let span = tracing::info_span!(
        "desktop.kb_local_index.watch_round",
        paths = paths.len(),
        deltas = tracing::field::Empty,
    );
    let _entered = span.enter();
    match state.apply_paths(folder_id, paths) {
        Ok(Some(result)) => {
            span.record("deltas", result.deltas.len());
            if !result.deltas.is_empty()
                && let Err(err) = app.emit(KB_LOCAL_INDEX_CHANGED_EVENT, &result)
            {
                tracing::warn!(error = %err, "failed to emit kb local folder changes");
            }
            ControlFlow::Continue(())
        }
        Ok(None) => ControlFlow::Break(()),
        Err(err) => {
            tracing::warn!(error = %err, "failed to apply kb local folder changes");
            ControlFlow::Continue(())
        }
    }
}

fn registry_path<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join(REGISTRY_FILE_NAME))
        .map_err(|err| format!("app data directory unavailable: {err}"))
}

/// Write the current registrations so the next launch can restore them.
fn persist<R: Runtime>(app: &AppHandle<R>, state: &DesktopKbLocalIndexes) -> Result<(), String> {
    let path = registry_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create app data directory: {err}"))?;
    }
    let json = serde_json::to_vec_pretty(&state.persisted()?)
        .map_err(|err| format!("failed to encode local folder registry: {err}"))?;
    std::fs::write(&path, json).map_err(|err| format!("failed to save local folder registry: {err}"))
}

/// Restore persisted registrations in the background: rescan each folder in place and watch it.
/// Folders that can't be read now stay registered for the next launch.
pub(crate) fn restore<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _span = tracing::info_span!("desktop.kb_local_index.restore").entered();
        let path = match registry_path(&app) {
            Ok(path) => path,
            Err(err) => {
                tracing::warn!(error = %err, "kb local folder registry unavailable");
                return;
            }
        };
        let folders: Vec<PersistedKbFolder> = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(folders) => folders,
                Err(err) => {
                    tracing::warn!(error = %err, "kb local folder registry is unreadable");
                    return;
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(err) => {
                tracing::warn!(error = %err, "failed to read kb local folder registry");
                return;
            }
        };

        let state = app.state::<DesktopKbLocalIndexes>().inner().clone();
        for folder in folders {
            if validate_folder_id(&folder.folder_id).is_err() {
                continue;
            }
            let restored = state
                .register_path(&folder.root_path, Some(folder.folder_id.clone()))
                .and_then(|_| start_watcher(&app, &state, &folder.folder_id));
            if let Err(err) = restored {
                tracing::warn!(error = %err, "kb local folder is unavailable");
                let _ = state.set_unavailable(folder);
            }
        }
        if let Err(err) = persist(&app, &state) {
            tracing::warn!(error = %err, "failed to save kb local folder registry");
        }
    });
}

/// Open the native OS directory picker, index the chosen folder in place, watch it, and return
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
        let scan = tauri::async_runtime::spawn_blocking(move || {
            let scan = state.register_path(&folder_path, None)?;
            start_watcher(&app, &state, &scan.summary.folder_id)?;
            persist(&app, &state)?;
            Ok::<_, String>(scan)
        })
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

/// Return every indexed file of a registered folder as `Added` deltas so the frontend can
/// reconcile its records after a restart.
#[tauri::command]
pub(crate) fn list_kb_local_folder_files<R: Runtime>(
    app: AppHandle<R>,
    folder_id: String,
) -> Result<KbLocalFolderScanResult, String> {
    app.state::<DesktopKbLocalIndexes>().files(&folder_id)
}

/// List all local folders currently registered for in-place Knowledge Base indexing.
#[tauri::command]
pub(crate) fn list_kb_local_folders<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<KbLocalFolderSummary>, String> {
    app.state::<DesktopKbLocalIndexes>().list()
}

/// Stop watching and indexing a registered local folder without modifying or deleting any files on disk.
#[tauri::command]
pub(crate) fn unregister_kb_local_folder<R: Runtime>(
    app: AppHandle<R>,
    folder_id: String,
) -> Result<bool, String> {
    let state = app.state::<DesktopKbLocalIndexes>();
    let removed = state.unregister(&folder_id)?;
    if removed {
        persist(&app, state.inner())?;
    }
    Ok(removed)
}

#[cfg(test)]
mod test;
