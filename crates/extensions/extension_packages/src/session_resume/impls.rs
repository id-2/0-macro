pub use super::host::{Host, SessionState, Stored};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.agent.session-resume";
pub const VERSION: &str = "0.1.1";
pub const QUEUE_CONTROL_KEY: &str = "control/queue";
pub const DEFAULT_BASE_BACKOFF_MS: u64 = 5_000;
pub const DEFAULT_MAX_BACKOFF_MS: u64 = 300_000;
pub const MIN_QUOTA_BACKOFF_MS: u64 = 60_000;

/// Continuation prompt ported from `@deepseek-ai/dsh-session-auto-resume` (MIT)
/// with "Harness" replaced by "Rox".
pub const CONTINUATION_MESSAGE: &str = "\
Rox was restarted while you were working in this session. \
The user wants you to continue the previous work. Review the conversation, \
check the outcome of any interrupted tool calls before repeating them, \
and continue from where you stopped. Subagents that were running were \
interrupted too and will not reply on their own; continue them or delegate \
again if you still need their results.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn invalid(detail: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            detail: detail.into(),
        }
    }

    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct EventDelivery {
    pub event_id: String,
    pub name: String,
    pub payload: Value,
}

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub session_id: Option<String>,
    pub input: Value,
}

#[derive(Clone, Debug)]
pub struct TaskRun {
    pub contribution_id: String,
    pub run_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResumeStatus {
    AwaitingDecision,
    Queued,
    Resuming,
    Resumed,
    Failed,
    Paused,
    Cancelled,
    Backoff,
    QuotaWait,
}

/// Queue pause and exponential backoff configuration persisted under `control/queue`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueControl {
    pub paused: bool,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub quota_reset_at_ms: Option<u64>,
    pub updated_at_ms: u64,
}

impl Default for QueueControl {
    fn default() -> Self {
        Self {
            paused: false,
            base_backoff_ms: DEFAULT_BASE_BACKOFF_MS,
            max_backoff_ms: DEFAULT_MAX_BACKOFF_MS,
            quota_reset_at_ms: None,
            updated_at_ms: 0,
        }
    }
}

/// Computes capped exponential backoff in milliseconds.
pub fn compute_backoff_ms(attempts: u32, base_ms: u64, max_ms: u64) -> u64 {
    let safe_base = base_ms.clamp(1_000, 60_000);
    let safe_max = max_ms.clamp(safe_base, 600_000);
    let shift = attempts.saturating_sub(1).min(10);
    let factor = 1u64.checked_shl(shift).unwrap_or(u64::MAX);
    safe_base.saturating_mul(factor).min(safe_max)
}

/// Classifies quota or rate-limit failures so retry scheduling waits for reset.
pub fn is_quota_error(code: &str, detail: &str) -> bool {
    let combined = format!("{code} {detail}").to_ascii_lowercase();
    combined.contains("quota")
        || combined.contains("rate_limit")
        || combined.contains("rate limit")
        || combined.contains("resource_exhausted")
        || combined.contains("429")
}

/// Durable recovery marker stored per session (`marker/<sessionId>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeMarker {
    pub session_id: String,
    pub title: String,
    pub turn_action_id: String,
    /// Number of automatic continuations already attempted for this interruption chain.
    /// `0` -> eligible for ONE automatic resume under `policy == "resume"`.
    /// `>= 1` -> second failure! NEVER auto-resumes; moves to `awaiting-decision`.
    pub attempts: u32,
    pub status: ResumeStatus,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    #[serde(default)]
    pub next_retry_at_ms: Option<u64>,
    #[serde(default)]
    pub backoff_ms: Option<u64>,
    #[serde(default)]
    pub quota_limited: bool,
    pub updated_at_ms: u64,
}

/// User decision from the Recovery Card (`Continue selected` / `Do not continue`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualDecision {
    pub resume: Vec<String>,
    pub dismiss: Vec<String>,
}

pub struct SessionResume;

impl SessionResume {
    pub const HANDLERS: &'static [&'static str] =
        &["onTurnInterrupted", "runResumeQueue", "toolResumeStatus"];

    /// Handles `session.turn-interrupted` with at-least-once idempotency on
    /// `(sessionId, turnActionId)`.
    ///
    /// - First interruption (`attempts == 0`):
    ///   - `policy == "resume"` -> auto-resumes ONCE (`attempts` becomes `1`, `status = resumed`).
    ///   - `policy == "ask"` -> marks `awaiting-decision` (no prompt sent).
    ///   - `policy == "off"` -> ignores (no prompt sent).
    /// - Second failure (`attempts >= 1`, new `turnActionId`):
    ///   - NEVER auto-resumes (zero prompts sent; prevents infinite restart loops!).
    ///   - `repeat-policy == "ask"` -> marks `awaiting-decision` for manual confirmation.
    ///   - `repeat-policy == "off"` -> clears marker without sending.
    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<bool, PackageError> {
        if event.name != "session.turn-interrupted" {
            return Ok(false);
        }
        if !host.has_capability("sessions.read") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read capability required",
            ));
        }

        let session_id = event
            .payload
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::invalid("payload.sessionId is required"))?;
        let turn_action_id = event
            .payload
            .get("turnActionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::invalid("payload.turnActionId is required"))?;

        // Check session access first (never touches storage for inaccessible sessions).
        let state = host.session_state(session_id).await?;
        if !state.turn_interrupted || state.is_running {
            return Ok(false);
        }

        // Exact idempotency check for at-least-once event redelivery of the same (sessionId, turnActionId).
        let seen_key = format!("seen/{session_id}/{turn_action_id}");
        if host.storage_get(&seen_key).await?.is_some() {
            return Ok(false);
        }

        let policy = host
            .setting("policy")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "resume".to_owned());
        let repeat_policy = host
            .setting("repeat-policy")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "ask".to_owned());

        let marker_key = format!("marker/{session_id}");
        let existing: Option<ResumeMarker> = match host.storage_get(&marker_key).await? {
            Some(stored) => serde_json::from_value(stored.value).ok(),
            None => None,
        };
        let prior_attempts = existing.as_ref().map(|m| m.attempts).unwrap_or(0);

        // Record (sessionId, turnActionId) as seen before dispatching.
        host.storage_set(
            &seen_key,
            json!({ "eventId": event.event_id, "at": host.now_ms() }),
            None,
        )
        .await?;

        // SECOND FAILURE GUARD: attempts >= 1 NEVER auto-resumes!
        if prior_attempts >= 1 {
            if repeat_policy == "off" {
                host.storage_delete(&marker_key).await?;
                host.storage_delete(&format!("queue/{session_id}")).await?;
                return Ok(false);
            }
            let marker = ResumeMarker {
                session_id: state.session_id,
                title: state.title,
                turn_action_id: turn_action_id.to_owned(),
                attempts: prior_attempts,
                status: ResumeStatus::AwaitingDecision,
                error_code: None,
                error_detail: None,
                next_retry_at_ms: None,
                backoff_ms: None,
                quota_limited: false,
                updated_at_ms: host.now_ms(),
            };
            save_marker(host, &marker).await?;
            return Ok(false);
        }

        // FIRST INTERRUPTION (prior_attempts == 0)
        match policy.as_str() {
            "off" => Ok(false),
            "ask" => {
                let marker = ResumeMarker {
                    session_id: state.session_id,
                    title: state.title,
                    turn_action_id: turn_action_id.to_owned(),
                    attempts: 0,
                    status: ResumeStatus::AwaitingDecision,
                    error_code: None,
                    error_detail: None,
                    next_retry_at_ms: None,
                    backoff_ms: None,
                    quota_limited: false,
                    updated_at_ms: host.now_ms(),
                };
                save_marker(host, &marker).await?;
                Ok(false)
            }
            _ => {
                // policy == "resume": auto-resume ONCE immediately.
                Self::dispatch_resume(host, &state.session_id, &state.title, turn_action_id, 1)
                    .await
            }
        }
    }

    /// Processes explicit manual user decision from the Recovery Card.
    /// `resume` queues selected sessions (to be resumed once by `run_task` or immediately),
    /// `dismiss` forgets unchecked/dismissed markers without sending any prompt.
    pub async fn apply_manual_decision<H: Host>(
        host: &H,
        decision: ManualDecision,
    ) -> Result<usize, PackageError> {
        let mut queued = 0;
        for sid in &decision.dismiss {
            host.storage_delete(&format!("marker/{sid}")).await?;
            host.storage_delete(&format!("queue/{sid}")).await?;
        }
        for sid in &decision.resume {
            let marker_key = format!("marker/{sid}");
            let Some(stored) = host.storage_get(&marker_key).await? else {
                continue;
            };
            let Ok(mut marker) = serde_json::from_value::<ResumeMarker>(stored.value) else {
                continue;
            };
            if marker.status != ResumeStatus::AwaitingDecision {
                continue;
            }
            marker.status = ResumeStatus::Queued;
            marker.updated_at_ms = host.now_ms();
            save_marker(host, &marker).await?;
            host.storage_set(
                &format!("queue/{sid}"),
                json!({
                    "sessionId": sid,
                    "turnActionId": marker.turn_action_id,
                    "manual": true,
                }),
                None,
            )
            .await?;
            queued += 1;
        }
        Ok(queued)
    }

    /// Background task `resume-queue`: executes queued manual resumes up to
    /// the configured `concurrency` limit (1..=4).
    pub async fn run_task<H: Host>(host: &H, run: TaskRun) -> Result<usize, PackageError> {
        if run.contribution_id != "resume-queue" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown task {}", run.contribution_id),
            ));
        }
        if !host.has_capability("sessions.read") || !host.has_capability("sessions.write") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read and sessions.write capabilities required",
            ));
        }

        let control = Self::load_queue_control(host).await?;
        let now_ms = host.now_ms();
        if control.paused {
            return Ok(0);
        }
        if control
            .quota_reset_at_ms
            .is_some_and(|reset_at| now_ms < reset_at)
        {
            return Ok(0);
        }

        let concurrency = host
            .setting("concurrency")
            .and_then(|v| v.as_u64())
            .map(|n| n.clamp(1, 4) as usize)
            .unwrap_or(2);

        let queued_keys = host.storage_list("queue/", concurrency).await?;
        let mut resumed = 0;

        for qkey in queued_keys {
            let Some(sid) = qkey.strip_prefix("queue/") else {
                continue;
            };
            let marker_key = format!("marker/{sid}");
            let Some(stored) = host.storage_get(&marker_key).await? else {
                host.storage_delete(&qkey).await?;
                continue;
            };
            let Ok(marker) = serde_json::from_value::<ResumeMarker>(stored.value) else {
                host.storage_delete(&qkey).await?;
                continue;
            };
            if matches!(
                marker.status,
                ResumeStatus::Paused | ResumeStatus::Cancelled
            ) {
                host.storage_delete(&qkey).await?;
                continue;
            }
            if marker
                .next_retry_at_ms
                .is_some_and(|retry_at| now_ms < retry_at)
            {
                continue;
            }

            let state = match host.session_state(sid).await {
                Ok(s) => s,
                Err(err) if err.code == "not_found" => {
                    host.storage_delete(&marker_key).await?;
                    host.storage_delete(&qkey).await?;
                    continue;
                }
                Err(err) => return Err(err),
            };

            host.storage_delete(&qkey).await?;
            if state.is_running {
                let failed = ResumeMarker {
                    status: ResumeStatus::Failed,
                    error_code: Some("session/agent-busy".to_owned()),
                    error_detail: Some("Session is already running.".to_owned()),
                    updated_at_ms: host.now_ms(),
                    ..marker
                };
                save_marker(host, &failed).await?;
                continue;
            }
            if !state.turn_interrupted {
                host.storage_delete(&marker_key).await?;
                continue;
            }

            let next_attempts = marker.attempts.saturating_add(1);
            if Self::dispatch_resume(
                host,
                &state.session_id,
                &state.title,
                &marker.turn_action_id,
                next_attempts,
            )
            .await?
            {
                resumed += 1;
            }
        }
        Ok(resumed)
    }

    async fn dispatch_resume<H: Host>(
        host: &H,
        session_id: &str,
        title: &str,
        turn_action_id: &str,
        attempts: u32,
    ) -> Result<bool, PackageError> {
        if !host.has_capability("sessions.write") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.write capability required to send continuation prompt",
            ));
        }

        let idempotency_key = format!("resume:{session_id}:{turn_action_id}");
        match host
            .send_continuation_prompt(session_id, CONTINUATION_MESSAGE, &idempotency_key)
            .await
        {
            Ok(()) => {
                let marker = ResumeMarker {
                    session_id: session_id.to_owned(),
                    title: title.to_owned(),
                    turn_action_id: turn_action_id.to_owned(),
                    attempts,
                    status: ResumeStatus::Resumed,
                    error_code: None,
                    error_detail: None,
                    next_retry_at_ms: None,
                    backoff_ms: None,
                    quota_limited: false,
                    updated_at_ms: host.now_ms(),
                };
                save_marker(host, &marker).await?;
                Ok(true)
            }
            Err(err) => {
                let control = Self::load_queue_control(host).await.unwrap_or_default();
                let quota = is_quota_error(err.code, &err.detail);
                let mut wait_ms =
                    compute_backoff_ms(attempts, control.base_backoff_ms, control.max_backoff_ms);
                if quota {
                    wait_ms = wait_ms.max(MIN_QUOTA_BACKOFF_MS);
                }
                let now_ms = host.now_ms();
                let marker = ResumeMarker {
                    session_id: session_id.to_owned(),
                    title: title.to_owned(),
                    turn_action_id: turn_action_id.to_owned(),
                    attempts,
                    status: if quota {
                        ResumeStatus::QuotaWait
                    } else {
                        ResumeStatus::Backoff
                    },
                    error_code: Some(err.code.to_owned()),
                    error_detail: Some(err.detail),
                    next_retry_at_ms: Some(now_ms.saturating_add(wait_ms)),
                    backoff_ms: Some(wait_ms),
                    quota_limited: quota,
                    updated_at_ms: now_ms,
                };
                save_marker(host, &marker).await?;
                Ok(false)
            }
        }
    }

    /// Readonly agent tool `resume-status`.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        if call.contribution_id != "resume-status" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {}", call.contribution_id),
            ));
        }
        if !host.has_capability("sessions.read") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read capability required",
            ));
        }
        if let Some(sid) = call
            .input
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            let _ = host.session_state(sid).await?;
            let marker = host
                .storage_get(&format!("marker/{sid}"))
                .await?
                .map(|s| s.value);
            return Ok(json!({ "items": marker.into_iter().collect::<Vec<_>>() }));
        }

        let keys = host.storage_list("marker/", 100).await?;
        let mut items = Vec::new();
        for key in keys {
            if let Some(stored) = host.storage_get(&key).await? {
                items.push(stored.value);
            }
        }
        Ok(json!({ "items": items }))
    }

    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_capability("sessions.read") {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_sessions_read_missing".to_owned(),
            });
        }
        if !host.has_capability("sessions.write") {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_sessions_write_missing".to_owned(),
            });
        }
        if let Some(v) = host.setting("concurrency") {
            let ok = v.as_u64().is_some_and(|n| (1..=4).contains(&n));
            if !ok {
                issues.push(DiagnosticIssue {
                    code: "invalid_setting".to_owned(),
                    message_key: "diag_concurrency_invalid".to_owned(),
                });
            }
        }
        issues
    }

    /// On disable: drains pending queue WITHOUT sending any prompts, while
    /// preserving stored markers so the user can inspect history after re-enable.
    pub async fn on_disable<H: Host>(host: &H) -> Result<usize, PackageError> {
        let queued = host.storage_list("queue/", 10_000).await?;
        let mut drained = 0;
        for key in queued {
            host.storage_delete(&key).await?;
            drained += 1;
        }
        Ok(drained)
    }

    /// Loads the persisted queue control state, defaulting when unset.
    pub async fn load_queue_control<H: Host>(host: &H) -> Result<QueueControl, PackageError> {
        let Some(stored) = host.storage_get(QUEUE_CONTROL_KEY).await? else {
            return Ok(QueueControl::default());
        };
        Ok(serde_json::from_value(stored.value).unwrap_or_default())
    }

    /// Pauses or resumes the recovery queue without discarding markers.
    pub async fn set_queue_paused<H: Host>(
        host: &H,
        paused: bool,
    ) -> Result<QueueControl, PackageError> {
        let mut control = Self::load_queue_control(host).await?;
        control.paused = paused;
        control.updated_at_ms = host.now_ms();
        let val = serde_json::to_value(&control)
            .map_err(|_| PackageError::invalid("failed to serialize queue control"))?;
        host.storage_set(QUEUE_CONTROL_KEY, val, None).await?;
        Ok(control)
    }

    /// Pauses a single session marker and removes its pending queue entry.
    pub async fn pause_marker<H: Host>(host: &H, session_id: &str) -> Result<bool, PackageError> {
        update_marker_status(host, session_id, ResumeStatus::Paused).await
    }

    /// Cancels a single session marker and removes its pending queue entry.
    pub async fn cancel_marker<H: Host>(host: &H, session_id: &str) -> Result<bool, PackageError> {
        update_marker_status(host, session_id, ResumeStatus::Cancelled).await
    }

    /// On explicit delete-data: removes all markers, queue entries, and seen keys.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in ["marker/", "queue/", "seen/", "control/"] {
            let keys = host.storage_list(prefix, 10_000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}

async fn update_marker_status<H: Host>(
    host: &H,
    session_id: &str,
    status: ResumeStatus,
) -> Result<bool, PackageError> {
    let marker_key = format!("marker/{session_id}");
    let Some(stored) = host.storage_get(&marker_key).await? else {
        return Ok(false);
    };
    let Ok(mut marker) = serde_json::from_value::<ResumeMarker>(stored.value) else {
        return Ok(false);
    };
    host.storage_delete(&format!("queue/{session_id}")).await?;
    marker.status = status;
    marker.next_retry_at_ms = None;
    marker.updated_at_ms = host.now_ms();
    save_marker(host, &marker).await?;
    Ok(true)
}

async fn save_marker<H: Host>(host: &H, marker: &ResumeMarker) -> Result<(), PackageError> {
    let val = serde_json::to_value(marker)
        .map_err(|_| PackageError::invalid("failed to serialize resume marker"))?;
    host.storage_set(&format!("marker/{}", marker.session_id), val, None)
        .await?;
    Ok(())
}
