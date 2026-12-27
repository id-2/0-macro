use super::*;
use agent_loop::types::{ChatMessage, ChatMessageContent, Role};
use feature_flags_core::fake::FakeFeatureFlags;
use feature_flags_core::{FlagSnapshot, FlagValue};
use skills_registry_core::models::{ActiveSessionSkill, SkillScopeKind};

fn journaled(id: u128, request: Option<i32>, enabled: bool) -> ActiveSessionSkill {
    ActiveSessionSkill {
        skill_id: Uuid::from_u128(id),
        slug: format!("skill-{id}"),
        title: format!("Skill {id}"),
        description: String::new(),
        scope_kind: SkillScopeKind::Personal,
        revision_id: Uuid::from_u128(id + 1000),
        revision_number: 1,
        content_sha256: String::new(),
        markdown_body: format!("Instructions {id}."),
        runtime_enabled: enabled,
        loaded_at: chrono::Utc::now(),
        request_index: request,
    }
}

fn state(skills: Vec<ActiveSessionSkill>) -> SkillSessionState {
    SkillSessionState {
        session_id: "session".to_owned(),
        effective_skills: skills
            .iter()
            .filter(|skill| skill.runtime_enabled)
            .cloned()
            .collect(),
        loaded_skills: skills,
        journal: Vec::new(),
    }
}

fn skill(id: u128) -> LoadedSkill {
    LoadedSkill {
        id: Uuid::from_u128(id),
        name: format!("Skill {id}"),
        score: 0.9,
        content: format!("Instructions {id}."),
    }
}

fn ids(skills: &[(usize, LoadedSkill)]) -> Vec<(usize, u128)> {
    skills
        .iter()
        .map(|(turn, skill)| (*turn, skill.id.as_u128()))
        .collect()
}

fn message(role: Role, text: &str) -> ChatMessage {
    ChatMessage {
        content: ChatMessageContent::Text(text.to_owned()),
        role,
        attachments: None,
    }
}

fn text(message: &ChatMessage) -> &str {
    match &message.content {
        ChatMessageContent::Text(text) => text,
        ChatMessageContent::AssistantMessageParts(_) => panic!("not text"),
    }
}

#[tokio::test]
async fn only_flagged_owners_route_and_failures_do_not() {
    let owners: Vec<_> = ["enabled", "disabled", "failure"]
        .map(|name| RoxUserIdStr::try_from(format!("macro|{name}@example.com")).unwrap())
        .into();
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        owners[0].clone(),
        Ok(FlagSnapshot::new([(
            AUTO_SKILLS.into(),
            FlagValue::Boolean(true),
        )])),
    );
    flags.set(
        owners[1].clone(),
        Ok(FlagSnapshot::new([(
            AUTO_SKILLS.into(),
            FlagValue::Boolean(false),
        )])),
    );
    flags.set(owners[2].clone(), Err("provider unavailable".into()));
    let policy = FlaggedSkillRouting::new(flags);

    assert!(policy.routes(&owners[0]).await);
    assert!(!policy.routes(&owners[1]).await);
    assert!(!policy.routes(&owners[2]).await);
    assert!(!NoSkillRouting.routes(&owners[0]).await);
}

#[test]
fn journaled_skills_ride_with_the_request_that_loaded_them() {
    let journal = state(vec![
        journaled(1, Some(0), true),
        journaled(2, Some(2), true),
        journaled(3, None, true),
    ]);

    let routed = routed_skills(&journal, &[]);

    assert_eq!(ids(&routed), [(0, 1), (2, 2)]);
    assert_eq!(routed[1].1.content, "Instructions 2.");
    assert_eq!(
        loaded_ids(&journal),
        [1, 2, 3].map(Uuid::from_u128).to_vec()
    );
}

#[test]
fn a_switched_off_skill_leaves_the_context_but_is_not_routed_again() {
    let journal = state(vec![
        journaled(1, Some(0), false),
        journaled(2, Some(1), true),
    ]);

    assert_eq!(ids(&routed_skills(&journal, &[])), [(1, 2)]);
    assert!(loaded_ids(&journal).contains(&Uuid::from_u128(1)));
}

#[test]
fn a_session_keeps_its_newest_routed_skills_past_the_limit() {
    let journal = state(
        (1..=(SKILLS_PER_SESSION as u128 + 2))
            .map(|id| journaled(id, Some(id as i32), true))
            .collect(),
    );

    let kept = ids(&routed_skills(&journal, &[]));
    assert_eq!(kept.len(), SKILLS_PER_SESSION);
    assert_eq!(kept.first(), Some(&(3, 3)));
}

#[test]
fn this_turns_routing_score_is_kept() {
    let journal = state(vec![
        journaled(1, Some(0), true),
        journaled(2, Some(1), true),
    ]);
    let mut now = skill(2);
    now.score = 0.85;

    let routed = routed_skills(&journal, &[now]);

    assert_eq!(routed[0].1.score, 1.0);
    assert_eq!(routed[1].1.score, 0.85);
}

#[test]
fn loaded_skills_follow_the_request_that_loaded_them_in_the_context() {
    let mut messages = vec![
        message(Role::User, "first"),
        message(Role::Assistant, "reply"),
        message(Role::User, "second"),
        message(Role::User, "third"),
    ];

    inject(
        &mut messages,
        &[(0, skill(1)), (2, skill(2)), (2, skill(3)), (9, skill(4))],
    );

    let first = text(&messages[0]);
    assert!(first.starts_with("first\n\n<loaded_skills>\n"));
    assert!(first.contains("Instructions 1."));
    assert_eq!(text(&messages[1]), "reply");
    assert_eq!(text(&messages[2]), "second");
    let third = text(&messages[3]);
    assert!(third.contains("Instructions 2.") && third.contains("Instructions 3."));
    assert!(!third.contains("Instructions 4."));
}

#[test]
fn nothing_loaded_leaves_the_context_unchanged() {
    let mut messages = vec![message(Role::User, "only")];
    inject(&mut messages, &[]);
    assert_eq!(text(&messages[0]), "only");
}
