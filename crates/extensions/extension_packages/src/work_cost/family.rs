//! Cycle-safe session family closure with deduplication (MIT-adapted from
//! `kalindudc/burn` `extensions/bb/family.ts`, Copyright (c) 2026 Kalindu De Costa).
//! A shared child session referenced by multiple parents is returned EXACTLY ONCE.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEdge {
    pub parent_id: String,
    pub child_id: String,
}

/// BFS closure starting at `root_session_id`. Deduplicates shared children and
/// terminates safely even when edges contain cycles.
pub fn collect_family(root_session_id: &str, edges: &[SessionEdge]) -> Vec<String> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    let mut queue: VecDeque<String> = VecDeque::new();

    visited.insert(root_session_id.to_owned());
    order.push(root_session_id.to_owned());
    queue.push_back(root_session_id.to_owned());

    while let Some(current) = queue.pop_front() {
        for edge in edges {
            if edge.parent_id == current && visited.insert(edge.child_id.clone()) {
                order.push(edge.child_id.clone());
                queue.push_back(edge.child_id.clone());
            }
        }
    }
    order
}
