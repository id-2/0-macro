//! Normalized work item, 5 kanban status categories, and sync state models
//! (MIT-adapted from `bb-plugin-taskboard` `contract.ts`, Copyright (c) 2026 Mateo Cerquetella).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackerKind {
    Github,
    Gitlab,
    Gitea,
    Linear,
    Jira,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusCategory {
    Backlog,
    Todo,
    InProgress,
    InReview,
    Done,
}

impl StatusCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::InReview => "in_review",
            Self::Done => "done",
        }
    }

    pub fn from_status_hint(state: &str, labels: &[String]) -> Self {
        let s = state.trim().to_ascii_lowercase();
        if matches!(
            s.as_str(),
            "done" | "closed" | "completed" | "resolved" | "canceled" | "cancelled"
        ) {
            return Self::Done;
        }
        if s.contains("review")
            || labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("review"))
        {
            return Self::InReview;
        }
        if s.contains("progress")
            || s == "started"
            || labels.iter().any(|l| {
                l.to_ascii_lowercase().contains("in-progress")
                    || l.to_ascii_lowercase().contains("doing")
            })
        {
            return Self::InProgress;
        }
        if s == "backlog"
            || s == "triage"
            || labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains("backlog"))
        {
            return Self::Backlog;
        }
        Self::Todo
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkItem {
    pub project_id: String,
    pub source: TrackerKind,
    pub external_id: String,
    pub title: String,
    pub status_id: String,
    pub status_category: StatusCategory,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    pub url: String,
    pub updated_at: String,
    pub account_fingerprint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncStatus {
    Idle,
    Syncing,
    Ok,
    Partial,
    Error,
    Stale,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub project_id: String,
    pub source: TrackerKind,
    pub status: SyncStatus,
    pub cursor: Option<String>,
    pub pages_done: usize,
    pub items_loaded: usize,
    pub last_synced_at_ms: Option<i64>,
    pub last_error_code: Option<String>,
    pub account_fingerprint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBinding {
    pub project_id: String,
    pub source: TrackerKind,
    /// Base origin such as `https://api.github.com` or local contract server `http://127.0.0.1:<port>`.
    pub base_url: String,
    /// Provider locator: `owner/repo` (GitHub/Gitea), project id/path (GitLab), team key (Linear), project key (Jira).
    pub locator: String,
    pub account_fingerprint: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardColumns {
    pub backlog: Vec<WorkItem>,
    pub todo: Vec<WorkItem>,
    pub in_progress: Vec<WorkItem>,
    pub in_review: Vec<WorkItem>,
    pub done: Vec<WorkItem>,
}

pub fn group_into_kanban(items: &[WorkItem]) -> BoardColumns {
    let mut cols = BoardColumns::default();
    for item in items {
        match item.status_category {
            StatusCategory::Backlog => cols.backlog.push(item.clone()),
            StatusCategory::Todo => cols.todo.push(item.clone()),
            StatusCategory::InProgress => cols.in_progress.push(item.clone()),
            StatusCategory::InReview => cols.in_review.push(item.clone()),
            StatusCategory::Done => cols.done.push(item.clone()),
        }
    }
    cols
}
