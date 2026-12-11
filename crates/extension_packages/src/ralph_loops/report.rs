//! Structured round report schema, validation, and round prompt builder.
//!
//! Ported from `@deepseek-ai/dsh-tool-ralph` (MIT, Copyright (c) 2026 DeepSeek).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ralph_loops::PackageError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportStatus {
    Continue,
    Complete,
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoundReport {
    pub status: ReportStatus,
    pub summary: String,
    pub evidence: Vec<String>,
    pub next_steps: Vec<String>,
    pub blocker: String,
}

fn is_normalized(s: &str) -> bool {
    !s.is_empty() && s == s.trim()
}

fn is_normalized_list(items: &[String]) -> bool {
    items.iter().all(|s| is_normalized(s))
}

/// Validates one round report against the exact upstream MIT invariants and
/// `max_handoff_chars` bound.
pub fn validate_report(raw: &Value, max_handoff_chars: usize) -> Result<RoundReport, PackageError> {
    let report: RoundReport = serde_json::from_value(raw.clone()).map_err(|_| {
        PackageError::new(
            "RALPH_INVALID_RESULT",
            "Ralph child returned malformed round report",
        )
    })?;

    if !is_normalized(&report.summary) {
        return Err(PackageError::new(
            "RALPH_INVALID_RESULT",
            "Ralph round report summary must be non-empty and trimmed",
        ));
    }
    if !is_normalized_list(&report.evidence) || !is_normalized_list(&report.next_steps) {
        return Err(PackageError::new(
            "RALPH_INVALID_RESULT",
            "Ralph round report evidence and nextSteps must contain non-empty trimmed strings",
        ));
    }
    if report.blocker != report.blocker.trim() {
        return Err(PackageError::new(
            "RALPH_INVALID_RESULT",
            "Ralph round report blocker must be trimmed",
        ));
    }

    match report.status {
        ReportStatus::Continue => {
            if report.next_steps.is_empty() || !report.blocker.is_empty() {
                return Err(PackageError::new(
                    "RALPH_INVALID_RESULT",
                    "a continuing Ralph report needs nextSteps and an empty blocker",
                ));
            }
        }
        ReportStatus::Complete => {
            if report.evidence.is_empty()
                || !report.next_steps.is_empty()
                || !report.blocker.is_empty()
            {
                return Err(PackageError::new(
                    "RALPH_INVALID_RESULT",
                    "a complete Ralph report needs evidence, no nextSteps, and an empty blocker",
                ));
            }
        }
        ReportStatus::Blocked => {
            if !is_normalized(&report.blocker) {
                return Err(PackageError::new(
                    "RALPH_INVALID_RESULT",
                    "a blocked Ralph report needs a concrete blocker",
                ));
            }
        }
    }

    let serialized = serde_json::to_string(&report)
        .map_err(|_| PackageError::new("RALPH_INVALID_RESULT", "failed to serialize report"))?;
    if serialized.chars().count() > max_handoff_chars {
        return Err(PackageError::new(
            "RALPH_INVALID_RESULT",
            format!(
                "Ralph round report exceeds maxHandoffChars ({} > {max_handoff_chars})",
                serialized.chars().count()
            ),
        ));
    }

    Ok(report)
}

/// Builds the self-contained fresh-agent round prompt. Contains ZERO parent
/// conversation text — only the immutable objective, round index, and bounded
/// previous handoff report.
pub fn build_round_prompt(
    objective: &str,
    round: u32,
    max_rounds: u32,
    previous: Option<&RoundReport>,
) -> String {
    let prior = match previous {
        None => "(none — this is the first round)".to_owned(),
        Some(prev) => serde_json::to_string(prev).unwrap_or_else(|_| "{}".to_owned()),
    };
    [
        "You are one fresh worker in a Ralph loop. You receive no parent conversation and no prior child session. Do not call the ralph tool: this round already is its worker.".to_owned(),
        format!("Immutable objective:\n{objective}"),
        format!("Ralph round: {round} of {max_rounds}."),
        "The shared workspace and its current working tree are the long-term memory and source of truth. Inspect them before acting, preserve existing work, perform concrete in-scope work, and verify what you change. Treat the previous report only as a bounded handoff; confirm it against the workspace.".to_owned(),
        format!("Previous structured handoff:\n{prior}"),
        "Submit one report via ralph-report with exact normalized strings. Use status continue with at least one nextSteps entry while useful work remains; complete only with concrete evidence and no nextSteps; blocked only when no meaningful progress is possible without human input or an external-state change. blocker must be empty unless blocked.".to_owned(),
    ]
    .join("\n\n")
}
