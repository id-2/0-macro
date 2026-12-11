//! Turn/step event grouping, failure location, and per-turn statistics for D13.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::host::RawEvent;
use super::redact::{redact_text, strip_forbidden_fields};

/// One redacted event row exposed to the UI or diagnostics export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectedEvent {
    pub event_id: String,
    pub turn: u64,
    pub step: u64,
    pub event_type: String,
    pub at: String,
    pub tool_name: Option<String>,
    pub status: String,
    pub summary: String,
    pub error: Option<String>,
    pub duration_ms: u64,
    pub redactions: usize,
}

/// First located failure with its parent turn and step ancestry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureLocation {
    pub event_id: String,
    pub turn: u64,
    pub step: u64,
    pub event_type: String,
    pub error: String,
}

/// Per-turn statistics row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnStatistics {
    pub turn: u64,
    pub step_count: usize,
    pub event_count: usize,
    pub tool_calls: usize,
    pub errors: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub cache_hit_ratio: f64,
    pub first_token_ms: Option<u64>,
    pub model_time_ms: u64,
    pub tool_time_ms: u64,
}

/// Full redacted inspection payload for one session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInspection {
    pub session_id: String,
    pub events: Vec<InspectedEvent>,
    pub first_failure: Option<FailureLocation>,
    pub statistics: Vec<TurnStatistics>,
    pub total_redactions: usize,
}

#[derive(Default)]
struct TurnAcc {
    steps: BTreeSet<u64>,
    event_count: usize,
    tool_calls: usize,
    errors: usize,
    input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    first_token_ms: Option<u64>,
    model_time_ms: u64,
    tool_time_ms: u64,
}

/// Redacts, filters, locates failures, and aggregates per-turn statistics.
pub fn inspect_events(
    session_id: &str,
    raw_events: &[RawEvent],
    type_filter: &str,
    failures_only: bool,
) -> SessionInspection {
    let needle = type_filter.trim().to_ascii_lowercase();
    let mut total_redactions = 0;
    let mut filtered_events = Vec::new();
    let mut acc_by_turn: BTreeMap<u64, TurnAcc> = BTreeMap::new();

    for raw in raw_events {
        let mut redactions = 0;
        if let Some(extra) = &raw.extra {
            let (_, stripped_count) = strip_forbidden_fields(extra);
            redactions += stripped_count;
        }
        let (clean_summary, c_sum) = raw
            .summary
            .as_deref()
            .map(redact_text)
            .unwrap_or_else(|| (String::new(), 0));
        redactions += c_sum;

        let (clean_error, c_err) = match raw.error.as_deref() {
            Some(e) => {
                let (t, c) = redact_text(e);
                (Some(t), c)
            }
            None => (None, 0),
        };
        redactions += c_err;

        let clean_tool = raw.tool_name.as_deref().map(|t| redact_text(t).0);
        total_redactions += redactions;

        let status = raw.status.clone().unwrap_or_else(|| {
            if clean_error.is_some() {
                "failed".to_owned()
            } else {
                "ok".to_owned()
            }
        });
        let is_failure = status == "failed" || clean_error.is_some();

        let acc = acc_by_turn.entry(raw.turn).or_default();
        acc.steps.insert(raw.step);
        acc.event_count += 1;
        if raw.event_type.to_ascii_lowercase().contains("tool") {
            acc.tool_calls += 1;
        }
        if is_failure {
            acc.errors += 1;
        }
        acc.input_tokens += raw.input_tokens.unwrap_or(0);
        acc.output_tokens += raw.output_tokens.unwrap_or(0);
        acc.cached_tokens += raw.cached_tokens.unwrap_or(0);
        if acc.first_token_ms.is_none() {
            acc.first_token_ms = raw.first_token_ms;
        }
        acc.model_time_ms += raw.model_time_ms.unwrap_or(0);
        acc.tool_time_ms += raw.tool_time_ms.unwrap_or_else(|| {
            if raw.event_type.to_ascii_lowercase().contains("tool") {
                raw.duration_ms.unwrap_or(0)
            } else {
                0
            }
        });

        let type_ok = needle.is_empty() || raw.event_type.to_ascii_lowercase().contains(&needle);
        let failure_ok = !failures_only || is_failure;
        if type_ok && failure_ok {
            filtered_events.push(InspectedEvent {
                event_id: raw.event_id.clone(),
                turn: raw.turn,
                step: raw.step,
                event_type: raw.event_type.clone(),
                at: raw.at.clone(),
                tool_name: clean_tool,
                status,
                summary: clean_summary,
                error: clean_error,
                duration_ms: raw.duration_ms.unwrap_or(0),
                redactions,
            });
        }
    }

    let first_failure = filtered_events
        .iter()
        .find(|ev| ev.status == "failed" || ev.error.is_some())
        .map(|ev| FailureLocation {
            event_id: ev.event_id.clone(),
            turn: ev.turn,
            step: ev.step,
            event_type: ev.event_type.clone(),
            error: ev.error.clone().unwrap_or_else(|| ev.summary.clone()),
        });

    let statistics = acc_by_turn
        .into_iter()
        .map(|(turn, acc)| {
            let ratio = if acc.input_tokens > 0 {
                (acc.cached_tokens as f64 / acc.input_tokens as f64).min(1.0)
            } else {
                0.0
            };
            TurnStatistics {
                turn,
                step_count: acc.steps.len(),
                event_count: acc.event_count,
                tool_calls: acc.tool_calls,
                errors: acc.errors,
                input_tokens: acc.input_tokens,
                output_tokens: acc.output_tokens,
                cached_tokens: acc.cached_tokens,
                cache_hit_ratio: ratio,
                first_token_ms: acc.first_token_ms,
                model_time_ms: acc.model_time_ms,
                tool_time_ms: acc.tool_time_ms,
            }
        })
        .collect();

    SessionInspection {
        session_id: session_id.to_owned(),
        events: filtered_events,
        first_failure,
        statistics,
        total_redactions,
    }
}
