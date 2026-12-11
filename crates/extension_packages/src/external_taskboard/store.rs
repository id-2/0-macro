//! Per-project cache with mandatory `account_fingerprint` on every row.
//! Switching to a different fingerprint atomically deletes ALL rows of the old
//! fingerprint BEFORE storing any new rows.

use super::model::{ProjectBinding, SyncState, SyncStatus, TrackerKind, WorkItem};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
struct Inner {
    bindings: BTreeMap<String, ProjectBinding>,
    items: BTreeMap<String, Vec<WorkItem>>,
    sync_states: BTreeMap<String, SyncState>,
}

#[derive(Default)]
pub struct TaskboardStore {
    inner: Mutex<Inner>,
}

impl TaskboardStore {
    pub fn set_binding(&self, binding: ProjectBinding) {
        self.inner
            .lock()
            .unwrap()
            .bindings
            .insert(binding.project_id.clone(), binding);
    }

    pub fn get_binding(&self, project_id: &str) -> Option<ProjectBinding> {
        self.inner.lock().unwrap().bindings.get(project_id).cloned()
    }

    /// Replaces cached items for `project_id`. If the stored items belong to a
    /// different `account_fingerprint`, all old-fingerprint rows are purged
    /// atomically before inserting the new items.
    pub fn replace_project_items(
        &self,
        project_id: &str,
        account_fingerprint: &str,
        new_items: Vec<WorkItem>,
    ) {
        let mut inner = self.inner.lock().unwrap();
        // Explicitly purge any rows belonging to a different account fingerprint first.
        if let Some(existing) = inner.items.get_mut(project_id) {
            existing.retain(|row| row.account_fingerprint == account_fingerprint);
        }
        inner.items.insert(project_id.to_owned(), new_items);
    }

    /// Explicitly purges cached rows for `project_id` whose fingerprint differs
    /// from `new_fingerprint` (used immediately when the user switches accounts,
    /// BEFORE showing any rows of the new account).
    pub fn purge_previous_account(&self, project_id: &str, new_fingerprint: &str) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let Some(rows) = inner.items.get_mut(project_id) else {
            return 0;
        };
        let before = rows.len();
        rows.retain(|r| r.account_fingerprint == new_fingerprint);
        before - rows.len()
    }

    pub fn list_items(&self, project_id: &str) -> Vec<WorkItem> {
        self.inner
            .lock()
            .unwrap()
            .items
            .get(project_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn count_items(&self, project_id: &str) -> usize {
        self.inner
            .lock()
            .unwrap()
            .items
            .get(project_id)
            .map_or(0, Vec::len)
    }

    pub fn set_sync_state(&self, state: SyncState) {
        self.inner
            .lock()
            .unwrap()
            .sync_states
            .insert(state.project_id.clone(), state);
    }

    pub fn get_sync_state(&self, project_id: &str) -> Option<SyncState> {
        self.inner
            .lock()
            .unwrap()
            .sync_states
            .get(project_id)
            .cloned()
    }

    pub fn mark_stale_on_error(&self, project_id: &str, source: TrackerKind, error_code: &str) {
        let mut inner = self.inner.lock().unwrap();
        let count = inner.items.get(project_id).map_or(0, Vec::len);
        let entry = inner
            .sync_states
            .entry(project_id.to_owned())
            .or_insert_with(|| SyncState {
                project_id: project_id.to_owned(),
                source,
                status: SyncStatus::Error,
                cursor: None,
                pages_done: 0,
                items_loaded: count,
                last_synced_at_ms: None,
                last_error_code: None,
                account_fingerprint: String::new(),
            });
        entry.status = if count > 0 {
            SyncStatus::Stale
        } else {
            SyncStatus::Error
        };
        entry.last_error_code = Some(error_code.to_owned());
    }

    pub fn clear_all(&self) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let total = inner.bindings.len() + inner.items.len() + inner.sync_states.len();
        inner.bindings.clear();
        inner.items.clear();
        inner.sync_states.clear();
        total
    }
}
