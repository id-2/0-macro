//! A prompt's one-turn options belong to that prompt alone. They wait with it
//! in the stored queue, never reach a prompt beside it or one typed in another
//! tab, leave with it when it is withdrawn, and are checked again when the
//! prompt dispatches.

use super::*;
use agent_runtime_protocol_core::action::{PromptReasoningEffort, PromptTurnOptions};
use agent_session_core::model::{PrompterKind, StoredQueuedAction, UiClientId};

const HIGH: PromptTurnOptions = PromptTurnOptions {
    reasoning_effort: PromptReasoningEffort::High,
};

fn prompt(text: &str, options: Option<PromptTurnOptions>) -> AgentAction {
    let mut action = AgentAction::prompt(text);
    let AgentAction::Prompt(prompt) = &mut action else {
        unreachable!("a prompt action");
    };
    prompt.turn_options = options;
    action
}

/// A prompt a person typed into the session from the tab numbered `tab`.
fn typed(action: AgentAction, actor: RoxUserIdStr<'static>, tab: u128) -> DeliverAction {
    DeliverAction {
        id: AgentActionId::mint(),
        action,
        actor: Some(actor),
        announce: None,
        context: None,
        client: Some(UiClientId::from_uuid(Uuid::from_u128(tab))),
        prompter: PrompterKind::User,
    }
}

/// Each stored row's text, options and tab, in queue order.
fn stored_rows(
    rows: &[StoredQueuedAction],
) -> Vec<(String, Option<PromptTurnOptions>, Option<UiClientId>)> {
    rows.iter()
        .map(|row| match &row.action {
            AgentAction::Prompt(prompt) => (prompt.prompt.clone(), prompt.turn_options, row.client),
            other => panic!("expected a prompt, got {other:?}"),
        })
        .collect()
}

#[tokio::test]
async fn queued_one_turn_options_stay_on_their_own_prompt() {
    let (service, repo, containers, _announcer, _runtimes) = harness();
    let id = disconnected_in_memory_session(&repo, &containers).await;
    let owner = mention_origin(&open_command()).sender.clone();
    // A turn is running, so every prompt below waits behind it.
    service.inner.busy.admit(id);

    let careful = typed(prompt("think it through", Some(HIGH)), owner.clone(), 1);
    let plain = typed(prompt("then summarize", None), owner.clone(), 2);
    let withdrawn = typed(prompt("never mind", Some(HIGH)), owner.clone(), 1);
    for command in [&careful, &plain, &withdrawn] {
        assert_eq!(
            service
                .execute_here(id, HarnessCommand::Deliver(command.clone()))
                .await
                .unwrap(),
            CommandOutcome::Queued
        );
    }

    // Neither another person on the session nor a program acting for its
    // owner may attach the option, so it cannot widen anyone's turn.
    let mut program = typed(prompt("for the owner", Some(HIGH)), owner.clone(), 2);
    program.prompter = PrompterKind::Program;
    for refused in [
        typed(prompt("me too", Some(HIGH)), staff_sender(), 2),
        program,
    ] {
        assert!(matches!(
            service
                .execute_here(id, HarnessCommand::Deliver(refused))
                .await,
            Err(HarnessError::Session(AgentSessionError::Forbidden))
        ));
    }

    // Withdrawing a queued prompt takes its option with it.
    service
        .remove_queued_control(id, withdrawn.id, Some(owner))
        .await
        .unwrap();

    assert_eq!(
        stored_rows(&repo.list_queued_actions(id).await.unwrap()),
        [
            ("think it through".to_owned(), Some(HIGH), careful.client),
            ("then summarize".to_owned(), None, plain.client),
        ]
    );
}

#[tokio::test]
async fn a_stored_one_turn_option_is_checked_again_when_it_dispatches() {
    let (service, repo, containers, _announcer, _runtimes) = harness();
    let id = disconnected_in_memory_session(&repo, &containers).await;
    let owner = mention_origin(&open_command()).sender.clone();
    // Rows the acceptance checks never saw, read back from the store after a
    // restart: someone other than the owner asking for a deeper turn, and a
    // program asking for one in the owner's name.
    let foreign = typed(prompt("think harder for me", Some(HIGH)), staff_sender(), 1);
    let mut program = typed(prompt("think harder for them", Some(HIGH)), owner, 1);
    program.prompter = PrompterKind::Program;
    let rows = [&foreign, &program].map(|command| StoredQueuedAction {
        action_id: command.id,
        action: command.action.clone(),
        actor: command.actor.clone(),
        created_at: chrono::Utc::now(),
        announce: None,
        announced_message_id: None,
        context: None,
        client: command.client,
        prompter: command.prompter,
    });
    repo.replace_queued_actions(id, &rows).await.unwrap();

    // The running turn ends, and the stored prompts are next in line.
    service.inner.busy.admit(id);
    service
        .execute_here(
            id,
            HarnessCommand::Turn(TurnSignal::TurnEnded {
                notification_noop: false,
                turn: agent_fold_core::model::TurnId(0),
                action_id: None,
                stop: agent_fold_core::model::StopReason::EndTurn,
                last_text: None,
            }),
        )
        .await
        .unwrap();

    assert!(
        service.inner.prompt_composer.calls().is_empty(),
        "the refused prompt was never composed for the runtime"
    );
    assert!(repo.list_queued_actions(id).await.unwrap().is_empty());
    assert!(!service.inner.busy.is_pending(id));
    let rejected = service
        .inner
        .lifecycle_publisher
        .published()
        .into_iter()
        .filter_map(|event| match event {
            AgentSessionLifecycleEvent::CommandRejected(event) => Some(event.action_id),
            AgentSessionLifecycleEvent::TurnStarted(_) => panic!("a refused prompt started a turn"),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(rejected, [foreign.id, program.id]);
}
