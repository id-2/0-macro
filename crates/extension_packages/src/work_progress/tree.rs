//! Task tree records, weighted progress and storage layout.
//!
//! Progress math ported from `src/tasks.ts` of `@deepseek-ai/dsh-timeline`
//! (MIT): a leaf counts 1 when done, else 0; a group is the weight-averaged
//! progress of its live children and stays below 1 until every child is done.
//! Retired tasks are left out of every measure.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{APPLIED_IDS_KEPT, Host, MAX_TASKS, PackageError};

/// Status of one task. Wire form is kebab case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskStatus {
    /// Not started.
    Pending,
    /// In progress.
    Active,
    /// Finished.
    Done,
    /// Waiting on something outside the agent.
    Blocked,
    /// Dropped; kept for history, excluded from progress.
    Retired,
}

/// Who created the task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskSource {
    /// `progress-plan` tool.
    Agent,
    /// Mirrored from the session's ACP plan.
    Plan,
}

/// One task, stored at `tree/<sessionId>/<taskId>`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// Package-local id chosen by the agent.
    pub id: String,
    /// Parent task id; `None` for a root.
    pub parent: Option<String>,
    /// Short title, at most 200 characters.
    pub title: String,
    /// Relative weight among siblings, 1 to 100.
    pub weight: u32,
    /// Current status.
    pub status: TaskStatus,
    /// Last note the agent gave with a status change.
    pub note: String,
    /// Origin.
    pub source: TaskSource,
    /// Number of applied changes.
    pub revisions: u32,
    /// Time of the last change, ms.
    pub updated_at: i64,
    /// Ids of the last updates applied to this task (call or event ids).
    pub applied: Vec<String>,
}

/// Per-session index, stored at `meta/<sessionId>`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// Task ids in display order.
    pub order: Vec<String>,
    /// Ids of plan calls and events already applied to the session.
    pub applied: Vec<String>,
    /// First time the tree changed, ms.
    pub started_at: Option<i64>,
    /// Last time the tree changed, ms.
    pub changed_at: Option<i64>,
    /// End of the last report per level, ms.
    pub report_ends: Vec<i64>,
}

/// Result of [`measure`] for one node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// 0 to 1.
    pub progress: f64,
    /// Done leaves below the node (the node itself when it is a leaf).
    pub done: u32,
    /// Live leaves below the node.
    pub total: u32,
}

/// Measures every task and the virtual root (`None`).
pub fn measure(tasks: &[Task]) -> HashMap<Option<String>, Measure> {
    let mut children: HashMap<Option<&str>, Vec<&Task>> = HashMap::new();
    for task in tasks.iter().filter(|t| t.status != TaskStatus::Retired) {
        children
            .entry(task.parent.as_deref())
            .or_default()
            .push(task);
    }
    let mut out = HashMap::new();
    visit(None, &children, &mut out);
    out
}

fn visit(
    id: Option<&str>,
    children: &HashMap<Option<&str>, Vec<&Task>>,
    out: &mut HashMap<Option<String>, Measure>,
) -> Option<Measure> {
    let rows = children.get(&id)?;
    let mut weighted = 0.0;
    let mut weights = 0.0;
    let (mut done, mut total) = (0, 0);
    let mut all_done = true;
    for task in rows {
        let m = visit(Some(task.id.as_str()), children, out).unwrap_or(Measure {
            progress: if task.status == TaskStatus::Done {
                1.0
            } else {
                0.0
            },
            done: u32::from(task.status == TaskStatus::Done),
            total: 1,
        });
        out.insert(Some(task.id.clone()), m);
        let w = f64::from(task.weight.max(1));
        weighted += w * m.progress;
        weights += w;
        done += m.done;
        total += m.total;
        all_done &= m.progress >= 1.0;
    }
    let progress = if all_done {
        1.0
    } else {
        (weighted / weights).min(0.9999)
    };
    let m = Measure {
        progress,
        done,
        total,
    };
    out.insert(id.map(str::to_owned), m);
    Some(m)
}

/// Checks a task id: 1 to 64 of `[A-Za-z0-9._-]`.
pub fn check_task_id(id: &str) -> Result<(), PackageError> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(PackageError::invalid(format!(
            "task id {id:?} must be 1 to 64 of A-Z a-z 0-9 . _ -"
        )))
    }
}

/// Checks a session id before it becomes part of a key: 1 to 64 of `[A-Za-z0-9-]`.
pub fn check_session_id(id: &str) -> Result<(), PackageError> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(PackageError::invalid("sessionId is not a session id"))
    }
}

/// Storage key of one task.
pub fn task_key(session_id: &str, task_id: &str) -> String {
    format!("tree/{session_id}/{task_id}")
}

/// Storage key of the session index.
pub fn meta_key(session_id: &str) -> String {
    format!("meta/{session_id}")
}

/// Pushes an applied id and keeps the last [`APPLIED_IDS_KEPT`].
pub fn remember(applied: &mut Vec<String>, id: &str) {
    applied.push(id.to_owned());
    if applied.len() > APPLIED_IDS_KEPT {
        applied.drain(..applied.len() - APPLIED_IDS_KEPT);
    }
}

/// A loaded tree: index, its revision, tasks in index order.
pub struct Loaded {
    /// Session index.
    pub meta: Meta,
    /// Revision of the index, `None` when absent.
    pub revision: Option<u64>,
    /// Tasks in `meta.order`.
    pub tasks: Vec<Task>,
}

fn decode<T: for<'de> Deserialize<'de>>(value: Value, what: &str) -> Result<T, PackageError> {
    serde_json::from_value(value).map_err(|e| {
        PackageError::new("host_unavailable", format!("stored {what} unreadable: {e}"))
    })
}

/// Loads the tree of a session. A session without data yields an empty tree.
pub async fn load<H: Host>(host: &H, session_id: &str) -> Result<Loaded, PackageError> {
    let (meta, revision) = match host.storage_get(&meta_key(session_id)).await? {
        Some(stored) => (
            decode::<Meta>(stored.value, "index")?,
            Some(stored.revision),
        ),
        None => (Meta::default(), None),
    };
    let mut tasks = Vec::with_capacity(meta.order.len());
    for id in &meta.order {
        if let Some(stored) = host.storage_get(&task_key(session_id, id)).await? {
            tasks.push(decode::<Task>(stored.value, "task")?);
        }
    }
    Ok(Loaded {
        meta,
        revision,
        tasks,
    })
}

/// Writes changed tasks first, then the index with `ifRevision`. A concurrent
/// writer makes the index write fail with `invalid_input`; task records carry
/// their own applied ids, so a retry of the same update changes nothing twice.
pub async fn save<H: Host>(
    host: &H,
    session_id: &str,
    loaded: &Loaded,
    changed: &[&Task],
) -> Result<(), PackageError> {
    if loaded.meta.order.len() > MAX_TASKS {
        return Err(PackageError::new(
            "quota_exceeded",
            format!("at most {MAX_TASKS} tasks per session"),
        ));
    }
    for task in changed {
        let value = serde_json::to_value(task).map_err(|e| PackageError::invalid(e.to_string()))?;
        host.storage_set(&task_key(session_id, &task.id), value, None)
            .await?;
    }
    let meta =
        serde_json::to_value(&loaded.meta).map_err(|e| PackageError::invalid(e.to_string()))?;
    host.storage_set(
        &meta_key(session_id),
        meta,
        Some(loaded.revision.unwrap_or(0)),
    )
    .await?;
    Ok(())
}

/// Finds the parent chain of `id` and fails on a cycle or an unknown parent.
pub fn check_parents(tasks: &[Task]) -> Result<(), PackageError> {
    let by_id: HashMap<&str, &Task> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    for task in tasks {
        let mut seen = vec![task.id.as_str()];
        let mut parent = task.parent.as_deref();
        while let Some(p) = parent {
            if seen.contains(&p) {
                return Err(PackageError::invalid("task tree contains a cycle"));
            }
            let Some(next) = by_id.get(p) else {
                return Err(PackageError::invalid(format!("unknown parent {p}")));
            };
            seen.push(p);
            parent = next.parent.as_deref();
        }
    }
    Ok(())
}
