//! Unit tests for `rox.factory`.

use serde_json::json;

use super::{FactoryRole, FactoryTask, HANDLERS, SoftwareFactory, VerdictOutcome};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolBoard", "toolAssign", "toolVerdict"]);
}

#[test]
fn assigns_roles_filters_blocked_and_logs_verdicts() {
    let mut factory = SoftwareFactory::new();
    factory.upsert_task(FactoryTask {
        id: "FAC-1".to_owned(),
        title: "Build endpoint".to_owned(),
        role: FactoryRole::Builder,
        blocked: false,
        blocked_reason: None,
    });

    let moved = factory
        .tool_assign(&json!({ "taskId": "FAC-1", "role": "security" }))
        .unwrap();
    assert_eq!(moved["role"], "security");

    let verdict = factory
        .tool_verdict(&json!({
            "taskId": "FAC-1",
            "prRef": "PR-77",
            "role": "security",
            "outcome": "blocked",
            "note": "Missing auth check"
        }))
        .unwrap();
    assert_eq!(
        serde_json::from_value::<VerdictOutcome>(verdict["outcome"].clone()).unwrap(),
        VerdictOutcome::Blocked
    );

    let blocked_board = factory.tool_board(&json!({ "blockedOnly": true })).unwrap();
    assert_eq!(blocked_board["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(blocked_board["verdicts"].as_array().unwrap().len(), 1);
}
