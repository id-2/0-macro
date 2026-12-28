//! Ports of the support desk.

use crate::models::{SupportChannelSummary, SupportClient};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use std::{collections::HashMap, future::Future};
use uuid::Uuid;

/// A support channel whose stored name no longer matches its owner.
#[derive(Debug, Clone)]
pub struct SupportChannelName {
    /// Channel id.
    pub channel_id: Uuid,
    /// Stored channel name.
    pub stored: String,
    /// The workspace or person now.
    pub client: SupportClient,
}

/// Storage of support channels.
pub trait SupportRepo: Send + Sync + 'static {
    /// Every support channel in use, most recently active first,
    /// with `operator`'s unread counts.
    fn list_channels(
        &self,
        support_user: &RoxUserIdStr<'_>,
        operator: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<Vec<SupportChannelSummary>>> + Send;

    /// Whether it is the support channel of a person or an active workspace.
    fn is_support_channel(
        &self,
        channel_id: Uuid,
    ) -> impl Future<Output = anyhow::Result<bool>> + Send;

    /// The support channel `user` is an active participant of: their
    /// workspace's, else their own.
    fn channel_of_member(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<Option<Uuid>>> + Send;

    /// Active participants of a channel.
    fn participants(
        &self,
        channel_id: Uuid,
    ) -> impl Future<Output = anyhow::Result<Vec<RoxUserIdStr<'static>>>> + Send;

    /// Move an operator's read position forward to now.
    fn mark_read(
        &self,
        channel_id: Uuid,
        operator: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;

    /// Record which operator wrote a reply.
    fn record_reply(
        &self,
        message_id: Uuid,
        operator: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;

    /// Create the support account unless it exists. Nobody can sign in to it:
    /// it has no credentials. Returns whether it was created.
    fn ensure_account(
        &self,
        user: &RoxUserIdStr<'_>,
        name: &str,
    ) -> impl Future<Output = anyhow::Result<bool>> + Send;

    /// Active workspaces, and people who belong to none, without a support
    /// channel: at most `limit` of each. `staff` are the accounts that answer
    /// and need no channel of their own.
    fn clients_without_channel(
        &self,
        staff: &[RoxUserIdStr<'static>],
        limit: i64,
    ) -> impl Future<Output = anyhow::Result<Vec<SupportClient>>> + Send;

    /// Create the client's channel, owned by the support user and joined by
    /// the client's people. Returns `None` when it already has one.
    fn create_channel(
        &self,
        client: &SupportClient,
        support_user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<Option<Uuid>>> + Send;

    /// Give support and the people each channel is for an open seat in it.
    /// Returns the seats opened.
    fn add_missing_members(
        &self,
        support_user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Stored names of all support channels with their owners.
    fn channel_names(&self)
    -> impl Future<Output = anyhow::Result<Vec<SupportChannelName>>> + Send;

    /// Rename a channel.
    fn rename_channel(
        &self,
        channel_id: Uuid,
        name: &str,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;
}

/// Connection state of people, whatever workspace they belong to.
pub trait PresenceReader: Send + Sync + 'static {
    /// When each person was last connected; people never seen are left out.
    /// `None` when presence is not available at all.
    fn last_online(
        &self,
        users: &[RoxUserIdStr<'static>],
    ) -> impl Future<Output = anyhow::Result<Option<HashMap<String, DateTime<Utc>>>>> + Send;
}
