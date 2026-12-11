//! D07 `rox.gitlab-merge-requests` («Панель GitLab») — server module.
//!
//! Adapted from `deepseek-ai/deepseek-harness` (`packages/experimental/forge-bundle` and
//! `packages/experimental/forge-gitlab`, commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`,
//! MIT, Copyright (c) 2026 DeepSeek).
//! Reads GitLab merge requests, version-pinned diffs, and CI pipeline jobs using an opaque
//! `secrets.use` [`SecretRef`] through [`OpaqueSecretVault`] (never handling plaintext tokens),
//! and shares the SINGLE [`SharedWorktreeRegistry`] provider with D06 (`rox.git-worktrees`).

use crate::executor_adapters::secrets::{OpaqueSecretVault, SecretRef, VaultHttpTransport};
use crate::executor_adapters::worktree::{SharedWorktreeRegistry, WorktreeConfig, WorktreeHandle};
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Package identifier used as owner key in [`SharedWorktreeRegistry`].
pub const PACKAGE_ID: &str = "rox.gitlab-merge-requests";

/// Handler names exported by this server module.
pub const HANDLERS: &[&str] = &["onSessionTurnFinished", "pollMergeRequestStatus"];

/// Parsed GitLab merge request URL location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLabMrRef {
    pub host: String,
    pub owner: String,
    pub name: String,
    pub iid: u64,
}

impl GitLabMrRef {
    pub fn project_path(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    pub fn scope_key(&self) -> String {
        format!(
            "gitlab-mr:{}/{}!{}",
            self.host,
            self.project_path(),
            self.iid
        )
    }

    pub fn canonical_url(&self) -> String {
        format!(
            "https://{}/{}/-/merge_requests/{}",
            self.host,
            self.project_path(),
            self.iid
        )
    }
}

/// Normalized CI check state (ported from `forge-gitlab/src/status.ts`, MIT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckState {
    Success,
    Failure,
    Neutral,
    Cancelled,
    Skipped,
    Pending,
}

/// Combined pipeline rollup state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChecksRollup {
    None,
    Success,
    Failure,
    Pending,
}

/// One CI job check displayed in the panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineCheck {
    pub name: String,
    pub state: CheckState,
    pub stage: Option<String>,
}

/// One file diff entry from a version-pinned GitLab MR diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeRequestDiffFile {
    pub old_path: String,
    pub new_path: String,
    pub diff: String,
}

/// Full read-only MR snapshot rendered in the session split panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeRequestSnapshot {
    pub reference: GitLabMrRef,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub source_branch: String,
    pub target_branch: String,
    pub head_sha: String,
    pub header: String,
    pub checks: Vec<PipelineCheck>,
    pub checks_rollup: ChecksRollup,
    pub files: Vec<MergeRequestDiffFile>,
}

/// Link stored between an agent session and a GitLab merge request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMrLink {
    pub session_id: String,
    pub reference: GitLabMrRef,
    pub canonical_url: String,
}

/// Configuration for `rox.gitlab-merge-requests`.
#[derive(Debug, Clone)]
pub struct GitLabConfig {
    pub hosts: BTreeSet<String>,
    pub github_hosts: BTreeSet<String>,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub status_batch_size: usize,
    pub max_concurrent_requests: usize,
}

impl Default for GitLabConfig {
    fn default() -> Self {
        Self {
            hosts: ["gitlab.com".to_owned()].into_iter().collect(),
            github_hosts: ["github.com".to_owned()].into_iter().collect(),
            timeout_ms: 30_000,
            max_output_bytes: 4_194_304,
            status_batch_size: 1,
            max_concurrent_requests: 4,
        }
    }
}

/// Checks one GitLab namespace/project segment (ported from `urls.ts`, MIT).
pub fn is_valid_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// Parses a GitLab merge request URL such as
/// `https://gitlab.com/group/app/-/merge_requests/7`.
pub fn parse_merge_request_url(url: &str) -> Option<GitLabMrRef> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let (host, after_host) = rest.split_once('/')?;
    let (project_part, after_mr) = after_host.split_once("/-/merge_requests/")?;
    let digits: String = after_mr
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let iid: u64 = digits.parse().ok()?;
    if iid == 0 {
        return None;
    }
    let parts: Vec<&str> = project_part.split('/').collect();
    if parts.len() < 2 || !parts.iter().all(|p| is_valid_segment(p)) {
        return None;
    }
    let name = (*parts.last()?).to_owned();
    let owner = parts[..parts.len() - 1].join("/");
    Some(GitLabMrRef {
        host: host.to_ascii_lowercase(),
        owner,
        name,
        iid,
    })
}

/// Maps a GitLab job `(status, allow_failure)` to Rox [`CheckState`] (ported from `status.ts`, MIT).
pub fn map_job_state(status: Option<&str>, allow_failure: bool) -> CheckState {
    match status.unwrap_or("") {
        "SUCCESS" => CheckState::Success,
        "FAILED" => {
            if allow_failure {
                CheckState::Neutral
            } else {
                CheckState::Failure
            }
        }
        "CANCELED" | "CANCELING" => CheckState::Cancelled,
        "SKIPPED" => CheckState::Skipped,
        "MANUAL" => {
            if allow_failure {
                CheckState::Skipped
            } else {
                CheckState::Pending
            }
        }
        _ => CheckState::Pending,
    }
}

/// Maps a GitLab pipeline status to combined [`ChecksRollup`] (ported from `status.ts`, MIT).
pub fn map_pipeline_rollup(status: Option<&str>) -> ChecksRollup {
    match status {
        None => ChecksRollup::None,
        Some("SUCCESS" | "SKIPPED") => ChecksRollup::Success,
        Some("FAILED" | "CANCELED") => ChecksRollup::Failure,
        Some(_) => ChecksRollup::Pending,
    }
}

fn percent_encode_project(project: &str) -> String {
    project.replace('/', "%2F")
}

#[derive(Debug, Deserialize)]
struct GraphQlEnvelope {
    data: Option<GraphQlData>,
}

#[derive(Debug, Deserialize)]
struct GraphQlData {
    project: Option<GraphQlProject>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphQlProject {
    merge_request: Option<GraphQlMr>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphQlMr {
    title: String,
    state: String,
    draft: bool,
    source_branch: String,
    target_branch: String,
    diff_refs: Option<GraphQlDiffRefs>,
    head_pipeline: Option<GraphQlPipeline>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphQlDiffRefs {
    head_sha: String,
}

#[derive(Debug, Deserialize)]
struct GraphQlPipeline {
    status: String,
    jobs: Option<GraphQlJobNodes>,
}

#[derive(Debug, Deserialize)]
struct GraphQlJobNodes {
    nodes: Vec<GraphQlJob>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphQlJob {
    name: String,
    status: Option<String>,
    allow_failure: bool,
    stage: Option<GraphQlStage>,
}

#[derive(Debug, Deserialize)]
struct GraphQlStage {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RestVersionSummary {
    id: u64,
    head_commit_sha: String,
    real_size: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RestVersionDetail {
    head_commit_sha: String,
    diffs: Vec<RestDiffItem>,
}

#[derive(Debug, Deserialize)]
struct RestDiffItem {
    old_path: String,
    new_path: String,
    diff: String,
}

/// Package controller for `rox.gitlab-merge-requests`.
#[derive(Debug)]
pub struct GitLabMergeRequestsPackage {
    profile_id: String,
    config: GitLabConfig,
    enabled: bool,
    links: BTreeMap<String, SessionMrLink>,
    viewed_files: BTreeMap<String, BTreeSet<String>>,
    poll_tasks_active: usize,
    event_handlers_active: usize,
}

impl GitLabMergeRequestsPackage {
    pub fn new(profile_id: impl Into<String>, config: GitLabConfig) -> Self {
        Self {
            profile_id: profile_id.into(),
            config,
            enabled: false,
            links: BTreeMap::new(),
            viewed_files: BTreeMap::new(),
            poll_tasks_active: 0,
            event_handlers_active: 0,
        }
    }

    pub fn poll_tasks_active(&self) -> usize {
        self.poll_tasks_active
    }

    pub fn event_handlers_active(&self) -> usize {
        self.event_handlers_active
    }

    pub fn links_count(&self) -> usize {
        self.links.len()
    }

    pub fn viewed_files_count(&self) -> usize {
        self.viewed_files.values().map(BTreeSet::len).sum()
    }

    /// Enables D07 and acquires a reference to the SINGLE shared `git-worktree` provider.
    pub fn enable(&mut self, registry: &mut SharedWorktreeRegistry) {
        registry.acquire(&self.profile_id, PACKAGE_ID, WorktreeConfig::default());
        self.enabled = true;
        self.poll_tasks_active = 1;
        self.event_handlers_active = 1;
    }

    /// Disables D07: stops poll tasks & event handlers, releases D07's ref on the shared
    /// worktree provider. Keeps `links` and leaves user's GitLab token in vault untouched.
    pub fn disable(&mut self, registry: &mut SharedWorktreeRegistry) {
        self.enabled = false;
        self.poll_tasks_active = 0;
        self.event_handlers_active = 0;
        registry.release(&self.profile_id, PACKAGE_ID);
    }

    /// `delete-data`: removes links and viewed-file markers (never deletes vault credentials
    /// owned by user's connection store unless user explicitly disconnects).
    pub fn delete_data(&mut self, registry: &mut SharedWorktreeRegistry) {
        self.disable(registry);
        self.links.clear();
        self.viewed_files.clear();
    }

    /// Checks whether a host is configured and does not conflict with GitHub integration.
    pub fn validate_host(&self, host: &str) -> Result<(), ExecutorError> {
        let lower = host.to_ascii_lowercase();
        if self.config.github_hosts.contains(&lower) {
            return Err(ExecutorError::new(
                ExecutorErrorCode::HostConflict,
                format!("{lower} is served by the GitHub integration"),
            ));
        }
        if !self.config.hosts.contains(&lower) {
            return Err(ExecutorError::new(
                ExecutorErrorCode::HostNotConfigured,
                format!("{lower} is not in configured GitLab hosts"),
            ));
        }
        Ok(())
    }

    /// Server event handler `onSessionTurnFinished`: scans tool result text for a configured
    /// GitLab MR URL and links it to the session.
    pub fn on_session_turn_finished(
        &mut self,
        session_id: &str,
        tool_result_text: &str,
    ) -> Option<SessionMrLink> {
        if !self.enabled {
            return None;
        }
        for token in tool_result_text.split_whitespace() {
            if let Some(mr_ref) = parse_merge_request_url(token)
                && self.validate_host(&mr_ref.host).is_ok()
            {
                let link = SessionMrLink {
                    session_id: session_id.to_owned(),
                    canonical_url: mr_ref.canonical_url(),
                    reference: mr_ref,
                };
                self.links.insert(session_id.to_owned(), link.clone());
                return Some(link);
            }
        }
        None
    }

    /// Opens a GitLab MR by URL using the opaque [`SecretRef`] via [`OpaqueSecretVault`],
    /// fetching user auth check, GraphQL MR status + CI jobs, and version-pinned REST diff.
    #[allow(clippy::too_many_arguments)]
    pub fn open_merge_request(
        &mut self,
        session_id: &str,
        url: &str,
        transport: &dyn VaultHttpTransport,
        vault: &mut OpaqueSecretVault,
        secret_ref: &SecretRef,
        has_network_connect: bool,
        has_secrets_use: bool,
    ) -> Result<MergeRequestSnapshot, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "rox.gitlab-merge-requests is disabled",
            ));
        }
        let mr_ref = parse_merge_request_url(url).ok_or_else(|| {
            ExecutorError::new(ExecutorErrorCode::InvalidInput, "invalid GitLab MR URL")
        })?;
        // Validate host BEFORE issuing any HTTP request (0 requests for unconfigured host).
        self.validate_host(&mr_ref.host)?;

        // 1. Verify authentication via GET /api/v4/user through the opaque secret vault.
        let user_resp = vault.execute_http(
            transport,
            &self.profile_id,
            secret_ref,
            has_secrets_use,
            has_network_connect,
            &mr_ref.host,
            "GET",
            "/api/v4/user",
            None,
            self.config.max_output_bytes,
            self.config.timeout_ms,
        )?;
        if user_resp.status == 401 || user_resp.status == 403 {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Unauthenticated,
                format!("GitLab rejected sign-in for {}", mr_ref.host),
            ));
        }
        if user_resp.status != 200 {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                format!("unexpected status {} from /api/v4/user", user_resp.status),
            ));
        }

        // 2. Fetch GraphQL MR status & head pipeline jobs.
        let gql_body = serde_json::json!({
            "query": "query($path: ID!, $iid: String!) { project(fullPath: $path) { mergeRequest(iid: $iid) { title state draft sourceBranch targetBranch diffRefs { headSha } headPipeline { status jobs(first: 50, retried: false) { nodes { name status allowFailure stage { name } } } } } } }",
            "variables": { "path": mr_ref.project_path(), "iid": mr_ref.iid.to_string() }
        })
        .to_string();
        let gql_resp = vault.execute_http(
            transport,
            &self.profile_id,
            secret_ref,
            has_secrets_use,
            has_network_connect,
            &mr_ref.host,
            "POST",
            "/api/graphql",
            Some(&gql_body),
            self.config.max_output_bytes,
            self.config.timeout_ms,
        )?;
        if gql_resp.status == 401 {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Unauthenticated,
                "unauthenticated on GraphQL endpoint",
            ));
        }
        let env: GraphQlEnvelope = serde_json::from_str(&gql_resp.body).map_err(|_| {
            ExecutorError::new(ExecutorErrorCode::Unavailable, "invalid GraphQL JSON")
        })?;
        let mr = env
            .data
            .and_then(|d| d.project)
            .and_then(|p| p.merge_request)
            .ok_or_else(|| {
                ExecutorError::new(ExecutorErrorCode::NotFound, "merge request not found")
            })?;
        let head_sha = mr.diff_refs.map(|r| r.head_sha).ok_or_else(|| {
            ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                "merge request has no diffRefs",
            )
        })?;

        let checks_rollup =
            map_pipeline_rollup(mr.head_pipeline.as_ref().map(|p| p.status.as_str()));
        let checks = mr
            .head_pipeline
            .and_then(|p| p.jobs)
            .map(|j| {
                j.nodes
                    .into_iter()
                    .map(|job| PipelineCheck {
                        name: job.name,
                        state: map_job_state(job.status.as_deref(), job.allow_failure),
                        stage: job.stage.map(|s| s.name),
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 3. Fetch latest diff version metadata and validate head SHA & real_size.
        let encoded = percent_encode_project(&mr_ref.project_path());
        let versions_path = format!(
            "/api/v4/projects/{encoded}/merge_requests/{}/versions",
            mr_ref.iid
        );
        let versions_resp = vault.execute_http(
            transport,
            &self.profile_id,
            secret_ref,
            has_secrets_use,
            has_network_connect,
            &mr_ref.host,
            "GET",
            &versions_path,
            None,
            self.config.max_output_bytes,
            self.config.timeout_ms,
        )?;
        let versions: Vec<RestVersionSummary> =
            serde_json::from_str(&versions_resp.body).map_err(|_| {
                ExecutorError::new(ExecutorErrorCode::Unavailable, "invalid versions JSON")
            })?;
        let latest = versions.first().ok_or_else(|| {
            ExecutorError::new(ExecutorErrorCode::NotFound, "no diff versions found")
        })?;
        if latest.head_commit_sha != head_sha {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Stale,
                "merge request head changed before diff was read",
            ));
        }
        if let Some(real_size) = &latest.real_size
            && real_size.ends_with('+')
        {
            return Err(ExecutorError::new(
                ExecutorErrorCode::TooLarge,
                "merge request diff exceeds display limit",
            ));
        }

        // 4. Fetch version-pinned diff files.
        let diff_path = format!(
            "/api/v4/projects/{encoded}/merge_requests/{}/versions/{}",
            mr_ref.iid, latest.id
        );
        let diff_resp = vault.execute_http(
            transport,
            &self.profile_id,
            secret_ref,
            has_secrets_use,
            has_network_connect,
            &mr_ref.host,
            "GET",
            &diff_path,
            None,
            self.config.max_output_bytes,
            self.config.timeout_ms,
        )?;
        let detail: RestVersionDetail = serde_json::from_str(&diff_resp.body).map_err(|_| {
            ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                "invalid version detail JSON",
            )
        })?;
        if detail.head_commit_sha != head_sha {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Stale,
                "merge request head changed while fetching diff",
            ));
        }

        let files: Vec<MergeRequestDiffFile> = detail
            .diffs
            .into_iter()
            .map(|d| MergeRequestDiffFile {
                old_path: d.old_path,
                new_path: d.new_path,
                diff: d.diff,
            })
            .collect();

        let header = format!(
            "{} → {} · !{}",
            mr.source_branch, mr.target_branch, mr_ref.iid
        );
        self.links.insert(
            session_id.to_owned(),
            SessionMrLink {
                session_id: session_id.to_owned(),
                canonical_url: mr_ref.canonical_url(),
                reference: mr_ref.clone(),
            },
        );
        self.viewed_files
            .entry(mr_ref.scope_key())
            .or_default()
            .extend(files.iter().map(|f| f.new_path.clone()));

        Ok(MergeRequestSnapshot {
            reference: mr_ref,
            title: mr.title,
            state: mr.state,
            draft: mr.draft,
            source_branch: mr.source_branch,
            target_branch: mr.target_branch,
            head_sha,
            header,
            checks,
            checks_rollup,
            files,
        })
    }

    /// Background poll task: checks `network.connect` before polling linked MRs.
    pub fn poll_merge_request_status(
        &mut self,
        session_id: &str,
        transport: &dyn VaultHttpTransport,
        vault: &mut OpaqueSecretVault,
        secret_ref: &SecretRef,
        has_network_connect: bool,
        has_secrets_use: bool,
    ) -> Result<Option<MergeRequestSnapshot>, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled",
            ));
        }
        if !has_network_connect {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionRevoked,
                "network.connect permission was revoked",
            ));
        }
        let Some(link) = self.links.get(session_id).cloned() else {
            return Ok(None);
        };
        self.open_merge_request(
            session_id,
            &link.canonical_url,
            transport,
            vault,
            secret_ref,
            has_network_connect,
            has_secrets_use,
        )
        .map(Some)
    }

    /// Starts an isolated worktree for a merge request session through the SINGLE shared
    /// [`SharedWorktreeRegistry`] provider (no second provider is ever registered).
    pub fn start_session_in_worktree(
        &self,
        registry: &mut SharedWorktreeRegistry,
        session_id: &str,
        branch_name: &str,
        has_process_launch: bool,
        has_files_write: bool,
    ) -> Result<WorktreeHandle, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "rox.gitlab-merge-requests is disabled",
            ));
        }
        let Some(provider) = registry.provider_mut(&self.profile_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::ExecutorUnavailable,
                "shared worktree provider is not registered",
            ));
        };
        provider.enter_or_create(
            session_id,
            Some(branch_name),
            None,
            has_process_launch,
            has_files_write,
        )
    }
}

#[cfg(test)]
mod test;
