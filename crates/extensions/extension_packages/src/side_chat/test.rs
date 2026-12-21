//! Unit tests for `rox.side-chat` (D03):
//! - Acceptance (§9): `/side` from C@m4, reply `x` in K, return to C; C untouched, K linked to (C, m4).
//! - Negative: empty conversation -> NO_STARTED_TURN, side branch K -> SIDE_SOURCE, foreign user V -> forbidden; 0 created.
//! - Cleanup: `diagnose` + `delete_data` clears link storage while leaving K and C intact.

use crate::side_chat::host::{
    ConversationMessage, ConversationOrigin, ConversationSnapshot, CreateChildRequest, Host,
    SideChatConfig, Stored,
};
use crate::side_chat::{
    BranchRequest, PACKAGE_ID, PackageError, SideChat, child_backlink, fork_side_conversation,
    increased_fork_title, incremented_title, list_side_links, reply_in_side_branch,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

struct FakeHost {
    caps: BTreeSet<String>,
    config: SideChatConfig,
    conversations: Mutex<BTreeMap<String, ConversationSnapshot>>,
    storage: Mutex<BTreeMap<String, Stored>>,
    created_count: Mutex<usize>,
}

impl FakeHost {
    fn fixture() -> Self {
        let mut convs = BTreeMap::new();
        convs.insert(
            "C".to_owned(),
            ConversationSnapshot {
                session_id: "C".to_owned(),
                owner_user_id: "user-u".to_owned(),
                title: "Architecture Discussion".to_owned(),
                origin: ConversationOrigin::Main,
                updated_at: "2026-12-10T12:00:00Z".to_owned(),
                messages: vec![
                    msg("m1", "user", "Let us review the spec"),
                    msg("m2", "assistant", "Here is the overview"),
                    msg("m3", "user", "What about locking?"),
                    msg("m4", "assistant", "We use optimistic revisions"),
                ],
                queued_inputs: vec!["queued-input-should-not-copy".to_owned()],
            },
        );
        convs.insert(
            "E".to_owned(),
            ConversationSnapshot {
                session_id: "E".to_owned(),
                owner_user_id: "user-u".to_owned(),
                title: "Empty Draft".to_owned(),
                origin: ConversationOrigin::Main,
                updated_at: "2026-12-10T12:05:00Z".to_owned(),
                messages: vec![],
                queued_inputs: vec![],
            },
        );
        Self {
            caps: BTreeSet::from([
                "sessions.read".to_owned(),
                "sessions.start".to_owned(),
                "sessions.write".to_owned(),
            ]),
            config: SideChatConfig::default(),
            conversations: Mutex::new(convs),
            storage: Mutex::new(BTreeMap::new()),
            created_count: Mutex::new(0),
        }
    }
}

fn msg(id: &str, role: &str, text: &str) -> ConversationMessage {
    ConversationMessage {
        message_id: id.to_owned(),
        role: role.to_owned(),
        text: text.to_owned(),
        completed: true,
    }
}

impl Host for FakeHost {
    fn has_capability(&self, capability: &str) -> bool {
        self.caps.contains(capability)
    }

    fn config(&self) -> SideChatConfig {
        self.config.clone()
    }

    fn now_iso(&self) -> String {
        "2026-12-11T01:00:00Z".to_owned()
    }

    async fn get_conversation(
        &self,
        caller_user_id: &str,
        session_id: &str,
    ) -> Result<ConversationSnapshot, PackageError> {
        let map = self.conversations.lock().unwrap();
        let conv = map
            .get(session_id)
            .ok_or_else(|| PackageError::new("not_found", "conversation not found"))?;
        if conv.owner_user_id != caller_user_id {
            return Err(PackageError::new("forbidden", "caller lacks access"));
        }
        Ok(conv.clone())
    }

    async fn list_titles(&self, caller_user_id: &str) -> Result<Vec<String>, PackageError> {
        let map = self.conversations.lock().unwrap();
        Ok(map
            .values()
            .filter(|c| c.owner_user_id == caller_user_id)
            .map(|c| c.title.clone())
            .collect())
    }

    async fn create_side_conversation(
        &self,
        request: CreateChildRequest,
    ) -> Result<ConversationSnapshot, PackageError> {
        let mut count = self.created_count.lock().unwrap();
        *count += 1;
        let child_id = format!("K{}", *count);
        let child = ConversationSnapshot {
            session_id: child_id.clone(),
            owner_user_id: request.owner_user_id,
            title: request.title,
            origin: ConversationOrigin::Side,
            updated_at: self.now_iso(),
            messages: request.inherited_messages,
            queued_inputs: Vec::new(),
        };
        self.conversations
            .lock()
            .unwrap()
            .insert(child_id, child.clone());
        Ok(child)
    }

    async fn append_message(
        &self,
        caller_user_id: &str,
        session_id: &str,
        text: &str,
    ) -> Result<ConversationMessage, PackageError> {
        let mut map = self.conversations.lock().unwrap();
        let conv = map
            .get_mut(session_id)
            .ok_or_else(|| PackageError::new("not_found", "conversation not found"))?;
        if conv.owner_user_id != caller_user_id {
            return Err(PackageError::new("forbidden", "caller lacks write access"));
        }
        let next = ConversationMessage {
            message_id: format!("m{}", conv.messages.len() + 1),
            role: "user".to_owned(),
            text: text.to_owned(),
            completed: true,
        };
        conv.messages.push(next.clone());
        conv.updated_at = "2026-12-11T01:02:00Z".to_owned();
        Ok(next)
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
fn acceptance_branch_reply_return_main_untouched_and_source_linked() {
    let host = FakeHost::fixture();
    let main_before = host.conversations.lock().unwrap().get("C").unwrap().clone();

    let branch = block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-u".to_owned(),
            source_session_id: "C".to_owned(),
            branch_message_id: Some("m4".to_owned()),
            operation_id: "op-1".to_owned(),
        },
    ))
    .expect("/side must succeed");

    assert_eq!(branch.child_session_id, "K1");
    assert_eq!(branch.source_session_id, "C");
    assert_eq!(branch.branch_message_id, "m4");
    assert_eq!(branch.title, "Architecture Discussion (1)");
    assert_eq!(branch.copied_message_count, 4);
    assert!(!branch.replayed);

    // Reply `x` in side branch K1.
    let reply = block_on(reply_in_side_branch(&host, "user-u", "K1", "x"))
        .expect("reply in side branch must succeed");
    assert_eq!(reply.text, "x");

    // Verify K1 has m1..m4 + x, empty inherited queue, and backlink to (C, m4).
    let child = host
        .conversations
        .lock()
        .unwrap()
        .get("K1")
        .unwrap()
        .clone();
    assert_eq!(child.messages.len(), 5);
    assert_eq!(child.messages[4].text, "x");
    assert!(child.queued_inputs.is_empty());

    // Verify main dialog C is completely untouched (exact same messages, ids, updated_at).
    let main_after = host.conversations.lock().unwrap().get("C").unwrap().clone();
    assert_eq!(main_before, main_after);

    // Side list of C shows K1, and K1 links back to (C, m4).
    let links = block_on(list_side_links(&host, "C")).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].child_id, "K1");
    assert_eq!(links[0].branch_message_id, "m4");

    let backlink = block_on(child_backlink(&host, "K1")).unwrap().unwrap();
    assert_eq!(backlink.source_id, "C");
    assert_eq!(backlink.branch_message_id, "m4");

    // Idempotent replay does not create a second conversation.
    let replay = block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-u".to_owned(),
            source_session_id: "C".to_owned(),
            branch_message_id: Some("m4".to_owned()),
            operation_id: "op-1".to_owned(),
        },
    ))
    .unwrap();
    assert!(replay.replayed);
    assert_eq!(replay.child_session_id, "K1");
    assert_eq!(*host.created_count.lock().unwrap(), 1);
}

#[test]
fn negative_empty_side_and_foreign_sources_refused_with_zero_created() {
    let host = FakeHost::fixture();

    // 1. Empty conversation E -> NO_STARTED_TURN.
    let err_empty = block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-u".to_owned(),
            source_session_id: "E".to_owned(),
            branch_message_id: None,
            operation_id: "op-empty".to_owned(),
        },
    ))
    .expect_err("empty must fail");
    assert_eq!(err_empty.code, "invalid_input");
    assert_eq!(err_empty.detail, "NO_STARTED_TURN");

    // 2. Unauthorized user V on C -> forbidden.
    let err_foreign = block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-v".to_owned(),
            source_session_id: "C".to_owned(),
            branch_message_id: Some("m4".to_owned()),
            operation_id: "op-foreign".to_owned(),
        },
    ))
    .expect_err("foreign must fail");
    assert_eq!(err_foreign.code, "forbidden");
    assert_eq!(*host.created_count.lock().unwrap(), 0);

    // 3. Create one valid side K1, then refuse branching from K1 -> SIDE_SOURCE.
    let ok = block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-u".to_owned(),
            source_session_id: "C".to_owned(),
            branch_message_id: Some("m4".to_owned()),
            operation_id: "op-valid".to_owned(),
        },
    ))
    .unwrap();
    assert_eq!(ok.child_session_id, "K1");

    let err_nested = block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-u".to_owned(),
            source_session_id: "K1".to_owned(),
            branch_message_id: None,
            operation_id: "op-nested".to_owned(),
        },
    ))
    .expect_err("nested side must fail");
    assert_eq!(err_nested.code, "invalid_input");
    assert_eq!(err_nested.detail, "SIDE_SOURCE");
    assert_eq!(*host.created_count.lock().unwrap(), 1);
}

#[test]
fn title_numbering_preserves_ascii_and_fullwidth_and_skips_taken() {
    assert_eq!(incremented_title("Spec"), "Spec (1)");
    assert_eq!(incremented_title("Spec (1)"), "Spec (2)");
    assert_eq!(incremented_title("计划（2）"), "计划（3）");
    let taken = BTreeSet::from(["Spec (1)".to_owned(), "Spec (2)".to_owned()]);
    assert_eq!(increased_fork_title("Spec", &taken), "Spec (3)");
}

#[test]
fn cleanup_delete_data_and_diagnose() {
    let mut host = FakeHost::fixture();
    assert_eq!(PACKAGE_ID, "rox.side-chat");
    assert!(SideChat::diagnose(&host).is_empty());

    block_on(fork_side_conversation(
        &host,
        BranchRequest {
            caller_user_id: "user-u".to_owned(),
            source_session_id: "C".to_owned(),
            branch_message_id: Some("m4".to_owned()),
            operation_id: "op-clean".to_owned(),
        },
    ))
    .unwrap();
    assert!(!host.storage.lock().unwrap().is_empty());

    let removed = block_on(SideChat::delete_data(&host)).unwrap();
    assert_eq!(removed, 3); // links/C/K1, child/K1, op/user-u/op-clean
    assert!(host.storage.lock().unwrap().is_empty());
    // Created side conversation K1 and source C remain untouched.
    assert!(host.conversations.lock().unwrap().contains_key("K1"));
    assert!(host.conversations.lock().unwrap().contains_key("C"));

    host.caps.remove("sessions.start");
    let diag = SideChat::diagnose(&host);
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].code, "permission_revoked");
}
