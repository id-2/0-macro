//! Unit tests for `rox.dream`.

use serde_json::json;

use super::{Dream, DreamStatus, HANDLERS};

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["nightlyDream", "toolStatus", "toolRun"]);
}

#[test]
fn dry_runs_applies_with_backup_and_restores() {
    let mut dream = Dream::new();
    dream.current_entries = vec![
        "fact-a".to_owned(),
        "fact-a".to_owned(),
        "fact-b".to_owned(),
    ];

    let dry = dream.nightly_dream().unwrap();
    assert_eq!(dry["duplicatesRemoved"], 1);
    assert_eq!(dry["candidateCount"], 2);

    let applied = dream.tool_run(&json!({ "mode": "apply" })).unwrap();
    assert_eq!(
        serde_json::from_value::<DreamStatus>(applied["status"].clone()).unwrap(),
        DreamStatus::Applied
    );
    let backup_id = applied["backupId"].as_str().unwrap().to_owned();
    assert_eq!(dream.current_entries.len(), 2);

    let restored = dream
        .tool_run(&json!({ "mode": "restore", "backupId": backup_id }))
        .unwrap();
    assert_eq!(restored["entryCount"], 3);
    assert_eq!(dream.current_entries.len(), 3);
}
