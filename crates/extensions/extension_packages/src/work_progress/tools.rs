//! The three agent tools. Effect classes (manifest `hint`, contract 9.2):
//!
//! | Tool | Name for the model | `hint` | `ToolKind` |
//! |---|---|---|---|
//! | `progress-plan` | `ext__rox_work_progress__progress_plan` | `write` | `Additive` |
//! | `progress-update` | `ext__rox_work_progress__progress_update` | `write` | `Additive` |
//! | `progress-read` | `ext__rox_work_progress__progress_read` | `readonly` | `ReadOnly` |
//!
//! Write tools act only on the session the call runs in (`Caller.session_id`);
//! an argument cannot point them at another session. Both are idempotent per
//! `callId`. Every tool first calls `sessions.get`, so a session the caller
//! cannot open answers `not_found` and no row is read or written.

use serde::Deserialize;
use serde_json::{Value, json};

use super::tree::{self, Loaded, Task, TaskSource, TaskStatus, check_task_id, measure, remember};
use super::{Host, MAX_TASKS, PackageError, ToolCall};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlanInput {
    session_id: Option<String>,
    tasks: Vec<PlanTask>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanTask {
    id: String,
    parent: Option<String>,
    title: String,
    weight: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateInput {
    session_id: Option<String>,
    updates: Vec<UpdateItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateItem {
    id: String,
    status: TaskStatus,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReadInput {
    session_id: Option<String>,
}

fn parse<T: for<'de> Deserialize<'de>>(input: &Value) -> Result<T, PackageError> {
    serde_json::from_value(input.clone()).map_err(|e| PackageError::invalid(e.to_string()))
}

/// The session a write tool acts on: the calling session, never another one.
fn own_session(call: &ToolCall, named: Option<&str>) -> Result<String, PackageError> {
    let Some(own) = call.session_id.as_deref() else {
        return Err(PackageError::invalid(
            "this tool runs only inside an agent session",
        ));
    };
    if named.is_some_and(|n| n != own) {
        return Err(PackageError::new(
            "forbidden",
            "a write tool changes only the session it runs in",
        ));
    }
    tree::check_session_id(own)?;
    Ok(own.to_owned())
}

fn max_tasks<H: Host>(host: &H) -> usize {
    host.setting("max-tasks")
        .and_then(|v| v.as_u64())
        .map_or(500, |n| usize::try_from(n).unwrap_or(MAX_TASKS))
        .min(MAX_TASKS)
}

/// Summary returned by every tool and rendered by the chat card.
pub fn summary(session_id: &str, loaded: &Loaded, changed: usize) -> Value {
    let measures = measure(&loaded.tasks);
    let root = measures.get(&None).copied();
    let tasks: Vec<Value> = loaded
        .tasks
        .iter()
        .map(|t| {
            let m = measures.get(&Some(t.id.clone()));
            json!({
                "id": t.id,
                "parent": t.parent,
                "title": t.title,
                "status": t.status,
                "weight": t.weight,
                "progress": m.map_or(0.0, |m| m.progress),
                "revisions": t.revisions,
                "updatedAt": t.updated_at,
            })
        })
        .collect();
    json!({
        "sessionId": session_id,
        "progress": root.map_or(0.0, |m| m.progress),
        "done": root.map_or(0, |m| m.done),
        "total": root.map_or(0, |m| m.total),
        "changed": changed,
        "tasks": tasks,
    })
}

/// `progress-plan`: publish or extend the task tree. Existing ids keep status.
pub async fn plan<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    let input: PlanInput = parse(&call.input)?;
    let session_id = own_session(call, input.session_id.as_deref())?;
    host.session_get(&session_id).await?;
    if input.tasks.is_empty() {
        return Err(PackageError::invalid("tasks must not be empty"));
    }
    let mut loaded = tree::load(host, &session_id).await?;
    if loaded.meta.applied.iter().any(|id| id == &call.call_id) {
        return Ok(summary(&session_id, &loaded, 0));
    }
    let now = host.now_ms();
    let mut changed_ids: Vec<String> = Vec::new();
    for item in &input.tasks {
        check_task_id(&item.id)?;
        if let Some(parent) = &item.parent {
            check_task_id(parent)?;
        }
        let title = item.title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(PackageError::invalid(format!(
                "task {} needs a title of 1 to 200 characters",
                item.id
            )));
        }
        let weight = item.weight.unwrap_or(1);
        if !(1..=100).contains(&weight) {
            return Err(PackageError::invalid(format!(
                "task {} weight must be 1 to 100",
                item.id
            )));
        }
        if changed_ids.contains(&item.id) {
            return Err(PackageError::invalid(format!("duplicate task {}", item.id)));
        }
        match loaded.tasks.iter_mut().find(|t| t.id == item.id) {
            Some(task) => {
                if task.title != title || task.parent != item.parent || task.weight != weight {
                    task.title = title.to_owned();
                    task.parent.clone_from(&item.parent);
                    task.weight = weight;
                    task.revisions += 1;
                    task.updated_at = now;
                    remember(&mut task.applied, &call.call_id);
                    changed_ids.push(item.id.clone());
                }
            }
            None => {
                loaded.tasks.push(Task {
                    id: item.id.clone(),
                    parent: item.parent.clone(),
                    title: title.to_owned(),
                    weight,
                    status: TaskStatus::Pending,
                    note: String::new(),
                    source: TaskSource::Agent,
                    revisions: 0,
                    updated_at: now,
                    applied: vec![call.call_id.clone()],
                });
                loaded.meta.order.push(item.id.clone());
                changed_ids.push(item.id.clone());
            }
        }
    }
    if loaded.tasks.len() > max_tasks(host) {
        return Err(PackageError::new(
            "quota_exceeded",
            format!("at most {} tasks per session", max_tasks(host)),
        ));
    }
    tree::check_parents(&loaded.tasks)?;
    remember(&mut loaded.meta.applied, &call.call_id);
    loaded.meta.started_at.get_or_insert(now);
    loaded.meta.changed_at = Some(now);
    let changed: Vec<&Task> = loaded
        .tasks
        .iter()
        .filter(|t| changed_ids.contains(&t.id))
        .collect();
    tree::save(host, &session_id, &loaded, &changed).await?;
    Ok(summary(&session_id, &loaded, changed_ids.len()))
}

/// Applies status updates atomically: every item is checked before any write.
/// `update_id` is the call id or the event id; a task that already applied it
/// is left unchanged.
pub fn apply_updates(
    loaded: &mut Loaded,
    updates: &[(String, TaskStatus, Option<String>)],
    update_id: &str,
    now: i64,
) -> Result<Vec<String>, PackageError> {
    let live_parents: Vec<&str> = loaded
        .tasks
        .iter()
        .filter(|t| t.status != TaskStatus::Retired)
        .filter_map(|t| t.parent.as_deref())
        .collect();
    let mut seen: Vec<&str> = Vec::new();
    for (id, status, note) in updates {
        if seen.contains(&id.as_str()) {
            return Err(PackageError::invalid(format!("duplicate task {id}")));
        }
        seen.push(id);
        if !loaded.tasks.iter().any(|t| &t.id == id) {
            return Err(PackageError::invalid(format!("unknown task {id}")));
        }
        if live_parents.contains(&id.as_str()) && *status != TaskStatus::Retired {
            return Err(PackageError::invalid(format!(
                "task {id} is a group; its status follows its children, update the leaves"
            )));
        }
        let needs_note = matches!(status, TaskStatus::Blocked | TaskStatus::Retired);
        if needs_note && note.as_deref().is_none_or(|n| n.trim().is_empty()) {
            return Err(PackageError::invalid(format!(
                "task {id} needs a note for status {status:?}"
            )));
        }
    }
    let mut changed = Vec::new();
    for (id, status, note) in updates {
        let Some(task) = loaded.tasks.iter_mut().find(|t| &t.id == id) else {
            continue;
        };
        if task.applied.iter().any(|a| a == update_id) || (task.status == *status && note.is_none())
        {
            continue;
        }
        task.status = *status;
        if let Some(note) = note {
            task.note = note.chars().take(500).collect();
        }
        task.revisions += 1;
        task.updated_at = now;
        remember(&mut task.applied, update_id);
        changed.push(id.clone());
    }
    Ok(changed)
}

/// `progress-update`: set the status of one or more leaf tasks.
pub async fn update<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    let input: UpdateInput = parse(&call.input)?;
    let session_id = own_session(call, input.session_id.as_deref())?;
    host.session_get(&session_id).await?;
    if input.updates.is_empty() {
        return Err(PackageError::invalid("updates must not be empty"));
    }
    let mut loaded = tree::load(host, &session_id).await?;
    let items: Vec<_> = input
        .updates
        .into_iter()
        .map(|u| (u.id, u.status, u.note))
        .collect();
    let now = host.now_ms();
    let changed_ids = apply_updates(&mut loaded, &items, &call.call_id, now)?;
    if changed_ids.is_empty() {
        return Ok(summary(&session_id, &loaded, 0));
    }
    remember(&mut loaded.meta.applied, &call.call_id);
    loaded.meta.changed_at = Some(now);
    let changed: Vec<&Task> = loaded
        .tasks
        .iter()
        .filter(|t| changed_ids.contains(&t.id))
        .collect();
    tree::save(host, &session_id, &loaded, &changed).await?;
    Ok(summary(&session_id, &loaded, changed_ids.len()))
}

/// `progress-read`: the tree of the calling session, or of another session the
/// caller can open.
pub async fn read<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    let input: ReadInput = parse(&call.input)?;
    let session_id = input
        .session_id
        .or_else(|| call.session_id.clone())
        .ok_or_else(|| PackageError::invalid("sessionId is required outside a session"))?;
    tree::check_session_id(&session_id)?;
    host.session_get(&session_id).await?;
    let loaded = tree::load(host, &session_id).await?;
    Ok(summary(&session_id, &loaded, 0))
}
