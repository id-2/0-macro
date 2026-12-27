use super::*;
use crate::executor_adapters::ExecutorErrorCode;
use crate::executor_adapters::worktree::{SharedWorktreeRegistry, WorktreeConfig};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn init_temp_git_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        let status = Command::new("git")
            .current_dir(dir.path())
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "test@rox.local"]);
    run(&["config", "user.name", "Rox Test"]);
    fs::write(dir.path().join("README.md"), "# Base Repo\n").unwrap();
    run(&["add", "README.md"]);
    run(&["commit", "-m", "initial commit"]);
    dir
}

#[test]
fn create_worktree_modify_file_and_exit_keeps_main_clean() {
    let repo = init_temp_git_repo();
    let mut registry = SharedWorktreeRegistry::new();
    let mut d06 = GitWorktreesPackage::new("prof-1", WorktreeConfig::default());
    d06.enable(&mut registry);
    d06.bind_session(&mut registry, "sess-1", repo.path())
        .unwrap();

    let caller = WorktreeCaller {
        profile_id: "prof-1".to_owned(),
        session_id: "sess-1".to_owned(),
        has_process_launch: true,
        has_files_write: true,
    };

    // 1. Create isolated worktree fix-login-retry.
    let entered = d06
        .enter_worktree(
            &mut registry,
            &caller,
            EnterWorktreeInput {
                name: Some("fix-login-retry".to_owned()),
                from: None,
            },
        )
        .unwrap();
    assert!(entered.created);
    assert_eq!(entered.branch.as_deref(), Some("fix-login-retry"));
    assert!(entered.path.ends_with(".agents/worktrees/fix-login-retry"));

    // 2. Modify a file inside the isolated worktree.
    let notes_path = entered.path.join("notes.txt");
    fs::write(&notes_path, "isolated worktree change\n").unwrap();

    // 3. Return to the main checkout via exit_worktree.
    let exited = d06.exit_worktree(&mut registry, &caller).unwrap();
    assert_eq!(exited.repository_root, entered.repository_root);
    assert_eq!(
        registry
            .provider_mut("prof-1")
            .unwrap()
            .session_cwd("sess-1"),
        Some(entered.repository_root.as_path())
    );

    // 4. Main tree stays completely clean; worktree changes are preserved.
    let status = Command::new("git")
        .current_dir(repo.path())
        .args(["status", "--porcelain", "--untracked-files=no"])
        .output()
        .unwrap();
    assert!(status.status.success());
    assert!(String::from_utf8_lossy(&status.stdout).trim().is_empty());
    assert_eq!(
        fs::read_to_string(&notes_path).unwrap(),
        "isolated worktree change\n"
    );
}

#[test]
fn duplicate_name_traversal_unentered_and_missing_grant_refused() {
    let repo = init_temp_git_repo();
    let mut registry = SharedWorktreeRegistry::new();
    let mut d06 = GitWorktreesPackage::new("prof-1", WorktreeConfig::default());
    d06.enable(&mut registry);
    d06.bind_session(&mut registry, "sess-1", repo.path())
        .unwrap();

    let caller = WorktreeCaller {
        profile_id: "prof-1".to_owned(),
        session_id: "sess-1".to_owned(),
        has_process_launch: true,
        has_files_write: true,
    };

    // exit_worktree before entering -> WORKTREE_NOT_ENTERED.
    assert_eq!(
        d06.exit_worktree(&mut registry, &caller).unwrap_err().code,
        ExecutorErrorCode::WorktreeNotEntered
    );

    // Traversal name -> WORKTREE_INVALID_ARGUMENT.
    assert_eq!(
        d06.enter_worktree(
            &mut registry,
            &caller,
            EnterWorktreeInput {
                name: Some("../outside".to_owned()),
                from: None,
            },
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::WorktreeInvalidArgument
    );

    // Create fix-login-retry, then try creating again with `from: HEAD` -> WORKTREE_ALREADY_EXISTS.
    let _ = d06
        .enter_worktree(
            &mut registry,
            &caller,
            EnterWorktreeInput {
                name: Some("fix-login-retry".to_owned()),
                from: None,
            },
        )
        .unwrap();
    assert_eq!(
        d06.enter_worktree(
            &mut registry,
            &caller,
            EnterWorktreeInput {
                name: Some("fix-login-retry".to_owned()),
                from: Some("HEAD".to_owned()),
            },
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::WorktreeAlreadyExists
    );

    // Missing files.write grant -> PermissionDenied and ZERO new git processes spawned.
    let before_git = registry.provider_mut("prof-1").unwrap().git_invocations();
    let denied_caller = WorktreeCaller {
        profile_id: "prof-1".to_owned(),
        session_id: "sess-1".to_owned(),
        has_process_launch: true,
        has_files_write: false,
    };
    assert_eq!(
        d06.enter_worktree(
            &mut registry,
            &denied_caller,
            EnterWorktreeInput {
                name: Some("should-not-run".to_owned()),
                from: None,
            },
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::PermissionDenied
    );
    assert_eq!(
        registry.provider_mut("prof-1").unwrap().git_invocations(),
        before_git
    );
}

#[test]
fn shared_provider_refcount_with_d07_and_cleanup() {
    let repo = init_temp_git_repo();
    let mut registry = SharedWorktreeRegistry::new();
    let mut d06 = GitWorktreesPackage::new("prof-1", WorktreeConfig::default());

    // Enable both D06 and D07 in the same profile -> EXACTLY 1 shared provider registered.
    d06.enable(&mut registry);
    registry.acquire(
        "prof-1",
        "rox.gitlab-merge-requests",
        WorktreeConfig::default(),
    );
    assert_eq!(registry.provider_count("prof-1"), 1);
    assert_eq!(d06.active_tools().len(), 2);

    d06.bind_session(&mut registry, "sess-1", repo.path())
        .unwrap();
    let caller = WorktreeCaller {
        profile_id: "prof-1".to_owned(),
        session_id: "sess-1".to_owned(),
        has_process_launch: true,
        has_files_write: true,
    };
    let created = d06
        .enter_worktree(
            &mut registry,
            &caller,
            EnterWorktreeInput {
                name: Some("keep-branch".to_owned()),
                from: None,
            },
        )
        .unwrap();
    assert_eq!(d06.last_branch("sess-1"), Some("keep-branch"));

    // Disable D06: 0 worktree tools remain, registry STILL holds exactly 1 provider (for D07).
    d06.disable(&mut registry);
    assert!(d06.active_tools().is_empty());
    assert_eq!(registry.provider_count("prof-1"), 1);

    // Disable D07: registry now holds 0 providers; checkout directory & branch stay intact.
    registry.release("prof-1", "rox.gitlab-merge-requests");
    assert_eq!(registry.provider_count("prof-1"), 0);
    assert!(created.path.exists());

    // delete_data clears package KV without touching the Git checkout.
    d06.delete_data(&mut registry);
    assert_eq!(d06.last_branch("sess-1"), None);
    assert!(created.path.exists());
}

#[test]
fn worktree_lease_contract_validates_and_refuses_force_or_dirty_remove() {
    assert!(is_valid_roxd_worktree_name("fix-login-retry"));
    assert!(!is_valid_roxd_worktree_name("Bad_Name"));
    assert!(is_valid_roxd_base_ref("main"));
    assert!(!is_valid_roxd_base_ref("--exec=bad"));
    assert!(!is_valid_roxd_base_ref("main..HEAD"));

    let repo = init_temp_git_repo();
    let mut registry = SharedWorktreeRegistry::new();
    let mut d06 = GitWorktreesPackage::new("prof-1", WorktreeConfig::default());
    d06.enable(&mut registry);
    d06.bind_session(&mut registry, "sess-1", repo.path())
        .unwrap();
    let caller = WorktreeCaller {
        profile_id: "prof-1".to_owned(),
        session_id: "sess-1".to_owned(),
        has_process_launch: true,
        has_files_write: true,
    };

    let created = d06
        .execute_worktree_lease(
            &mut registry,
            &caller,
            WorktreeLeaseRequest::Create {
                repo_root: repo.path().to_string_lossy().into_owned(),
                name: "lease-wt".to_owned(),
                base_ref: "HEAD".to_owned(),
            },
        )
        .unwrap();
    let wt_path = match created {
        WorktreeLeaseResponse::Created { path, head } => {
            assert!(!head.is_empty());
            path
        }
        other => panic!("expected Created, got {other:?}"),
    };

    let force_err = d06
        .execute_worktree_lease(
            &mut registry,
            &caller,
            WorktreeLeaseRequest::Remove { force: true },
        )
        .unwrap_err();
    assert_eq!(force_err.code, ExecutorErrorCode::InvalidInput);

    fs::write(Path::new(&wt_path).join("dirty.txt"), "uncommitted\n").unwrap();
    let dirty_err = d06
        .execute_worktree_lease(
            &mut registry,
            &caller,
            WorktreeLeaseRequest::Remove { force: false },
        )
        .unwrap_err();
    assert_eq!(dirty_err.code, ExecutorErrorCode::RevisionConflict);

    fs::remove_file(Path::new(&wt_path).join("dirty.txt")).unwrap();
    let removed = d06
        .execute_worktree_lease(
            &mut registry,
            &caller,
            WorktreeLeaseRequest::Remove { force: false },
        )
        .unwrap();
    assert_eq!(removed, WorktreeLeaseResponse::Removed);
}
