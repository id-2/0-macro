//! Native filesystem watcher (FSEvents on macOS, `ReadDirectoryChangesW` on Windows,
//! inotify on Linux) that reports debounced batches of changed paths under an indexed folder.
//!
//! Feed each batch to [`crate::LocalFolderIndex::apply_paths_event`] to re-index only what
//! changed.

#[cfg(test)]
mod test;

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::models::KbCaptureError;

/// Running native watcher; dropping it stops watching and ends its batching thread.
pub struct LocalFolderWatcher {
    _watcher: RecommendedWatcher,
}

fn watch_error(err: notify::Error) -> KbCaptureError {
    KbCaptureError::Io(std::io::Error::other(err.to_string()))
}

/// Watch `root` recursively. Events arriving within `debounce` of each other are coalesced
/// into one sorted, de-duplicated batch passed to `on_change` on a dedicated thread; returning
/// [`ControlFlow::Break`] stops the thread.
pub fn watch_local_folder<F>(
    root: &Path,
    debounce: Duration,
    on_change: F,
) -> Result<LocalFolderWatcher, KbCaptureError>
where
    F: FnMut(Vec<PathBuf>) -> ControlFlow<()> + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<Vec<PathBuf>>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res
            && !event.paths.is_empty()
        {
            // The receiver only goes away after the batching thread stopped.
            let _ = tx.send(event.paths);
        }
    })
    .map_err(watch_error)?;
    watcher
        .watch(root, RecursiveMode::Recursive)
        .map_err(watch_error)?;

    std::thread::Builder::new()
        .name("kb-local-folder-watch".to_string())
        .spawn(move || batch_loop(&rx, debounce, on_change))?;

    Ok(LocalFolderWatcher { _watcher: watcher })
}

fn batch_loop<F>(rx: &mpsc::Receiver<Vec<PathBuf>>, debounce: Duration, mut on_change: F)
where
    F: FnMut(Vec<PathBuf>) -> ControlFlow<()>,
{
    while let Ok(mut paths) = rx.recv() {
        let deadline = Instant::now() + debounce;
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(remaining) {
                Ok(more) => paths.extend(more),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        paths.sort();
        paths.dedup();
        if on_change(paths).is_break() {
            return;
        }
    }
}
