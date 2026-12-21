//! Private, run-scoped workspace creation. A durable reservation precedes
//! domain operations that use their own transactions; no retry adopts an ID
//! from the request or a matching title from the user's workspace.

use anyhow::Context as _;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::StatusCode,
    routing::post,
};
use databases_core::{
    models::{CreateDatabase, DatabaseId},
    ports::DatabasesProjectService,
};
use documents_core::{
    content::{DocumentContent, DocumentContentLocation},
    create::{MarkdownSubtype, NewDocumentMetadata, NewMarkdownTextDocument},
    models::DocumentError,
};
use model_owner::CreationPrincipal;
use permissions_types::share_permission::LinkShareState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use std::collections::HashSet;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    agent_onboarding::{AgentOnboardingFailure, AgentUser, agent_owner, enforce_rate_limit},
    context::ApiContext,
};

const MAX_ITEMS: usize = 12;
const MAX_MARKDOWN: usize = 32 * 1024;
const MAX_CONFIG: usize = 32 * 1024;

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterOverview {
    title: String,
    markdown: String,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterTask {
    key: String,
    title: String,
    #[serde(default)]
    markdown: String,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterTable {
    key: String,
    name: String,
    first_table: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarterView {
    key: String,
    name: String,
    #[schema(value_type = Object)]
    config: Value,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyAgentOnboardingWorkspaceRequest {
    run_id: Uuid,
    overview: Option<StarterOverview>,
    #[serde(default)]
    tasks: Vec<StarterTask>,
    #[serde(default)]
    tables: Vec<StarterTable>,
    #[serde(default)]
    views: Vec<StarterView>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum WorkspaceStatus {
    Created,
    Unchanged,
    Updated,
    Preserved,
}

#[derive(Debug, Serialize, ToSchema)]
struct WorkspaceItemResult {
    kind: &'static str,
    key: String,
    id: Uuid,
    status: WorkspaceStatus,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApplyAgentOnboardingWorkspaceResponse {
    items: Vec<WorkspaceItemResult>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Item {
    Overview(StarterOverview),
    Task(StarterTask),
    Table(StarterTable),
    View(StarterView),
}

impl Item {
    fn kind(&self) -> &'static str {
        match self {
            Self::Overview(_) => "overview",
            Self::Task(_) => "task",
            Self::Table(_) => "table",
            Self::View(_) => "view",
        }
    }
    fn key(&self) -> &str {
        match self {
            Self::Overview(_) => "overview",
            Self::Task(item) => &item.key,
            Self::Table(item) => &item.key,
            Self::View(item) => &item.key,
        }
    }
    fn content(&self) -> Uuid {
        // A comparison fingerprint only; the journal does not retain user Markdown.
        Uuid::new_v5(
            &Uuid::NAMESPACE_OID,
            &serde_json::to_vec(self).expect("workspace item serializes"),
        )
    }
    fn valid(&self) -> bool {
        let title = |value: &str| {
            !value.trim().is_empty() && value.chars().count() <= 120 && !value.contains('\0')
        };
        let markdown = |value: &str| value.len() <= MAX_MARKDOWN && !value.contains('\0');
        let key = self.key();
        if key.is_empty()
            || key.len() > 64
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return false;
        }
        match self {
            Self::Overview(item) => title(&item.title) && markdown(&item.markdown),
            Self::Task(item) => title(&item.title) && markdown(&item.markdown),
            Self::Table(item) => title(&item.name) && item.first_table.as_deref().is_none_or(title),
            Self::View(item) => title(&item.name) && valid_view_config(&item.config),
        }
    }
}

fn valid_view_config(config: &Value) -> bool {
    config.get("version").and_then(Value::as_u64) == Some(1)
        && serde_json::to_vec(config).is_ok_and(|bytes| bytes.len() <= MAX_CONFIG)
        && match config.get("kind").and_then(Value::as_str) {
            Some("tasks" | "email") => config.get("filters").is_some_and(Value::is_object),
            Some("projects") => {
                matches!(
                    config.get("scope").and_then(Value::as_str),
                    Some("all" | "assigned-to-me" | "created-by-me")
                ) && config.get("settings").is_some_and(Value::is_object)
            }
            _ => false,
        }
}

impl ApplyAgentOnboardingWorkspaceRequest {
    fn into_items(self) -> Result<Vec<Item>, AgentOnboardingFailure> {
        let items: Vec<_> = self
            .overview
            .into_iter()
            .map(Item::Overview)
            .chain(self.tasks.into_iter().map(Item::Task))
            .chain(self.tables.into_iter().map(Item::Table))
            .chain(self.views.into_iter().map(Item::View))
            .collect();
        let mut keys = HashSet::new();
        if items.is_empty()
            || items.len() > MAX_ITEMS
            || items
                .iter()
                .any(|item| !item.valid() || !keys.insert((item.kind(), item.key())))
        {
            return Err(AgentOnboardingFailure::new(
                StatusCode::BAD_REQUEST,
                "invalid_workspace_items",
                "Provide one to twelve valid starter items with unique keys per item kind",
            ));
        }
        Ok(items)
    }
}

pub(super) fn router() -> Router<ApiContext> {
    Router::new()
        .route(
            "/onboarding/agent/workspace",
            post(apply_agent_onboarding_workspace),
        )
        .layer(DefaultBodyLimit::max(256 * 1024))
}

fn internal(_: impl std::fmt::Debug) -> AgentOnboardingFailure {
    // Domain errors can contain user titles, so don't expose details to callers.
    tracing::warn!("starter workspace write failed");
    AgentOnboardingFailure::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "workspace_unavailable",
        "Workspace setup could not be saved; retry the same request",
    )
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    id: Uuid,
    phase: JournalPhase,
    fingerprint: Uuid,
    baseline: Option<Value>,
    sync_version: Option<String>,
    #[serde(default)]
    fence_until: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    sync_changed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replacement: Option<Box<Journal>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum JournalPhase {
    Reserved,
    Ready,
}

impl Journal {
    fn reserved(fingerprint: Uuid) -> Self {
        Self {
            id: Uuid::now_v7(),
            phase: JournalPhase::Reserved,
            fingerprint,
            baseline: None,
            sync_version: None,
            fence_until: None,
            sync_changed: false,
            replacement: None,
        }
    }
}

type Tx<'a> = Transaction<'a, Postgres>;

async fn save_journal(
    tx: &mut Tx<'_>,
    run: Uuid,
    kind: &str,
    key: &str,
    journal: &Journal,
) -> anyhow::Result<()> {
    sqlx::query("UPDATE byo_onboarding_item SET details = $4 WHERE run_id = $1 AND kind = $2 AND item_key = $3")
        .bind(run).bind(kind).bind(key).bind(sqlx::types::Json(journal)).execute(&mut **tx).await?;
    Ok(())
}

async fn mark_activity(tx: &mut Tx<'_>, run: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE byo_onboarding_run SET updated_at = clock_timestamp() WHERE id = $1")
        .bind(run)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[utoipa::path(post, path = "/onboarding/agent/workspace", tag = "agent-onboarding", operation_id = "apply_agent_onboarding_workspace", request_body = ApplyAgentOnboardingWorkspaceRequest,
    responses((status = 200, body = ApplyAgentOnboardingWorkspaceResponse), (status = 400), (status = 401), (status = 404),
              (status = 409), (status = 413), (status = 429), (status = 503)))]
pub(super) async fn apply_agent_onboarding_workspace(
    State(state): State<ApiContext>,
    user: AgentUser,
    body: Result<Json<ApplyAgentOnboardingWorkspaceRequest>, JsonRejection>,
) -> Result<Json<ApplyAgentOnboardingWorkspaceResponse>, AgentOnboardingFailure> {
    let owner = agent_owner(&user.authorization)?;
    enforce_rate_limit(&state, owner, "byo-workspace-write", 30).await?;
    let Json(body) = body.map_err(|error| {
        let status = if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            StatusCode::PAYLOAD_TOO_LARGE
        } else {
            StatusCode::BAD_REQUEST
        };
        AgentOnboardingFailure::new(
            status,
            "invalid_workspace_request",
            "Expected a run ID and a bounded workspace payload",
        )
    })?;
    let run = body.run_id;
    let items = body.into_items()?;
    let principal = CreationPrincipal::User(user.authorization.rox_user_id.clone());
    let mut tx = state.db.begin().await.map_err(internal)?;
    onboarding_outbound::pg_agent_run::lock_active(&mut tx, owner, run).await?;
    for item in &items {
        let journal = Journal::reserved(item.content());
        sqlx::query("INSERT INTO byo_onboarding_item (run_id,kind,item_key,details) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(run).bind(item.kind()).bind(item.key()).bind(sqlx::types::Json(&journal)).execute(&mut *tx).await.map_err(internal)?;
        if matches!(item, Item::Overview(_)) {
            sqlx::query(
                "UPDATE byo_onboarding_item SET details=jsonb_set(details,'{replacement}',$4)
                 WHERE run_id=$1 AND kind=$2 AND item_key=$3 AND details->>'phase'='ready'
                 AND details->>'fingerprint' <> $5 AND details->>'replacement' IS NULL",
            )
            .bind(run)
            .bind(item.kind())
            .bind(item.key())
            .bind(sqlx::types::Json(&journal))
            .bind(journal.fingerprint.to_string())
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        }
    }
    mark_activity(&mut tx, run).await.map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    let mut output = Vec::with_capacity(items.len());
    for item in &items {
        let mut tx = state.db.begin().await.map_err(internal)?;
        // Keep the run lock while the domain adapter runs: rollback cannot freeze
        // the run between successful admission and creation of a reserved ID.
        onboarding_outbound::pg_agent_run::lock_active(&mut tx, owner, run).await?;
        let sqlx::types::Json(mut journal): sqlx::types::Json<Journal> = sqlx::query_scalar(
            "SELECT details FROM byo_onboarding_item WHERE run_id = $1 AND kind = $2 AND item_key = $3 FOR UPDATE",
        ).bind(run).bind(item.kind()).bind(item.key()).fetch_one(&mut *tx).await.map_err(internal)?;
        let status = if journal.phase == JournalPhase::Ready {
            if journal.fingerprint == item.content() {
                WorkspaceStatus::Unchanged
            } else if matches!(item, Item::Overview(_)) {
                let replacement = journal
                    .replacement
                    .as_ref()
                    .filter(|candidate| candidate.fingerprint == item.content());
                if replacement.is_none() {
                    return Err(AgentOnboardingFailure::new(
                        StatusCode::CONFLICT,
                        "workspace_item_pending",
                        "Retry the original overview update before changing it",
                    ));
                }
                let (status, fence) =
                    replace_overview(&state, &mut tx, run, &principal, item, &mut journal)
                        .await
                        .map_err(internal)?;
                save_journal(&mut tx, run, item.kind(), item.key(), &journal)
                    .await
                    .map_err(internal)?;
                mark_activity(&mut tx, run).await.map_err(internal)?;
                if let Some(fence) = fence {
                    require_valid_fence(&mut tx, fence)
                        .await
                        .map_err(internal)?;
                }
                status
            } else {
                WorkspaceStatus::Preserved
            }
        } else {
            if journal.fingerprint != item.content() {
                return Err(AgentOnboardingFailure::new(
                    StatusCode::CONFLICT,
                    "workspace_item_pending",
                    "Retry the original starter item before changing it",
                ));
            }
            create_item(&state, &mut tx, &principal, item, &mut journal)
                .await
                .map_err(internal)?;
            journal.phase = JournalPhase::Ready;
            save_journal(&mut tx, run, item.kind(), item.key(), &journal)
                .await
                .map_err(internal)?;
            mark_activity(&mut tx, run).await.map_err(internal)?;
            WorkspaceStatus::Created
        };
        tx.commit().await.map_err(internal)?;
        output.push(WorkspaceItemResult {
            kind: item.kind(),
            key: item.key().to_owned(),
            id: journal.id,
            status,
        });
    }
    Ok(Json(ApplyAgentOnboardingWorkspaceResponse {
        items: output,
    }))
}

/// Swap the run's private overview only after both the metadata and content
/// still match what the run created. Commit the new visibility and the old
/// item entering trash together; a failed attempt leaves the old item intact.
async fn replace_overview(
    state: &ApiContext,
    tx: &mut Tx<'_>,
    run: Uuid,
    principal: &CreationPrincipal,
    item: &Item,
    original: &mut Journal,
) -> anyhow::Result<(WorkspaceStatus, Option<chrono::DateTime<chrono::Utc>>)> {
    let mut replacement = original
        .replacement
        .take()
        .context("no overview replacement reserved")?;
    let owner: &str = principal.user().context("no workspace owner")?.as_ref();
    let current = document_baseline(tx, original.id, owner).await?;
    if current.is_none() || current != original.baseline || original.sync_version.is_none() {
        trash_pending(tx, replacement.id, owner).await?;
        return Ok((WorkspaceStatus::Preserved, None));
    }

    let mut attempt = sqlx::Acquire::begin(&mut *tx).await?;
    create_item(state, &mut attempt, principal, item, &mut replacement).await?;
    let sync = &state.document_tool_context.sync_service_client;
    let version = original
        .sync_version
        .as_deref()
        .context("original sync version absent")?;
    let deadline = conservative_fence_deadline(&mut attempt).await?;
    if !sync
        .fence_onboarding_rollback(original.id, run, version)
        .await?
        || document_baseline(&mut attempt, original.id, owner).await? != original.baseline
    {
        // Drop the pending publication, then trash an abandoned unpublished
        // replacement. The existing, edited overview is never reset.
        attempt.rollback().await?;
        trash_pending(tx, replacement.id, owner).await?;
        return Ok((WorkspaceStatus::Preserved, None));
    }
    guard_pg_commit(&mut attempt).await?;
    lock_ancillary_writes(&mut attempt).await?;
    require_valid_fence(&mut attempt, deadline).await?;
    if document_baseline(&mut attempt, original.id, owner).await? != original.baseline {
        attempt.rollback().await?;
        trash_pending(tx, replacement.id, owner).await?;
        return Ok((WorkspaceStatus::Preserved, None));
    }
    trash_document(&mut attempt, original.id, owner).await?;
    attempt.commit().await?;
    replacement.phase = JournalPhase::Ready;
    *original = *replacement;
    Ok((WorkspaceStatus::Updated, Some(deadline)))
}

async fn create_item(
    state: &ApiContext,
    tx: &mut Tx<'_>,
    principal: &CreationPrincipal,
    item: &Item,
    journal: &mut Journal,
) -> anyhow::Result<()> {
    let owner = principal
        .user()
        .context("personal workspace requires a user owner")?;
    match item {
        Item::Overview(item) => {
            create_document(
                state,
                tx,
                principal,
                journal,
                &item.title,
                &item.markdown,
                MarkdownSubtype::Note,
            )
            .await?
        }
        Item::Task(item) => {
            create_document(
                state,
                tx,
                principal,
                journal,
                &item.title,
                &item.markdown,
                MarkdownSubtype::Task {
                    property_values: None,
                    pinned_property_definition_ids: None,
                    share_with_team: false,
                    team_id: None,
                },
            )
            .await?
        }
        Item::Table(item) => {
            let existed = table_baseline(tx, journal.id, owner.as_ref())
                .await?
                .is_some();
            state
                .tool_service_context
                .databases_tool_context
                .service
                .create_database_with_id(
                    DatabaseId::from_uuid(journal.id),
                    CreateDatabase {
                        name: item.name.clone(),
                        owner_id: owner.clone(),
                        acting_bot: None,
                        first_table: item.first_table.clone(),
                    },
                )
                .await?;
            // A lived-in database from a lost response must never become a new
            // rollback baseline. The reservation still makes the replay safe.
            if !existed {
                journal.baseline = table_baseline(tx, journal.id, owner.as_ref()).await?;
            }
        }
        Item::View(item) => {
            // Private-only create, the same storage and tombstone protocol as
            // SavedViewService. The view and its provenance commit together.
            sqlx::query("INSERT INTO saved_view (id,user_id,name,config,created_at,updated_at) VALUES ($1,$2,$3,$4,now(),now())")
                .bind(journal.id).bind(owner.as_ref()).bind(&item.name).bind(&item.config).execute(&mut **tx).await?;
            journal.baseline = view_baseline(tx, journal.id, owner.as_ref()).await?;
        }
    }
    Ok(())
}

async fn create_document(
    state: &ApiContext,
    tx: &mut Tx<'_>,
    principal: &CreationPrincipal,
    journal: &mut Journal,
    title: &str,
    markdown: &str,
    subtype: MarkdownSubtype,
) -> anyhow::Result<()> {
    let context = &state.document_tool_context;
    let owner = principal
        .user()
        .context("document must be privately owned")?;
    let id = journal.id.to_string();
    let initial = NewMarkdownTextDocument {
        metadata: NewDocumentMetadata::builder(title)
            .id(journal.id)
            .skip_history()
            .initial_link_share(LinkShareState::Off)
            .build(),
        markdown: markdown.to_owned(),
        subtype,
    };
    match context
        .awaited_creator()
        .create_markdown_text_pending(principal, initial)
        .await
    {
        Ok(_) => {}
        Err(DocumentError::Conflict(_)) => {
            // The ID was reserved before creation. If the original attempt never
            // stored its snapshot, initialize the still-private Pending document.
            let editable: bool = sqlx::query_scalar(r#"SELECT EXISTS(SELECT 1 FROM "Document"
                WHERE id = $1 AND owner = $2 AND "deletedAt" IS NULL AND "contentState"='pending')"#)
                .bind(&id).bind(owner.as_ref()).fetch_one(&mut **tx).await?;
            anyhow::ensure!(
                editable,
                "reserved document is not pending and owned by the run principal"
            );
            if context.sync_service_client.get_metadata(&id).await.is_err() {
                let snapshot = context
                    .lexical_client
                    .markdown_to_loro_snapshot(markdown, Default::default())
                    .await?;
                context
                    .sync_service_client
                    .initialize_from_snapshot(&id, &snapshot)
                    .await?;
            }
        }
        Err(error) => return Err(error.into()),
    }
    journal.sync_version = Some(
        context
            .sync_service_client
            .get_metadata(&id)
            .await?
            .version_id,
    );
    let content = DocumentContent::ready(DocumentContentLocation::SyncService);
    let changed = sqlx::query(
        r#"UPDATE "Document" SET "uploaded"=TRUE, "contentState"=$3,
            "contentLocation"=$4, "contentFailure"=$5, "updatedAt"=now()
            WHERE id=$1 AND owner=$2 AND "deletedAt" IS NULL AND "contentState"='pending'"#,
    )
    .bind(&id)
    .bind(owner.as_ref())
    .bind(content.state_db_value())
    .bind(content.location_db_value())
    .bind(content.failure_db_value())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    anyhow::ensure!(changed == 1, "reserved document could not be published");
    journal.baseline = document_baseline(tx, journal.id, owner.as_ref()).await?;
    Ok(())
}

async fn view_baseline(
    tx: &mut Tx<'_>,
    id: Uuid,
    owner: &str,
) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT to_jsonb(v) FROM saved_view v WHERE v.id = $1 AND v.user_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut **tx)
    .await
}

async fn document_baseline(
    tx: &mut Tx<'_>,
    id: Uuid,
    owner: &str,
) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(r#"SELECT jsonb_build_object('document',to_jsonb(d),
        'links',(SELECT jsonb_agg(to_jsonb(s) ORDER BY s.id) FROM "DocumentPermission" dp
                 JOIN "SharePermission" s ON s.id=dp."sharePermissionId" WHERE dp."documentId"=d.id),
        'grants',(SELECT jsonb_agg(to_jsonb(a) ORDER BY a.id) FROM entity_access a WHERE a.entity_id=$3 AND a.entity_type='document'),
        'properties',(SELECT jsonb_agg(jsonb_build_array(p.id,p.updated_at) ORDER BY p.id)
                      FROM entity_properties p WHERE p.entity_id=d.id))
        FROM "Document" d WHERE id=$1 AND owner=$2 AND "deletedAt" IS NULL FOR UPDATE OF d"#)
        .bind(id.to_string()).bind(owner).bind(id).fetch_optional(&mut **tx).await
}

async fn table_baseline(
    tx: &mut Tx<'_>,
    id: Uuid,
    owner: &str,
) -> Result<Option<Value>, sqlx::Error> {
    let locked: Option<Uuid> = sqlx::query_scalar(
        "SELECT database_id FROM database_entities WHERE database_id=$1 AND user_id=$2 FOR UPDATE",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut **tx)
    .await?;
    if locked.is_none() {
        return Ok(None);
    }
    sqlx::query_scalar(r#"SELECT jsonb_build_object('entity',to_jsonb(e),
        'tables',(SELECT jsonb_agg(to_jsonb(t) ORDER BY t.id) FROM database_tables t WHERE database_id=e.database_id),
        'columns',(SELECT jsonb_agg(to_jsonb(c) ORDER BY c.id) FROM database_columns c JOIN database_tables t ON t.id=c.table_id WHERE t.database_id=e.database_id),
        'hasRows',EXISTS(SELECT 1 FROM database_rows r JOIN database_tables t ON t.id=r.table_id WHERE t.database_id=e.database_id),
        'views',(SELECT jsonb_agg(to_jsonb(v) ORDER BY v.id) FROM database_views v JOIN database_tables t ON t.id=v.table_id WHERE t.database_id=e.database_id),
        'grants',(SELECT jsonb_agg(to_jsonb(a) ORDER BY to_jsonb(a)) FROM entity_access a WHERE entity_type='database' AND entity_id=e.database_id))
        FROM database_entities e WHERE e.database_id=$1"#)
        .bind(id).fetch_optional(&mut **tx).await
}

/// Even if a user's change landed before the first baseline was captured, it
/// must not become part of a disposable starter. Lock both FK parent levels
/// so rows or dependent resources cannot race this final check.
async fn table_is_pristine(tx: &mut Tx<'_>, id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query("SELECT id FROM databases WHERE id=$1 FOR UPDATE")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("SELECT id FROM database_tables WHERE database_id=$1 ORDER BY id FOR UPDATE")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    sqlx::query_scalar(
        "SELECT NOT (
            EXISTS(SELECT 1 FROM database_entities WHERE database_id=$1 AND updated_at <> created_at)
            OR EXISTS(SELECT 1 FROM database_tables WHERE database_id=$1 AND version <> 0)
            OR (SELECT count(*) FROM database_tables WHERE database_id=$1) <> 1
            OR EXISTS(SELECT 1 FROM database_rows r JOIN database_tables t ON t.id=r.table_id WHERE t.database_id=$1)
            OR EXISTS(SELECT 1 FROM database_webhooks WHERE database_id=$1)
            OR EXISTS(SELECT 1 FROM forms WHERE database_id=$1)
            OR EXISTS(SELECT 1 FROM database_syncs WHERE database_id=$1)
            OR EXISTS(SELECT 1 FROM crm_pipeline_entities p JOIN database_tables t ON t.id=p.table_id WHERE t.database_id=$1)
        )",
    ).bind(id).fetch_one(&mut **tx).await
}

async fn journal_entries(
    tx: &mut Tx<'_>,
    owner: &str,
    run: Uuid,
) -> anyhow::Result<Vec<(String, String, sqlx::types::Json<Journal>)>> {
    Ok(sqlx::query_as(
        "SELECT i.kind,i.item_key,i.details FROM byo_onboarding_item i
         JOIN byo_onboarding_run r ON r.id=i.run_id
         WHERE r.id=$1 AND r.user_id=$2 AND i.kind IN ('overview','task','table','view')
         ORDER BY i.kind,i.item_key FOR UPDATE OF i",
    )
    .bind(run)
    .bind(owner)
    .fetch_all(&mut **tx)
    .await?)
}

/// Lease the original sync revision before the owner-only rollback transaction.
/// The lower bound is timestamped by the DB before the HTTP calls, so it's
/// conservative even when requests do not all return simultaneously.
pub(in crate::cognition) async fn prepare_rollback(
    state: &ApiContext,
    owner: &str,
    run: Uuid,
) -> anyhow::Result<()> {
    let mut tx = state.db.begin().await?;
    let mut entries = Vec::new();
    for (kind, key, sqlx::types::Json(entry)) in journal_entries(&mut tx, owner, run).await? {
        if matches!(kind.as_str(), "overview" | "task")
            && entry.phase == JournalPhase::Ready
            && entry.baseline.is_some()
            && document_baseline(&mut tx, entry.id, owner).await? == entry.baseline
        {
            entries.push((kind, key, entry));
        }
    }
    let deadline = conservative_fence_deadline(&mut tx).await?;
    let sync = &state.document_tool_context.sync_service_client;
    let results = futures::future::try_join_all(entries.into_iter().map(
        |(kind, key, mut entry)| async move {
            let version = entry
                .sync_version
                .as_deref()
                .context("original sync version absent")?;
            let acquired = sync
                .fence_onboarding_rollback(entry.id, run, version)
                .await?;
            entry.fence_until = acquired.then_some(deadline);
            entry.sync_changed = !acquired;
            Ok::<_, anyhow::Error>((kind, key, entry))
        },
    ))
    .await?;
    for (kind, key, entry) in results {
        save_journal(&mut tx, run, &kind, &key, &entry).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn trash_pending(tx: &mut Tx<'_>, id: Uuid, owner: &str) -> anyhow::Result<bool> {
    let pending: Option<String> = sqlx::query_scalar(
        r#"SELECT id FROM "Document"
        WHERE id=$1 AND owner=$2 AND "deletedAt" IS NULL AND "contentState"='pending' FOR UPDATE"#,
    )
    .bind(id.to_string())
    .bind(owner)
    .fetch_optional(&mut **tx)
    .await?;
    if pending.is_some() {
        trash_document(tx, id, owner).await?;
    }
    Ok(pending.is_some())
}

async fn trash_document(tx: &mut Tx<'_>, doc: Uuid, owner: &str) -> anyhow::Result<()> {
    let now = chrono::Utc::now();
    let id = doc.to_string();
    sqlx::query(r#"UPDATE "Document" SET "deletedAt"=$3 WHERE id=$1 AND owner=$2"#)
        .bind(&id)
        .bind(owner)
        .bind(now.naive_utc())
        .execute(&mut **tx)
        .await?;
    sqlx::query(r#"DELETE FROM "Pin" WHERE "pinnedItemId"=$1 AND "pinnedItemType"='document'"#)
        .bind(&id)
        .execute(&mut **tx)
        .await?;
    sqlx::query(r#"DELETE FROM "UserHistory" WHERE "itemId"=$1 AND "itemType"='document'"#)
        .bind(&id)
        .execute(&mut **tx)
        .await?;
    entity_registry_db_utils::mark_deleted(tx, doc, now)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    Ok(())
}

pub(in crate::cognition) enum TrashedWorkspaceItem {
    Document { id: Uuid, task: bool },
    Database(Uuid),
}

#[derive(Default)]
pub(in crate::cognition) struct WorkspaceRollback {
    pub preserved: u64,
    pub trashed: Vec<TrashedWorkspaceItem>,
    fence_deadline: Option<chrono::DateTime<chrono::Utc>>,
}

impl WorkspaceRollback {
    /// Check the shortest lease as the last operation before committing. The
    /// remaining lease must also cover the database's short statement budget.
    pub(in crate::cognition) async fn verify_commit_deadline(
        &self,
        tx: &mut Tx<'_>,
    ) -> anyhow::Result<()> {
        if let Some(deadline) = self.fence_deadline {
            require_valid_fence(tx, deadline).await?;
        }
        Ok(())
    }
}

impl std::fmt::Debug for WorkspaceRollback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkspaceRollback")
            .field("preserved", &self.preserved)
            .field("trashed_count", &self.trashed.len())
            .finish()
    }
}

/// Delete only owner-confirmed resources that still match the original
/// revision. Documents go to trash; live sync bytes are never erased here.
pub(in crate::cognition) async fn rollback(
    tx: &mut Tx<'_>,
    owner: &str,
    run: Uuid,
) -> anyhow::Result<WorkspaceRollback> {
    guard_pg_commit(tx).await?;
    let entries = journal_entries(tx, owner, run).await?;
    let mut ancillary_writes_locked = false;
    let mut result = WorkspaceRollback::default();
    for (kind, _, sqlx::types::Json(entry)) in entries {
        if let Some(replacement) = entry.replacement.as_ref() {
            trash_pending(tx, replacement.id, owner).await?;
        }
        if matches!(kind.as_str(), "overview" | "task")
            && entry.phase == JournalPhase::Reserved
            && trash_pending(tx, entry.id, owner).await?
        {
            continue;
        }
        if kind != "view" && !ancillary_writes_locked {
            lock_ancillary_writes(tx).await?;
            ancillary_writes_locked = true;
        }
        let current = match kind.as_str() {
            "view" => view_baseline(tx, entry.id, owner).await?,
            "table" => table_baseline(tx, entry.id, owner).await?,
            _ => document_baseline(tx, entry.id, owner).await?,
        };
        let Some(current) = current else { continue };
        if entry.baseline.as_ref() != Some(&current) {
            result.preserved += 1;
            continue;
        }
        match kind.as_str() {
            "view" => {
                sqlx::query("DELETE FROM saved_view WHERE id=$1 AND user_id=$2")
                    .bind(entry.id)
                    .bind(owner)
                    .execute(&mut **tx)
                    .await?;
            }
            "table" => {
                if !table_is_pristine(tx, entry.id).await?
                    || table_baseline(tx, entry.id, owner).await?.as_ref() != Some(&current)
                {
                    result.preserved += 1;
                    continue;
                }
                // As with documents, remove from the workspace without
                // cascading into related data outside the onboarding run.
                sqlx::query("UPDATE database_entities SET trashed_at=now(),updated_at=now() WHERE database_id=$1 AND user_id=$2")
                    .bind(entry.id).bind(owner).execute(&mut **tx).await?;
                result
                    .trashed
                    .push(TrashedWorkspaceItem::Database(entry.id));
            }
            _ if entry.sync_changed => result.preserved += 1,
            _ => {
                let deadline = entry
                    .fence_until
                    .context("sync fence has not been confirmed")?;
                require_valid_fence(tx, deadline).await?;
                result.fence_deadline = Some(
                    result
                        .fence_deadline
                        .map_or(deadline, |first| first.min(deadline)),
                );
                trash_document(tx, entry.id, owner).await?;
                result.trashed.push(TrashedWorkspaceItem::Document {
                    id: entry.id,
                    task: kind == "task",
                });
            }
        }
    }
    Ok(result)
}

// Property and grant changes can insert new rows without locking the parent
// document. A no-wait shared lock protects the final comparison, never queues
// behind unrelated writes, and is held only during the last SQL operations.
async fn lock_ancillary_writes(tx: &mut Tx<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(r#"LOCK TABLE "DocumentPermission", "SharePermission", entity_access, entity_properties IN SHARE ROW EXCLUSIVE MODE NOWAIT"#)
        .execute(&mut **tx).await?;
    Ok(())
}

async fn conservative_fence_deadline(
    tx: &mut Tx<'_>,
) -> Result<chrono::DateTime<chrono::Utc>, sqlx::Error> {
    // The sync lease is 60s. Count 45s from before the request to allow for
    // clock skew and leave time to close the database transaction.
    sqlx::query_scalar("SELECT clock_timestamp() + interval '45 seconds'")
        .fetch_one(&mut **tx)
        .await
}

async fn require_valid_fence(
    tx: &mut Tx<'_>,
    deadline: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<()> {
    let valid: bool =
        sqlx::query_scalar("SELECT $1::timestamptz > clock_timestamp() + interval '15 seconds'")
            .bind(deadline)
            .fetch_one(&mut **tx)
            .await?;
    anyhow::ensure!(
        valid,
        "sync fence expired before rollback; retry the operation"
    );
    Ok(())
}

async fn guard_pg_commit(tx: &mut Tx<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT set_config('statement_timeout','5s',true),
                        set_config('idle_in_transaction_session_timeout','5s',true)",
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod test;
