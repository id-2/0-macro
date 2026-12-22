//! Project-scoped memory store with provenance, optimistic concurrency, soft delete and history.

use super::PackageError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_reference: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author_provider: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub record: MemoryRecord,
    pub score: u32,
    pub matched_fields: Vec<String>,
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

fn score_record(record: &MemoryRecord, terms: &[String]) -> Option<(u32, Vec<String>)> {
    let name_lower = record.name.to_ascii_lowercase();
    let summary_lower = record.summary.to_ascii_lowercase();
    let details_lower = record.details.to_ascii_lowercase();
    let tags_lower: Vec<String> = record
        .tags
        .iter()
        .map(|tag| tag.to_ascii_lowercase())
        .collect();
    let source_fields = [
        record.source.kind.to_ascii_lowercase(),
        record.source.reference.to_ascii_lowercase(),
        record.source.author_agent.to_ascii_lowercase(),
        record.source.author_user.to_ascii_lowercase(),
        record.source.provider.to_ascii_lowercase(),
    ];

    let mut score: u32 = 0;
    let mut matched = BTreeSet::new();

    for term in terms {
        let mut matched_term = false;
        if name_lower.contains(term) {
            score += 20;
            if name_lower.starts_with(term) {
                score += 6;
            }
            matched.insert("name");
            matched_term = true;
        }
        if tags_lower.iter().any(|tag| tag == term) {
            score += 26;
            matched.insert("tags");
            matched_term = true;
        } else if tags_lower.iter().any(|tag| tag.contains(term)) {
            score += 16;
            matched.insert("tags");
            matched_term = true;
        }
        if summary_lower.contains(term) {
            score += 10;
            matched.insert("summary");
            matched_term = true;
        }
        if details_lower.contains(term) {
            score += 4;
            matched.insert("details");
            matched_term = true;
        }
        if source_fields.iter().any(|field| field.contains(term)) {
            score += 3;
            matched.insert("source");
            matched_term = true;
        }
        if !matched_term {
            return None;
        }
    }

    if !terms.is_empty() && name_lower == terms.join(" ") {
        score += 100;
    }
    if record.pinned {
        score += 25;
    }
    score += u32::from(record.importance / 10);

    let matched_fields = matched.into_iter().map(str::to_owned).collect();
    Some((score, matched_fields))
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
            tags: normalize_tags(tags),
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
            source_reference: source.reference,
            author_provider: source.provider,
        });
        Ok(record)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &self,
        project_id: &str,
        id: &str,
        expected_version: u32,
        name: &str,
        summary: &str,
        details: &str,
        kind: MemoryKind,
        tags: Vec<String>,
        importance: u8,
        pinned: bool,
        source: MemorySource,
        changed_by: &str,
        now_ms: i64,
    ) -> Result<MemoryRecord, PackageError> {
        let mut inner = self.inner.lock().unwrap();
        let name_norm = name.trim();
        let key = (project_id.to_owned(), id.to_owned());
        let duplicate = inner.records.values().any(|r| {
            r.project_id == project_id
                && r.id != id
                && r.deleted_at.is_none()
                && r.name.eq_ignore_ascii_case(name_norm)
        });
        if duplicate {
            return Err(PackageError::new(
                "name_exists",
                "active record with this name already exists in project",
            ));
        }
        let record = inner.records.get_mut(&key).ok_or_else(|| {
            PackageError::new("not_found_in_scope", "record not found in project scope")
        })?;
        if record.deleted_at.is_some() {
            return Err(PackageError::new(
                "not_found_in_scope",
                "record already deleted",
            ));
        }
        if record.version != expected_version {
            return Err(PackageError::new(
                "version_conflict",
                format!(
                    "expected version {expected_version}, current is {}",
                    record.version
                ),
            ));
        }
        record.name = name_norm.to_owned();
        record.summary = summary.trim().to_owned();
        record.details = details.to_owned();
        record.kind = kind;
        record.tags = normalize_tags(tags);
        record.importance = importance;
        record.pinned = pinned;
        record.source = source.clone();
        record.version += 1;
        record.updated_at = now_ms;
        let snapshot = record.clone();
        inner.history.push(MemoryHistoryEntry {
            memory_id: snapshot.id.clone(),
            project_id: project_id.to_owned(),
            version: snapshot.version,
            action: "updated".to_owned(),
            changed_by: changed_by.to_owned(),
            changed_at: now_ms,
            summary: snapshot.summary.clone(),
            source_reference: source.reference,
            author_provider: source.provider,
        });
        Ok(snapshot)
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
        self.search_filtered(project_id, query, kind, None, limit)
            .into_iter()
            .map(|hit| hit.record)
            .collect()
    }

    pub fn search_ranked(
        &self,
        project_id: &str,
        query: &str,
        kind: Option<MemoryKind>,
        limit: usize,
    ) -> Vec<SearchHit> {
        self.search_filtered(project_id, query, kind, None, limit)
    }

    pub fn search_filtered(
        &self,
        project_id: &str,
        query: &str,
        kind: Option<MemoryKind>,
        tag: Option<&str>,
        limit: usize,
    ) -> Vec<SearchHit> {
        let inner = self.inner.lock().unwrap();
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let tag_filter = tag
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_ascii_lowercase);
        let mut hits: Vec<SearchHit> = inner
            .records
            .values()
            .filter(|r| r.project_id == project_id && r.deleted_at.is_none())
            .filter(|r| kind.is_none_or(|k| r.kind == k))
            .filter(|r| {
                tag_filter.as_deref().is_none_or(|wanted| {
                    r.tags
                        .iter()
                        .any(|item| item.to_ascii_lowercase() == wanted)
                })
            })
            .filter_map(|r| {
                score_record(r, &terms).map(|(score, matched_fields)| SearchHit {
                    record: r.clone(),
                    score,
                    matched_fields,
                })
            })
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.record.pinned.cmp(&a.record.pinned))
                .then_with(|| b.record.importance.cmp(&a.record.importance))
                .then_with(|| b.record.updated_at.cmp(&a.record.updated_at))
                .then_with(|| a.record.name.cmp(&b.record.name))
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
            source_reference: snapshot.source.reference.clone(),
            author_provider: snapshot.source.provider.clone(),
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
