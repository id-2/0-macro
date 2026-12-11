//! Server module of `rox.github-agent` (B04, adapted from bb `plugins/github` MIT).
//!
//! Enforces an explicit per-profile allowlist (`allowed-repos`) BEFORE any
//! GitHub REST call, supports picking issues/PRs and extracting a selected diff
//! fragment for agent sessions, and immediately purges search & cache rows when
//! a repository is revoked or `delete_data` is called.

pub mod diff;
pub mod http;
pub mod previous;
pub mod store;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub use diff::{DiffFragment, extract_diff_fragment};
pub use http::{GithubClient, HttpRequest, HttpResponse, HttpTransport, TcpHttpTransport};
pub use store::{CachedItem, ItemKind, ItemLink, MemoryStore, StoragePort};

pub const PACKAGE_ID: &str = "rox.github-agent";
pub const VERSION: &str = "0.1.1";
pub const DEFAULT_MAX_DIFF_LINES: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub message_key: String,
}

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub input: Value,
}

/// Host port injected by the Rox extension runtime (or test harness).
pub trait GithubHost: StoragePort {
    fn now_ms(&self) -> i64;
    fn allowed_repos(&self) -> Vec<String>;
    fn sync_issues(&self) -> bool;
    fn sync_pull_requests(&self) -> bool;
    fn max_diff_lines(&self) -> usize {
        DEFAULT_MAX_DIFF_LINES
    }
    fn has_connection(&self) -> bool;
    fn has_network(&self) -> bool;
    fn start_agent_session(
        &self,
        agent_id: &str,
        instructions: &str,
        idempotency_key: &str,
    ) -> Result<String, PackageError>;
}

pub struct GithubAgent;

impl GithubAgent {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolListItems",
        "toolGetItem",
        "toolSendDiffFragment",
        "runSync",
    ];

    pub fn normalize_repo(repo: &str) -> Result<String, PackageError> {
        let trimmed = repo.trim().to_ascii_lowercase();
        let mut parts = trimmed.split('/');
        let owner = parts.next().unwrap_or("");
        let name = parts.next().unwrap_or("");
        if owner.is_empty() || name.is_empty() || parts.next().is_some() {
            return Err(PackageError::new(
                "invalid_input",
                "repository must be owner/repo",
            ));
        }
        Ok(format!("{owner}/{name}"))
    }

    fn allowed_set<H: GithubHost>(host: &H) -> BTreeSet<String> {
        host.allowed_repos()
            .into_iter()
            .filter_map(|r| Self::normalize_repo(&r).ok())
            .collect()
    }

    fn ensure_allowed<H: GithubHost>(host: &H, repo: &str) -> Result<String, PackageError> {
        let normalized = Self::normalize_repo(repo)?;
        if !Self::allowed_set(host).contains(&normalized) {
            return Err(PackageError::new(
                "repository_not_allowed",
                format!("repository {normalized} is not in allowed-repos"),
            ));
        }
        Ok(normalized)
    }

    pub fn diagnose<H: GithubHost>(host: &H) -> Vec<Diagnostic> {
        let mut issues = Vec::new();
        if !host.has_connection() || !host.has_network() {
            issues.push(Diagnostic {
                code: "github_not_linked".to_owned(),
                message_key: "diag_connection_missing".to_owned(),
            });
        }
        if Self::allowed_set(host).is_empty() {
            issues.push(Diagnostic {
                code: "no_repos_allowed".to_owned(),
                message_key: "diag_no_repos_allowed".to_owned(),
            });
        }
        issues
    }

    pub fn call_tool<H: GithubHost, T: HttpTransport>(
        host: &H,
        client: &GithubClient<T>,
        call: &ToolCall,
    ) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "list-items" => Self::tool_list_items(host, &call.input),
            "get-item" => Self::tool_get_item(host, client, &call.input),
            "send-diff-fragment" => Self::tool_send_diff_fragment(host, client, call),
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    fn tool_list_items<H: GithubHost>(host: &H, input: &Value) -> Result<Value, PackageError> {
        let allowed = Self::allowed_set(host);
        let filter_repo = match input.get("repo").and_then(Value::as_str) {
            Some(r) if !r.trim().is_empty() => Some(Self::ensure_allowed(host, r)?),
            _ => None,
        };
        let kind_filter = input.get("kind").and_then(Value::as_str).unwrap_or("all");
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        let mut items = store::list_cached_items(host, &allowed, filter_repo.as_deref())?;
        items.retain(|item| match kind_filter {
            "issue" => item.kind == ItemKind::Issue,
            "pr" => item.kind == ItemKind::Pr,
            _ => true,
        });
        if !query.is_empty() {
            items.retain(|item| {
                item.title.to_ascii_lowercase().contains(&query)
                    || item.repo.to_ascii_lowercase().contains(&query)
                    || item
                        .labels
                        .iter()
                        .any(|l| l.to_ascii_lowercase().contains(&query))
            });
        }
        Ok(json!({
            "version": VERSION,
            "count": items.len(),
            "items": items,
        }))
    }

    fn tool_get_item<H: GithubHost, T: HttpTransport>(
        host: &H,
        client: &GithubClient<T>,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let repo_raw = input
            .get("repo")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "repo is required"))?;
        let number = input
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "number is required"))?;
        // Strict allowlist check BEFORE any network call!
        let repo = Self::ensure_allowed(host, repo_raw)?;
        if !host.has_connection() || !host.has_network() {
            return Err(PackageError::new(
                "github_not_linked",
                "GitHub connection or network permission missing",
            ));
        }
        let detail = client.get_pull_or_issue(&repo, number)?;
        Ok(json!(detail))
    }

    fn tool_send_diff_fragment<H: GithubHost, T: HttpTransport>(
        host: &H,
        client: &GithubClient<T>,
        call: &ToolCall,
    ) -> Result<Value, PackageError> {
        let repo_raw = call
            .input
            .get("repo")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "repo is required"))?;
        let number = call
            .input
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "number is required"))?;
        let file_path = call
            .input
            .get("filePath")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "filePath is required"))?;
        let start_line = call
            .input
            .get("startLine")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "startLine is required"))?
            as usize;
        let end_line = call
            .input
            .get("endLine")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "endLine is required"))?
            as usize;
        let agent_id = call
            .input
            .get("agentId")
            .and_then(Value::as_str)
            .unwrap_or("default-agent");

        let repo = Self::ensure_allowed(host, repo_raw)?;
        if !host.has_connection() || !host.has_network() {
            return Err(PackageError::new(
                "github_not_linked",
                "GitHub connection or network permission missing",
            ));
        }

        let pr = client.get_pull(&repo, number)?;
        let files = client.list_pull_files(&repo, number)?;
        let target_file = files
            .iter()
            .find(|f| f.filename == file_path)
            .ok_or_else(|| {
                PackageError::new(
                    "item_not_found",
                    format!("file {file_path} not in PR #{number}"),
                )
            })?;

        let fragment = extract_diff_fragment(
            &target_file.patch,
            file_path,
            start_line,
            end_line,
            host.max_diff_lines(),
        )?;

        let context_prompt = format!(
            "GitHub PR {repo}#{number}: {title}\nState: {state}\nSelected diff fragment: {file}:{start}-{end}\n```diff\n{hunk}\n```",
            title = pr.title,
            state = pr.state,
            file = fragment.file_path,
            start = fragment.start_line,
            end = fragment.end_line,
            hunk = fragment.content,
        );

        let idempotency_key = format!(
            "rox.github-agent:diff:{repo}:{number}:{file_path}:{start_line}:{end_line}:{}",
            call.call_id
        );
        let session_id = host.start_agent_session(agent_id, &context_prompt, &idempotency_key)?;
        store::put_link(
            host,
            &ItemLink {
                repo: repo.clone(),
                kind: ItemKind::Pr,
                number,
                agent_session_id: session_id.clone(),
            },
        )?;

        Ok(json!({
            "repo": repo,
            "number": number,
            "title": pr.title,
            "state": pr.state,
            "fragment": fragment,
            "agentContext": context_prompt,
            "agentSessionId": session_id,
        }))
    }

    /// Synchronises allowed repositories and immediately purges any repository
    /// that was removed from `allowed-repos`.
    pub fn run_sync<H: GithubHost, T: HttpTransport>(
        host: &H,
        client: &GithubClient<T>,
    ) -> Result<Value, PackageError> {
        let allowed = Self::allowed_set(host);
        let purged = store::purge_disallowed_repos(host, &allowed)?;
        if allowed.is_empty() {
            return Ok(json!({ "syncedRepos": 0, "items": 0, "purgedRepos": purged }));
        }
        if !host.has_connection() || !host.has_network() {
            return Err(PackageError::new(
                "github_not_linked",
                "GitHub connection or network permission missing",
            ));
        }

        let mut total_items = 0usize;
        let now = host.now_ms();
        for repo in &allowed {
            let mut synced =
                client.list_repo_items(repo, host.sync_issues(), host.sync_pull_requests(), now)?;
            // Enforce upstream item caps: 150 issues + 80 PRs max per repo.
            synced.truncate(230);
            total_items += synced.len();
            store::replace_repo_items(host, repo, &synced)?;
        }
        Ok(json!({
            "syncedRepos": allowed.len(),
            "items": total_items,
            "purgedRepos": purged,
        }))
    }

    /// Immediate cache & link eviction when a repository is revoked.
    pub fn revoke_repository<H: GithubHost>(host: &H, repo: &str) -> Result<usize, PackageError> {
        let normalized = Self::normalize_repo(repo)?;
        store::purge_repo(host, &normalized)
    }

    /// Complete delete-data cleanup (removes all cached items, links, cursors).
    pub fn delete_data<H: GithubHost>(host: &H) -> Result<usize, PackageError> {
        store::delete_all(host)
    }
}
