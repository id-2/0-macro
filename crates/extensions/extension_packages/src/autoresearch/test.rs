//! Unit tests for `rox.autoresearch`.

use serde_json::json;

use super::{Autoresearch, HANDLERS, Study};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolPropose", "toolEvidence", "toolHarvest"]);
}

#[test]
fn proposes_trials_filters_evidence_and_harvests_kept_items() {
    let mut engine = Autoresearch::new();
    engine.register_study(Study {
        study_id: "s-1".to_owned(),
        baseline_value: 400.0,
        lower_is_better: true,
        paused: false,
        trials: Vec::new(),
    });

    engine
        .tool_propose(&json!({
            "studyId": "s-1",
            "title": "Cache AST",
            "metricValue": 310.0,
            "verdict": "keep",
            "note": "90ms faster"
        }))
        .unwrap();
    engine
        .tool_propose(&json!({
            "studyId": "s-1",
            "title": "Speculative preload",
            "metricValue": 440.0,
            "verdict": "discard"
        }))
        .unwrap();

    let kept = engine
        .tool_evidence(&json!({ "studyId": "s-1", "verdictFilter": "keep" }))
        .unwrap();
    assert_eq!(kept["trials"].as_array().unwrap().len(), 1);

    let harvest = engine.tool_harvest(&json!({ "studyId": "s-1" })).unwrap();
    assert_eq!(harvest["keptCount"], 1);
    assert_eq!(harvest["bestValue"], 310.0);
    assert!(harvest["summary"].as_str().unwrap().contains("Cache AST"));
}
