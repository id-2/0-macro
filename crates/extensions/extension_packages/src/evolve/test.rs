//! Unit tests for `rox.evolve`.

use serde_json::json;

use super::{CandidateStatus, Evolve, HANDLERS};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolRecall", "toolRecord", "toolCloseout"]);
}

#[test]
fn records_approves_and_recalls_knowledge_with_provenance() {
    let mut evolve = Evolve::new();
    let recorded = evolve
        .tool_record(&json!({
            "title": "Manifest parity rule",
            "kind": "rule",
            "summary": "Keep Rust HANDLERS in sync with rox-extension.json.",
            "provenance": "session:w2-6"
        }))
        .unwrap();
    let id = recorded["id"].as_str().unwrap();

    let closed = evolve
        .tool_closeout(&json!({
            "candidateId": id,
            "decision": "approved"
        }))
        .unwrap();
    assert_eq!(
        serde_json::from_value::<CandidateStatus>(closed["status"].clone()).unwrap(),
        CandidateStatus::Approved
    );

    let recalled = evolve
        .tool_recall(&json!({ "query": "parity", "kind": "rule" }))
        .unwrap();
    assert_eq!(recalled["entries"].as_array().unwrap().len(), 1);
    assert_eq!(recalled["entries"][0]["provenance"], "session:w2-6");
}
