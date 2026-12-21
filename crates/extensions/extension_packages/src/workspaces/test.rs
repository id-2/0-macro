use super::*;
use serde_json::json;

struct MockWorkspacesHost {
    can_read: bool,
    can_launch: bool,
    repos: Vec<WorkspaceRepo>,
    synced: Vec<String>,
}

impl WorkspacesHost for MockWorkspacesHost {
    fn has_permission(&self, capability: &str) -> bool {
        match capability {
            "projects.read" => self.can_read,
            "process.launch" => self.can_launch,
            _ => false,
        }
    }

    fn list_repos(&self) -> Result<Vec<WorkspaceRepo>, WorkspaceError> {
        Ok(self.repos.clone())
    }

    fn apply_fast_forward(&mut self, repo_id: &str) -> Result<(), WorkspaceError> {
        self.synced.push(repo_id.to_owned());
        Ok(())
    }
}

fn sample_repos() -> Vec<WorkspaceRepo> {
    vec![
        WorkspaceRepo {
            id: "r1".to_owned(),
            name: "core".to_owned(),
            group: "platform".to_owned(),
            path: "/repos/core".to_owned(),
            branch: "main".to_owned(),
            detached: false,
            dirty: false,
            ahead: 0,
            behind: 2,
        },
        WorkspaceRepo {
            id: "r2".to_owned(),
            name: "web".to_owned(),
            group: "frontend".to_owned(),
            path: "/repos/web".to_owned(),
            branch: "feat".to_owned(),
            detached: false,
            dirty: true,
            ahead: 0,
            behind: 1,
        },
        WorkspaceRepo {
            id: "r3".to_owned(),
            name: "infra".to_owned(),
            group: "platform".to_owned(),
            path: "/repos/infra".to_owned(),
            branch: "main".to_owned(),
            detached: false,
            dirty: false,
            ahead: 1,
            behind: 1,
        },
        WorkspaceRepo {
            id: "r4".to_owned(),
            name: "ops".to_owned(),
            group: "platform".to_owned(),
            path: "/repos/ops".to_owned(),
            branch: "HEAD".to_owned(),
            detached: true,
            dirty: false,
            ahead: 0,
            behind: 1,
        },
    ]
}

#[test]
fn filters_workspace_list_and_rejects_traversal_paths() {
    assert!(validate_repo_path("../escape").is_err());
    assert!(validate_repo_path("/repos/ok\0bad").is_err());
    assert!(validate_repo_path("/repos/core").is_ok());

    let mut host = MockWorkspacesHost {
        can_read: true,
        can_launch: true,
        repos: sample_repos(),
        synced: Vec::new(),
    };
    let dirty = WorkspacesService::handle(&mut host, "toolList", json!({ "onlyDirty": true }))
        .expect("list ok");
    assert_eq!(dirty["count"], 1);
    assert_eq!(dirty["repos"][0]["id"], "r2");

    let platform =
        WorkspacesService::handle(&mut host, "toolList", json!({ "group": "platform" }))
            .expect("group ok");
    assert_eq!(platform["count"], 3);
}

#[test]
fn previews_and_applies_safe_fast_forward_only_sync() {
    let mut host = MockWorkspacesHost {
        can_read: true,
        can_launch: true,
        repos: sample_repos(),
        synced: Vec::new(),
    };
    let preview = WorkspacesService::handle(&mut host, "toolSync", json!({ "dryRun": true }))
        .expect("preview ok");
    assert_eq!(preview["applied"].as_array().expect("arr").len(), 0);
    assert!(host.synced.is_empty());

    let applied = WorkspacesService::handle(&mut host, "toolSync", json!({ "dryRun": false }))
        .expect("apply ok");
    assert_eq!(applied["applied"], json!(["r1"]));
    assert_eq!(host.synced, vec!["r1"]);

    host.can_launch = false;
    let err = WorkspacesService::handle(&mut host, "toolSync", json!({ "dryRun": false }))
        .expect_err("denied");
    assert_eq!(err.code, "permission_denied");
}
