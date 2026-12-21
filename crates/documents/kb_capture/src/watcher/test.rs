use std::fs;
use std::sync::mpsc;

use super::*;
use crate::{LocalFolderIndex, LocalIndexConfig, LocalIndexDeltaKind};

const DEBOUNCE: Duration = Duration::from_millis(150);
const EVENT_TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn native_events_reindex_changed_files_in_place() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.md"), "first draft").unwrap();
    let (mut index, initial) =
        LocalFolderIndex::scan_initial(dir.path(), LocalIndexConfig::default()).unwrap();
    assert_eq!(initial.len(), 1);

    let (tx, rx) = mpsc::channel();
    let _watcher = watch_local_folder(index.root_path(), DEBOUNCE, move |paths| {
        let _ = tx.send(paths);
        ControlFlow::Continue(())
    })
    .unwrap();

    fs::write(dir.path().join("notes.md"), "second draft").unwrap();
    fs::write(dir.path().join("fresh.txt"), "new file").unwrap();

    // FSEvents may split one burst across batches; apply until both changes are seen.
    let mut kinds = Vec::new();
    let deadline = Instant::now() + EVENT_TIMEOUT;
    while kinds.len() < 2 {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .expect("watcher reported both changes in time");
        let paths = rx.recv_timeout(remaining).expect("watcher batch");
        for delta in index.apply_paths_event(&paths).unwrap() {
            kinds.push((delta.relative_path, delta.kind));
        }
    }
    kinds.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        kinds,
        vec![
            ("fresh.txt".to_string(), LocalIndexDeltaKind::Added),
            ("notes.md".to_string(), LocalIndexDeltaKind::Modified),
        ]
    );
    // The folder is indexed in place: nothing was copied or moved.
    assert_eq!(
        fs::read_to_string(dir.path().join("notes.md")).unwrap(),
        "second draft"
    );
}

#[test]
fn dropping_the_watcher_stops_reporting() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel::<Vec<PathBuf>>();
    let watcher = watch_local_folder(dir.path(), DEBOUNCE, move |paths| {
        let _ = tx.send(paths);
        ControlFlow::Continue(())
    })
    .unwrap();
    drop(watcher);

    fs::write(dir.path().join("late.md"), "ignored").unwrap();
    // The sender lives in the dropped watcher, so the channel closes instead of delivering.
    assert!(matches!(
        rx.recv_timeout(EVENT_TIMEOUT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
}
