//! Server-side `ToolDispatcher` wiring over `extension_packages::SERVER_ENTRIES`
//! and extended `HostData` broker `/calls` handlers over Postgres.
//!
//! Uses runtime `sqlx::query` / `sqlx::query_scalar` bindings exclusively so
//! offline builds (`SQLX_OFFLINE=true`) stay self-contained.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::http::StatusCode;
use chrono::Utc;
use extension_packages::activity_board::{
    ActivityBoard, BoardColumn, BoardEngine, ExecutorHealth, SessionActivity,
};
use extension_packages::agent_session_inspector::{
    AgentSessionInspector, Host as InspectorHost, PackageError as InspectorError,
    RawEvent as InspectorRawEvent, SessionSnapshot as InspectorSessionSnapshot,
    ToolCall as InspectorToolCall,
};
use extension_packages::agent_traces::{AgentTraces, ToolCall as TracesToolCall, scrub_text};
use extension_packages::russian_glossary::{LocalGlossaryStore, RussianGlossary, SourceKind};
use extensions::compose::BuiltinCatalog;
use extensions::compose::dispatch::{HandlerCall, PackageToolHandler, ToolDispatcher};
use extensions::domain::models::ErrorCode;
use extensions::inbound::agent_tools::ports::PackageToolResult;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::extensions_runtime::{
    PgActivityBoardHost, PgTracesHost, RuntimeError, STORAGE_VALUE_MAX_BYTES, check_install_grant,
    compute_and_store_work_cost_report, has_session_access, load_projected_journal,
    load_projected_journal_raw, load_session_snapshot_json, load_task_snapshot_json,
    load_visible_sessions_json,
};

fn map_error_code(raw: &str) -> ErrorCode {
    ErrorCode::parse(raw).unwrap_or(ErrorCode::InvalidInput)
}

fn tool_result(summary: impl Into<String>, value: Value) -> PackageToolResult {
    PackageToolResult {
        text: summary.into(),
        data: Some(value),
    }
}

struct WorkCostToolHandler {
    pool: PgPool,
}

#[async_trait::async_trait]
impl PackageToolHandler for WorkCostToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let session_str = call
            .input
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let sid = match session_str {
            Some(raw) => Uuid::parse_str(raw).map_err(|_| ErrorCode::InvalidInput)?,
            None => call.session_id.ok_or(ErrorCode::InvalidInput)?,
        };
        let allowed = has_session_access(&self.pool, sid, call.user_id.as_ref())
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        if !allowed {
            return Err(ErrorCode::NotFound);
        }
        let (report, _) = compute_and_store_work_cost_report(
            &self.pool,
            call.profile_id,
            call.install_id,
            call.user_id.as_ref(),
            sid,
        )
        .await
        .map_err(|err| map_error_code(err.code))?;
        Ok(tool_result(
            format!("Computed session cost report for {sid}"),
            report,
        ))
    }
}

struct AgentTracesToolHandler {
    pool: PgPool,
}

#[async_trait::async_trait]
impl PackageToolHandler for AgentTracesToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let sid_str = call
            .input
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or(ErrorCode::InvalidInput)?;
        let sid = Uuid::parse_str(sid_str).map_err(|_| ErrorCode::NotFound)?;
        let allowed = has_session_access(&self.pool, sid, call.user_id.as_ref())
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        if !allowed {
            return Err(ErrorCode::NotFound);
        }
        let host = PgTracesHost {
            pool: self.pool.clone(),
            profile_id: call.profile_id,
            install_id: call.install_id,
            user_id: call.user_id.as_ref().to_owned(),
        };
        let value = AgentTraces::call_tool(
            &host,
            TracesToolCall {
                contribution_id: "agent-traces".to_owned(),
                call_id: call.call_id.to_string(),
                input: call.input.clone(),
            },
        )
        .await
        .map_err(|err| map_error_code(err.code))?;
        Ok(tool_result("Loaded session trace summary", value))
    }
}

struct ActivityBoardToolHandler {
    pool: PgPool,
}

#[async_trait::async_trait]
impl PackageToolHandler for ActivityBoardToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let sessions = load_visible_sessions_json(&self.pool, call.user_id.as_ref(), 50, None)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        let engine = BoardEngine::default();
        let now_ms = Utc::now().timestamp_millis();
        for (idx, item) in sessions.iter().enumerate() {
            let sid = item["ref"]["id"].as_str().unwrap_or_default().to_owned();
            if sid.is_empty() {
                continue;
            }
            let title = item["ref"]["title"]
                .as_str()
                .unwrap_or("Agent Session")
                .to_owned();
            let status = item["status"].as_str().unwrap_or("idle");
            let column = match status {
                "running" => BoardColumn::Working,
                "waiting" => BoardColumn::Attention,
                "failed" => BoardColumn::Failed,
                "done" => BoardColumn::Completed,
                _ => BoardColumn::Working,
            };
            engine.upsert_event(
                &format!("snapshot:{sid}:{idx}"),
                SessionActivity {
                    session_id: sid,
                    project_id: "default".to_owned(),
                    project_name: "Rox".to_owned(),
                    title,
                    executor_id: item["harness"].as_str().unwrap_or("rox").to_owned(),
                    executor_health: ExecutorHealth::Connected,
                    column,
                    attention_reason: None,
                    completed_at_ms: None,
                    sequence: (idx + 1) as u64,
                },
                now_ms,
            );
        }
        let host = PgActivityBoardHost { now_ms, engine };
        let value = ActivityBoard::call_tool(&host, "activity-board-show", call.input)
            .map_err(|err| map_error_code(err.code))?;
        Ok(tool_result("Loaded activity board snapshot", value))
    }
}

struct RussianGlossaryToolHandler {
    pool: PgPool,
}

#[async_trait::async_trait]
impl PackageToolHandler for RussianGlossaryToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let original = call
            .input
            .get("text")
            .or_else(|| call.input.get("original"))
            .and_then(Value::as_str)
            .ok_or(ErrorCode::InvalidInput)?;
        let kind_val = call
            .input
            .get("sourceKind")
            .cloned()
            .unwrap_or_else(|| Value::String("extension_description".to_owned()));
        let source_kind: SourceKind =
            serde_json::from_value(kind_val).map_err(|_| ErrorCode::InvalidInput)?;

        let rows = sqlx::query(
            "SELECT key, value FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3
               AND starts_with(key, 'glossary/')
             LIMIT 500",
        )
        .bind(call.profile_id)
        .bind(extension_packages::russian_glossary::PACKAGE_ID)
        .bind(call.user_id.as_ref())
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorCode::HostUnavailable)?;

        let mut store = LocalGlossaryStore::default();
        for row in rows {
            if let Ok(val) = row.try_get::<Value, _>("value")
                && let (Some(src), Some(ru)) = (
                    val.get("original").and_then(Value::as_str),
                    val.get("russian").and_then(Value::as_str),
                )
            {
                store.user_entries.insert(src.to_owned(), ru.to_owned());
            }
        }
        let result = RussianGlossary::lookup(&store, source_kind, original)
            .map_err(|_| ErrorCode::InvalidInput)?;
        let value = serde_json::to_value(&result).map_err(|_| ErrorCode::HostUnavailable)?;
        Ok(tool_result(
            format!("Glossary status: {}", result.status),
            value,
        ))
    }
}

struct PgInspectorHost {
    pool: PgPool,
    profile_id: Uuid,
    user_id: String,
}

impl InspectorHost for PgInspectorHost {
    fn aborted(&self) -> bool {
        false
    }

    async fn storage_delete(&self, key: &str) -> Result<(), InspectorError> {
        sqlx::query(
            "DELETE FROM extension_user_data WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_session_inspector::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .execute(&self.pool)
        .await
        .map_err(|_| InspectorError::new("host_unavailable", "db"))?;
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: u32) -> Result<Vec<String>, InspectorError> {
        sqlx::query_scalar::<_, String>(
            "SELECT key FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3
               AND ($4 = '' OR starts_with(key, $4))
             ORDER BY key LIMIT $5",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_session_inspector::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(prefix)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(|_| InspectorError::new("host_unavailable", "db"))
    }

    async fn session_get(
        &self,
        session_id: &str,
    ) -> Result<InspectorSessionSnapshot, InspectorError> {
        let sid = Uuid::parse_str(session_id)
            .map_err(|_| InspectorError::new("not_found", "invalid session id"))?;
        let allowed = has_session_access(&self.pool, sid, &self.user_id)
            .await
            .map_err(|_| InspectorError::new("host_unavailable", "db"))?;
        if !allowed {
            return Err(InspectorError::new("not_found", "session not accessible"));
        }
        let val = load_session_snapshot_json(&self.pool, sid)
            .await
            .map_err(|err| InspectorError::new(err.code, "session load failed"))?;
        Ok(InspectorSessionSnapshot {
            id: session_id.to_owned(),
            title: val["ref"]["title"]
                .as_str()
                .unwrap_or("Agent Session")
                .to_owned(),
            status: val["status"].as_str().unwrap_or("idle").to_owned(),
        })
    }

    async fn session_events(
        &self,
        session_id: &str,
    ) -> Result<Vec<InspectorRawEvent>, InspectorError> {
        let sid = Uuid::parse_str(session_id)
            .map_err(|_| InspectorError::new("not_found", "invalid session id"))?;
        let (entries, _) = load_projected_journal_raw(&self.pool, sid)
            .await
            .map_err(|_| InspectorError::new("host_unavailable", "db"))?;
        Ok(entries
            .into_iter()
            .enumerate()
            .map(|(idx, entry)| InspectorRawEvent {
                event_id: entry.entry_id,
                turn: entry.turn,
                step: (idx + 1) as u64,
                event_type: entry.kind.to_owned(),
                at: entry.at,
                tool_name: entry.tool_name,
                status: entry.status.clone(),
                summary: entry.text.clone(),
                error: if entry.status.as_deref() == Some("failed") {
                    entry.text
                } else {
                    None
                },
                duration_ms: None,
                model_time_ms: None,
                tool_time_ms: None,
                first_token_ms: None,
                input_tokens: None,
                output_tokens: None,
                cached_tokens: None,
                extra: None,
            })
            .collect())
    }
}

struct SessionInspectorToolHandler {
    pool: PgPool,
}

#[async_trait::async_trait]
impl PackageToolHandler for SessionInspectorToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let host = PgInspectorHost {
            pool: self.pool.clone(),
            profile_id: call.profile_id,
            user_id: call.user_id.as_ref().to_owned(),
        };
        let value = AgentSessionInspector::call_tool(
            &host,
            InspectorToolCall {
                contribution_id: "inspect-session".to_owned(),
                call_id: call.call_id.to_string(),
                input: call.input.clone(),
            },
        )
        .await
        .map_err(|err| map_error_code(err.code))?;
        Ok(tool_result("Inspected redacted session events", value))
    }
}

/// Server-backed `(package_id, contribution_id, handler_name)` triples wired in this build.
const LIVE_SERVER_TOOLS: &[(&str, &str, &str)] = &[
    ("rox.work-cost", "cost-status", "toolCostStatus"),
    ("rox.agent-traces", "agent-traces", "toolAgentTraces"),
    (
        "rox.activity-board",
        "activity-board-show",
        "toolActivityBoardShow",
    ),
    (
        "rox.russian-glossary",
        "glossary-lookup",
        "toolGlossaryLookup",
    ),
    (
        "rox.agent-session-inspector",
        "inspect-session",
        "toolInspectSession",
    ),
];

/// Build the `ToolDispatcher` from the verified catalog and `extension_packages::SERVER_ENTRIES`.
pub fn build_tool_dispatcher(pool: PgPool, catalog: &BuiltinCatalog) -> Arc<ToolDispatcher> {
    let entries = catalog.current_tool_entries();
    let mut allowed = Vec::new();
    for &(package_id, contribution_id, handler_name) in LIVE_SERVER_TOOLS {
        if let Some(server_entry) = extension_packages::find_server_entry(package_id)
            && server_entry.handlers.contains(&handler_name)
        {
            allowed.push(format!("{package_id}/{contribution_id}"));
        }
    }

    let mut dispatcher = ToolDispatcher::new(entries, allowed);
    dispatcher.attach(
        "rox.work-cost",
        "cost-status",
        Arc::new(WorkCostToolHandler { pool: pool.clone() }),
    );
    dispatcher.attach(
        "rox.agent-traces",
        "agent-traces",
        Arc::new(AgentTracesToolHandler { pool: pool.clone() }),
    );
    dispatcher.attach(
        "rox.activity-board",
        "activity-board-show",
        Arc::new(ActivityBoardToolHandler { pool: pool.clone() }),
    );
    dispatcher.attach(
        "rox.russian-glossary",
        "glossary-lookup",
        Arc::new(RussianGlossaryToolHandler { pool: pool.clone() }),
    );
    dispatcher.attach(
        "rox.agent-session-inspector",
        "inspect-session",
        Arc::new(SessionInspectorToolHandler { pool }),
    );
    Arc::new(dispatcher)
}

async fn has_document_access(
    pool: &PgPool,
    doc_id: &str,
    user_id: &str,
    require_write: bool,
) -> Result<Option<(String, Option<String>)>, RuntimeError> {
    let sql = if require_write {
        r#"SELECT d.name, d."projectId" AS project_id
           FROM "Document" d
           WHERE d.id = $1 AND d."deletedAt" IS NULL
             AND (
                 d.owner = $2
                 OR EXISTS (
                     SELECT 1 FROM entity_access ea
                     WHERE ea.entity_id::text = d.id AND ea.entity_type = 'document'
                       AND ea.access_level IN ('edit', 'owner')
                       AND (
                           ea.source_id = $2
                           OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $2)
                       )
                 )
             )"#
    } else {
        r#"SELECT d.name, d."projectId" AS project_id
           FROM "Document" d
           WHERE d.id = $1 AND d."deletedAt" IS NULL
             AND (
                 d.owner = $2
                 OR EXISTS (
                     SELECT 1 FROM entity_access ea
                     WHERE ea.entity_id::text = d.id AND ea.entity_type = 'document'
                       AND (
                           ea.source_id = $2
                           OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $2)
                       )
                 )
             )"#
    };
    let row = sqlx::query(sql)
        .bind(doc_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(RuntimeError::db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let name: String = row.try_get("name").map_err(RuntimeError::db)?;
    let project_id: Option<String> = row.try_get("project_id").ok().flatten();
    Ok(Some((name, project_id)))
}

async fn has_project_access(
    pool: &PgPool,
    project_id: &str,
    user_id: &str,
) -> Result<bool, RuntimeError> {
    sqlx::query_scalar::<_, bool>(
        r#"SELECT EXISTS (
            SELECT 1 FROM "Project" p
            WHERE p.id = $1 AND p."deletedAt" IS NULL
              AND (
                  p."userId" = $2
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      WHERE ea.entity_id::text = p.id AND ea.entity_type = 'project'
                        AND (
                            ea.source_id = $2
                            OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $2)
                        )
                  )
              )
        )"#,
    )
    .bind(project_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)
}

/// Extended `HostData` methods over DSS Postgres tables (`documents.*`, `tasks.update`,
/// `memory.*`, `runtimes.status`, `sessions.plan`, `sessions.search`, `sessions.rename`,
/// `sessions.share`, `sessions.revokeShare`).
pub(crate) async fn handle_extended_broker_call(
    pool: &PgPool,
    profile_id: Uuid,
    package_id: &str,
    install_id: Uuid,
    user_id: &str,
    method: &str,
    args: &[Value],
) -> Result<Option<Value>, RuntimeError> {
    let value = match method {
        "documents.read" => {
            check_install_grant(pool, install_id, &["documents.read"], "documents.read").await?;
            let doc_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let (title, project_id) = has_document_access(pool, doc_id, user_id, false)
                .await?
                .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let stored = sqlx::query(
                "SELECT value, revision FROM extension_shared_data
                 WHERE profile_id = $1 AND package_id = $2 AND key = $3",
            )
            .bind(profile_id)
            .bind(package_id)
            .bind(format!("document_markdown/{doc_id}"))
            .fetch_optional(pool)
            .await
            .map_err(RuntimeError::db)?;
            let (markdown, revision) = match stored {
                Some(row) => {
                    let val: Value = row.try_get("value").map_err(RuntimeError::db)?;
                    let rev: i64 = row.try_get("revision").map_err(RuntimeError::db)?;
                    (
                        val.get("markdown")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        rev,
                    )
                }
                None => (String::new(), 1_i64),
            };
            json!({
                "documentId": doc_id,
                "projectId": project_id,
                "title": title,
                "markdown": markdown,
                "revision": revision,
            })
        }
        "documents.write" => {
            check_install_grant(pool, install_id, &["documents.write"], "documents.write").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let doc_id = req
                .get("documentId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let markdown = req
                .get("markdown")
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            if markdown.len() > STORAGE_VALUE_MAX_BYTES {
                return Err(RuntimeError::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    "quota_exceeded",
                ));
            }
            let expected_revision = req.get("expectedRevision").and_then(Value::as_i64);
            let (title, project_id) = has_document_access(pool, doc_id, user_id, true)
                .await?
                .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let key = format!("document_markdown/{doc_id}");
            let payload = json!({ "markdown": markdown });
            let revision = if let Some(expected) = expected_revision {
                sqlx::query_scalar::<_, i64>(
                    "UPDATE extension_shared_data
                     SET value = $4, revision = revision + 1, updated_at = now()
                     WHERE profile_id = $1 AND package_id = $2 AND key = $3 AND revision = $5
                     RETURNING revision",
                )
                .bind(profile_id)
                .bind(package_id)
                .bind(&key)
                .bind(&payload)
                .bind(expected)
                .fetch_optional(pool)
                .await
                .map_err(RuntimeError::db)?
                .ok_or_else(|| RuntimeError::new(StatusCode::CONFLICT, "invalid_input"))?
            } else {
                sqlx::query_scalar::<_, i64>(
                    "INSERT INTO extension_shared_data (profile_id, package_id, key, value, revision, updated_at)
                     VALUES ($1, $2, $3, $4, 1, now())
                     ON CONFLICT (profile_id, package_id, key)
                     DO UPDATE SET value = EXCLUDED.value, revision = extension_shared_data.revision + 1, updated_at = now()
                     RETURNING revision",
                )
                .bind(profile_id)
                .bind(package_id)
                .bind(&key)
                .bind(&payload)
                .fetch_one(pool)
                .await
                .map_err(RuntimeError::db)?
            };
            sqlx::query(r#"UPDATE "Document" SET "updatedAt" = now() WHERE id = $1"#)
                .bind(doc_id)
                .execute(pool)
                .await
                .map_err(RuntimeError::db)?;
            json!({
                "documentId": doc_id,
                "projectId": project_id,
                "title": title,
                "markdown": markdown,
                "revision": revision,
            })
        }
        "tasks.update" => {
            check_install_grant(pool, install_id, &["tasks.write"], "tasks.write").await?;
            let task_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let change = args
                .get(1)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            if has_document_access(pool, task_id, user_id, true)
                .await?
                .is_none()
            {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            if let Some(assignee) = change
                .get("assigneeId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                sqlx::query(
                    r#"UPDATE "Document" SET owner = $2, "updatedAt" = now()
                       WHERE id = $1 AND "fileType" = 'task'"#,
                )
                .bind(task_id)
                .bind(assignee)
                .execute(pool)
                .await
                .map_err(RuntimeError::db)?;
            }
            let mut snapshot = load_task_snapshot_json(pool, task_id, user_id).await?;
            if let Some(status) = change
                .get("status")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                && let Some(obj) = snapshot.as_object_mut()
            {
                obj.insert("status".to_owned(), Value::String(status.to_owned()));
            }
            snapshot
        }
        "memory.read" => {
            check_install_grant(pool, install_id, &["memory.read"], "memory.read").await?;
            let project_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let query_needle = args
                .get(1)
                .and_then(Value::as_str)
                .map(|q| q.trim().to_lowercase())
                .filter(|q| !q.is_empty());
            if !has_project_access(pool, project_id, user_id).await? {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            let prefix = format!("memory/{project_id}/");
            let rows = sqlx::query(
                "SELECT key, value, revision FROM extension_shared_data
                 WHERE profile_id = $1 AND package_id = $2 AND starts_with(key, $3)
                 ORDER BY key ASC LIMIT 200",
            )
            .bind(profile_id)
            .bind(package_id)
            .bind(&prefix)
            .fetch_all(pool)
            .await
            .map_err(RuntimeError::db)?;
            let mut entries = Vec::new();
            for row in rows {
                let full_key: String = row.try_get("key").map_err(RuntimeError::db)?;
                let val: Value = row.try_get("value").map_err(RuntimeError::db)?;
                let revision: i64 = row.try_get("revision").map_err(RuntimeError::db)?;
                let key = full_key.strip_prefix(&prefix).unwrap_or(&full_key);
                let content = val
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if let Some(ref needle) = query_needle
                    && !key.to_lowercase().contains(needle)
                    && !content.to_lowercase().contains(needle)
                {
                    continue;
                }
                entries.push(json!({
                    "entryId": format!("{project_id}:{key}"),
                    "projectId": project_id,
                    "key": key,
                    "content": content,
                    "revision": revision,
                }));
            }
            Value::Array(entries)
        }
        "memory.write" => {
            check_install_grant(pool, install_id, &["memory.write"], "memory.write").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let project_id = req
                .get("projectId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let key = req
                .get("key")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 128)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let content = req
                .get("content")
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            if content.len() > STORAGE_VALUE_MAX_BYTES {
                return Err(RuntimeError::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    "quota_exceeded",
                ));
            }
            if !has_project_access(pool, project_id, user_id).await? {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            let storage_key = format!("memory/{project_id}/{key}");
            let payload = json!({ "content": content });
            let revision = sqlx::query_scalar::<_, i64>(
                "INSERT INTO extension_shared_data (profile_id, package_id, key, value, revision, updated_at)
                 VALUES ($1, $2, $3, $4, 1, now())
                 ON CONFLICT (profile_id, package_id, key)
                 DO UPDATE SET value = EXCLUDED.value, revision = extension_shared_data.revision + 1, updated_at = now()
                 RETURNING revision",
            )
            .bind(profile_id)
            .bind(package_id)
            .bind(&storage_key)
            .bind(&payload)
            .fetch_one(pool)
            .await
            .map_err(RuntimeError::db)?;
            json!({
                "entryId": format!("{project_id}:{key}"),
                "projectId": project_id,
                "key": key,
                "content": content,
                "revision": revision,
            })
        }
        "runtimes.status" => {
            check_install_grant(pool, install_id, &["runtimes.read"], "runtimes.read").await?;
            let team_str = args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let team_id = Uuid::parse_str(team_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let in_team = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM team_user WHERE team_id = $1 AND user_id = $2)",
            )
            .bind(team_id)
            .bind(user_id)
            .fetch_one(pool)
            .await
            .map_err(RuntimeError::db)?;
            if !in_team {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            let rows = sqlx::query(
                "SELECT s.harness, COUNT(*)::bigint AS active_sessions
                 FROM agent_session s
                 JOIN team_user tu ON tu.user_id = s.owner_id AND tu.team_id = $1
                 WHERE s.is_archived = false AND s.for_warming = false
                 GROUP BY s.harness
                 ORDER BY s.harness ASC",
            )
            .bind(team_id)
            .fetch_all(pool)
            .await
            .map_err(RuntimeError::db)?;
            let views: Vec<Value> = rows
                .into_iter()
                .filter_map(|row| {
                    let harness: String = row.try_get("harness").ok()?;
                    if harness.is_empty() {
                        return None;
                    }
                    let count: i64 = row.try_get("active_sessions").unwrap_or(0);
                    Some(json!({
                        "harnessId": harness,
                        "label": harness,
                        "online": true,
                        "accepts": [],
                        "activeSessions": count,
                    }))
                })
                .collect();
            Value::Array(views)
        }
        "sessions.plan" => {
            check_install_grant(pool, install_id, &["sessions.read"], "sessions.read").await?;
            let sid_str = args
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            if !has_session_access(pool, sid, user_id).await? {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            let rows = sqlx::query(
                "SELECT direction, content FROM agent_session_log
                 WHERE agent_session_id = $1
                 ORDER BY created_at ASC, id ASC LIMIT 500",
            )
            .bind(sid)
            .fetch_all(pool)
            .await
            .map_err(RuntimeError::db)?;
            let mut turn: u64 = 0;
            let mut latest_entries: Vec<Value> = Vec::new();
            for row in rows {
                let direction: String = row.try_get("direction").unwrap_or_default();
                let content: Value = row.try_get("content").unwrap_or(Value::Null);
                let method = content.get("method").and_then(Value::as_str);
                if direction == "to_runtime" && method == Some("session/prompt") {
                    turn += 1;
                } else if direction == "to_server"
                    && method == Some("session/update")
                    && content
                        .pointer("/params/update/sessionUpdate")
                        .and_then(Value::as_str)
                        == Some("plan")
                    && let Some(items) = content
                        .pointer("/params/update/entries")
                        .and_then(Value::as_array)
                {
                    latest_entries = items
                        .iter()
                        .enumerate()
                        .map(|(idx, item)| {
                            let raw_title = item
                                .get("content")
                                .or_else(|| item.get("title"))
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            let status = item
                                .get("status")
                                .and_then(Value::as_str)
                                .unwrap_or("pending");
                            json!({
                                "key": format!("step-{}", idx + 1),
                                "title": scrub_text(raw_title),
                                "status": status,
                            })
                        })
                        .collect();
                }
            }
            json!({
                "sessionId": sid.to_string(),
                "turn": turn,
                "entries": latest_entries,
            })
        }
        "sessions.search" => {
            check_install_grant(pool, install_id, &["sessions.read"], "sessions.read").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let query = req
                .get("query")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or_default()
                .to_lowercase();
            let limit = req
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(20)
                .clamp(1, 50) as usize;
            if query.is_empty() {
                return Ok(Some(json!({
                    "hits": [],
                    "total": 0,
                    "suggestions": [],
                })));
            }
            let sessions = load_visible_sessions_json(pool, user_id, 50, None).await?;
            let mut hits = Vec::new();
            for session in sessions {
                if hits.len() >= limit {
                    break;
                }
                let sid_str = session["ref"]["id"].as_str().unwrap_or_default();
                let title = session["ref"]["title"].as_str().unwrap_or("Agent Session");
                if title.to_lowercase().contains(&query) {
                    hits.push(json!({
                        "sessionId": sid_str,
                        "title": title,
                        "turn": 0,
                        "snippet": scrub_text(title),
                    }));
                    continue;
                }
                if let Ok(sid) = Uuid::parse_str(sid_str)
                    && let Ok(journal) = load_projected_journal(pool, sid).await
                {
                    for entry in journal {
                        if let Some(ref text) = entry.text
                            && text.to_lowercase().contains(&query)
                        {
                            let snippet: String = text.chars().take(180).collect();
                            hits.push(json!({
                                "sessionId": sid_str,
                                "title": title,
                                "turn": entry.turn,
                                "snippet": snippet,
                            }));
                            break;
                        }
                    }
                }
            }
            let total = hits.len();
            json!({
                "hits": hits,
                "total": total,
                "suggestions": [],
            })
        }
        "sessions.rename" => {
            check_install_grant(pool, install_id, &["sessions.write"], "sessions.write").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid_str = req
                .get("sessionId")
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let title = req
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.len() <= 200)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let updated = sqlx::query(
                "UPDATE agent_session s
                 SET name = $2, modified_at = now()
                 WHERE s.id = $1
                   AND (
                       s.owner_id = $3
                       OR EXISTS (
                           SELECT 1 FROM entity_access ea
                           WHERE ea.entity_id = s.id AND ea.entity_type = 'agent_session'
                             AND ea.access_level IN ('edit', 'owner')
                             AND ea.source_id = $3
                       )
                   )",
            )
            .bind(sid)
            .bind(title)
            .bind(user_id)
            .execute(pool)
            .await
            .map_err(RuntimeError::db)?;
            if updated.rows_affected() == 0 {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            Value::Null
        }
        "sessions.share" => {
            check_install_grant(pool, install_id, &["sessions.share"], "sessions.share").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid_str = req
                .get("sessionId")
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let grantee = req
                .get("granteeUserId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let mode = req
                .get("mode")
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let access_level = match mode {
                "read_only" => "view",
                "fork" => "comment",
                "write" => "edit",
                _ => return Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input")),
            };
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let owns = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM agent_session WHERE id = $1 AND owner_id = $2)",
            )
            .bind(sid)
            .bind(user_id)
            .fetch_one(pool)
            .await
            .map_err(RuntimeError::db)?;
            if !owns {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            sqlx::query(
                r#"INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
                   VALUES ($1, 'agent_session', $2, 'user'::entity_access_source_type, $3::"AccessLevel")
                   ON CONFLICT (entity_id, entity_type, source_id, source_type) WHERE granted_from_project_id IS NULL
                   DO UPDATE SET access_level = EXCLUDED.access_level, updated_at = now()"#,
            )
            .bind(sid)
            .bind(grantee)
            .bind(access_level)
            .execute(pool)
            .await
            .map_err(RuntimeError::db)?;
            json!({
                "sessionId": sid.to_string(),
                "granteeUserId": grantee,
                "mode": mode,
            })
        }
        "sessions.revokeShare" => {
            check_install_grant(pool, install_id, &["sessions.share"], "sessions.share").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid_str = req
                .get("sessionId")
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let grantee = req
                .get("granteeUserId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let sid = Uuid::parse_str(sid_str)
                .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
            let owns = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM agent_session WHERE id = $1 AND owner_id = $2)",
            )
            .bind(sid)
            .bind(user_id)
            .fetch_one(pool)
            .await
            .map_err(RuntimeError::db)?;
            if !owns {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            let removed = sqlx::query(
                "DELETE FROM entity_access
                 WHERE entity_id = $1 AND entity_type = 'agent_session'
                   AND source_id = $2 AND source_type = 'user'::entity_access_source_type
                   AND granted_from_project_id IS NULL",
            )
            .bind(sid)
            .bind(grantee)
            .execute(pool)
            .await
            .map_err(RuntimeError::db)?;
            let _ = BTreeMap::<String, String>::new();
            Value::Bool(removed.rows_affected() > 0)
        }
        _ => return Ok(None),
    };
    Ok(Some(value))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn live_server_tools_exist_in_server_entries() {
        for &(package_id, _contribution_id, handler_name) in LIVE_SERVER_TOOLS {
            let entry = extension_packages::find_server_entry(package_id)
                .unwrap_or_else(|| panic!("{package_id} missing from SERVER_ENTRIES"));
            assert!(
                entry.handlers.contains(&handler_name),
                "{package_id} missing handler {handler_name} in SERVER_ENTRIES"
            );
        }
    }
}
