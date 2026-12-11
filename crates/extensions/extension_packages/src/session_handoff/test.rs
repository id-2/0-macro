//! Acceptance, negative (idempotency, credential scrub, unauthorized files),
//! and cleanup tests for `rox.session-handoff` (B15).

use super::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;

struct FakeHandoffHost {
    turns: Vec<FoldedTurn>,
    allowed_attachments: Vec<String>,
    created_sessions: Mutex<BTreeMap<String, CreateTargetRequest>>,
    finished_targets: Mutex<BTreeMap<String, bool>>,
    store: HandoffStore,
}

impl FakeHandoffHost {
    fn sample() -> Self {
        let turns = vec![
            FoldedTurn {
                turn: 1,
                user_text: "Turn one setup".to_owned(),
                assistant_text: "Initialized repo".to_owned(),
                tool_summary: None,
                attachments: vec![],
            },
            FoldedTurn {
                turn: 2,
                user_text: "Investigate flaky test".to_owned(),
                assistant_text: "Found race condition in worker".to_owned(),
                tool_summary: None,
                attachments: vec![],
            },
            FoldedTurn {
                turn: 3,
                user_text: "Check config API_KEY=rox_test_secret_123".to_owned(),
                assistant_text: "Using config env var".to_owned(),
                tool_summary: None,
                attachments: vec![],
            },
            FoldedTurn {
                turn: 4,
                user_text: "Attach logs and run patch".to_owned(),
                assistant_text: "Prepared patch candidate".to_owned(),
                tool_summary: None,
                attachments: vec![
                    AttachmentRef {
                        id: "F1".to_owned(),
                        name: "build.log".to_owned(),
                        mime_type: "text/plain".to_owned(),
                        uri: "rox://att/F1".to_owned(),
                    },
                    AttachmentRef {
                        id: "F2".to_owned(),
                        name: "private-keys.txt".to_owned(),
                        mime_type: "text/plain".to_owned(),
                        uri: "rox://att/F2".to_owned(),
                    },
                ],
            },
            FoldedTurn {
                turn: 5,
                user_text: "Turn five unrelated follow-up".to_owned(),
                assistant_text: "Should stay excluded".to_owned(),
                tool_summary: None,
                attachments: vec![],
            },
        ];
        Self {
            turns,
            allowed_attachments: vec!["F1".to_owned()],
            created_sessions: Mutex::new(BTreeMap::new()),
            finished_targets: Mutex::new(BTreeMap::new()),
            store: HandoffStore::default(),
        }
    }

    fn created_count(&self) -> usize {
        self.created_sessions.lock().unwrap().len()
    }
}

impl HandoffHost for FakeHandoffHost {
    fn now_ms(&self) -> i64 {
        1_730_000_000_000
    }
    fn user_id(&self) -> String {
        "user-42".to_owned()
    }
    fn source_machine(&self) -> String {
        "macbook-pro".to_owned()
    }
    fn include_tool_output(&self) -> bool {
        false
    }
    fn max_document_chars(&self) -> usize {
        200_000
    }
    fn load_turns(&self, _source_session_id: &str) -> Result<Vec<FoldedTurn>, PackageError> {
        Ok(self.turns.clone())
    }
    fn can_open_attachment(&self, attachment_id: &str) -> bool {
        self.allowed_attachments.iter().any(|a| a == attachment_id)
    }
    fn create_target_session(&self, req: CreateTargetRequest) -> Result<String, PackageError> {
        let mut map = self.created_sessions.lock().unwrap();
        let id = req.target_session_id.clone();
        // Idempotent 409-safe create: if ID already exists, keep existing session without duplicating.
        map.entry(id.clone()).or_insert(req);
        Ok(id)
    }
    fn target_turn_finished(&self, target_session_id: &str) -> Option<bool> {
        self.finished_targets
            .lock()
            .unwrap()
            .get(target_session_id)
            .copied()
    }
    fn store(&self) -> &HandoffStore {
        &self.store
    }
}

#[test]
fn b15_success_target_receives_exact_selected_range_and_provenance() {
    let host = FakeHandoffHost::sample();
    let args = json!({
        "sourceSessionId": "src-sess-1",
        "fromTurn": 2,
        "toTurn": 4,
        "targetAgent": "claude-coder",
        "targetMachine": "linux-box-2"
    });
    let preview = SessionHandoff::call_tool(&host, "session-handoff-preview", &args).unwrap();
    assert_eq!(preview["document"]["includedTurns"], json!([2, 3, 4]));

    let mut start_args = args.clone();
    start_args["confirmed"] = json!(true);
    let started = SessionHandoff::call_tool(&host, "session-handoff-start", &start_args).unwrap();
    assert_eq!(started["alreadyHandedOff"], false);
    assert_eq!(host.created_count(), 1);

    let target_id = started["record"]["targetSessionId"].as_str().unwrap();
    let created = host
        .created_sessions
        .lock()
        .unwrap()
        .get(target_id)
        .cloned()
        .unwrap();
    assert!(created.first_prompt.contains("Investigate flaky test"));
    assert!(created.first_prompt.contains("Prepared patch candidate"));
    assert!(!created.first_prompt.contains("Turn one setup"));
    assert!(
        !created
            .first_prompt
            .contains("Turn five unrelated follow-up")
    );
    assert_eq!(created.origin.source_session_id, "src-sess-1");
    assert_eq!(created.origin.source_machine, "macbook-pro");
    assert_eq!(created.target_machine.as_deref(), Some("linux-box-2"));
}

#[test]
fn b15_negative_replay_no_duplicate_and_credentials_and_unauthorized_files_excluded() {
    let host = FakeHandoffHost::sample();
    let unconfirmed = json!({
        "sourceSessionId": "src-sess-1",
        "fromTurn": 2,
        "toTurn": 4,
        "targetAgent": "claude-coder",
        "confirmed": false
    });
    let err = SessionHandoff::call_tool(&host, "session-handoff-start", &unconfirmed).unwrap_err();
    assert_eq!(err.code, "confirmation_required");
    assert_eq!(host.created_count(), 0);

    let confirmed = json!({
        "sourceSessionId": "src-sess-1",
        "fromTurn": 2,
        "toTurn": 4,
        "targetAgent": "claude-coder",
        "confirmed": true
    });
    let preview = SessionHandoff::call_tool(&host, "session-handoff-preview", &confirmed).unwrap();
    let preview_md = preview["document"]["markdown"].as_str().unwrap();
    assert!(!preview_md.contains("rox_test_secret_123"));

    let first = SessionHandoff::call_tool(&host, "session-handoff-start", &confirmed).unwrap();
    let first_target = first["record"]["targetSessionId"]
        .as_str()
        .unwrap()
        .to_owned();

    // Replay 1: cached store replay.
    let second = SessionHandoff::call_tool(&host, "session-handoff-start", &confirmed).unwrap();
    assert_eq!(second["alreadyHandedOff"], true);
    assert_eq!(second["record"]["targetSessionId"], first_target);
    assert_eq!(host.created_count(), 1);

    // Replay 2: simulate lost response (clear local store, call again -> session service deduplicates by deterministic ID).
    host.store().clear_all();
    let third = SessionHandoff::call_tool(&host, "session-handoff-start", &confirmed).unwrap();
    assert_eq!(third["record"]["targetSessionId"], first_target);
    assert_eq!(host.created_count(), 1);

    // Verify credentials scrubbed, F1 attached, F2 excluded with no_access.
    let created = host
        .created_sessions
        .lock()
        .unwrap()
        .get(&first_target)
        .cloned()
        .unwrap();
    assert!(!created.first_prompt.contains("rox_test_secret_123"));
    assert!(created.first_prompt.contains("[redacted]"));
    assert_eq!(created.attachments.len(), 1);
    assert_eq!(created.attachments[0].id, "F1");

    let excluded: Vec<ExcludedItem> =
        serde_json::from_value(third["record"]["excluded"].clone()).unwrap();
    assert!(
        excluded
            .iter()
            .any(|e| e.reason == ExclusionReason::Credential)
    );
    assert!(
        excluded
            .iter()
            .any(|e| e.label == "private-keys.txt" && e.reason == ExclusionReason::NoAccess)
    );
}

#[test]
fn b15_cleanup_reconcile_on_reenable_and_delete_data_keeps_sessions_intact() {
    let host = FakeHandoffHost::sample();
    let confirmed = json!({
        "sourceSessionId": "src-sess-1",
        "fromTurn": 2,
        "toTurn": 3,
        "targetAgent": "claude-coder",
        "confirmed": true
    });
    let res = SessionHandoff::call_tool(&host, "session-handoff-start", &confirmed).unwrap();
    let target_id = res["record"]["targetSessionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let handoff_id = res["record"]["handoffId"].as_str().unwrap().to_owned();

    // Simulate target finishing while extension was disabled; re-enable reconciles to picked_up.
    host.finished_targets
        .lock()
        .unwrap()
        .insert(target_id, true);
    assert_eq!(SessionHandoff::reconcile_on_enable(&host), 1);
    assert_eq!(
        host.store().get(&handoff_id).unwrap().status,
        HandoffStatus::PickedUp
    );

    // delete_data removes handoff metadata but does NOT delete the created session.
    assert_eq!(SessionHandoff::delete_data(&host), 1);
    assert!(host.store().list().is_empty());
    assert_eq!(host.created_count(), 1);
    assert_eq!(previous::VERSION, "0.1.0");
}
