//! Unit tests for server-side `rox.agent-session-inspector` (dossier D13).

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::json;

use super::host::{Host, RawEvent, SessionSnapshot};
use super::{AgentSessionInspector, HIDDEN, PackageError, ToolCall};

struct FakeHost {
    aborted: bool,
    accessible_sessions: BTreeMap<String, SessionSnapshot>,
    events_by_session: BTreeMap<String, Vec<RawEvent>>,
    storage_keys: Mutex<Vec<String>>,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            aborted: false,
            accessible_sessions: BTreeMap::new(),
            events_by_session: BTreeMap::new(),
            storage_keys: Mutex::new(vec!["prefs/inspector".to_owned()]),
        }
    }
}

impl Host for FakeHost {
    fn aborted(&self) -> bool {
        self.aborted
    }
    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.storage_keys.lock().unwrap().retain(|k| k != key);
        Ok(())
    }
    async fn storage_list(&self, prefix: &str, limit: u32) -> Result<Vec<String>, PackageError> {
        Ok(self
            .storage_keys
            .lock()
            .unwrap()
            .iter()
            .filter(|k| k.starts_with(prefix))
            .take(limit as usize)
            .cloned()
            .collect())
    }
    async fn session_get(&self, session_id: &str) -> Result<SessionSnapshot, PackageError> {
        self.accessible_sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("forbidden", "foreign session"))
    }
    async fn session_events(&self, session_id: &str) -> Result<Vec<RawEvent>, PackageError> {
        Ok(self
            .events_by_session
            .get(session_id)
            .cloned()
            .unwrap_or_default())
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

fn fixture_three_turns() -> Vec<RawEvent> {
    vec![
        RawEvent {
            event_id: "ev-1".to_owned(),
            turn: 1,
            step: 1,
            event_type: "model_response".to_owned(),
            at: "2026-12-11T00:00:01Z".to_owned(),
            tool_name: None,
            status: Some("ok".to_owned()),
            summary: Some("Planning".to_owned()),
            error: None,
            duration_ms: Some(300),
            model_time_ms: Some(300),
            tool_time_ms: None,
            first_token_ms: Some(120),
            input_tokens: Some(1000),
            output_tokens: Some(200),
            cached_tokens: Some(500),
            extra: None,
        },
        RawEvent {
            event_id: "ev-2".to_owned(),
            turn: 2,
            step: 2,
            event_type: "tool_call".to_owned(),
            at: "2026-12-11T00:00:05Z".to_owned(),
            tool_name: Some("http_fetch".to_owned()),
            status: Some("failed".to_owned()),
            summary: Some("arg=SECRET-MARKER-123".to_owned()),
            error: Some("500 upstream failure with SECRET-MARKER-123".to_owned()),
            duration_ms: Some(450),
            model_time_ms: Some(100),
            tool_time_ms: Some(450),
            first_token_ms: Some(90),
            input_tokens: Some(800),
            output_tokens: Some(150),
            cached_tokens: Some(200),
            extra: Some(json!({
                "rawInput": { "token": "SECRET-MARKER-123" },
                "headers": { "Authorization": "Bearer SECRET-MARKER-123" }
            })),
        },
        RawEvent {
            event_id: "ev-3".to_owned(),
            turn: 3,
            step: 1,
            event_type: "model_response".to_owned(),
            at: "2026-12-11T00:00:10Z".to_owned(),
            tool_name: None,
            status: Some("ok".to_owned()),
            summary: Some("Recovered".to_owned()),
            error: None,
            duration_ms: Some(200),
            model_time_ms: Some(200),
            tool_time_ms: None,
            first_token_ms: Some(80),
            input_tokens: Some(600),
            output_tokens: Some(100),
            cached_tokens: Some(300),
            extra: None,
        },
    ]
}

#[test]
fn locates_turn_2_failure_scrubs_secret_marker_and_blocks_foreign_session() {
    let mut host = FakeHost::new();
    host.accessible_sessions.insert(
        "s-own".to_owned(),
        SessionSnapshot {
            id: "s-own".to_owned(),
            title: "My session".to_owned(),
            status: "completed".to_owned(),
        },
    );
    host.events_by_session
        .insert("s-own".to_owned(), fixture_three_turns());
    host.events_by_session
        .insert("s-foreign".to_owned(), fixture_three_turns());

    let res = block_on(AgentSessionInspector::call_tool(
        &host,
        ToolCall {
            contribution_id: "inspect-session".to_owned(),
            call_id: "c1".to_owned(),
            input: json!({ "sessionId": "s-own", "typeFilter": "tool" }),
        },
    ))
    .unwrap();

    assert_eq!(res["firstFailure"]["turn"], 2);
    assert_eq!(res["firstFailure"]["step"], 2);
    assert_eq!(res["statistics"].as_array().unwrap().len(), 3);
    let text = res.to_string();
    assert!(!text.contains("SECRET-MARKER-123"));
    assert!(text.contains(HIDDEN));

    // Export bytes also hide SECRET-MARKER-123.
    let export = block_on(AgentSessionInspector::export_json(&host, "s-own")).unwrap();
    assert!(!export.contains("SECRET-MARKER-123"));
    assert!(export.contains(HIDDEN));

    // Foreign session returns forbidden before reading any events.
    let err = block_on(AgentSessionInspector::call_tool(
        &host,
        ToolCall {
            contribution_id: "inspect-session".to_owned(),
            call_id: "c2".to_owned(),
            input: json!({ "sessionId": "s-foreign" }),
        },
    ))
    .unwrap_err();
    assert_eq!(err.code, "forbidden");

    // Delete-data removes only prefs/* keys.
    assert_eq!(
        block_on(AgentSessionInspector::delete_data(&host)).unwrap(),
        1
    );
    assert!(host.storage_keys.lock().unwrap().is_empty());
}
