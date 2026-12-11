//! Unit tests for `rox.session-search` (D02):
//! - Acceptance (§9): search in accessible scope & jump to matched message `m7`.
//! - Negative (ACL leak): foreign scope absent in search hits, autocomplete suggestions,
//!   and direct `session-event-read` returns identical `not_found` as nonexistent id.
//! - Cleanup: `diagnose` and `delete_data`.

use crate::session_search::acl::AccessScope;
use crate::session_search::host::{Host, IndexedMessage, IndexedSession, SearchConfig, Stored};
use crate::session_search::{
    PACKAGE_ID, PackageError, SessionSearch, ToolCall, read_event_window, search_sessions,
    suggest_prefixes,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

struct FakeHost {
    caps: BTreeSet<String>,
    config: SearchConfig,
    acl: BTreeMap<String, BTreeSet<String>>,
    sessions: Vec<IndexedSession>,
    storage: Mutex<BTreeMap<String, Stored>>,
}

impl FakeHost {
    fn fixture() -> Self {
        let mut acl = BTreeMap::new();
        acl.insert(
            "user-u".to_owned(),
            BTreeSet::from(["S1".to_owned(), "S2".to_owned()]),
        );
        acl.insert("user-v".to_owned(), BTreeSet::from(["S3".to_owned()]));

        let sessions = vec![
            IndexedSession {
                session_id: "S1".to_owned(),
                title: "DB Pool Debugging".to_owned(),
                project_id: Some("proj-a".to_owned()),
                updated_at: "2026-12-10T10:00:00Z".to_owned(),
                messages: vec![
                    IndexedMessage {
                        message_id: "m6".to_owned(),
                        seq: 6,
                        role: "user".to_owned(),
                        text: "Checking connection leaks".to_owned(),
                        created_at: "2026-12-10T09:58:00Z".to_owned(),
                    },
                    IndexedMessage {
                        message_id: "m7".to_owned(),
                        seq: 7,
                        role: "assistant".to_owned(),
                        text: "Applied pool leak fix in pooler.rs".to_owned(),
                        created_at: "2026-12-10T09:59:00Z".to_owned(),
                    },
                    IndexedMessage {
                        message_id: "m8".to_owned(),
                        seq: 8,
                        role: "user".to_owned(),
                        text: "Confirmed pool metrics dropped".to_owned(),
                        created_at: "2026-12-10T10:00:00Z".to_owned(),
                    },
                ],
            },
            IndexedSession {
                session_id: "S2".to_owned(),
                title: "Current Session".to_owned(),
                project_id: Some("proj-a".to_owned()),
                updated_at: "2026-12-11T00:00:00Z".to_owned(),
                messages: vec![IndexedMessage {
                    message_id: "m1".to_owned(),
                    seq: 1,
                    role: "user".to_owned(),
                    text: "Where did we fix the pool issue?".to_owned(),
                    created_at: "2026-12-11T00:00:00Z".to_owned(),
                }],
            },
            IndexedSession {
                session_id: "S3".to_owned(),
                title: "Foreign Secret Session".to_owned(),
                project_id: Some("proj-a".to_owned()),
                updated_at: "2026-12-11T00:01:00Z".to_owned(),
                messages: vec![IndexedMessage {
                    message_id: "m1".to_owned(),
                    seq: 1,
                    role: "user".to_owned(),
                    text: "pool leak fix poolsecret-foreign-token".to_owned(),
                    created_at: "2026-12-11T00:01:00Z".to_owned(),
                }],
            },
        ];

        Self {
            caps: BTreeSet::from(["sessions.read".to_owned()]),
            config: SearchConfig::default(),
            acl,
            sessions,
            storage: Mutex::new(BTreeMap::new()),
        }
    }
}

impl Host for FakeHost {
    fn has_capability(&self, capability: &str) -> bool {
        self.caps.contains(capability)
    }

    fn config(&self) -> SearchConfig {
        self.config.clone()
    }

    async fn allowed_sessions(
        &self,
        caller_user_id: &str,
    ) -> Result<BTreeSet<String>, PackageError> {
        Ok(self.acl.get(caller_user_id).cloned().unwrap_or_default())
    }

    async fn load_indexed_sessions(
        &self,
        allowlist: &BTreeSet<String>,
    ) -> Result<Vec<IndexedSession>, PackageError> {
        Ok(self
            .sessions
            .iter()
            .filter(|s| allowlist.contains(&s.session_id))
            .cloned()
            .collect())
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self.storage.lock().unwrap().get(key).cloned())
    }

    async fn storage_set(&self, key: &str, value: Value) -> Result<u64, PackageError> {
        let mut map = self.storage.lock().unwrap();
        let rev = map.get(key).map_or(0, |s| s.revision) + 1;
        map.insert(
            key.to_owned(),
            Stored {
                value,
                revision: rev,
            },
        );
        Ok(rev)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.storage.lock().unwrap().remove(key);
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: usize) -> Result<Vec<String>, PackageError> {
        let map = self.storage.lock().unwrap();
        Ok(map
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit)
            .cloned()
            .collect())
    }
}

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = pin!(f);
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(val) => val,
        Poll::Pending => panic!("fake host futures must complete immediately"),
    }
}

#[test]
fn acceptance_search_in_accessible_scope_and_jump_to_m7() {
    let host = FakeHost::fixture();
    let result = block_on(SessionSearch::call_tool(
        &host,
        ToolCall {
            contribution_id: "session-search".to_owned(),
            call_id: "call-1".to_owned(),
            caller_user_id: "user-u".to_owned(),
            session_id: Some("S2".to_owned()),
            project_id: Some("proj-a".to_owned()),
            input: json!({ "query": "pool leak fix" }),
        },
    ))
    .expect("search should succeed");

    let hits = result["hits"].as_array().expect("hits array");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["sessionId"], "S1");
    assert_eq!(hits[0]["messageId"], "m7");
    assert_eq!(hits[0]["goto"]["sessionId"], "S1");
    assert_eq!(hits[0]["goto"]["messageId"], "m7");
    assert_eq!(hits[0]["goto"]["seq"], 7);

    // Jump / read around m7 returns m6..m8
    let read = block_on(read_event_window(
        &host,
        "user-u",
        Some("proj-a"),
        "S1",
        "m7",
        1,
    ))
    .expect("read accessible message");
    assert_eq!(read.focus_message_id, "m7");
    let ids: Vec<&str> = read
        .messages
        .iter()
        .map(|m| m.message_id.as_str())
        .collect();
    assert_eq!(ids, vec!["m6", "m7", "m8"]);
}

#[test]
fn negative_foreign_scope_absent_in_hits_suggestions_and_opaque_on_read() {
    let host = FakeHost::fixture();

    // 1. Search hits from user-u must never include user-v's S3.
    let res = block_on(search_sessions(
        &host,
        "user-u",
        Some("proj-a"),
        None,
        "pool leak fix",
        Some(AccessScope::AllAccessible),
    ))
    .expect("search runs");
    assert!(res.hits.iter().all(|h| h.session_id != "S3"));
    assert_eq!(res.hits.len(), 1);

    // 2. Autocomplete suggestions for "pool" must NOT include "poolsecret-foreign-token" from S3.
    let suggestions = block_on(suggest_prefixes(
        &host,
        "user-u",
        Some("proj-a"),
        "pool",
        20,
    ))
    .expect("suggestions run");
    assert!(
        suggestions
            .iter()
            .any(|s| s.text == "pool" && s.session_id == "S1")
    );
    assert!(
        suggestions
            .iter()
            .all(|s| s.session_id != "S3" && !s.text.contains("foreign")),
        "foreign session leaked into suggestions: {suggestions:?}"
    );

    // 3. Direct read of foreign S3/m1 must return the EXACT same error as nonexistent S999/m1.
    let foreign_err = block_on(read_event_window(
        &host,
        "user-u",
        Some("proj-a"),
        "S3",
        "m1",
        1,
    ))
    .expect_err("foreign read must fail");
    let missing_err = block_on(read_event_window(
        &host,
        "user-u",
        Some("proj-a"),
        "S999",
        "m1",
        1,
    ))
    .expect_err("missing read must fail");
    assert_eq!(foreign_err.code, "not_found");
    assert_eq!(foreign_err, missing_err);
}

#[test]
fn cleanup_delete_data_and_diagnose() {
    let mut host = FakeHost::fixture();
    assert_eq!(PACKAGE_ID, "rox.session-search");
    assert!(SessionSearch::diagnose(&host).is_empty());

    // Populate recent search storage through tool call.
    block_on(SessionSearch::call_tool(
        &host,
        ToolCall {
            contribution_id: "session-search".to_owned(),
            call_id: "call-2".to_owned(),
            caller_user_id: "user-u".to_owned(),
            session_id: Some("S2".to_owned()),
            project_id: Some("proj-a".to_owned()),
            input: json!({ "query": "pool leak fix" }),
        },
    ))
    .unwrap();
    assert_eq!(host.storage.lock().unwrap().len(), 1);

    let removed = block_on(SessionSearch::delete_data(&host)).unwrap();
    assert_eq!(removed, 1);
    assert!(host.storage.lock().unwrap().is_empty());

    // Revoking sessions.read surfaces in diagnose.
    host.caps.remove("sessions.read");
    let diag = SessionSearch::diagnose(&host);
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].code, "permission_revoked");
}
