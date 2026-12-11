//! Project-scoped memory store with provenance, optimistic concurrency, soft delete and history.

use super::PackageError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryKind {
    Fact,
    Preference,
    Decision,
    Procedure,
    Episode,
    Reference,
}

impl MemoryKind {
    pub fn parse(s: &str) -> Result<Self, PackageError> {
        match s {
            "fact" => Ok(Self::Fact),
            "preference" => Ok(Self::Preference),
            "decision" => Ok(Self::Decision),
            "procedure" => Ok(Self::Procedure),
            "episode" => Ok(Self::Episode),
            "reference" => Ok(Self::Reference),
            other => Err(PackageError::new(
                "invalid_input",
                format!("unknown memory kind {other}"),
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fact => "fact",
            Self::Preference => "preference",
            Self::Decision => "decision",
            Self::Procedure => "procedure",
            Self::Episode => "episode",
            Self::Reference => "reference",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySource {
    pub kind: String,
    pub reference: String,
    pub author_user: String,
    pub author_agent: String,
    pub provider: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRecord {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub summary: String,
    pub details: String,
    pub kind: MemoryKind,
    pub tags: Vec<String>,
    pub importance: u8,
    pub pinned: bool,
    pub source: MemorySource,
    pub version: u32,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryHistoryEntry {
    pub memory_id: String,
    pub project_id: String,
    pub version: u32,
    pub action: String,
    pub changed_by: String,
    pub changed_at: i64,
    pub summary: String,
}

#[derive(Default)]
struct Inner {
    next_id: u64,
    records: BTreeMap<(String, String), MemoryRecord>,
    history: Vec<MemoryHistoryEntry>,
}

#[derive(Default)]
pub struct ProjectMemoryStore {
    inner: Mutex<Inner>,
}

impl ProjectMemoryStore {
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        project_id: &str,
        name: &str,
        summary: &str,
        details: &str,
        kind: MemoryKind,
        tags: Vec<String>,
        importance: u8,
        pinned: bool,
        source: MemorySource,
        now_ms: i64,
    ) -> Result<MemoryRecord, PackageError> {
        let mut inner = self.inner.lock().unwrap();
        let name_norm = name.trim();
        let duplicate = inner.records.values().any(|r| {
            r.project_id == project_id
                && r.deleted_at.is_none()
                && r.name.eq_ignore_ascii_case(name_norm)
        });
        if duplicate {
            return Err(PackageError::new(
                "name_exists",
                "active record with this name already exists in project",
            ));
        }
        inner.next_id += 1;
        let id = format!("mem-{}", inner.next_id);
        let record = MemoryRecord {
            id: id.clone(),
            project_id: project_id.to_owned(),
            name: name_norm.to_owned(),
            summary: summary.trim().to_owned(),
            details: details.to_owned(),
            kind,
            tags,
            importance,
            pinned,
            source: source.clone(),
            version: 1,
            created_at: now_ms,
            updated_at: now_ms,
            deleted_at: None,
        };
        inner
            .records
            .insert((project_id.to_owned(), id.clone()), record.clone());
        inner.history.push(MemoryHistoryEntry {
            memory_id: id,
            project_id: project_id.to_owned(),
            version: 1,
            action: "created".to_owned(),
            changed_by: source.author_agent,
            changed_at: now_ms,
            summary: record.summary.clone(),
        });
        Ok(record)
    }

    pub fn get_by_id(&self, project_id: &str, id: &str) -> Option<MemoryRecord> {
        let inner = self.inner.lock().unwrap();
        inner
            .records
            .get(&(project_id.to_owned(), id.to_owned()))
            .filter(|r| r.deleted_at.is_none())
            .cloned()
    }

    pub fn get_by_name(&self, project_id: &str, name: &str) -> Option<MemoryRecord> {
        let inner = self.inner.lock().unwrap();
        inner
            .records
            .values()
            .find(|r| {
                r.project_id == project_id
                    && r.deleted_at.is_none()
                    && r.name.eq_ignore_ascii_case(name.trim())
            })
            .cloned()
    }

    pub fn search(
        &self,
        project_id: &str,
        query: &str,
        kind: Option<MemoryKind>,
        limit: usize,
    ) -> Vec<MemoryRecord> {
        let inner = self.inner.lock().unwrap();
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let mut hits: Vec<MemoryRecord> = inner
            .records
            .values()
            .filter(|r| r.project_id == project_id && r.deleted_at.is_none())
            .filter(|r| kind.is_none_or(|k| r.kind == k))
            .filter(|r| {
                let haystack = format!(
                    "{} {} {} {}",
                    r.name,
                    r.summary,
                    r.details,
                    r.tags.join(" ")
                )
                .to_ascii_lowercase();
                terms.iter().all(|t| haystack.contains(t))
            })
            .cloned()
            .collect();
        hits.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.importance.cmp(&a.importance))
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        hits.truncate(limit);
        hits
    }

    pub fn list_active(&self, project_id: &str) -> Vec<MemoryRecord> {
        let inner = self.inner.lock().unwrap();
        inner
            .records
            .values()
            .filter(|r| r.project_id == project_id && r.deleted_at.is_none())
            .cloned()
            .collect()
    }

    pub fn soft_delete(
        &self,
        project_id: &str,
        id: &str,
        expected_version: u32,
        changed_by: &str,
        now_ms: i64,
    ) -> Result<MemoryRecord, PackageError> {
        let mut inner = self.inner.lock().unwrap();
        let key = (project_id.to_owned(), id.to_owned());
        let record = inner.records.get_mut(&key).ok_or_else(|| {
            PackageError::new("not_found_in_scope", "record not found in project scope")
        })?;
        if record.version != expected_version {
            return Err(PackageError::new(
                "version_conflict",
                format!(
                    "expected version {expected_version}, current is {}",
                    record.version
                ),
            ));
        }
        if record.deleted_at.is_some() {
            return Err(PackageError::new(
                "not_found_in_scope",
                "record already deleted",
            ));
        }
        record.version += 1;
        record.deleted_at = Some(now_ms);
        record.updated_at = now_ms;
        let snapshot = record.clone();
        inner.history.push(MemoryHistoryEntry {
            memory_id: snapshot.id.clone(),
            project_id: project_id.to_owned(),
            version: snapshot.version,
            action: "deleted".to_owned(),
            changed_by: changed_by.to_owned(),
            changed_at: now_ms,
            summary: snapshot.summary.clone(),
        });
        Ok(snapshot)
    }

    pub fn history_for(&self, project_id: &str, memory_id: &str) -> Vec<MemoryHistoryEntry> {
        let inner = self.inner.lock().unwrap();
        inner
            .history
            .iter()
            .filter(|h| h.project_id == project_id && h.memory_id == memory_id)
            .cloned()
            .collect()
    }

    pub fn purge_all(&self) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let count = inner.records.len() + inner.history.len();
        inner.records.clear();
        inner.history.clear();
        count
    }
}
