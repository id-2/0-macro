//! Extended broker `/calls` handlers backed by `Platform::broker()`, Postgres,
//! `OutboundHttpTls`, `TrustedSecretsBridge`, and `CuratorQueueService`.
//!
//! All database queries intentionally use runtime `sqlx::query` / `sqlx::query_scalar`
//! bindings rather than compile-time macros so `SQLX_OFFLINE=true` builds stay self-contained.

use std::sync::Arc;

use agent_loop::PredefinedModel;
use async_trait::async_trait;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use extension_catalog::model::TrustDomain;
use extension_packages::agent_traces::scrub_text;
use extensions::domain::authority::capability::{Capability, ObjectKind, Target};
use extensions::domain::authority::ids::{PackageId, TeamId};
use extensions::domain::authority::model::{Actor, ActorKind};
use extensions::domain::curator_queue::{CuratorQueueService, ProposeExternalDraftRequest};
use extensions::domain::host_calls::network::{NetworkConnectAdapter, NetworkConnectRequest};
use extensions::domain::models::ErrorCode;
use extensions::domain::secrets::{SecretBytes, SecretHttpRequest, SecretRef, SecretVaultPort};
use extensions::outbound::curator_queue_pg::PgCuratorDraftQueueStore;
use extensions::outbound::http_tls::{
    OutboundHttpTls, TracingSecretAuditSink, TrustedSecretsBridge,
};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

use crate::extensions_host_calls::{HostCallBackends, error_code};
use crate::extensions_journal::{JournalPage, load_projected_journal};
use crate::extensions_runtime::{
    RuntimeError, authorize_call, load_session_snapshot_json, profile_team_id,
    resolve_document_target, resolve_session_target, row_to_session_snapshot_json,
};

#[cfg(test)]
mod test;

const MAX_SUBMIT_VALUE_BYTES: usize = 64 * 1024;
/// A longer session is refused, never copied in part.
const MAX_FORK_LOG_ROWS: usize = 10_000;

/// Optional runtime bridge for live session creation, forking, and turn submission.
#[async_trait]
pub(crate) trait SessionBridge: Send + Sync {
    /// Dispatch a live prompt submission when a session runtime is attached.
    async fn submit_card_answer(
        &self,
        session_id: Uuid,
        action_id: Uuid,
        prompt: String,
    ) -> Result<(), RuntimeError>;
}

/// Optional bridge for invoking remote MCP tools and probing live connection health.
#[async_trait]
pub(crate) trait ConnectionBridge: Send + Sync {
    /// Invoke a remote MCP tool on an already-authorized connection slug.
    async fn call_tool(
        &self,
        user_id: &str,
        slug: &str,
        tool: &str,
        args: Value,
    ) -> Result<Value, RuntimeError>;

    /// Probe live connectivity for an already-authorized connection slug.
    async fn test_connection(&self, user_id: &str, slug: &str) -> Result<String, RuntimeError>;
}

struct UnconfiguredSecretVault;

#[async_trait]
impl SecretVaultPort for UnconfiguredSecretVault {
    async fn resolve(
        &self,
        _actor: &Actor,
        _secret_ref: &SecretRef,
    ) -> Result<Option<SecretBytes>, ErrorCode> {
        // `extension_secret_bindings` intentionally stores opaque metadata only.
        // Fail closed with `capability_unavailable` until a KMS/vault backend is wired.
        Err(ErrorCode::CapabilityUnavailable)
    }
}

fn build_actor(user_id: &str) -> Result<Actor, RuntimeError> {
    let user = RoxUserIdStr::parse_from_str(user_id)
        .map(CowLike::into_owned)
        .map_err(|_| RuntimeError::new(StatusCode::FORBIDDEN, "forbidden"))?;
    Ok(Actor {
        user,
        kind: ActorKind::PersonInSession,
        session: None,
        operation: None,
    })
}

fn parse_package_id(package_id: &str) -> Result<PackageId, RuntimeError> {
    PackageId::parse(package_id).map_err(error_code)
}

/// Load sessions visible to `user_id` with SQL-level `taskId` filtering so `LIMIT` is accurate.
pub(crate) async fn load_visible_sessions_filtered_json(
    pool: &PgPool,
    user_id: &str,
    limit: i64,
    status_filter: Option<&str>,
    task_id_filter: Option<&str>,
) -> Result<Vec<Value>, RuntimeError> {
    let rows = sqlx::query(
        "SELECT id, name, status, status_event_name, turn_state, task_id, model, harness, created_at, modified_at
         FROM agent_session s
         WHERE s.is_archived = false
           AND s.list_hidden = false
           AND s.for_warming = false
           AND ($3::text IS NULL OR s.task_id = $3)
           AND (
               s.owner_id = $1
               OR EXISTS (
                   SELECT 1 FROM entity_access ea
                   WHERE ea.entity_id = s.id AND ea.entity_type = 'agent_session'
                     AND (
                         ea.source_id = $1
                         OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $1)
                         OR ea.source_id IN (SELECT cp.channel_id::text FROM comms_channel_participants cp WHERE cp.user_id = $1 AND cp.left_at IS NULL)
                     )
               )
           )
         ORDER BY s.modified_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(limit)
    .bind(task_id_filter)
    .fetch_all(pool)
    .await
    .map_err(RuntimeError::db)?;

    let out = rows
        .iter()
        .map(row_to_session_snapshot_json)
        .filter(|val| {
            status_filter.is_none_or(|f| val.get("status").and_then(Value::as_str) == Some(f))
        })
        .collect();
    Ok(out)
}

/// Handle extended v0.2 broker `/calls` methods through `Platform::broker()`.
///
/// Returns `Ok(None)` for methods handled elsewhere (such as `extensions_dispatcher`).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn handle_broker_extension(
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
        "messages.read" => {
            handle_messages_read(pool, backends, profile_id, package_id, user_id, args).await?
        }
        "sessions.start" => {
            handle_sessions_start(
                pool, backends, profile_id, package_id, install_id, user_id, args,
            )
            .await?
        }
        "sessions.fork" => {
            handle_sessions_fork(pool, backends, profile_id, package_id, user_id, args).await?
        }
        "sessions.submit" => {
            handle_sessions_submit(pool, backends, profile_id, package_id, user_id, args).await?
        }
        "sessions.setTask" => {
            handle_sessions_set_task(pool, backends, profile_id, package_id, user_id, args).await?
        }
        "attachments.read" => {
            handle_attachments_read(pool, backends, profile_id, package_id, user_id, args).await?
        }
        "connections.call" => {
            handle_connections_call(pool, backends, package_id, user_id, args).await?
        }
        "connections.manage" => {
            handle_connections_manage(pool, backends, package_id, user_id, args).await?
        }
        "network.connect" => handle_network_connect(backends, package_id, user_id, args).await?,
        "secrets.use" => handle_secrets_use(backends, package_id, user_id, args).await?,
        "curator.proposeDraft" => {
            handle_curator_propose_draft(pool, backends, package_id, user_id, args).await?
        }
        _ => return Ok(None),
    };
    Ok(Some(value))
}

async fn handle_messages_read(
    pool: &PgPool,
    backends: &HostCallBackends,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let first = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let limit = first
        .get("limit")
        .or_else(|| args.get(1).and_then(|v| v.get("limit")))
        .and_then(Value::as_i64)
        .unwrap_or(50)
        .clamp(1, 100);

    let session_id_opt = first
        .get("sessionId")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());
    let channel_id_opt = first
        .get("channelId")
        .or_else(|| first.get("discussionId"))
        .and_then(Value::as_str)
        .or_else(|| first.as_str())
        .and_then(|s| Uuid::parse_str(s).ok());

    if let Some(session_id) = session_id_opt {
        let target = resolve_session_target(pool, profile_id, session_id).await?;
        let proof = authorize_call(
            backends.platform.as_ref(),
            user_id,
            package_id,
            Capability::MessagesRead,
            &target,
        )
        .await?;
        backends.verify_proof_current(&proof).await?;
        let page = JournalPage::newest(usize::try_from(limit).unwrap_or_default());
        let entries = load_projected_journal(pool, session_id, page).await?;
        return serde_json::to_value(entries)
            .map_err(|_| RuntimeError::new(StatusCode::INTERNAL_SERVER_ERROR, "host_unavailable"));
    }

    let channel_id = channel_id_opt
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let team = profile_team_id(pool, profile_id).await?;
    let target = Target::Entity {
        object: ObjectKind::Channel,
        id: channel_id.to_string(),
        project: None,
        team,
    };
    let proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::MessagesRead,
        &target,
    )
    .await?;
    backends.verify_proof_current(&proof).await?;

    let rows = sqlx::query(
        "SELECT id, sender_id, content, thread_id, created_at
         FROM comms_messages
         WHERE parent_entity_type = 'channel'
           AND parent_entity_id = $1
           AND deleted_at IS NULL
         ORDER BY created_at DESC, id DESC
         LIMIT $2",
    )
    .bind(channel_id.to_string())
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(RuntimeError::db)?;

    let messages: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            let id: Uuid = row.try_get("id").unwrap_or_default();
            let sender_id: String = row.try_get("sender_id").unwrap_or_default();
            let content: String = row.try_get("content").unwrap_or_default();
            let thread_id: Option<Uuid> = row.try_get("thread_id").ok().flatten();
            let created_at: DateTime<Utc> =
                row.try_get("created_at").unwrap_or_else(|_| Utc::now());
            json!({
                "messageId": id.to_string(),
                "channelId": channel_id.to_string(),
                "threadId": thread_id.map(|t| t.to_string()),
                "senderId": sender_id,
                "content": scrub_text(&content),
                "createdAt": created_at.to_rfc3339(),
            })
        })
        .collect();
    Ok(Value::Array(messages))
}

async fn handle_sessions_start(
    pool: &PgPool,
    backends: &HostCallBackends,
    profile_id: Uuid,
    package_id: &str,
    install_id: Uuid,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let req = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let agent_id_raw = req
        .get("agentId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let idempotency_key = req
        .get("idempotencyKey")
        .and_then(Value::as_str)
        .filter(|s| (1..=256).contains(&s.len()) && !s.chars().any(char::is_control))
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let task_id = req
        .get("taskId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let instructions = req
        .get("instructions")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if instructions.is_some_and(|s| s.len() > 16 * 1024) {
        return Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"));
    }
    let bot_uuid = if agent_id_raw.eq_ignore_ascii_case("coder") {
        bot_id::ROX_CODER_BOT_ID.as_uuid()
    } else {
        Uuid::parse_str(agent_id_raw)
            .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?
    };
    let explicit_team = req
        .get("teamId")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .map(TeamId);
    let team = match explicit_team {
        Some(t) => Some(t),
        None => profile_team_id(pool, profile_id).await?,
    };
    let project_id = if let Some(tid) = task_id {
        sqlx::query_scalar::<_, Option<String>>(
            r#"SELECT d."projectId"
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
                 )"#,
        )
        .bind(tid)
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(RuntimeError::db)?
        .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?
        .and_then(|s| Uuid::parse_str(&s).ok())
    } else {
        None
    };

    // A team install serves several people who can send the same key.
    let person = Uuid::new_v5(&install_id, user_id.as_bytes());
    let session_id = Uuid::new_v5(&person, idempotency_key.as_bytes());
    let target = Target::Entity {
        object: ObjectKind::AgentSession,
        id: session_id.to_string(),
        project: project_id,
        team,
    };
    let proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::SessionsStart,
        &target,
    )
    .await?;
    backends.verify_proof_current(&proof).await?;

    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM agent_session WHERE id = $1 AND owner_id = $2",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;
    if existing.is_some() {
        return load_session_snapshot_json(pool, session_id).await;
    }

    let source_id = Uuid::now_v7();
    let default_model = PredefinedModel::Fast.to_string();
    let mut tx = pool.begin().await.map_err(RuntimeError::db)?;
    sqlx::query(
        "INSERT INTO agent_session_source (id, kind, actor_user_id, task_id, project_id)
         VALUES ($1, 'requested', $2, $3, $4)",
    )
    .bind(source_id)
    .bind(user_id)
    .bind(task_id)
    .bind(project_id)
    .execute(&mut *tx)
    .await
    .map_err(RuntimeError::db)?;

    sqlx::query(
        "INSERT INTO agent_session (
             id, owner_id, bot_id, model, harness, workspace, task_id, instructions,
             source_id, status, is_archived, list_hidden, for_warming
         )
         VALUES ($1, $2, $3, $4, 'pending', '/workspace', $5, $6, $7, 'no_messages', false, false, false)",
    )
    .bind(session_id)
    .bind(user_id)
    .bind(bot_uuid)
    .bind(&default_model)
    .bind(task_id)
    .bind(instructions)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(RuntimeError::db)?;

    tx.commit().await.map_err(RuntimeError::db)?;
    load_session_snapshot_json(pool, session_id).await
}

/// The log rows a fork copies, column by column, under new ids.
#[derive(Default)]
struct ForkLog {
    ids: Vec<Uuid>,
    user_ids: Vec<Option<String>>,
    directions: Vec<String>,
    contents: Vec<Value>,
    created: Vec<DateTime<Utc>>,
    turns: u32,
}

impl ForkLog {
    /// The session's log up to the end of `up_to_turn`, or all of it.
    async fn read(
        pool: &PgPool,
        session_id: Uuid,
        up_to_turn: Option<u32>,
    ) -> Result<Self, RuntimeError> {
        let rows = sqlx::query(
            "SELECT user_id, direction, content, created_at
             FROM agent_session_log
             WHERE agent_session_id = $1
             ORDER BY created_at ASC, id ASC
             LIMIT $2",
        )
        .bind(session_id)
        .bind(i64::try_from(MAX_FORK_LOG_ROWS + 1).unwrap_or(i64::MAX))
        .fetch_all(pool)
        .await
        .map_err(RuntimeError::db)?;

        let mut log = Self::default();
        for row in rows {
            let direction: String = row.try_get("direction").map_err(RuntimeError::db)?;
            let content: Value = row.try_get("content").map_err(RuntimeError::db)?;
            let is_prompt = direction == "to_runtime"
                && content.get("method").and_then(Value::as_str) == Some("session/prompt");
            if is_prompt {
                let next_turn = log.turns.saturating_add(1);
                if up_to_turn.is_some_and(|cap| next_turn > cap) {
                    break;
                }
                log.turns = next_turn;
            }
            log.ids.push(Uuid::now_v7());
            log.user_ids
                .push(row.try_get("user_id").map_err(RuntimeError::db)?);
            log.directions.push(direction);
            log.contents.push(content);
            log.created
                .push(row.try_get("created_at").map_err(RuntimeError::db)?);
        }

        // A copy without the newest turns would look complete to the reader.
        if log.ids.len() > MAX_FORK_LOG_ROWS {
            return Err(RuntimeError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "quota_exceeded",
            ));
        }
        Ok(log)
    }

    async fn insert(
        &self,
        connection: &mut PgConnection,
        session_id: Uuid,
    ) -> Result<(), RuntimeError> {
        sqlx::query(
            "INSERT INTO agent_session_log (id, agent_session_id, user_id, direction, content, created_at)
             SELECT row.id, $2, row.user_id, row.direction, row.content, row.created_at
             FROM UNNEST($1::uuid[], $3::text[], $4::text[], $5::jsonb[], $6::timestamptz[])
                 AS row(id, user_id, direction, content, created_at)",
        )
        .bind(&self.ids)
        .bind(session_id)
        .bind(&self.user_ids)
        .bind(&self.directions)
        .bind(&self.contents)
        .bind(&self.created)
        .execute(connection)
        .await
        .map_err(RuntimeError::db)?;
        Ok(())
    }
}

async fn handle_sessions_fork(
    pool: &PgPool,
    backends: &HostCallBackends,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let req = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let source_id_str = req
        .get("sourceSessionId")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let source_session_id = Uuid::parse_str(source_id_str)
        .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
    let team_str = req
        .get("teamId")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let team_id = Uuid::parse_str(team_str)
        .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let up_to_turn = req
        .get("upToTurn")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let title = req
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200);

    let read_target = resolve_session_target(pool, profile_id, source_session_id).await?;
    let read_proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::SessionsRead,
        &read_target,
    )
    .await?;

    let new_session_id = Uuid::now_v7();
    let start_target = Target::Entity {
        object: ObjectKind::AgentSession,
        id: new_session_id.to_string(),
        project: None,
        team: Some(TeamId(team_id)),
    };
    let start_proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::SessionsStart,
        &start_target,
    )
    .await?;
    backends.verify_proof_current(&read_proof).await?;
    backends.verify_proof_current(&start_proof).await?;

    let source_row = sqlx::query(
        "SELECT bot_id, model, harness, workspace, task_id, instructions, name
         FROM agent_session WHERE id = $1",
    )
    .bind(source_session_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;

    let bot_id: Uuid = source_row.try_get("bot_id").map_err(RuntimeError::db)?;
    let model: String = source_row.try_get("model").map_err(RuntimeError::db)?;
    let harness: String = source_row.try_get("harness").map_err(RuntimeError::db)?;
    let workspace: String = source_row.try_get("workspace").map_err(RuntimeError::db)?;
    let task_id: Option<String> = source_row.try_get("task_id").ok().flatten();
    let instructions: Option<String> = source_row.try_get("instructions").ok().flatten();
    let source_name: Option<String> = source_row.try_get("name").ok().flatten();
    let fork_title = title
        .map(str::to_owned)
        .or_else(|| source_name.map(|n| format!("{n} (fork)")));

    let log = ForkLog::read(pool, source_session_id, up_to_turn).await?;

    let source_record_id = Uuid::now_v7();
    let mut tx = pool.begin().await.map_err(RuntimeError::db)?;
    sqlx::query(
        "INSERT INTO agent_session_source (
             id, kind, actor_bot_id, on_behalf_of_user_id, acting_session_id, root_user_id, task_id
         )
         VALUES ($1, 'dispatched', $2, $3, $4, $3, $5)",
    )
    .bind(source_record_id)
    .bind(bot_id)
    .bind(user_id)
    .bind(source_session_id)
    .bind(task_id.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(RuntimeError::db)?;

    sqlx::query(
        "INSERT INTO agent_session (
             id, owner_id, bot_id, model, harness, workspace, name, task_id, instructions,
             source_id, status, is_archived, list_hidden, for_warming
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'no_messages', false, false, false)",
    )
    .bind(new_session_id)
    .bind(user_id)
    .bind(bot_id)
    .bind(&model)
    .bind(&harness)
    .bind(&workspace)
    .bind(fork_title.as_deref())
    .bind(task_id.as_deref())
    .bind(instructions.as_deref())
    .bind(source_record_id)
    .execute(&mut *tx)
    .await
    .map_err(RuntimeError::db)?;

    log.insert(&mut tx, new_session_id).await?;

    tx.commit().await.map_err(RuntimeError::db)?;
    Ok(json!({
        "sessionId": new_session_id.to_string(),
        "actingSessionId": source_session_id.to_string(),
        "copiedTurns": log.turns,
    }))
}

async fn handle_sessions_submit(
    pool: &PgPool,
    backends: &HostCallBackends,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let req = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let sid_str = req
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let session_id = Uuid::parse_str(sid_str)
        .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
    let turn = req
        .get("turn")
        .and_then(Value::as_u64)
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let card_id = req
        .get("cardId")
        .and_then(Value::as_str)
        .filter(|s| (1..=128).contains(&s.len()) && !s.chars().any(char::is_control))
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let val = req
        .get("value")
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let canonical = serde_json::to_string(val)
        .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    if canonical.len() > MAX_SUBMIT_VALUE_BYTES {
        return Err(RuntimeError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "quota_exceeded",
        ));
    }

    let target = resolve_session_target(pool, profile_id, session_id).await?;
    let proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::SessionsWrite,
        &target,
    )
    .await?;
    backends.verify_proof_current(&proof).await?;

    let can_edit = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
             SELECT 1 FROM agent_session s
             WHERE s.id = $1
               AND (
                   s.owner_id = $2
                   OR EXISTS (
                       SELECT 1 FROM entity_access ea
                       WHERE ea.entity_id = s.id AND ea.entity_type = 'agent_session'
                         AND ea.access_level::text IN ('edit', 'owner')
                         AND ea.source_id = $2
                   )
               )
         )",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(RuntimeError::db)?;
    if !can_edit {
        return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
    }

    // Deterministic UUIDv5 keyed by (sessionId, turn, cardId) matches contract section 11.
    let action_id = Uuid::new_v5(&session_id, format!("{turn}:{card_id}").as_bytes());
    let prompt_text = format!("Card {card_id} answered: {canonical}");
    let queued = json!([{
        "action_id": action_id.to_string(),
        "action": {
            "type": "prompt",
            "prompt": prompt_text,
        },
        "actor": user_id,
        "created_at": Utc::now().to_rfc3339(),
        "prompter": "program",
    }]);

    sqlx::query(
        "INSERT INTO agent_session_queue (agent_session_id, entries, updated_at)
         VALUES ($1, $2, now())
         ON CONFLICT (agent_session_id)
         DO UPDATE SET
             entries = CASE
                 WHEN EXISTS (
                     SELECT 1 FROM jsonb_array_elements(agent_session_queue.entries) elem
                     WHERE elem->>'action_id' = $3
                 ) THEN agent_session_queue.entries
                 ELSE agent_session_queue.entries || EXCLUDED.entries
             END,
             updated_at = now()",
    )
    .bind(session_id)
    .bind(&queued)
    .bind(action_id.to_string())
    .execute(pool)
    .await
    .map_err(RuntimeError::db)?;

    Ok(Value::Null)
}

async fn handle_sessions_set_task(
    pool: &PgPool,
    backends: &HostCallBackends,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let req = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let sid_str = req
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let session_id = Uuid::parse_str(sid_str)
        .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;
    let task_id = match req.get("taskId") {
        Some(Value::Null) => None,
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        _ => return Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input")),
    };

    let session_target = resolve_session_target(pool, profile_id, session_id).await?;
    let link_proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::SessionsLink,
        &session_target,
    )
    .await?;

    if let Some(ref tid) = task_id {
        let task_target = resolve_document_target(pool, profile_id, ObjectKind::Task, tid).await?;
        let task_proof = authorize_call(
            backends.platform.as_ref(),
            user_id,
            package_id,
            Capability::TasksWrite,
            &task_target,
        )
        .await?;
        backends.verify_proof_current(&task_proof).await?;

        let task_exists = sqlx::query_scalar::<_, bool>(
            r#"SELECT EXISTS (
                   SELECT 1 FROM "Document" d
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
                     )
               )"#,
        )
        .bind(tid)
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(RuntimeError::db)?;
        if !task_exists {
            return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
        }
    }

    backends.verify_proof_current(&link_proof).await?;

    let updated = sqlx::query(
        "UPDATE agent_session s
         SET task_id = $2, modified_at = now()
         WHERE s.id = $1
           AND (
               s.owner_id = $3
               OR EXISTS (
                   SELECT 1 FROM entity_access ea
                   WHERE ea.entity_id = s.id AND ea.entity_type = 'agent_session'
                     AND ea.access_level::text IN ('edit', 'owner')
                     AND ea.source_id = $3
               )
           )",
    )
    .bind(session_id)
    .bind(task_id.as_deref())
    .bind(user_id)
    .execute(pool)
    .await
    .map_err(RuntimeError::db)?;
    if updated.rows_affected() == 0 {
        return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
    }

    Ok(Value::Null)
}

async fn handle_attachments_read(
    pool: &PgPool,
    backends: &HostCallBackends,
    profile_id: Uuid,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let attachment_str = args
        .first()
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let attachment_id = Uuid::parse_str(attachment_str)
        .map_err(|_| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;

    let row = sqlx::query(
        "SELECT a.entity_type, a.entity_id, m.parent_entity_type, m.parent_entity_id
         FROM comms_attachments a
         JOIN comms_messages m ON m.id = a.message_id
         WHERE a.id = $1 AND m.deleted_at IS NULL",
    )
    .bind(attachment_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?
    .ok_or_else(|| RuntimeError::new(StatusCode::NOT_FOUND, "not_found"))?;

    let parent_type: String = row
        .try_get("parent_entity_type")
        .map_err(RuntimeError::db)?;
    let parent_id: String = row.try_get("parent_entity_id").map_err(RuntimeError::db)?;
    let allowed = match parent_type.as_str() {
        "channel" => {
            if let Ok(channel_uuid) = Uuid::parse_str(&parent_id) {
                sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS (
                         SELECT 1 FROM comms_channel_participants
                         WHERE channel_id = $1 AND user_id = $2 AND left_at IS NULL
                     )",
                )
                .bind(channel_uuid)
                .bind(user_id)
                .fetch_one(pool)
                .await
                .map_err(RuntimeError::db)?
            } else {
                false
            }
        }
        "document" | "initiative" => {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (
                     SELECT 1 FROM entity_access ea
                     WHERE ea.entity_id::text = $1 AND ea.entity_type = $2
                       AND (
                           ea.source_id = $3
                           OR ea.source_id IN (SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $3)
                       )
                 )",
            )
            .bind(&parent_id)
            .bind(&parent_type)
            .bind(user_id)
            .fetch_one(pool)
            .await
            .map_err(RuntimeError::db)?
        }
        _ => false,
    };
    if !allowed {
        return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
    }

    let entity_id: String = row.try_get("entity_id").map_err(RuntimeError::db)?;
    let project = if parent_type == "document" {
        sqlx::query_scalar::<_, Option<String>>(
            r#"SELECT d."projectId" FROM "Document" d WHERE d.id = $1 AND d."deletedAt" IS NULL"#,
        )
        .bind(&parent_id)
        .fetch_optional(pool)
        .await
        .map_err(RuntimeError::db)?
        .flatten()
        .and_then(|s| Uuid::parse_str(&s).ok())
    } else {
        None
    };
    let team = profile_team_id(pool, profile_id).await?;
    let target = Target::Entity {
        object: ObjectKind::File,
        id: entity_id,
        project,
        team,
    };
    let proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::AttachmentsRead,
        &target,
    )
    .await?;
    backends.verify_proof_current(&proof).await?;

    // `comms_attachments` stores entity pointers only; refuse cleanly rather than fabricating bytes
    // until a blob-reader backend is attached to `HostCallBackends`.
    Err(RuntimeError::new(
        StatusCode::CONFLICT,
        "capability_unavailable",
    ))
}

async fn lookup_mcp_connection(
    pool: &PgPool,
    user_id: &str,
    slug: &str,
) -> Result<Option<(String, String, bool)>, RuntimeError> {
    let row = sqlx::query(
        "SELECT s.server_name, s.url, s.enabled
         FROM mcp_servers s
         WHERE s.user_id = $1
           AND (
               s.server_name = $2
               OR EXISTS (
                   SELECT 1 FROM mcp_overlays o
                   WHERE o.app_slug = $2 AND o.server_url = s.url
               )
           )
         LIMIT 1",
    )
    .bind(user_id)
    .bind(slug)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let server_name: String = row.try_get("server_name").map_err(RuntimeError::db)?;
    let url: String = row.try_get("url").map_err(RuntimeError::db)?;
    let enabled: bool = row.try_get("enabled").map_err(RuntimeError::db)?;
    Ok(Some((server_name, url, enabled)))
}

async fn handle_connections_call(
    pool: &PgPool,
    backends: &HostCallBackends,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let req = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let slug = req
        .get("connection")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control))
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let tool = req
        .get("tool")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let _ = tool;

    let target = Target::Connection {
        slug: slug.to_owned(),
    };
    let proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::ConnectionsUse,
        &target,
    )
    .await?;
    backends.verify_proof_current(&proof).await?;

    let Some((_name, _url, enabled)) = lookup_mcp_connection(pool, user_id, slug).await? else {
        return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
    };
    if !enabled {
        return Err(RuntimeError::new(StatusCode::CONFLICT, "deactivated"));
    }

    // No live remote MCP client bridge is wired in `ExtensionRuntimeState` yet.
    Err(RuntimeError::new(
        StatusCode::CONFLICT,
        "capability_unavailable",
    ))
}

async fn handle_connections_manage(
    pool: &PgPool,
    backends: &HostCallBackends,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let req = args
        .first()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let action = req
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let slug = req
        .get("slug")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control))
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;

    let target = Target::Connection {
        slug: slug.to_owned(),
    };
    let proof = authorize_call(
        backends.platform.as_ref(),
        user_id,
        package_id,
        Capability::ConnectionsManage,
        &target,
    )
    .await?;
    backends.verify_proof_current(&proof).await?;

    match action {
        "inspect" => {
            let Some((_name, _url, enabled)) = lookup_mcp_connection(pool, user_id, slug).await?
            else {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            };
            Ok(json!({
                "slug": slug,
                "provider": "mcp",
                "enabled": enabled,
                "status": if enabled { "connected" } else { "disconnected" },
            }))
        }
        "setEnabled" => {
            let desired = req
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
            let Some((_name, url, _current)) = lookup_mcp_connection(pool, user_id, slug).await?
            else {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            };
            sqlx::query(
                "UPDATE mcp_servers SET enabled = $3, updated_at = now()
                 WHERE user_id = $1 AND url = $2",
            )
            .bind(user_id)
            .bind(&url)
            .bind(desired)
            .execute(pool)
            .await
            .map_err(RuntimeError::db)?;
            Ok(json!({
                "slug": slug,
                "provider": "mcp",
                "enabled": desired,
                "status": if desired { "connected" } else { "disconnected" },
            }))
        }
        "disconnect" => {
            let Some((_name, url, _current)) = lookup_mcp_connection(pool, user_id, slug).await?
            else {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            };
            sqlx::query("DELETE FROM mcp_servers WHERE user_id = $1 AND url = $2")
                .bind(user_id)
                .bind(&url)
                .execute(pool)
                .await
                .map_err(RuntimeError::db)?;
            Ok(json!({
                "slug": slug,
                "provider": "mcp",
                "enabled": false,
                "status": "disconnected",
            }))
        }
        "test" => {
            let Some((_name, url, enabled)) = lookup_mcp_connection(pool, user_id, slug).await?
            else {
                return Err(RuntimeError::new(StatusCode::NOT_FOUND, "not_found"));
            };
            if !enabled {
                return Ok(json!({
                    "slug": slug,
                    "provider": "mcp",
                    "enabled": false,
                    "status": "disconnected",
                }));
            }
            if OutboundHttpTls::new().validate_target_url(&url).is_err() {
                return Ok(json!({
                    "slug": slug,
                    "provider": "mcp",
                    "enabled": true,
                    "status": "error",
                }));
            }
            // Refuse to fabricate live probe health when no MCP probe bridge is wired.
            Err(RuntimeError::new(
                StatusCode::CONFLICT,
                "capability_unavailable",
            ))
        }
        _ => Err(RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input")),
    }
}

async fn handle_network_connect(
    backends: &HostCallBackends,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let raw = args
        .first()
        .cloned()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let request: NetworkConnectRequest = serde_json::from_value(raw)
        .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let actor = build_actor(user_id)?;
    let package = parse_package_id(package_id)?;
    let http = Arc::new(OutboundHttpTls::new());
    let adapter =
        NetworkConnectAdapter::new(Arc::new(backends.platform.broker()), http.clone(), http);
    let response = adapter
        .send(&actor, &package, request)
        .await
        .map_err(error_code)?;
    serde_json::to_value(response)
        .map_err(|_| RuntimeError::new(StatusCode::INTERNAL_SERVER_ERROR, "host_unavailable"))
}

async fn handle_secrets_use(
    backends: &HostCallBackends,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let raw = args
        .first()
        .cloned()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let request: SecretHttpRequest = serde_json::from_value(raw)
        .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let actor = build_actor(user_id)?;
    let package = parse_package_id(package_id)?;
    let http = Arc::new(OutboundHttpTls::new());
    let bridge = TrustedSecretsBridge::new(
        Arc::new(backends.platform.broker()),
        Arc::new(UnconfiguredSecretVault),
        http,
        Arc::new(TracingSecretAuditSink),
    );
    let response = bridge
        .execute(&actor, &package, request)
        .await
        .map_err(error_code)?;
    serde_json::to_value(response)
        .map_err(|_| RuntimeError::new(StatusCode::INTERNAL_SERVER_ERROR, "host_unavailable"))
}

async fn handle_curator_propose_draft(
    pool: &PgPool,
    backends: &HostCallBackends,
    package_id: &str,
    user_id: &str,
    args: &[Value],
) -> Result<Value, RuntimeError> {
    let raw = args
        .first()
        .cloned()
        .ok_or_else(|| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let request: ProposeExternalDraftRequest = serde_json::from_value(raw)
        .map_err(|_| RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"))?;
    let actor = build_actor(user_id)?;
    let package = parse_package_id(package_id)?;
    let store = Arc::new(PgCuratorDraftQueueStore::new(pool.clone()));
    let service = CuratorQueueService::new(
        Arc::new(backends.platform.broker()),
        store,
        vec![TrustDomain::Production, TrustDomain::Staging],
        Arc::new(Utc::now),
    );
    let outcome = service
        .propose_from_external_index(&actor, &package, request)
        .await
        .map_err(error_code)?;
    serde_json::to_value(outcome)
        .map_err(|_| RuntimeError::new(StatusCode::INTERNAL_SERVER_ERROR, "host_unavailable"))
}
