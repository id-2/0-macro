use super::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct FakeReadAloudHost {
    permissions: BTreeSet<String>,
    messages: BTreeMap<String, ScopedMessage>,
    spoken: Vec<(String, String)>,
    cancel_calls: usize,
    storage: BTreeMap<String, Value>,
}

impl FakeReadAloudHost {
    fn new() -> Self {
        let mut messages = BTreeMap::new();
        messages.insert(
            "m1".to_owned(),
            ScopedMessage {
                id: "m1".to_owned(),
                role: "user".to_owned(),
                parts: vec![MessagePart::VisibleText {
                    text: "Question from user".to_owned(),
                }],
            },
        );
        messages.insert(
            "m2".to_owned(),
            ScopedMessage {
                id: "m2".to_owned(),
                role: "assistant".to_owned(),
                parts: vec![
                    MessagePart::VisibleText {
                        text: "First answer. Second sentence.\n```rust\nlet leak = \"SECRET-123\";\n```\n| col |\n| val |"
                            .to_owned(),
                    },
                    MessagePart::ToolCall {
                        name: "shell".to_owned(),
                        payload: "SECRET-123".to_owned(),
                    },
                    MessagePart::Reasoning {
                        text: "internal chain SECRET-123".to_owned(),
                    },
                    MessagePart::HiddenMetadata {
                        key: "internalToken".to_owned(),
                        value: "SECRET-123".to_owned(),
                    },
                ],
            },
        );
        messages.insert(
            "m3".to_owned(),
            ScopedMessage {
                id: "m3".to_owned(),
                role: "assistant".to_owned(),
                parts: vec![MessagePart::VisibleText {
                    text: "Other answer NEIGHBOUR-456".to_owned(),
                }],
            },
        );
        Self {
            permissions: BTreeSet::from(["messages.read".to_owned()]),
            messages,
            spoken: Vec::new(),
            cancel_calls: 0,
            storage: BTreeMap::new(),
        }
    }
}

impl ReadAloudHost for FakeReadAloudHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn target_segment_chars(&self) -> usize {
        450
    }
    fn storage_get(&self, key: &str) -> Option<Value> {
        self.storage.get(key).cloned()
    }
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError> {
        self.storage.insert(key.to_owned(), value);
        Ok(())
    }
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError> {
        self.storage.remove(key);
        Ok(())
    }
    fn storage_list(&self, prefix: &str) -> Vec<String> {
        self.storage
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect()
    }
    fn get_single_message(&self, message_id: &str) -> Result<ScopedMessage, PackageError> {
        self.messages
            .get(message_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "message not found"))
    }
    fn speak_segment(&mut self, message_id: &str, segment_text: &str) -> Result<(), PackageError> {
        self.spoken
            .push((message_id.to_owned(), segment_text.to_owned()));
        Ok(())
    }
    fn cancel_playback(&mut self) {
        self.cancel_calls += 1;
    }
}

#[test]
fn acceptance_start_and_stop_tts_for_single_response() {
    let mut host = FakeReadAloudHost::new();
    let plan = ReadAloud::start_reading(&mut host, "m2").expect("start reading m2");
    assert_eq!(plan.message_id, "m2");
    assert_eq!(host.spoken.len(), 1);
    assert_eq!(host.spoken[0].0, "m2");
    assert_eq!(host.spoken[0].1, "First answer. Second sentence.");

    ReadAloud::stop_reading(&mut host);
    assert!(host.cancel_calls >= 2);
}

#[test]
fn negative_neighboring_messages_and_hidden_fields_never_sent_and_no_perm_blocks() {
    let mut host = FakeReadAloudHost::new();
    let _ = ReadAloud::start_reading(&mut host, "m2").expect("read m2");
    let all_spoken: String = host
        .spoken
        .iter()
        .map(|(_, s)| s.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !all_spoken.contains("SECRET-123"),
        "hidden/code/tool/reasoning must not leak"
    );
    assert!(
        !all_spoken.contains("NEIGHBOUR-456"),
        "neighboring message must not leak"
    );
    assert!(!all_spoken.contains("Question from user"));

    // Without messages.read, 0 calls to synthesizer
    host.spoken.clear();
    host.permissions.remove("messages.read");
    let err = ReadAloud::start_reading(&mut host, "m2").expect_err("must deny without permission");
    assert_eq!(err.code, "permission_denied");
    assert!(host.spoken.is_empty());
}

#[test]
fn cleanup_delete_data_and_010_compat() {
    let mut host = FakeReadAloudHost::new();
    let plan = previous::plan_for_message(&host, "m2").expect("0.1.0 compat");
    assert_eq!(plan.segments.len(), 1);
    let _ = ReadAloud::start_reading(&mut host, "m2").expect("start");

    let removed = ReadAloud::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 1);
    assert!(host.storage_list("read-aloud/").is_empty());
}
