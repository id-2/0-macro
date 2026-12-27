//! Server handlers for `rox.evolve`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.evolve";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolRecall", "toolRecord", "toolCloseout"];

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
pub enum KnowledgeKind {
    Wiki,
    Rule,
}

impl KnowledgeKind {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "wiki" => Ok(Self::Wiki),
            "rule" => Ok(Self::Rule),
            _ => Err(PackageError::new("invalid_input", "unknown knowledge kind")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CandidateStatus {
    Pending,
    Approved,
    Rejected,
    Deferred,
}

impl CandidateStatus {
    pub fn parse_decision(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "approved" => Ok(Self::Approved),
            "rejected" => Ok(Self::Rejected),
            "deferred" => Ok(Self::Deferred),
            _ => Err(PackageError::new("invalid_input", "unknown decision")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeEntry {
    pub id: String,
    pub kind: KnowledgeKind,
    pub title: String,
    pub summary: String,
    pub provenance: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateRecord {
    pub id: String,
    pub kind: KnowledgeKind,
    pub title: String,
    pub summary: String,
    pub provenance: String,
    pub status: CandidateStatus,
}

#[derive(Default)]
pub struct Evolve {
    entries: Vec<KnowledgeEntry>,
    candidates: Vec<CandidateRecord>,
    seq: u64,
}

impl Evolve {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn tool_recall(&self, input: &Value) -> Result<Value, PackageError> {
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing query"))?;
        let needle = query.to_lowercase();
        let kind_filter = match input.get("kind").and_then(Value::as_str) {
            None | Some("all") => None,
            Some(raw) => Some(KnowledgeKind::parse(raw)?),
        };
        let matches: Vec<&KnowledgeEntry> = self
            .entries
            .iter()
            .filter(|e| kind_filter.is_none_or(|k| e.kind == k))
            .filter(|e| {
                e.title.to_lowercase().contains(&needle)
                    || e.summary.to_lowercase().contains(&needle)
                    || e.provenance.to_lowercase().contains(&needle)
            })
            .collect();
        Ok(json!({ "query": query, "entries": matches }))
    }

    pub fn tool_record(&mut self, input: &Value) -> Result<Value, PackageError> {
        let title = input
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing title"))?;
        let kind = KnowledgeKind::parse(
            input
                .get("kind")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing kind"))?,
        )?;
        let summary = input
            .get("summary")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing summary"))?;
        let provenance = input
            .get("provenance")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing provenance"))?;

        self.seq += 1;
        let record = CandidateRecord {
            id: format!("cand-{}", self.seq),
            kind,
            title: title.to_owned(),
            summary: summary.to_owned(),
            provenance: provenance.to_owned(),
            status: CandidateStatus::Pending,
        };
        self.candidates.push(record.clone());
        serde_json::to_value(record).map_err(|e| PackageError::new("internal", e.to_string()))
    }

    pub fn tool_closeout(&mut self, input: &Value) -> Result<Value, PackageError> {
        let candidate_id = input
            .get("candidateId")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing candidateId"))?;
        let decision = CandidateStatus::parse_decision(
            input
                .get("decision")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing decision"))?,
        )?;
        let candidate = self
            .candidates
            .iter_mut()
            .find(|c| c.id == candidate_id)
            .ok_or_else(|| PackageError::new("not_found", "candidate not found"))?;
        candidate.status = decision;
        if decision == CandidateStatus::Approved
            && !self.entries.iter().any(|e| e.id == candidate.id)
        {
            self.entries.push(KnowledgeEntry {
                id: candidate.id.clone(),
                kind: candidate.kind,
                title: candidate.title.clone(),
                summary: candidate.summary.clone(),
                provenance: candidate.provenance.clone(),
            });
        }
        serde_json::to_value(candidate).map_err(|e| PackageError::new("internal", e.to_string()))
    }
}
