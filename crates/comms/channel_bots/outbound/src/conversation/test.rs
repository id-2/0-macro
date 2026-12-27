use super::*;
use messages_core::ports::MessageChange;
use std::sync::Mutex;

#[derive(Clone, Default)]
struct Delivery(Arc<Mutex<Vec<MessageEvent>>>);
impl MessageEventPublisher for Delivery {
    async fn publish(&self, event: MessageEvent) -> Result<(), rootcause::Report> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

/// The one personal bot.
struct Personal(bot_id::BotId);

#[async_trait]
impl PersonalBots for Personal {
    async fn is_personal(&self, bot: bot_id::BotId) -> Result<bool, rootcause::Report> {
        Ok(bot == self.0)
    }
}

/// A publisher over `triggers` for which only [`PERSONAL`] is personal.
fn local(triggers: tokio::sync::mpsc::UnboundedSender<MessagePostedMetadata>) -> LocalBotPublisher {
    LocalBotPublisher::new(
        triggers,
        Arc::new(Personal(bot_id::BotId::new_from_uuid(PERSONAL))),
    )
}

const PERSONAL: uuid::Uuid = uuid::Uuid::from_u128(0xb0);

/// The built-in responder has its owner's access and none of the bot's limits,
/// so a personal bot's post wakes it only when its owner approved the post.
#[tokio::test]
async fn a_personal_bots_post_wakes_the_responder_only_when_approved() {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let publisher = local(sender);
    let other = uuid::Uuid::from_u128(0xb1);
    for (bot, approved, wakes) in [
        (PERSONAL, false, false),
        (PERSONAL, true, true),
        (other, false, true),
    ] {
        let mut event = posted(MessageParent::parse("document", "doc").unwrap(), true);
        let MessageChange::Posted { message, .. } = &mut event.change else {
            unreachable!("a post")
        };
        message.triggered_by = Some("macro|person@example.com".to_owned());
        message.sender_id =
            channel_sender::ChannelSender::new_from_bot(bot_id::BotId::new_from_uuid(bot));
        event.actor = message.sender_id.as_ref().to_owned();
        agent_attribution::context::with_owner_approval(approved, publisher.publish(event))
            .await
            .unwrap();
        assert_eq!(receiver.try_recv().is_ok(), wakes, "{bot} {approved}");
    }
}

fn posted(parent: MessageParent, bot: bool) -> MessageEvent {
    let mut message = message(1, None, "@macro explain this");
    message.parent = parent.clone();
    if bot {
        message.sender_id = channel_sender::ChannelSender::new_from_bot(bot_id::ROX_AI_BOT_ID);
    }
    MessageEvent {
        parent,
        actor: message.sender_id.as_ref().to_owned(),
        nonce: None,
        change: MessageChange::Posted {
            notification_policy: Default::default(),
            message,
            mentions: vec![],
        },
    }
}
#[tokio::test]
async fn user_posts_dispatch_once_and_unattributed_bot_responses_never_reenter() {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let delivery = Delivery::default();
    let publisher = messages_core::effects::MessageEffects::new(
        messages_core::ports::NoMessageEventPublisher,
        local(sender),
        delivery.clone(),
    );
    for parent in [
        MessageParent::Channel(uuid::Uuid::from_u128(900)),
        MessageParent::parse("document", "doc").unwrap(),
        MessageParent::Call(uuid::Uuid::from_u128(1)),
    ] {
        publisher
            .publish(posted(parent.clone(), false))
            .await
            .unwrap();
        assert_eq!(receiver.try_recv().unwrap().parent, parent);
        assert!(receiver.try_recv().is_err());
        publisher.publish(posted(parent, true)).await.unwrap();
        assert!(receiver.try_recv().is_err());
    }
    assert_eq!(delivery.0.lock().unwrap().len(), 6);
}
#[tokio::test]
async fn closed_agent_receiver_does_not_suppress_realtime_and_notification_delivery() {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    drop(receiver);
    let delivery = Delivery::default();
    let publisher = messages_core::effects::MessageEffects::new(
        messages_core::ports::NoMessageEventPublisher,
        local(sender),
        delivery.clone(),
    );
    assert!(
        publisher
            .publish(posted(
                MessageParent::parse("document", "doc").unwrap(),
                false
            ))
            .await
            .is_err()
    );
    assert_eq!(delivery.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn attributed_posts_and_completed_replies_reach_the_local_detector() {
    use {
        messages_core::models::PatchMessageNotificationPolicy, messages_core::models::SimpleMention,
    };
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let publisher = local(sender);
    let mut message = message(2, Some(uuid::Uuid::from_u128(1)), "@macro help");
    message.triggered_by = Some(message.sender_id.as_ref().to_owned());
    message.sender_id = channel_sender::ChannelSender::new_from_bot(bot_id::CURSOR_BOT_ID);
    let mentions = vec![SimpleMention {
        entity_type: "bot".into(),
        entity_id: bot_id::ROX_AI_BOT_ID.into_storage_id().to_string(),
    }];
    for change in [
        MessageChange::Posted {
            message: message.clone(),
            mentions: mentions.clone(),
            notification_policy: Default::default(),
        },
        MessageChange::Edited {
            message: message.clone(),
            mentions,
            notification_policy: PatchMessageNotificationPolicy::NotifyAsPostedMessage,
            previous_attachments: vec![],
        },
    ] {
        publisher
            .publish(MessageEvent {
                parent: message.parent.clone(),
                actor: message.sender_id.as_ref().to_owned(),
                nonce: None,
                change,
            })
            .await
            .unwrap();
        assert_eq!(receiver.try_recv().unwrap().sender, message.sender_id);
        assert!(receiver.try_recv().is_err());
    }
}

fn message(id: u128, thread: Option<uuid::Uuid>, body: &str) -> messages_core::models::Message {
    let user: rox_user_id::user_id::RoxUserIdStr<'static> =
        "macro|person@example.com".to_string().try_into().unwrap();
    messages_core::models::Message {
        kind: messages_core::models::MessageKind::Message,
        id: uuid::Uuid::from_u128(id),
        parent: MessageParent::parse("document", "discussion-document").unwrap(),
        thread_id: thread,
        sender_id: channel_sender::ChannelSender::new_from_user(user),
        bot_profile: None,
        mentions: vec![],
        guest_name: None,
        imported_author: None,
        triggered_via: None,
        triggered_by: None,
        content: body.into(),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
        edited_at: None,
        deleted_at: None,
        attachments: vec![],
        reactions: vec![],
    }
}
