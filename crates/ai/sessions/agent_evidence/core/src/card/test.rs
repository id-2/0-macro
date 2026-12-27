use super::*;
use crate::service::test::{changes, check, checks, one_of_each, review, setup};
use rox_uuid::Uuid;

fn card(facts: Vec<Fact>) -> Card {
    let latest = facts.iter().rev().find_map(|fact| match fact {
        Fact::Changes(changes) => Some(changes.changeset_id),
        _ => None,
    });
    Card::new(Integrity::Intact, facts, latest)
}

/// The groups that show something plus the ones listed as missing.
fn answered(card: &Card) -> usize {
    let setup = card.setup.as_ref();
    [
        card.changes
            .as_ref()
            .is_some_and(|it| it.base_sha.is_some()),
        setup.is_some_and(|it| it.instructions_sha256.is_some() || it.task_id.is_some()),
        setup.is_some(),
        card.actions.is_some(),
        card.changes.is_some(),
        card.checks.is_some(),
        card.review.is_some(),
        card.integrity.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count()
        + card.missing.len()
}

#[test]
fn all_nine_groups_are_shown_or_listed_as_missing() {
    for facts in [
        vec![],
        vec![Fact::Setup(setup())],
        vec![Fact::Changes(changes())],
        one_of_each(),
    ] {
        assert_eq!(answered(&card(facts)), 9);
    }
    let missing: Vec<_> = card(one_of_each())
        .missing
        .iter()
        .map(|missing| missing.group)
        .collect();
    assert_eq!(missing, [Group::Access]);
}

#[test]
fn changed_rules_need_a_person_whatever_the_checks_say() {
    let passed = Fact::Checks(checks(vec![check(Some("success"))]));
    let plain = card(vec![Fact::Changes(changes()), passed.clone()]);
    assert_eq!(plain.verdict, Verdict::ChecksPassed);
    assert!(plain.verdict.auto_approvable());

    for rules in [
        RuleChanges::Unknown,
        RuleChanges::Changed {
            paths: vec!["CLAUDE.md".to_owned()],
        },
    ] {
        let result = Fact::Changes(Changes { rules, ..changes() });
        let flagged = card(vec![result.clone(), passed.clone()]);
        assert_eq!(flagged.verdict, Verdict::ReviewRequired);
        assert!(!flagged.verdict.auto_approvable());

        let reviewed = card(vec![
            result,
            passed.clone(),
            Fact::Review(review(Decision::Approved)),
        ]);
        assert_eq!(reviewed.verdict, Verdict::Approved);
    }
}

#[test]
fn checks_pass_only_when_all_ended_well_and_one_succeeded() {
    let verdict = |runs| card(vec![Fact::Changes(changes()), Fact::Checks(checks(runs))]).verdict;
    assert_eq!(verdict(vec![]), Verdict::Unverified);
    assert_eq!(verdict(vec![check(Some("skipped"))]), Verdict::Unverified);
    assert_eq!(
        verdict(vec![check(Some("success")), check(None)]),
        Verdict::ChecksPending
    );
    assert_eq!(
        verdict(vec![check(None), check(Some("timed_out"))]),
        Verdict::ChecksFailed
    );
    assert_eq!(
        verdict(vec![check(Some("something_new"))]),
        Verdict::ChecksFailed
    );
}

#[test]
fn a_new_result_drops_the_checks_and_review_of_the_old_one() {
    let mut facts = one_of_each();
    facts.push(Fact::Changes(Changes {
        changeset_id: Uuid::from_u128(99),
        head_sha: Some("newer".to_owned()),
        ..changes()
    }));
    let card = card(facts);
    assert_eq!((card.checks, card.review), (None, None));
    assert_eq!(card.verdict, Verdict::Unverified);
}

#[test]
fn checks_of_another_repository_do_not_count_for_the_same_commit() {
    let passed = Checks {
        repository: "https://github.com/example/other".to_owned(),
        ..checks(vec![check(Some("success"))])
    };
    let card = card(vec![Fact::Changes(changes()), Fact::Checks(passed)]);
    assert_eq!(card.checks, None);
    assert_eq!(card.verdict, Verdict::Unverified);
}

#[test]
fn a_result_that_may_not_be_the_latest_passes_on_nothing() {
    let passed = Fact::Checks(checks(vec![check(Some("success"))]));
    let approved = Fact::Review(review(Decision::Approved));
    for latest in [None, Some(Uuid::from_u128(99))] {
        let facts = vec![Fact::Changes(changes()), passed.clone(), approved.clone()];
        let card = Card::new(Integrity::Intact, facts, latest);
        assert_eq!(card.verdict, Verdict::Outdated);
        assert!(!card.verdict.auto_approvable());
        assert!(card.review.is_some(), "what was decided still shows");
    }
}

#[test]
fn a_tampered_log_overrules_an_approval() {
    let card = Card::new(Integrity::Broken { sequence: 9 }, one_of_each(), None);
    assert_eq!(card.verdict, Verdict::Tampered);
    // Even with no fact left to read.
    let card = Card::new(Integrity::Broken { sequence: 1 }, vec![], None);
    assert_eq!(card.verdict, Verdict::Tampered);
    assert!(card.integrity.is_some());
}
