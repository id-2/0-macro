use super::*;
use agent_changes_core::model::{
    AgentSessionId, ChangedFile, ChangesetId, ChangesetRange, ChangesetSource, GitRef,
};

/// Every key a payload may have, so a new field is a deliberate change here
/// and in the design's "What is never recorded".
#[test]
fn a_payload_holds_only_the_listed_fields() {
    let mut keys = std::collections::BTreeSet::new();
    for fact in crate::service::test::one_of_each() {
        collect(&serde_json::to_value(fact).unwrap(), &mut keys);
    }
    let allowed = [
        "action",
        "additions",
        "agent_id",
        "base_sha",
        "changes",
        "changeset_id",
        "compute",
        "conclusion",
        "count",
        "counts",
        "decision",
        "deletions",
        "entity_type",
        "files",
        "files_total",
        "harness",
        "head_sha",
        "instructions_sha256",
        "invocations",
        "kind",
        "model",
        "name",
        "path",
        "paths",
        "previous_path",
        "repository",
        "reviewer",
        "rules",
        "runs",
        "status",
        "task_id",
        "truncated",
        "verb",
    ];
    for key in &keys {
        assert!(allowed.contains(&key.as_str()), "{key} is not reviewed");
    }
}

fn collect(value: &serde_json::Value, keys: &mut std::collections::BTreeSet<String>) {
    match value {
        serde_json::Value::Object(object) => {
            for (key, value) in object {
                keys.insert(key.clone());
                collect(value, keys);
            }
        }
        serde_json::Value::Array(values) => values.iter().for_each(|value| collect(value, keys)),
        _ => {}
    }
}

#[test]
fn a_rule_past_the_listed_files_still_counts() {
    let mut files: Vec<ChangedFile> = (0..MAX_FILES)
        .map(|index| file(&format!("src/{index}.rs")))
        .collect();
    files.push(file("CLAUDE.md"));
    let changes = Changes::from(&Changeset {
        id: ChangesetId::new(),
        session: AgentSessionId::new(),
        source: ChangesetSource::GithubPullRequest,
        range: ChangesetRange {
            repository: None,
            base: GitRef::default(),
            head: GitRef::default(),
        },
        files,
        additions: 0,
        deletions: 0,
        patch_bytes: 0,
        truncated: false,
        captured_at: chrono::Utc::now(),
    });
    assert_eq!(changes.files.len(), MAX_FILES);
    assert_eq!(changes.files_total, MAX_FILES + 1);
    assert!(matches!(changes.rules, RuleChanges::Changed { .. }));
}

fn file(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.to_owned(),
        previous_path: None,
        kind: FileChangeKind::Modified,
        additions: 1,
        deletions: 0,
        binary: false,
        patch_omitted: false,
    }
}
