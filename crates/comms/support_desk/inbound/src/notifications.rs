//! Sends what support would be notified about to the people behind it.

#[cfg(test)]
mod test;

use channels_core::{
    ports::ChannelNotificationSender,
    side_effects::{ChannelNotificationEffect, NotificationSender},
};
use rox_user_id::user_id::RoxUserIdStr;
use std::collections::HashSet;
use support_desk_core::{
    ports::{PresenceReader, SupportRepo},
    service::SupportDeskService,
};
use uuid::Uuid;

/// A channel notification sender that addresses operators in support channels.
pub struct SupportNotificationSender<N, R, P> {
    inner: N,
    desk: SupportDeskService<R, P>,
}

impl<N, R, P> SupportNotificationSender<N, R, P> {
    /// Wrap the sender every other channel uses.
    pub fn new(inner: N, desk: SupportDeskService<R, P>) -> Self {
        Self { inner, desk }
    }
}

impl<N: Clone, R, P> Clone for SupportNotificationSender<N, R, P>
where
    SupportDeskService<R, P>: Clone,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            desk: self.desk.clone(),
        }
    }
}

/// The people a message effect addresses, with its channel and author. Effects
/// about joining and reactions stay with the support account.
fn addressed(
    effect: &mut ChannelNotificationEffect,
) -> Option<(
    Uuid,
    Option<RoxUserIdStr<'static>>,
    &mut HashSet<RoxUserIdStr<'static>>,
)> {
    let author = |sender: &NotificationSender| sender.as_user().cloned();
    match effect {
        ChannelNotificationEffect::UserMention {
            mention,
            recipient_ids,
        }
        | ChannelNotificationEffect::DocumentMention {
            mention,
            recipient_ids,
            ..
        } => Some((mention.channel_id, author(&mention.sender), recipient_ids)),
        ChannelNotificationEffect::Reply {
            channel_id,
            sender,
            recipient_ids,
            ..
        }
        | ChannelNotificationEffect::ChannelMessage {
            channel_id,
            sender,
            recipient_ids,
            ..
        } => Some((*channel_id, author(sender), recipient_ids)),
        _ => None,
    }
}

impl<N, R, P> ChannelNotificationSender for SupportNotificationSender<N, R, P>
where
    N: ChannelNotificationSender,
    R: SupportRepo,
    P: PresenceReader,
{
    type Err = N::Err;

    async fn send(&self, mut effect: ChannelNotificationEffect) -> Result<(), Self::Err> {
        if let Some((channel_id, sender, recipients)) = addressed(&mut effect) {
            *recipients = self
                .desk
                .notified(channel_id, sender.as_ref(), std::mem::take(recipients))
                .await;
        }
        self.inner.send(effect).await
    }
}
