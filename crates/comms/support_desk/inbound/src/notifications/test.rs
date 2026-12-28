use super::*;
use channels_core::models::{ChannelMetadata, ChannelType};
use std::sync::{Arc, Mutex};
use support_desk_core::{
    models::{SupportChannelSummary, SupportClient, SupportSettings},
    ports::SupportChannelName,
    service::NoPresence,
};

const SUPPORT_CHANNEL: Uuid = Uuid::from_u128(1);

fn user(name: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email(&format!("{name}@example.com")).unwrap()
}

struct Repo;

impl SupportRepo for Repo {
    async fn list_channels(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Vec<SupportChannelSummary>> {
        unreachable!()
    }
    async fn is_support_channel(&self, channel_id: Uuid) -> anyhow::Result<bool> {
        Ok(channel_id == SUPPORT_CHANNEL)
    }
    async fn channel_of_member(&self, _: &RoxUserIdStr<'_>) -> anyhow::Result<Option<Uuid>> {
        unreachable!()
    }
    async fn participants(&self, _: Uuid) -> anyhow::Result<Vec<RoxUserIdStr<'static>>> {
        unreachable!()
    }
    async fn mark_read(&self, _: Uuid, _: &RoxUserIdStr<'_>) -> anyhow::Result<()> {
        unreachable!()
    }
    async fn record_reply(&self, _: Uuid, _: &RoxUserIdStr<'_>) -> anyhow::Result<()> {
        unreachable!()
    }
    async fn ensure_account(&self, _: &RoxUserIdStr<'_>, _: &str) -> anyhow::Result<bool> {
        unreachable!()
    }
    async fn clients_without_channel(
        &self,
        _: &[RoxUserIdStr<'static>],
        _: i64,
    ) -> anyhow::Result<Vec<SupportClient>> {
        unreachable!()
    }
    async fn create_channel(
        &self,
        _: &SupportClient,
        _: &RoxUserIdStr<'_>,
    ) -> anyhow::Result<Option<Uuid>> {
        unreachable!()
    }
    async fn add_missing_members(&self, _: &RoxUserIdStr<'_>) -> anyhow::Result<u64> {
        unreachable!()
    }
    async fn channel_names(&self) -> anyhow::Result<Vec<SupportChannelName>> {
        unreachable!()
    }
    async fn rename_channel(&self, _: Uuid, _: &str) -> anyhow::Result<()> {
        unreachable!()
    }
}

#[derive(Clone, Default)]
struct Sent(Arc<Mutex<Vec<ChannelNotificationEffect>>>);

impl ChannelNotificationSender for Sent {
    type Err = anyhow::Error;
    async fn send(&self, effect: ChannelNotificationEffect) -> Result<(), Self::Err> {
        self.0.lock().unwrap().push(effect);
        Ok(())
    }
}

async fn recipients_of_message_in(channel_id: Uuid) -> HashSet<RoxUserIdStr<'static>> {
    let sent = Sent::default();
    let desk = SupportDeskService::new(
        Some(SupportSettings {
            support_user: user("support"),
            operators: HashSet::from([user("olga")]),
        }),
        Repo,
        NoPresence,
    );
    SupportNotificationSender::new(sent.clone(), desk)
        .send(ChannelNotificationEffect::ChannelMessage {
            channel_id,
            message_id: Uuid::nil(),
            sender: NotificationSender::User(user("ann")),
            message_content: "question".into(),
            has_attachments: false,
            metadata: ChannelMetadata {
                channel_type: ChannelType::Team,
                channel_name: "support".into(),
                named: true,
            },
            sender_profile_picture_url: None,
            recipient_ids: HashSet::from([user("support"), user("ben")]),
            mention_fallback_ids: HashSet::new(),
        })
        .await
        .unwrap();
    let effect = sent.0.lock().unwrap().pop().unwrap();
    let ChannelNotificationEffect::ChannelMessage { recipient_ids, .. } = effect else {
        panic!("the effect changed its kind")
    };
    recipient_ids
}

#[tokio::test]
async fn a_question_reaches_the_operators() {
    assert_eq!(
        recipients_of_message_in(SUPPORT_CHANNEL).await,
        HashSet::from([user("olga"), user("ben")])
    );
}

#[tokio::test]
async fn other_channels_keep_their_recipients() {
    assert_eq!(
        recipients_of_message_in(Uuid::from_u128(2)).await,
        HashSet::from([user("support"), user("ben")])
    );
}
