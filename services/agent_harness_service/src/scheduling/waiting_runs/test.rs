use std::sync::Mutex;

use agent_runtime_protocol_core::action::AgentActionId;
use agent_session_core::model::{AgentSessionId, SandboxSize};
use agent_session_core::ports::{AcceptedControl, QueuedControl};
use bot_id::BotId;
use entity_registry_core::OwnedPurgeOutcome;
use rox_user_id::user_id::RoxUserIdStr;

use super::*;

type SessionResult<T> = Result<T, AgentSessionError>;

/// Takes every prompt, into the queue when `queues`.
#[derive(Default)]
struct Controls {
    queues: bool,
    sent: Mutex<Vec<ControlEvent>>,
    removed: Mutex<Vec<AgentActionId>>,
}

impl AgentSessionNotificationRecipient for Controls {
    async fn control_event(
        &self,
        _: AgentSessionId,
        event: ControlEvent,
    ) -> SessionResult<AcceptedControl> {
        let action_id = event.action_id.unwrap();
        self.sent.lock().unwrap().push(event);
        Ok(AcceptedControl {
            action_id,
            disposition: match self.queues {
                true => ControlDisposition::Queued,
                false => ControlDisposition::Sent,
            },
        })
    }
    async fn remove_queued_control(
        &self,
        _: AgentSessionId,
        action_id: AgentActionId,
        _: Option<RoxUserIdStr<'static>>,
    ) -> SessionResult<()> {
        self.removed.lock().unwrap().push(action_id);
        Ok(())
    }
    async fn queued_controls(&self, _: AgentSessionId) -> SessionResult<Vec<QueuedControl>> {
        unimplemented!()
    }
    async fn delete_user_sessions(&self, _: RoxUserIdStr<'static>) -> SessionResult<()> {
        unimplemented!()
    }
    async fn session_deleted(&self, _: AgentSessionId) -> SessionResult<()> {
        unimplemented!()
    }
    async fn purge_owned_session(
        &self,
        _: AgentSessionId,
        _: &model_owner::Owner,
    ) -> SessionResult<OwnedPurgeOutcome> {
        unimplemented!()
    }
    async fn edit_queued_control(
        &self,
        _: AgentSessionId,
        _: AgentActionId,
        _: String,
        _: Option<RoxUserIdStr<'static>>,
        _: agent_session_core::control::ControlPrincipal,
    ) -> SessionResult<()> {
        unimplemented!()
    }
    async fn steer_queued_control(
        &self,
        _: AgentSessionId,
        _: AgentActionId,
        _: Option<RoxUserIdStr<'static>>,
    ) -> SessionResult<()> {
        unimplemented!()
    }
    async fn set_sandbox_size(&self, _: AgentSessionId, _: SandboxSize) -> SessionResult<()> {
        unimplemented!()
    }
    async fn session_harness(
        &self,
        _: AgentSessionId,
    ) -> SessionResult<Option<harness_id::HarnessId>> {
        unimplemented!()
    }
    async fn runs_personal_bot(&self, _: AgentSessionId) -> SessionResult<bool> {
        unimplemented!()
    }
}

/// The bot is told where and how it ended, never what its owner typed or where
/// their screen is.
#[test]
fn a_conversation_is_told_how_the_owners_turn_in_the_browser_ended() {
    let told_of = |id: &str, end| {
        browser_prompt(&EndedRequest {
            id: id.to_owned(),
            owner: RoxUserIdStr::parse_from_str("macro|owner@rox.one").unwrap(),
            bot: BotId::TEST_A,
            agent_session: uuid::Uuid::nil(),
            site: "example.com".to_owned(),
            end,
        })
    };
    let told = |end| told_of("request-1", end);
    let watched = told_of("watch-1", RequestEnd::Completed);
    assert!(watched.contains("watches your browser on example.com now"));
    let unwatched = told_of("watch-1", RequestEnd::Interrupted);
    assert!(unwatched.contains("closed before the owner came to watch"));
    let done = told(RequestEnd::Completed);
    assert!(done.contains("example.com") && done.contains("the browser is yours again"));
    assert!(told(RequestEnd::Cancelled).contains("won't do it"));
    assert!(told(RequestEnd::Interrupted).contains("closed before they were done"));
}

/// A queued prompt loses its binding, so a sponsored one is taken back; any
/// other may wait its turn.
#[tokio::test]
async fn a_sponsored_answer_carries_its_payers_binding_and_never_waits_in_the_queue() {
    for (queues, sponsored, refused) in [
        (false, true, false),
        (true, true, true),
        (true, false, false),
    ] {
        let sessions = ControlledSessions(Controls {
            queues,
            ..Controls::default()
        });
        let to = RoutineSessionAction {
            owner: RoxUserIdStr::parse_from_str("macro|owner@rox.one").unwrap(),
            bot_id: BotId::TEST_A,
            session_id: AgentSessionId::TEST_A,
            action_id: AgentActionId::mint(),
        };
        let binding = sponsored.then(|| SponsorshipBindingToken::new("binding"));

        let result = sessions.reply(to.clone(), "approved".into(), binding).await;

        let sent = sessions.0.sent.lock().unwrap();
        let bound = sent[0].action.sponsorship_binding();
        assert_eq!(
            bound.map(SponsorshipBindingToken::expose_secret),
            sponsored.then_some("binding")
        );
        let refusal = result.err().map(|error| error.downcast().unwrap());
        assert_eq!(
            refusal,
            refused.then_some(RoutineSessionError::SponsoredQueueRefused)
        );
        let removed: Vec<_> = refused.then_some(to.action_id).into_iter().collect();
        assert_eq!(*sessions.0.removed.lock().unwrap(), removed);
    }
}
