use super::*;
use crate::executor_adapters::ExecutorErrorCode;
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::TempDir;

#[test]
fn upload_rename_open_and_pass_to_agent_inside_grant() {
    let dir = TempDir::new().unwrap();
    let mut svc = MachineFilesService::new();
    svc.register_grant(
        "grant-1",
        "prof-1",
        "inst-1",
        "machine-1",
        dir.path(),
        GrantMode::ReadWrite,
    )
    .unwrap();

    // Upload a.txt in 2 chunks ("al" + "pha").
    let upload_id = svc
        .upload_start("prof-1", "grant-1", "", "a.txt", 5, 1_000)
        .unwrap();
    assert_eq!(svc.upload_chunk("prof-1", &upload_id, 0, b"al").unwrap(), 2);
    assert_eq!(
        svc.upload_chunk("prof-1", &upload_id, 2, b"pha").unwrap(),
        5
    );
    let committed = svc.upload_commit("prof-1", &upload_id).unwrap();
    assert_eq!(committed.name, "a.txt");

    // Rename a.txt -> b.txt and read back "alpha".
    let renamed = svc
        .rename("prof-1", "grant-1", "a.txt", "", "b.txt")
        .unwrap();
    assert_eq!(renamed.name, "b.txt");
    let bytes = svc.read("prof-1", "grant-1", "b.txt").unwrap();
    assert_eq!(bytes, b"alpha");

    // List shows b.txt, no a.txt, and no .part files remain.
    let listed = svc.list("prof-1", "grant-1", "", false).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "b.txt");
    let staging = dir.path().join(STAGING_DIR);
    let remaining_parts = fs::read_dir(&staging)
        .unwrap()
        .filter_map(Result::ok)
        .count();
    assert_eq!(remaining_parts, 0);

    // Pass file to agent session.
    let attach = svc
        .send_to_agent("prof-1", "grant-1", "sess-1", "b.txt", true)
        .unwrap();
    assert_eq!(attach.name, "b.txt");
    assert_eq!(attach.size, 5);
    assert_eq!(attach.session_id, "sess-1");
}

#[test]
fn symlink_escaping_granted_dir_is_refused() {
    let granted = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let secret_path = outside.path().join("secret.txt");
    fs::write(&secret_path, b"TOP_SECRET_VALUE").unwrap();
    fs::write(granted.path().join("x.txt"), b"local").unwrap();

    // Symlinks escaping the granted directory.
    symlink(outside.path(), granted.path().join("link")).unwrap();
    symlink(&secret_path, granted.path().join("file")).unwrap();

    let mut svc = MachineFilesService::new();
    svc.register_grant(
        "grant-sec",
        "prof-1",
        "inst-1",
        "machine-1",
        granted.path(),
        GrantMode::ReadWrite,
    )
    .unwrap();

    // 1. list G/link
    assert_eq!(
        svc.list("prof-1", "grant-sec", "link", false)
            .unwrap_err()
            .code,
        ExecutorErrorCode::PathEscape
    );
    // 2. read G/file
    assert_eq!(
        svc.read("prof-1", "grant-sec", "file").unwrap_err().code,
        ExecutorErrorCode::PathEscape
    );
    // 3. upload into G/link
    assert_eq!(
        svc.upload_start("prof-1", "grant-sec", "link", "pwn.txt", 3, 1_000)
            .unwrap_err()
            .code,
        ExecutorErrorCode::PathEscape
    );
    // 4. rename G/x.txt -> G/link/x.txt
    assert_eq!(
        svc.rename("prof-1", "grant-sec", "x.txt", "link", "x.txt")
            .unwrap_err()
            .code,
        ExecutorErrorCode::PathEscape
    );

    // Outside directory untouched and audit logged all 4 denied attempts without file contents.
    assert_eq!(fs::read(&secret_path).unwrap(), b"TOP_SECRET_VALUE");
    assert!(!outside.path().join("pwn.txt").exists());
    let audit = svc.denied_audit("grant-sec");
    assert_eq!(audit.len(), 4);
    for entry in &audit {
        assert_eq!(entry.code, ExecutorErrorCode::PathEscape);
        assert!(!entry.target_hint.contains("TOP_SECRET_VALUE"));
    }
}

#[test]
fn disable_revokes_grant_removes_parts_and_delete_data_clears_state() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("keep.txt"), b"important").unwrap();

    let mut svc = MachineFilesService::new();
    svc.register_grant(
        "grant-cleanup",
        "prof-1",
        "inst-1",
        "machine-1",
        dir.path(),
        GrantMode::ReadWrite,
    )
    .unwrap();

    let _ = svc.list("prof-1", "grant-cleanup", "", false).unwrap();
    assert_eq!(svc.last_folder("prof-1", "grant-cleanup"), Some(""));

    let upload_id = svc
        .upload_start("prof-1", "grant-cleanup", "", "partial.bin", 10, 1_000)
        .unwrap();
    svc.upload_chunk("prof-1", &upload_id, 0, b"12345").unwrap();
    let part_file = dir
        .path()
        .join(STAGING_DIR)
        .join(format!("{upload_id}.part"));
    assert!(part_file.exists());

    // Disable: revokes grant and removes in-flight part file, keeps user files.
    svc.disable();
    assert!(!part_file.exists());
    assert_eq!(fs::read(dir.path().join("keep.txt")).unwrap(), b"important");
    assert_eq!(
        svc.read("prof-1", "grant-cleanup", "keep.txt")
            .unwrap_err()
            .code,
        ExecutorErrorCode::GrantRevoked
    );

    // Re-enable does NOT revive the old revoked grant ID.
    svc.enable();
    assert_eq!(
        svc.read("prof-1", "grant-cleanup", "keep.txt")
            .unwrap_err()
            .code,
        ExecutorErrorCode::GrantRevoked
    );

    // delete_data clears package state while preserving user files on disk.
    svc.delete_data();
    assert_eq!(svc.last_folder("prof-1", "grant-cleanup"), None);
    assert_eq!(fs::read(dir.path().join("keep.txt")).unwrap(), b"important");
}
