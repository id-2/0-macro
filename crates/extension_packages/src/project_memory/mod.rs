//! Server module of `rox.project-memory` (B05, adapted from bb `plugins/memory` MIT).
//!
//! Persistent project-scoped memory shared across all agents/providers in the
//! same project. Scope (`project_id`) is established exclusively by the host
//! caller context and can NEVER be overridden by tool arguments.

pub mod catalog;
pub mod previous;
pub mod safety;
pub mod store;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use catalog::{DEFAULT_CATALOG_MAX_CHARS, build_catalog};
pub use safety::check_content_safety;
pub use store::{MemoryHistoryEntry, MemoryKind, MemoryRecord, MemorySource, ProjectMemoryStore};

pub const PACKAGE_ID: &str = "rox.project-memory";
pub const VERSION: &str = "0.1.1";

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

/// Host-established caller identity. Tool arguments can NEVER change `project_id`.
#[derive(Clone, Debug)]
pub struct CallerContext {
    pub project_id: Option<String>,
    pub user_id: String,
    pub agent_id: String,
    pub provider: String,
}

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub caller: CallerContext,
    pub input: Value,
}

pub trait ProjectMemoryHost {
    fn now_ms(&self) -> i64;
    fn inject_catalog(&self) -> bool;
    fn catalog_max_chars(&self) -> usize;
    fn agents_may_write(&self) -> bool;
    fn default_max_results(&self) -> usize {
        20
    }
    fn store(&self) -> &ProjectMemoryStore;
}

pub struct ProjectMemory;

impl ProjectMemory {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolMemorySearch",
        "toolMemoryAdd",
        "toolMemoryGet",
        "toolMemoryForget",
        "onTurnStarted",
    ];

    fn require_project(caller: &CallerContext) -> Result<&str, PackageError> {
        caller
            .project_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                PackageError::new("project_context_required", "session has no project scope")
            })
    }

    pub fn call_tool<H: ProjectMemoryHost>(
        host: &H,
        call: &ToolCall,
    ) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "memory-search" => Self::tool_search(host, &call.caller, &call.input),
            "memory-add" => Self::tool_add(host, &call.caller, &call.input),
            "memory-get" => Self::tool_get(host, &call.caller, &call.input),
            "memory-forget" => Self::tool_forget(host, &call.caller, &call.input),
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    fn tool_search<H: ProjectMemoryHost>(
        host: &H,
        caller: &CallerContext,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let project_id = Self::require_project(caller)?;
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if query.is_empty() {
            return Err(PackageError::new("query_empty", "query cannot be empty"));
        }
        let kind = input
            .get("kind")
            .and_then(Value::as_str)
            .map(MemoryKind::parse)
            .transpose()?;
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(1, 100))
            .unwrap_or_else(|| host.default_max_results().clamp(1, 100));

        // Always uses host-established `project_id`; ignores any `projectId` in `input`.
        let hits = host.store().search(project_id, query, kind, limit);
        Ok(json!({
            "projectId": project_id,
            "count": hits.len(),
            "records": hits,
        }))
    }

    fn tool_add<H: ProjectMemoryHost>(
        host: &H,
        caller: &CallerContext,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if !host.agents_may_write() {
            return Err(PackageError::new(
                "forbidden",
                "agent writes to project memory are disabled",
            ));
        }
        let project_id = Self::require_project(caller)?;
        let name = input
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "name is required"))?;
        let summary = input
            .get("summary")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "summary is required"))?;
        let details = input.get("details").and_then(Value::as_str).unwrap_or("");
        let kind_str = input
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "kind is required"))?;
        let kind = MemoryKind::parse(kind_str)?;
        let source_ref = input
            .get("sourceRef")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "sourceRef is required"))?;
        let tags: Vec<String> = input
            .get("tags")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        if tags.len() > 20 {
            return Err(PackageError::new(
                "invalid_input",
                "at most 20 tags allowed",
            ));
        }
        let importance = input
            .get("importance")
            .and_then(Value::as_u64)
            .unwrap_or(50)
            .min(100) as u8;
        let pinned = input
            .get("pinned")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        check_content_safety(name)?;
        check_content_safety(summary)?;
        check_content_safety(details)?;

        let source = MemorySource {
            kind: "message".to_owned(),
            reference: source_ref.to_owned(),
            author_user: caller.user_id.clone(),
            author_agent: caller.agent_id.clone(),
            provider: caller.provider.clone(),
        };
        let record = host.store().add(
            project_id,
            name,
            summary,
            details,
            kind,
            tags,
            importance,
            pinned,
            source,
            host.now_ms(),
        )?;
        Ok(json!({ "record": record }))
    }

    fn tool_get<H: ProjectMemoryHost>(
        host: &H,
        caller: &CallerContext,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let project_id = Self::require_project(caller)?;
        let id = input.get("id").and_then(Value::as_str);
        let name = input.get("name").and_then(Value::as_str);
        let found = match (id, name) {
            (Some(id), _) => host.store().get_by_id(project_id, id),
            (None, Some(name)) => host.store().get_by_name(project_id, name),
            (None, None) => {
                return Err(PackageError::new(
                    "invalid_input",
                    "provide either id or name",
                ));
            }
        };
        let record = found.ok_or_else(|| {
            PackageError::new("not_found_in_scope", "record not found in project scope")
        })?;
        Ok(json!({ "record": record }))
    }

    fn tool_forget<H: ProjectMemoryHost>(
        host: &H,
        caller: &CallerContext,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let project_id = Self::require_project(caller)?;
        let id = input
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "id is required"))?;
        let expected_version = input
            .get("expectedVersion")
            .and_then(Value::as_u64)
            .ok_or_else(|| PackageError::new("invalid_input", "expectedVersion is required"))?
            as u32;
        let record = host.store().soft_delete(
            project_id,
            id,
            expected_version,
            &caller.user_id,
            host.now_ms(),
        )?;
        Ok(json!({ "deleted": true, "id": record.id, "version": record.version }))
    }

    /// `session.turn-started` server event handler: builds the project memory
    /// catalog capped at `catalog-max-chars` (<= 3900).
    pub fn on_turn_started<H: ProjectMemoryHost>(
        host: &H,
        caller: &CallerContext,
    ) -> Result<Option<String>, PackageError> {
        if !host.inject_catalog() {
            return Ok(None);
        }
        let Some(project_id) = caller.project_id.as_deref() else {
            return Ok(None);
        };
        let active = host.store().list_active(project_id);
        let cap = host.catalog_max_chars().min(DEFAULT_CATALOG_MAX_CHARS);
        Ok(build_catalog(&active, cap))
    }

    /// Complete delete-data purge (records and version history).
    pub fn delete_data<H: ProjectMemoryHost>(host: &H) -> usize {
        host.store().purge_all()
    }
}
