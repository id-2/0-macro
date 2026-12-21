//! Deterministic, visibility-checked graph reducer for server-side events.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::host::Host;
use super::{EventDelivery, LINEAGE_KEY, MAX_NODES, PackageError};

/// Kind of node in the agent graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Task,
    Session,
    Turn,
    Subagent,
    Tool,
}

/// Lifecycle status of a graph node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeStatus {
    Idle,
    Queued,
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl NodeStatus {
    fn rank(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Queued => 1,
            Self::Waiting => 2,
            Self::Running => 3,
            Self::Done => 4,
            Self::Failed | Self::Cancelled => 5,
        }
    }

    fn merge(self, incoming: Self) -> Self {
        if incoming.rank() >= self.rank() {
            incoming
        } else {
            self
        }
    }

    fn from_wire(raw: Option<&str>, fallback: Self) -> Self {
        match raw {
            Some("idle") => Self::Idle,
            Some("queued") => Self::Queued,
            Some("waiting") => Self::Waiting,
            Some("running") => Self::Running,
            Some("done" | "completed" | "closed") => Self::Done,
            Some("failed" | "error") => Self::Failed,
            Some("cancelled") => Self::Cancelled,
            _ => fallback,
        }
    }
}

/// One node in the persisted lineage projection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub id: String,
    pub parent_id: Option<String>,
    pub kind: NodeKind,
    pub label: String,
    pub status: NodeStatus,
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

/// Directed edge between two visible nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub id: String,
    pub from: String,
    pub to: String,
}

/// Canonical snapshot derived from stored lineage state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphSnapshot {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LineageState {
    seen_event_ids: BTreeSet<String>,
    nodes: BTreeMap<String, GraphNode>,
    truncated: bool,
}

fn is_placeholder_label(label: &str) -> bool {
    label == "Agent Session" || label == "Сессия агента"
}

impl LineageState {
    fn upsert(&mut self, incoming: GraphNode) {
        if let Some(existing) = self.nodes.get_mut(&incoming.id) {
            if let Some(parent) = incoming.parent_id {
                existing.parent_id = Some(parent);
            }
            if !incoming.label.is_empty() && incoming.label != existing.id {
                let existing_placeholder = is_placeholder_label(&existing.label);
                let incoming_placeholder = is_placeholder_label(&incoming.label);
                if incoming_placeholder
                    && !existing_placeholder
                    && existing.label != existing.id
                {
                    // Preserve real titles over generic placeholder names.
                } else if existing.label == existing.id
                    || (existing_placeholder && !incoming_placeholder)
                    || incoming.label.len() >= existing.label.len()
                {
                    existing.label = incoming.label;
                }
            }
            existing.status = existing.status.merge(incoming.status);
            if incoming.session_id.is_some() {
                existing.session_id = incoming.session_id;
            }
            if incoming.task_id.is_some() {
                existing.task_id = incoming.task_id;
            }
            existing.started_at = earlier_iso(existing.started_at.take(), incoming.started_at);
            existing.completed_at = later_iso(existing.completed_at.take(), incoming.completed_at);
            return;
        }
        if self.nodes.len() >= MAX_NODES {
            self.truncated = true;
            return;
        }
        self.nodes.insert(incoming.id.clone(), incoming);
    }

    fn snapshot(&self) -> GraphSnapshot {
        let mut nodes: Vec<GraphNode> = self.nodes.values().cloned().collect();
        nodes.sort_by(|a, b| {
            a.kind
                .cmp(&b.kind)
                .then_with(|| a.started_at.cmp(&b.started_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        let visible_ids: BTreeSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
        let edges = nodes
            .iter()
            .filter_map(|node| {
                let parent = node.parent_id.as_deref()?;
                if visible_ids.contains(parent) {
                    Some(GraphEdge {
                        id: format!("{parent}->{}", node.id),
                        from: parent.to_owned(),
                        to: node.id.clone(),
                    })
                } else {
                    None
                }
            })
            .collect();
        GraphSnapshot {
            nodes,
            edges,
            truncated: self.truncated,
        }
    }
}

fn earlier_iso(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if x <= y { x } else { y }),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

fn later_iso(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if x >= y { x } else { y }),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

fn str_field<'a>(payload: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    payload
        .get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
}

/// Checks visibility via the host and applies one server event idempotently.
pub async fn ingest_server_event<H: Host>(
    host: &H,
    event: &EventDelivery,
) -> Result<bool, PackageError> {
    let stored = host.storage_get(LINEAGE_KEY).await?;
    let (mut state, rev): (LineageState, Option<u64>) = match stored {
        Some(item) => (
            serde_json::from_value(item.value).unwrap_or_default(),
            Some(item.revision),
        ),
        None => (LineageState::default(), None),
    };

    if state.seen_event_ids.contains(&event.event_id) {
        return Ok(false);
    }

    let session_id = str_field(&event.payload, "sessionId");
    let parent_session_id = str_field(&event.payload, "parentSessionId");
    let task_id = str_field(&event.payload, "taskId");

    // Verify visibility of every referenced session and task before writing anything.
    let session = match session_id {
        Some(id) => match host.session_get(id).await {
            Ok(snap) => Some(snap),
            Err(err) if err.code == "not_found" || err.code == "forbidden" => {
                // Hidden session: drop silently without creating any node or edge.
                return Ok(false);
            }
            Err(err) => return Err(err),
        },
        None => None,
    };

    if let Some(parent_id) = parent_session_id {
        match host.session_get(parent_id).await {
            Ok(_) => {}
            Err(err) if err.code == "not_found" || err.code == "forbidden" => return Ok(false),
            Err(err) => return Err(err),
        }
    }

    let task = match task_id {
        Some(id) => match host.task_get(id).await {
            Ok(snap) => Some(snap),
            Err(err) if err.code == "not_found" || err.code == "forbidden" => return Ok(false),
            Err(err) => return Err(err),
        },
        None => None,
    };

    match event.name.as_str() {
        "task.linked" => {
            if let Some(t) = &task {
                state.upsert(GraphNode {
                    id: t.id.clone(),
                    parent_id: None,
                    kind: NodeKind::Task,
                    label: t.title.clone(),
                    status: NodeStatus::from_wire(Some(&t.status), NodeStatus::Running),
                    session_id: None,
                    task_id: Some(t.id.clone()),
                    started_at: Some(event.occurred_at.clone()),
                    completed_at: None,
                });
            }
            if let Some(s) = &session {
                let parent = parent_session_id
                    .map(str::to_owned)
                    .or_else(|| task.as_ref().map(|t| t.id.clone()))
                    .or_else(|| s.parent_session_id.clone())
                    .or_else(|| s.task_id.clone());
                state.upsert(GraphNode {
                    id: s.id.clone(),
                    parent_id: parent,
                    kind: NodeKind::Session,
                    label: s.title.clone(),
                    status: NodeStatus::from_wire(Some(&s.status), NodeStatus::Running),
                    session_id: Some(s.id.clone()),
                    task_id: task
                        .as_ref()
                        .map(|t| t.id.clone())
                        .or_else(|| s.task_id.clone()),
                    started_at: Some(event.occurred_at.clone()),
                    completed_at: None,
                });
            }
        }
        "session.opened" | "session.turn-started" | "session.turn-finished" | "session.closed" => {
            let Some(s) = session else {
                return Ok(false);
            };
            let fallback = match event.name.as_str() {
                "session.closed" => NodeStatus::Done,
                "session.turn-finished" => NodeStatus::Idle,
                _ => NodeStatus::Running,
            };
            let status = NodeStatus::from_wire(
                str_field(&event.payload, "status").or(Some(&s.status)),
                fallback,
            );
            let parent = parent_session_id
                .map(str::to_owned)
                .or_else(|| s.parent_session_id.clone())
                .or_else(|| task.as_ref().map(|t| t.id.clone()))
                .or_else(|| s.task_id.clone());
            state.upsert(GraphNode {
                id: s.id.clone(),
                parent_id: parent,
                kind: NodeKind::Session,
                label: s.title.clone(),
                status,
                session_id: Some(s.id.clone()),
                task_id: task
                    .as_ref()
                    .map(|t| t.id.clone())
                    .or_else(|| s.task_id.clone()),
                started_at: if event.name == "session.opened" {
                    Some(event.occurred_at.clone())
                } else {
                    None
                },
                completed_at: if event.name == "session.closed" {
                    Some(event.occurred_at.clone())
                } else {
                    None
                },
            });
        }
        _ => return Ok(false),
    }

    state.seen_event_ids.insert(event.event_id.clone());
    let serialized = serde_json::to_value(&state)
        .map_err(|_| PackageError::new("invalid_input", "failed to serialize lineage"))?;
    host.storage_set(LINEAGE_KEY, serialized, rev).await?;
    Ok(true)
}

/// Reads the current canonical snapshot from package storage.
pub async fn load_snapshot<H: Host>(host: &H) -> Result<GraphSnapshot, PackageError> {
    let Some(stored) = host.storage_get(LINEAGE_KEY).await? else {
        return Ok(GraphSnapshot {
            nodes: Vec::new(),
            edges: Vec::new(),
            truncated: false,
        });
    };
    let state: LineageState = serde_json::from_value(stored.value).unwrap_or_default();
    Ok(state.snapshot())
}
