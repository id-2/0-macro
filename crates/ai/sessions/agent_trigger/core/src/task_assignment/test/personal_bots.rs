//! A personal bot that assigns a task starts another agent only when its owner
//! approved that, whether a tool or its code made the assignment.

use super::*;
use crate::service::{test::agent_with, *};
use agent_session_core::{model::ThreadSession, ports::MockAgentSessionRepo};
use bots_core::models::{AgentChannelScope, BotOwner};
use messages_core::api::MockMessageCommands;

/// The owner's personal bot, which makes the assignment.
const PERSONAL: BotId = BotId::TEST_B;
/// An agent that is not personal, which makes the same one.
const TEAM: BotId = BotId::TEST_A;
/// A personal bot deleted after it made the assignment.
const DELETED: BotId = BotId::new_from_uuid(Uuid::from_u128(0xde1));

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email("assigner@example.com").unwrap()
}

/// An assignment of `assignee` that names `by` as its actor, as a tool's does.
fn made_with_a_tool(by: BotId, assignee: BotId) -> TaskAssignment {
    let updated = EntityPropertyUpdatedMetadata {
        actor_user_id: None,
        actor: Some(channel_sender::ChannelSender::new_from_bot(by)),
        on_behalf_of: Some(owner()),
        value: value(&[assignee.into_storage_id().as_ref()]),
        ..update()
    };
    TaskAssignment::from_update(Uuid::now_v7(), &updated, None).unwrap()
}

/// The same made by code, whose event names its owner and the invocation.
fn made_with_code(assignee: BotId, correlation: Uuid) -> TaskAssignment {
    let updated = EntityPropertyUpdatedMetadata {
        value: value(&[assignee.into_storage_id().as_ref()]),
        ..update()
    };
    TaskAssignment::from_update(Uuid::now_v7(), &updated, Some(correlation)).unwrap()
}

/// What the task's discussion said, and who made the assignment as the
/// started session records it, when one started.
async fn process(
    assignment: &TaskAssignment,
    invocations: crate::fanout::test::Invocations,
) -> (String, Option<Caller>) {
    let mut bots = MockAgentBotLookup::new();
    bots.expect_get_agent().returning(|id| {
        Box::pin(async move {
            let owner = BotOwner::User {
                user_id: owner().as_ref().to_owned(),
            };
            let mut agent = agent_with(id, owner, AgentChannelScope::All);
            agent.personal = id == PERSONAL;
            Ok([PERSONAL, TEAM].contains(&id).then_some(agent))
        })
    });
    bots.expect_is_personal().returning(|id| {
        let personal = [PERSONAL, DELETED].contains(&id);
        Box::pin(async move { Ok(Some(personal)) })
    });
    bots.expect_get_bot().returning(|id| {
        let bot = bot_id::system_bot(id).map(bots_core::models::Bot::system);
        Box::pin(async move { Ok(bot) })
    });
    let mut history = MockThreadHistory::new();
    let receipt = access(assignment);
    history
        .expect_authorize_invocation()
        .returning(move |_, _, root| {
            let invocation = AuthorizedInvocation::new(receipt.clone(), root);
            Box::pin(async { Ok(Some(invocation)) })
        });
    let mut sessions = MockAgentSessionRepo::new();
    sessions
        .expect_find_for_thread()
        .returning(|_, _| Box::pin(async { Ok(ThreadSession::None) }));
    let trigger = AgentTriggerService::new(
        sessions,
        bots,
        MockTeamMembershipLookup::new(),
        MockChannelParticipationLookup::new(),
        MockExplicitReplyExtractor::new(),
        MockImplicitTriggerJudge::new(),
        history,
    );
    let mut context = MockTaskAssignmentContext::new();
    context
        .expect_task_brief()
        .returning(|_| Box::pin(async { Ok(Some(brief())) }));
    let mut people = crate::context::MockPeopleDirectory::new();
    people.expect_people().returning(|ids| {
        Box::pin(async move {
            Ok(ids
                .into_iter()
                .map(|id| trigger_context::ContextPerson {
                    name: id.clone(),
                    email: None,
                    id,
                })
                .collect())
        })
    });
    let said = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let heard = said.clone();
    let mut message = discussion(assignment);
    message.sender_id = channel_sender::ChannelSender::new_from_bot(assignment.bots[0]);
    let mut commands = MockMessageCommands::new();
    commands
        .expect_post_from_event()
        .once()
        .return_once(move |_, _, input| {
            *heard.lock().unwrap() = input.content.clone();
            message.content = input.content;
            Ok(message)
        });
    let mut lineage = not_a_teammate();
    lineage
        .expect_acting_session()
        .returning(|_| Box::pin(async { Ok(None) }));
    let broker = RecordedEvents::default();
    process_task_assignment(
        &trigger,
        &broker,
        &commands,
        &context,
        &people,
        &guard_with(invocations, lineage),
        assignment,
    )
    .await
    .unwrap();

    let started = broker.0.lock().unwrap().first().map(|event| {
        let origin = serde_json::from_value(event["metadata"]["origin"].clone()).unwrap();
        let TriggerOrigin::TaskAssigned { by, .. } = origin else {
            panic!("a task was assigned, not {origin:?}");
        };
        by
    });
    let said = said.lock().unwrap().clone();
    (said, started)
}

fn agent(bot: BotId) -> Option<Caller> {
    Some(Caller::Agent(AgentActor {
        bot,
        on_behalf_of: owner(),
        lineage: Lineage::Unattributed,
    }))
}

#[tokio::test]
async fn another_agent_starts_only_on_the_owners_approval() {
    let correlation = Uuid::now_v7();
    let by_code = || crate::fanout::test::Invocations::of_personal(correlation, PERSONAL);
    for assignee in [bot_id::CODEX_BOT_ID, TEAM] {
        for assignment in [
            made_with_a_tool(PERSONAL, assignee),
            made_with_code(assignee, correlation),
        ] {
            let (said, started) = process(&assignment, by_code()).await;
            assert_eq!(said, NOT_APPROVED_REPLY);
            assert_eq!(started, None);

            let approved = TaskAssignment {
                owner_approved: true,
                ..assignment
            };
            let (said, started) = process(&approved, by_code()).await;
            assert_eq!(said, "Working on this task…");
            assert_eq!(started, agent(PERSONAL), "the session knows an agent asked");
        }
    }
}

#[tokio::test]
async fn an_assignment_a_deleted_bot_left_still_needs_the_owners_approval() {
    let assignment = made_with_a_tool(DELETED, TEAM);
    let none = crate::fanout::test::Invocations::default();
    let (said, started) = process(&assignment, none).await;
    assert_eq!(said, NOT_APPROVED_REPLY);
    assert_eq!(started, None);
}

/// Itself it may start:it keeps to its limits there too, and the session
/// still records that the bot, not its owner, asked.
#[tokio::test]
async fn a_bot_that_assigns_itself_is_named_as_who_asked() {
    let correlation = Uuid::now_v7();
    let invocations = crate::fanout::test::Invocations::of_personal(correlation, PERSONAL);
    let assignment = made_with_code(PERSONAL, correlation);
    assert_eq!(process(&assignment, invocations).await.1, agent(PERSONAL));
}

#[tokio::test]
async fn people_and_other_agents_start_agents_as_before() {
    let none = crate::fanout::test::Invocations::default;
    let by_a_team_agent = made_with_a_tool(TEAM, bot_id::CODEX_BOT_ID);
    assert_eq!(process(&by_a_team_agent, none()).await.1, agent(TEAM));

    // Another agent's code: its write names its person, as it always did.
    let correlation = Uuid::now_v7();
    for (assignment, invocations) in [
        (
            made_with_code(bot_id::CODEX_BOT_ID, correlation),
            crate::fanout::test::Invocations::of(correlation, Uuid::now_v7()),
        ),
        (made_with_code(PERSONAL, Uuid::now_v7()), none()),
    ] {
        assert_eq!(
            process(&assignment, invocations).await.1,
            Some(Caller::Person { user: owner() })
        );
    }
}
