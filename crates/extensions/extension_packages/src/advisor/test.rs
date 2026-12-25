//! Unit tests for `rox.advisor`.

use serde_json::json;

use super::{Advisor, Finding, FindingSeverity, HANDLERS};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolReview"]);
}

#[test]
fn filters_findings_and_counts_open_blockers() {
    let mut advisor = Advisor::new();
    advisor.add_finding(Finding {
        id: "adv-1".to_owned(),
        severity: FindingSeverity::Blocker,
        location: "src/main.rs:12".to_owned(),
        title: "Missing bounds check".to_owned(),
        detail: "Guard index before slicing.".to_owned(),
        dismissed: false,
    });
    advisor.add_finding(Finding {
        id: "adv-2".to_owned(),
        severity: FindingSeverity::Note,
        location: "src/lib.rs:4".to_owned(),
        title: "Naming cleanup".to_owned(),
        detail: "Optional rename.".to_owned(),
        dismissed: false,
    });

    let all = advisor
        .tool_review(&json!({ "severityFilter": "all" }))
        .unwrap();
    assert_eq!(all["openBlockers"], 1);
    assert_eq!(all["findings"].as_array().unwrap().len(), 2);

    let notes = advisor
        .tool_review(&json!({ "severityFilter": "note" }))
        .unwrap();
    assert_eq!(notes["openBlockers"], 0);
    assert_eq!(notes["findings"].as_array().unwrap().len(), 1);
}
