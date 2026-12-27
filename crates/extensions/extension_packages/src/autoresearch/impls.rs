//! Server handlers for `rox.autoresearch`.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.autoresearch";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolPropose", "toolEvidence", "toolHarvest"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: String,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrialVerdict {
    Keep,
    Discard,
    Revert,
}

impl TrialVerdict {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "keep" => Ok(Self::Keep),
            "discard" => Ok(Self::Discard),
            "revert" => Ok(Self::Revert),
            _ => Err(PackageError::new("invalid_input", "unknown trial verdict")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyTrial {
    pub id: String,
    pub title: String,
    pub metric_value: f64,
    pub verdict: TrialVerdict,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Study {
    pub study_id: String,
    pub baseline_value: f64,
    pub lower_is_better: bool,
    pub paused: bool,
    pub trials: Vec<StudyTrial>,
}

#[derive(Default)]
pub struct Autoresearch {
    studies: BTreeMap<String, Study>,
    seq: u64,
}

impl Autoresearch {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_study(&mut self, study: Study) {
        self.studies.insert(study.study_id.clone(), study);
    }

    pub fn tool_propose(&mut self, input: &Value) -> Result<Value, PackageError> {
        let study_id = input
            .get("studyId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing studyId"))?;
        let title = input
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing title"))?;
        let metric_value = input
            .get("metricValue")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or_else(|| PackageError::new("invalid_input", "invalid metricValue"))?;
        let verdict = match input.get("verdict").and_then(Value::as_str) {
            Some(raw) => TrialVerdict::parse(raw)?,
            None => TrialVerdict::Discard,
        };
        let note = input
            .get("note")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();

        let study = self
            .studies
            .entry(study_id.to_owned())
            .or_insert_with(|| Study {
                study_id: study_id.to_owned(),
                baseline_value: metric_value,
                lower_is_better: true,
                paused: false,
                trials: Vec::new(),
            });
        if study.paused {
            return Err(PackageError::new("conflict", "study is paused"));
        }

        self.seq += 1;
        let trial = StudyTrial {
            id: format!("trial-{}", self.seq),
            title: title.to_owned(),
            metric_value,
            verdict,
            note,
        };
        study.trials.push(trial.clone());
        serde_json::to_value(trial).map_err(|e| PackageError::new("internal", e.to_string()))
    }

    pub fn tool_evidence(&self, input: &Value) -> Result<Value, PackageError> {
        let study_id = input
            .get("studyId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing studyId"))?;
        let verdict_filter = match input.get("verdictFilter").and_then(Value::as_str) {
            None | Some("all") => None,
            Some(raw) => Some(TrialVerdict::parse(raw)?),
        };
        let study = self
            .studies
            .get(study_id)
            .ok_or_else(|| PackageError::new("not_found", "study not found"))?;
        let trials: Vec<&StudyTrial> = study
            .trials
            .iter()
            .filter(|t| verdict_filter.is_none_or(|v| t.verdict == v))
            .collect();
        Ok(json!({
            "studyId": study.study_id,
            "baselineValue": study.baseline_value,
            "paused": study.paused,
            "trials": trials,
        }))
    }

    pub fn tool_harvest(&self, input: &Value) -> Result<Value, PackageError> {
        let study_id = input
            .get("studyId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing studyId"))?;
        let study = self
            .studies
            .get(study_id)
            .ok_or_else(|| PackageError::new("not_found", "study not found"))?;
        let kept: Vec<&StudyTrial> = study
            .trials
            .iter()
            .filter(|t| t.verdict == TrialVerdict::Keep)
            .collect();
        let best = kept.iter().fold(study.baseline_value, |acc, t| {
            if study.lower_is_better {
                acc.min(t.metric_value)
            } else {
                acc.max(t.metric_value)
            }
        });
        let branch = input
            .get("branchName")
            .and_then(Value::as_str)
            .unwrap_or("autoresearch/harvest");
        let lines: Vec<String> = kept
            .iter()
            .map(|t| format!("- {}: {} ({})", t.id, t.title, t.metric_value))
            .collect();
        Ok(json!({
            "studyId": study.study_id,
            "branchName": branch,
            "baselineValue": study.baseline_value,
            "bestValue": best,
            "keptCount": kept.len(),
            "summary": format!("Study {} ({} -> {})\n{}", study.study_id, study.baseline_value, best, lines.join("\n")),
        }))
    }
}
