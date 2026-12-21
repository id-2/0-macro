//! Unit tests for server-side `rox.agent-traces`.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::{Value, json};

use super::host::{Host, JournalEntry, SessionSnapshot, Stored};
use super::{AgentTraces, EventDelivery, PackageError, REDACTED, ToolCall};

struct FakeHost {
    now: i64,
    aborted: bool,
    network_granted: bool,
    settings: BTreeMap<String, Value>,
    storage: Mutex<BTreeMap<String, Stored>>,
    sessions: BTreeMap<String, SessionSnapshot>,
    journals: BTreeMap<String, Vec<JournalEntry>>,
    otlp_posts: Mutex<Vec<(String, Value)>>,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            now: 35_000,
            aborted: false,
            network_granted: false,
            settings: BTreeMap::new(),
            storage: Mutex::new(BTreeMap::new()),
            sessions: BTreeMap::new(),
            journals: BTreeMap::new(),
            otlp_posts: Mutex::new(Vec::new()),
        }
    }
}

impl Host for FakeHost {
    fn now_ms(&self) -> i64 {
        self.now
    }
    fn aborted(&self) -> bool {
        self.aborted
    }
    fn setting(&self, key: &str) -> Option<Value> {
        self.settings.get(key).cloned()
    }
    fn has_network_connect(&self) -> bool {
        self.network_granted
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self.storage.lock().unwrap().get(key).cloned())
    }
    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        _if_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let mut map = self.storage.lock().unwrap();
        let next = map.get(key).map(|s| s.revision).unwrap_or(0) + 1;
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
        Ok(self
            .storage
            .lock()
            .unwrap()
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit as usize)
            .cloned()
            .collect())
    }
    async fn session_get(&self, session_id: &str) -> Result<SessionSnapshot, PackageError> {
        self.sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "session not accessible"))
    }
    async fn session_journal(&self, session_id: &str) -> Result<Vec<JournalEntry>, PackageError> {
        Ok(self.journals.get(session_id).cloned().unwrap_or_default())
    }
    async fn post_otlp(&self, endpoint: &str, payload: Value) -> Result<(), PackageError> {
        self.otlp_posts
            .lock()
            .unwrap()
            .push((endpoint.to_owned(), payload));
        Ok(())
    }
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut future = pin!(future);
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fake host futures resolve immediately"),
    }
}

fn overlapping_entries() -> Vec<JournalEntry> {
    let entry = |id: &str, at_ms: i64, kind: &str, call: &str, name: &str, text: Option<&str>| {
        JournalEntry {
            entry_id: id.to_owned(),
            at_ms,
            turn: 1,
            kind: kind.to_owned(),
            tool_call_id: Some(call.to_owned()),
            parent_tool_call_id: None,
            tool_name: Some(name.to_owned()),
            status: None,
            text: text.map(str::to_owned),
            error: None,
            exit_code: Some(0),
            background: false,
        }
    };
    vec![
        entry("e1", 0, "tool_call", "A", "shell", Some("echo ok")),
        entry(
            "e2",
            2_000,
            "tool_call",
            "B",
            "shell",
            Some("TOKEN=rox_test_secret_123 cargo test"),
        ),
        entry(
            "e3",
            5_000,
            "tool_call",
            "C",
            "read_file",
            Some("src/lib.rs"),
        ),
        entry("e4", 10_000, "tool_result", "A", "shell", None),
        entry("e5", 12_000, "tool_result", "C", "read_file", None),
        entry(
            "e6",
            30_000,
            "tool_result",
            "B",
            "shell",
            Some("echo rox_test_secret_123"),
        ),
    ]
}

#[test]
fn finds_slowest_overlapping_call_unions_phase_and_scrubs_secrets() {
    let mut host = FakeHost::new();
    host.sessions.insert(
        "s1".to_owned(),
        SessionSnapshot {
            id: "s1".to_owned(),
            title: "Trace session".to_owned(),
            status: "completed".to_owned(),
        },
    );
    host.journals.insert("s1".to_owned(), overlapping_entries());
    host.network_granted = true;
    host.settings.insert("auto-export".to_owned(), json!(true));
    host.settings
        .insert("export-includes-arguments".to_owned(), json!(true));
    host.settings.insert(
        "otlp-endpoint".to_owned(),
        json!("https://collector.opentelemetry.local/v1/traces"),
    );

    let out = block_on(AgentTraces::call_tool(
        &host,
        ToolCall {
            contribution_id: "agent-traces".to_owned(),
            call_id: "call-1".to_owned(),
            input: json!({ "operation": "show", "sessionId": "s1", "turnIndex": 1 }),
        },
    ))
    .unwrap();

    assert_eq!(out["slowest"]["spanId"], "B");
    assert_eq!(out["slowest"]["durationMs"], 28_000);
    // Tools phase is union of [0,10], [2,30], [5,12] = 30s (no double count).
    assert_eq!(out["summary"]["phases"]["tools"], 30_000);
    let rendered = out.to_string();
    assert!(!rendered.contains("rox_test_secret_123"));
    assert!(rendered.contains(REDACTED));

    // Auto-export posts scrubbed OTLP JSON once; duplicate eventId is ignored.
    let ev = EventDelivery {
        event_id: "ev-turn-1".to_owned(),
        name: "session.turn-finished".to_owned(),
        payload: json!({ "sessionId": "s1" }),
    };
    assert!(block_on(AgentTraces::on_event(&host, ev.clone())).unwrap());
    assert!(!block_on(AgentTraces::on_event(&host, ev)).unwrap());
    let posts = host.otlp_posts.lock().unwrap();
    assert_eq!(posts.len(), 1);
    let otlp_text = posts[0].1.to_string();
    assert!(!otlp_text.contains("rox_test_secret_123"));
    assert!(otlp_text.contains(REDACTED));
}

#[test]
fn aborted_activation_and_delete_data_behave_cleanly() {
    let mut host = FakeHost::new();
    host.aborted = true;
    let err = block_on(AgentTraces::on_event(
        &host,
        EventDelivery {
            event_id: "ev-2".to_owned(),
            name: "session.turn-finished".to_owned(),
            payload: json!({ "sessionId": "s1" }),
        },
    ))
    .unwrap_err();
    assert_eq!(err.code, "deactivated");
    assert!(host.otlp_posts.lock().unwrap().is_empty());

    host.aborted = false;
    block_on(host.storage_set("cache/s1", json!({ "turns": 1 }), None)).unwrap();
    let deleted = block_on(AgentTraces::delete_data(&host)).unwrap();
    assert_eq!(deleted, 1);
    assert!(block_on(host.storage_get("cache/s1")).unwrap().is_none());
}
