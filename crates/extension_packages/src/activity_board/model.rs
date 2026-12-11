//! Data model for `rox.activity-board`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoardColumn {
    Working,
    Attention,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutorHealth {
    Connected,
    Offline,
    Reconnecting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy {
    Project,
    Executor,
    Status,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Freshness {
    Live,
    Stale { since_ms: i64 },
    Recovering,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionActivity {
    pub session_id: String,
    pub project_id: String,
    pub project_name: String,
    pub title: String,
    pub executor_id: String,
    pub executor_health: ExecutorHealth,
    pub column: BoardColumn,
    pub attention_reason: Option<String>,
    pub completed_at_ms: Option<i64>,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardCard {
    pub session_id: String,
    pub project_id: String,
    pub project_name: String,
    pub title: String,
    pub executor_id: String,
    pub executor_health: ExecutorHealth,
    pub column: BoardColumn,
    pub attention_reason: Option<String>,
    pub completed_at_ms: Option<i64>,
    pub last_confirmed_at_ms: i64,
    pub freshness: Freshness,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGroup {
    pub group_key: String,
    pub group_label: String,
    pub cards: Vec<BoardCard>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshot {
    pub freshness: Freshness,
    pub last_confirmed_at_ms: Option<i64>,
    pub groups: Vec<ProjectGroup>,
    pub attention: Vec<BoardCard>,
    pub completed: Vec<BoardCard>,
    pub failed: Vec<BoardCard>,
}
