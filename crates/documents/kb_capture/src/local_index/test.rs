use std::fs;

use super::*;
use crate::models::CaptureSourceKind;

#[test]
fn indexes_files_in_place_and_detects_added_modified_and_removed_deltas() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    fs::create_dir_all(root.join("notes")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("data")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();

    fs::write(
        root.join("notes/architecture.md"),
        "# Local Vault\n\nIndexed directly in place.",
    )
    .unwrap();
    fs::write(root.join("notes/todo.txt"), "Review Smart Groups").unwrap();
    fs::write(
        root.join("notes/clip.html"),
        "<html><head><script>bad()</script></head><body><h1>Saved Page</h1><p>Clean &amp; fast.</p></body></html>",
    )
    .unwrap();
    fs::write(
        root.join("data/config.json"),
        r#"{"enabled":true,"limit":25}"#,
    )
    .unwrap();
    fs::write(
        root.join("data/metrics.csv"),
        "metric,value\nlatency_ms,4\n",
    )
    .unwrap();
    fs::write(root.join("src/lib.rs"), "pub fn answer() -> u32 { 42 }\n").unwrap();
    // Ignored hidden git file must never be indexed.
    fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();

    let (mut index, initial_deltas) =
        LocalFolderIndex::scan_initial(root, LocalIndexConfig::default()).unwrap();

    assert_eq!(initial_deltas.len(), 6);
    assert!(
        initial_deltas
            .iter()
            .all(|d| d.kind == LocalIndexDeltaKind::Added)
    );

    let html_entry = index.snapshot().files.get("notes/clip.html").unwrap();
    assert_eq!(html_entry.file_type, "html");
    assert!(html_entry.extracted_text.contains("Saved Page"));
    assert!(html_entry.extracted_text.contains("Clean & fast."));
    assert!(!html_entry.extracted_text.contains("bad()"));

    let json_entry = index.snapshot().files.get("data/config.json").unwrap();
    assert!(json_entry.extracted_text.contains("\"enabled\": true"));

    let code_entry = index.snapshot().files.get("src/lib.rs").unwrap();
    assert_eq!(code_entry.file_type, "rs");
    assert!(code_entry.extracted_text.contains("pub fn answer()"));
    assert_eq!(
        code_entry.to_captured_item().source_kind,
        CaptureSourceKind::LocalIndex
    );

    // Re-scan with zero changes emits zero deltas.
    assert!(index.rescan().unwrap().is_empty());

    // Modify one file, add a new file, and remove one file.
    let old_md_sha = index
        .snapshot()
        .files
        .get("notes/architecture.md")
        .unwrap()
        .content_sha256
        .clone();
    fs::write(
        root.join("notes/architecture.md"),
        "# Local Vault\n\nUpdated second paragraph.",
    )
    .unwrap();
    fs::write(root.join("notes/new_idea.md"), "Fresh note").unwrap();
    fs::remove_file(root.join("notes/todo.txt")).unwrap();

    let deltas = index.rescan().unwrap();
    assert_eq!(deltas.len(), 3);

    let added = deltas
        .iter()
        .find(|d| d.kind == LocalIndexDeltaKind::Added)
        .unwrap();
    assert_eq!(added.relative_path, "notes/new_idea.md");
    assert_eq!(added.file.as_ref().unwrap().extracted_text, "Fresh note");

    let modified = deltas
        .iter()
        .find(|d| d.kind == LocalIndexDeltaKind::Modified)
        .unwrap();
    assert_eq!(modified.relative_path, "notes/architecture.md");
    assert_eq!(
        modified.previous_sha256.as_deref(),
        Some(old_md_sha.as_str())
    );
    assert!(
        modified
            .file
            .as_ref()
            .unwrap()
            .extracted_text
            .contains("Updated second paragraph.")
    );

    let removed = deltas
        .iter()
        .find(|d| d.kind == LocalIndexDeltaKind::Removed)
        .unwrap();
    assert_eq!(removed.relative_path, "notes/todo.txt");
    assert!(removed.previous_sha256.is_some());
    assert!(removed.file.is_none());
}

#[test]
fn targeted_watcher_path_events_emit_incremental_deltas_without_full_walk() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let tracked = root.join("journal.md");
    fs::write(&tracked, "Day 1").unwrap();

    let (mut index, _) = LocalFolderIndex::scan_initial(root, LocalIndexConfig::default()).unwrap();

    // Update existing file via watcher path event.
    fs::write(&tracked, "Day 1 + Day 2").unwrap();
    let mod_deltas = index
        .apply_paths_event(std::slice::from_ref(&tracked))
        .unwrap();
    assert_eq!(mod_deltas.len(), 1);
    assert_eq!(mod_deltas[0].kind, LocalIndexDeltaKind::Modified);

    // Add new file via watcher path event.
    let added_path = root.join("extra.txt");
    fs::write(&added_path, "Extra context").unwrap();
    let add_deltas = index
        .apply_paths_event(std::slice::from_ref(&added_path))
        .unwrap();
    assert_eq!(add_deltas.len(), 1);
    assert_eq!(add_deltas[0].kind, LocalIndexDeltaKind::Added);

    // Remove file via watcher path event.
    fs::remove_file(&added_path).unwrap();
    let rem_deltas = index
        .apply_paths_event(std::slice::from_ref(&added_path))
        .unwrap();
    assert_eq!(rem_deltas.len(), 1);
    assert_eq!(rem_deltas[0].kind, LocalIndexDeltaKind::Removed);
}

#[test]
fn a_file_pushed_past_the_limit_is_not_reported_removed() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("b.md"), "b").unwrap();
    fs::write(dir.path().join("c.md"), "c").unwrap();
    let config = LocalIndexConfig {
        max_files: 2,
        ..LocalIndexConfig::default()
    };
    let (mut index, _) = LocalFolderIndex::scan_initial(dir.path(), config).unwrap();
    assert!(index.snapshot().complete);

    // Sorts first, so the scan now stops before `c.md`.
    fs::write(dir.path().join("a.md"), "a").unwrap();
    let deltas = index.rescan().unwrap();

    assert_eq!(deltas.len(), 1);
    assert_eq!(deltas[0].relative_path, "a.md");
    assert!(index.snapshot().files.contains_key("c.md"));
    assert!(!index.snapshot().complete);

    // A deletion is still reported by a scan that stops early.
    fs::remove_file(dir.path().join("c.md")).unwrap();
    let deltas = index.rescan().unwrap();
    assert_eq!(deltas.len(), 1);
    assert_eq!(deltas[0].kind, LocalIndexDeltaKind::Removed);
    assert_eq!(deltas[0].relative_path, "c.md");
}

#[test]
fn a_folder_that_lost_every_file_at_once_reports_no_deletions() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["a.md", "b.md"].map(|name| dir.path().join(name));
    for file in &files {
        fs::write(file, "text").unwrap();
    }
    let (mut index, _) =
        LocalFolderIndex::scan_initial(dir.path(), LocalIndexConfig::default()).unwrap();

    // What unmounting a disk leaves behind.
    for file in &files {
        fs::remove_file(file).unwrap();
    }
    fs::write(dir.path().join(".DS_Store"), "").unwrap();
    assert!(index.clone().apply_paths_event(&files).is_err());
    assert!(index.rescan().is_err());
    assert_eq!(index.snapshot().files.len(), 2);

    // The disk is back.
    for file in &files {
        fs::write(file, "text").unwrap();
    }
    assert!(index.rescan().unwrap().is_empty());
}

#[test]
fn only_the_watcher_reports_the_last_file_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("only.md");
    fs::write(&file, "text").unwrap();
    let (mut index, _) =
        LocalFolderIndex::scan_initial(dir.path(), LocalIndexConfig::default()).unwrap();

    fs::remove_file(&file).unwrap();
    assert!(index.rescan().is_err());
    let deltas = index.apply_paths_event(&[file]).unwrap();

    assert_eq!(deltas.len(), 1);
    assert_eq!(deltas[0].kind, LocalIndexDeltaKind::Removed);
}

#[test]
fn a_batch_with_a_new_folder_keeps_its_other_changes() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("gone.md");
    fs::write(&gone, "text").unwrap();
    fs::write(dir.path().join("kept.md"), "text").unwrap();
    let (mut index, _) =
        LocalFolderIndex::scan_initial(dir.path(), LocalIndexConfig::default()).unwrap();

    fs::remove_file(&gone).unwrap();
    let sub = dir.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("new.md"), "text").unwrap();
    let deltas = index.apply_paths_event(&[gone, sub]).unwrap();

    let changes: Vec<_> = deltas
        .iter()
        .map(|delta| (delta.relative_path.as_str(), delta.kind))
        .collect();
    assert_eq!(
        changes,
        [
            ("gone.md", LocalIndexDeltaKind::Removed),
            ("sub/new.md", LocalIndexDeltaKind::Added),
        ]
    );
}
