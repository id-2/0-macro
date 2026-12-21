use super::*;
use serde_json::json;

struct MockSharedHost {
    perms: Vec<&'static str>,
    state: SharedWorktreeState,
}

impl SharedWorktreeHost for MockSharedHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.perms.contains(&capability)
    }

    fn state_mut(&mut self) -> &mut SharedWorktreeState {
        &mut self.state
    }
}

#[test]
fn redacts_raw_join_code_from_audit_and_response() {
    let secret_code = "RAW-JOIN-TOKEN-XYZ-99";
    let mut host = MockSharedHost {
        perms: vec!["sessions.read", "sessions.share", "files.write"],
        state: SharedWorktreeState::default(),
    };
    let resp = SharedWorktreeService::handle(
        &mut host,
        "toolShare",
        json!({ "action": "enable", "joinCode": secret_code }),
    )
    .expect("share ok");
    let resp_str = resp.to_string();
    assert!(!resp_str.contains(secret_code));
    assert!(!format!("{:?}", host.state).contains(secret_code));
    let audit_str = serde_json::to_string(&host.state.audit).expect("serialize");
    assert!(!audit_str.contains(secret_code));
    assert!(host.state.join_fingerprint.starts_with("code-"));
}

#[test]
fn detects_overlapping_peer_conflicts_and_rejects_traversal() {
    assert!(normalize_path("../secret").is_err());
    assert!(normalize_path("/abs/path").is_err());
    let changes = vec![
        PeerFileChange {
            path: "src/lib.rs".to_owned(),
            peer_id: "p1".to_owned(),
            peer_name: "Alice".to_owned(),
            start_line: 10,
            end_line: 25,
        },
        PeerFileChange {
            path: "src/lib.rs".to_owned(),
            peer_id: "p2".to_owned(),
            peer_name: "Bob".to_owned(),
            start_line: 20,
            end_line: 35,
        },
        PeerFileChange {
            path: "src/lib.rs".to_owned(),
            peer_id: "p1".to_owned(),
            peer_name: "Alice".to_owned(),
            start_line: 22,
            end_line: 28,
        },
    ];
    let conflicts = detect_conflicts(&changes).expect("ok");
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0].start_line, 20);
    assert_eq!(conflicts[0].end_line, 25);
}

#[test]
fn syncs_creates_checkpoint_and_rewinds_with_validation() {
    let mut host = MockSharedHost {
        perms: vec!["sessions.read", "sessions.share", "files.write"],
        state: SharedWorktreeState {
            changes: vec![PeerFileChange {
                path: "src/main.rs".to_owned(),
                peer_id: "p1".to_owned(),
                peer_name: "Alice".to_owned(),
                start_line: 1,
                end_line: 5,
            }],
            ..SharedWorktreeState::default()
        },
    };
    let synced = SharedWorktreeService::handle(
        &mut host,
        "toolSync",
        json!({ "checkpointLabel": "before-refactor" }),
    )
    .expect("sync ok");
    let cp_id = synced["checkpoint"]["id"].as_str().expect("id").to_owned();

    let missing = SharedWorktreeService::handle(
        &mut host,
        "toolRewind",
        json!({ "checkpointId": "cp-missing" }),
    )
    .expect_err("missing rejected");
    assert_eq!(missing.code, "checkpoint_not_found");

    let rewound = SharedWorktreeService::handle(
        &mut host,
        "toolRewind",
        json!({ "checkpointId": cp_id }),
    )
    .expect("rewind ok");
    assert_eq!(rewound["rewound"], true);
}
