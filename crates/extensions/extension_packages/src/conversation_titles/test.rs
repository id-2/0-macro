//! Unit tests for `rox.ext.conversation-titles` (D20):
//! - Acceptance (§9): topic change updates title via `model.call` + `sessions.rename`;
//!   model receives both prompts + `currentTitle`; Markdown emphasis stripped cleanly.
//! - Negative (manual title preservation): manually renamed OR pinned title is NEVER
//!   overwritten (0 model calls, 0 renames), manual refresh returns `title_pinned`;
//!   oversized input rejected without truncation (`input_too_large`).
//! - Cleanup: `diagnose` + `delete_data` clears extension storage while preserving titles.

use crate::conversation_titles::host::{
    ConversationInfo, Host, ModelFinish, ModelRequest, ModelResponse, Stored, TitleConfig,
    UserPrompt,
};
use crate::conversation_titles::{
    ConversationTitles, EventDelivery, PACKAGE_ID, PackageError, RetitleOutcome, pin_title,
    retitle_conversation, seed_generated_title, title_from_output,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

struct FakeHost {
    caps: BTreeSet<String>,
    config: TitleConfig,
    conversations: Mutex<BTreeMap<String, ConversationInfo>>,
    model_calls: Mutex<Vec<ModelRequest>>,
    renames: Mutex<Vec<(String, String)>>,
    storage: Mutex<BTreeMap<String, Stored>>,
    canned_model_reply: Mutex<String>,
}

impl FakeHost {
    fn fixture() -> Self {
        let mut conversations = BTreeMap::new();
        conversations.insert(
            "C".to_owned(),
            ConversationInfo {
                session_id: "C".to_owned(),
                title: "Trip Plan".to_owned(),
                title_is_generated: true,
                is_classic_chat: true,
                user_prompts: vec![
                    UserPrompt {
                        seq: 1,
                        text: "plan a trip to Rome".to_owned(),
                    },
                    UserPrompt {
                        seq: 2,
                        text: "explain this Rust lifetime error".to_owned(),
                    },
                ],
            },
        );
        conversations.insert(
            "D".to_owned(),
            ConversationInfo {
                session_id: "D".to_owned(),
                title: "My notes".to_owned(),
                title_is_generated: false,
                is_classic_chat: true,
                user_prompts: vec![
                    UserPrompt {
                        seq: 1,
                        text: "draft notes".to_owned(),
                    },
                    UserPrompt {
                        seq: 2,
                        text: "now explain PostgreSQL MVCC".to_owned(),
                    },
                ],
            },
        );
        Self {
            caps: BTreeSet::from([
                "sessions.read".to_owned(),
                "sessions.write".to_owned(),
                "model.call".to_owned(),
            ]),
            config: TitleConfig::default(),
            conversations: Mutex::new(conversations),
            model_calls: Mutex::new(Vec::new()),
            renames: Mutex::new(Vec::new()),
            storage: Mutex::new(BTreeMap::new()),
            canned_model_reply: Mutex::new(
                "**Rust Lifetime Errors**\nExplanation ignored".to_owned(),
            ),
        }
    }
}

impl Host for FakeHost {
    fn has_capability(&self, capability: &str) -> bool {
        self.caps.contains(capability)
    }

    fn config(&self) -> TitleConfig {
        self.config.clone()
    }

    fn now_iso(&self) -> String {
        "2026-12-11T02:00:00Z".to_owned()
    }

    async fn get_conversation(&self, session_id: &str) -> Result<ConversationInfo, PackageError> {
        self.conversations
            .lock()
            .unwrap()
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "not_found", "session not found"))
    }

    async fn list_candidate_sessions(&self, limit: usize) -> Result<Vec<String>, PackageError> {
        Ok(self
            .conversations
            .lock()
            .unwrap()
            .keys()
            .take(limit)
            .cloned()
            .collect())
    }

    async fn model_complete(&self, request: ModelRequest) -> Result<ModelResponse, PackageError> {
        self.model_calls.lock().unwrap().push(request);
        Ok(ModelResponse {
            finish: ModelFinish::Stop,
            text: self.canned_model_reply.lock().unwrap().clone(),
            has_tool_call: false,
        })
    }

    async fn rename_session(&self, session_id: &str, new_title: &str) -> Result<(), PackageError> {
        self.renames
            .lock()
            .unwrap()
            .push((session_id.to_owned(), new_title.to_owned()));
        if let Some(conv) = self.conversations.lock().unwrap().get_mut(session_id) {
            conv.title = new_title.to_owned();
        }
        Ok(())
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
fn acceptance_topic_change_updates_title_via_model_call_and_rename() {
    let host = FakeHost::fixture();
    block_on(seed_generated_title(&host, "C", "Trip Plan")).unwrap();

    let outcome = block_on(ConversationTitles::on_event(
        &host,
        EventDelivery {
            event_id: "evt-1".to_owned(),
            name: "session.turn-finished".to_owned(),
            payload: json!({ "sessionId": "C" }),
        },
    ))
    .unwrap();

    assert_eq!(
        outcome,
        RetitleOutcome::Renamed {
            previous: "Trip Plan".to_owned(),
            title: "Rust Lifetime Errors".to_owned(),
        }
    );
    assert_eq!(
        host.conversations.lock().unwrap().get("C").unwrap().title,
        "Rust Lifetime Errors"
    );
    assert_eq!(
        *host.renames.lock().unwrap(),
        vec![("C".to_owned(), "Rust Lifetime Errors".to_owned())]
    );

    // Verify model received both prompts and currentTitle "Trip Plan".
    let calls = host.model_calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].input.contains("\"currentTitle\":\"Trip Plan\""));
    assert!(calls[0].input.contains("plan a trip to Rome"));
    assert!(calls[0].input.contains("explain this Rust lifetime error"));
    drop(calls);

    // Redelivered eventId is idempotent (0 additional model calls).
    let replay = block_on(ConversationTitles::on_event(
        &host,
        EventDelivery {
            event_id: "evt-1".to_owned(),
            name: "session.turn-finished".to_owned(),
            payload: json!({ "sessionId": "C" }),
        },
    ))
    .unwrap();
    assert_eq!(replay, RetitleOutcome::AlreadyProcessed);
    assert_eq!(host.model_calls.lock().unwrap().len(), 1);
}

#[test]
fn negative_manual_title_preserved_zero_model_calls_and_oversized_rejected() {
    let host = FakeHost::fixture();

    // 1. Core-marked manual title "My notes" on D -> SkippedManual, 0 model calls, 0 renames.
    let outcome = block_on(retitle_conversation(&host, "D", Some("evt-d1"), false)).unwrap();
    assert_eq!(
        outcome,
        RetitleOutcome::SkippedManual {
            title: "My notes".to_owned(),
        }
    );
    assert!(host.model_calls.lock().unwrap().is_empty());
    assert!(host.renames.lock().unwrap().is_empty());
    assert_eq!(
        host.conversations.lock().unwrap().get("D").unwrap().title,
        "My notes"
    );

    // Explicit refresh on manual title returns `title_pinned`.
    let err = block_on(retitle_conversation(&host, "D", None, true))
        .expect_err("explicit refresh on manual title must fail");
    assert_eq!(err.code, "forbidden");
    assert_eq!(err.reason, "title_pinned");
    assert!(host.model_calls.lock().unwrap().is_empty());

    // 2. Out-of-band manual rename on C (lastGeneratedTitle="Trip Plan", live title="Custom Name")
    //    is ALSO detected and preserved with 0 model calls!
    block_on(seed_generated_title(&host, "C", "Trip Plan")).unwrap();
    host.conversations
        .lock()
        .unwrap()
        .get_mut("C")
        .unwrap()
        .title = "Custom Name".to_owned();
    let out_of_band = block_on(retitle_conversation(&host, "C", Some("evt-c2"), false)).unwrap();
    assert_eq!(
        out_of_band,
        RetitleOutcome::SkippedManual {
            title: "Custom Name".to_owned(),
        }
    );
    assert!(host.model_calls.lock().unwrap().is_empty());

    // 3. Explicit pin_title locks a conversation.
    block_on(pin_title(&host, "C")).unwrap();
    let pin_err = block_on(retitle_conversation(&host, "C", None, true)).unwrap_err();
    assert_eq!(pin_err.reason, "title_pinned");

    // 4. Oversized input rejected without truncation.
    let mut big_host = FakeHost::fixture();
    big_host.config.max_input_bytes = 256;
    big_host
        .conversations
        .lock()
        .unwrap()
        .get_mut("C")
        .unwrap()
        .user_prompts
        .push(UserPrompt {
            seq: 3,
            text: "x".repeat(500),
        });
    let big_err = block_on(retitle_conversation(&big_host, "C", None, false)).unwrap_err();
    assert_eq!(big_err.reason, "input_too_large");
    assert!(big_host.model_calls.lock().unwrap().is_empty());
}

#[test]
fn output_parser_strips_outer_emphasis_and_keeps_inner_markers() {
    assert_eq!(
        title_from_output("**Rust Lifetimes**\nExtra line"),
        "Rust Lifetimes"
    );
    assert_eq!(
        title_from_output("*Keep* and *Compare*"),
        "*Keep* and *Compare*"
    );
    assert_eq!(title_from_output("  \n  Clean Title  "), "Clean Title");
}

#[test]
fn cleanup_delete_data_and_diagnose() {
    let mut host = FakeHost::fixture();
    assert_eq!(PACKAGE_ID, "rox.ext.conversation-titles");
    assert!(ConversationTitles::diagnose(&host).is_empty());

    block_on(seed_generated_title(&host, "C", "Trip Plan")).unwrap();
    block_on(ConversationTitles::on_event(
        &host,
        EventDelivery {
            event_id: "evt-clean".to_owned(),
            name: "session.turn-finished".to_owned(),
            payload: json!({ "sessionId": "C" }),
        },
    ))
    .unwrap();
    assert!(!host.storage.lock().unwrap().is_empty());

    let deleted = block_on(ConversationTitles::delete_data(&host)).unwrap();
    assert_eq!(deleted, 2); // title-meta/C + seen/C/evt-clean
    assert!(host.storage.lock().unwrap().is_empty());
    // Existing conversation title remains intact!
    assert_eq!(
        host.conversations.lock().unwrap().get("C").unwrap().title,
        "Rust Lifetime Errors"
    );

    host.caps.remove("model.call");
    let diag = ConversationTitles::diagnose(&host);
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].code, "permission_revoked");
}
