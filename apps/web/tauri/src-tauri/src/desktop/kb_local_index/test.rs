use std::fs;

use kb_capture::LocalIndexDeltaKind;

use super::*;

#[test]
fn registers_rescans_lists_and_unregisters_local_folder_in_place() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("guide.md"), "# Guide\n\nInitial text.").unwrap();
    fs::write(dir.path().join("table.csv"), "id,label\n1,alpha\n").unwrap();

    let state = DesktopKbLocalIndexes::default();
    let initial = state.register_path(dir.path(), None).unwrap();
    assert!(initial.summary.folder_id.starts_with(FOLDER_TOKEN_PREFIX));
    assert_eq!(initial.summary.file_count, 2);
    assert_eq!(initial.deltas.len(), 2);

    let listed = state.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].folder_id, initial.summary.folder_id);

    fs::write(dir.path().join("guide.md"), "# Guide\n\nRevised text.").unwrap();
    fs::write(dir.path().join("fresh.txt"), "New note").unwrap();
    fs::remove_file(dir.path().join("table.csv")).unwrap();

    let rescanned = state.rescan(&initial.summary.folder_id).unwrap();
    assert_eq!(rescanned.summary.file_count, 2);
    assert_eq!(rescanned.deltas.len(), 3);
    assert!(
        rescanned
            .deltas
            .iter()
            .any(|d| d.kind == LocalIndexDeltaKind::Added && d.relative_path == "fresh.txt")
    );
    assert!(
        rescanned
            .deltas
            .iter()
            .any(|d| d.kind == LocalIndexDeltaKind::Modified && d.relative_path == "guide.md")
    );
    assert!(
        rescanned
            .deltas
            .iter()
            .any(|d| d.kind == LocalIndexDeltaKind::Removed && d.relative_path == "table.csv")
    );

    assert!(state.unregister(&initial.summary.folder_id).unwrap());
    assert!(state.list().unwrap().is_empty());
    // Files on disk remain completely untouched after unregistering.
    assert!(dir.path().join("guide.md").exists());
}

#[test]
fn watcher_paths_update_the_index_and_stop_after_unregister() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.md"), "first").unwrap();

    let state = DesktopKbLocalIndexes::default();
    let folder_id = state.register_path(dir.path(), None).unwrap().summary.folder_id;

    let notes = dir.path().join("notes.md");
    fs::write(&notes, "second").unwrap();
    let changed = state
        .apply_paths(&folder_id, &[notes.clone()])
        .unwrap()
        .expect("registered folder");
    assert_eq!(changed.deltas.len(), 1);
    assert_eq!(changed.deltas[0].kind, LocalIndexDeltaKind::Modified);
    assert_eq!(
        changed.deltas[0].file.as_ref().unwrap().extracted_text.trim(),
        "second"
    );

    // Applying the same unchanged path again yields no deltas.
    let unchanged = state.apply_paths(&folder_id, &[notes.clone()]).unwrap().unwrap();
    assert!(unchanged.deltas.is_empty());

    state.unregister(&folder_id).unwrap();
    assert!(state.apply_paths(&folder_id, &[notes]).unwrap().is_none());
}

#[test]
fn restored_registrations_keep_their_folder_id_and_list_all_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.md"), "alpha").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/b.txt"), "beta").unwrap();

    let first = DesktopKbLocalIndexes::default();
    let folder_id = first.register_path(dir.path(), None).unwrap().summary.folder_id;
    let persisted = first.persisted().unwrap();
    assert_eq!(persisted.len(), 1);
    assert_eq!(persisted[0].folder_id, folder_id);

    // A fresh launch restores the same token for the same root.
    let restored = DesktopKbLocalIndexes::default();
    restored
        .register_path(&persisted[0].root_path, Some(persisted[0].folder_id.clone()))
        .unwrap();
    let files = restored.files(&folder_id).unwrap();
    let mut paths: Vec<_> = files.deltas.iter().map(|d| d.relative_path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["a.md", "sub/b.txt"]);
    assert!(files.deltas.iter().all(|d| d.kind == LocalIndexDeltaKind::Added));

    assert!(restored.files("not-a-folder").is_err());
}

#[test]
fn an_unavailable_folder_stays_registered_and_resumes_under_its_id() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("disk");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.md"), "alpha").unwrap();
    let first = DesktopKbLocalIndexes::default();
    let folder_id = first.register_path(&root, None).unwrap().summary.folder_id;
    let persisted = first.persisted().unwrap();

    // The next launch happens while the disk is disconnected.
    let away = parent.path().join("away");
    fs::rename(&root, &away).unwrap();
    let state = DesktopKbLocalIndexes::default();
    assert!(state.register_path(&root, Some(folder_id.clone())).is_err());
    state.set_unavailable(persisted[0].clone()).unwrap();
    assert!(state.list().unwrap().is_empty());
    assert_eq!(state.persisted().unwrap(), persisted);

    // Picking the folder again once it is back continues the same registration.
    fs::rename(&away, &root).unwrap();
    let resumed = state.register_path(&root, None).unwrap();
    assert_eq!(resumed.summary.folder_id, folder_id);
    assert_eq!(state.persisted().unwrap(), persisted);
}
