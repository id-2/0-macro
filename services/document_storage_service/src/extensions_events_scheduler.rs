//! Generic extension event dispatch, recurring background task scheduling,
//! persistent `rox.activity-board` state, session-lineage queries for
//! `rox.work-cost`, configured `rox.agent-traces` host execution, and
//! `beforeToolCallAdvisor` bridging for `ToolGate`.
//!
//! All database queries use runtime `sqlx::query` / `sqlx::query_scalar`
//! bindings exclusively so offline builds (`SQLX_OFFLINE=true`) stay
//! self-contained.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use agent_session_core::events::AgentSessionLifecycleEvent;
use chrono::{DateTime, TimeDelta, Utc};
use extension_packages::action_review::{
    ActionReview, AdvisoryOutcome, EffectiveVerdict, Host as ActionReviewHost, HostVerdict,
    PackageError as ActionReviewError, PendingToolCall, Stored as ActionReviewStored,
    ToolEffectClass, combine_with_host_policy,
};
use extension_packages::activity_board::{
    ActivityBoard, ActivityBoardHost, BoardColumn, BoardEngine, ExecutorHealth, GroupBy,
    SessionActivity,
};
use extension_packages::agent_traces::{
    AgentTraces, EventDelivery as TracesEventDelivery, Host as AgentTracesHost,
    JournalEntry as TracesJournalEntry, PackageError as TracesError,
    SessionSnapshot as TracesSessionSnapshot, Stored as TracesStored,
};
use extension_packages::work_cost::{
    ModelRate, PricingTable, SessionEdge, TokenUsage, UsageCall, WorkCost, WorkCostCache,
    WorkCostHost, collect_family,
};
use extensions::compose::tool_gate::AdvisorSource;
use extensions::domain::authority::ids::{PackageId, ProfileId};
use extensions::domain::authority::tool_call::{
    AdvisoryRiskLevel, AdvisoryVerdict, BeforeToolCallAdvisor, RedactedToolCallView, ToolKind,
    ToolRef,
};
use extensions::domain::models::ErrorCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::extensions_runtime::{
    STORAGE_VALUE_MAX_BYTES, has_session_access, load_projected_journal_raw,
    load_session_snapshot_json,
};

/// All 13 manifest event names defined by `extension_manifest::EVENTS`.
pub(crate) const ALL_MANIFEST_EVENTS: [&str; 13] = [
    "session.opened",
    "session.turn-started",
    "session.turn-finished",
    "session.turn-interrupted",
    "session.closed",
    "session.plan-updated",
    "session.share-changed",
    "task.linked",
    "card.answered",
    "tool.before-execute",
    "session.updated",
    "object.opened",
    "notification.received",
];

/// Default per-handler timeout for event dispatch.
pub(crate) const DEFAULT_EVENT_HANDLER_TIMEOUT: Duration = Duration::from_secs(10);
/// Default polling interval for recurring background tasks.
pub(crate) const DEFAULT_TASK_POLL_INTERVAL: Duration = Duration::from_secs(15);
/// Default execution timeout for one background task run.
pub(crate) const DEFAULT_TASK_TIMEOUT: Duration = Duration::from_secs(120);
/// Default lease duration while a background task is running.
pub(crate) const DEFAULT_TASK_LOCK_DURATION: Duration = Duration::from_secs(150);
/// Minimum background task period in seconds.
pub(crate) const MIN_TASK_INTERVAL_SECONDS: i32 = 60;
/// Maximum background task period in seconds.
pub(crate) const MAX_TASK_INTERVAL_SECONDS: i32 = 86_400;
/// Storage key holding persisted `rox.activity-board` state in `extension_user_data`.
pub(crate) const ACTIVITY_BOARD_STATE_KEY: &str = "board/state";
/// Maximum number of deduplicated event ids persisted with `rox.activity-board` state.
const MAX_BOARD_SEEN_EVENTS: usize = 500;
/// Maximum number of sessions persisted in `rox.activity-board` state.
const MAX_BOARD_SESSIONS: usize = 200;
/// Hard ceiling for `beforeToolCallAdvisor` execution.
const MAX_ADVISOR_TIMEOUT: Duration = Duration::from_millis(500);
/// Inner timeout slightly below [`MAX_ADVISOR_TIMEOUT`] so fail-closed holds emit before the outer cap.
const ADVISOR_INNER_TIMEOUT: Duration = Duration::from_millis(450);

/// Returns the composite dedup primary key for `extension_event_deliveries`.
#[must_use]
pub(crate) fn event_dedup_key(
    event_id: Uuid,
    install_id: Uuid,
    contribution_id: &str,
) -> (Uuid, Uuid, String) {
    (event_id, install_id, contribution_id.to_owned())
}

/// Context passed to one registered [`ExtensionEventHandler`].
#[derive(Clone, Debug)]
pub(crate) struct EventDeliveryContext {
    pub(crate) event_id: Uuid,
    pub(crate) install_id: Uuid,
    pub(crate) profile_id: Uuid,
    pub(crate) package_id: String,
    pub(crate) contribution_id: String,
    pub(crate) user_id: String,
    pub(crate) event_name: String,
    pub(crate) payload: Value,
    pub(crate) occurred_at: DateTime<Utc>,
}

/// Summary counters returned by [`GenericEventDispatcher::dispatch_event`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EventDeliveryReport {
    pub(crate) delivered: usize,
    pub(crate) deduplicated: usize,
    pub(crate) failed: usize,
    pub(crate) timed_out: usize,
}

/// Server-side handler for one or more of the 13 manifest events.
#[async_trait::async_trait]
pub(crate) trait ExtensionEventHandler: Send + Sync {
    /// Owning package id.
    fn package_id(&self) -> &str;
    /// Contribution id inside the package manifest.
    fn contribution_id(&self) -> &str;
    /// Subscribed event names.
    fn events(&self) -> &'static [&'static str];
    /// Executes the handler for a single deduplicated delivery.
    async fn handle(&self, pool: &PgPool, ctx: &EventDeliveryContext) -> Result<(), String>;
}

/// Pluggable HTTP export hook for `rox.agent-traces` OTLP delivery.
pub(crate) type OtlpExportCallback = Arc<
    dyn Fn(String, Value) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send + Sync,
>;

/// Generic dispatcher delivering any of the 13 manifest events to registered
/// handlers with Postgres deduplication, safe-mode and temporary-enable expiry
/// checks, and a per-handler timeout.
#[derive(Clone)]
pub(crate) struct GenericEventDispatcher {
    handlers: Vec<Arc<dyn ExtensionEventHandler>>,
    timeout: Duration,
}

impl Default for GenericEventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl GenericEventDispatcher {
    /// Creates an empty dispatcher with the default 10s per-handler timeout.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            handlers: Vec::new(),
            timeout: DEFAULT_EVENT_HANDLER_TIMEOUT,
        }
    }

    /// Creates a dispatcher populated with built-in server handlers for
    /// `rox.activity-board`, `rox.work-cost`, and `rox.agent-traces`.
    #[must_use]
    pub(crate) fn with_default_handlers(otlp_exporter: Option<OtlpExportCallback>) -> Self {
        Self::new()
            .register(Arc::new(ActivityBoardEventHandler))
            .register(Arc::new(WorkCostEventHandler))
            .register(Arc::new(AgentTracesEventHandler { otlp_exporter }))
    }

    /// Overrides the per-handler execution timeout.
    #[must_use]
    pub(crate) fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Registers one event handler.
    #[must_use]
    pub(crate) fn register(mut self, handler: Arc<dyn ExtensionEventHandler>) -> Self {
        self.handlers.push(handler);
        self
    }

    /// Returns registered handlers subscribed to `event_name`.
    #[must_use]
    pub(crate) fn handlers_for(&self, event_name: &str) -> Vec<Arc<dyn ExtensionEventHandler>> {
        self.handlers
            .iter()
            .filter(|handler| handler.events().contains(&event_name))
            .cloned()
            .collect()
    }

    /// Dispatches one event to every matching enabled install of `owner_user_id`.
    pub(crate) async fn dispatch_event(
        &self,
        pool: &PgPool,
        event_id: Uuid,
        owner_user_id: &str,
        event_name: &str,
        payload: Value,
        occurred_at: DateTime<Utc>,
    ) -> Result<EventDeliveryReport, sqlx::Error> {
        let mut report = EventDeliveryReport::default();
        if !ALL_MANIFEST_EVENTS.contains(&event_name) {
            tracing::warn!(event_name, "ignoring unknown extension event name");
            return Ok(report);
        }

        let candidates = self.handlers_for(event_name);
        if candidates.is_empty() {
            return Ok(report);
        }

        let package_ids: Vec<String> = candidates
            .iter()
            .map(|handler| handler.package_id().to_owned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        let installs = sqlx::query(
            "SELECT i.id AS install_id, i.profile_id, i.package_id
             FROM extension_installs i
             JOIN extension_profiles p ON p.id = i.profile_id
             WHERE p.deleted_at IS NULL
               AND (
                   p.user_id = $1
                   OR EXISTS (
                       SELECT 1 FROM team_user tu
                       WHERE tu.team_id = p.team_id AND tu.user_id = $1
                   )
               )
               AND i.removed_at IS NULL
               AND i.enabled = true
               AND NOT EXISTS (
                   SELECT 1 FROM extension_temporary_enables t
                   WHERE t.install_id = i.id
                     AND t.closed_at IS NULL
                     AND t.armed_generation = i.generation
                     AND t.expires_at <= now()
               )
               AND NOT EXISTS (
                   SELECT 1 FROM extension_safe_mode s
                   WHERE s.user_id = $1
               )
               AND i.package_id = ANY($2)",
        )
        .bind(owner_user_id)
        .bind(&package_ids)
        .fetch_all(pool)
        .await?;

        for row in installs {
            let install_id: Uuid = row.try_get("install_id")?;
            let profile_id: Uuid = row.try_get("profile_id")?;
            let package_id: String = row.try_get("package_id")?;

            for handler in candidates
                .iter()
                .filter(|handler| handler.package_id() == package_id)
            {
                let contribution_id = handler.contribution_id();
                let claimed = sqlx::query_scalar::<_, Uuid>(
                    "INSERT INTO extension_event_deliveries
                         (event_id, install_id, contribution_id, event_name)
                     VALUES ($1, $2, $3, $4)
                     ON CONFLICT (event_id, install_id, contribution_id) DO NOTHING
                     RETURNING event_id",
                )
                .bind(event_id)
                .bind(install_id)
                .bind(contribution_id)
                .bind(event_name)
                .fetch_optional(pool)
                .await?;

                if claimed.is_none() {
                    report.deduplicated += 1;
                    continue;
                }

                let ctx = EventDeliveryContext {
                    event_id,
                    install_id,
                    profile_id,
                    package_id: package_id.clone(),
                    contribution_id: contribution_id.to_owned(),
                    user_id: owner_user_id.to_owned(),
                    event_name: event_name.to_owned(),
                    payload: payload.clone(),
                    occurred_at,
                };

                match tokio::time::timeout(self.timeout, handler.handle(pool, &ctx)).await {
                    Ok(Ok(())) => {
                        report.delivered += 1;
                    }
                    Ok(Err(error)) => {
                        report.failed += 1;
                        tracing::warn!(
                            %event_id,
                            %install_id,
                            package_id = %ctx.package_id,
                            contribution_id = %ctx.contribution_id,
                            event_name,
                            error = %error,
                            "extension event handler failed"
                        );
                        release_event_delivery(pool, event_id, install_id, contribution_id).await;
                    }
                    Err(_) => {
                        report.timed_out += 1;
                        tracing::warn!(
                            %event_id,
                            %install_id,
                            package_id = %ctx.package_id,
                            contribution_id = %ctx.contribution_id,
                            event_name,
                            timeout_ms = self.timeout.as_millis() as u64,
                            "extension event handler timed out"
                        );
                        release_event_delivery(pool, event_id, install_id, contribution_id).await;
                    }
                }
            }
        }

        Ok(report)
    }

    /// Maps and dispatches an [`AgentSessionLifecycleEvent`] through this dispatcher.
    /// Interrupted `TurnEnded` events also emit `session.turn-interrupted`.
    pub(crate) async fn dispatch_lifecycle_event(
        &self,
        pool: &PgPool,
        event_id: Uuid,
        event: &AgentSessionLifecycleEvent,
    ) -> Result<EventDeliveryReport, sqlx::Error> {
        let owner_id = event.identity().owner_id.as_ref();
        let occurred_at = Utc::now();
        let mapped = map_lifecycle_events(event);
        let mut total = EventDeliveryReport::default();

        for (event_name, payload) in mapped {
            let single = self
                .dispatch_event(pool, event_id, owner_id, event_name, payload, occurred_at)
                .await?;
            total.delivered += single.delivered;
            total.deduplicated += single.deduplicated;
            total.failed += single.failed;
            total.timed_out += single.timed_out;
        }
        Ok(total)
    }
}

async fn release_event_delivery(
    pool: &PgPool,
    event_id: Uuid,
    install_id: Uuid,
    contribution_id: &str,
) {
    if let Err(err) = sqlx::query(
        "DELETE FROM extension_event_deliveries
         WHERE event_id = $1 AND install_id = $2 AND contribution_id = $3",
    )
    .bind(event_id)
    .bind(install_id)
    .bind(contribution_id)
    .execute(pool)
    .await
    {
        tracing::warn!(
            %event_id,
            %install_id,
            contribution_id,
            error = ?err,
            "failed to release failed extension event dedup row"
        );
    }
}

/// Deletes processed dedup records older than `retain_days`.
pub(crate) async fn cleanup_old_event_deliveries(
    pool: &PgPool,
    retain_days: i64,
) -> Result<u64, sqlx::Error> {
    let clamped = retain_days.clamp(1, 365);
    let result = sqlx::query(
        "DELETE FROM extension_event_deliveries
         WHERE processed_at < now() - ($1::bigint * interval '1 day')",
    )
    .bind(clamped)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

/// Maps one [`AgentSessionLifecycleEvent`] to one or more `(manifest_event_name, payload)` pairs.
#[must_use]
pub(crate) fn map_lifecycle_events(
    event: &AgentSessionLifecycleEvent,
) -> Vec<(&'static str, Value)> {
    let identity = event.identity();
    let session_id = identity.session_id.as_uuid().to_string();
    let title = identity.session_name.clone();
    let bot_id = identity.bot_id.as_uuid().to_string();

    match event {
        AgentSessionLifecycleEvent::Opened(meta) => vec![(
            "session.opened",
            json!({
                "sessionId": session_id,
                "agentId": bot_id,
                "title": title,
                "model": meta.model,
                "harness": meta.harness,
            }),
        )],
        AgentSessionLifecycleEvent::TurnStarted(meta) => vec![(
            "session.turn-started",
            json!({
                "sessionId": session_id,
                "title": title,
                "turn": meta.turn,
                "actionId": meta.action_id,
            }),
        )],
        AgentSessionLifecycleEvent::TurnEnded(meta) => {
            let mut out = vec![(
                "session.turn-finished",
                json!({
                    "sessionId": session_id,
                    "title": title,
                    "turn": meta.turn,
                    "actionId": meta.action_id,
                    "outcome": meta.stop_reason,
                }),
            )];
            if meta.is_interrupted() {
                out.push((
                    "session.turn-interrupted",
                    json!({
                        "sessionId": session_id,
                        "title": title,
                        "turn": meta.turn,
                        "actionId": meta.action_id,
                        "reason": meta.stop_reason,
                    }),
                ));
            }
            out
        }
        AgentSessionLifecycleEvent::Settled(_) => vec![(
            "session.closed",
            json!({
                "sessionId": session_id,
                "title": title,
                "cause": "settled",
            }),
        )],
        AgentSessionLifecycleEvent::Stopped(meta) => vec![(
            "session.closed",
            json!({
                "sessionId": session_id,
                "title": title,
                "cause": meta.reason,
            }),
        )],
        AgentSessionLifecycleEvent::WaitingForInput(meta) => vec![(
            "session.updated",
            json!({
                "sessionId": session_id,
                "title": title,
                "status": "waiting",
                "turn": meta.turn,
                "actionId": meta.action_id,
            }),
        )],
        AgentSessionLifecycleEvent::InputReceived(meta) => vec![(
            "session.updated",
            json!({
                "sessionId": session_id,
                "title": title,
                "status": "running",
                "turn": meta.turn,
                "actionId": meta.action_id,
            }),
        )],
        AgentSessionLifecycleEvent::CommandRejected(meta) => vec![(
            "session.updated",
            json!({
                "sessionId": session_id,
                "title": title,
                "status": "failed",
                "actionId": meta.action_id,
                "reason": meta.failure.code,
            }),
        )],
        AgentSessionLifecycleEvent::Renamed(_) => vec![(
            "session.updated",
            json!({
                "sessionId": session_id,
                "title": title,
                "status": "renamed",
            }),
        )],
        AgentSessionLifecycleEvent::Deleted(_) => vec![(
            "session.closed",
            json!({
                "sessionId": session_id,
                "title": title,
                "cause": "deleted",
            }),
        )],
    }
}

// ---------------------------------------------------------------------------
// Persistent `rox.activity-board` state
// ---------------------------------------------------------------------------

/// Persisted snapshot of one session entry on `rox.activity-board`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PersistedBoardSession {
    pub(crate) activity: SessionActivity,
    pub(crate) last_confirmed_at_ms: i64,
}

/// Serializable state for `rox.activity-board` stored under `board/state`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PersistedBoardState {
    pub(crate) sessions: BTreeMap<String, PersistedBoardSession>,
    pub(crate) seen_event_ids: Vec<String>,
    pub(crate) dismissals: BTreeSet<String>,
    pub(crate) next_sequence: u64,
    pub(crate) last_confirmed_at_ms: Option<i64>,
}

impl PersistedBoardState {
    /// Applies one event idempotently with monotonic sequence assignment.
    /// Returns `true` when the state changed.
    pub(crate) fn apply_event(
        &mut self,
        event_id: &str,
        mut activity: SessionActivity,
        now_ms: i64,
    ) -> bool {
        if self.seen_event_ids.iter().any(|seen| seen == event_id) {
            return false;
        }
        if activity.sequence == 0 {
            self.next_sequence = self.next_sequence.saturating_add(1);
            activity.sequence = self.next_sequence;
        } else if activity.sequence > self.next_sequence {
            self.next_sequence = activity.sequence;
        }
        if let Some(existing) = self.sessions.get(&activity.session_id)
            && activity.sequence < existing.activity.sequence
        {
            return false;
        }
        self.seen_event_ids.push(event_id.to_owned());
        self.last_confirmed_at_ms = Some(now_ms);
        self.sessions.insert(
            activity.session_id.clone(),
            PersistedBoardSession {
                activity,
                last_confirmed_at_ms: now_ms,
            },
        );
        self.prune_if_needed();
        true
    }

    /// Reconstructs a [`BoardEngine`] containing all persisted sessions and dismissals.
    #[must_use]
    pub(crate) fn hydrate_engine(&self) -> BoardEngine {
        let engine = BoardEngine::default();
        let mut ordered: Vec<&PersistedBoardSession> = self.sessions.values().collect();
        ordered.sort_by_key(|entry| (entry.activity.sequence, entry.last_confirmed_at_ms));
        for entry in ordered {
            let key = format!(
                "hydrate:{}:{}",
                entry.activity.session_id, entry.activity.sequence
            );
            engine.upsert_event(&key, entry.activity.clone(), entry.last_confirmed_at_ms);
        }
        for key in &self.dismissals {
            engine.dismiss_attention(key);
        }
        engine
    }

    fn prune_if_needed(&mut self) {
        if self.seen_event_ids.len() > MAX_BOARD_SEEN_EVENTS {
            let drop_count = self.seen_event_ids.len() - MAX_BOARD_SEEN_EVENTS;
            self.seen_event_ids.drain(..drop_count);
        }
        while self.sessions.len() > MAX_BOARD_SESSIONS {
            let oldest = self
                .sessions
                .iter()
                .min_by_key(|(_, entry)| (entry.last_confirmed_at_ms, entry.activity.sequence))
                .map(|(sid, _)| sid.clone());
            match oldest {
                Some(sid) => {
                    self.sessions.remove(&sid);
                }
                None => break,
            }
        }
    }
}

/// Loads persisted `rox.activity-board` state and its row revision from `extension_user_data`.
pub(crate) async fn load_activity_board_state(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: &str,
) -> Result<(PersistedBoardState, Option<i64>), sqlx::Error> {
    let row = sqlx::query(
        "SELECT value, revision FROM extension_user_data
         WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
    )
    .bind(profile_id)
    .bind(extension_packages::activity_board::PACKAGE_ID)
    .bind(user_id)
    .bind(ACTIVITY_BOARD_STATE_KEY)
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Ok((PersistedBoardState::default(), None));
    };
    let value: Value = row.try_get("value")?;
    let revision: i64 = row.try_get("revision")?;
    let state = serde_json::from_value::<PersistedBoardState>(value).unwrap_or_default();
    Ok((state, Some(revision)))
}

/// Saves `rox.activity-board` state with optimistic concurrency when `expected_revision` is set.
/// Returns `Ok(Some(new_revision))`, or `Ok(None)` on revision conflict.
pub(crate) async fn save_activity_board_state(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: &str,
    state: &PersistedBoardState,
    expected_revision: Option<i64>,
) -> Result<Option<i64>, sqlx::Error> {
    let mut trimmed = state.clone();
    trimmed.prune_if_needed();
    let encoded = serde_json::to_value(&trimmed)
        .map_err(|err| sqlx::Error::Protocol(format!("serialize board state: {err}")))?;
    let bytes = serde_json::to_vec(&encoded)
        .map_err(|err| sqlx::Error::Protocol(format!("encode board state: {err}")))?;
    if bytes.len() > STORAGE_VALUE_MAX_BYTES {
        return Err(sqlx::Error::Protocol(
            "activity board state exceeds extension storage limit".to_owned(),
        ));
    }

    if let Some(expected) = expected_revision {
        sqlx::query_scalar::<_, i64>(
            "UPDATE extension_user_data
             SET value = $5, revision = revision + 1, updated_at = now()
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4 AND revision = $6
             RETURNING revision",
        )
        .bind(profile_id)
        .bind(extension_packages::activity_board::PACKAGE_ID)
        .bind(user_id)
        .bind(ACTIVITY_BOARD_STATE_KEY)
        .bind(&encoded)
        .bind(expected)
        .fetch_optional(pool)
        .await
    } else {
        sqlx::query_scalar::<_, i64>(
            "INSERT INTO extension_user_data
                 (profile_id, package_id, user_id, key, value, revision, updated_at)
             VALUES ($1, $2, $3, $4, $5, 1, now())
             ON CONFLICT (profile_id, package_id, user_id, key) DO NOTHING
             RETURNING revision",
        )
        .bind(profile_id)
        .bind(extension_packages::activity_board::PACKAGE_ID)
        .bind(user_id)
        .bind(ACTIVITY_BOARD_STATE_KEY)
        .bind(&encoded)
        .fetch_optional(pool)
        .await
    }
}

/// Applies one event to persisted `rox.activity-board` state using optimistic retries.
pub(crate) async fn record_activity_board_event(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: &str,
    event_id: &str,
    activity: SessionActivity,
    now_ms: i64,
) -> Result<bool, sqlx::Error> {
    for _ in 0..4 {
        let (mut state, rev) = load_activity_board_state(pool, profile_id, user_id).await?;
        let mut next_activity = activity.clone();
        if next_activity.sequence == 0 {
            next_activity.sequence = state.next_sequence.saturating_add(1);
        }
        let engine = state.hydrate_engine();
        let host = PersistedActivityBoardHost { now_ms, engine };
        let accepted = ActivityBoard::on_event(&host, event_id, next_activity.clone())
            .map_err(|err| sqlx::Error::Protocol(format!("{}: {}", err.code, err.detail)))?;
        if !accepted {
            return Ok(false);
        }
        if !state.apply_event(event_id, next_activity, now_ms) {
            return Ok(false);
        }
        if save_activity_board_state(pool, profile_id, user_id, &state, rev)
            .await?
            .is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Loads persisted `rox.activity-board` state hydrated into a [`BoardEngine`].
pub(crate) async fn load_hydrated_board_engine(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: &str,
) -> Result<BoardEngine, sqlx::Error> {
    let (state, _) = load_activity_board_state(pool, profile_id, user_id).await?;
    Ok(state.hydrate_engine())
}

struct PersistedActivityBoardHost {
    now_ms: i64,
    engine: BoardEngine,
}

impl ActivityBoardHost for PersistedActivityBoardHost {
    fn now_ms(&self) -> i64 {
        self.now_ms
    }

    fn stale_after_seconds(&self) -> u64 {
        60
    }

    fn group_by(&self) -> GroupBy {
        GroupBy::Project
    }

    fn recent_completed_limit(&self) -> usize {
        20
    }

    fn engine(&self) -> &BoardEngine {
        &self.engine
    }
}

struct ActivityBoardEventHandler;

#[async_trait::async_trait]
impl ExtensionEventHandler for ActivityBoardEventHandler {
    fn package_id(&self) -> &str {
        extension_packages::activity_board::PACKAGE_ID
    }

    fn contribution_id(&self) -> &str {
        "on-session-event"
    }

    fn events(&self) -> &'static [&'static str] {
        &[
            "session.opened",
            "session.turn-started",
            "session.turn-finished",
            "session.turn-interrupted",
            "session.closed",
            "session.updated",
        ]
    }

    async fn handle(&self, pool: &PgPool, ctx: &EventDeliveryContext) -> Result<(), String> {
        let session_id = ctx
            .payload
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "missing sessionId".to_owned())?
            .to_owned();
        let title = ctx
            .payload
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Agent Session")
            .to_owned();
        let now_ms = ctx.occurred_at.timestamp_millis();
        let column = match ctx.event_name.as_str() {
            "session.turn-started" | "session.opened" => BoardColumn::Working,
            "session.turn-interrupted" => BoardColumn::Failed,
            "session.turn-finished" => {
                if ctx.payload.get("outcome").and_then(Value::as_str) == Some("error") {
                    BoardColumn::Failed
                } else {
                    BoardColumn::Completed
                }
            }
            "session.closed" => BoardColumn::Completed,
            "session.updated" => match ctx.payload.get("status").and_then(Value::as_str) {
                Some("waiting") => BoardColumn::Attention,
                Some("failed") => BoardColumn::Failed,
                Some("done") => BoardColumn::Completed,
                _ => BoardColumn::Working,
            },
            _ => BoardColumn::Working,
        };
        let completed_at_ms = (column == BoardColumn::Completed).then_some(now_ms);
        let activity = SessionActivity {
            session_id,
            project_id: ctx
                .payload
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned(),
            project_name: ctx
                .payload
                .get("projectName")
                .and_then(Value::as_str)
                .unwrap_or("Rox")
                .to_owned(),
            title,
            executor_id: ctx
                .payload
                .get("harness")
                .and_then(Value::as_str)
                .unwrap_or("rox-inmem")
                .to_owned(),
            executor_health: ExecutorHealth::Connected,
            column,
            attention_reason: (column == BoardColumn::Attention)
                .then(|| "waiting_for_input".to_owned()),
            completed_at_ms,
            sequence: 0,
        };
        record_activity_board_event(
            pool,
            ctx.profile_id,
            &ctx.user_id,
            &ctx.event_id.to_string(),
            activity,
            now_ms,
        )
        .await
        .map(|_| ())
        .map_err(|err| err.to_string())
    }
}

// ---------------------------------------------------------------------------
// Session lineage edges & `rox.work-cost` rollup
// ---------------------------------------------------------------------------

/// Loads accessible parent/child session edges rooted at `root_session_id`
/// from `agent_session` joined with `agent_session_source.acting_session_id`.
pub(crate) async fn load_session_edges(
    pool: &PgPool,
    user_id: &str,
    root_session_id: Uuid,
) -> Result<Vec<SessionEdge>, sqlx::Error> {
    let rows = sqlx::query(
        "WITH RECURSIVE tree(id, depth) AS (
             SELECT s.id, 0
             FROM agent_session s
             WHERE s.id = $2
               AND (
                   s.owner_id = $1
                   OR EXISTS (
                       SELECT 1 FROM entity_access ea
                       WHERE ea.entity_id = s.id AND ea.entity_type = 'agent_session'
                         AND (
                             ea.source_id = $1
                             OR ea.source_id IN (
                                 SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $1
                             )
                             OR ea.source_id IN (
                                 SELECT cp.channel_id::text
                                 FROM comms_channel_participants cp
                                 WHERE cp.user_id = $1 AND cp.left_at IS NULL
                             )
                         )
                   )
               )
             UNION
             SELECT child.id, tree.depth + 1
             FROM agent_session child
             JOIN agent_session_source src ON src.id = child.source_id
             JOIN tree ON src.acting_session_id = tree.id
             WHERE tree.depth < 16
               AND (
                   child.owner_id = $1
                   OR EXISTS (
                       SELECT 1 FROM entity_access ea
                       WHERE ea.entity_id = child.id AND ea.entity_type = 'agent_session'
                         AND (
                             ea.source_id = $1
                             OR ea.source_id IN (
                                 SELECT tu.team_id::text FROM team_user tu WHERE tu.user_id = $1
                             )
                             OR ea.source_id IN (
                                 SELECT cp.channel_id::text
                                 FROM comms_channel_participants cp
                                 WHERE cp.user_id = $1 AND cp.left_at IS NULL
                             )
                         )
                   )
               )
         )
         SELECT src.acting_session_id AS parent_id, child.id AS child_id
         FROM agent_session child
         JOIN agent_session_source src ON src.id = child.source_id
         WHERE src.acting_session_id IN (SELECT id FROM tree)
           AND child.id IN (SELECT id FROM tree)",
    )
    .bind(user_id)
    .bind(root_session_id)
    .fetch_all(pool)
    .await?;

    let mut edges = Vec::with_capacity(rows.len());
    for row in rows {
        let parent_id: Uuid = row.try_get("parent_id")?;
        let child_id: Uuid = row.try_get("child_id")?;
        edges.push(SessionEdge {
            parent_id: parent_id.to_string(),
            child_id: child_id.to_string(),
        });
    }
    Ok(edges)
}

/// Computes and persists a `rox.work-cost` report including child session usage
/// resolved via [`load_session_edges`].
pub(crate) async fn compute_work_cost_report_with_edges(
    pool: &PgPool,
    profile_id: Uuid,
    install_id: Uuid,
    user_id: &str,
    session_id: Uuid,
) -> Result<(Value, i64), sqlx::Error> {
    let settings = load_install_settings(pool, install_id).await?;
    let display_currency = settings
        .get("display-currency")
        .and_then(Value::as_str)
        .unwrap_or("USD")
        .to_ascii_uppercase();
    let exchange_rate = settings
        .get("exchange-rate")
        .and_then(Value::as_f64)
        .filter(|rate| *rate > 0.0)
        .unwrap_or(1.0);
    let session_budget_usd = settings
        .get("session-budget-usd")
        .and_then(Value::as_f64)
        .filter(|budget| *budget > 0.0);
    let budget_includes_children = settings
        .get("budget-includes-children")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let edges = load_session_edges(pool, user_id, session_id).await?;
    let root_str = session_id.to_string();
    let family_ids = collect_family(&root_str, &edges);
    let family_uuids: Vec<Uuid> = family_ids
        .iter()
        .filter_map(|raw| Uuid::parse_str(raw).ok())
        .collect();

    let pricing_rows = sqlx::query(
        "SELECT model,
                price_per_million_in::double precision AS price_in,
                price_per_million_out::double precision AS price_out
         FROM ai_pricing",
    )
    .fetch_all(pool)
    .await?;

    let mut models = BTreeMap::new();
    for row in pricing_rows {
        let model: String = row.try_get("model")?;
        let price_in: f64 = row.try_get("price_in")?;
        let price_out: f64 = row.try_get("price_out")?;
        models.insert(
            model,
            ModelRate {
                input_per_million: price_in,
                output_per_million: price_out,
                cache_read_per_million: Some(price_in * 0.1),
                cache_write_per_million: Some(price_in * 1.25),
            },
        );
    }

    let usage_rows = sqlx::query(
        "SELECT id, agent_session_id, entity, model,
                input_tokens, output_tokens, cache_read_input_tokens, cache_write_input_tokens
         FROM ai_usage
         WHERE agent_session_id = ANY($1) OR entity = ANY($1)
         ORDER BY created_at ASC",
    )
    .bind(&family_uuids)
    .fetch_all(pool)
    .await?;

    let calls: Vec<UsageCall> = usage_rows
        .into_iter()
        .enumerate()
        .map(|(idx, row)| {
            let id: Uuid = row.try_get("id").unwrap_or_default();
            let sid: Option<Uuid> = row.try_get("agent_session_id").ok().flatten();
            let entity: Option<Uuid> = row.try_get("entity").ok().flatten();
            let call_session = sid.or(entity).unwrap_or(session_id).to_string();
            let model: String = row.try_get("model").unwrap_or_default();
            let input: i64 = row.try_get("input_tokens").unwrap_or(0);
            let output: i64 = row.try_get("output_tokens").unwrap_or(0);
            let cache_read: i64 = row.try_get("cache_read_input_tokens").unwrap_or(0);
            let cache_write: i64 = row.try_get("cache_write_input_tokens").unwrap_or(0);
            UsageCall {
                call_id: id.to_string(),
                session_id: call_session,
                step_index: (idx + 1) as u32,
                model,
                tokens: TokenUsage {
                    input: input.max(0) as u64,
                    output: output.max(0) as u64,
                    cache_read: cache_read.max(0) as u64,
                    cache_write: cache_write.max(0) as u64,
                },
            }
        })
        .collect();

    let host = EdgeAwareWorkCostHost {
        display_currency,
        exchange_rate,
        session_budget_usd,
        budget_includes_children,
        pricing: PricingTable {
            version: 1,
            currency: "USD".to_owned(),
            models,
        },
        edges,
        calls,
        cache: WorkCostCache::default(),
    };

    let report = WorkCost::on_turn_finished(&host, &root_str)
        .map_err(|err| sqlx::Error::Protocol(format!("{}: {}", err.code, err.detail)))?;
    let rev = sqlx::query_scalar::<_, i64>(
        "INSERT INTO extension_user_data
             (profile_id, package_id, user_id, key, value, revision, updated_at)
         VALUES ($1, $2, $3, $4, $5, 1, now())
         ON CONFLICT (profile_id, package_id, user_id, key)
         DO UPDATE SET value = EXCLUDED.value,
                       revision = extension_user_data.revision + 1,
                       updated_at = now()
         RETURNING revision",
    )
    .bind(profile_id)
    .bind(extension_packages::work_cost::PACKAGE_ID)
    .bind(user_id)
    .bind(format!("report/{session_id}"))
    .bind(&report)
    .fetch_one(pool)
    .await?;

    Ok((report, rev))
}

struct EdgeAwareWorkCostHost {
    display_currency: String,
    exchange_rate: f64,
    session_budget_usd: Option<f64>,
    budget_includes_children: bool,
    pricing: PricingTable,
    edges: Vec<SessionEdge>,
    calls: Vec<UsageCall>,
    cache: WorkCostCache,
}

impl WorkCostHost for EdgeAwareWorkCostHost {
    fn has_usage_permission(&self) -> bool {
        true
    }

    fn display_currency(&self) -> String {
        self.display_currency.clone()
    }

    fn exchange_rate(&self) -> f64 {
        self.exchange_rate
    }

    fn session_budget_usd(&self) -> Option<f64> {
        self.session_budget_usd
    }

    fn budget_includes_children(&self) -> bool {
        self.budget_includes_children
    }

    fn load_pricing(&self) -> Result<PricingTable, extension_packages::work_cost::PackageError> {
        Ok(self.pricing.clone())
    }

    fn load_session_edges(
        &self,
    ) -> Result<Vec<SessionEdge>, extension_packages::work_cost::PackageError> {
        Ok(self.edges.clone())
    }

    fn load_usage_for_sessions(
        &self,
        session_ids: &[String],
    ) -> Result<Vec<UsageCall>, extension_packages::work_cost::PackageError> {
        Ok(self
            .calls
            .iter()
            .filter(|call| session_ids.iter().any(|id| id == &call.session_id))
            .cloned()
            .collect())
    }

    fn cache(&self) -> &WorkCostCache {
        &self.cache
    }
}

struct WorkCostEventHandler;

#[async_trait::async_trait]
impl ExtensionEventHandler for WorkCostEventHandler {
    fn package_id(&self) -> &str {
        extension_packages::work_cost::PACKAGE_ID
    }

    fn contribution_id(&self) -> &str {
        "on-turn-finished"
    }

    fn events(&self) -> &'static [&'static str] {
        &["session.turn-finished", "session.closed"]
    }

    async fn handle(&self, pool: &PgPool, ctx: &EventDeliveryContext) -> Result<(), String> {
        let sid_str = ctx
            .payload
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing sessionId".to_owned())?;
        let sid = Uuid::parse_str(sid_str).map_err(|_| "invalid sessionId".to_owned())?;
        if !has_session_access(pool, sid, &ctx.user_id)
            .await
            .map_err(|err| err.code.to_owned())?
        {
            return Ok(());
        }
        compute_work_cost_report_with_edges(pool, ctx.profile_id, ctx.install_id, &ctx.user_id, sid)
            .await
            .map(|_| ())
            .map_err(|err| err.to_string())
    }
}

// ---------------------------------------------------------------------------
// Settings, grants & configured `rox.agent-traces` host
// ---------------------------------------------------------------------------

/// Loads the settings JSON object of `install_id` from `extension_install_settings`.
pub(crate) async fn load_install_settings(
    pool: &PgPool,
    install_id: Uuid,
) -> Result<Value, sqlx::Error> {
    let settings = sqlx::query_scalar::<_, Value>(
        "SELECT settings FROM extension_install_settings WHERE install_id = $1",
    )
    .bind(install_id)
    .fetch_optional(pool)
    .await?;
    Ok(settings.unwrap_or_else(|| json!({})))
}

/// Checks whether `install_id` holds an active (unrevoked, unconsumed) grant for `capability`.
pub(crate) async fn has_live_capability_grant(
    pool: &PgPool,
    install_id: Uuid,
    capability: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
             SELECT 1 FROM extension_grants
             WHERE install_id = $1
               AND capability = $2
               AND revoked_at IS NULL
               AND consumed_at IS NULL
         )",
    )
    .bind(install_id)
    .bind(capability)
    .fetch_one(pool)
    .await
}

/// `rox.agent-traces` host reading real install settings and delegating OTLP
/// export to a pluggable HTTP callback.
pub(crate) struct ConfiguredTracesHost {
    pub(crate) pool: PgPool,
    pub(crate) profile_id: Uuid,
    pub(crate) install_id: Uuid,
    pub(crate) user_id: String,
    pub(crate) settings: Value,
    pub(crate) network_connect_granted: bool,
    pub(crate) otlp_exporter: Option<OtlpExportCallback>,
}

impl ConfiguredTracesHost {
    /// Loads settings and `network.connect` grant status for `install_id`.
    pub(crate) async fn load(
        pool: PgPool,
        profile_id: Uuid,
        install_id: Uuid,
        user_id: String,
        otlp_exporter: Option<OtlpExportCallback>,
    ) -> Result<Self, sqlx::Error> {
        let settings = load_install_settings(&pool, install_id).await?;
        let network_connect_granted =
            has_live_capability_grant(&pool, install_id, "network.connect").await?;
        Ok(Self {
            pool,
            profile_id,
            install_id,
            user_id,
            settings,
            network_connect_granted,
            otlp_exporter,
        })
    }
}

impl AgentTracesHost for ConfiguredTracesHost {
    fn now_ms(&self) -> i64 {
        Utc::now().timestamp_millis()
    }

    fn aborted(&self) -> bool {
        false
    }

    fn setting(&self, key: &str) -> Option<Value> {
        self.settings.get(key).cloned()
    }

    fn has_network_connect(&self) -> bool {
        self.network_connect_granted && self.otlp_exporter.is_some()
    }

    async fn storage_get(&self, key: &str) -> Result<Option<TracesStored>, TracesError> {
        let row = sqlx::query(
            "SELECT value, revision FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_traces::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| TracesError::new("host_unavailable", "db"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let value: Value = row
            .try_get("value")
            .map_err(|_| TracesError::new("host_unavailable", "db"))?;
        let revision: i64 = row
            .try_get("revision")
            .map_err(|_| TracesError::new("host_unavailable", "db"))?;
        Ok(Some(TracesStored {
            value,
            revision: revision.max(0) as u64,
        }))
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, TracesError> {
        let rev = if let Some(expected) = if_revision {
            sqlx::query_scalar::<_, i64>(
                "UPDATE extension_user_data
                 SET value = $5, revision = revision + 1, updated_at = now()
                 WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4 AND revision = $6
                 RETURNING revision",
            )
            .bind(self.profile_id)
            .bind(extension_packages::agent_traces::PACKAGE_ID)
            .bind(&self.user_id)
            .bind(key)
            .bind(&value)
            .bind(expected as i64)
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| TracesError::new("host_unavailable", "db"))?
            .ok_or_else(|| TracesError::new("invalid_input", "revision conflict"))?
        } else {
            sqlx::query_scalar::<_, i64>(
                "INSERT INTO extension_user_data
                     (profile_id, package_id, user_id, key, value, revision, updated_at)
                 VALUES ($1, $2, $3, $4, $5, 1, now())
                 ON CONFLICT (profile_id, package_id, user_id, key)
                 DO UPDATE SET value = EXCLUDED.value,
                               revision = extension_user_data.revision + 1,
                               updated_at = now()
                 RETURNING revision",
            )
            .bind(self.profile_id)
            .bind(extension_packages::agent_traces::PACKAGE_ID)
            .bind(&self.user_id)
            .bind(key)
            .bind(&value)
            .fetch_one(&self.pool)
            .await
            .map_err(|_| TracesError::new("host_unavailable", "db"))?
        };
        Ok(rev.max(0) as u64)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), TracesError> {
        sqlx::query(
            "DELETE FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_traces::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .execute(&self.pool)
        .await
        .map_err(|_| TracesError::new("host_unavailable", "db"))?;
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: u32) -> Result<Vec<String>, TracesError> {
        sqlx::query_scalar::<_, String>(
            "SELECT key FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3
               AND ($4 = '' OR starts_with(key, $4))
             ORDER BY key LIMIT $5",
        )
        .bind(self.profile_id)
        .bind(extension_packages::agent_traces::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(prefix)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(|_| TracesError::new("host_unavailable", "db"))
    }

    async fn session_get(&self, session_id: &str) -> Result<TracesSessionSnapshot, TracesError> {
        let sid = Uuid::parse_str(session_id)
            .map_err(|_| TracesError::new("not_found", "invalid session id"))?;
        let val = load_session_snapshot_json(&self.pool, sid)
            .await
            .map_err(|err| TracesError::new(err.code, "session load failed"))?;
        Ok(TracesSessionSnapshot {
            id: session_id.to_owned(),
            title: val["ref"]["title"]
                .as_str()
                .unwrap_or("Agent Session")
                .to_owned(),
            status: val["status"].as_str().unwrap_or("idle").to_owned(),
        })
    }

    async fn session_journal(
        &self,
        session_id: &str,
    ) -> Result<Vec<TracesJournalEntry>, TracesError> {
        let sid = Uuid::parse_str(session_id)
            .map_err(|_| TracesError::new("not_found", "invalid session id"))?;
        let (_, traces) = load_projected_journal_raw(&self.pool, sid)
            .await
            .map_err(|_| TracesError::new("host_unavailable", "db"))?;
        Ok(traces)
    }

    async fn post_otlp(&self, endpoint: &str, payload: Value) -> Result<(), TracesError> {
        if !self.network_connect_granted {
            return Err(TracesError::new(
                "permission_denied",
                "network.connect capability is not granted",
            ));
        }
        let Some(exporter) = &self.otlp_exporter else {
            return Err(TracesError::new(
                "capability_unavailable",
                "OTLP export callback is not configured",
            ));
        };
        if !endpoint.starts_with("https://") {
            return Err(TracesError::new(
                "invalid_input",
                "OTLP endpoint must use https",
            ));
        }
        exporter(endpoint.to_owned(), payload)
            .await
            .map_err(|detail| TracesError::new("host_unavailable", detail))
    }
}

struct AgentTracesEventHandler {
    otlp_exporter: Option<OtlpExportCallback>,
}

#[async_trait::async_trait]
impl ExtensionEventHandler for AgentTracesEventHandler {
    fn package_id(&self) -> &str {
        extension_packages::agent_traces::PACKAGE_ID
    }

    fn contribution_id(&self) -> &str {
        "on-turn-finished"
    }

    fn events(&self) -> &'static [&'static str] {
        &["session.turn-finished", "session.closed"]
    }

    async fn handle(&self, pool: &PgPool, ctx: &EventDeliveryContext) -> Result<(), String> {
        let sid_str = ctx
            .payload
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing sessionId".to_owned())?;
        let host = ConfiguredTracesHost::load(
            pool.clone(),
            ctx.profile_id,
            ctx.install_id,
            ctx.user_id.clone(),
            self.otlp_exporter.clone(),
        )
        .await
        .map_err(|err| err.to_string())?;
        let delivery = TracesEventDelivery {
            event_id: ctx.event_id.to_string(),
            name: "session.turn-finished".to_owned(),
            payload: json!({ "sessionId": sid_str }),
        };
        AgentTraces::on_event(&host, delivery)
            .await
            .map(|_| ())
            .map_err(|err| format!("{}: {}", err.code, err.detail))
    }
}

// ---------------------------------------------------------------------------
// Recurring background task scheduler
// ---------------------------------------------------------------------------

/// One declared recurring background task to sync into `extension_background_tasks`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BackgroundTaskSpec {
    pub(crate) package_id: String,
    pub(crate) contribution_id: String,
    pub(crate) every_seconds: i32,
}

/// One claimed due task row executed by [`BackgroundTaskHandler`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DueBackgroundTask {
    pub(crate) install_id: Uuid,
    pub(crate) contribution_id: String,
    pub(crate) package_id: String,
    pub(crate) profile_id: Uuid,
    pub(crate) user_id: String,
    pub(crate) every_seconds: i32,
}

/// Server-side handler for a declared `backgroundTask` contribution.
#[async_trait::async_trait]
pub(crate) trait BackgroundTaskHandler: Send + Sync {
    /// Owning package id.
    fn package_id(&self) -> &str;
    /// Contribution id inside the package manifest.
    fn contribution_id(&self) -> &str;
    /// Runs one scheduled iteration.
    async fn run(&self, pool: &PgPool, task: &DueBackgroundTask) -> Result<(), String>;
}

/// Computes the next run timestamp, clamping `every_seconds` into `60..=86400`.
#[must_use]
pub(crate) fn compute_next_run_at(now: DateTime<Utc>, every_seconds: i32) -> DateTime<Utc> {
    let clamped = every_seconds.clamp(MIN_TASK_INTERVAL_SECONDS, MAX_TASK_INTERVAL_SECONDS);
    now + TimeDelta::seconds(i64::from(clamped))
}

/// Registers declared background tasks for all live installs matching `specs`.
pub(crate) async fn sync_background_tasks(
    pool: &PgPool,
    specs: &[BackgroundTaskSpec],
) -> Result<u64, sqlx::Error> {
    let mut synced = 0_u64;
    for spec in specs {
        let interval = spec
            .every_seconds
            .clamp(MIN_TASK_INTERVAL_SECONDS, MAX_TASK_INTERVAL_SECONDS);
        let result = sqlx::query(
            "INSERT INTO extension_background_tasks
                 (install_id, contribution_id, package_id, profile_id, user_id, every_seconds, next_run_at)
             SELECT i.id, $2, i.package_id, i.profile_id, COALESCE(p.user_id, i.created_by), $3, now()
             FROM extension_installs i
             JOIN extension_profiles p ON p.id = i.profile_id
             WHERE i.package_id = $1
               AND i.removed_at IS NULL
               AND p.deleted_at IS NULL
               AND COALESCE(p.user_id, i.created_by) IS NOT NULL
             ON CONFLICT (install_id, contribution_id)
             DO UPDATE SET
                 package_id = EXCLUDED.package_id,
                 profile_id = EXCLUDED.profile_id,
                 user_id = EXCLUDED.user_id,
                 every_seconds = EXCLUDED.every_seconds",
        )
        .bind(&spec.package_id)
        .bind(&spec.contribution_id)
        .bind(interval)
        .execute(pool)
        .await?;
        synced = synced.saturating_add(result.rows_affected());
    }
    Ok(synced)
}

/// Polls and runs due rows in `extension_background_tasks`.
pub(crate) struct BackgroundTaskScheduler {
    handlers: BTreeMap<(String, String), Arc<dyn BackgroundTaskHandler>>,
    poll_interval: Duration,
    task_timeout: Duration,
    lock_duration: Duration,
}

impl Default for BackgroundTaskScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl BackgroundTaskScheduler {
    /// Creates a scheduler with 15s polling, 120s task timeout, and 150s lock lease.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            handlers: BTreeMap::new(),
            poll_interval: DEFAULT_TASK_POLL_INTERVAL,
            task_timeout: DEFAULT_TASK_TIMEOUT,
            lock_duration: DEFAULT_TASK_LOCK_DURATION,
        }
    }

    /// Overrides the polling interval.
    #[must_use]
    pub(crate) fn with_poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval;
        self
    }

    /// Overrides the per-task execution timeout.
    #[must_use]
    pub(crate) fn with_task_timeout(mut self, timeout: Duration) -> Self {
        self.task_timeout = timeout;
        self
    }

    /// Overrides the row lock lease duration.
    #[must_use]
    pub(crate) fn with_lock_duration(mut self, lock_duration: Duration) -> Self {
        self.lock_duration = lock_duration;
        self
    }

    /// Registers a handler keyed by `(package_id, contribution_id)`.
    #[must_use]
    pub(crate) fn register(mut self, handler: Arc<dyn BackgroundTaskHandler>) -> Self {
        self.handlers.insert(
            (
                handler.package_id().to_owned(),
                handler.contribution_id().to_owned(),
            ),
            handler,
        );
        self
    }

    /// Claims up to 20 due rows with `FOR UPDATE SKIP LOCKED` and executes them.
    pub(crate) async fn poll_once(&self, pool: &PgPool) -> Result<usize, sqlx::Error> {
        let lock_secs = self.lock_duration.as_secs().max(1) as i64;
        let mut tx = pool.begin().await?;
        let rows = sqlx::query(
            "WITH due AS (
                 SELECT install_id, contribution_id
                 FROM extension_background_tasks
                 WHERE next_run_at <= now()
                   AND (locked_until IS NULL OR locked_until < now())
                 ORDER BY next_run_at ASC
                 LIMIT 20
                 FOR UPDATE SKIP LOCKED
             )
             UPDATE extension_background_tasks t
             SET locked_until = now() + ($1::bigint * interval '1 second')
             FROM due
             WHERE t.install_id = due.install_id
               AND t.contribution_id = due.contribution_id
             RETURNING t.install_id, t.contribution_id, t.package_id,
                       t.profile_id, t.user_id, t.every_seconds",
        )
        .bind(lock_secs)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let mut processed = 0_usize;
        for row in rows {
            let task = DueBackgroundTask {
                install_id: row.try_get("install_id")?,
                contribution_id: row.try_get("contribution_id")?,
                package_id: row.try_get("package_id")?,
                profile_id: row.try_get("profile_id")?,
                user_id: row.try_get("user_id")?,
                every_seconds: row.try_get("every_seconds")?,
            };
            self.execute_claimed(pool, task).await?;
            processed += 1;
        }
        Ok(processed)
    }

    async fn execute_claimed(
        &self,
        pool: &PgPool,
        task: DueBackgroundTask,
    ) -> Result<(), sqlx::Error> {
        let runnable = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                 SELECT 1
                 FROM extension_installs i
                 JOIN extension_profiles p ON p.id = i.profile_id
                 WHERE i.id = $1
                   AND i.removed_at IS NULL
                   AND i.enabled = true
                   AND p.deleted_at IS NULL
                   AND NOT EXISTS (
                       SELECT 1 FROM extension_safe_mode s WHERE s.user_id = $2
                   )
                   AND NOT EXISTS (
                       SELECT 1 FROM extension_temporary_enables te
                       WHERE te.install_id = i.id
                         AND te.closed_at IS NULL
                         AND te.armed_generation = i.generation
                         AND te.expires_at <= now()
                   )
             )",
        )
        .bind(task.install_id)
        .bind(&task.user_id)
        .fetch_one(pool)
        .await?;

        let (status, error_msg): (&str, Option<String>) = if !runnable {
            ("skipped", None)
        } else if let Some(handler) = self
            .handlers
            .get(&(task.package_id.clone(), task.contribution_id.clone()))
        {
            match tokio::time::timeout(self.task_timeout, handler.run(pool, &task)).await {
                Ok(Ok(())) => ("ok", None),
                Ok(Err(err)) => ("error", Some(truncate_error(&err, 512))),
                Err(_) => (
                    "timeout",
                    Some(format!(
                        "background task timed out after {}s",
                        self.task_timeout.as_secs()
                    )),
                ),
            }
        } else {
            ("unhandled", Some("no handler registered".to_owned()))
        };

        let next_run_at = compute_next_run_at(Utc::now(), task.every_seconds);
        sqlx::query(
            "UPDATE extension_background_tasks
             SET next_run_at = $3,
                 last_run_at = now(),
                 last_status = $4,
                 last_error = $5,
                 locked_until = NULL
             WHERE install_id = $1 AND contribution_id = $2",
        )
        .bind(task.install_id)
        .bind(&task.contribution_id)
        .bind(next_run_at)
        .bind(status)
        .bind(error_msg)
        .execute(pool)
        .await?;
        Ok(())
    }
}

fn truncate_error(raw: &str, max_bytes: usize) -> String {
    if raw.len() <= max_bytes {
        return raw.to_owned();
    }
    let mut end = max_bytes;
    while !raw.is_char_boundary(end) && end > 0 {
        end -= 1;
    }
    raw[..end].to_owned()
}

/// Long-running loop driving [`BackgroundTaskScheduler`] until `cancel` triggers.
pub(crate) async fn run_background_task_scheduler(
    pool: PgPool,
    scheduler: Arc<BackgroundTaskScheduler>,
    cancel: CancellationToken,
) {
    let interval = scheduler.poll_interval;
    loop {
        if let Err(err) = scheduler.poll_once(&pool).await {
            tracing::warn!(error = ?err, "extension background task poll failed");
        }
        tokio::select! {
            biased;
            _ = cancel.cancelled() => break,
            _ = tokio::time::sleep(interval) => {}
        }
    }
}

// ---------------------------------------------------------------------------
// `beforeToolCallAdvisor` registry bridging `rox.agent.action-review`
// ---------------------------------------------------------------------------

/// Optional model-completion callback backing `rox.agent.action-review`.
pub(crate) type ActionReviewModelCallback = Arc<
    dyn Fn(String, String, String) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>>
        + Send
        + Sync,
>;

/// Monotonic narrowing wrapper over `rox.agent.action-review::combine_with_host_policy`.
#[must_use]
pub(crate) fn narrow_action_review_outcome(
    host_verdict: HostVerdict,
    advisory: &AdvisoryOutcome,
) -> EffectiveVerdict {
    combine_with_host_policy(host_verdict, advisory)
}

/// Registry resolving enabled `rox.agent.action-review` installs as [`BeforeToolCallAdvisor`]s.
#[derive(Clone)]
pub(crate) struct BeforeToolCallAdvisorRegistry {
    pool: PgPool,
    model_callback: Option<ActionReviewModelCallback>,
    timeout: Duration,
}

impl BeforeToolCallAdvisorRegistry {
    /// Creates an advisor registry backed by `pool`.
    #[must_use]
    pub(crate) fn new(pool: PgPool, model_callback: Option<ActionReviewModelCallback>) -> Self {
        Self {
            pool,
            model_callback,
            timeout: MAX_ADVISOR_TIMEOUT,
        }
    }

    /// Overrides the advisor timeout ceiling (clamped to <= 500 ms).
    #[must_use]
    pub(crate) fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout.min(MAX_ADVISOR_TIMEOUT);
        self
    }

    /// Wraps this registry as a [`ToolGate`](extensions::compose::tool_gate::ToolGate) advisor source.
    #[must_use]
    pub(crate) fn as_advisor_source(self: &Arc<Self>) -> Arc<dyn AdvisorSource> {
        Arc::clone(self) as Arc<dyn AdvisorSource>
    }

    /// Returns enabled `beforeToolCallAdvisor` instances for `profile_id` and `user_id`.
    pub(crate) async fn list_enabled_advisors(
        &self,
        profile_id: ProfileId,
        user_id: &str,
    ) -> Vec<Arc<dyn BeforeToolCallAdvisor>> {
        let install = sqlx::query_scalar::<_, Uuid>(
            "SELECT i.id
             FROM extension_installs i
             JOIN extension_profiles p ON p.id = i.profile_id
             WHERE i.profile_id = $1
               AND i.package_id = $2
               AND i.removed_at IS NULL
               AND i.enabled = true
               AND p.deleted_at IS NULL
               AND NOT EXISTS (
                   SELECT 1 FROM extension_safe_mode s WHERE s.user_id = $3
               )
               AND NOT EXISTS (
                   SELECT 1 FROM extension_temporary_enables te
                   WHERE te.install_id = i.id
                     AND te.closed_at IS NULL
                     AND te.armed_generation = i.generation
                     AND te.expires_at <= now()
               )
             LIMIT 1",
        )
        .bind(profile_id.0)
        .bind(extension_packages::action_review::PACKAGE_ID)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await;

        let Ok(Some(install_id)) = install else {
            return Vec::new();
        };
        let settings = load_install_settings(&self.pool, install_id)
            .await
            .unwrap_or_else(|_| json!({}));
        let has_sessions_read = has_live_capability_grant(&self.pool, install_id, "sessions.read")
            .await
            .unwrap_or(false);
        let has_model_call = has_live_capability_grant(&self.pool, install_id, "model.call")
            .await
            .unwrap_or(false);
        let Ok(package_id) = PackageId::parse(extension_packages::action_review::PACKAGE_ID) else {
            return Vec::new();
        };

        vec![Arc::new(ActionReviewAdvisor {
            pool: self.pool.clone(),
            profile_id: profile_id.0,
            user_id: user_id.to_owned(),
            package_id,
            settings,
            has_sessions_read,
            has_model_call,
            model_callback: self.model_callback.clone(),
            timeout: self.timeout,
        })]
    }
}

impl AdvisorSource for BeforeToolCallAdvisorRegistry {
    fn advisors_for<'a>(
        &'a self,
        profile_id: ProfileId,
        user_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Vec<Arc<dyn BeforeToolCallAdvisor>>> + Send + 'a>> {
        Box::pin(async move { self.list_enabled_advisors(profile_id, user_id).await })
    }
}

struct ActionReviewAdvisor {
    pool: PgPool,
    profile_id: Uuid,
    user_id: String,
    package_id: PackageId,
    settings: Value,
    has_sessions_read: bool,
    has_model_call: bool,
    model_callback: Option<ActionReviewModelCallback>,
    timeout: Duration,
}

impl ActionReviewAdvisor {
    fn fail_closed(&self) -> bool {
        self.settings
            .get("fail-closed")
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    fn effect_class_of(tool: &ToolRef) -> ToolEffectClass {
        match tool {
            ToolRef::Native {
                tool_kind: ToolKind::ReadOnly,
                ..
            } => ToolEffectClass::ReadOnly,
            ToolRef::Native {
                tool_kind: ToolKind::Destructive,
                ..
            } => ToolEffectClass::Destructive,
            ToolRef::Native {
                tool_kind: ToolKind::Write,
                ..
            }
            | ToolRef::Package { .. }
            | ToolRef::Harness { .. } => ToolEffectClass::Write,
            ToolRef::RemoteMcp { .. } => ToolEffectClass::External,
        }
    }

    fn map_failure(
        &self,
        effect_class: ToolEffectClass,
        detail: &str,
    ) -> Result<AdvisoryVerdict, ErrorCode> {
        if self.fail_closed() && !matches!(effect_class, ToolEffectClass::ReadOnly) {
            Ok(AdvisoryVerdict::RecommendHold {
                reason: format!("action_review_hold: {detail}"),
                risk_level: AdvisoryRiskLevel::High,
            })
        } else {
            Ok(AdvisoryVerdict::Warn {
                note: format!("action_review_degraded: {detail}"),
                risk_level: AdvisoryRiskLevel::Medium,
            })
        }
    }
}

#[async_trait::async_trait]
impl BeforeToolCallAdvisor for ActionReviewAdvisor {
    fn package_id(&self) -> &PackageId {
        &self.package_id
    }

    fn contribution_id(&self) -> &str {
        "on-before-tool-call"
    }

    fn timeout(&self) -> Duration {
        self.timeout.min(MAX_ADVISOR_TIMEOUT)
    }

    async fn advise(&self, view: &RedactedToolCallView) -> Result<AdvisoryVerdict, ErrorCode> {
        let effect_class = Self::effect_class_of(&view.tool);
        let reviewed_tools = self
            .settings
            .get("reviewed-tools")
            .and_then(Value::as_str)
            .unwrap_or("write-and-external");
        if reviewed_tools != "all" && matches!(effect_class, ToolEffectClass::ReadOnly) {
            return Ok(AdvisoryVerdict::Pass);
        }

        let host = PgActionReviewHost {
            pool: self.pool.clone(),
            profile_id: self.profile_id,
            user_id: self.user_id.clone(),
            settings: self.settings.clone(),
            has_sessions_read: self.has_sessions_read,
            has_model_call: self.has_model_call,
            model_callback: self.model_callback.clone(),
        };
        let pending = PendingToolCall {
            call_id: Uuid::now_v7().to_string(),
            session_id: view.session_id.to_string(),
            tool_name: view.tool.display_name(),
            effect_class,
            arguments: view
                .redacted_args_preview
                .as_deref()
                .map(|preview| Value::String(preview.to_owned()))
                .unwrap_or(Value::Null),
            user_request: String::new(),
        };

        let inner_cap = self.timeout().min(ADVISOR_INNER_TIMEOUT);
        match tokio::time::timeout(
            inner_cap,
            ActionReview::review_before_tool_call(&host, &pending, HostVerdict::Run),
        )
        .await
        {
            Ok(Ok(record)) => {
                match narrow_action_review_outcome(HostVerdict::Run, &record.advisor_outcome) {
                    EffectiveVerdict::Refuse => Ok(AdvisoryVerdict::RecommendHold {
                        reason: "action_review_refused".to_owned(),
                        risk_level: AdvisoryRiskLevel::High,
                    }),
                    EffectiveVerdict::Prompt => {
                        let (summary, risk_level) = match record.advisor_outcome {
                            AdvisoryOutcome::Hold { code, risk, reason } => (
                                format!("{code}: {reason}"),
                                match risk {
                                    Some(extension_packages::action_review::RiskLevel::Low) => {
                                        AdvisoryRiskLevel::Low
                                    }
                                    Some(extension_packages::action_review::RiskLevel::Medium) => {
                                        AdvisoryRiskLevel::Medium
                                    }
                                    Some(extension_packages::action_review::RiskLevel::High)
                                    | None => AdvisoryRiskLevel::High,
                                },
                            ),
                            _ => ("action_review_hold".to_owned(), AdvisoryRiskLevel::High),
                        };
                        Ok(AdvisoryVerdict::RecommendHold {
                            reason: summary,
                            risk_level,
                        })
                    }
                    EffectiveVerdict::Run => match record.advisor_outcome {
                        AdvisoryOutcome::Advise {
                            risk: extension_packages::action_review::RiskLevel::Medium,
                            reason: Some(reason),
                            ..
                        } => Ok(AdvisoryVerdict::Warn {
                            note: reason,
                            risk_level: AdvisoryRiskLevel::Medium,
                        }),
                        _ => Ok(AdvisoryVerdict::Pass),
                    },
                }
            }
            Ok(Err(err)) => {
                self.map_failure(effect_class, &format!("{}: {}", err.code, err.detail))
            }
            Err(_) => self.map_failure(effect_class, "review timed out"),
        }
    }
}

struct PgActionReviewHost {
    pool: PgPool,
    profile_id: Uuid,
    user_id: String,
    settings: Value,
    has_sessions_read: bool,
    has_model_call: bool,
    model_callback: Option<ActionReviewModelCallback>,
}

impl ActionReviewHost for PgActionReviewHost {
    async fn storage_get(
        &self,
        key: &str,
    ) -> Result<Option<ActionReviewStored>, ActionReviewError> {
        let row = sqlx::query(
            "SELECT value, revision FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::action_review::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ActionReviewError::new("host_unavailable", "db"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let value: Value = row
            .try_get("value")
            .map_err(|_| ActionReviewError::new("host_unavailable", "db"))?;
        let revision: i64 = row
            .try_get("revision")
            .map_err(|_| ActionReviewError::new("host_unavailable", "db"))?;
        Ok(Some(ActionReviewStored {
            value,
            revision: revision.max(0) as u64,
        }))
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, ActionReviewError> {
        let rev = if let Some(expected) = if_revision {
            sqlx::query_scalar::<_, i64>(
                "UPDATE extension_user_data
                 SET value = $5, revision = revision + 1, updated_at = now()
                 WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4 AND revision = $6
                 RETURNING revision",
            )
            .bind(self.profile_id)
            .bind(extension_packages::action_review::PACKAGE_ID)
            .bind(&self.user_id)
            .bind(key)
            .bind(&value)
            .bind(expected as i64)
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| ActionReviewError::new("host_unavailable", "db"))?
            .ok_or_else(|| ActionReviewError::new("invalid_input", "revision conflict"))?
        } else {
            sqlx::query_scalar::<_, i64>(
                "INSERT INTO extension_user_data
                     (profile_id, package_id, user_id, key, value, revision, updated_at)
                 VALUES ($1, $2, $3, $4, $5, 1, now())
                 ON CONFLICT (profile_id, package_id, user_id, key)
                 DO UPDATE SET value = EXCLUDED.value,
                               revision = extension_user_data.revision + 1,
                               updated_at = now()
                 RETURNING revision",
            )
            .bind(self.profile_id)
            .bind(extension_packages::action_review::PACKAGE_ID)
            .bind(&self.user_id)
            .bind(key)
            .bind(&value)
            .fetch_one(&self.pool)
            .await
            .map_err(|_| ActionReviewError::new("host_unavailable", "db"))?
        };
        Ok(rev.max(0) as u64)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), ActionReviewError> {
        sqlx::query(
            "DELETE FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3 AND key = $4",
        )
        .bind(self.profile_id)
        .bind(extension_packages::action_review::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(key)
        .execute(&self.pool)
        .await
        .map_err(|_| ActionReviewError::new("host_unavailable", "db"))?;
        Ok(())
    }

    async fn storage_list(
        &self,
        prefix: &str,
        limit: usize,
    ) -> Result<Vec<String>, ActionReviewError> {
        sqlx::query_scalar::<_, String>(
            "SELECT key FROM extension_user_data
             WHERE profile_id = $1 AND package_id = $2 AND user_id = $3
               AND ($4 = '' OR starts_with(key, $4))
             ORDER BY key LIMIT $5",
        )
        .bind(self.profile_id)
        .bind(extension_packages::action_review::PACKAGE_ID)
        .bind(&self.user_id)
        .bind(prefix)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ActionReviewError::new("host_unavailable", "db"))
    }

    async fn session_exists(&self, session_id: &str) -> Result<bool, ActionReviewError> {
        let sid = Uuid::parse_str(session_id)
            .map_err(|_| ActionReviewError::new("not_found", "invalid session id"))?;
        has_session_access(&self.pool, sid, &self.user_id)
            .await
            .map_err(|err| ActionReviewError::new(err.code, "session access check failed"))
    }

    fn has_capability(&self, capability: &str) -> bool {
        match capability {
            "sessions.read" => self.has_sessions_read,
            "model.call" => self.has_model_call,
            _ => false,
        }
    }

    async fn model_complete(
        &self,
        session_id: &str,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, ActionReviewError> {
        let Some(callback) = &self.model_callback else {
            return Err(ActionReviewError::new(
                "capability_unavailable",
                "action review model callback is not configured",
            ));
        };
        callback(
            session_id.to_owned(),
            system_prompt.to_owned(),
            user_prompt.to_owned(),
        )
        .await
        .map_err(|detail| ActionReviewError::new("host_unavailable", detail))
    }

    async fn cancel_inflight_reviews(&self) -> Result<usize, ActionReviewError> {
        Ok(0)
    }

    fn setting(&self, key: &str) -> Option<Value> {
        self.settings.get(key).cloned()
    }

    fn now_ms(&self) -> u64 {
        Utc::now().timestamp_millis().max(0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use extension_packages::action_review::RiskLevel;

    #[test]
    fn event_dedup_key_distinguishes_install_and_contribution() {
        let event_id = Uuid::from_u128(10);
        let install_a = Uuid::from_u128(20);
        let install_b = Uuid::from_u128(30);
        assert_ne!(
            event_dedup_key(event_id, install_a, "on-event"),
            event_dedup_key(event_id, install_b, "on-event")
        );
        assert_ne!(
            event_dedup_key(event_id, install_a, "on-a"),
            event_dedup_key(event_id, install_a, "on-b")
        );
        assert_eq!(ALL_MANIFEST_EVENTS.len(), 13);
    }

    #[test]
    fn next_run_at_clamps_and_advances() {
        let now = DateTime::from_timestamp(1_700_000_000, 0).expect("valid ts");
        assert_eq!(compute_next_run_at(now, 5), now + TimeDelta::seconds(60));
        assert_eq!(compute_next_run_at(now, 300), now + TimeDelta::seconds(300));
        assert_eq!(
            compute_next_run_at(now, 200_000),
            now + TimeDelta::seconds(86_400)
        );
    }

    #[test]
    fn activity_board_state_roundtrips_and_deduplicates() {
        let mut state = PersistedBoardState::default();
        let activity = SessionActivity {
            session_id: "sess-1".to_owned(),
            project_id: "proj-1".to_owned(),
            project_name: "Macro".to_owned(),
            title: "Wave 0".to_owned(),
            executor_id: "rox-inmem".to_owned(),
            executor_health: ExecutorHealth::Connected,
            column: BoardColumn::Working,
            attention_reason: None,
            completed_at_ms: None,
            sequence: 0,
        };
        assert!(state.apply_event("evt-1", activity.clone(), 1_000));
        assert!(!state.apply_event("evt-1", activity, 1_100));

        let mut done = state.sessions["sess-1"].activity.clone();
        done.column = BoardColumn::Completed;
        done.completed_at_ms = Some(2_000);
        done.sequence = 0;
        assert!(state.apply_event("evt-2", done, 2_000));

        let encoded = serde_json::to_string(&state).expect("serialize board state");
        let decoded: PersistedBoardState =
            serde_json::from_str(&encoded).expect("deserialize board state");
        assert_eq!(decoded, state);

        let engine = decoded.hydrate_engine();
        let snapshot = engine.build_snapshot(GroupBy::Project, 10, 2_500, 60, None);
        assert_eq!(snapshot.completed.len(), 1);
        assert_eq!(snapshot.completed[0].session_id, "sess-1");
        assert_eq!(snapshot.completed[0].column, BoardColumn::Completed);
    }

    #[test]
    fn advisor_narrowing_is_strictly_monotonic() {
        let hold = AdvisoryOutcome::Hold {
            code: "action_review/denied".to_owned(),
            risk: Some(RiskLevel::High),
            reason: "risky write".to_owned(),
        };
        assert_eq!(
            narrow_action_review_outcome(HostVerdict::Refuse, &AdvisoryOutcome::NoOpinion),
            EffectiveVerdict::Refuse
        );
        assert_eq!(
            narrow_action_review_outcome(HostVerdict::Refuse, &hold),
            EffectiveVerdict::Refuse
        );
        assert_eq!(
            narrow_action_review_outcome(HostVerdict::Prompt, &AdvisoryOutcome::NoOpinion),
            EffectiveVerdict::Prompt
        );
        assert_eq!(
            narrow_action_review_outcome(HostVerdict::Run, &hold),
            EffectiveVerdict::Prompt
        );
        assert_eq!(
            narrow_action_review_outcome(HostVerdict::Run, &AdvisoryOutcome::NoOpinion),
            EffectiveVerdict::Run
        );
    }

    #[tokio::test]
    async fn action_review_failure_holds_risky_tools_and_warns_for_readonly() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/test")
            .expect("lazy pool");
        let advisor = ActionReviewAdvisor {
            pool,
            profile_id: Uuid::from_u128(1),
            user_id: "user-1".to_owned(),
            package_id: PackageId::parse(extension_packages::action_review::PACKAGE_ID)
                .expect("package id"),
            settings: json!({ "fail-closed": true }),
            has_sessions_read: true,
            has_model_call: true,
            model_callback: None,
            timeout: MAX_ADVISOR_TIMEOUT,
        };
        let risky = advisor
            .map_failure(ToolEffectClass::Destructive, "timeout")
            .expect("verdict");
        assert!(matches!(risky, AdvisoryVerdict::RecommendHold { .. }));
        let ro = advisor
            .map_failure(ToolEffectClass::ReadOnly, "timeout")
            .expect("verdict");
        assert!(matches!(ro, AdvisoryVerdict::Warn { .. }));
        assert_eq!(
            ActionReviewAdvisor::effect_class_of(&ToolRef::RemoteMcp {
                connection: "slack".to_owned(),
                tool: "post".to_owned(),
            }),
            ToolEffectClass::External
        );
    }

    #[tokio::test]
    async fn configured_traces_host_refuses_otlp_without_grant_or_exporter() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/test")
            .expect("lazy pool");
        let host = ConfiguredTracesHost {
            pool,
            profile_id: Uuid::from_u128(1),
            install_id: Uuid::from_u128(2),
            user_id: "user-1".to_owned(),
            settings: json!({ "auto-export": true, "otlp-endpoint": "https://otlp.example" }),
            network_connect_granted: false,
            otlp_exporter: None,
        };
        assert_eq!(host.setting("auto-export"), Some(json!(true)));
        assert!(!host.has_network_connect());
        let err = host
            .post_otlp("https://otlp.example", json!({}))
            .await
            .expect_err("must not fake Ok(())");
        assert_eq!(err.code, "permission_denied");
    }
}
