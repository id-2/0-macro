//! Server module of `rox.ralph-loops` (dossier D10).
//!
//! Runs a host-owned fresh-agent Ralph loop: starts one brand-new isolated
//! subagent session per round (with `acting_session_id` lineage and `ralph`
//! hidden so nested loops are impossible), enforces the global round ceiling,
//! validates bounded structured handoff reports, and supports early stop,
//! `diagnose`, `on_disable`, and `delete_data`.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-ralph-bundle` and
//! `@deepseek-ai/dsh-tool-ralph` (MIT, Copyright (c) 2026 DeepSeek).
//! Notices: `extensions/rox.ralph-loops/NOTICE`.

pub mod host;
pub mod report;

#[cfg(test)]
mod test;

pub use host::{Host, RoundSessionOutcome, RoundSessionRequest, SessionInfo, Stored};
pub use report::{ReportStatus, RoundReport, build_round_prompt, validate_report};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.ralph-loops";
pub const VERSION: &str = "0.1.1";
pub const HARD_MAX_ROUNDS: u32 = 256;
pub const DEFAULT_MAX_ROUNDS: u32 = 64;
pub const DEFAULT_MAX_HANDOFF_CHARS: usize = 16_384;
pub const DEFAULT_MAX_RESULT_CHARS: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
    pub last_report: Option<Box<RoundReport>>,
}

impl PackageError {
    pub fn invalid(detail: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            detail: detail.into(),
            last_report: None,
        }
    }

    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            last_report: None,
        }
    }

    pub fn with_report(
        code: &'static str,
        detail: impl Into<String>,
        report: Option<RoundReport>,
    ) -> Self {
        Self {
            code,
            detail: detail.into(),
            last_report: report.map(Box::new),
        }
    }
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundRecord {
    pub round: u32,
    pub session_id: String,
    pub state: String,
    pub report: Option<RoundReport>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RalphRunRecord {
    pub run_id: String,
    pub acting_session_id: String,
    pub objective: String,
    pub max_rounds: u32,
    pub rounds_started: u32,
    pub agents_started: u32,
    pub status: String,
    pub rounds: Vec<RoundRecord>,
    pub last_report: Option<RoundReport>,
    pub active_round_session_id: Option<String>,
    pub created_at_ms: u64,
    pub finished_at_ms: Option<u64>,
}

pub struct RalphLoops;

impl RalphLoops {
    pub const HANDLERS: &'static [&'static str] =
        &["toolRalph", "toolRalphReport", "runRalphReaper"];

    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "ralph" => Self::run_loop(host, &call).await,
            "ralph-report" => Self::submit_round_report(host, &call).await,
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    async fn run_loop<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
        for cap in ["sessions.read", "sessions.start", "sessions.write"] {
            if !host.has_capability(cap) {
                return Err(PackageError::new(
                    "permission_denied",
                    format!("{cap} capability required"),
                ));
            }
        }

        let parent_session_id = call
            .session_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError::invalid("calling session_id is required"))?;

        // Nested Ralph loop guard: a round worker session MUST NOT invoke `ralph`.
        if host
            .storage_get(&format!("round-worker/{parent_session_id}"))
            .await?
            .is_some()
        {
            return Err(PackageError::new(
                "forbidden",
                "nested ralph loops are forbidden inside a round worker session",
            ));
        }

        let objective = call
            .input
            .get("objective")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if objective.is_empty() {
            return Err(PackageError::new(
                "RALPH_ARGS_INVALID",
                "objective must be non-empty",
            ));
        }

        let ceiling = host
            .setting("max-rounds")
            .and_then(|v| v.as_u64())
            .map(|n| n.clamp(1, u64::from(HARD_MAX_ROUNDS)) as u32)
            .unwrap_or(DEFAULT_MAX_ROUNDS);

        let requested_rounds = match call.input.get("maxRounds") {
            None | Some(Value::Null) => ceiling,
            Some(v) => {
                let Some(n) = v.as_u64() else {
                    return Err(PackageError::new(
                        "RALPH_ARGS_INVALID",
                        "maxRounds must be a positive integer",
                    ));
                };
                if n < 1 || n > u64::from(ceiling) {
                    return Err(PackageError::new(
                        "RALPH_ARGS_INVALID",
                        format!("maxRounds must be between 1 and {ceiling}"),
                    ));
                }
                n as u32
            }
        };

        let max_handoff_chars = host
            .setting("max-handoff-chars")
            .and_then(|v| v.as_u64())
            .map(|n| (n as usize).clamp(256, 65_536))
            .unwrap_or(DEFAULT_MAX_HANDOFF_CHARS);

        let max_result_chars = host
            .setting("max-result-chars")
            .and_then(|v| v.as_u64())
            .map(|n| (n as usize).clamp(256, 65_536))
            .unwrap_or(DEFAULT_MAX_RESULT_CHARS);

        let session = host.session_info(parent_session_id).await?;
        let configured_agent = host
            .setting("agent-id")
            .and_then(|v| v.as_str().map(str::trim).map(str::to_owned))
            .filter(|s| !s.is_empty());
        let agent_id = configured_agent.unwrap_or_else(|| session.agent_id.clone());
        if agent_id.trim().is_empty() {
            return Err(PackageError::new(
                "RALPH_PROVIDER_UNAVAILABLE",
                "no agent available for Ralph rounds",
            ));
        }

        let run_id = format!("ralph-{}", call.call_id);
        let run_key = format!("run/{run_id}");
        if let Some(existing) = host.storage_get(&run_key).await? {
            return Ok(existing.value);
        }

        let created_at_ms = host.now_ms();
        let mut record = RalphRunRecord {
            run_id: run_id.clone(),
            acting_session_id: session.session_id.clone(),
            objective: objective.to_owned(),
            max_rounds: requested_rounds,
            rounds_started: 0,
            agents_started: 0,
            status: "running".to_owned(),
            rounds: Vec::new(),
            last_report: None,
            active_round_session_id: None,
            created_at_ms,
            finished_at_ms: None,
        };
        save_run(host, &record).await?;
        append_session_run(host, &session.session_id, &run_id).await?;

        let mut previous: Option<RoundReport> = None;

        for round in 1..=requested_rounds {
            if host.is_stop_requested(&run_id).await? {
                record.status = "aborted".to_owned();
                record.active_round_session_id = None;
                record.finished_at_ms = Some(host.now_ms());
                save_run(host, &record).await?;
                return Err(PackageError::with_report(
                    "RALPH_ABORTED",
                    format!("Ralph loop stopped before round {round}"),
                    previous,
                ));
            }

            let prompt = build_round_prompt(objective, round, requested_rounds, previous.as_ref());
            let req = RoundSessionRequest {
                acting_session_id: session.session_id.clone(),
                agent_id: agent_id.clone(),
                idempotency_key: format!("{run_id}:round:{round}"),
                instructions: prompt,
                hidden_tools: vec!["ralph".to_owned()],
                exposed_tools: vec!["ralph-report".to_owned()],
            };

            record.rounds_started = round;
            record.agents_started = round;

            let outcome = host.run_round_session(req).await?;
            // Record worker session id to prevent nested loops if worker tries to call `ralph`.
            host.storage_set(
                &format!("round-worker/{}", outcome.session_id),
                json!({ "runId": run_id, "round": round }),
                None,
            )
            .await?;

            if outcome.stopped || host.is_stop_requested(&run_id).await? {
                let _ = host.stop_session(&outcome.session_id).await;
                record.rounds.push(RoundRecord {
                    round,
                    session_id: outcome.session_id,
                    state: "aborted".to_owned(),
                    report: None,
                });
                record.status = "aborted".to_owned();
                record.active_round_session_id = None;
                record.finished_at_ms = Some(host.now_ms());
                save_run(host, &record).await?;
                return Err(PackageError::with_report(
                    "RALPH_ABORTED",
                    format!("Ralph loop stopped during round {round}"),
                    previous,
                ));
            }

            let Some(raw_report) = outcome.submitted_report else {
                record.rounds.push(RoundRecord {
                    round,
                    session_id: outcome.session_id,
                    state: "failed".to_owned(),
                    report: None,
                });
                record.status = "round-failed".to_owned();
                record.active_round_session_id = None;
                record.finished_at_ms = Some(host.now_ms());
                save_run(host, &record).await?;
                return Err(PackageError::with_report(
                    "RALPH_ROUND_FAILED",
                    format!("Round {round} ended without a report"),
                    previous,
                ));
            };

            let report = match validate_report(&raw_report, max_handoff_chars) {
                Ok(r) => r,
                Err(err) => {
                    record.rounds.push(RoundRecord {
                        round,
                        session_id: outcome.session_id,
                        state: "invalid".to_owned(),
                        report: None,
                    });
                    record.status = "failed".to_owned();
                    record.active_round_session_id = None;
                    record.finished_at_ms = Some(host.now_ms());
                    save_run(host, &record).await?;
                    return Err(err);
                }
            };

            record.rounds.push(RoundRecord {
                round,
                session_id: outcome.session_id,
                state: "finished".to_owned(),
                report: Some(report.clone()),
            });
            record.last_report = Some(report.clone());
            save_run(host, &record).await?;

            match report.status {
                ReportStatus::Complete => {
                    record.status = "complete".to_owned();
                    record.active_round_session_id = None;
                    record.finished_at_ms = Some(host.now_ms());
                    save_run(host, &record).await?;
                    return build_bounded_result(&record, &report, max_result_chars);
                }
                ReportStatus::Blocked => {
                    record.status = "blocked".to_owned();
                    record.active_round_session_id = None;
                    record.finished_at_ms = Some(host.now_ms());
                    save_run(host, &record).await?;
                    return build_bounded_result(&record, &report, max_result_chars);
                }
                ReportStatus::Continue => {
                    previous = Some(report);
                }
            }
        }

        record.status = "budget-limited".to_owned();
        record.active_round_session_id = None;
        record.finished_at_ms = Some(host.now_ms());
        save_run(host, &record).await?;
        let final_report = previous.ok_or_else(|| {
            PackageError::new(
                "RALPH_WORKFLOW_FAILED",
                "budget exhausted without any round report",
            )
        })?;
        build_bounded_result(&record, &final_report, max_result_chars)
    }

    async fn submit_round_report<H: Host>(
        host: &H,
        call: &ToolCall,
    ) -> Result<Value, PackageError> {
        if !host.has_capability("sessions.read") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read capability required",
            ));
        }
        let run_id = call
            .input
            .get("runId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::invalid("runId is required"))?;
        let round = call
            .input
            .get("round")
            .and_then(Value::as_u64)
            .filter(|n| (1..=u64::from(HARD_MAX_ROUNDS)).contains(n))
            .ok_or_else(|| PackageError::invalid("round is out of range"))?;

        let max_handoff_chars = host
            .setting("max-handoff-chars")
            .and_then(|v| v.as_u64())
            .map(|n| (n as usize).clamp(256, 65_536))
            .unwrap_or(DEFAULT_MAX_HANDOFF_CHARS);

        let report_payload = json!({
            "status": call.input.get("status").cloned().unwrap_or(Value::Null),
            "summary": call.input.get("summary").cloned().unwrap_or(Value::Null),
            "evidence": call.input.get("evidence").cloned().unwrap_or(Value::Null),
            "nextSteps": call.input.get("nextSteps").cloned().unwrap_or(Value::Null),
            "blocker": call.input.get("blocker").cloned().unwrap_or(Value::Null),
        });
        let report = validate_report(&report_payload, max_handoff_chars)?;
        let key = format!("report/{run_id}/{round}");
        host.storage_set(
            &key,
            serde_json::to_value(&report).unwrap_or(Value::Null),
            None,
        )
        .await?;
        Ok(json!({ "accepted": true, "runId": run_id, "round": round }))
    }

    /// Stops a running Ralph loop and its active round session.
    pub async fn stop_run<H: Host>(host: &H, run_id: &str) -> Result<bool, PackageError> {
        let key = format!("run/{run_id}");
        let Some(stored) = host.storage_get(&key).await? else {
            return Ok(false);
        };
        let mut record: RalphRunRecord = serde_json::from_value(stored.value)
            .map_err(|_| PackageError::invalid("corrupt ralph run record"))?;
        if record.status != "running" {
            return Ok(false);
        }
        if let Some(active_sid) = record.active_round_session_id.take() {
            let _ = host.stop_session(&active_sid).await?;
        }
        record.status = "aborted".to_owned();
        record.finished_at_ms = Some(host.now_ms());
        save_run(host, &record).await?;
        Ok(true)
    }

    /// Background reaper task: stops runs that received a stop marker from the UI.
    pub async fn run_task<H: Host>(host: &H, run: TaskRun) -> Result<usize, PackageError> {
        if run.contribution_id != "ralph-reaper" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown task {}", run.contribution_id),
            ));
        }
        let keys = host.storage_list("run/", 1000).await?;
        let mut stopped = 0;
        for key in keys {
            let Some(run_id) = key.strip_prefix("run/") else {
                continue;
            };
            if host.is_stop_requested(run_id).await? && Self::stop_run(host, run_id).await? {
                stopped += 1;
            }
        }
        Ok(stopped)
    }

    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        for (cap, key) in [
            ("sessions.read", "diag_sessions_read_missing"),
            ("sessions.start", "diag_sessions_start_missing"),
            ("sessions.write", "diag_sessions_write_missing"),
        ] {
            if !host.has_capability(cap) {
                issues.push(DiagnosticIssue {
                    code: "permission_revoked".to_owned(),
                    message_key: key.to_owned(),
                });
            }
        }
        if let Some(v) = host.setting("max-rounds") {
            let valid = v
                .as_u64()
                .is_some_and(|n| (1..=u64::from(HARD_MAX_ROUNDS)).contains(&n));
            if !valid {
                issues.push(DiagnosticIssue {
                    code: "invalid_setting".to_owned(),
                    message_key: "diag_max_rounds_invalid".to_owned(),
                });
            }
        }
        issues
    }

    /// Stops all active loops on extension disable; preserves completed run records.
    pub async fn on_disable<H: Host>(host: &H) -> Result<usize, PackageError> {
        let keys = host.storage_list("run/", 10_000).await?;
        let mut stopped = 0;
        for key in keys {
            if let Some(run_id) = key.strip_prefix("run/")
                && Self::stop_run(host, run_id).await?
            {
                stopped += 1;
            }
        }
        Ok(stopped)
    }

    /// Wipes all package storage keys on explicit delete-data.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in ["run/", "report/", "round-worker/", "session/", "stop/"] {
            let keys = host.storage_list(prefix, 10_000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}

fn build_bounded_result(
    record: &RalphRunRecord,
    report: &RoundReport,
    max_result_chars: usize,
) -> Result<Value, PackageError> {
    let val = json!({
        "runId": record.run_id,
        "actingSessionId": record.acting_session_id,
        "agentsStarted": record.agents_started,
        "roundSessionIds": record.rounds.iter().map(|r| &r.session_id).collect::<Vec<_>>(),
        "result": {
            "status": record.status,
            "roundsStarted": record.rounds_started,
            "report": report,
        }
    });
    let encoded = serde_json::to_string(&val)
        .map_err(|_| PackageError::new("RALPH_INVALID_RESULT", "failed to serialize result"))?;
    if encoded.chars().count() > max_result_chars {
        return Err(PackageError::new(
            "RALPH_INVALID_RESULT",
            "Ralph final result exceeds maxResultChars",
        ));
    }
    Ok(val)
}

async fn save_run<H: Host>(host: &H, record: &RalphRunRecord) -> Result<(), PackageError> {
    let val = serde_json::to_value(record)
        .map_err(|_| PackageError::invalid("failed to serialize ralph run"))?;
    host.storage_set(&format!("run/{}", record.run_id), val, None)
        .await?;
    Ok(())
}

async fn append_session_run<H: Host>(
    host: &H,
    session_id: &str,
    run_id: &str,
) -> Result<(), PackageError> {
    let idx_key = format!("session/{session_id}/runs");
    let (mut ids, rev) = match host.storage_get(&idx_key).await? {
        Some(stored) => {
            let list = stored
                .value
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            (list, Some(stored.revision))
        }
        None => (Vec::new(), None),
    };
    if !ids.iter().any(|existing| existing == run_id) {
        ids.push(run_id.to_owned());
        host.storage_set(&idx_key, json!(ids), rev).await?;
    }
    Ok(())
}
