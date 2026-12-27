//! A personal bot's post starts another agent only when its owner approved it.

use super::*;
use crate::{
    context::MockDiscussionReader,
    processing::{MockChannelTypeLookup, TriggerInput, process_message_event},
};
use channels_core::models::ChannelType;
use rox_event_broker_core::{EventBrokerError, RoxEvent, RoxEventBroker};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts the agents a post started.
#[derive(Default)]
struct Started(AtomicUsize);

impl RoxEventBroker for Started {
    fn send_event<E: RoxEvent + ?Sized>(
        &self,
        _: &E,
    ) -> std::result::Result<
        tokio::task::JoinHandle<std::result::Result<(), EventBrokerError>>,
        EventBrokerError,
    > {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(tokio::spawn(async { Ok(()) }))
    }
}

/// How many agents a post of TEST_B, `personal` or not or not known, starts by
/// mentioning TEST_A. TEST_B was deleted since.
async fn started(personal: Option<bool>, owner_approved: bool) -> usize {
    let mut bots = MockAgentBotLookup::new();
    bots.expect_get_agent().returning(|id| {
        let agent = (id != BotId::TEST_B).then(|| private_agent(id));
        Box::pin(async { Ok(agent) })
    });
    bots.expect_is_personal()
        .returning(move |_| Box::pin(async move { Ok(personal) }));
    let mut sessions = MockAgentSessionRepo::new();
    sessions
        .expect_find_for_thread()
        .returning(|_, _| Box::pin(async { Ok(ThreadSession::None) }));
    let (replies, judge) = no_implicit();
    let mut kinds = MockChannelTypeLookup::new();
    kinds
        .expect_channel_type()
        .returning(|_| Box::pin(async { Ok(Some(ChannelType::Private)) }));
    let mut discussions = MockDiscussionReader::new();
    discussions.expect_discussion().returning(|_, _| {
        Box::pin(async { Err(AgentSessionError::Unknown(anyhow::anyhow!("not read"))) })
    });
    let broker = Started::default();
    let input = TriggerInput {
        posted: MessagePostedMetadata {
            sender: ChannelSender::new_from_bot(BotId::TEST_B),
            triggered_by: Some(user().as_ref().to_owned()),
            ..message(vec![mention_of(BotId::TEST_A)])
        },
        channel_type: None,
        owner_approved,
    };
    process_message_event(
        &service(sessions, bots, replies, judge),
        &broker,
        &kinds,
        &discussions,
        &input,
    )
    .await
    .unwrap();
    broker.0.load(Ordering::SeqCst)
}

#[tokio::test]
async fn a_personal_bots_mention_of_an_agent_needs_its_owners_approval() {
    assert_eq!(started(Some(true), false).await, 0);
    assert_eq!(started(Some(true), true).await, 1);
    // Nobody can tell whose limits an unknown bot had.
    assert_eq!(started(None, false).await, 0);
    // Any other agent hands work on as before.
    assert_eq!(started(Some(false), false).await, 1);
}
