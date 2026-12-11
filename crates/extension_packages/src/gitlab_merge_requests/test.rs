use super::*;
use crate::executor_adapters::secrets::{AuthenticatedHttpRequest, VaultHttpResponse};
use crate::executor_adapters::secrets::{OpaqueSecretVault, VaultHttpTransport};
use crate::executor_adapters::worktree::{SharedWorktreeRegistry, WorktreeConfig};
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use crate::git_worktrees::GitWorktreesPackage;

#[derive(Clone)]
struct LocalGitLabFixture {
    user_status: u16,
    version_head_sha: String,
    real_size: String,
    expected_token: String,
}

impl VaultHttpTransport for LocalGitLabFixture {
    fn send(&self, req: AuthenticatedHttpRequest<'_>) -> Result<VaultHttpResponse, ExecutorError> {
        let token_ok = req.auth_header_name.eq_ignore_ascii_case("PRIVATE-TOKEN")
            && req.auth_header_value == self.expected_token;
        if !token_ok || (req.path == "/api/v4/user" && self.user_status == 401) {
            return Ok(VaultHttpResponse {
                status: 401,
                body: r#"{"message":"401 Unauthorized"}"#.to_owned(),
            });
        }
        if req.path == "/api/v4/user" {
            return Ok(VaultHttpResponse {
                status: 200,
                body: r#"{"id":1,"username":"alice"}"#.to_owned(),
            });
        }
        if req.path == "/api/graphql" {
            return Ok(VaultHttpResponse {
                status: 200,
                body: serde_json::json!({
                    "data": {
                        "project": {
                            "mergeRequest": {
                                "title": "Fix login retry backoff",
                                "state": "opened",
                                "draft": false,
                                "sourceBranch": "feature",
                                "targetBranch": "main",
                                "diffRefs": { "headSha": "abc123head" },
                                "headPipeline": {
                                    "status": "MANUAL",
                                    "jobs": {
                                        "nodes": [
                                            { "name": "build", "status": "SUCCESS", "allowFailure": false, "stage": { "name": "build" } },
                                            { "name": "lint", "status": "FAILED", "allowFailure": true, "stage": { "name": "test" } },
                                            { "name": "deploy", "status": "MANUAL", "allowFailure": false, "stage": { "name": "deploy" } }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                })
                .to_string(),
            });
        }
        if req.path.ends_with("/merge_requests/7/versions") {
            return Ok(VaultHttpResponse {
                status: 200,
                body: serde_json::json!([
                    {
                        "id": 42,
                        "head_commit_sha": self.version_head_sha,
                        "real_size": self.real_size
                    }
                ])
                .to_string(),
            });
        }
        if req.path.ends_with("/merge_requests/7/versions/42") {
            return Ok(VaultHttpResponse {
                status: 200,
                body: serde_json::json!({
                    "head_commit_sha": self.version_head_sha,
                    "diffs": [
                        { "old_path": "src/auth.ts", "new_path": "src/auth.ts", "diff": "@@ -1 +1 @@\n-old\n+new\n" },
                        { "old_path": "src/retry.ts", "new_path": "src/retry.ts", "diff": "@@ -1 +1 @@\n-1\n+2\n" }
                    ]
                })
                .to_string(),
            });
        }
        Ok(VaultHttpResponse {
            status: 404,
            body: r#"{"message":"not found"}"#.to_owned(),
        })
    }
}

#[test]
fn open_mr_diff_ci_status_and_single_worktree_provider_with_d06() {
    let fixture = LocalGitLabFixture {
        user_status: 200,
        version_head_sha: "abc123head".to_owned(),
        real_size: "2".to_owned(),
        expected_token: "glpat-super-secret-do-not-leak".to_owned(),
    };

    let mut registry = SharedWorktreeRegistry::new();
    let mut d06 = GitWorktreesPackage::new("prof-1", WorktreeConfig::default());
    let mut d07 = GitLabMergeRequestsPackage::new("prof-1", GitLabConfig::default());

    // Enable BOTH D06 and D07 in the same profile -> MUST register EXACTLY 1 worktree provider!
    d06.enable(&mut registry);
    d07.enable(&mut registry);
    assert_eq!(registry.provider_count("prof-1"), 1);
    assert_eq!(registry.owners("prof-1").len(), 2);

    // Store GitLab token inside trusted OpaqueSecretVault -> D07 only holds opaque SecretRef.
    let mut vault = OpaqueSecretVault::new();
    let secret_ref = vault
        .store_secret(
            "sec_gitlab_prof1_com",
            "prof-1",
            "gitlab.com",
            "PRIVATE-TOKEN",
            "glpat-super-secret-do-not-leak",
        )
        .unwrap();

    let snap = d07
        .open_merge_request(
            "sess-1",
            "https://gitlab.com/group/app/-/merge_requests/7",
            &fixture,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap();

    assert_eq!(snap.header, "feature → main · !7");
    assert_eq!(snap.files.len(), 2);
    assert_eq!(snap.checks.len(), 3);
    assert_eq!(snap.checks[0].name, "build");
    assert_eq!(snap.checks[0].state, CheckState::Success);
    assert_eq!(snap.checks[1].name, "lint");
    assert_eq!(snap.checks[1].state, CheckState::Neutral);
    assert_eq!(snap.checks[2].name, "deploy");
    assert_eq!(snap.checks[2].state, CheckState::Pending);
    assert_eq!(snap.checks_rollup, ChecksRollup::Pending);

    // Serialized snapshot never contains the plaintext token.
    let serialized = serde_json::to_string(&snap).unwrap();
    assert!(!serialized.contains("glpat-super-secret-do-not-leak"));

    // Still exactly 1 worktree provider when both D06 and D07 are active.
    assert_eq!(registry.provider_count("prof-1"), 1);
}

#[test]
fn unauthenticated_unconfigured_host_stale_head_and_too_large_diff() {
    let mut registry = SharedWorktreeRegistry::new();
    let mut d07 = GitLabMergeRequestsPackage::new("prof-1", GitLabConfig::default());
    d07.enable(&mut registry);

    let mut vault = OpaqueSecretVault::new();
    let secret_ref = vault
        .store_secret(
            "sec_gitlab_prof1_com",
            "prof-1",
            "gitlab.com",
            "PRIVATE-TOKEN",
            "glpat-token",
        )
        .unwrap();

    let fixture_ok = LocalGitLabFixture {
        user_status: 200,
        version_head_sha: "abc123head".to_owned(),
        real_size: "2".to_owned(),
        expected_token: "glpat-token".to_owned(),
    };

    // 1. Unconfigured host -> HostNotConfigured with ZERO HTTP requests.
    let before = vault.requests_sent();
    assert_eq!(
        d07.open_merge_request(
            "sess-1",
            "https://gitlab.internal.local/group/app/-/merge_requests/7",
            &fixture_ok,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::HostNotConfigured
    );
    assert_eq!(vault.requests_sent(), before);

    // 2. Host served by GitHub integration -> HostConflict, 0 HTTP requests.
    assert_eq!(
        d07.open_merge_request(
            "sess-1",
            "https://github.com/group/app/-/merge_requests/7",
            &fixture_ok,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::HostConflict
    );
    assert_eq!(vault.requests_sent(), before);

    // 3. 401 on /api/v4/user -> Unauthenticated without leaking secret.
    let fixture_401 = LocalGitLabFixture {
        user_status: 401,
        ..fixture_ok.clone()
    };
    let err_401 = d07
        .open_merge_request(
            "sess-1",
            "https://gitlab.com/group/app/-/merge_requests/7",
            &fixture_401,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap_err();
    assert_eq!(err_401.code, ExecutorErrorCode::Unauthenticated);
    assert!(!err_401.detail.contains("glpat-token"));

    // 4. Shifted head SHA -> Stale.
    let fixture_stale = LocalGitLabFixture {
        version_head_sha: "different999head".to_owned(),
        ..fixture_ok.clone()
    };
    assert_eq!(
        d07.open_merge_request(
            "sess-1",
            "https://gitlab.com/group/app/-/merge_requests/7",
            &fixture_stale,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::Stale
    );

    // 5. real_size "1000+" -> TooLarge.
    let fixture_big = LocalGitLabFixture {
        real_size: "1000+".to_owned(),
        ..fixture_ok
    };
    assert_eq!(
        d07.open_merge_request(
            "sess-1",
            "https://gitlab.com/group/app/-/merge_requests/7",
            &fixture_big,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap_err()
        .code,
        ExecutorErrorCode::TooLarge
    );
}

#[test]
fn revoke_network_disable_and_delete_data() {
    let fixture = LocalGitLabFixture {
        user_status: 200,
        version_head_sha: "abc123head".to_owned(),
        real_size: "2".to_owned(),
        expected_token: "glpat-token".to_owned(),
    };

    let mut registry = SharedWorktreeRegistry::new();
    let mut d07 = GitLabMergeRequestsPackage::new("prof-1", GitLabConfig::default());
    d07.enable(&mut registry);

    let mut vault = OpaqueSecretVault::new();
    let secret_ref = vault
        .store_secret(
            "sec_gitlab_prof1_com",
            "prof-1",
            "gitlab.com",
            "PRIVATE-TOKEN",
            "glpat-token",
        )
        .unwrap();

    let _ = d07
        .open_merge_request(
            "sess-1",
            "https://gitlab.com/group/app/-/merge_requests/7",
            &fixture,
            &mut vault,
            &secret_ref,
            true,
            true,
        )
        .unwrap();
    assert_eq!(d07.links_count(), 1);
    assert_eq!(d07.viewed_files_count(), 2);

    // Revoke network.connect -> next poll is refused with PermissionRevoked.
    assert_eq!(
        d07.poll_merge_request_status("sess-1", &fixture, &mut vault, &secret_ref, false, true)
            .unwrap_err()
            .code,
        ExecutorErrorCode::PermissionRevoked
    );

    // Disable D07: 0 poll tasks, 0 event handlers, 0 worktree providers, links & vault token stay.
    d07.disable(&mut registry);
    assert_eq!(d07.poll_tasks_active(), 0);
    assert_eq!(d07.event_handlers_active(), 0);
    assert_eq!(registry.provider_count("prof-1"), 0);
    assert_eq!(d07.links_count(), 1);
    assert!(vault.has_secret("prof-1", &secret_ref));

    // delete_data wipes links and viewed files; vault credential stays until user disconnects.
    d07.delete_data(&mut registry);
    assert_eq!(d07.links_count(), 0);
    assert_eq!(d07.viewed_files_count(), 0);
    assert!(vault.has_secret("prof-1", &secret_ref));
}
