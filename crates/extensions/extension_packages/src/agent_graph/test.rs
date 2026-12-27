//! Unit tests for server-side `rox.agent-graph`.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::{Value, json};

use super::host::{Host, SessionSnapshot, Stored, TaskSnapshot};
use super::reducer::load_snapshot;
use super::{AgentGraph, EventDelivery, NodeStatus, PackageError};

struct FakeHost {
    aborted: bool,
    storage: Mutex<BTreeMap<String, Stored>>,
    sessions: BTreeMap<String, SessionSnapshot>,
    tasks: BTreeMap<String, TaskSnapshot>,
    sessions_read_granted: bool,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            aborted: false,
            storage: Mutex::new(BTreeMap::new()),
            sessions: BTreeMap::new(),
            tasks: BTreeMap::new(),
            sessions_read_granted: true,
        }
    }
}

impl Host for FakeHost {
    fn aborted(&self) -> bool {
        self.aborted
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self.storage.lock().unwrap().get(key).cloned())
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let mut map = self.storage.lock().unwrap();
        let current_rev = map.get(key).map(|s| s.revision).unwrap_or(0);
        if let Some(expected) = if_revision
            && expected != current_rev
        {
            return Err(PackageError::new("invalid_input", "revision mismatch"));
        }
        let next = current_rev + 1;
        map.insert(
            key.to_owned(),
            Stored {
                value,
                revision: next,
            },
        );
        Ok(next)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.storage.lock().unwrap().remove(key);
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: u32) -> Result<Vec<String>, PackageError> {
        let map = self.storage.lock().unwrap();
        Ok(map
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit as usize)
            .cloned()
            .collect())
    }

    async fn session_get(&self, session_id: &str) -> Result<SessionSnapshot, PackageError> {
        if !self.sessions_read_granted {
            return Err(PackageError::new("permission_denied", "sessions.read"));
        }
        self.sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "hidden session"))
    }

    async fn task_get(&self, task_id: &str) -> Result<TaskSnapshot, PackageError> {
        self.tasks
            .get(task_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "hidden task"))
    }
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut future = pin!(future);
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(val) => val,
        Poll::Pending => panic!("fake host futures resolve immediately"),
    }
}

#[test]
fn links_task_and_session_idempotently_and_hides_inaccessible_branch() {
    let mut host = FakeHost::new();
    host.tasks.insert(
        "T1".to_owned(),
        TaskSnapshot {
            id: "T1".to_owned(),
            title: "Ship Chain 1".to_owned(),
            status: "running".to_owned(),
        },
    );
    host.sessions.insert(
        "S1".to_owned(),
        SessionSnapshot {
            id: "S1".to_owned(),
            title: "Agent run S1".to_owned(),
            status: "running".to_owned(),
            task_id: Some("T1".to_owned()),
            parent_session_id: None,
        },
    );

    let linked = EventDelivery {
        event_id: "ev-1".to_owned(),
        name: "task.linked".to_owned(),
        occurred_at: "2026-12-11T00:00:00Z".to_owned(),
        payload: json!({ "taskId": "T1", "sessionId": "S1" }),
    };
    assert!(block_on(AgentGraph::on_event(&host, linked.clone())).unwrap());
    // Duplicate delivery is a no-op.
    assert!(!block_on(AgentGraph::on_event(&host, linked)).unwrap());

    // Hidden delegated session H1 is absent from host.sessions -> dropped silently.
    let hidden = EventDelivery {
        event_id: "ev-hidden".to_owned(),
        name: "session.opened".to_owned(),
        occurred_at: "2026-12-11T00:01:00Z".to_owned(),
        payload: json!({ "sessionId": "H1", "parentSessionId": "S1" }),
    };
    assert!(!block_on(AgentGraph::on_event(&host, hidden)).unwrap());

    let closed = EventDelivery {
        event_id: "ev-2".to_owned(),
        name: "session.closed".to_owned(),
        occurred_at: "2026-12-11T00:02:00Z".to_owned(),
        payload: json!({ "sessionId": "S1", "status": "done" }),
    };
    assert!(block_on(AgentGraph::on_event(&host, closed)).unwrap());

    let snap = block_on(load_snapshot(&host)).unwrap();
    assert_eq!(snap.nodes.len(), 2);
    assert_eq!(snap.edges.len(), 1);
    assert_eq!(snap.edges[0].from, "T1");
    assert_eq!(snap.edges[0].to, "S1");
    assert!(snap.nodes.iter().all(|n| n.id != "H1"));
    assert_eq!(
        snap.nodes.iter().find(|n| n.id == "S1").unwrap().status,
        NodeStatus::Done
    );
}

#[test]
fn revoked_permission_refuses_event_and_delete_data_clears_storage() {
    let mut host = FakeHost::new();
    host.sessions_read_granted = false;
    let ev = EventDelivery {
        event_id: "ev-1".to_owned(),
        name: "session.opened".to_owned(),
        occurred_at: "2026-12-11T00:00:00Z".to_owned(),
        payload: json!({ "sessionId": "S1" }),
    };
    let err = block_on(AgentGraph::on_event(&host, ev)).unwrap_err();
    assert_eq!(err.code, "permission_denied");

    block_on(host.storage_set("prefs/view", json!({ "colorBy": "status" }), None)).unwrap();
    let removed = block_on(AgentGraph::delete_data(&host)).unwrap();
    assert_eq!(removed, 1);
    assert!(block_on(host.storage_get("prefs/view")).unwrap().is_none());
}

#[test]
fn preserves_real_title_over_placeholder_and_links_parent_session_edges() {
    let mut host = FakeHost::new();
    host.sessions.insert(
        "parent".to_owned(),
        SessionSnapshot {
            id: "parent".to_owned(),
            title: "Plan".to_owned(),
            status: "running".to_owned(),
            task_id: None,
            parent_session_id: None,
        },
    );
    host.sessions.insert(
        "child".to_owned(),
        SessionSnapshot {
            id: "child".to_owned(),
            title: "Subtask".to_owned(),
            status: "running".to_owned(),
            task_id: None,
            parent_session_id: Some("parent".to_owned()),
        },
    );
    let open_parent = EventDelivery {
        event_id: "ev-p".to_owned(),
        name: "session.opened".to_owned(),
        occurred_at: "2026-12-11T00:00:00Z".to_owned(),
        payload: json!({ "sessionId": "parent" }),
    };
    let open_child = EventDelivery {
        event_id: "ev-c".to_owned(),
        name: "session.opened".to_owned(),
        occurred_at: "2026-12-11T00:00:01Z".to_owned(),
        payload: json!({ "sessionId": "child" }),
    };
    assert!(block_on(AgentGraph::on_event(&host, open_parent)).unwrap());
    assert!(block_on(AgentGraph::on_event(&host, open_child)).unwrap());

    // A later generic placeholder title must not overwrite the shorter real title.
    host.sessions.get_mut("parent").unwrap().title = "Agent Session".to_owned();
    let turn = EventDelivery {
        event_id: "ev-p-turn".to_owned(),
        name: "session.turn-finished".to_owned(),
        occurred_at: "2026-12-11T00:00:02Z".to_owned(),
        payload: json!({ "sessionId": "parent" }),
    };
    assert!(block_on(AgentGraph::on_event(&host, turn)).unwrap());

    let snap = block_on(load_snapshot(&host)).unwrap();
    assert_eq!(snap.edges.len(), 1);
    assert_eq!(snap.edges[0].from, "parent");
    assert_eq!(snap.edges[0].to, "child");
    assert_eq!(
        snap.nodes.iter().find(|n| n.id == "parent").unwrap().label,
        "Plan"
    );
}
