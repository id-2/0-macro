//! Server module of `rox.external-taskboard` (B19, adapted from `bb-plugin-taskboard` MIT).
//!
//! Real HTTP adapters for all 5 external trackers (GitHub, GitLab, Gitea,
//! Linear, Jira Cloud) without spawning CLI binaries (`gh`/`glab`/`gt`), with
//! pagination, loop/rate-limit/auth/host guards, list & kanban board grouping,
//! sync state tracking, and atomic cache purge on account switch.

pub mod adapters;
pub mod http;
pub mod model;
pub mod previous;
pub mod store;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub use adapters::{FetchOutcome, SyncError, fetch_all_pages};
pub use http::{
    HttpRequest, HttpResponse, HttpTransport, TcpHttpTransport, extract_host, host_matches_pattern,
    validate_jira_origin,
};
pub use model::{
    BoardColumns, ProjectBinding, StatusCategory, SyncState, SyncStatus, TrackerKind, WorkItem,
    group_into_kanban,
};
pub use store::TaskboardStore;

pub const PACKAGE_ID: &str = "rox.external-taskboard";
pub const VERSION: &str = "0.1.1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_seconds: Option<u64>,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            retry_after_seconds: None,
        }
    }

    pub fn rate_limited(seconds: u64) -> Self {
        Self {
            code: "RATE_LIMITED",
            detail: format!("tracker rate limit reached; retry after {seconds} s"),
            retry_after_seconds: Some(seconds),
        }
    }
}

pub trait TaskboardHost {
    fn now_ms(&self) -> i64;
    fn granted_hosts(&self) -> BTreeSet<String>;
    fn allow_local_http_contract_tests(&self) -> bool {
        false
    }
    fn max_pages_per_sync(&self) -> usize {
        20
    }
    fn store(&self) -> &TaskboardStore;
}

pub struct ExternalTaskboard;

impl ExternalTaskboard {
    pub const HANDLERS: &'static [&'static str] =
        &["toolTaskboardList", "runSync", "taskboardAdapter"];

    /// Synchronises a bound project from its configured external tracker.
    /// - Checks host allowlist BEFORE making any HTTP request (`HOST_NOT_GRANTED`).
    /// - Validates Jira HTTPS origin (`JIRA_URL_INVALID`).
    /// - On account switch (new `account_fingerprint`), deletes ALL rows of the
    ///   previous fingerprint BEFORE storing any new rows.
    /// - On fetch error (`AUTH_REQUIRED`, `PAGINATION_LOOP`, `RATE_LIMITED`,
    ///   `HOST_NOT_GRANTED`), preserves prior cached rows and marks sync `Stale`.
    pub fn sync_project<H: TaskboardHost, T: HttpTransport>(
        host: &H,
        transport: &T,
        binding: &ProjectBinding,
        token: &str,
    ) -> Result<SyncState, PackageError> {
        let now = host.now_ms();
        let granted = host.granted_hosts();

        if binding.source == TrackerKind::Jira && !host.allow_local_http_contract_tests() {
            validate_jira_origin(&binding.base_url)?;
        }

        let target_host = extract_host(&binding.base_url)?;
        let allowed = granted
            .iter()
            .any(|pat| host_matches_pattern(&target_host, pat));
        if !allowed {
            host.store().mark_stale_on_error(
                &binding.project_id,
                binding.source,
                "HOST_NOT_GRANTED",
            );
            return Err(PackageError::new(
                "HOST_NOT_GRANTED",
                format!("host {target_host} is not in granted network patterns"),
            ));
        }

        host.store().set_binding(binding.clone());

        match fetch_all_pages(transport, binding, token, host.max_pages_per_sync()) {
            Ok(outcome) => {
                // Atomic account-fingerprint switch: purges old account rows BEFORE writing new ones.
                host.store().replace_project_items(
                    &binding.project_id,
                    &binding.account_fingerprint,
                    outcome.items,
                );
                let state = SyncState {
                    project_id: binding.project_id.clone(),
                    source: binding.source,
                    status: SyncStatus::Ok,
                    cursor: outcome.last_cursor,
                    pages_done: outcome.pages_done,
                    items_loaded: host.store().count_items(&binding.project_id),
                    last_synced_at_ms: Some(now),
                    last_error_code: None,
                    account_fingerprint: binding.account_fingerprint.clone(),
                };
                host.store().set_sync_state(state.clone());
                Ok(state)
            }
            Err(sync_err) => {
                let code = sync_err.error.code;
                if sync_err.partial_items.is_empty() {
                    host.store()
                        .mark_stale_on_error(&binding.project_id, binding.source, code);
                } else {
                    let prev_exists = host.store().count_items(&binding.project_id) > 0;
                    if prev_exists {
                        host.store()
                            .mark_stale_on_error(&binding.project_id, binding.source, code);
                    } else {
                        let partial_count = sync_err.partial_items.len();
                        host.store().replace_project_items(
                            &binding.project_id,
                            &binding.account_fingerprint,
                            sync_err.partial_items,
                        );
                        host.store().set_sync_state(SyncState {
                            project_id: binding.project_id.clone(),
                            source: binding.source,
                            status: SyncStatus::Partial,
                            cursor: None,
                            pages_done: sync_err.pages_done,
                            items_loaded: partial_count,
                            last_synced_at_ms: Some(now),
                            last_error_code: Some(code.to_owned()),
                            account_fingerprint: binding.account_fingerprint.clone(),
                        });
                    }
                }
                Err(sync_err.error)
            }
        }
    }

    pub fn call_tool<H: TaskboardHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "taskboard-list" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let project_id = input
            .get("projectId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "projectId is required"))?;
        let category = input
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("all");
        let layout = input
            .get("layout")
            .and_then(Value::as_str)
            .unwrap_or("board");

        let mut items = host.store().list_items(project_id);
        if category != "all" {
            items.retain(|i| i.status_category.as_str() == category);
        }
        let board = group_into_kanban(&items);
        let sync_state = host.store().get_sync_state(project_id);
        Ok(json!({
            "projectId": project_id,
            "layout": layout,
            "count": items.len(),
            "items": items,
            "board": board,
            "syncState": sync_state,
        }))
    }

    pub fn delete_data<H: TaskboardHost>(host: &H) -> usize {
        host.store().clear_all()
    }
}
