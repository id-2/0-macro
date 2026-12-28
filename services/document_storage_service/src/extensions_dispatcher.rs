//! Server-side `ToolDispatcher` wiring over `extension_packages::SERVER_ENTRIES`
//! and extended `HostData` broker `/calls` handlers over Postgres.
//!
//! Uses runtime `sqlx::query` / `sqlx::query_scalar` bindings exclusively so
//! offline builds (`SQLX_OFFLINE=true`) stay self-contained.

use std::sync::Arc;

use axum::http::StatusCode;
use chrono::Utc;
use entity_access_core::models::{EditAccessLevel, EntityType, ViewAccessLevel};
use entity_access_core::ports::EntityAccessService;
use extension_packages::activity_board::{
    ActivityBoard, BoardColumn, BoardEngine, ExecutorHealth, SessionActivity,
};
use extension_packages::agent_session_inspector::{
    AgentSessionInspector, Host as InspectorHost, PackageError as InspectorError,
    RawEvent as InspectorRawEvent, SessionSnapshot as InspectorSessionSnapshot,
    ToolCall as InspectorToolCall,
};
use extension_packages::agent_traces::{AgentTraces, ToolCall as TracesToolCall, scrub_text};
use extension_packages::open_design;
use extension_packages::russian_glossary::{LocalGlossaryStore, RussianGlossary, SourceKind};
use extensions::compose::dispatch::{HandlerCall, PackageToolHandler, ToolDispatcher};
use extensions::compose::{BuiltinCatalog, Platform};
use extensions::domain::authority::capability::Capability;
use extensions::domain::models::ErrorCode;
use extensions::inbound::agent_tools::ports::PackageToolResult;
use model_owner::Owner;
use rox_db_client::document::ConditionalSave;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use s3_key::build_cloud_storage_bucket_document_key;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::extensions_host_calls::{HostCallBackends, ModelSession, parse_task_status};
use crate::extensions_journal::{
    JournalPage, find_in_journal, load_projected_journal, load_session_plan,
};
use crate::extensions_runtime::{
    PROJECT_MEMORY_PREFIX, PgActivityBoardHost, PgTracesHost, RuntimeError,
    STORAGE_VALUE_MAX_BYTES, authorize_call, authorized_sessions, check_install_grant,
    compute_and_store_work_cost_report, has_session_access, load_session_snapshot_json,
    load_task_snapshot_json, load_visible_sessions_json, resolve_session_target,
};
use crate::service::s3::S3;

fn map_error_code(raw: &str) -> ErrorCode {
    ErrorCode::parse(raw).unwrap_or(ErrorCode::InvalidInput)
}

fn tool_result(summary: impl Into<String>, value: Value) -> PackageToolResult {
    PackageToolResult {
        text: summary.into(),
        data: Some(value),
    }
}

/// What the session tools read with. The tool gate only knows that the package holds some live
/// `sessions.read` grant, so each session a tool reads gets its own broker decision here.
#[derive(Clone)]
pub(crate) struct ToolAccess {
    pub(crate) pool: PgPool,
    pub(crate) platform: Arc<Platform>,
}

impl ToolAccess {
    pub(crate) async fn require_session(
        &self,
        profile_id: Uuid,
        user_id: &str,
        package_id: &str,
        session_id: Uuid,
    ) -> Result<(), RuntimeError> {
        if !has_session_access(&self.pool, session_id, user_id).await? {
            return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
        }
        let target = resolve_session_target(&self.pool, profile_id, session_id).await?;
        authorize_call(
            &self.platform,
            user_id,
            package_id,
            Capability::SessionsRead,
            &target,
        )
        .await?;
        Ok(())
    }
}

struct WorkCostToolHandler {
    access: ToolAccess,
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
        self.access
            .require_session(call.profile_id, call.user_id.as_ref(), "rox.work-cost", sid)
            .await
            .map_err(|err| map_error_code(err.code))?;
        let (report, _) = compute_and_store_work_cost_report(
            &self.access.pool,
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
    access: ToolAccess,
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
        self.access
            .require_session(
                call.profile_id,
                call.user_id.as_ref(),
                extension_packages::agent_traces::PACKAGE_ID,
                sid,
            )
            .await
            .map_err(|err| map_error_code(err.code))?;
        let host = PgTracesHost {
            pool: self.access.pool.clone(),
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
    access: ToolAccess,
}

#[async_trait::async_trait]
impl PackageToolHandler for ActivityBoardToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let user_id = call.user_id.as_ref();
        let visible = load_visible_sessions_json(&self.access.pool, user_id, 50, None)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        let sessions = authorized_sessions(
            &self.access.platform,
            &self.access.pool,
            call.profile_id,
            user_id,
            extension_packages::activity_board::PACKAGE_ID,
            visible,
        )
        .await
        .map_err(|err| map_error_code(err.code))?;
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
            .get("originalText")
            .or_else(|| call.input.get("text"))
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
    access: ToolAccess,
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
        .execute(&self.access.pool)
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
        .fetch_all(&self.access.pool)
        .await
        .map_err(|_| InspectorError::new("host_unavailable", "db"))
    }

    async fn session_get(
        &self,
        session_id: &str,
    ) -> Result<InspectorSessionSnapshot, InspectorError> {
        let sid = Uuid::parse_str(session_id)
            .map_err(|_| InspectorError::new("not_found", "invalid session id"))?;
        self.access
            .require_session(
                self.profile_id,
                &self.user_id,
                extension_packages::agent_session_inspector::PACKAGE_ID,
                sid,
            )
            .await
            .map_err(|err| InspectorError::new(err.code, "session not accessible"))?;
        let val = load_session_snapshot_json(&self.access.pool, sid)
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
        let entries = load_projected_journal(&self.access.pool, sid, JournalPage::default())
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
    access: ToolAccess,
}

#[async_trait::async_trait]
impl PackageToolHandler for SessionInspectorToolHandler {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let host = PgInspectorHost {
            access: self.access.clone(),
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
    (
        open_design::PACKAGE_ID,
        open_design::TOOL_CHOOSE_TEMPLATE,
        open_design::HANDLER_CHOOSE_TEMPLATE,
    ),
    (
        open_design::PACKAGE_ID,
        open_design::TOOL_CREATE_DECK,
        open_design::HANDLER_CREATE_DECK,
    ),
    (
        open_design::PACKAGE_ID,
        open_design::TOOL_READ_DECK,
        open_design::HANDLER_READ_DECK,
    ),
    (
        open_design::PACKAGE_ID,
        open_design::TOOL_EDIT_DECK,
        open_design::HANDLER_EDIT_DECK,
    ),
];

type ToolHandlerFactory = fn(&ToolAccess) -> Arc<dyn PackageToolHandler>;

struct ToolHandlerRegistration {
    package_id: &'static str,
    contribution_id: &'static str,
    handler_name: &'static str,
    build: ToolHandlerFactory,
}

const TOOL_HANDLER_REGISTRY: &[ToolHandlerRegistration] = &[
    ToolHandlerRegistration {
        package_id: "rox.work-cost",
        contribution_id: "cost-status",
        handler_name: "toolCostStatus",
        build: |access| {
            Arc::new(WorkCostToolHandler {
                access: access.clone(),
            })
        },
    },
    ToolHandlerRegistration {
        package_id: "rox.agent-traces",
        contribution_id: "agent-traces",
        handler_name: "toolAgentTraces",
        build: |access| {
            Arc::new(AgentTracesToolHandler {
                access: access.clone(),
            })
        },
    },
    ToolHandlerRegistration {
        package_id: "rox.activity-board",
        contribution_id: "activity-board-show",
        handler_name: "toolActivityBoardShow",
        build: |access| {
            Arc::new(ActivityBoardToolHandler {
                access: access.clone(),
            })
        },
    },
    ToolHandlerRegistration {
        package_id: "rox.russian-glossary",
        contribution_id: "glossary-lookup",
        handler_name: "toolGlossaryLookup",
        build: |access| {
            Arc::new(RussianGlossaryToolHandler {
                pool: access.pool.clone(),
            })
        },
    },
    ToolHandlerRegistration {
        package_id: "rox.agent-session-inspector",
        contribution_id: "inspect-session",
        handler_name: "toolInspectSession",
        build: |access| {
            Arc::new(SessionInspectorToolHandler {
                access: access.clone(),
            })
        },
    },
    ToolHandlerRegistration {
        package_id: open_design::PACKAGE_ID,
        contribution_id: open_design::TOOL_CHOOSE_TEMPLATE,
        handler_name: open_design::HANDLER_CHOOSE_TEMPLATE,
        build: |_access| Arc::new(OpenDesignTool::ChooseTemplate),
    },
    ToolHandlerRegistration {
        package_id: open_design::PACKAGE_ID,
        contribution_id: open_design::TOOL_CREATE_DECK,
        handler_name: open_design::HANDLER_CREATE_DECK,
        build: |_access| Arc::new(OpenDesignTool::CreateDeck),
    },
];

/// Attachment outcome for one entry in `LIVE_SERVER_TOOLS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolAttachEntry {
    /// Extension package ID.
    pub package_id: &'static str,
    /// Manifest `agentTool` contribution ID.
    pub contribution_id: &'static str,
    /// Whether the tool was present in `SERVER_ENTRIES` and attached to the dispatcher.
    pub attached: bool,
}

/// Summary of attaching `LIVE_SERVER_TOOLS` to a `ToolDispatcher`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolAttachReport {
    /// Per-tool attachment outcomes in `LIVE_SERVER_TOOLS` order.
    pub entries: Vec<ToolAttachEntry>,
}

impl ToolAttachReport {
    /// Number of live server tools that attached successfully.
    #[must_use]
    pub fn attached_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.attached).count()
    }

    /// `(package_id, contribution_id)` pairs that failed to attach.
    #[must_use]
    pub fn missing(&self) -> Vec<(&'static str, &'static str)> {
        self.entries
            .iter()
            .filter(|entry| !entry.attached)
            .map(|entry| (entry.package_id, entry.contribution_id))
            .collect()
    }
}

fn is_deck_file_tool(package_id: &str, contribution_id: &str) -> bool {
    package_id == open_design::PACKAGE_ID
        && matches!(
            contribution_id,
            open_design::TOOL_READ_DECK | open_design::TOOL_EDIT_DECK
        )
}

fn find_tool_handler_factory(
    package_id: &str,
    contribution_id: &str,
    handler_name: &str,
) -> Option<ToolHandlerFactory> {
    TOOL_HANDLER_REGISTRY
        .iter()
        .find(|spec| {
            spec.package_id == package_id
                && spec.contribution_id == contribution_id
                && spec.handler_name == handler_name
        })
        .map(|spec| spec.build)
}

fn build_allowed_tools(include_deck_files: bool) -> Vec<String> {
    let mut allowed = Vec::new();
    for &(package_id, contribution_id, handler_name) in LIVE_SERVER_TOOLS {
        let in_server_entries = extension_packages::find_server_entry(package_id)
            .is_some_and(|server_entry| server_entry.handlers.contains(&handler_name));
        let available = find_tool_handler_factory(package_id, contribution_id, handler_name)
            .is_some()
            || (include_deck_files && is_deck_file_tool(package_id, contribution_id));
        if in_server_entries && available {
            allowed.push(format!("{package_id}/{contribution_id}"));
        }
    }
    allowed
}

/// Build the `ToolDispatcher` and return a per-tool attachment report for pool/pure `LIVE_SERVER_TOOLS`.
pub(crate) fn build_tool_dispatcher_with_report(
    access: &ToolAccess,
    catalog: &BuiltinCatalog,
) -> (Arc<ToolDispatcher>, ToolAttachReport) {
    let entries = catalog.current_tool_entries();
    let allowed = build_allowed_tools(false);

    let mut dispatcher = ToolDispatcher::new(entries, allowed);
    let mut report = ToolAttachReport {
        entries: Vec::with_capacity(TOOL_HANDLER_REGISTRY.len()),
    };
    for &(package_id, contribution_id, handler_name) in LIVE_SERVER_TOOLS {
        if is_deck_file_tool(package_id, contribution_id) {
            continue;
        }
        let in_server_entries = extension_packages::find_server_entry(package_id)
            .is_some_and(|server_entry| server_entry.handlers.contains(&handler_name));
        let factory = find_tool_handler_factory(package_id, contribution_id, handler_name);
        let attached = match (in_server_entries, factory) {
            (true, Some(build)) => dispatcher.attach(package_id, contribution_id, build(access)),
            _ => false,
        };
        if !attached {
            tracing::warn!(
                package_id,
                contribution_id,
                handler_name,
                in_server_entries,
                has_factory = factory.is_some(),
                "live server tool failed to attach"
            );
        }
        report.entries.push(ToolAttachEntry {
            package_id,
            contribution_id,
            attached,
        });
    }
    (Arc::new(dispatcher), report)
}

/// Build the `ToolDispatcher` from the verified catalog and `extension_packages::SERVER_ENTRIES`.
pub(crate) fn build_tool_dispatcher<E>(
    tool_access: ToolAccess,
    s3: Arc<S3>,
    access: Arc<E>,
) -> Arc<ToolDispatcher>
where
    E: EntityAccessService + Send + Sync + 'static,
{
    let entries = tool_access.platform.catalog().current_tool_entries();
    let allowed = build_allowed_tools(true);
    let mut dispatcher = ToolDispatcher::new(entries, allowed);
    for spec in TOOL_HANDLER_REGISTRY {
        let in_server_entries = extension_packages::find_server_entry(spec.package_id)
            .is_some_and(|server_entry| server_entry.handlers.contains(&spec.handler_name));
        if in_server_entries {
            dispatcher.attach(
                spec.package_id,
                spec.contribution_id,
                (spec.build)(&tool_access),
            );
        }
    }
    let deck_files = DeckFiles {
        db: tool_access.pool,
        s3,
        access,
    };
    dispatcher.attach(
        open_design::PACKAGE_ID,
        open_design::TOOL_READ_DECK,
        Arc::new(DeckTool {
            files: deck_files.clone(),
            edit: false,
        }),
    );
    dispatcher.attach(
        open_design::PACKAGE_ID,
        open_design::TOOL_EDIT_DECK,
        Arc::new(DeckTool {
            files: deck_files,
            edit: true,
        }),
    );
    Arc::new(dispatcher)
}

/// The stored file of an Open Design deck, read and saved as the person, the
/// way `PUT /documents/{id}/file` saves it: a new version only on top of the
/// version that was read.
struct DeckFiles<E> {
    db: PgPool,
    s3: Arc<S3>,
    access: Arc<E>,
}

impl<E> Clone for DeckFiles<E> {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
            s3: self.s3.clone(),
            access: self.access.clone(),
        }
    }
}

/// The latest version of a deck document.
struct DeckFile {
    version: i64,
    html: String,
}

fn deck_tool_error(message: impl Into<String>) -> PackageToolResult {
    PackageToolResult {
        text: message.into(),
        data: None,
    }
}

impl<E: EntityAccessService + Send + Sync + 'static> DeckFiles<E> {
    /// The deck's latest version, when the person may view (or with `edit`,
    /// edit) it and it is an Open Design deck. Any other document is
    /// `not_found`, so a call learns nothing about it.
    async fn read(
        &self,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
        edit: bool,
    ) -> Result<DeckFile, ErrorCode> {
        let access = if edit {
            self.access
                .generate_entity_access_receipt::<EditAccessLevel>(
                    &user.0,
                    None,
                    document_id,
                    EntityType::Document,
                )
                .await
                .map(drop)
        } else {
            self.access
                .generate_entity_access_receipt::<ViewAccessLevel>(
                    &user.0,
                    None,
                    document_id,
                    EntityType::Document,
                )
                .await
                .map(drop)
        };
        access.map_err(|_| ErrorCode::NotFound)?;
        let row = sqlx::query(
            r#"SELECT d.owner, (
                   SELECT i.id FROM "DocumentInstance" i
                   WHERE i."documentId" = d.id
                   ORDER BY i."createdAt" DESC, i.id DESC LIMIT 1
               ) AS version
               FROM "Document" d
               WHERE d.id = $1 AND d."deletedAt" IS NULL AND d."fileType" = $2"#,
        )
        .bind(document_id)
        .bind(open_design::DECK_FILE_TYPE)
        .fetch_optional(&self.db)
        .await
        .map_err(|_| ErrorCode::HostUnavailable)?
        .ok_or(ErrorCode::NotFound)?;
        let owner: String = row
            .try_get("owner")
            .map_err(|_| ErrorCode::HostUnavailable)?;
        let owner = Owner::from_principal_str(&owner).map_err(|_| ErrorCode::HostUnavailable)?;
        let version: i64 = row
            .try_get::<Option<i64>, _>("version")
            .map_err(|_| ErrorCode::HostUnavailable)?
            .ok_or(ErrorCode::NotFound)?;
        let key = build_cloud_storage_bucket_document_key(&owner, document_id, version);
        let bytes = self
            .s3
            .get_document(&key)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        // The text map holds a range per byte of text; a deck is far smaller.
        if bytes.len() > open_design::MAX_DECK_BYTES {
            return Err(ErrorCode::InvalidInput);
        }
        let html = String::from_utf8(bytes).map_err(|_| ErrorCode::InvalidInput)?;
        Ok(DeckFile { version, html })
    }

    /// Stores `html` as the version after `expected`, or `Err(latest)` when
    /// the deck was saved in between.
    async fn save(
        &self,
        document_id: &str,
        expected: i64,
        html: String,
    ) -> Result<Result<i64, i64>, ErrorCode> {
        let saved =
            rox_db_client::document::save_document_if_latest(&self.db, document_id, expected)
                .await
                .map_err(|_| ErrorCode::HostUnavailable)?;
        let (version, owner) = match saved {
            ConditionalSave::Saved {
                document_version_id,
                owner,
            } => (document_version_id, owner),
            ConditionalSave::Conflict { latest } => return Ok(Err(latest)),
        };
        let key = build_cloud_storage_bucket_document_key(&owner, document_id, version);
        if let Err(error) = self.s3.upload_document(&key, html.into_bytes()).await {
            tracing::error!(error = ?error, "unable to upload the edited deck");
            // Never leave a version that has no file behind.
            if let Err(error) = rox_db_client::document::delete_document_version(
                &self.db,
                document_id,
                version,
                open_design::DECK_FILE_TYPE,
            )
            .await
            {
                tracing::error!(error = ?error, "unable to delete the deck version without a file");
            }
            return Err(ErrorCode::HostUnavailable);
        }
        Ok(Ok(version))
    }
}

/// `read-deck` and `edit-deck` of `rox.open-design`.
struct DeckTool<E> {
    files: DeckFiles<E>,
    edit: bool,
}

#[async_trait::async_trait]
impl<E: EntityAccessService + Send + Sync + 'static> PackageToolHandler for DeckTool<E> {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let document_id =
            open_design::deck_document_id(call.input).map_err(|_| ErrorCode::InvalidInput)?;
        if !self.edit {
            let deck = self.files.read(call.user_id, &document_id, false).await?;
            let output = open_design::read_deck_output(&document_id, deck.version, &deck.html);
            return Ok(tool_result(output.text, output.data));
        }
        let expected =
            open_design::deck_version(call.input).map_err(|_| ErrorCode::InvalidInput)?;
        let replacements =
            open_design::deck_replacements(call.input).map_err(|_| ErrorCode::InvalidInput)?;
        let deck = self.files.read(call.user_id, &document_id, true).await?;
        if deck.version != expected {
            return Ok(deck_tool_error(format!(
                "The deck is at version {}, not {expected}; nothing was saved. Call read-deck and repeat the change.",
                deck.version
            )));
        }
        let html = match open_design::replace_text(&deck.html, &replacements) {
            Ok(html) => html,
            // The model fixes its quote; nothing was saved.
            Err(error) => return Ok(deck_tool_error(open_design::edit_error_text(&error))),
        };
        // A timed-out call must not stop between recording the version and
        // uploading its file (or removing the version again).
        let files = self.files.clone();
        let id = document_id.clone();
        let saved = tokio::spawn(async move { files.save(&id, expected, html).await })
            .await
            .map_err(|_| ErrorCode::HostUnavailable)??;
        match saved {
            Ok(version) => {
                let output =
                    open_design::edit_deck_output(&document_id, version, replacements.len());
                Ok(tool_result(output.text, output.data))
            }
            Err(latest) => Ok(deck_tool_error(format!(
                "The deck was saved as version {latest} while this change was made; nothing was saved. Call read-deck and repeat the change."
            ))),
        }
    }
}

/// The pure `rox.open-design` tools: no host data in or out.
#[derive(Clone, Copy)]
enum OpenDesignTool {
    ChooseTemplate,
    CreateDeck,
}

impl OpenDesignTool {
    fn id(self) -> &'static str {
        match self {
            Self::ChooseTemplate => open_design::TOOL_CHOOSE_TEMPLATE,
            Self::CreateDeck => open_design::TOOL_CREATE_DECK,
        }
    }
}

#[async_trait::async_trait]
impl PackageToolHandler for OpenDesignTool {
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        let output = match self {
            Self::ChooseTemplate => open_design::choose_template(call.input),
            Self::CreateDeck => open_design::create_deck(call.input),
        }
        .map_err(|_| ErrorCode::InvalidInput)?;
        Ok(tool_result(output.text, output.data))
    }
}

fn caller(user_id: &str) -> Result<RoxUserIdStr<'static>, RuntimeError> {
    RoxUserIdStr::parse_from_str(user_id)
        .map(CowLike::into_owned)
        .map_err(|_| RuntimeError::new(StatusCode::FORBIDDEN, "forbidden"))
}

/// The stored form of a `messages.post` idempotency key. A team install serves several people
/// who can send the same key, so the person is part of it; a digest keeps the address out.
fn message_post_key(user_id: &str, key: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(user_id.as_bytes());
    digest.update([0]);
    digest.update(key.as_bytes());
    hex::encode(digest.finalize())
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

/// Extended `HostData` methods: `documents.*`, `tasks.update`, `messages.post` and
/// `model.complete` through the app's own services, and `memory.*`, `runtimes.status`,
/// `sessions.plan`, `sessions.search`, `sessions.rename`, `sessions.share`,
/// `sessions.revokeShare` over Postgres.
pub(crate) async fn handle_extended_broker_call(
    pool: &PgPool,
    backends: &HostCallBackends,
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
            backends
                .workspace
                .read_document(&caller(user_id)?, doc_id)
                .await?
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
            let expected_revision = req
                .get("expectedRevision")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            backends
                .workspace
                .write_document(&caller(user_id)?, doc_id, expected_revision, markdown)
                .await?
        }
        "tasks.update" => {
            check_install_grant(pool, install_id, &["tasks.write"], "tasks.write").await?;
            let task_id = args
                .first()
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let raw_status = args
                .get(1)
                .and_then(|change| change.get("status"))
                .and_then(Value::as_str)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let status = parse_task_status(raw_status)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            backends
                .workspace
                .set_task_status(&caller(user_id)?, task_id, status)
                .await?;
            let mut snapshot = load_task_snapshot_json(pool, task_id, user_id).await?;
            if let Some(obj) = snapshot.as_object_mut() {
                obj.insert("status".to_owned(), Value::String(raw_status.to_owned()));
            }
            snapshot
        }
        "messages.post" => {
            check_install_grant(pool, install_id, &["messages.write"], "messages.write").await?;
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let channel_id = req
                .get("discussionId")
                .and_then(Value::as_str)
                .and_then(|raw| Uuid::parse_str(raw).ok())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let markdown = req
                .get("markdown")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let key = req
                .get("idempotencyKey")
                .and_then(Value::as_str)
                .filter(|s| (1..=256).contains(&s.len()) && !s.chars().any(char::is_control))
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let key = message_post_key(user_id, key);
            // Reserve the key first: a repeated call returns the first post's id
            // instead of posting again.
            let message_id = Uuid::now_v7();
            let reserved = sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO extension_message_posts (install_id, idempotency_key, message_id)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (install_id, idempotency_key) DO NOTHING
                 RETURNING message_id",
            )
            .bind(install_id)
            .bind(&key)
            .bind(message_id)
            .fetch_optional(pool)
            .await
            .map_err(RuntimeError::db)?;
            if reserved.is_none() {
                let existing = sqlx::query_scalar::<_, Uuid>(
                    "SELECT message_id FROM extension_message_posts
                     WHERE install_id = $1 AND idempotency_key = $2",
                )
                .bind(install_id)
                .bind(&key)
                .fetch_one(pool)
                .await
                .map_err(RuntimeError::db)?;
                return Ok(Some(json!({ "messageId": existing.to_string() })));
            }
            if let Err(error) = backends
                .workspace
                .post_message(
                    &caller(user_id)?,
                    channel_id,
                    message_id,
                    markdown.to_owned(),
                )
                .await
            {
                sqlx::query(
                    "DELETE FROM extension_message_posts
                     WHERE install_id = $1 AND idempotency_key = $2 AND message_id = $3",
                )
                .bind(install_id)
                .bind(&key)
                .bind(message_id)
                .execute(pool)
                .await
                .map_err(RuntimeError::db)?;
                return Err(error);
            }
            json!({ "messageId": message_id.to_string() })
        }
        "model.complete" => {
            let req = args
                .first()
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let session_id = req
                .get("sessionId")
                .and_then(Value::as_str)
                .and_then(|raw| Uuid::parse_str(raw).ok())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let prompt = req
                .get("prompt")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let max_response_bytes = req
                .get("maxResponseBytes")
                .and_then(Value::as_u64)
                .and_then(|bytes| usize::try_from(bytes).ok());
            if !has_session_access(pool, session_id, user_id).await? {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            }
            let target = resolve_session_target(pool, profile_id, session_id).await?;
            let text = backends
                .complete_model(
                    pool,
                    caller(user_id)?,
                    package_id,
                    ModelSession::new(session_id, &target),
                    prompt.to_owned(),
                    max_response_bytes,
                )
                .await?;
            json!({ "text": text })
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
            let prefix = format!("{PROJECT_MEMORY_PREFIX}{project_id}/");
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
            let storage_key = format!("{PROJECT_MEMORY_PREFIX}{project_id}/{key}");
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
            load_session_plan(pool, sid).await?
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
            let sessions = authorized_sessions(
                &backends.platform,
                pool,
                profile_id,
                user_id,
                package_id,
                load_visible_sessions_json(pool, user_id, 50, None).await?,
            )
            .await?;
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
                    && let Some(entry) = find_in_journal(pool, sid, &query).await?
                {
                    let snippet: String =
                        entry.text.unwrap_or_default().chars().take(180).collect();
                    hits.push(json!({
                        "sessionId": sid_str,
                        "title": title,
                        "turn": entry.turn,
                        "snippet": snippet,
                    }));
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
