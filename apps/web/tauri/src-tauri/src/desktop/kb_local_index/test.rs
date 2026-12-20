use std::fs;

use kb_capture::LocalIndexDeltaKind;

use super::*;

#[test]
fn registers_rescans_lists_and_unregisters_local_folder_in_place() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("guide.md"), "# Guide\n\nInitial text.").unwrap();
    fs::write(dir.path().join("table.csv"), "id,label\n1,alpha\n").unwrap();

    let state = DesktopKbLocalIndexes::default();
    let initial = state.register_path(dir.path()).unwrap();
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
