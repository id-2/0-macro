use super::*;
use crate::executor_adapters::ExecutorErrorCode;
use crate::executor_adapters::files::FilesConfinement;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::TempDir;

#[test]
fn find_edit_revision_save_and_reread() {
    let ws = TempDir::new().unwrap();
    fs::create_dir_all(ws.path().join("src")).unwrap();
    fs::write(ws.path().join("src/a.ts"), "const rate = 1;\n").unwrap();
    fs::write(ws.path().join("src/b.ts"), "export const other = 2;\n").unwrap();
    fs::write(ws.path().join("README.md"), "# Workspace\n").unwrap();

    let mut editor = WorkspaceEditorService::new(ws.path(), EditorConfig::default()).unwrap();

    // 1. Search "rate" -> 1 hit at src/a.ts line 1.
    let search = editor.search_text("rate", false, true).unwrap();
    assert!(!search.truncated);
    assert_eq!(search.hits.len(), 1);
    assert_eq!(search.hits[0].path, "src/a.ts");
    assert_eq!(search.hits[0].line, 1);

    // 2. Open hit, edit 1 -> 2, save with expected SHA-256.
    let opened = editor.read_file("src/a.ts", true).unwrap();
    assert!(!opened.read_only);
    let outcome = editor
        .write_if_revision("src/a.ts", "const rate = 2;\n", Some(&opened.sha256), true)
        .unwrap();
    let new_sha = match outcome {
        WriteOutcome::Written { sha256 } => sha256,
        WriteOutcome::Conflict { .. } => panic!("unexpected conflict"),
    };
    assert_ne!(new_sha, opened.sha256);

    // 3. Re-read returns updated content.
    let reread = editor.read_file("src/a.ts", true).unwrap();
    assert_eq!(reread.content, "const rate = 2;\n");
    assert_eq!(reread.sha256, new_sha);
}

#[test]
fn concurrent_external_edit_triggers_conflict_not_silent_overwrite() {
    let ws = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    fs::create_dir_all(ws.path().join("src")).unwrap();
    let file_path = ws.path().join("src/a.ts");
    fs::write(&file_path, "const rate = 1;\n").unwrap();
    fs::write(outside.path().join("leak.txt"), "secret").unwrap();
    symlink(
        outside.path().join("leak.txt"),
        ws.path().join("escape.txt"),
    )
    .unwrap();

    let mut editor = WorkspaceEditorService::new(ws.path(), EditorConfig::default()).unwrap();
    let opened = editor.read_file("src/a.ts", true).unwrap();
    let r1 = opened.sha256.clone();

    // Concurrent outside writer updates file to revision R2.
    fs::write(&file_path, "const rate = 99; // external edit\n").unwrap();
    let r2 = FilesConfinement::sha256_hex(b"const rate = 99; // external edit\n");

    // Save with stale expected revision R1 -> Conflict with R2; disk unchanged.
    let outcome = editor
        .write_if_revision("src/a.ts", "const rate = 2;\n", Some(&r1), true)
        .unwrap();
    match outcome {
        WriteOutcome::Conflict {
            current_sha256,
            current_content,
        } => {
            assert_eq!(current_sha256, r2);
            assert_eq!(current_content, "const rate = 99; // external edit\n");
        }
        WriteOutcome::Written { .. } => panic!("must not silently overwrite external edit"),
    }
    assert_eq!(
        fs::read_to_string(&file_path).unwrap(),
        "const rate = 99; // external edit\n"
    );

    // Explicit Overwrite (expected_sha256 = None) succeeds cleanly.
    let overwritten = editor
        .write_if_revision("src/a.ts", "const rate = 2;\n", None, true)
        .unwrap();
    assert!(matches!(overwritten, WriteOutcome::Written { .. }));
    assert_eq!(fs::read_to_string(&file_path).unwrap(), "const rate = 2;\n");

    // Symlink outside workspace is refused with path_escape.
    assert_eq!(
        editor.read_file("escape.txt", true).unwrap_err().code,
        ExecutorErrorCode::PathEscape
    );
}

#[test]
fn disable_clears_search_cache_and_delete_data_clears_tabs() {
    let ws = TempDir::new().unwrap();
    fs::write(ws.path().join("one.ts"), "export const one = 1;\n").unwrap();
    fs::write(ws.path().join("two.ts"), "export const two = 2;\n").unwrap();

    let mut editor = WorkspaceEditorService::new(ws.path(), EditorConfig::default()).unwrap();
    editor.save_tabs("sess-1", vec!["one.ts".into(), "two.ts".into()]);
    let _ = editor.search_text("export", false, true).unwrap();
    assert_eq!(editor.search_cache_len(), 2);

    // Disable: search cache dropped, disk untouched, saved tabs kept for re-enable.
    editor.disable();
    assert_eq!(editor.search_cache_len(), 0);
    assert_eq!(
        editor.saved_tabs("sess-1"),
        Some(&["one.ts".to_owned(), "two.ts".to_owned()][..])
    );
    assert_eq!(
        editor.read_file("one.ts", true).unwrap_err().code,
        ExecutorErrorCode::GrantRevoked
    );

    // delete_data clears saved tabs while keeping workspace files untouched.
    editor.delete_data();
    assert_eq!(editor.saved_tabs("sess-1"), None);
    assert_eq!(
        fs::read_to_string(ws.path().join("one.ts")).unwrap(),
        "export const one = 1;\n"
    );
}

#[test]
fn files_lease_contract_list_stat_read_write_rename_mkdir_search() {
    let ws = TempDir::new().unwrap();
    let mut editor = WorkspaceEditorService::new(ws.path(), EditorConfig::default()).unwrap();

    let mk = editor
        .execute_files_lease(
            FilesLeaseRequest::MakeDir {
                path: "src".to_owned(),
            },
            true,
            true,
        )
        .unwrap();
    assert_eq!(mk, FilesLeaseResponse::Done);

    let first_write = editor
        .execute_files_lease(
            FilesLeaseRequest::Write {
                path: "src/note.txt".to_owned(),
                chunk_base64: BASE64.encode(b"hello lease\n"),
                seq: 0,
                last: true,
                if_revision: None,
            },
            true,
            true,
        )
        .unwrap();
    let rev = match first_write {
        FilesLeaseResponse::Written { revision } => revision,
        other => panic!("expected Written, got {other:?}"),
    };

    let stale = editor
        .execute_files_lease(
            FilesLeaseRequest::Write {
                path: "src/note.txt".to_owned(),
                chunk_base64: BASE64.encode(b"overwrite"),
                seq: 0,
                last: true,
                if_revision: Some("0-0".to_owned()),
            },
            true,
            true,
        )
        .unwrap_err();
    assert_eq!(stale.code, ExecutorErrorCode::RevisionConflict);

    let listed = editor
        .execute_files_lease(
            FilesLeaseRequest::List {
                path: "".to_owned(),
                depth: 2,
            },
            true,
            true,
        )
        .unwrap();
    match listed {
        FilesLeaseResponse::Entries { entries } => {
            assert!(
                entries
                    .iter()
                    .any(|e| e.name == "src/note.txt" && e.revision == rev)
            );
        }
        other => panic!("expected Entries, got {other:?}"),
    }

    let read_res = editor
        .execute_files_lease(
            FilesLeaseRequest::Read {
                path: "src/note.txt".to_owned(),
                offset: 0,
                length: 64,
            },
            true,
            true,
        )
        .unwrap();
    match read_res {
        FilesLeaseResponse::Chunk {
            data_base64, last, ..
        } => {
            assert!(last);
            assert_eq!(BASE64.decode(data_base64).unwrap(), b"hello lease\n");
        }
        other => panic!("expected Chunk, got {other:?}"),
    }

    let renamed = editor
        .execute_files_lease(
            FilesLeaseRequest::Rename {
                from: "src/note.txt".to_owned(),
                to: "src/renamed.txt".to_owned(),
            },
            true,
            true,
        )
        .unwrap();
    assert_eq!(renamed, FilesLeaseResponse::Done);

    let hits = editor
        .execute_files_lease(
            FilesLeaseRequest::Search {
                path: "src".to_owned(),
                query: "hello".to_owned(),
                max_results: 10,
            },
            true,
            true,
        )
        .unwrap();
    match hits {
        FilesLeaseResponse::Matches { matches } => {
            assert_eq!(matches.len(), 1);
            assert_eq!(matches[0].path, "src/renamed.txt");
        }
        other => panic!("expected Matches, got {other:?}"),
    }
}
