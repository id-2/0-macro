use super::*;
use agent_evidence_core::facts::Fact;

#[test]
fn an_empty_card_names_all_nine_groups_as_missing() {
    let card = Card::new(Integrity::Intact, vec![], None);
    let json = serde_json::to_value(AgentSessionEvidenceResponse::from(card)).unwrap();
    assert_eq!(json["missing"].as_array().unwrap().len(), 9);
    assert_eq!(json["verdict"], "no_result");
    assert_eq!(json["autoApprovable"], false);
    assert_eq!(json.as_object().unwrap().len(), 3);
}

#[test]
fn changed_rules_are_named_and_keep_the_result_from_passing() {
    let changes = Changes {
        changeset_id: Uuid::from_u128(1),
        repository: None,
        base_sha: Some("base".to_owned()),
        head_sha: Some("head".to_owned()),
        additions: 1,
        deletions: 0,
        files: vec![],
        files_total: 1,
        rules: RuleChanges::Changed {
            paths: vec!["CLAUDE.md".to_owned()],
        },
    };
    let card = Card::new(
        Integrity::Intact,
        vec![Fact::Changes(changes)],
        Some(Uuid::from_u128(1)),
    );
    let json = serde_json::to_value(AgentSessionEvidenceResponse::from(card)).unwrap();
    assert_eq!(json["changes"]["rules"], "changed");
    assert_eq!(json["changes"]["changedRulePaths"][0], "CLAUDE.md");
    assert_eq!(json["verdict"], "review_required");
    assert_eq!(json["autoApprovable"], false);
    assert_eq!(json["integrity"]["intact"], true);
}
