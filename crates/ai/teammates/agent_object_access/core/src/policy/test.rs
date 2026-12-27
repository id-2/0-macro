use chrono::{TimeDelta, Utc};
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use uuid::Uuid;

use super::{decide, decide_approved};
use crate::models::{
    AccessLevel, AgentDefault, CharRange, Decision, DenyReason, EmailPart, FragmentSelector, Grant,
    Need, ObjectKind, ObjectRef,
};

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap().into_owned()
}

fn default(level: AccessLevel, external_model: bool) -> AgentDefault {
    AgentDefault {
        agent: user("macro|agent@example.test"),
        owner: user("macro|owner@example.test"),
        kind: ObjectKind::EmailMessage,
        level,
        external_model,
    }
}

fn grant(
    level: AccessLevel,
    fragment: Option<FragmentSelector>,
    task: Option<Uuid>,
    external_model: bool,
) -> Grant {
    Grant {
        id: Uuid::now_v7(),
        agent: user("macro|agent@example.test"),
        owner: user("macro|owner@example.test"),
        object: ObjectRef {
            kind: ObjectKind::EmailMessage,
            id: "message".to_owned(),
        },
        level,
        fragment,
        external_model,
        task,
        request: None,
        created_at: Utc::now(),
        expires_at: None,
    }
}

fn body() -> FragmentSelector {
    FragmentSelector::Email {
        part: EmailPart::Body,
        attachment_id: None,
    }
}

fn attachment(id: &str) -> FragmentSelector {
    FragmentSelector::Email {
        part: EmailPart::Attachment,
        attachment_id: Some(id.to_owned()),
    }
}

const EVERY_NEED_BUT_EXTERNAL: [fn() -> Need; 5] = [
    || Need::Discover,
    || Need::ReadMetadata,
    || Need::ReadFragment(body()),
    || Need::ReadContent,
    || Need::Modify,
];

#[test]
fn no_default_keeps_current_behaviour() {
    let now = Utc::now();
    for need in [
        Need::Discover,
        Need::ReadMetadata,
        Need::ReadFragment(body()),
        Need::ReadContent,
        Need::ExternalModel(None),
    ] {
        assert_eq!(
            decide(None, &[], None, &need, now),
            Decision::Allow,
            "{need:?}"
        );
    }
    assert_eq!(
        decide(None, &[], None, &Need::Modify, now),
        Decision::Deny(DenyReason::BelowLevel)
    );
}

#[test]
fn each_default_level_allows_exactly_its_needs() {
    let now = Utc::now();
    let levels = [
        AccessLevel::Hidden,
        AccessLevel::Discover,
        AccessLevel::ReadMetadata,
        AccessLevel::ReadContent,
        AccessLevel::Modify,
    ];
    // Lowest default level each need requires; a fragment needs content
    // when no fragment grant names it.
    let required = [
        AccessLevel::Discover,
        AccessLevel::ReadMetadata,
        AccessLevel::ReadContent,
        AccessLevel::ReadContent,
        AccessLevel::Modify,
    ];
    for level in levels {
        let default = default(level, true);
        for (need, required) in EVERY_NEED_BUT_EXTERNAL.iter().zip(required) {
            let expected = if level >= required {
                Decision::Allow
            } else {
                Decision::Deny(DenyReason::BelowLevel)
            };
            assert_eq!(
                decide(Some(&default), &[], None, &need(), now),
                expected,
                "{level:?} {:?}",
                need()
            );
        }
    }
}

#[test]
fn discover_sees_existence_only() {
    let now = Utc::now();
    let default = default(AccessLevel::Discover, true);
    assert_eq!(
        decide(Some(&default), &[], None, &Need::Discover, now),
        Decision::Allow
    );
    for need in [
        Need::ReadMetadata,
        Need::ReadFragment(attachment("a")),
        Need::ReadContent,
    ] {
        assert_eq!(
            decide(Some(&default), &[], None, &need, now),
            Decision::Deny(DenyReason::BelowLevel)
        );
    }
}

#[test]
fn fragment_grant_reads_only_its_fragment_within_its_task() {
    let now = Utc::now();
    let task = Uuid::now_v7();
    let default = default(AccessLevel::Discover, false);
    let grants = [grant(
        AccessLevel::ReadFragment,
        Some(body()),
        Some(task),
        false,
    )];

    let read = |task, need| decide(Some(&default), &grants, task, &need, now);
    assert_eq!(
        read(Some(task), Need::ReadFragment(body())),
        Decision::Allow
    );
    assert_eq!(
        read(Some(task), Need::ReadFragment(attachment("a"))),
        Decision::Deny(DenyReason::BelowLevel)
    );
    assert_eq!(
        read(Some(task), Need::ReadContent),
        Decision::Deny(DenyReason::BelowLevel)
    );
    assert_eq!(
        read(Some(Uuid::now_v7()), Need::ReadFragment(body())),
        Decision::Deny(DenyReason::OutsideTask)
    );
    assert_eq!(
        read(None, Need::ReadFragment(body())),
        Decision::Deny(DenyReason::OutsideTask)
    );
}

#[test]
fn document_range_covers_ranges_inside_it() {
    let now = Utc::now();
    let task = Uuid::now_v7();
    let range = |start, end| FragmentSelector::Document {
        range: CharRange { start, end },
    };
    let grants = [grant(
        AccessLevel::ReadFragment,
        Some(range(10, 20)),
        Some(task),
        false,
    )];
    let hidden = default(AccessLevel::Hidden, false);
    let read = |selector| {
        decide(
            Some(&hidden),
            &grants,
            Some(task),
            &Need::ReadFragment(selector),
            now,
        )
    };
    assert_eq!(read(range(10, 20)), Decision::Allow);
    assert_eq!(read(range(12, 15)), Decision::Allow);
    assert_eq!(read(range(5, 15)), Decision::Deny(DenyReason::BelowLevel));
    assert_eq!(read(range(15, 25)), Decision::Deny(DenyReason::BelowLevel));
}

#[test]
fn external_model_is_a_separate_grant() {
    let now = Utc::now();
    let task = Uuid::now_v7();
    let low = default(AccessLevel::Discover, false);
    let without = [grant(AccessLevel::ReadContent, None, Some(task), false)];
    assert_eq!(
        decide(Some(&low), &without, Some(task), &Need::ReadContent, now),
        Decision::Allow
    );
    assert_eq!(
        decide(
            Some(&low),
            &without,
            Some(task),
            &Need::ExternalModel(None),
            now
        ),
        Decision::Deny(DenyReason::ExternalModel)
    );

    let with = [grant(AccessLevel::ReadContent, None, Some(task), true)];
    assert_eq!(
        decide(
            Some(&low),
            &with,
            Some(task),
            &Need::ExternalModel(None),
            now
        ),
        Decision::Allow
    );

    // Content-level default without the flag reads but never exports.
    let reads = default(AccessLevel::ReadContent, false);
    assert_eq!(
        decide(
            Some(&reads),
            &[],
            None,
            &Need::ExternalModel(Some(body())),
            now
        ),
        Decision::Deny(DenyReason::ExternalModel)
    );
    // The flag alone exports nothing the agent cannot read.
    let flag_only = default(AccessLevel::ReadMetadata, true);
    assert_eq!(
        decide(Some(&flag_only), &[], None, &Need::ExternalModel(None), now),
        Decision::Deny(DenyReason::BelowLevel)
    );
}

#[test]
fn standing_grant_replaces_the_default_for_its_object() {
    let now = Utc::now();
    let lowered = [grant(AccessLevel::Discover, None, None, false)];
    assert_eq!(
        decide(None, &lowered, None, &Need::ReadContent, now),
        Decision::Deny(DenyReason::BelowLevel)
    );
    let raised = [grant(AccessLevel::ReadContent, None, None, false)];
    let hidden = default(AccessLevel::Hidden, true);
    assert_eq!(
        decide(Some(&hidden), &raised, None, &Need::ReadContent, now),
        Decision::Allow
    );
}

#[test]
fn expired_grants_count_for_nothing() {
    let now = Utc::now();
    let task = Uuid::now_v7();
    let mut expired = grant(AccessLevel::ReadContent, None, Some(task), false);
    expired.expires_at = Some(now - TimeDelta::seconds(1));
    let low = default(AccessLevel::Discover, false);
    assert_eq!(
        decide(Some(&low), &[expired], Some(task), &Need::ReadContent, now),
        Decision::Deny(DenyReason::BelowLevel)
    );
}

#[test]
fn an_approval_is_judged_without_the_standing_level() {
    let task = Uuid::now_v7();
    let now = Utc::now();
    let need = Need::ExternalModel(None);
    let approved = grant(AccessLevel::ReadContent, None, Some(task), true);
    let approved_for = |grants: &[Grant], task| decide_approved(grants, task, &need, now);

    assert_eq!(
        approved_for(std::slice::from_ref(&approved), Some(task)),
        Decision::Allow
    );
    assert_eq!(
        approved_for(std::slice::from_ref(&approved), None),
        Decision::Deny(DenyReason::OutsideTask)
    );
    let internal = grant(AccessLevel::ReadContent, None, Some(task), false);
    assert_eq!(
        approved_for(&[internal], Some(task)),
        Decision::Deny(DenyReason::ExternalModel)
    );
    let expired = Grant {
        expires_at: Some(now),
        ..approved
    };
    assert_eq!(
        approved_for(&[expired], Some(task)),
        Decision::Deny(DenyReason::BelowLevel)
    );
    // Neither the level every agent starts with nor one the person set opens
    // what was only approved.
    assert_eq!(decide(None, &[], Some(task), &need, now), Decision::Allow);
    assert_eq!(
        approved_for(&[], Some(task)),
        Decision::Deny(DenyReason::BelowLevel)
    );
    let standing = grant(AccessLevel::ReadContent, None, None, true);
    assert_eq!(
        approved_for(&[standing], Some(task)),
        Decision::Deny(DenyReason::BelowLevel)
    );
}
