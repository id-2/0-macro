//! Turn/span timeline builder, sweep-line phase union, and slowest call finder.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::host::JournalEntry;
use super::redact::scrub_text;

/// One span inside a turn timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub id: String,
    pub parent_id: Option<String>,
    pub kind: String,
    pub name: String,
    pub detail: String,
    pub start_ms: i64,
    pub end_ms: Option<i64>,
    pub status: String,
    pub background: bool,
    pub exit_code: Option<i32>,
    pub error: Option<String>,
}

/// One agent turn reconstructed from projected journal entries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub id: String,
    pub index: u64,
    pub start_ms: i64,
    pub end_ms: Option<i64>,
    pub status: String,
    pub prompt: String,
    pub spans: Vec<Span>,
}

/// Phase breakdown totals (ms), computed by sweep-line interval union (no double count).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseTotals {
    pub waiting: u64,
    pub tools: u64,
    pub subagents: u64,
    pub model: u64,
}

/// Compact summary for a single turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnSummary {
    pub turn_index: u64,
    pub duration_ms: u64,
    pub phases: PhaseTotals,
    pub tool_calls: usize,
    pub subagents: usize,
    pub errors: usize,
}

/// Longest non-waiting tool call span in a turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlowestCall {
    pub span_id: String,
    pub name: String,
    pub duration_ms: u64,
}

fn is_tool_kind(kind: &str) -> bool {
    !matches!(
        kind,
        "subagent" | "thread" | "waiting" | "startup" | "compaction" | "error"
    )
}

fn classify_kind(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.contains("shell") || lower.contains("terminal") || lower.contains("bash") {
        "command".to_owned()
    } else if lower.contains("subagent") {
        "subagent".to_owned()
    } else {
        "tool".to_owned()
    }
}

struct TurnBucket {
    start_ms: i64,
    end_ms: Option<i64>,
    status: String,
    prompt: String,
    spans: BTreeMap<String, Span>,
}

/// Reconstructs scrubbed turns and spans from projected journal entries.
pub fn build_turns(entries: &[JournalEntry]) -> Vec<Turn> {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.at_ms);

    let mut by_turn: BTreeMap<u64, TurnBucket> = BTreeMap::new();

    for entry in sorted {
        let bucket = by_turn.entry(entry.turn).or_insert_with(|| TurnBucket {
            start_ms: entry.at_ms,
            end_ms: None,
            status: "running".to_owned(),
            prompt: String::new(),
            spans: BTreeMap::new(),
        });
        if entry.at_ms < bucket.start_ms {
            bucket.start_ms = entry.at_ms;
        }
        let clean_text = entry.text.as_deref().map(scrub_text).unwrap_or_default();
        let clean_error = entry.error.as_deref().map(scrub_text);

        match entry.kind.as_str() {
            "user_prompt" => {
                if bucket.prompt.is_empty() {
                    bucket.prompt = clean_text;
                }
            }
            "tool_call" | "subagent_start" => {
                let id = entry.tool_call_id.unwrap_or(entry.entry_id);
                let name = entry
                    .tool_name
                    .as_deref()
                    .map(scrub_text)
                    .unwrap_or_else(|| "tool".to_owned());
                let kind = if entry.kind == "subagent_start" {
                    "subagent".to_owned()
                } else {
                    classify_kind(&name)
                };
                bucket.spans.insert(
                    id.clone(),
                    Span {
                        id,
                        parent_id: entry.parent_tool_call_id,
                        kind,
                        name,
                        detail: clean_text,
                        start_ms: entry.at_ms,
                        end_ms: None,
                        status: entry.status.unwrap_or_else(|| "running".to_owned()),
                        background: entry.background,
                        exit_code: entry.exit_code,
                        error: clean_error,
                    },
                );
            }
            "tool_result" | "subagent_end" => {
                let id = entry.tool_call_id.unwrap_or(entry.entry_id);
                let status = entry.status.unwrap_or_else(|| {
                    if clean_error.is_some() {
                        "failed".to_owned()
                    } else {
                        "completed".to_owned()
                    }
                });
                if let Some(existing) = bucket.spans.get_mut(&id) {
                    existing.end_ms = Some(entry.at_ms.max(existing.start_ms));
                    existing.status = status;
                    if existing.detail.is_empty() {
                        existing.detail = clean_text;
                    }
                    if entry.exit_code.is_some() {
                        existing.exit_code = entry.exit_code;
                    }
                    if clean_error.is_some() {
                        existing.error = clean_error;
                    }
                }
                bucket.end_ms = Some(bucket.end_ms.map_or(entry.at_ms, |e| e.max(entry.at_ms)));
            }
            "permission" | "elicitation" => {
                let id = entry.tool_call_id.unwrap_or(entry.entry_id);
                let end = match entry.status.as_deref() {
                    Some("completed" | "failed") => Some(entry.at_ms),
                    _ => None,
                };
                bucket
                    .spans
                    .entry(id.clone())
                    .and_modify(|s| {
                        s.end_ms = Some(entry.at_ms.max(s.start_ms));
                        s.status = entry
                            .status
                            .clone()
                            .unwrap_or_else(|| "completed".to_owned());
                    })
                    .or_insert_with(|| Span {
                        id,
                        parent_id: entry.parent_tool_call_id,
                        kind: "waiting".to_owned(),
                        name: entry.tool_name.unwrap_or_else(|| entry.kind.clone()),
                        detail: clean_text,
                        start_ms: entry.at_ms,
                        end_ms: end,
                        status: entry.status.unwrap_or_else(|| "running".to_owned()),
                        background: false,
                        exit_code: None,
                        error: clean_error,
                    });
            }
            "lifecycle" => {
                if let Some(st) = entry.status {
                    bucket.status = st;
                }
                bucket.end_ms = Some(bucket.end_ms.map_or(entry.at_ms, |e| e.max(entry.at_ms)));
            }
            _ => {}
        }
    }

    by_turn
        .into_iter()
        .map(|(index, bucket)| {
            let mut spans: Vec<Span> = bucket.spans.into_values().collect();
            spans.sort_by(|a, b| a.start_ms.cmp(&b.start_ms).then_with(|| a.id.cmp(&b.id)));
            let max_end = spans
                .iter()
                .filter_map(|s| s.end_ms)
                .fold(bucket.end_ms.unwrap_or(bucket.start_ms), i64::max);
            let all_done = !spans.is_empty() && spans.iter().all(|s| s.end_ms.is_some());
            let end_ms = bucket.end_ms.or_else(|| all_done.then_some(max_end));
            let final_status = if bucket.status != "running" {
                bucket.status
            } else if spans.iter().any(|s| s.status == "failed") {
                "failed".to_owned()
            } else if all_done {
                "completed".to_owned()
            } else {
                "running".to_owned()
            };
            Turn {
                id: format!("turn-{index}"),
                index,
                start_ms: bucket.start_ms,
                end_ms,
                status: final_status,
                prompt: bucket.prompt,
                spans,
            }
        })
        .collect()
}

/// Computes phase breakdown via sweep-line union (priority: waiting > tools > subagents > model).
pub fn phase_breakdown(turn: &Turn, now_ms: i64) -> PhaseTotals {
    let from = turn.start_ms;
    let to = turn.end_ms.unwrap_or_else(|| now_ms.max(from));
    if to <= from {
        return PhaseTotals::default();
    }
    // Ranks: 0 = waiting, 1 = tools, 2 = subagents
    let mut edges: Vec<(i64, usize, i32)> = Vec::new();
    for span in &turn.spans {
        if span.parent_id.is_some() || span.background {
            continue;
        }
        let rank = match span.kind.as_str() {
            "waiting" => 0,
            "subagent" => 2,
            k if is_tool_kind(k) => 1,
            _ => continue,
        };
        let s = span.start_ms.max(from);
        let e = span.end_ms.unwrap_or(to).min(to);
        if e > s {
            edges.push((s, rank, 1));
            edges.push((e, rank, -1));
        }
    }
    edges.sort_by_key(|(at, _, _)| *at);

    let mut counts = [0i32; 3];
    let mut totals = PhaseTotals::default();
    let mut cursor = from;
    let mut i = 0;

    let mut emit = |until: i64, counts: &[i32; 3]| {
        if until <= cursor {
            return;
        }
        let dt = (until - cursor) as u64;
        if counts[0] > 0 {
            totals.waiting += dt;
        } else if counts[1] > 0 {
            totals.tools += dt;
        } else if counts[2] > 0 {
            totals.subagents += dt;
        } else {
            totals.model += dt;
        }
        cursor = until;
    };

    while i < edges.len() {
        let at = edges[i].0;
        emit(at, &counts);
        while i < edges.len() && edges[i].0 == at {
            counts[edges[i].1] += edges[i].2;
            i += 1;
        }
    }
    emit(to, &counts);
    totals
}

/// Computes summary stats for a turn.
pub fn turn_summary(turn: &Turn, now_ms: i64) -> TurnSummary {
    let end = turn.end_ms.unwrap_or_else(|| now_ms.max(turn.start_ms));
    let duration_ms = (end - turn.start_ms).max(0) as u64;
    let phases = phase_breakdown(turn, now_ms);
    let tool_calls = turn.spans.iter().filter(|s| is_tool_kind(&s.kind)).count();
    let subagents = turn.spans.iter().filter(|s| s.kind == "subagent").count();
    let mut errors = turn.spans.iter().filter(|s| s.status == "failed").count();
    if turn.status == "failed" {
        errors += 1;
    }
    TurnSummary {
        turn_index: turn.index,
        duration_ms,
        phases,
        tool_calls,
        subagents,
        errors,
    }
}

/// Finds the longest non-waiting tool call in a turn.
pub fn find_slowest_call(turn: &Turn, now_ms: i64) -> Option<SlowestCall> {
    let mut best: Option<SlowestCall> = None;
    for span in &turn.spans {
        if !is_tool_kind(&span.kind) {
            continue;
        }
        let end = span.end_ms.unwrap_or(now_ms);
        let duration_ms = (end - span.start_ms).max(0) as u64;
        if best
            .as_ref()
            .is_none_or(|cur| duration_ms > cur.duration_ms)
        {
            best = Some(SlowestCall {
                span_id: span.id.clone(),
                name: span.name.clone(),
                duration_ms,
            });
        }
    }
    best
}
