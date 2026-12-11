//! Server event handler `onSessionChange`: mirrors the session's ACP plan
//! (`session/update` with `sessionUpdate: "plan"`, read through `sessions.plan`)
//! into tasks `plan-1` .. `plan-n` of the tree. Delivery is at least once; the
//! event id is the update id, so a redelivery changes nothing.

use super::tree::{self, Task, TaskSource, TaskStatus, remember};
use super::{EventDelivery, Host, PackageError, tools};

fn acp_status(status: &str) -> TaskStatus {
    match status {
        "completed" => TaskStatus::Done,
        "in_progress" => TaskStatus::Active,
        _ => TaskStatus::Pending,
    }
}

/// Handles one delivery. Unknown event names are ignored.
pub async fn on_event<H: Host>(host: &H, event: &EventDelivery) -> Result<(), PackageError> {
    if event.name != "session.plan-updated" {
        return Ok(());
    }
    let session_id = event
        .payload
        .get("sessionId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| PackageError::invalid("payload without sessionId"))?;
    tree::check_session_id(session_id)?;
    host.session_get(session_id).await?;
    let mut loaded = tree::load(host, session_id).await?;
    if loaded.meta.applied.iter().any(|id| id == &event.event_id) {
        return Ok(());
    }
    let plan = host.session_plan(session_id).await?;
    let now = host.now_ms();
    let mut new_ids = Vec::new();
    let mut updates = Vec::new();
    for (index, entry) in plan.entries.iter().enumerate().take(200) {
        let id = format!("plan-{}", index + 1);
        let title: String = entry.title.chars().take(200).collect();
        match loaded.tasks.iter_mut().find(|t| t.id == id) {
            Some(task) => {
                if task.title != title {
                    task.title = title;
                    task.updated_at = now;
                    new_ids.push(id.clone());
                }
                updates.push((id, acp_status(&entry.status), None));
            }
            None => {
                loaded.tasks.push(Task {
                    id: id.clone(),
                    parent: None,
                    title,
                    weight: 1,
                    status: acp_status(&entry.status),
                    note: String::new(),
                    source: TaskSource::Plan,
                    revisions: 0,
                    updated_at: now,
                    applied: vec![event.event_id.clone()],
                });
                loaded.meta.order.push(id.clone());
                new_ids.push(id);
            }
        }
    }
    // Entries the plan no longer has are retired, not deleted.
    let keep = plan.entries.len().min(200);
    for task in loaded.tasks.iter().filter(|t| t.source == TaskSource::Plan) {
        let n: usize = task.id.trim_start_matches("plan-").parse().unwrap_or(0);
        if n > keep && task.status != TaskStatus::Retired {
            updates.push((
                task.id.clone(),
                TaskStatus::Retired,
                Some("removed from the agent plan".to_owned()),
            ));
        }
    }
    let mut changed = tools::apply_updates(&mut loaded, &updates, &event.event_id, now)?;
    changed.extend(new_ids);
    remember(&mut loaded.meta.applied, &event.event_id);
    if !changed.is_empty() {
        loaded.meta.started_at.get_or_insert(now);
        loaded.meta.changed_at = Some(now);
    }
    let changed_tasks: Vec<&Task> = loaded
        .tasks
        .iter()
        .filter(|t| changed.contains(&t.id))
        .collect();
    tree::save(host, session_id, &loaded, &changed_tasks).await
}
