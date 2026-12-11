//! Server module of `rox.conversation-groups` (B08, release 0.1.1).
//!
//! Persists per-profile manual conversation order, custom groups, collapsed sections,
//! prunes deleted sessions on `session.closed`, and runs per-item permission-checked
//! bulk actions returning partial results (`done`, `refused`, `unchanged`).
//!
//! Inspired by yusuf8834/bb-sidebar (MIT). Notice: `extensions/rox.conversation-groups/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const PACKAGE_ID: &str = "rox.conversation-groups";
pub const VERSION: &str = "0.1.1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGroup {
    pub id: String,
    pub title: String,
    pub member_ids: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileGroupsState {
    pub manual_order: Vec<String>,
    pub custom_groups: Vec<CustomGroup>,
    pub collapsed_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationAccessItem {
    pub id: String,
    pub editable: bool,
    pub archived: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkOutcomeReport {
    pub done: Vec<String>,
    pub refused: Vec<String>,
    pub unchanged: Vec<String>,
}

#[derive(Default)]
pub struct MemoryGroupStore {
    pub entries: BTreeMap<String, Value>,
}

pub struct ConversationGroups;

impl ConversationGroups {
    pub const HANDLERS: &'static [&'static str] = &["onSessionClosed", "migrateToV1"];

    pub fn key(profile_id: &str) -> String {
        format!("groups-state/{profile_id}")
    }

    pub fn load_state(store: &MemoryGroupStore, profile_id: &str) -> ProfileGroupsState {
        store
            .entries
            .get(&Self::key(profile_id))
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    pub fn save_state(store: &mut MemoryGroupStore, profile_id: &str, state: &ProfileGroupsState) {
        let val = serde_json::to_value(state).expect("serializable state");
        store.entries.insert(Self::key(profile_id), val);
    }

    pub fn reorder(
        store: &mut MemoryGroupStore,
        profile_id: &str,
        all_ids: &[String],
        drag_id: &str,
        before_id: Option<&str>,
    ) -> ProfileGroupsState {
        let mut state = Self::load_state(store, profile_id);
        let all_set: BTreeSet<&str> = all_ids.iter().map(String::as_str).collect();
        let mut merged: Vec<String> = state
            .manual_order
            .into_iter()
            .filter(|id| all_set.contains(id.as_str()))
            .collect();
        for id in all_ids {
            if !merged.contains(id) {
                merged.push(id.clone());
            }
        }
        merged.retain(|id| id != drag_id);
        match before_id.and_then(|target| merged.iter().position(|id| id == target)) {
            Some(pos) => merged.insert(pos, drag_id.to_owned()),
            None => merged.push(drag_id.to_owned()),
        }
        state.manual_order = merged;
        Self::save_state(store, profile_id, &state);
        state
    }

    pub fn on_session_closed(
        store: &mut MemoryGroupStore,
        profile_id: &str,
        deleted_session_id: &str,
    ) -> ProfileGroupsState {
        let mut state = Self::load_state(store, profile_id);
        state.manual_order.retain(|id| id != deleted_session_id);
        for g in &mut state.custom_groups {
            g.member_ids.retain(|id| id != deleted_session_id);
        }
        Self::save_state(store, profile_id, &state);
        state
    }

    pub fn bulk_archive(
        items: &[ConversationAccessItem],
        has_sessions_write: bool,
    ) -> BulkOutcomeReport {
        let mut report = BulkOutcomeReport {
            done: Vec::new(),
            refused: Vec::new(),
            unchanged: Vec::new(),
        };
        for item in items {
            if !has_sessions_write || !item.editable {
                report.refused.push(item.id.clone());
            } else if item.archived {
                report.unchanged.push(item.id.clone());
            } else {
                report.done.push(item.id.clone());
            }
        }
        report
    }

    pub fn migrate_to_v1(store: &mut MemoryGroupStore) -> usize {
        let count = store
            .entries
            .keys()
            .filter(|k| k.starts_with("groups-state/"))
            .count();
        store.entries.insert(
            "meta/data_version".to_owned(),
            json!({ "version": 1, "profiles": count }),
        );
        count
    }
}
