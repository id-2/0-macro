//! A personal bot opens for its owner alone, runs on Rox's model, and nobody
//! else tells it what to do.

use agent_session_core::events::AgentSessionLifecycleEvent;

use super::*;

fn open_request(owner: RoxUserIdStr<'static>, model: Option<&str>) -> OpenManagedSession {
    OpenManagedSession {
        billing: Default::default(),
        origin: trigger_context::TriggerOrigin::Unknown,
        id: None,
        repo_url: None,
        repo_branch: None,
        owner: model_owner::Owner::User(owner),
        instructions: None,
        model: model.map(str::to_owned),
        prompt: None,
        profile: Some(agent_session_core::ports::SelectedManagedPersona {
            bot_id: BotId::TEST_B,
            profile: Some(agent_session_core::ports::ManagedAgentProfile {
                model: "rox-chosen".to_owned(),
                harness: "in-memory".to_owned(),
                instructions: "Reads my mail.".to_owned(),
                mcp_servers: AgentMcpServers::OwnerConnections,
            }),
        }),
        source: agent_session_core::model::SessionSource::User,
        visibility: agent_session_core::model::SessionVisibility::Listed,
        parent_session_id: None,
        reasoning_effort: None,
    }
}

#[tokio::test]
async fn a_personal_bot_opens_on_roxs_model_whatever_was_asked() {
    let (service, repo, containers, _, _) = harness();
    repo.make_personal(BotId::TEST_B, sender());

    let open = service.open_managed_session(open_request(sender(), Some("somebody/elses-model")));
    let drive = async {
        while containers.spawned() == 0 {
            tokio::task::yield_now().await;
        }
        let container = containers.container(session_of(&containers)).unwrap();
        complete_session_handshake(&container).await;
    };
    let (opened, ()) = tokio::join!(open, drive);

    assert_eq!(opened.unwrap().model, "rox-chosen");
}

/// Subscribers are told of the session, and of the model anyone else's runs on.
/// The field is there either way: instances of the last release need it.
#[tokio::test]
async fn the_event_of_a_personal_bots_session_names_no_model() {
    for (personal, told) in [(true, ""), (false, "rox-chosen")] {
        let ((service, repo, containers, _announcer, _runtimes), turns) =
            harness_with_signals(PromptContextMock::default(), PromptComposerMock::default());
        if personal {
            repo.make_personal(BotId::TEST_B, sender());
        }

        let open = service.open_managed_session(open_request(sender(), None));
        let drive = async {
            while containers.spawned() == 0 {
                tokio::task::yield_now().await;
            }
            let container = containers.container(session_of(&containers)).unwrap();
            complete_session_handshake(&container).await;
        };
        let (opened, ()) = tokio::join!(open, drive);
        opened.unwrap();
        turns.lifecycle_published(1).await;

        let events = turns.lifecycle();
        let [AgentSessionLifecycleEvent::Opened(event)] = events.as_slice() else {
            panic!("one opened event: {events:#?}");
        };
        let event = AgentSessionLifecycleEvent::Opened(event.clone());
        let sent = serde_json::to_value(event).unwrap();
        assert_eq!(sent["metadata"]["model"], serde_json::json!(told));
    }
}

#[tokio::test]
async fn a_personal_bot_opens_for_nobody_but_its_owner() {
    let (service, repo, containers, _, _) = harness();
    repo.make_personal(BotId::TEST_B, sender());

    let refused = service
        .open_managed_session(open_request(staff_sender(), None))
        .await;

    assert!(matches!(refused, Err(AgentSessionError::Forbidden)));
    assert_eq!(containers.spawned(), 0);
}

/// Edit access to a shared session lets others stop its turn, but the bot acts
/// with its owner's access, so only they prompt it or change what waits.
#[tokio::test]
async fn only_its_owner_drives_a_personal_bots_session() {
    let ((service, repo, containers, _announcer, _runtimes), _turns) =
        harness_with_signals(PromptContextMock::default(), PromptComposerMock::default());
    let id = AgentSessionId::new();
    let _container = session_with_a_running_turn(&service, &containers, id).await;
    let bot = repo.get(id).await.unwrap().bot_id;
    repo.make_personal(bot, sender());
    let control = |actor: RoxUserIdStr<'static>, action| ControlEvent {
        action,
        action_id: None,
        actor: Some(actor),
        context: None,
        client: None,
        prompter: agent_session_core::model::PrompterKind::User,
    };

    let queued = service
        .control_event(id, control(sender(), AgentAction::prompt("mine")))
        .await
        .expect("the owner prompts their bot");
    let refused = service
        .control_event(id, control(staff_sender(), AgentAction::prompt("theirs")))
        .await;
    assert!(matches!(refused, Err(AgentSessionError::Forbidden)));
    let refused = service
        .steer_queued_control(id, queued.action_id, Some(staff_sender()))
        .await;
    assert!(matches!(refused, Err(AgentSessionError::Forbidden)));
    assert_eq!(service.queued_controls(id).await.unwrap().len(), 1);

    service
        .control_event(id, control(staff_sender(), AgentAction::Stop))
        .await
        .expect("whoever edits the session may stop it");
}

/// Another agent's mention or assignment starts a personal bot's turn as a
/// program does, in a new session and in one that exists: it unlocks nothing
/// that needs the owner's word. The owner's own stays theirs, and any other
/// agent's turn is the person's it was asked for, as before.
#[tokio::test]
async fn an_agent_that_calls_a_personal_bot_does_not_speak_for_its_owner() {
    use agent_session_core::model::PrompterKind;
    use trigger_context::origin::{AgentActor, Caller, Lineage, TriggerOrigin};

    let person = || Caller::Person { user: sender() };
    let agent = || {
        Caller::Agent(AgentActor {
            bot: BotId::TEST_A,
            on_behalf_of: sender(),
            lineage: Lineage::Unattributed,
        })
    };
    for (personal, by, kind) in [
        (true, agent(), PrompterKind::Program),
        (true, person(), PrompterKind::User),
        (false, agent(), PrompterKind::User),
    ] {
        let ((service, repo, containers, _announcer, _runtimes), mut turns) =
            harness_with_signals(PromptContextMock::default(), PromptComposerMock::default());
        let id = AgentSessionId::new();
        let mut command = chat_open_command();
        if personal {
            repo.make_personal(command.bot_id, sender());
        }
        let SessionOrigin::Mention(mention) = &mut command.origin else {
            panic!("the fixture opens with a mention");
        };
        mention.trigger_origin = TriggerOrigin::Mentioned {
            by,
            message_id: mention.message_id,
        };
        let follow_up = DeliverAction {
            prompter: command.origin.prompter(),
            ..DeliverAction::prompt(
                AgentAction::prompt("and this"),
                Some(sender()),
                Some(command.origin.announcement()),
            )
        };

        let open = service.execute(id, HarnessCommand::Open(command));
        let drive = async {
            while containers.spawned() == 0 {
                tokio::task::yield_now().await;
            }
            let container = containers.container(session_of(&containers)).unwrap();
            complete_session_handshake(&container).await;
            container.agent().wait_for_requests(3).await;
            container
        };
        let (opened, container) = tokio::join!(open, drive);
        opened.unwrap();
        let opening = repo.turn_prompter(id).await.unwrap().unwrap();
        assert_eq!((opening.kind, opening.user), (kind, Some(sender())));

        container.agent().completes_prompt().await;
        turns.settled(id).await;
        service
            .execute(id, HarnessCommand::Deliver(follow_up.clone()))
            .await
            .unwrap();
        container.agent().wait_for_requests(4).await;
        let next = repo.turn_prompter(id).await.unwrap().unwrap();
        assert_eq!(next.action_id, follow_up.id);
        assert_eq!((next.kind, next.user), (kind, Some(sender())));
    }
}

#[tokio::test]
async fn only_a_personal_bots_session_wants_its_owner_in_person() {
    use agent_session_core::ports::PersonalBotSessions;

    let ((service, repo, containers, _announcer, _runtimes), _turns) =
        harness_with_signals(PromptContextMock::default(), PromptComposerMock::default());
    let id = AgentSessionId::new();
    let _container = session_with_a_running_turn(&service, &containers, id).await;
    service.ensure_may_answer(id, false).await.unwrap();

    repo.make_personal(repo.get(id).await.unwrap().bot_id, sender());
    assert!(matches!(
        service.ensure_may_answer(id, false).await,
        Err(AgentSessionError::Forbidden)
    ));
    service.ensure_may_answer(id, true).await.unwrap();
}
