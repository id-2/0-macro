//! Social relationships, personal contact book, mutual friendships, account blocks,
//! direct-message policies, published channel subscriptions, and abuse reports (RX-08).
//!
//! # Security & privacy invariants
//! - **Private personal contact book**: `nickname`, `private_note`, `tags`, and
//!   `is_favorite` belong exclusively to `owner_account_id` and are never returned to
//!   `target_account_id` or any third party. Adding someone to a personal contact book
//!   does not create a friendship and does not weaken the target's [`DmPolicy`].
//! - **Canonical mutual friendships**: stored once per unordered pair
//!   `(account_low, account_high)` with `account_low < account_high`. Cross-requests
//!   automatically promote the existing pending row to [`FriendshipStatus::Accepted`]
//!   instead of creating duplicates. Third parties cannot mutate another pair's state.
//! - **Blocks override every rule**: `is_blocked_either_way(a, b)` is enforced first on
//!   the server for friend requests, DM opens/sends (including previously existing active
//!   DM threads), notifications, contact book writes, and channel subscriptions.
//! - **No external login email leakage**: every social response projects accounts through
//!   [`SocialAccountSummary`], which contains only opaque `account_id`, public `handle`,
//!   `display_name`, `avatar_url`, and optional `rox_email` (only when `show_rox_email` is
//!   enabled). External login emails are never serialized, returned, or searched.

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use macro_user_id::handle::ROX_MAIL_DOMAIN;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, RwLock};
use thiserror::Error;
use uuid::Uuid;

const MAX_NICKNAME_LEN: usize = 120;
const MAX_PRIVATE_NOTE_LEN: usize = 2000;
const MAX_TAGS_COUNT: usize = 20;
const MAX_TAG_LEN: usize = 40;
const MAX_BLOCK_REASON_LEN: usize = 500;
const MAX_REPORT_CATEGORY_LEN: usize = 64;
const MAX_REPORT_SUMMARY_LEN: usize = 1000;
const MAX_DM_BODY_LEN: usize = 4000;
const MAX_SEARCH_QUERY_BYTES: usize = 128;
const MIN_SEARCH_QUERY_CHARS: usize = 2;
const DEFAULT_SEARCH_LIMIT: usize = 20;
const MAX_SEARCH_LIMIT: usize = 50;
const DEFAULT_REPORT_QUEUE_LIMIT: usize = 50;
const MAX_REPORT_QUEUE_LIMIT: usize = 200;

/// Fixed UUIDv5 namespace for deterministic single-pair DM thread identifiers.
const DM_THREAD_NAMESPACE: Uuid = Uuid::from_bytes([
    0x6f, 0x9b, 0x41, 0x2c, 0x8e, 0x3a, 0x4d, 0x71, 0x9a, 0x52, 0x1c, 0x7e, 0x40, 0x88, 0xb3, 0x01,
]);

/// Boxed `Send` future returned by [`SocialStore`] and auth resolver methods.
pub type SocialFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, SocialError>> + Send + 'a>>;

/// Errors returned by the RX-08 social domain service and adapters.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SocialError {
    /// Request lacks a verified caller identity.
    #[error("unauthorized")]
    Unauthorized,
    /// Caller is not allowed to view or mutate the targeted resource.
    #[error("forbidden")]
    Forbidden,
    /// Either account has blocked the other; blocks override all social rules.
    #[error("interaction is blocked")]
    Blocked,
    /// Requested social record or published channel was not found.
    #[error("not found")]
    NotFound,
    /// Caller supplied malformed or out-of-range input.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Requested state transition is not valid for the current relationship state.
    #[error("invalid state: {0}")]
    InvalidState(String),
    /// Direct message was rejected by the recipient's [`DmPolicy`].
    #[error("direct message not allowed: {0:?}")]
    DmNotAllowed(DmDenyReason),
    /// Sender already sent an initial DM request and must wait for recipient acceptance.
    #[error("direct message request is pending recipient approval")]
    DmRequestPending,
    /// Caller exceeded the anti-spam or anti-enumeration rate limit.
    #[error("rate limit exceeded for {action:?}; retry after {retry_after_secs}s")]
    RateLimited {
        /// Action category that exceeded its quota.
        action: SocialRateLimitAction,
        /// Minimum seconds until another request is permitted.
        retry_after_secs: u64,
    },
    /// Underlying persistence failure.
    #[error("storage error: {0}")]
    Storage(String),
}

/// Orders two distinct account IDs into `(account_low, account_high)` with
/// `account_low < account_high`.
pub fn canonical_account_pair(a: Uuid, b: Uuid) -> Result<(Uuid, Uuid), SocialError> {
    if a == b {
        return Err(SocialError::InvalidInput(
            "cannot perform social action targeting self".to_owned(),
        ));
    }
    if a < b { Ok((a, b)) } else { Ok((b, a)) }
}

/// Computes the deterministic single DM thread ID for an unordered account pair.
///
/// Reversing `a` and `b` always produces the exact same UUID, preventing duplicate
/// direct-message threads for the same pair of accounts.
pub fn deterministic_dm_thread_id(a: Uuid, b: Uuid) -> Result<Uuid, SocialError> {
    let (low, high) = canonical_account_pair(a, b)?;
    let mut material = [0u8; 32];
    material[..16].copy_from_slice(low.as_bytes());
    material[16..].copy_from_slice(high.as_bytes());
    Ok(Uuid::new_v5(&DM_THREAD_NAMESPACE, &material))
}

/// Public visibility of an account profile (`public_profiles.visibility`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialProfileVisibility {
    /// Hidden from public search (default).
    #[default]
    Private,
    /// Discoverable by public handle or display name.
    Public,
}

impl SocialProfileVisibility {
    /// Returns the PostgreSQL `visibility` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Public => "public",
        }
    }

    /// Parses the PostgreSQL `visibility` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "private" => Ok(Self::Private),
            "public" => Ok(Self::Public),
            other => Err(SocialError::Storage(format!(
                "invalid profile visibility: {other}"
            ))),
        }
    }
}

/// Direct-message policy stored on `public_profiles.dm_policy`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DmPolicy {
    /// Any non-blocked Rox account may start an active DM immediately.
    Everyone,
    /// Unknown non-friends go through a message request first (default).
    #[default]
    Requests,
    /// Only mutually accepted friends may start a new DM.
    Friends,
    /// Rejects all new DM threads from any account.
    Nobody,
}

impl DmPolicy {
    /// Returns the PostgreSQL `dm_policy` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Requests => "requests",
            Self::Friends => "friends",
            Self::Nobody => "nobody",
        }
    }

    /// Parses the PostgreSQL `dm_policy` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "everyone" => Ok(Self::Everyone),
            "requests" => Ok(Self::Requests),
            "friends" => Ok(Self::Friends),
            "nobody" => Ok(Self::Nobody),
            other => Err(SocialError::Storage(format!("invalid dm_policy: {other}"))),
        }
    }
}

/// Reason why a direct-message interaction was denied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DmDenyReason {
    /// Either account has blocked the other.
    Blocked,
    /// Recipient only accepts direct messages from accepted mutual friends.
    FriendsOnly,
    /// Recipient disabled new direct messages for everyone.
    Nobody,
    /// Recipient previously declined the direct-message request.
    RequestDeclined,
    /// Account cannot open a DM with itself.
    SelfTarget,
}

/// Result of evaluating whether a sender can message a recipient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DmAccessDecision {
    /// Active DM exchange is allowed immediately.
    AllowActive,
    /// Sender must go through a single message request pending recipient approval.
    RequireMessageRequest,
    /// Direct messaging is denied for the attached reason.
    Deny(DmDenyReason),
}

/// Lifecycle state of a single-pair DM thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DmThreadState {
    /// Active two-way direct-message conversation.
    Active,
    /// Message request awaiting acceptance from the recipient.
    PendingRequest,
    /// Message request was declined by the recipient.
    Declined,
}

/// State of a canonical mutual friendship (`friendships.status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FriendshipStatus {
    /// Request sent by `initiator_account_id`, waiting on the peer.
    Pending,
    /// Mutually confirmed friendship.
    Accepted,
    /// Declined by the recipient.
    Declined,
    /// Canceled by the initiator before acceptance.
    Canceled,
    /// Previously accepted or pending friendship removed (or severed by a block).
    Removed,
}

impl FriendshipStatus {
    /// Returns the PostgreSQL `friendships.status` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Declined => "declined",
            Self::Canceled => "canceled",
            Self::Removed => "removed",
        }
    }

    /// Parses the PostgreSQL `friendships.status` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "pending" => Ok(Self::Pending),
            "accepted" => Ok(Self::Accepted),
            "declined" => Ok(Self::Declined),
            "canceled" => Ok(Self::Canceled),
            "removed" => Ok(Self::Removed),
            other => Err(SocialError::Storage(format!(
                "invalid friendship status: {other}"
            ))),
        }
    }
}

/// Allowed state-transition actions on a friendship pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FriendshipAction {
    /// Recipient accepts an incoming pending friend request.
    Accept,
    /// Recipient declines an incoming pending friend request.
    Decline,
    /// Initiator cancels an outgoing pending friend request.
    Cancel,
    /// Either participant removes an accepted mutual friendship.
    Remove,
}

/// Owner kind of a published channel (`published_channels.owner_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelOwnerKind {
    /// Personal Rox account.
    Account,
    /// Rox Team.
    Team,
}

impl ChannelOwnerKind {
    /// Returns the PostgreSQL `owner_kind` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Team => "team",
        }
    }

    /// Parses the PostgreSQL `owner_kind` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "account" => Ok(Self::Account),
            "team" => Ok(Self::Team),
            other => Err(SocialError::Storage(format!(
                "invalid channel owner_kind: {other}"
            ))),
        }
    }
}

/// Subscription policy of a published channel (`published_channels.subscription_policy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelSubscriptionPolicy {
    /// Any non-blocked authenticated account can subscribe directly.
    #[default]
    Open,
    /// Subscriptions require explicit owner approval.
    Approval,
    /// New subscriptions are closed.
    Closed,
}

impl ChannelSubscriptionPolicy {
    /// Returns the PostgreSQL `subscription_policy` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Approval => "approval",
            Self::Closed => "closed",
        }
    }

    /// Parses the PostgreSQL `subscription_policy` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "open" => Ok(Self::Open),
            "approval" => Ok(Self::Approval),
            "closed" => Ok(Self::Closed),
            other => Err(SocialError::Storage(format!(
                "invalid subscription_policy: {other}"
            ))),
        }
    }
}

/// Target object kind for an abuse report (`abuse_reports.target_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbuseTargetKind {
    /// A Rox account (`account_id`).
    Account,
    /// A Rox Team (`team_id`).
    Team,
    /// A published or internal channel (`channel_id`).
    Channel,
    /// A specific message (`message_id`).
    Message,
}

impl AbuseTargetKind {
    /// Returns the PostgreSQL `target_kind` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Team => "team",
            Self::Channel => "channel",
            Self::Message => "message",
        }
    }

    /// Parses the PostgreSQL `target_kind` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "account" => Ok(Self::Account),
            "team" => Ok(Self::Team),
            "channel" => Ok(Self::Channel),
            "message" => Ok(Self::Message),
            other => Err(SocialError::Storage(format!(
                "invalid abuse target_kind: {other}"
            ))),
        }
    }
}

/// Moderation queue status of an abuse report (`abuse_reports.status`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbuseReportStatus {
    /// Newly filed and awaiting triage.
    #[default]
    Open,
    /// Currently under moderation review.
    Reviewing,
    /// Action taken and report closed.
    Resolved,
    /// Reviewed with no action required.
    Dismissed,
}

impl AbuseReportStatus {
    /// Returns the PostgreSQL `abuse_reports.status` text representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Reviewing => "reviewing",
            Self::Resolved => "resolved",
            Self::Dismissed => "dismissed",
        }
    }

    /// Parses the PostgreSQL `abuse_reports.status` text representation.
    pub fn parse(value: &str) -> Result<Self, SocialError> {
        match value {
            "open" => Ok(Self::Open),
            "reviewing" => Ok(Self::Reviewing),
            "resolved" => Ok(Self::Resolved),
            "dismissed" => Ok(Self::Dismissed),
            other => Err(SocialError::Storage(format!(
                "invalid abuse report status: {other}"
            ))),
        }
    }
}

/// Action bucket enforced by [`SocialRateLimiter`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialRateLimitAction {
    /// Anti-enumeration quota for social search.
    Search,
    /// Anti-spam quota for outgoing friend requests.
    FriendRequest,
    /// Anti-spam quota for direct-message sends.
    DmMessage,
    /// Quota for contact-book writes.
    ContactWrite,
    /// Quota for abuse report submissions.
    AbuseReport,
    /// Quota for channel subscription actions.
    Subscription,
}

/// Notification event types subject to block enforcement and safe identity projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialNotificationKind {
    /// Peer sent a friend request.
    FriendRequestReceived,
    /// Peer accepted a friend request.
    FriendRequestAccepted,
    /// Peer initiated a direct-message request.
    DmRequestReceived,
    /// Peer sent a direct message.
    DmMessageReceived,
    /// Subscribed channel published a new post.
    ChannelPostPublished,
}

/// Internal directory record representing account metadata in storage.
///
/// Never returned directly from [`SocialService`]; all public and social surfaces project
/// accounts through [`SocialAccountSummary`] so `external_login_email` and
/// `team_memberships` are structurally excluded from every response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountDirectoryRecord {
    /// Opaque immutable account UUID.
    pub account_id: Uuid,
    /// Active normalized `@handle`, if assigned.
    pub handle: Option<String>,
    /// Public display name.
    pub display_name: Option<String>,
    /// Public avatar URL.
    pub avatar_url: Option<String>,
    /// Whether this profile is discoverable in public search.
    pub visibility: SocialProfileVisibility,
    /// Whether `<handle>@rox.one` may be shown on social cards.
    pub show_rox_email: bool,
    /// Account's direct-message intake policy.
    pub dm_policy: DmPolicy,
    /// Private external login email (NEVER projected or searchable in social APIs).
    pub external_login_email: Option<String>,
    /// Private Team memberships (NEVER projected or searchable in social APIs).
    pub team_memberships: Vec<Uuid>,
}

/// Safe allowlisted account identity returned in all social responses, search hits,
/// friend lists, DM threads, DM messages, and notifications.
///
/// Structurally omits `external_login_email`, internal auth credentials, and Team
/// memberships.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialAccountSummary {
    /// Opaque immutable Rox account identifier.
    pub account_id: Uuid,
    /// Public normalized `@handle`, if active.
    pub handle: Option<String>,
    /// Public display name, if set.
    pub display_name: Option<String>,
    /// Public avatar URL, if set.
    pub avatar_url: Option<String>,
    /// First-party `<handle>@rox.one` address, populated only when the profile is
    /// public and `show_rox_email` is true.
    pub rox_email: Option<String>,
}

impl SocialAccountSummary {
    /// Builds an allowlisted [`SocialAccountSummary`] from a directory record,
    /// intentionally discarding `external_login_email` and `team_memberships`.
    pub fn from_directory(record: &AccountDirectoryRecord) -> Self {
        let rox_email =
            if record.visibility == SocialProfileVisibility::Public && record.show_rox_email {
                record
                    .handle
                    .as_deref()
                    .map(|handle| format!("{handle}@{ROX_MAIL_DOMAIN}"))
            } else {
                None
            };

        Self {
            account_id: record.account_id,
            handle: record.handle.clone(),
            display_name: record.display_name.clone(),
            avatar_url: record.avatar_url.clone(),
            rox_email,
        }
    }

    /// Creates a minimal opaque summary containing only `account_id`.
    pub fn opaque(account_id: Uuid) -> Self {
        Self {
            account_id,
            handle: None,
            display_name: None,
            avatar_url: None,
            rox_email: None,
        }
    }
}

/// Persisted row in `contact_book_entries`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactBookEntry {
    /// Account that owns this private entry.
    pub owner_account_id: Uuid,
    /// Account referenced by this private entry.
    pub target_account_id: Uuid,
    /// Owner-private custom nickname.
    pub nickname: Option<String>,
    /// Owner-private note about the target.
    pub private_note: Option<String>,
    /// Owner-private labels/tags.
    pub tags: Vec<String>,
    /// Owner-private favorite flag.
    pub is_favorite: bool,
    /// Timestamp when the entry was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp when the entry was last updated.
    pub updated_at: DateTime<Utc>,
}

/// Input payload for creating or updating a personal contact book entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertContactBookInput {
    /// Optional owner-private nickname.
    pub nickname: Option<String>,
    /// Optional owner-private note.
    pub private_note: Option<String>,
    /// Owner-private tags (deduplicated and trimmed).
    #[serde(default)]
    pub tags: Vec<String>,
    /// Whether this contact is pinned as a favorite.
    #[serde(default)]
    pub is_favorite: bool,
}

/// Owner-only view of a personal contact book entry ("All" tab).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactBookEntryView {
    /// Safe projection of the target account.
    pub target: SocialAccountSummary,
    /// Owner-private nickname.
    pub nickname: Option<String>,
    /// Owner-private note.
    pub private_note: Option<String>,
    /// Owner-private tags.
    pub tags: Vec<String>,
    /// Owner-private favorite flag.
    pub is_favorite: bool,
    /// Whether an accepted mutual friendship currently exists.
    pub is_friend: bool,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Persisted row in `friendships` keyed by canonical `(account_low, account_high)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendshipRecord {
    /// Lexicographically smaller account UUID (`account_low < account_high`).
    pub account_low: Uuid,
    /// Lexicographically larger account UUID (`account_low < account_high`).
    pub account_high: Uuid,
    /// Account that initiated the latest request.
    pub initiator_account_id: Uuid,
    /// Current friendship lifecycle status.
    pub status: FriendshipStatus,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last transition timestamp.
    pub updated_at: DateTime<Utc>,
}

impl FriendshipRecord {
    /// Returns `true` if `account_id` is either participant of this friendship pair.
    pub fn involves(&self, account_id: Uuid) -> bool {
        self.account_low == account_id || self.account_high == account_id
    }

    /// Returns the other participant's account ID if `account_id` belongs to the pair.
    pub fn peer_of(&self, account_id: Uuid) -> Option<Uuid> {
        if self.account_low == account_id {
            Some(self.account_high)
        } else if self.account_high == account_id {
            Some(self.account_low)
        } else {
            None
        }
    }
}

/// View of an accepted mutual friend ("Friends" tab).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendView {
    /// Safe projection of the friend's account.
    pub account: SocialAccountSummary,
    /// Timestamp when the friendship was accepted.
    pub since: DateTime<Utc>,
}

/// View of a pending friend request ("Requests" tab).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestView {
    /// Safe projection of the other account.
    pub peer: SocialAccountSummary,
    /// Account that initiated the request.
    pub initiator_account_id: Uuid,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Combined incoming and outgoing friend requests for the "Requests" tab.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestsTabView {
    /// Pending friend requests sent by other accounts to the caller.
    pub incoming: Vec<FriendRequestView>,
    /// Pending friend requests sent by the caller awaiting acceptance.
    pub outgoing: Vec<FriendRequestView>,
}

/// Persisted row in `account_blocks`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBlockRecord {
    /// Account that created the block.
    pub blocker_account_id: Uuid,
    /// Account that was blocked.
    pub blocked_account_id: Uuid,
    /// Optional private block reason.
    pub reason: Option<String>,
    /// Timestamp when the block was created.
    pub created_at: DateTime<Utc>,
}

/// View of a blocked account ("Blocked" tab).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedAccountView {
    /// Safe projection of the blocked account.
    pub blocked: SocialAccountSummary,
    /// Optional reason recorded by the blocker.
    pub reason: Option<String>,
    /// Timestamp when the block took effect.
    pub created_at: DateTime<Utc>,
}

/// Metadata for a published channel referenced by `channel_subscriptions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedChannelInfo {
    /// Published channel row ID (`published_channels.id`).
    pub id: Uuid,
    /// Owner kind (`account` or `team`).
    pub owner_kind: ChannelOwnerKind,
    /// Owner UUID (`account_id` or `team_id`).
    pub owner_id: Uuid,
    /// Active owner `@handle`, if available.
    pub owner_handle: Option<String>,
    /// Public channel slug.
    pub slug: String,
    /// Public channel title.
    pub title: String,
    /// Subscription intake policy.
    pub subscription_policy: ChannelSubscriptionPolicy,
    /// True iff `published_at IS NOT NULL AND unpublished_at IS NULL`.
    pub is_published: bool,
}

/// Persisted row in `channel_subscriptions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSubscriptionRecord {
    /// Subscribed Rox account.
    pub account_id: Uuid,
    /// Published channel identifier.
    pub published_channel_id: Uuid,
    /// Whether notifications for new channel posts are enabled.
    pub notifications_enabled: bool,
    /// Optional read cursor timestamp.
    pub read_cursor: Option<DateTime<Utc>>,
    /// Timestamp when the subscription was created.
    pub created_at: DateTime<Utc>,
}

/// View of an active channel subscription ("Subscriptions" tab).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSubscriptionView {
    /// Published channel identifier.
    pub published_channel_id: Uuid,
    /// Owner kind (`account` or `team`).
    pub owner_kind: ChannelOwnerKind,
    /// Owner UUID.
    pub owner_id: Uuid,
    /// Active owner `@handle`, if available.
    pub owner_handle: Option<String>,
    /// Public channel slug.
    pub slug: String,
    /// Public channel title.
    pub title: String,
    /// Whether notifications are enabled.
    pub notifications_enabled: bool,
    /// Optional read cursor timestamp.
    pub read_cursor: Option<DateTime<Utc>>,
    /// Timestamp when the subscription was created.
    pub created_at: DateTime<Utc>,
}

/// Deterministic single-pair DM thread record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmThreadRecord {
    /// Deterministic thread UUID from [`deterministic_dm_thread_id`].
    pub id: Uuid,
    /// Smaller account UUID (`account_low < account_high`).
    pub account_low: Uuid,
    /// Larger account UUID (`account_low < account_high`).
    pub account_high: Uuid,
    /// Account that initiated the thread.
    pub initiator_account_id: Uuid,
    /// Current DM thread state.
    pub state: DmThreadState,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Safe view of a DM thread returned to participants.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmThreadView {
    /// Deterministic thread UUID.
    pub thread_id: Uuid,
    /// Safe projection of the peer participant.
    pub peer: SocialAccountSummary,
    /// Account that initiated the thread.
    pub initiator_account_id: Uuid,
    /// Current DM thread state.
    pub state: DmThreadState,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Diagnostic response for checking DM eligibility before clicking "Message".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmCheckResponse {
    /// Target account UUID.
    pub target_account_id: Uuid,
    /// Effective DM access decision.
    pub decision: DmAccessDecision,
    /// Existing DM thread UUID if one has already been created (omitted if blocked).
    pub existing_thread_id: Option<Uuid>,
    /// Recipient's configured DM policy (masked as `Nobody` when blocked).
    pub recipient_policy: DmPolicy,
}

/// Stored direct-message item within a single-pair thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmMessageRecord {
    /// Message identifier.
    pub id: Uuid,
    /// Deterministic DM thread identifier.
    pub thread_id: Uuid,
    /// Opaque sender account ID.
    pub sender_account_id: Uuid,
    /// Opaque recipient account ID.
    pub recipient_account_id: Uuid,
    /// Message text body.
    pub body: String,
    /// Send timestamp.
    pub created_at: DateTime<Utc>,
}

/// Safe view of a direct message containing only allowlisted account summaries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmMessageView {
    /// Message identifier.
    pub id: Uuid,
    /// Deterministic DM thread identifier.
    pub thread_id: Uuid,
    /// Safe projection of the sender.
    pub sender: SocialAccountSummary,
    /// Safe projection of the recipient.
    pub recipient: SocialAccountSummary,
    /// Message text body.
    pub body: String,
    /// Send timestamp.
    pub created_at: DateTime<Utc>,
}

/// Safe social notification payload gated by bidirectional block checks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialNotification {
    /// Notification identifier.
    pub id: Uuid,
    /// Recipient opaque account UUID.
    pub recipient_account_id: Uuid,
    /// Safe projection of the actor that triggered the notification.
    pub actor: SocialAccountSummary,
    /// Event kind.
    pub kind: SocialNotificationKind,
    /// Event timestamp.
    pub created_at: DateTime<Utc>,
}

/// Ranked search result from [`SocialService::search_contacts_and_public`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialSearchHit {
    /// Safe projection of the matched account.
    pub account: SocialAccountSummary,
    /// True if the account is in the viewer's own personal contact book.
    pub in_contact_book: bool,
    /// Viewer's own private nickname for this contact (never another user's nickname).
    pub nickname: Option<String>,
    /// True if an accepted mutual friendship exists with the viewer.
    pub is_friend: bool,
}

/// Input payload for submitting an abuse report with minimal required fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAbuseReportInput {
    /// Kind of reported target (`account`, `team`, `channel`, or `message`).
    pub target_kind: AbuseTargetKind,
    /// Opaque UUID of the reported target.
    pub target_id: Uuid,
    /// Short normalized category slug (e.g. `spam`, `harassment`, `impersonation`).
    pub category: String,
    /// Optional concise human summary.
    pub summary: Option<String>,
}

/// Persisted row in `abuse_reports`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbuseReportRecord {
    /// Report identifier.
    pub id: Uuid,
    /// Account that filed the report.
    pub reporter_account_id: Uuid,
    /// Kind of reported target.
    pub target_kind: AbuseTargetKind,
    /// Opaque UUID of the reported target.
    pub target_id: Uuid,
    /// Normalized abuse category.
    pub category: String,
    /// Optional concise summary.
    pub summary: Option<String>,
    /// Moderation queue status.
    pub status: AbuseReportStatus,
    /// Submission timestamp.
    pub created_at: DateTime<Utc>,
}

/// Sliding-window rule for one [`SocialRateLimitAction`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocialRateLimitRule {
    /// Maximum requests allowed within `window_secs`.
    pub max_requests: usize,
    /// Sliding window size in seconds.
    pub window_secs: i64,
}

/// Configuration for [`SocialRateLimiter`] protecting social flows against spam and
/// mass enumeration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocialRateLimitConfig {
    /// Search anti-enumeration limit.
    pub search: SocialRateLimitRule,
    /// Friend request anti-spam limit.
    pub friend_request: SocialRateLimitRule,
    /// Direct-message send anti-spam limit.
    pub dm_message: SocialRateLimitRule,
    /// Contact book mutation limit.
    pub contact_write: SocialRateLimitRule,
    /// Abuse report submission limit.
    pub abuse_report: SocialRateLimitRule,
    /// Channel subscription mutation limit.
    pub subscription: SocialRateLimitRule,
}

impl Default for SocialRateLimitConfig {
    fn default() -> Self {
        Self {
            search: SocialRateLimitRule {
                max_requests: 60,
                window_secs: 60,
            },
            friend_request: SocialRateLimitRule {
                max_requests: 30,
                window_secs: 3600,
            },
            dm_message: SocialRateLimitRule {
                max_requests: 120,
                window_secs: 3600,
            },
            contact_write: SocialRateLimitRule {
                max_requests: 60,
                window_secs: 3600,
            },
            abuse_report: SocialRateLimitRule {
                max_requests: 10,
                window_secs: 3600,
            },
            subscription: SocialRateLimitRule {
                max_requests: 60,
                window_secs: 3600,
            },
        }
    }
}

impl SocialRateLimitConfig {
    /// Returns the configured rule for `action`.
    pub fn rule_for(&self, action: SocialRateLimitAction) -> SocialRateLimitRule {
        match action {
            SocialRateLimitAction::Search => self.search,
            SocialRateLimitAction::FriendRequest => self.friend_request,
            SocialRateLimitAction::DmMessage => self.dm_message,
            SocialRateLimitAction::ContactWrite => self.contact_write,
            SocialRateLimitAction::AbuseReport => self.abuse_report,
            SocialRateLimitAction::Subscription => self.subscription,
        }
    }
}

/// In-process sliding-window rate limiter for anti-spam and anti-enumeration checks.
#[derive(Debug)]
pub struct SocialRateLimiter {
    config: SocialRateLimitConfig,
    buckets: Mutex<HashMap<(Uuid, SocialRateLimitAction), VecDeque<DateTime<Utc>>>>,
}

impl SocialRateLimiter {
    /// Creates a rate limiter with the given [`SocialRateLimitConfig`].
    pub fn new(config: SocialRateLimitConfig) -> Self {
        Self {
            config,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Checks and records one event for `(actor, action)` at the current UTC time.
    pub fn check(&self, actor: Uuid, action: SocialRateLimitAction) -> Result<(), SocialError> {
        self.check_at(actor, action, Utc::now())
    }

    /// Checks and records one event for `(actor, action)` at an explicit timestamp.
    pub fn check_at(
        &self,
        actor: Uuid,
        action: SocialRateLimitAction,
        now: DateTime<Utc>,
    ) -> Result<(), SocialError> {
        let rule = self.config.rule_for(action);
        let window = ChronoDuration::seconds(rule.window_secs.max(1));
        let cutoff = now - window;

        let mut guard = self
            .buckets
            .lock()
            .map_err(|_| SocialError::Storage("rate limiter lock poisoned".to_owned()))?;
        let queue = guard.entry((actor, action)).or_default();

        while let Some(&oldest) = queue.front() {
            if oldest <= cutoff {
                queue.pop_front();
            } else {
                break;
            }
        }

        if queue.len() >= rule.max_requests {
            let retry_after_secs = queue
                .front()
                .map(|oldest| ((*oldest + window) - now).num_seconds().max(1) as u64)
                .unwrap_or(1);
            return Err(SocialError::RateLimited {
                action,
                retry_after_secs,
            });
        }

        queue.push_back(now);
        Ok(())
    }
}

impl Default for SocialRateLimiter {
    fn default() -> Self {
        Self::new(SocialRateLimitConfig::default())
    }
}

/// Persistence port for the RX-08 social relationships subsystem.
pub trait SocialStore: Send + Sync {
    /// Creates or updates an owner-private contact book entry.
    fn upsert_contact_book_entry<'a>(
        &'a self,
        entry: ContactBookEntry,
    ) -> SocialFuture<'a, ContactBookEntry>;

    /// Fetches a single contact book entry for `(owner, target)`.
    fn get_contact_book_entry<'a>(
        &'a self,
        owner: Uuid,
        target: Uuid,
    ) -> SocialFuture<'a, Option<ContactBookEntry>>;

    /// Lists all contact book entries belonging to `owner`.
    fn list_contact_book_entries<'a>(
        &'a self,
        owner: Uuid,
    ) -> SocialFuture<'a, Vec<ContactBookEntry>>;

    /// Deletes a single contact book entry for `(owner, target)`, returning true if removed.
    fn delete_contact_book_entry<'a>(&'a self, owner: Uuid, target: Uuid)
    -> SocialFuture<'a, bool>;

    /// Fetches the canonical friendship row for `(low, high)` where `low < high`.
    fn get_friendship<'a>(
        &'a self,
        low: Uuid,
        high: Uuid,
    ) -> SocialFuture<'a, Option<FriendshipRecord>>;

    /// Inserts or updates a canonical friendship row for `(low, high)`.
    fn upsert_friendship<'a>(
        &'a self,
        record: FriendshipRecord,
    ) -> SocialFuture<'a, FriendshipRecord>;

    /// Lists friendship rows involving `account_id`, optionally filtered by status.
    fn list_friendships_for_account<'a>(
        &'a self,
        account_id: Uuid,
        status: Option<FriendshipStatus>,
    ) -> SocialFuture<'a, Vec<FriendshipRecord>>;

    /// Persists an account block and immediately severs active/pending friendships
    /// and mutual published-channel subscriptions in both directions.
    fn block_account_and_sever_relations<'a>(
        &'a self,
        block: AccountBlockRecord,
    ) -> SocialFuture<'a, AccountBlockRecord>;

    /// Removes a block created by `blocker` targeting `blocked`.
    fn unblock_account<'a>(&'a self, blocker: Uuid, blocked: Uuid) -> SocialFuture<'a, bool>;

    /// Returns true if `a` blocked `b` OR `b` blocked `a`.
    fn is_blocked_either_way<'a>(&'a self, a: Uuid, b: Uuid) -> SocialFuture<'a, bool>;

    /// Lists all accounts blocked by `blocker`.
    fn list_blocked_accounts<'a>(
        &'a self,
        blocker: Uuid,
    ) -> SocialFuture<'a, Vec<AccountBlockRecord>>;

    /// Projects an account to its allowlisted [`SocialAccountSummary`] (never leaks external email).
    fn get_account_summary<'a>(
        &'a self,
        account_id: Uuid,
    ) -> SocialFuture<'a, SocialAccountSummary>;

    /// Reads the account's configured [`DmPolicy`], defaulting to [`DmPolicy::Requests`].
    fn get_dm_policy<'a>(&'a self, account_id: Uuid) -> SocialFuture<'a, DmPolicy>;

    /// Updates the account's [`DmPolicy`] on `public_profiles`.
    fn set_dm_policy<'a>(
        &'a self,
        account_id: Uuid,
        policy: DmPolicy,
        now: DateTime<Utc>,
    ) -> SocialFuture<'a, DmPolicy>;

    /// Searches ONLY publicly visible account profiles (`visibility = 'public'`) by
    /// normalized handle or display name. Never inspects private profiles, external login
    /// emails, Team memberships, or other users' contact books.
    fn search_public_account_profiles<'a>(
        &'a self,
        query_lower: &'a str,
        limit: usize,
    ) -> SocialFuture<'a, Vec<SocialAccountSummary>>;

    /// Loads metadata for a published channel.
    fn get_published_channel<'a>(
        &'a self,
        published_channel_id: Uuid,
    ) -> SocialFuture<'a, Option<PublishedChannelInfo>>;

    /// Creates or updates a channel subscription row.
    fn upsert_channel_subscription<'a>(
        &'a self,
        subscription: ChannelSubscriptionRecord,
    ) -> SocialFuture<'a, ChannelSubscriptionRecord>;

    /// Deletes a channel subscription row.
    fn delete_channel_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> SocialFuture<'a, bool>;

    /// Lists channel subscriptions for `account_id`.
    fn list_channel_subscriptions<'a>(
        &'a self,
        account_id: Uuid,
    ) -> SocialFuture<'a, Vec<ChannelSubscriptionRecord>>;

    /// Loads the single DM thread for canonical pair `(low, high)`.
    fn get_dm_thread<'a>(
        &'a self,
        low: Uuid,
        high: Uuid,
    ) -> SocialFuture<'a, Option<DmThreadRecord>>;

    /// Inserts or updates the single DM thread for canonical pair `(low, high)`.
    fn upsert_dm_thread<'a>(&'a self, thread: DmThreadRecord) -> SocialFuture<'a, DmThreadRecord>;

    /// Persists a direct message in a thread.
    fn insert_dm_message<'a>(
        &'a self,
        message: DmMessageRecord,
    ) -> SocialFuture<'a, DmMessageRecord>;

    /// Lists messages in a DM thread ordered chronologically.
    fn list_dm_messages<'a>(&'a self, thread_id: Uuid) -> SocialFuture<'a, Vec<DmMessageRecord>>;

    /// Counts messages sent by `sender` in `thread_id`.
    fn count_dm_messages_by_sender<'a>(
        &'a self,
        thread_id: Uuid,
        sender: Uuid,
    ) -> SocialFuture<'a, usize>;

    /// Persists a newly submitted abuse report.
    fn insert_abuse_report<'a>(
        &'a self,
        report: AbuseReportRecord,
    ) -> SocialFuture<'a, AbuseReportRecord>;

    /// Lists abuse reports submitted by `reporter`.
    fn list_abuse_reports_by_reporter<'a>(
        &'a self,
        reporter: Uuid,
    ) -> SocialFuture<'a, Vec<AbuseReportRecord>>;

    /// Lists abuse reports for moderation triage, optionally filtered by status.
    fn list_abuse_report_queue<'a>(
        &'a self,
        status: Option<AbuseReportStatus>,
        limit: usize,
    ) -> SocialFuture<'a, Vec<AbuseReportRecord>>;

    /// Updates the moderation status of an abuse report.
    fn update_abuse_report_status<'a>(
        &'a self,
        report_id: Uuid,
        status: AbuseReportStatus,
    ) -> SocialFuture<'a, Option<AbuseReportRecord>>;
}

fn normalize_optional_text(
    value: Option<String>,
    max_len: usize,
    field: &str,
) -> Result<Option<String>, SocialError> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len {
        return Err(SocialError::InvalidInput(format!(
            "{field} exceeds maximum length of {max_len} characters"
        )));
    }
    Ok(Some(trimmed.to_owned()))
}

fn normalize_tags(tags: Vec<String>) -> Result<Vec<String>, SocialError> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::new();
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() > MAX_TAG_LEN {
            return Err(SocialError::InvalidInput(format!(
                "tag exceeds maximum length of {MAX_TAG_LEN} characters"
            )));
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            normalized.push(trimmed.to_owned());
        }
        if normalized.len() > MAX_TAGS_COUNT {
            return Err(SocialError::InvalidInput(format!(
                "cannot attach more than {MAX_TAGS_COUNT} tags"
            )));
        }
    }
    Ok(normalized)
}

fn normalize_report_category(raw: &str) -> Result<String, SocialError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.len() > MAX_REPORT_CATEGORY_LEN {
        return Err(SocialError::InvalidInput(
            "report category must be 1..=64 ASCII characters".to_owned(),
        ));
    }
    if !normalized
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(SocialError::InvalidInput(
            "report category must contain only [a-z0-9_-]".to_owned(),
        ));
    }
    Ok(normalized)
}

fn matches_query(haystack: Option<&str>, needle_lower: &str) -> bool {
    haystack
        .map(|value| value.to_lowercase().contains(needle_lower))
        .unwrap_or(false)
}

/// Core domain service implementing RX-08 social relationships and safety invariants.
pub struct SocialService<S: SocialStore> {
    store: Arc<S>,
    rate_limiter: SocialRateLimiter,
}

impl<S: SocialStore> SocialService<S> {
    /// Creates a [`SocialService`] with default anti-spam and anti-enumeration limits.
    pub fn new(store: Arc<S>) -> Self {
        Self {
            store,
            rate_limiter: SocialRateLimiter::default(),
        }
    }

    /// Creates a [`SocialService`] with explicit rate-limit rules.
    pub fn with_rate_limits(store: Arc<S>, config: SocialRateLimitConfig) -> Self {
        Self {
            store,
            rate_limiter: SocialRateLimiter::new(config),
        }
    }

    /// Returns a reference to the underlying store.
    pub fn store(&self) -> &Arc<S> {
        &self.store
    }

    /// Returns true if either account has blocked the other.
    pub async fn is_blocked_either_way(&self, a: Uuid, b: Uuid) -> Result<bool, SocialError> {
        if a == b {
            return Ok(false);
        }
        self.store.is_blocked_either_way(a, b).await
    }

    /// Creates or updates an entry in `owner`'s personal contact book.
    ///
    /// Enforces `is_blocked_either_way` first. Never creates a friendship or alters the
    /// target's [`DmPolicy`].
    pub async fn upsert_contact_book_entry(
        &self,
        owner: Uuid,
        target: Uuid,
        input: UpsertContactBookInput,
    ) -> Result<ContactBookEntryView, SocialError> {
        self.rate_limiter
            .check(owner, SocialRateLimitAction::ContactWrite)?;
        let (low, high) = canonical_account_pair(owner, target)?;

        if self.store.is_blocked_either_way(owner, target).await? {
            return Err(SocialError::Blocked);
        }

        let nickname = normalize_optional_text(input.nickname, MAX_NICKNAME_LEN, "nickname")?;
        let private_note =
            normalize_optional_text(input.private_note, MAX_PRIVATE_NOTE_LEN, "private_note")?;
        let tags = normalize_tags(input.tags)?;
        let now = Utc::now();

        let existing = self.store.get_contact_book_entry(owner, target).await?;
        let created_at = existing.as_ref().map(|row| row.created_at).unwrap_or(now);

        let entry = self
            .store
            .upsert_contact_book_entry(ContactBookEntry {
                owner_account_id: owner,
                target_account_id: target,
                nickname,
                private_note,
                tags,
                is_favorite: input.is_favorite,
                created_at,
                updated_at: now,
            })
            .await?;

        let summary = self.store.get_account_summary(target).await?;
        let is_friend = self
            .store
            .get_friendship(low, high)
            .await?
            .map(|row| row.status == FriendshipStatus::Accepted)
            .unwrap_or(false);

        Ok(ContactBookEntryView {
            target: summary,
            nickname: entry.nickname,
            private_note: entry.private_note,
            tags: entry.tags,
            is_favorite: entry.is_favorite,
            is_friend,
            created_at: entry.created_at,
            updated_at: entry.updated_at,
        })
    }

    /// Fetches a single personal contact book entry.
    ///
    /// Fails closed with [`SocialError::Forbidden`] if `viewer != owner`, guaranteeing
    /// that `nickname`, `private_note`, `tags`, and `is_favorite` are never exposed to the
    /// target account or any third party.
    pub async fn get_contact_book_entry(
        &self,
        viewer: Uuid,
        owner: Uuid,
        target: Uuid,
    ) -> Result<ContactBookEntryView, SocialError> {
        if viewer != owner {
            return Err(SocialError::Forbidden);
        }
        let (low, high) = canonical_account_pair(owner, target)?;
        let entry = self
            .store
            .get_contact_book_entry(owner, target)
            .await?
            .ok_or(SocialError::NotFound)?;
        let summary = self.store.get_account_summary(target).await?;
        let is_friend = self
            .store
            .get_friendship(low, high)
            .await?
            .map(|row| row.status == FriendshipStatus::Accepted)
            .unwrap_or(false);

        Ok(ContactBookEntryView {
            target: summary,
            nickname: entry.nickname,
            private_note: entry.private_note,
            tags: entry.tags,
            is_favorite: entry.is_favorite,
            is_friend,
            created_at: entry.created_at,
            updated_at: entry.updated_at,
        })
    }

    /// Lists all personal contact book entries owned by `viewer` ("All" tab).
    pub async fn list_contact_book(
        &self,
        viewer: Uuid,
    ) -> Result<Vec<ContactBookEntryView>, SocialError> {
        let entries = self.store.list_contact_book_entries(viewer).await?;
        let accepted_friends: HashSet<Uuid> = self
            .store
            .list_friendships_for_account(viewer, Some(FriendshipStatus::Accepted))
            .await?
            .into_iter()
            .filter_map(|row| row.peer_of(viewer))
            .collect();

        let mut views = Vec::with_capacity(entries.len());
        for entry in entries {
            if self
                .store
                .is_blocked_either_way(viewer, entry.target_account_id)
                .await?
            {
                continue;
            }
            let summary = self
                .store
                .get_account_summary(entry.target_account_id)
                .await?;
            views.push(ContactBookEntryView {
                is_friend: accepted_friends.contains(&entry.target_account_id),
                target: summary,
                nickname: entry.nickname,
                private_note: entry.private_note,
                tags: entry.tags,
                is_favorite: entry.is_favorite,
                created_at: entry.created_at,
                updated_at: entry.updated_at,
            });
        }

        views.sort_by(|a, b| {
            b.is_favorite
                .cmp(&a.is_favorite)
                .then_with(|| a.target.handle.cmp(&b.target.handle))
                .then_with(|| a.target.account_id.cmp(&b.target.account_id))
        });
        Ok(views)
    }

    /// Removes an entry from `owner`'s personal contact book.
    pub async fn remove_contact_book_entry(
        &self,
        owner: Uuid,
        target: Uuid,
    ) -> Result<bool, SocialError> {
        let _ = canonical_account_pair(owner, target)?;
        self.store.delete_contact_book_entry(owner, target).await
    }

    /// Sends a friend request from `actor` to `target`.
    ///
    /// - Enforces bidirectional block check first.
    /// - Uses canonical `(account_low, account_high)` storage.
    /// - If `target` already has a pending request to `actor`, automatically promotes the
    ///   existing canonical row to [`FriendshipStatus::Accepted`] with zero duplicates.
    pub async fn send_friend_request(
        &self,
        actor: Uuid,
        target: Uuid,
    ) -> Result<FriendshipRecord, SocialError> {
        self.rate_limiter
            .check(actor, SocialRateLimitAction::FriendRequest)?;
        let (low, high) = canonical_account_pair(actor, target)?;

        if self.store.is_blocked_either_way(actor, target).await? {
            return Err(SocialError::Blocked);
        }

        let now = Utc::now();
        if let Some(existing) = self.store.get_friendship(low, high).await? {
            match existing.status {
                FriendshipStatus::Accepted => return Ok(existing),
                FriendshipStatus::Pending => {
                    if existing.initiator_account_id == actor {
                        return Ok(existing);
                    }
                    // Cross-request: target already requested actor, so confirm mutual friendship
                    // on the exact same canonical row without creating a duplicate.
                    return self
                        .store
                        .upsert_friendship(FriendshipRecord {
                            account_low: low,
                            account_high: high,
                            initiator_account_id: existing.initiator_account_id,
                            status: FriendshipStatus::Accepted,
                            created_at: existing.created_at,
                            updated_at: now,
                        })
                        .await;
                }
                FriendshipStatus::Declined
                | FriendshipStatus::Canceled
                | FriendshipStatus::Removed => {
                    return self
                        .store
                        .upsert_friendship(FriendshipRecord {
                            account_low: low,
                            account_high: high,
                            initiator_account_id: actor,
                            status: FriendshipStatus::Pending,
                            created_at: existing.created_at,
                            updated_at: now,
                        })
                        .await;
                }
            }
        }

        self.store
            .upsert_friendship(FriendshipRecord {
                account_low: low,
                account_high: high,
                initiator_account_id: actor,
                status: FriendshipStatus::Pending,
                created_at: now,
                updated_at: now,
            })
            .await
    }

    /// Applies a friendship transition (`Accept`, `Decline`, `Cancel`, `Remove`) on the
    /// pair `(account_a, account_b)` as `actor`.
    ///
    /// Rejects any third party not belonging to `(account_a, account_b)` with
    /// [`SocialError::Forbidden`].
    pub async fn act_on_friendship(
        &self,
        actor: Uuid,
        account_a: Uuid,
        account_b: Uuid,
        action: FriendshipAction,
    ) -> Result<FriendshipRecord, SocialError> {
        let (low, high) = canonical_account_pair(account_a, account_b)?;
        if actor != low && actor != high {
            return Err(SocialError::Forbidden);
        }

        if matches!(action, FriendshipAction::Accept)
            && self.store.is_blocked_either_way(low, high).await?
        {
            return Err(SocialError::Blocked);
        }

        let existing = self
            .store
            .get_friendship(low, high)
            .await?
            .ok_or(SocialError::NotFound)?;

        let next_status = match action {
            FriendshipAction::Accept => {
                if existing.status != FriendshipStatus::Pending {
                    return Err(SocialError::InvalidState(
                        "only pending friend requests can be accepted".to_owned(),
                    ));
                }
                if existing.initiator_account_id == actor {
                    return Err(SocialError::Forbidden);
                }
                FriendshipStatus::Accepted
            }
            FriendshipAction::Decline => {
                if existing.status != FriendshipStatus::Pending {
                    return Err(SocialError::InvalidState(
                        "only pending friend requests can be declined".to_owned(),
                    ));
                }
                if existing.initiator_account_id == actor {
                    return Err(SocialError::Forbidden);
                }
                FriendshipStatus::Declined
            }
            FriendshipAction::Cancel => {
                if existing.status != FriendshipStatus::Pending {
                    return Err(SocialError::InvalidState(
                        "only pending friend requests can be canceled".to_owned(),
                    ));
                }
                if existing.initiator_account_id != actor {
                    return Err(SocialError::Forbidden);
                }
                FriendshipStatus::Canceled
            }
            FriendshipAction::Remove => {
                if existing.status != FriendshipStatus::Accepted {
                    return Err(SocialError::InvalidState(
                        "only accepted friendships can be removed".to_owned(),
                    ));
                }
                FriendshipStatus::Removed
            }
        };

        self.store
            .upsert_friendship(FriendshipRecord {
                account_low: existing.account_low,
                account_high: existing.account_high,
                initiator_account_id: existing.initiator_account_id,
                status: next_status,
                created_at: existing.created_at,
                updated_at: Utc::now(),
            })
            .await
    }

    /// Accepts an incoming pending friend request from `peer`.
    pub async fn accept_friend_request(
        &self,
        actor: Uuid,
        peer: Uuid,
    ) -> Result<FriendshipRecord, SocialError> {
        self.act_on_friendship(actor, actor, peer, FriendshipAction::Accept)
            .await
    }

    /// Declines an incoming pending friend request from `peer`.
    pub async fn decline_friend_request(
        &self,
        actor: Uuid,
        peer: Uuid,
    ) -> Result<FriendshipRecord, SocialError> {
        self.act_on_friendship(actor, actor, peer, FriendshipAction::Decline)
            .await
    }

    /// Cancels an outgoing pending friend request to `peer`.
    pub async fn cancel_friend_request(
        &self,
        actor: Uuid,
        peer: Uuid,
    ) -> Result<FriendshipRecord, SocialError> {
        self.act_on_friendship(actor, actor, peer, FriendshipAction::Cancel)
            .await
    }

    /// Removes an accepted mutual friendship with `peer`.
    pub async fn remove_friend(
        &self,
        actor: Uuid,
        peer: Uuid,
    ) -> Result<FriendshipRecord, SocialError> {
        self.act_on_friendship(actor, actor, peer, FriendshipAction::Remove)
            .await
    }

    /// Lists accepted mutual friends for `viewer` ("Friends" tab).
    pub async fn list_friends(&self, viewer: Uuid) -> Result<Vec<FriendView>, SocialError> {
        let rows = self
            .store
            .list_friendships_for_account(viewer, Some(FriendshipStatus::Accepted))
            .await?;
        let mut friends = Vec::with_capacity(rows.len());
        for row in rows {
            let Some(peer) = row.peer_of(viewer) else {
                continue;
            };
            if self.store.is_blocked_either_way(viewer, peer).await? {
                continue;
            }
            let account = self.store.get_account_summary(peer).await?;
            friends.push(FriendView {
                account,
                since: row.updated_at,
            });
        }
        friends.sort_by(|a, b| a.account.account_id.cmp(&b.account.account_id));
        Ok(friends)
    }

    /// Lists incoming and outgoing pending friend requests for `viewer` ("Requests" tab).
    pub async fn list_friend_requests(
        &self,
        viewer: Uuid,
    ) -> Result<FriendRequestsTabView, SocialError> {
        let rows = self
            .store
            .list_friendships_for_account(viewer, Some(FriendshipStatus::Pending))
            .await?;
        let mut incoming = Vec::new();
        let mut outgoing = Vec::new();

        for row in rows {
            let Some(peer_id) = row.peer_of(viewer) else {
                continue;
            };
            if self.store.is_blocked_either_way(viewer, peer_id).await? {
                continue;
            }
            let peer = self.store.get_account_summary(peer_id).await?;
            let view = FriendRequestView {
                peer,
                initiator_account_id: row.initiator_account_id,
                created_at: row.created_at,
                updated_at: row.updated_at,
            };
            if row.initiator_account_id == viewer {
                outgoing.push(view);
            } else {
                incoming.push(view);
            }
        }

        Ok(FriendRequestsTabView { incoming, outgoing })
    }

    /// Blocks `blocked` on behalf of `blocker`.
    ///
    /// Immediately severs active/pending friendships and mutual channel subscriptions in
    /// both directions, and overrides all DM/friend/notification/contact/subscription rules.
    pub async fn block_account(
        &self,
        blocker: Uuid,
        blocked: Uuid,
        reason: Option<String>,
    ) -> Result<AccountBlockRecord, SocialError> {
        let _ = canonical_account_pair(blocker, blocked)?;
        let reason = normalize_optional_text(reason, MAX_BLOCK_REASON_LEN, "reason")?;

        self.store
            .block_account_and_sever_relations(AccountBlockRecord {
                blocker_account_id: blocker,
                blocked_account_id: blocked,
                reason,
                created_at: Utc::now(),
            })
            .await
    }

    /// Removes `blocker`'s block against `blocked`.
    ///
    /// Once neither direction is blocked, interaction resumes under the current [`DmPolicy`].
    pub async fn unblock_account(&self, blocker: Uuid, blocked: Uuid) -> Result<bool, SocialError> {
        let _ = canonical_account_pair(blocker, blocked)?;
        self.store.unblock_account(blocker, blocked).await
    }

    /// Lists accounts blocked by `viewer` ("Blocked" tab).
    pub async fn list_blocked_accounts(
        &self,
        viewer: Uuid,
    ) -> Result<Vec<BlockedAccountView>, SocialError> {
        let rows = self.store.list_blocked_accounts(viewer).await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let mut summary = self
                .store
                .get_account_summary(row.blocked_account_id)
                .await?;
            // Blocked accounts never expose rox_email across an active block.
            summary.rox_email = None;
            out.push(BlockedAccountView {
                blocked: summary,
                reason: row.reason,
                created_at: row.created_at,
            });
        }
        Ok(out)
    }

    /// Reads an account's configured [`DmPolicy`].
    pub async fn get_dm_policy(&self, account_id: Uuid) -> Result<DmPolicy, SocialError> {
        self.store.get_dm_policy(account_id).await
    }

    /// Updates the caller's [`DmPolicy`].
    pub async fn set_dm_policy(
        &self,
        account_id: Uuid,
        policy: DmPolicy,
    ) -> Result<DmPolicy, SocialError> {
        self.store
            .set_dm_policy(account_id, policy, Utc::now())
            .await
    }

    /// Evaluates whether `sender` may message `recipient`, enforcing blocks first.
    pub async fn check_dm_access(
        &self,
        sender: Uuid,
        recipient: Uuid,
    ) -> Result<DmCheckResponse, SocialError> {
        if sender == recipient {
            return Ok(DmCheckResponse {
                target_account_id: recipient,
                decision: DmAccessDecision::Deny(DmDenyReason::SelfTarget),
                existing_thread_id: None,
                recipient_policy: DmPolicy::Nobody,
            });
        }

        if self.store.is_blocked_either_way(sender, recipient).await? {
            return Ok(DmCheckResponse {
                target_account_id: recipient,
                decision: DmAccessDecision::Deny(DmDenyReason::Blocked),
                existing_thread_id: None,
                recipient_policy: DmPolicy::Nobody,
            });
        }

        let (low, high) = canonical_account_pair(sender, recipient)?;
        let policy = self.store.get_dm_policy(recipient).await?;
        let is_friend = self
            .store
            .get_friendship(low, high)
            .await?
            .map(|row| row.status == FriendshipStatus::Accepted)
            .unwrap_or(false);
        let existing_thread = self.store.get_dm_thread(low, high).await?;

        let decision = match existing_thread.as_ref().map(|t| t.state) {
            Some(DmThreadState::Active) => match policy {
                DmPolicy::Nobody => DmAccessDecision::Deny(DmDenyReason::Nobody),
                DmPolicy::Friends if !is_friend => {
                    DmAccessDecision::Deny(DmDenyReason::FriendsOnly)
                }
                _ => DmAccessDecision::AllowActive,
            },
            Some(DmThreadState::PendingRequest) => match policy {
                DmPolicy::Nobody => DmAccessDecision::Deny(DmDenyReason::Nobody),
                DmPolicy::Friends if !is_friend => {
                    DmAccessDecision::Deny(DmDenyReason::FriendsOnly)
                }
                _ if is_friend
                    || policy == DmPolicy::Everyone
                    || existing_thread
                        .as_ref()
                        .map(|t| t.initiator_account_id != sender)
                        .unwrap_or(false) =>
                {
                    DmAccessDecision::AllowActive
                }
                _ => DmAccessDecision::RequireMessageRequest,
            },
            Some(DmThreadState::Declined) | None => match policy {
                DmPolicy::Nobody => DmAccessDecision::Deny(DmDenyReason::Nobody),
                DmPolicy::Friends => {
                    if is_friend {
                        DmAccessDecision::AllowActive
                    } else {
                        DmAccessDecision::Deny(DmDenyReason::FriendsOnly)
                    }
                }
                DmPolicy::Requests => {
                    if is_friend {
                        DmAccessDecision::AllowActive
                    } else {
                        DmAccessDecision::RequireMessageRequest
                    }
                }
                DmPolicy::Everyone => DmAccessDecision::AllowActive,
            },
        };

        Ok(DmCheckResponse {
            target_account_id: recipient,
            decision,
            existing_thread_id: existing_thread.map(|t| t.id),
            recipient_policy: policy,
        })
    }

    /// Deterministically resolves or creates the single DM thread for `(sender, recipient)`.
    ///
    /// Enforces bidirectional block check first (including previously active DM threads),
    /// then enforces `recipient`'s [`DmPolicy`], and always uses
    /// [`deterministic_dm_thread_id`] so duplicate DM threads for the same pair cannot exist.
    pub async fn get_or_create_dm_thread(
        &self,
        sender: Uuid,
        recipient: Uuid,
    ) -> Result<DmThreadView, SocialError> {
        let (low, high) = canonical_account_pair(sender, recipient)?;

        if self.store.is_blocked_either_way(sender, recipient).await? {
            return Err(SocialError::Blocked);
        }

        let policy = self.store.get_dm_policy(recipient).await?;
        let is_friend = self
            .store
            .get_friendship(low, high)
            .await?
            .map(|row| row.status == FriendshipStatus::Accepted)
            .unwrap_or(false);
        let now = Utc::now();
        let thread_id = deterministic_dm_thread_id(low, high)?;

        let thread = if let Some(existing) = self.store.get_dm_thread(low, high).await? {
            match existing.state {
                DmThreadState::Active => match policy {
                    DmPolicy::Nobody => {
                        return Err(SocialError::DmNotAllowed(DmDenyReason::Nobody));
                    }
                    DmPolicy::Friends if !is_friend => {
                        return Err(SocialError::DmNotAllowed(DmDenyReason::FriendsOnly));
                    }
                    _ => existing,
                },
                DmThreadState::PendingRequest => {
                    match policy {
                        DmPolicy::Nobody => {
                            return Err(SocialError::DmNotAllowed(DmDenyReason::Nobody));
                        }
                        DmPolicy::Friends if !is_friend => {
                            return Err(SocialError::DmNotAllowed(DmDenyReason::FriendsOnly));
                        }
                        _ => {}
                    }
                    // Promote to Active if they became friends, recipient opened policy to Everyone,
                    // or the recipient explicitly initiated messaging back.
                    if is_friend
                        || policy == DmPolicy::Everyone
                        || existing.initiator_account_id != sender
                    {
                        self.store
                            .upsert_dm_thread(DmThreadRecord {
                                state: DmThreadState::Active,
                                updated_at: now,
                                ..existing
                            })
                            .await?
                    } else {
                        existing
                    }
                }
                DmThreadState::Declined => {
                    let next_state = match policy {
                        DmPolicy::Nobody => {
                            return Err(SocialError::DmNotAllowed(DmDenyReason::Nobody));
                        }
                        DmPolicy::Friends if !is_friend => {
                            return Err(SocialError::DmNotAllowed(DmDenyReason::FriendsOnly));
                        }
                        DmPolicy::Friends | DmPolicy::Everyone => DmThreadState::Active,
                        DmPolicy::Requests => {
                            if is_friend {
                                DmThreadState::Active
                            } else {
                                return Err(SocialError::DmNotAllowed(
                                    DmDenyReason::RequestDeclined,
                                ));
                            }
                        }
                    };
                    self.store
                        .upsert_dm_thread(DmThreadRecord {
                            initiator_account_id: sender,
                            state: next_state,
                            updated_at: now,
                            ..existing
                        })
                        .await?
                }
            }
        } else {
            let initial_state = match policy {
                DmPolicy::Nobody => return Err(SocialError::DmNotAllowed(DmDenyReason::Nobody)),
                DmPolicy::Friends => {
                    if is_friend {
                        DmThreadState::Active
                    } else {
                        return Err(SocialError::DmNotAllowed(DmDenyReason::FriendsOnly));
                    }
                }
                DmPolicy::Requests => {
                    if is_friend {
                        DmThreadState::Active
                    } else {
                        DmThreadState::PendingRequest
                    }
                }
                DmPolicy::Everyone => DmThreadState::Active,
            };

            self.store
                .upsert_dm_thread(DmThreadRecord {
                    id: thread_id,
                    account_low: low,
                    account_high: high,
                    initiator_account_id: sender,
                    state: initial_state,
                    created_at: now,
                    updated_at: now,
                })
                .await?
        };

        let peer = self.store.get_account_summary(recipient).await?;
        Ok(DmThreadView {
            thread_id: thread.id,
            peer,
            initiator_account_id: thread.initiator_account_id,
            state: thread.state,
            created_at: thread.created_at,
            updated_at: thread.updated_at,
        })
    }

    /// Accepts a pending DM message request from `peer`.
    pub async fn accept_dm_request(
        &self,
        actor: Uuid,
        peer: Uuid,
    ) -> Result<DmThreadView, SocialError> {
        let (low, high) = canonical_account_pair(actor, peer)?;
        if self.store.is_blocked_either_way(actor, peer).await? {
            return Err(SocialError::Blocked);
        }
        let existing = self
            .store
            .get_dm_thread(low, high)
            .await?
            .ok_or(SocialError::NotFound)?;
        if existing.state != DmThreadState::PendingRequest {
            return Err(SocialError::InvalidState(
                "only pending DM requests can be accepted".to_owned(),
            ));
        }
        if existing.initiator_account_id == actor {
            return Err(SocialError::Forbidden);
        }

        let updated = self
            .store
            .upsert_dm_thread(DmThreadRecord {
                state: DmThreadState::Active,
                updated_at: Utc::now(),
                ..existing
            })
            .await?;
        let peer_summary = self.store.get_account_summary(peer).await?;
        Ok(DmThreadView {
            thread_id: updated.id,
            peer: peer_summary,
            initiator_account_id: updated.initiator_account_id,
            state: updated.state,
            created_at: updated.created_at,
            updated_at: updated.updated_at,
        })
    }

    /// Declines a pending DM message request from `peer`.
    pub async fn decline_dm_request(
        &self,
        actor: Uuid,
        peer: Uuid,
    ) -> Result<DmThreadView, SocialError> {
        let (low, high) = canonical_account_pair(actor, peer)?;
        let existing = self
            .store
            .get_dm_thread(low, high)
            .await?
            .ok_or(SocialError::NotFound)?;
        if existing.state != DmThreadState::PendingRequest {
            return Err(SocialError::InvalidState(
                "only pending DM requests can be declined".to_owned(),
            ));
        }
        if existing.initiator_account_id == actor {
            return Err(SocialError::Forbidden);
        }

        let updated = self
            .store
            .upsert_dm_thread(DmThreadRecord {
                state: DmThreadState::Declined,
                updated_at: Utc::now(),
                ..existing
            })
            .await?;
        let peer_summary = self.store.get_account_summary(peer).await?;
        Ok(DmThreadView {
            thread_id: updated.id,
            peer: peer_summary,
            initiator_account_id: updated.initiator_account_id,
            state: updated.state,
            created_at: updated.created_at,
            updated_at: updated.updated_at,
        })
    }

    /// Sends a direct message from `sender` to `recipient`.
    ///
    /// Enforces bidirectional block check first (even on previously existing active DM
    /// threads), re-checks the recipient's current [`DmPolicy`] (rejecting `Nobody` or
    /// `Friends` without active friendship even on previously active/unblocked threads),
    /// and enforces the single-message cap while a message request is still
    /// [`DmThreadState::PendingRequest`].
    pub async fn send_dm_message(
        &self,
        sender: Uuid,
        recipient: Uuid,
        body: &str,
    ) -> Result<DmMessageView, SocialError> {
        self.rate_limiter
            .check(sender, SocialRateLimitAction::DmMessage)?;
        let trimmed = body.trim();
        if trimmed.is_empty() || trimmed.chars().count() > MAX_DM_BODY_LEN {
            return Err(SocialError::InvalidInput(format!(
                "DM message body must be 1..={MAX_DM_BODY_LEN} characters"
            )));
        }

        let thread = self.get_or_create_dm_thread(sender, recipient).await?;
        if thread.state == DmThreadState::PendingRequest {
            let prior_sent = self
                .store
                .count_dm_messages_by_sender(thread.thread_id, sender)
                .await?;
            if prior_sent >= 1 {
                return Err(SocialError::DmRequestPending);
            }
        }

        let record = self
            .store
            .insert_dm_message(DmMessageRecord {
                id: Uuid::now_v7(),
                thread_id: thread.thread_id,
                sender_account_id: sender,
                recipient_account_id: recipient,
                body: trimmed.to_owned(),
                created_at: Utc::now(),
            })
            .await?;

        let sender_summary = self.store.get_account_summary(sender).await?;
        Ok(DmMessageView {
            id: record.id,
            thread_id: record.thread_id,
            sender: sender_summary,
            recipient: thread.peer,
            body: record.body,
            created_at: record.created_at,
        })
    }

    /// Checks whether a social notification from `actor` to `recipient` may be delivered.
    ///
    /// Always returns `false` when either side has blocked the other.
    pub async fn can_deliver_notification(
        &self,
        actor: Uuid,
        recipient: Uuid,
    ) -> Result<bool, SocialError> {
        if actor == recipient {
            return Ok(false);
        }
        Ok(!self.store.is_blocked_either_way(actor, recipient).await?)
    }

    /// Constructs a safe social notification payload if not blocked.
    pub async fn build_notification(
        &self,
        actor: Uuid,
        recipient: Uuid,
        kind: SocialNotificationKind,
    ) -> Result<SocialNotification, SocialError> {
        let _ = canonical_account_pair(actor, recipient)?;
        if self.store.is_blocked_either_way(actor, recipient).await? {
            return Err(SocialError::Blocked);
        }
        let actor_summary = self.store.get_account_summary(actor).await?;
        Ok(SocialNotification {
            id: Uuid::now_v7(),
            recipient_account_id: recipient,
            actor: actor_summary,
            kind,
            created_at: Utc::now(),
        })
    }

    /// Subscribes `actor` to an explicitly published channel.
    ///
    /// Checks bidirectional account blocks first when the channel is owned by an account.
    pub async fn subscribe_to_channel(
        &self,
        actor: Uuid,
        published_channel_id: Uuid,
    ) -> Result<ChannelSubscriptionView, SocialError> {
        self.rate_limiter
            .check(actor, SocialRateLimitAction::Subscription)?;
        let channel = self
            .store
            .get_published_channel(published_channel_id)
            .await?
            .ok_or(SocialError::NotFound)?;

        if !channel.is_published {
            return Err(SocialError::NotFound);
        }

        if channel.owner_kind == ChannelOwnerKind::Account
            && actor != channel.owner_id
            && self
                .store
                .is_blocked_either_way(actor, channel.owner_id)
                .await?
        {
            return Err(SocialError::Blocked);
        }

        match channel.subscription_policy {
            ChannelSubscriptionPolicy::Open => {}
            ChannelSubscriptionPolicy::Approval | ChannelSubscriptionPolicy::Closed => {
                return Err(SocialError::Forbidden);
            }
        }

        let record = self
            .store
            .upsert_channel_subscription(ChannelSubscriptionRecord {
                account_id: actor,
                published_channel_id,
                notifications_enabled: true,
                read_cursor: None,
                created_at: Utc::now(),
            })
            .await?;

        Ok(ChannelSubscriptionView {
            published_channel_id: record.published_channel_id,
            owner_kind: channel.owner_kind,
            owner_id: channel.owner_id,
            owner_handle: channel.owner_handle,
            slug: channel.slug,
            title: channel.title,
            notifications_enabled: record.notifications_enabled,
            read_cursor: record.read_cursor,
            created_at: record.created_at,
        })
    }

    /// Unsubscribes `actor` from a published channel.
    pub async fn unsubscribe_from_channel(
        &self,
        actor: Uuid,
        published_channel_id: Uuid,
    ) -> Result<bool, SocialError> {
        self.store
            .delete_channel_subscription(actor, published_channel_id)
            .await
    }

    /// Lists active non-blocked published-channel subscriptions for `viewer` ("Subscriptions" tab).
    pub async fn list_subscriptions(
        &self,
        viewer: Uuid,
    ) -> Result<Vec<ChannelSubscriptionView>, SocialError> {
        let subs = self.store.list_channel_subscriptions(viewer).await?;
        let mut views = Vec::new();
        for sub in subs {
            let Some(channel) = self
                .store
                .get_published_channel(sub.published_channel_id)
                .await?
            else {
                continue;
            };
            if !channel.is_published {
                continue;
            }
            if channel.owner_kind == ChannelOwnerKind::Account
                && viewer != channel.owner_id
                && self
                    .store
                    .is_blocked_either_way(viewer, channel.owner_id)
                    .await?
            {
                continue;
            }
            views.push(ChannelSubscriptionView {
                published_channel_id: sub.published_channel_id,
                owner_kind: channel.owner_kind,
                owner_id: channel.owner_id,
                owner_handle: channel.owner_handle,
                slug: channel.slug,
                title: channel.title,
                notifications_enabled: sub.notifications_enabled,
                read_cursor: sub.read_cursor,
                created_at: sub.created_at,
            });
        }
        Ok(views)
    }

    /// Searches ONLY `viewer`'s own personal contact book and explicitly public account
    /// profiles by handle or display name.
    ///
    /// - Enforces [`SocialRateLimitAction::Search`] to prevent mass enumeration.
    /// - Never returns hidden/private profiles outside `viewer`'s own contact book.
    /// - Never matches external login emails, other users' notes/tags, or Team memberships.
    /// - Excludes blocked accounts in both directions.
    pub async fn search_contacts_and_public(
        &self,
        viewer: Uuid,
        raw_query: &str,
        limit: Option<usize>,
    ) -> Result<Vec<SocialSearchHit>, SocialError> {
        self.rate_limiter
            .check(viewer, SocialRateLimitAction::Search)?;

        let trimmed = raw_query.trim();
        if trimmed.len() > MAX_SEARCH_QUERY_BYTES {
            return Err(SocialError::InvalidInput(format!(
                "search query exceeds {MAX_SEARCH_QUERY_BYTES} bytes"
            )));
        }
        let capped_limit = match limit {
            Some(0) => {
                return Err(SocialError::InvalidInput(
                    "limit must be at least 1".to_owned(),
                ));
            }
            Some(n) => n.min(MAX_SEARCH_LIMIT),
            None => DEFAULT_SEARCH_LIMIT,
        };
        if trimmed.chars().count() < MIN_SEARCH_QUERY_CHARS {
            return Ok(Vec::new());
        }

        let needle_lower = trimmed.to_lowercase();
        let accepted_friends: HashSet<Uuid> = self
            .store
            .list_friendships_for_account(viewer, Some(FriendshipStatus::Accepted))
            .await?
            .into_iter()
            .filter_map(|row| row.peer_of(viewer))
            .collect();

        let mut seen = HashSet::new();
        let mut results = Vec::new();

        // 1. Viewer's own personal contact book (matches handle, display_name, own nickname, own tags).
        let own_contacts = self.store.list_contact_book_entries(viewer).await?;
        for entry in own_contacts {
            if self
                .store
                .is_blocked_either_way(viewer, entry.target_account_id)
                .await?
            {
                continue;
            }
            let summary = self
                .store
                .get_account_summary(entry.target_account_id)
                .await?;
            let tag_match = entry
                .tags
                .iter()
                .any(|tag| tag.to_lowercase().contains(&needle_lower));
            let matched = matches_query(summary.handle.as_deref(), &needle_lower)
                || matches_query(summary.display_name.as_deref(), &needle_lower)
                || matches_query(entry.nickname.as_deref(), &needle_lower)
                || tag_match;
            if matched && seen.insert(summary.account_id) {
                results.push(SocialSearchHit {
                    is_friend: accepted_friends.contains(&summary.account_id),
                    account: summary,
                    in_contact_book: true,
                    nickname: entry.nickname,
                });
            }
        }

        // 2. Publicly visible account profiles (handle or display_name only).
        let public_matches = self
            .store
            .search_public_account_profiles(&needle_lower, capped_limit)
            .await?;
        for summary in public_matches {
            if summary.account_id == viewer {
                continue;
            }
            if self
                .store
                .is_blocked_either_way(viewer, summary.account_id)
                .await?
            {
                continue;
            }
            if seen.insert(summary.account_id) {
                results.push(SocialSearchHit {
                    is_friend: accepted_friends.contains(&summary.account_id),
                    account: summary,
                    in_contact_book: false,
                    nickname: None,
                });
            }
        }

        // Rank viewer's contacts first, then exact handle match, then prefix, then handle/ID.
        results.sort_by(|a, b| {
            let a_exact = a.account.handle.as_deref() == Some(needle_lower.as_str());
            let b_exact = b.account.handle.as_deref() == Some(needle_lower.as_str());
            b.in_contact_book
                .cmp(&a.in_contact_book)
                .then_with(|| b_exact.cmp(&a_exact))
                .then_with(|| a.account.handle.cmp(&b.account.handle))
                .then_with(|| a.account.account_id.cmp(&b.account.account_id))
        });
        results.truncate(capped_limit);
        Ok(results)
    }

    /// Submits an abuse report with minimal required data into the moderation queue.
    pub async fn submit_abuse_report(
        &self,
        reporter: Uuid,
        input: CreateAbuseReportInput,
    ) -> Result<AbuseReportRecord, SocialError> {
        if input.target_kind == AbuseTargetKind::Account && input.target_id == reporter {
            return Err(SocialError::InvalidInput(
                "cannot file an abuse report against yourself".to_owned(),
            ));
        }

        let category = normalize_report_category(&input.category)?;
        let summary = normalize_optional_text(input.summary, MAX_REPORT_SUMMARY_LEN, "summary")?;

        self.rate_limiter
            .check(reporter, SocialRateLimitAction::AbuseReport)?;

        self.store
            .insert_abuse_report(AbuseReportRecord {
                id: Uuid::now_v7(),
                reporter_account_id: reporter,
                target_kind: input.target_kind,
                target_id: input.target_id,
                category,
                summary,
                status: AbuseReportStatus::Open,
                created_at: Utc::now(),
            })
            .await
    }

    /// Lists abuse reports filed by `reporter`.
    pub async fn list_my_abuse_reports(
        &self,
        reporter: Uuid,
    ) -> Result<Vec<AbuseReportRecord>, SocialError> {
        self.store.list_abuse_reports_by_reporter(reporter).await
    }

    /// Lists abuse reports in the moderation queue, optionally filtered by status.
    pub async fn list_abuse_report_queue(
        &self,
        status: Option<AbuseReportStatus>,
        limit: Option<usize>,
    ) -> Result<Vec<AbuseReportRecord>, SocialError> {
        let capped = limit
            .unwrap_or(DEFAULT_REPORT_QUEUE_LIMIT)
            .clamp(1, MAX_REPORT_QUEUE_LIMIT);
        self.store.list_abuse_report_queue(status, capped).await
    }

    /// Transitions an abuse report's moderation status.
    pub async fn update_abuse_report_status(
        &self,
        report_id: Uuid,
        status: AbuseReportStatus,
    ) -> Result<AbuseReportRecord, SocialError> {
        self.store
            .update_abuse_report_status(report_id, status)
            .await?
            .ok_or(SocialError::NotFound)
    }
}

#[derive(Default)]
struct InMemorySocialState {
    accounts: HashMap<Uuid, AccountDirectoryRecord>,
    team_visibilities: HashMap<Uuid, SocialProfileVisibility>,
    contact_book: HashMap<(Uuid, Uuid), ContactBookEntry>,
    friendships: HashMap<(Uuid, Uuid), FriendshipRecord>,
    blocks: HashMap<(Uuid, Uuid), AccountBlockRecord>,
    published_channels: HashMap<Uuid, PublishedChannelInfo>,
    subscriptions: HashMap<(Uuid, Uuid), ChannelSubscriptionRecord>,
    dm_threads: HashMap<(Uuid, Uuid), DmThreadRecord>,
    dm_messages: HashMap<Uuid, Vec<DmMessageRecord>>,
    abuse_reports: Vec<AbuseReportRecord>,
}

/// In-memory [`SocialStore`] adapter for deterministic unit tests and local harnesses.
#[derive(Default)]
pub struct InMemorySocialStore {
    state: RwLock<InMemorySocialState>,
}

impl InMemorySocialStore {
    /// Creates an empty [`InMemorySocialStore`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or updates an account directory entry (for tests and local seeding).
    pub fn register_account(&self, record: AccountDirectoryRecord) {
        if let Ok(mut guard) = self.state.write() {
            guard.accounts.insert(record.account_id, record);
        }
    }

    /// Registers or updates a published channel (for tests and local seeding).
    pub fn register_published_channel(&self, channel: PublishedChannelInfo) {
        if let Ok(mut guard) = self.state.write() {
            guard.published_channels.insert(channel.id, channel);
        }
    }

    /// Updates an account profile's public visibility (for tests and local harnesses).
    pub fn set_account_visibility(&self, account_id: Uuid, visibility: SocialProfileVisibility) {
        if let Ok(mut guard) = self.state.write()
            && let Some(account) = guard.accounts.get_mut(&account_id)
        {
            account.visibility = visibility;
        }
    }

    /// Sets a team profile's public visibility (for tests and local harnesses).
    pub fn set_team_profile_visibility(&self, team_id: Uuid, visibility: SocialProfileVisibility) {
        if let Ok(mut guard) = self.state.write() {
            guard.team_visibilities.insert(team_id, visibility);
        }
    }

    /// Returns the total number of canonical friendship rows currently stored.
    pub fn friendship_row_count(&self) -> usize {
        self.state
            .read()
            .map(|guard| guard.friendships.len())
            .unwrap_or(0)
    }

    /// Returns the total number of DM thread rows currently stored.
    pub fn dm_thread_count(&self) -> usize {
        self.state
            .read()
            .map(|guard| guard.dm_threads.len())
            .unwrap_or(0)
    }
}

fn is_channel_owner_public(state: &InMemorySocialState, channel: &PublishedChannelInfo) -> bool {
    match channel.owner_kind {
        ChannelOwnerKind::Account => state
            .accounts
            .get(&channel.owner_id)
            .is_some_and(|acc| acc.visibility == SocialProfileVisibility::Public),
        ChannelOwnerKind::Team => state
            .team_visibilities
            .get(&channel.owner_id)
            .is_some_and(|vis| *vis == SocialProfileVisibility::Public),
    }
}

impl SocialStore for InMemorySocialStore {
    fn upsert_contact_book_entry<'a>(
        &'a self,
        entry: ContactBookEntry,
    ) -> SocialFuture<'a, ContactBookEntry> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            guard.contact_book.insert(
                (entry.owner_account_id, entry.target_account_id),
                entry.clone(),
            );
            Ok(entry)
        })
    }

    fn get_contact_book_entry<'a>(
        &'a self,
        owner: Uuid,
        target: Uuid,
    ) -> SocialFuture<'a, Option<ContactBookEntry>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard.contact_book.get(&(owner, target)).cloned())
        })
    }

    fn list_contact_book_entries<'a>(
        &'a self,
        owner: Uuid,
    ) -> SocialFuture<'a, Vec<ContactBookEntry>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .contact_book
                .values()
                .filter(|row| row.owner_account_id == owner)
                .cloned()
                .collect())
        })
    }

    fn delete_contact_book_entry<'a>(
        &'a self,
        owner: Uuid,
        target: Uuid,
    ) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard.contact_book.remove(&(owner, target)).is_some())
        })
    }

    fn get_friendship<'a>(
        &'a self,
        low: Uuid,
        high: Uuid,
    ) -> SocialFuture<'a, Option<FriendshipRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard.friendships.get(&(low, high)).cloned())
        })
    }

    fn upsert_friendship<'a>(
        &'a self,
        record: FriendshipRecord,
    ) -> SocialFuture<'a, FriendshipRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            guard
                .friendships
                .insert((record.account_low, record.account_high), record.clone());
            Ok(record)
        })
    }

    fn list_friendships_for_account<'a>(
        &'a self,
        account_id: Uuid,
        status: Option<FriendshipStatus>,
    ) -> SocialFuture<'a, Vec<FriendshipRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .friendships
                .values()
                .filter(|row| {
                    row.involves(account_id)
                        && status.map(|wanted| row.status == wanted).unwrap_or(true)
                })
                .cloned()
                .collect())
        })
    }

    fn block_account_and_sever_relations<'a>(
        &'a self,
        block: AccountBlockRecord,
    ) -> SocialFuture<'a, AccountBlockRecord> {
        Box::pin(async move {
            let (low, high) =
                canonical_account_pair(block.blocker_account_id, block.blocked_account_id)?;
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;

            guard.blocks.insert(
                (block.blocker_account_id, block.blocked_account_id),
                block.clone(),
            );

            // Sever any active or pending friendship on the canonical pair.
            if let Some(friendship) = guard.friendships.get_mut(&(low, high))
                && matches!(
                    friendship.status,
                    FriendshipStatus::Pending | FriendshipStatus::Accepted
                )
            {
                friendship.status = FriendshipStatus::Removed;
                friendship.updated_at = block.created_at;
            }

            // Sever mutual published-channel subscriptions in both directions.
            let channels_owned_by_pair: HashMap<Uuid, Uuid> = guard
                .published_channels
                .values()
                .filter(|ch| ch.owner_kind == ChannelOwnerKind::Account)
                .map(|ch| (ch.id, ch.owner_id))
                .collect();
            let blocker = block.blocker_account_id;
            let blocked = block.blocked_account_id;
            guard
                .subscriptions
                .retain(|(sub_account, channel_id), _| {
                    match channels_owned_by_pair.get(channel_id) {
                        Some(&owner_id)
                            if (*sub_account == blocker && owner_id == blocked)
                                || (*sub_account == blocked && owner_id == blocker) =>
                        {
                            false
                        }
                        _ => true,
                    }
                });

            Ok(block)
        })
    }

    fn unblock_account<'a>(&'a self, blocker: Uuid, blocked: Uuid) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard.blocks.remove(&(blocker, blocked)).is_some())
        })
    }

    fn is_blocked_either_way<'a>(&'a self, a: Uuid, b: Uuid) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard.blocks.contains_key(&(a, b)) || guard.blocks.contains_key(&(b, a)))
        })
    }

    fn list_blocked_accounts<'a>(
        &'a self,
        blocker: Uuid,
    ) -> SocialFuture<'a, Vec<AccountBlockRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            let mut rows: Vec<AccountBlockRecord> = guard
                .blocks
                .values()
                .filter(|row| row.blocker_account_id == blocker)
                .cloned()
                .collect();
            rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            Ok(rows)
        })
    }

    fn get_account_summary<'a>(
        &'a self,
        account_id: Uuid,
    ) -> SocialFuture<'a, SocialAccountSummary> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .accounts
                .get(&account_id)
                .map(SocialAccountSummary::from_directory)
                .unwrap_or_else(|| SocialAccountSummary::opaque(account_id)))
        })
    }

    fn get_dm_policy<'a>(&'a self, account_id: Uuid) -> SocialFuture<'a, DmPolicy> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .accounts
                .get(&account_id)
                .map(|acc| acc.dm_policy)
                .unwrap_or_default())
        })
    }

    fn set_dm_policy<'a>(
        &'a self,
        account_id: Uuid,
        policy: DmPolicy,
        _now: DateTime<Utc>,
    ) -> SocialFuture<'a, DmPolicy> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            let entry =
                guard
                    .accounts
                    .entry(account_id)
                    .or_insert_with(|| AccountDirectoryRecord {
                        account_id,
                        handle: None,
                        display_name: None,
                        avatar_url: None,
                        visibility: SocialProfileVisibility::Private,
                        show_rox_email: false,
                        dm_policy: policy,
                        external_login_email: None,
                        team_memberships: Vec::new(),
                    });
            entry.dm_policy = policy;
            Ok(policy)
        })
    }

    fn search_public_account_profiles<'a>(
        &'a self,
        query_lower: &'a str,
        limit: usize,
    ) -> SocialFuture<'a, Vec<SocialAccountSummary>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            // Strictly search ONLY public account profiles by handle or display_name.
            // Never inspect private profiles, external_login_email, or team_memberships.
            let mut matches: Vec<SocialAccountSummary> = guard
                .accounts
                .values()
                .filter(|acc| acc.visibility == SocialProfileVisibility::Public)
                .filter(|acc| {
                    matches_query(acc.handle.as_deref(), query_lower)
                        || matches_query(acc.display_name.as_deref(), query_lower)
                })
                .map(SocialAccountSummary::from_directory)
                .collect();
            matches.sort_by(|a, b| a.handle.cmp(&b.handle));
            matches.truncate(limit);
            Ok(matches)
        })
    }

    fn get_published_channel<'a>(
        &'a self,
        published_channel_id: Uuid,
    ) -> SocialFuture<'a, Option<PublishedChannelInfo>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .published_channels
                .get(&published_channel_id)
                .filter(|channel| is_channel_owner_public(&guard, channel))
                .cloned())
        })
    }

    fn upsert_channel_subscription<'a>(
        &'a self,
        subscription: ChannelSubscriptionRecord,
    ) -> SocialFuture<'a, ChannelSubscriptionRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            guard.subscriptions.insert(
                (subscription.account_id, subscription.published_channel_id),
                subscription.clone(),
            );
            Ok(subscription)
        })
    }

    fn delete_channel_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .subscriptions
                .remove(&(account_id, published_channel_id))
                .is_some())
        })
    }

    fn list_channel_subscriptions<'a>(
        &'a self,
        account_id: Uuid,
    ) -> SocialFuture<'a, Vec<ChannelSubscriptionRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .subscriptions
                .values()
                .filter(|sub| sub.account_id == account_id)
                .filter(|sub| {
                    guard
                        .published_channels
                        .get(&sub.published_channel_id)
                        .is_some_and(|ch| ch.is_published && is_channel_owner_public(&guard, ch))
                })
                .cloned()
                .collect())
        })
    }

    fn get_dm_thread<'a>(
        &'a self,
        low: Uuid,
        high: Uuid,
    ) -> SocialFuture<'a, Option<DmThreadRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard.dm_threads.get(&(low, high)).cloned())
        })
    }

    fn upsert_dm_thread<'a>(&'a self, thread: DmThreadRecord) -> SocialFuture<'a, DmThreadRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            guard
                .dm_threads
                .insert((thread.account_low, thread.account_high), thread.clone());
            Ok(thread)
        })
    }

    fn insert_dm_message<'a>(
        &'a self,
        message: DmMessageRecord,
    ) -> SocialFuture<'a, DmMessageRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            guard
                .dm_messages
                .entry(message.thread_id)
                .or_default()
                .push(message.clone());
            Ok(message)
        })
    }

    fn list_dm_messages<'a>(&'a self, thread_id: Uuid) -> SocialFuture<'a, Vec<DmMessageRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .dm_messages
                .get(&thread_id)
                .cloned()
                .unwrap_or_default())
        })
    }

    fn count_dm_messages_by_sender<'a>(
        &'a self,
        thread_id: Uuid,
        sender: Uuid,
    ) -> SocialFuture<'a, usize> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .dm_messages
                .get(&thread_id)
                .map(|msgs| {
                    msgs.iter()
                        .filter(|msg| msg.sender_account_id == sender)
                        .count()
                })
                .unwrap_or(0))
        })
    }

    fn insert_abuse_report<'a>(
        &'a self,
        report: AbuseReportRecord,
    ) -> SocialFuture<'a, AbuseReportRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            guard.abuse_reports.push(report.clone());
            Ok(report)
        })
    }

    fn list_abuse_reports_by_reporter<'a>(
        &'a self,
        reporter: Uuid,
    ) -> SocialFuture<'a, Vec<AbuseReportRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .abuse_reports
                .iter()
                .filter(|row| row.reporter_account_id == reporter)
                .cloned()
                .collect())
        })
    }

    fn list_abuse_report_queue<'a>(
        &'a self,
        status: Option<AbuseReportStatus>,
        limit: usize,
    ) -> SocialFuture<'a, Vec<AbuseReportRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            Ok(guard
                .abuse_reports
                .iter()
                .filter(|row| status.map(|wanted| row.status == wanted).unwrap_or(true))
                .take(limit)
                .cloned()
                .collect())
        })
    }

    fn update_abuse_report_status<'a>(
        &'a self,
        report_id: Uuid,
        status: AbuseReportStatus,
    ) -> SocialFuture<'a, Option<AbuseReportRecord>> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| SocialError::Storage("store lock poisoned".to_owned()))?;
            let Some(report) = guard.abuse_reports.iter_mut().find(|r| r.id == report_id) else {
                return Ok(None);
            };
            report.status = status;
            Ok(Some(report.clone()))
        })
    }
}

#[cfg(feature = "outbound")]
mod pg {
    use super::*;
    use sqlx::postgres::PgRow;
    use sqlx::{PgPool, Row as _};

    #[derive(Default)]
    struct LocalDmCache {
        threads: HashMap<(Uuid, Uuid), DmThreadRecord>,
        messages: HashMap<Uuid, Vec<DmMessageRecord>>,
    }

    /// PostgreSQL [`SocialStore`] backed by `contact_book_entries`, `friendships`,
    /// `account_blocks`, `abuse_reports`, `public_profiles`, `handles`,
    /// `published_channels`, and `channel_subscriptions`.
    ///
    /// Uses runtime `sqlx::query` / `sqlx::query_scalar` calls so offline `.sqlx` caches
    /// remain untouched. Never queries external login email columns.
    #[derive(Clone)]
    pub struct PgSocialStore {
        pool: PgPool,
        dm_cache: Arc<RwLock<LocalDmCache>>,
    }

    impl PgSocialStore {
        /// Wraps a PostgreSQL connection pool.
        pub fn new(pool: PgPool) -> Self {
            Self {
                pool,
                dm_cache: Arc::new(RwLock::new(LocalDmCache::default())),
            }
        }
    }

    fn map_sqlx_err(err: sqlx::Error) -> SocialError {
        SocialError::Storage(err.to_string())
    }

    fn escape_like_pattern(input: &str) -> String {
        let mut escaped = String::with_capacity(input.len() + 2);
        escaped.push('%');
        for ch in input.chars() {
            match ch {
                '\\' | '%' | '_' => {
                    escaped.push('\\');
                    escaped.push(ch);
                }
                other => escaped.push(other),
            }
        }
        escaped.push('%');
        escaped
    }

    fn row_to_contact_book_entry(row: &PgRow) -> Result<ContactBookEntry, SocialError> {
        Ok(ContactBookEntry {
            owner_account_id: row.try_get("owner_account_id").map_err(map_sqlx_err)?,
            target_account_id: row.try_get("target_account_id").map_err(map_sqlx_err)?,
            nickname: row.try_get("nickname").map_err(map_sqlx_err)?,
            private_note: row.try_get("private_note").map_err(map_sqlx_err)?,
            tags: row.try_get("tags").map_err(map_sqlx_err)?,
            is_favorite: row.try_get("is_favorite").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
            updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
        })
    }

    fn row_to_friendship(row: &PgRow) -> Result<FriendshipRecord, SocialError> {
        let status_str: String = row.try_get("status").map_err(map_sqlx_err)?;
        Ok(FriendshipRecord {
            account_low: row.try_get("account_low").map_err(map_sqlx_err)?,
            account_high: row.try_get("account_high").map_err(map_sqlx_err)?,
            initiator_account_id: row.try_get("initiator_account_id").map_err(map_sqlx_err)?,
            status: FriendshipStatus::parse(&status_str)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
            updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
        })
    }

    fn row_to_block(row: &PgRow) -> Result<AccountBlockRecord, SocialError> {
        Ok(AccountBlockRecord {
            blocker_account_id: row.try_get("blocker_account_id").map_err(map_sqlx_err)?,
            blocked_account_id: row.try_get("blocked_account_id").map_err(map_sqlx_err)?,
            reason: row.try_get("reason").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        })
    }

    fn row_to_subscription(row: &PgRow) -> Result<ChannelSubscriptionRecord, SocialError> {
        Ok(ChannelSubscriptionRecord {
            account_id: row.try_get("account_id").map_err(map_sqlx_err)?,
            published_channel_id: row.try_get("published_channel_id").map_err(map_sqlx_err)?,
            notifications_enabled: row.try_get("notifications_enabled").map_err(map_sqlx_err)?,
            read_cursor: row.try_get("read_cursor").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        })
    }

    fn row_to_abuse_report(row: &PgRow) -> Result<AbuseReportRecord, SocialError> {
        let target_kind_str: String = row.try_get("target_kind").map_err(map_sqlx_err)?;
        let status_str: String = row.try_get("status").map_err(map_sqlx_err)?;
        Ok(AbuseReportRecord {
            id: row.try_get("id").map_err(map_sqlx_err)?,
            reporter_account_id: row.try_get("reporter_account_id").map_err(map_sqlx_err)?,
            target_kind: AbuseTargetKind::parse(&target_kind_str)?,
            target_id: row.try_get("target_id").map_err(map_sqlx_err)?,
            category: row.try_get("category").map_err(map_sqlx_err)?,
            summary: row.try_get("summary").map_err(map_sqlx_err)?,
            status: AbuseReportStatus::parse(&status_str)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        })
    }

    fn row_to_account_summary(row: &PgRow) -> Result<SocialAccountSummary, SocialError> {
        let account_id: Uuid = row.try_get("account_id").map_err(map_sqlx_err)?;
        let handle: Option<String> = row.try_get("handle").map_err(map_sqlx_err)?;
        let display_name: Option<String> = row.try_get("display_name").map_err(map_sqlx_err)?;
        let avatar_url: Option<String> = row.try_get("avatar_public_url").map_err(map_sqlx_err)?;
        let show_rox_email: bool = row.try_get("show_rox_email").map_err(map_sqlx_err)?;
        let rox_email = if show_rox_email {
            handle.as_deref().map(|h| format!("{h}@{ROX_MAIL_DOMAIN}"))
        } else {
            None
        };
        Ok(SocialAccountSummary {
            account_id,
            handle,
            display_name,
            avatar_url,
            rox_email,
        })
    }

    impl SocialStore for PgSocialStore {
        fn upsert_contact_book_entry<'a>(
            &'a self,
            entry: ContactBookEntry,
        ) -> SocialFuture<'a, ContactBookEntry> {
            Box::pin(async move {
                let row = sqlx::query(
                    "INSERT INTO contact_book_entries ( \
                         owner_account_id, target_account_id, nickname, private_note, \
                         tags, is_favorite, created_at, updated_at \
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                     ON CONFLICT (owner_account_id, target_account_id) DO UPDATE SET \
                         nickname = EXCLUDED.nickname, \
                         private_note = EXCLUDED.private_note, \
                         tags = EXCLUDED.tags, \
                         is_favorite = EXCLUDED.is_favorite, \
                         updated_at = EXCLUDED.updated_at \
                     RETURNING owner_account_id, target_account_id, nickname, private_note, \
                               tags, is_favorite, created_at, updated_at",
                )
                .bind(entry.owner_account_id)
                .bind(entry.target_account_id)
                .bind(&entry.nickname)
                .bind(&entry.private_note)
                .bind(&entry.tags)
                .bind(entry.is_favorite)
                .bind(entry.created_at)
                .bind(entry.updated_at)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row_to_contact_book_entry(&row)
            })
        }

        fn get_contact_book_entry<'a>(
            &'a self,
            owner: Uuid,
            target: Uuid,
        ) -> SocialFuture<'a, Option<ContactBookEntry>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT owner_account_id, target_account_id, nickname, private_note, \
                            tags, is_favorite, created_at, updated_at \
                     FROM contact_book_entries \
                     WHERE owner_account_id = $1 AND target_account_id = $2",
                )
                .bind(owner)
                .bind(target)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_contact_book_entry).transpose()
            })
        }

        fn list_contact_book_entries<'a>(
            &'a self,
            owner: Uuid,
        ) -> SocialFuture<'a, Vec<ContactBookEntry>> {
            Box::pin(async move {
                let rows = sqlx::query(
                    "SELECT owner_account_id, target_account_id, nickname, private_note, \
                            tags, is_favorite, created_at, updated_at \
                     FROM contact_book_entries \
                     WHERE owner_account_id = $1 \
                     ORDER BY is_favorite DESC, updated_at DESC",
                )
                .bind(owner)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                rows.iter().map(row_to_contact_book_entry).collect()
            })
        }

        fn delete_contact_book_entry<'a>(
            &'a self,
            owner: Uuid,
            target: Uuid,
        ) -> SocialFuture<'a, bool> {
            Box::pin(async move {
                let res = sqlx::query(
                    "DELETE FROM contact_book_entries \
                     WHERE owner_account_id = $1 AND target_account_id = $2",
                )
                .bind(owner)
                .bind(target)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(res.rows_affected() > 0)
            })
        }

        fn get_friendship<'a>(
            &'a self,
            low: Uuid,
            high: Uuid,
        ) -> SocialFuture<'a, Option<FriendshipRecord>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT account_low, account_high, initiator_account_id, status, \
                            created_at, updated_at \
                     FROM friendships \
                     WHERE account_low = $1 AND account_high = $2",
                )
                .bind(low)
                .bind(high)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_friendship).transpose()
            })
        }

        fn upsert_friendship<'a>(
            &'a self,
            record: FriendshipRecord,
        ) -> SocialFuture<'a, FriendshipRecord> {
            Box::pin(async move {
                let row = sqlx::query(
                    "INSERT INTO friendships ( \
                         account_low, account_high, initiator_account_id, status, \
                         created_at, updated_at \
                     ) VALUES ($1, $2, $3, $4, $5, $6) \
                     ON CONFLICT (account_low, account_high) DO UPDATE SET \
                         initiator_account_id = EXCLUDED.initiator_account_id, \
                         status = EXCLUDED.status, \
                         updated_at = EXCLUDED.updated_at \
                     RETURNING account_low, account_high, initiator_account_id, status, \
                               created_at, updated_at",
                )
                .bind(record.account_low)
                .bind(record.account_high)
                .bind(record.initiator_account_id)
                .bind(record.status.as_str())
                .bind(record.created_at)
                .bind(record.updated_at)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row_to_friendship(&row)
            })
        }

        fn list_friendships_for_account<'a>(
            &'a self,
            account_id: Uuid,
            status: Option<FriendshipStatus>,
        ) -> SocialFuture<'a, Vec<FriendshipRecord>> {
            Box::pin(async move {
                let rows = if let Some(status) = status {
                    sqlx::query(
                        "SELECT account_low, account_high, initiator_account_id, status, \
                                created_at, updated_at \
                         FROM friendships \
                         WHERE (account_low = $1 OR account_high = $1) \
                           AND status = $2 \
                         ORDER BY updated_at DESC",
                    )
                    .bind(account_id)
                    .bind(status.as_str())
                    .fetch_all(&self.pool)
                    .await
                    .map_err(map_sqlx_err)?
                } else {
                    sqlx::query(
                        "SELECT account_low, account_high, initiator_account_id, status, \
                                created_at, updated_at \
                         FROM friendships \
                         WHERE account_low = $1 OR account_high = $1 \
                         ORDER BY updated_at DESC",
                    )
                    .bind(account_id)
                    .fetch_all(&self.pool)
                    .await
                    .map_err(map_sqlx_err)?
                };

                rows.iter().map(row_to_friendship).collect()
            })
        }

        fn block_account_and_sever_relations<'a>(
            &'a self,
            block: AccountBlockRecord,
        ) -> SocialFuture<'a, AccountBlockRecord> {
            Box::pin(async move {
                let (low, high) =
                    canonical_account_pair(block.blocker_account_id, block.blocked_account_id)?;
                let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

                let row = sqlx::query(
                    "INSERT INTO account_blocks ( \
                         blocker_account_id, blocked_account_id, reason, created_at \
                     ) VALUES ($1, $2, $3, $4) \
                     ON CONFLICT (blocker_account_id, blocked_account_id) DO UPDATE SET \
                         reason = EXCLUDED.reason \
                     RETURNING blocker_account_id, blocked_account_id, reason, created_at",
                )
                .bind(block.blocker_account_id)
                .bind(block.blocked_account_id)
                .bind(&block.reason)
                .bind(block.created_at)
                .fetch_one(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                sqlx::query(
                    "UPDATE friendships \
                     SET status = 'removed', updated_at = $3 \
                     WHERE account_low = $1 AND account_high = $2 \
                       AND status IN ('pending', 'accepted')",
                )
                .bind(low)
                .bind(high)
                .bind(block.created_at)
                .execute(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                sqlx::query(
                    "DELETE FROM channel_subscriptions cs \
                     USING published_channels pc \
                     WHERE cs.published_channel_id = pc.id \
                       AND pc.owner_kind = 'account' \
                       AND ( \
                           (cs.account_id = $1 AND pc.owner_id = $2) \
                           OR (cs.account_id = $2 AND pc.owner_id = $1) \
                       )",
                )
                .bind(block.blocker_account_id)
                .bind(block.blocked_account_id)
                .execute(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                tx.commit().await.map_err(map_sqlx_err)?;
                row_to_block(&row)
            })
        }

        fn unblock_account<'a>(&'a self, blocker: Uuid, blocked: Uuid) -> SocialFuture<'a, bool> {
            Box::pin(async move {
                let res = sqlx::query(
                    "DELETE FROM account_blocks \
                     WHERE blocker_account_id = $1 AND blocked_account_id = $2",
                )
                .bind(blocker)
                .bind(blocked)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(res.rows_affected() > 0)
            })
        }

        fn is_blocked_either_way<'a>(&'a self, a: Uuid, b: Uuid) -> SocialFuture<'a, bool> {
            Box::pin(async move {
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS( \
                         SELECT 1 FROM account_blocks \
                         WHERE (blocker_account_id = $1 AND blocked_account_id = $2) \
                            OR (blocker_account_id = $2 AND blocked_account_id = $1) \
                     )",
                )
                .bind(a)
                .bind(b)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(exists)
            })
        }

        fn list_blocked_accounts<'a>(
            &'a self,
            blocker: Uuid,
        ) -> SocialFuture<'a, Vec<AccountBlockRecord>> {
            Box::pin(async move {
                let rows = sqlx::query(
                    "SELECT blocker_account_id, blocked_account_id, reason, created_at \
                     FROM account_blocks \
                     WHERE blocker_account_id = $1 \
                     ORDER BY created_at DESC",
                )
                .bind(blocker)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                rows.iter().map(row_to_block).collect()
            })
        }

        fn get_account_summary<'a>(
            &'a self,
            account_id: Uuid,
        ) -> SocialFuture<'a, SocialAccountSummary> {
            Box::pin(async move {
                // Queries ONLY handles and public_profiles (never external login email).
                let row = sqlx::query(
                    "SELECT $1::uuid AS account_id, \
                            h.normalized AS handle, \
                            pp.display_name, \
                            pp.avatar_public_url, \
                            COALESCE(pp.visibility = 'public' AND pp.show_rox_email, FALSE) AS show_rox_email \
                     FROM (SELECT 1) AS _one \
                     LEFT JOIN handles h \
                       ON h.account_id = $1 AND h.owner_kind = 'account' AND h.state = 'active' \
                     LEFT JOIN public_profiles pp \
                       ON pp.owner_kind = 'account' AND pp.owner_id = $1",
                )
                .bind(account_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                match row {
                    Some(row) => row_to_account_summary(&row),
                    None => Ok(SocialAccountSummary::opaque(account_id)),
                }
            })
        }

        fn get_dm_policy<'a>(&'a self, account_id: Uuid) -> SocialFuture<'a, DmPolicy> {
            Box::pin(async move {
                let raw: Option<String> = sqlx::query_scalar(
                    "SELECT dm_policy \
                     FROM public_profiles \
                     WHERE owner_kind = 'account' AND owner_id = $1",
                )
                .bind(account_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                match raw {
                    Some(value) => DmPolicy::parse(&value),
                    None => Ok(DmPolicy::default()),
                }
            })
        }

        fn set_dm_policy<'a>(
            &'a self,
            account_id: Uuid,
            policy: DmPolicy,
            now: DateTime<Utc>,
        ) -> SocialFuture<'a, DmPolicy> {
            Box::pin(async move {
                sqlx::query(
                    "INSERT INTO public_profiles ( \
                         owner_kind, owner_id, dm_policy, version, updated_at \
                     ) VALUES ('account', $1, $2, 1, $3) \
                     ON CONFLICT (owner_kind, owner_id) DO UPDATE SET \
                         dm_policy = EXCLUDED.dm_policy, \
                         version = public_profiles.version + 1, \
                         updated_at = EXCLUDED.updated_at",
                )
                .bind(account_id)
                .bind(policy.as_str())
                .bind(now)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(policy)
            })
        }

        fn search_public_account_profiles<'a>(
            &'a self,
            query_lower: &'a str,
            limit: usize,
        ) -> SocialFuture<'a, Vec<SocialAccountSummary>> {
            Box::pin(async move {
                let pattern = escape_like_pattern(query_lower);
                let rows = sqlx::query(
                    "SELECT pp.owner_id AS account_id, \
                            h.normalized AS handle, \
                            pp.display_name, \
                            pp.avatar_public_url, \
                            pp.show_rox_email \
                     FROM public_profiles pp \
                     LEFT JOIN handles h \
                       ON h.account_id = pp.owner_id \
                      AND h.owner_kind = 'account' \
                      AND h.state = 'active' \
                     WHERE pp.owner_kind = 'account' \
                       AND pp.visibility = 'public' \
                       AND ( \
                           LOWER(COALESCE(h.normalized, '')) LIKE $1 ESCAPE '\\' \
                           OR LOWER(COALESCE(pp.display_name, '')) LIKE $1 ESCAPE '\\' \
                       ) \
                     ORDER BY h.normalized NULLS LAST, pp.owner_id \
                     LIMIT $2",
                )
                .bind(&pattern)
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                rows.iter().map(row_to_account_summary).collect()
            })
        }

        fn get_published_channel<'a>(
            &'a self,
            published_channel_id: Uuid,
        ) -> SocialFuture<'a, Option<PublishedChannelInfo>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT pc.id, pc.owner_kind, pc.owner_id, pc.slug, pc.title, \
                            pc.subscription_policy, \
                            (pc.published_at IS NOT NULL AND pc.unpublished_at IS NULL) AS is_published, \
                            h.normalized AS owner_handle \
                     FROM published_channels pc \
                     INNER JOIN public_profiles pp \
                       ON pp.owner_kind = pc.owner_kind \
                      AND pp.owner_id = pc.owner_id \
                      AND pp.visibility = 'public' \
                     LEFT JOIN handles h \
                       ON h.state = 'active' \
                      AND h.owner_kind = pc.owner_kind \
                      AND ( \
                          (pc.owner_kind = 'account' AND h.account_id = pc.owner_id) \
                          OR (pc.owner_kind = 'team' AND h.team_id = pc.owner_id) \
                      ) \
                     WHERE pc.id = $1",
                )
                .bind(published_channel_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                match row {
                    Some(row) => {
                        let owner_kind_str: String =
                            row.try_get("owner_kind").map_err(map_sqlx_err)?;
                        let policy_str: String =
                            row.try_get("subscription_policy").map_err(map_sqlx_err)?;
                        Ok(Some(PublishedChannelInfo {
                            id: row.try_get("id").map_err(map_sqlx_err)?,
                            owner_kind: ChannelOwnerKind::parse(&owner_kind_str)?,
                            owner_id: row.try_get("owner_id").map_err(map_sqlx_err)?,
                            owner_handle: row.try_get("owner_handle").map_err(map_sqlx_err)?,
                            slug: row.try_get("slug").map_err(map_sqlx_err)?,
                            title: row.try_get("title").map_err(map_sqlx_err)?,
                            subscription_policy: ChannelSubscriptionPolicy::parse(&policy_str)?,
                            is_published: row.try_get("is_published").map_err(map_sqlx_err)?,
                        }))
                    }
                    None => Ok(None),
                }
            })
        }

        fn upsert_channel_subscription<'a>(
            &'a self,
            subscription: ChannelSubscriptionRecord,
        ) -> SocialFuture<'a, ChannelSubscriptionRecord> {
            Box::pin(async move {
                let row = sqlx::query(
                    "INSERT INTO channel_subscriptions ( \
                         account_id, published_channel_id, notifications_enabled, \
                         read_cursor, created_at \
                     ) VALUES ($1, $2, $3, $4, $5) \
                     ON CONFLICT (account_id, published_channel_id) DO UPDATE SET \
                         notifications_enabled = EXCLUDED.notifications_enabled, \
                         read_cursor = EXCLUDED.read_cursor \
                     RETURNING account_id, published_channel_id, notifications_enabled, \
                               read_cursor, created_at",
                )
                .bind(subscription.account_id)
                .bind(subscription.published_channel_id)
                .bind(subscription.notifications_enabled)
                .bind(subscription.read_cursor)
                .bind(subscription.created_at)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row_to_subscription(&row)
            })
        }

        fn delete_channel_subscription<'a>(
            &'a self,
            account_id: Uuid,
            published_channel_id: Uuid,
        ) -> SocialFuture<'a, bool> {
            Box::pin(async move {
                let res = sqlx::query(
                    "DELETE FROM channel_subscriptions \
                     WHERE account_id = $1 AND published_channel_id = $2",
                )
                .bind(account_id)
                .bind(published_channel_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(res.rows_affected() > 0)
            })
        }

        fn list_channel_subscriptions<'a>(
            &'a self,
            account_id: Uuid,
        ) -> SocialFuture<'a, Vec<ChannelSubscriptionRecord>> {
            Box::pin(async move {
                let rows = sqlx::query(
                    "SELECT cs.account_id, cs.published_channel_id, cs.notifications_enabled, \
                            cs.read_cursor, cs.created_at \
                     FROM channel_subscriptions cs \
                     INNER JOIN published_channels pc \
                       ON pc.id = cs.published_channel_id \
                     INNER JOIN public_profiles pp \
                       ON pp.owner_kind = pc.owner_kind \
                      AND pp.owner_id = pc.owner_id \
                      AND pp.visibility = 'public' \
                     WHERE cs.account_id = $1 \
                       AND pc.published_at IS NOT NULL \
                       AND pc.unpublished_at IS NULL \
                     ORDER BY cs.created_at DESC",
                )
                .bind(account_id)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                rows.iter().map(row_to_subscription).collect()
            })
        }

        fn get_dm_thread<'a>(
            &'a self,
            low: Uuid,
            high: Uuid,
        ) -> SocialFuture<'a, Option<DmThreadRecord>> {
            Box::pin(async move {
                let guard = self
                    .dm_cache
                    .read()
                    .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
                Ok(guard.threads.get(&(low, high)).cloned())
            })
        }

        fn upsert_dm_thread<'a>(
            &'a self,
            thread: DmThreadRecord,
        ) -> SocialFuture<'a, DmThreadRecord> {
            Box::pin(async move {
                let mut guard = self
                    .dm_cache
                    .write()
                    .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
                guard
                    .threads
                    .insert((thread.account_low, thread.account_high), thread.clone());
                Ok(thread)
            })
        }

        fn insert_dm_message<'a>(
            &'a self,
            message: DmMessageRecord,
        ) -> SocialFuture<'a, DmMessageRecord> {
            Box::pin(async move {
                let mut guard = self
                    .dm_cache
                    .write()
                    .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
                guard
                    .messages
                    .entry(message.thread_id)
                    .or_default()
                    .push(message.clone());
                Ok(message)
            })
        }

        fn list_dm_messages<'a>(
            &'a self,
            thread_id: Uuid,
        ) -> SocialFuture<'a, Vec<DmMessageRecord>> {
            Box::pin(async move {
                let guard = self
                    .dm_cache
                    .read()
                    .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
                Ok(guard.messages.get(&thread_id).cloned().unwrap_or_default())
            })
        }

        fn count_dm_messages_by_sender<'a>(
            &'a self,
            thread_id: Uuid,
            sender: Uuid,
        ) -> SocialFuture<'a, usize> {
            Box::pin(async move {
                let guard = self
                    .dm_cache
                    .read()
                    .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
                Ok(guard
                    .messages
                    .get(&thread_id)
                    .map(|msgs| {
                        msgs.iter()
                            .filter(|msg| msg.sender_account_id == sender)
                            .count()
                    })
                    .unwrap_or(0))
            })
        }

        fn insert_abuse_report<'a>(
            &'a self,
            report: AbuseReportRecord,
        ) -> SocialFuture<'a, AbuseReportRecord> {
            Box::pin(async move {
                let row = sqlx::query(
                    "INSERT INTO abuse_reports ( \
                         id, reporter_account_id, target_kind, target_id, \
                         category, summary, status, created_at \
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                     RETURNING id, reporter_account_id, target_kind, target_id, \
                               category, summary, status, created_at",
                )
                .bind(report.id)
                .bind(report.reporter_account_id)
                .bind(report.target_kind.as_str())
                .bind(report.target_id)
                .bind(&report.category)
                .bind(&report.summary)
                .bind(report.status.as_str())
                .bind(report.created_at)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row_to_abuse_report(&row)
            })
        }

        fn list_abuse_reports_by_reporter<'a>(
            &'a self,
            reporter: Uuid,
        ) -> SocialFuture<'a, Vec<AbuseReportRecord>> {
            Box::pin(async move {
                let rows = sqlx::query(
                    "SELECT id, reporter_account_id, target_kind, target_id, \
                            category, summary, status, created_at \
                     FROM abuse_reports \
                     WHERE reporter_account_id = $1 \
                     ORDER BY created_at DESC",
                )
                .bind(reporter)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                rows.iter().map(row_to_abuse_report).collect()
            })
        }

        fn list_abuse_report_queue<'a>(
            &'a self,
            status: Option<AbuseReportStatus>,
            limit: usize,
        ) -> SocialFuture<'a, Vec<AbuseReportRecord>> {
            Box::pin(async move {
                let rows = if let Some(status) = status {
                    sqlx::query(
                        "SELECT id, reporter_account_id, target_kind, target_id, \
                                category, summary, status, created_at \
                         FROM abuse_reports \
                         WHERE status = $1 \
                         ORDER BY created_at ASC \
                         LIMIT $2",
                    )
                    .bind(status.as_str())
                    .bind(limit as i64)
                    .fetch_all(&self.pool)
                    .await
                    .map_err(map_sqlx_err)?
                } else {
                    sqlx::query(
                        "SELECT id, reporter_account_id, target_kind, target_id, \
                                category, summary, status, created_at \
                         FROM abuse_reports \
                         ORDER BY created_at ASC \
                         LIMIT $1",
                    )
                    .bind(limit as i64)
                    .fetch_all(&self.pool)
                    .await
                    .map_err(map_sqlx_err)?
                };
                rows.iter().map(row_to_abuse_report).collect()
            })
        }

        fn update_abuse_report_status<'a>(
            &'a self,
            report_id: Uuid,
            status: AbuseReportStatus,
        ) -> SocialFuture<'a, Option<AbuseReportRecord>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "UPDATE abuse_reports \
                     SET status = $2 \
                     WHERE id = $1 \
                     RETURNING id, reporter_account_id, target_kind, target_id, \
                               category, summary, status, created_at",
                )
                .bind(report_id)
                .bind(status.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_abuse_report).transpose()
            })
        }
    }
}

#[cfg(feature = "outbound")]
pub use pg::PgSocialStore;

#[cfg(feature = "axum")]
mod http {
    use super::*;
    use axum::extract::{Path, Query, State};
    use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
    use axum::response::{IntoResponse, Response};
    use axum::routing::{delete, get, post};
    use axum::{Json, Router};

    /// Resolves the authenticated caller's opaque `account_id` from incoming HTTP headers.
    ///
    /// Implementations must fail closed with [`SocialError::Unauthorized`] when no
    /// verified account identity is present.
    pub trait SocialAuthResolver: Send + Sync {
        /// Authenticates incoming HTTP headers into an opaque `account_id`.
        fn resolve_account_id<'a>(&'a self, headers: &'a HeaderMap) -> SocialFuture<'a, Uuid>;
    }

    struct SocialRouterState<S: SocialStore, A: SocialAuthResolver> {
        service: Arc<SocialService<S>>,
        auth: Arc<A>,
    }

    impl<S: SocialStore, A: SocialAuthResolver> Clone for SocialRouterState<S, A> {
        fn clone(&self) -> Self {
            Self {
                service: Arc::clone(&self.service),
                auth: Arc::clone(&self.auth),
            }
        }
    }

    #[derive(Serialize)]
    struct ErrorBody {
        error: &'static str,
    }

    fn error_to_response(err: SocialError) -> Response {
        match err {
            SocialError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                Json(ErrorBody {
                    error: "unauthorized",
                }),
            )
                .into_response(),
            SocialError::Forbidden => (
                StatusCode::FORBIDDEN,
                Json(ErrorBody { error: "forbidden" }),
            )
                .into_response(),
            SocialError::Blocked => {
                (StatusCode::FORBIDDEN, Json(ErrorBody { error: "blocked" })).into_response()
            }
            SocialError::DmNotAllowed(_) => (
                StatusCode::FORBIDDEN,
                Json(ErrorBody {
                    error: "dm_not_allowed",
                }),
            )
                .into_response(),
            SocialError::DmRequestPending => (
                StatusCode::FORBIDDEN,
                Json(ErrorBody {
                    error: "dm_request_pending",
                }),
            )
                .into_response(),
            SocialError::NotFound => (
                StatusCode::NOT_FOUND,
                Json(ErrorBody { error: "not_found" }),
            )
                .into_response(),
            SocialError::InvalidInput(_) => (
                StatusCode::BAD_REQUEST,
                Json(ErrorBody {
                    error: "invalid_input",
                }),
            )
                .into_response(),
            SocialError::InvalidState(_) => (
                StatusCode::CONFLICT,
                Json(ErrorBody {
                    error: "invalid_state",
                }),
            )
                .into_response(),
            SocialError::RateLimited {
                retry_after_secs, ..
            } => {
                let mut headers = HeaderMap::new();
                if let Ok(val) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                    headers.insert(header::RETRY_AFTER, val);
                }
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    headers,
                    Json(ErrorBody {
                        error: "rate_limited",
                    }),
                )
                    .into_response()
            }
            SocialError::Storage(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorBody {
                    error: "internal_error",
                }),
            )
                .into_response(),
        }
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SearchQueryParams {
        q: String,
        limit: Option<usize>,
    }

    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct BlockAccountBody {
        reason: Option<String>,
    }

    #[derive(Deserialize, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct DmPolicyBody {
        dm_policy: DmPolicy,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SendDmMessageBody {
        body: String,
    }

    /// Builds the RX-08 social relationships HTTP router exposing the Contacts tabs
    /// (`All`, `Friends`, `Requests`, `Subscriptions`, `Blocked`), search, DM policy/check,
    /// deterministic DM threads, and abuse reports.
    pub fn social_router<S, A>(service: Arc<SocialService<S>>, auth: Arc<A>) -> Router
    where
        S: SocialStore + 'static,
        A: SocialAuthResolver + 'static,
    {
        let state = SocialRouterState { service, auth };
        Router::new()
            // Tab: All (personal contact book) & search
            .route("/social/contacts", get(list_contact_book_handler::<S, A>))
            .route(
                "/social/contacts/{target_account_id}",
                get(get_contact_book_entry_handler::<S, A>)
                    .put(upsert_contact_book_entry_handler::<S, A>)
                    .delete(delete_contact_book_entry_handler::<S, A>),
            )
            .route("/social/search", get(search_social_handler::<S, A>))
            // Tab: Friends & Requests
            .route("/social/friends", get(list_friends_handler::<S, A>))
            .route(
                "/social/friends/{peer_account_id}",
                delete(remove_friend_handler::<S, A>),
            )
            .route(
                "/social/friends/requests",
                get(list_friend_requests_handler::<S, A>),
            )
            .route(
                "/social/friends/requests/{target_account_id}",
                post(send_friend_request_handler::<S, A>),
            )
            .route(
                "/social/friends/requests/{peer_account_id}/accept",
                post(accept_friend_request_handler::<S, A>),
            )
            .route(
                "/social/friends/requests/{peer_account_id}/decline",
                post(decline_friend_request_handler::<S, A>),
            )
            .route(
                "/social/friends/requests/{peer_account_id}/cancel",
                post(cancel_friend_request_handler::<S, A>),
            )
            // Tab: Subscriptions
            .route(
                "/social/subscriptions",
                get(list_subscriptions_handler::<S, A>),
            )
            .route(
                "/social/subscriptions/{published_channel_id}",
                post(subscribe_channel_handler::<S, A>).delete(unsubscribe_channel_handler::<S, A>),
            )
            // Tab: Blocked
            .route("/social/blocked", get(list_blocked_handler::<S, A>))
            .route(
                "/social/blocked/{target_account_id}",
                post(block_account_handler::<S, A>).delete(unblock_account_handler::<S, A>),
            )
            // DM Policy, DM Check, and deterministic DM Thread ("Message" action)
            .route(
                "/social/dm/policy",
                get(get_dm_policy_handler::<S, A>).put(set_dm_policy_handler::<S, A>),
            )
            .route(
                "/social/dm/check/{target_account_id}",
                get(check_dm_access_handler::<S, A>),
            )
            .route(
                "/social/dm/threads/{target_account_id}",
                post(get_or_create_dm_thread_handler::<S, A>),
            )
            .route(
                "/social/dm/threads/{target_account_id}/messages",
                post(send_dm_message_handler::<S, A>),
            )
            .route(
                "/social/dm/threads/{peer_account_id}/accept",
                post(accept_dm_request_handler::<S, A>),
            )
            .route(
                "/social/dm/threads/{peer_account_id}/decline",
                post(decline_dm_request_handler::<S, A>),
            )
            // Abuse Reports
            .route(
                "/social/reports",
                get(list_my_reports_handler::<S, A>).post(submit_report_handler::<S, A>),
            )
            .with_state(state)
    }

    async fn list_contact_book_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_contact_book(actor).await {
            Ok(entries) => (StatusCode::OK, Json(entries)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn get_contact_book_entry_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .get_contact_book_entry(actor, actor, target_account_id)
            .await
        {
            Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn upsert_contact_book_entry_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
        Json(body): Json<UpsertContactBookInput>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .upsert_contact_book_entry(actor, target_account_id, body)
            .await
        {
            Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn delete_contact_book_entry_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .remove_contact_book_entry(actor, target_account_id)
            .await
        {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn search_social_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Query(params): Query<SearchQueryParams>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .search_contacts_and_public(actor, &params.q, params.limit)
            .await
        {
            Ok(hits) => (StatusCode::OK, Json(hits)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn list_friends_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_friends(actor).await {
            Ok(friends) => (StatusCode::OK, Json(friends)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn remove_friend_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(peer_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.remove_friend(actor, peer_account_id).await {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn list_friend_requests_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_friend_requests(actor).await {
            Ok(tab) => (StatusCode::OK, Json(tab)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn send_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .send_friend_request(actor, target_account_id)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn accept_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(peer_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .accept_friend_request(actor, peer_account_id)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn decline_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(peer_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .decline_friend_request(actor, peer_account_id)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn cancel_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(peer_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .cancel_friend_request(actor, peer_account_id)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn list_subscriptions_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_subscriptions(actor).await {
            Ok(subs) => (StatusCode::OK, Json(subs)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn subscribe_channel_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(published_channel_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .subscribe_to_channel(actor, published_channel_id)
            .await
        {
            Ok(sub) => (StatusCode::OK, Json(sub)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn unsubscribe_channel_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(published_channel_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .unsubscribe_from_channel(actor, published_channel_id)
            .await
        {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn list_blocked_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_blocked_accounts(actor).await {
            Ok(rows) => (StatusCode::OK, Json(rows)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn block_account_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
        body: Option<Json<BlockAccountBody>>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        let reason = body.and_then(|Json(b)| b.reason);
        match state
            .service
            .block_account(actor, target_account_id, reason)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn unblock_account_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .unblock_account(actor, target_account_id)
            .await
        {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn get_dm_policy_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.get_dm_policy(actor).await {
            Ok(dm_policy) => (StatusCode::OK, Json(DmPolicyBody { dm_policy })).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn set_dm_policy_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Json(body): Json<DmPolicyBody>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.set_dm_policy(actor, body.dm_policy).await {
            Ok(dm_policy) => (StatusCode::OK, Json(DmPolicyBody { dm_policy })).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn check_dm_access_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .check_dm_access(actor, target_account_id)
            .await
        {
            Ok(check) => (StatusCode::OK, Json(check)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn get_or_create_dm_thread_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .get_or_create_dm_thread(actor, target_account_id)
            .await
        {
            Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn send_dm_message_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(target_account_id): Path<Uuid>,
        Json(payload): Json<SendDmMessageBody>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .send_dm_message(actor, target_account_id, &payload.body)
            .await
        {
            Ok(msg) => (StatusCode::CREATED, Json(msg)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn accept_dm_request_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(peer_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .accept_dm_request(actor, peer_account_id)
            .await
        {
            Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn decline_dm_request_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Path(peer_account_id): Path<Uuid>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .decline_dm_request(actor, peer_account_id)
            .await
        {
            Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn submit_report_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
        Json(input): Json<CreateAbuseReportInput>,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.submit_abuse_report(actor, input).await {
            Ok(report) => (StatusCode::CREATED, Json(report)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn list_my_reports_handler<S: SocialStore, A: SocialAuthResolver>(
        State(state): State<SocialRouterState<S, A>>,
        headers: HeaderMap,
    ) -> Response {
        let actor = match state.auth.resolve_account_id(&headers).await {
            Ok(id) => id,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_my_abuse_reports(actor).await {
            Ok(reports) => (StatusCode::OK, Json(reports)).into_response(),
            Err(err) => error_to_response(err),
        }
    }
}

#[cfg(feature = "axum")]
pub use http::{SocialAuthResolver, social_router};

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_account(
        store: &InMemorySocialStore,
        handle: &str,
        display_name: &str,
        visibility: SocialProfileVisibility,
        show_rox_email: bool,
        dm_policy: DmPolicy,
        external_login_email: &str,
    ) -> Uuid {
        let account_id = Uuid::now_v7();
        store.register_account(AccountDirectoryRecord {
            account_id,
            handle: Some(handle.to_owned()),
            display_name: Some(display_name.to_owned()),
            avatar_url: Some(format!("https://cdn.rox.one/avatars/{handle}.png")),
            visibility,
            show_rox_email,
            dm_policy,
            external_login_email: Some(external_login_email.to_owned()),
            team_memberships: vec![Uuid::now_v7()],
        });
        account_id
    }

    fn assert_no_external_email_leak<T: Serialize>(value: &T, forbidden_fragments: &[&str]) {
        let serialized = serde_json::to_string(value).expect("serialize social response");
        for fragment in forbidden_fragments {
            assert!(
                !serialized.contains(fragment),
                "unexpected sensitive fragment `{fragment}` leaked in payload: {serialized}"
            );
        }
        assert!(
            !serialized.contains("externalLoginEmail")
                && !serialized.contains("external_login_email")
                && !serialized.contains("teamMemberships")
                && !serialized.contains("team_memberships"),
            "unexpected internal identity field leaked in payload: {serialized}"
        );
    }

    #[tokio::test]
    async fn t12_personal_notes_are_private_and_external_login_email_is_never_leaked() {
        let store = Arc::new(InMemorySocialStore::new());
        let service = SocialService::new(Arc::clone(&store));

        let alice = seed_account(
            &store,
            "alice",
            "Alice Rivera",
            SocialProfileVisibility::Public,
            true,
            DmPolicy::Everyone,
            "alice.secret.login@example.com",
        );
        let bob = seed_account(
            &store,
            "bob",
            "Bob Lin",
            SocialProfileVisibility::Private,
            false,
            DmPolicy::Requests,
            "bob.private.login@example.org",
        );
        let carol = seed_account(
            &store,
            "carol",
            "Carol Hidden",
            SocialProfileVisibility::Private,
            false,
            DmPolicy::Friends,
            "carol.hidden@example.net",
        );
        let forbidden_emails = [
            "alice.secret.login@example.com",
            "bob.private.login@example.org",
            "carol.hidden@example.net",
        ];

        // Alice stores strictly private metadata for Bob in her personal contact book.
        let added = service
            .upsert_contact_book_entry(
                alice,
                bob,
                UpsertContactBookInput {
                    nickname: Some("Bobby Summit".to_owned()),
                    private_note: Some(
                        "Met at Q4 design summit — strictly confidential".to_owned(),
                    ),
                    tags: vec!["vip".to_owned(), "VIP".to_owned(), "design".to_owned()],
                    is_favorite: true,
                },
            )
            .await
            .expect("alice adds bob to personal contact book");

        assert_eq!(added.target.account_id, bob);
        assert_eq!(added.target.handle.as_deref(), Some("bob"));
        assert_eq!(added.target.rox_email, None);
        assert_eq!(added.nickname.as_deref(), Some("Bobby Summit"));
        assert_eq!(
            added.private_note.as_deref(),
            Some("Met at Q4 design summit — strictly confidential")
        );
        assert_eq!(added.tags, vec!["vip".to_owned(), "design".to_owned()]);
        assert!(added.is_favorite);
        assert!(!added.is_friend);
        assert_no_external_email_leak(&added, &forbidden_emails);

        // Neither target (Bob) nor third party (Carol) can read Alice's private note/tags.
        assert_eq!(
            service.get_contact_book_entry(bob, alice, bob).await,
            Err(SocialError::Forbidden)
        );
        assert_eq!(
            service.get_contact_book_entry(carol, alice, bob).await,
            Err(SocialError::Forbidden)
        );
        assert!(
            service
                .list_contact_book(bob)
                .await
                .expect("bob contact book")
                .is_empty()
        );

        // Search never matches external login emails, hidden private profiles, or another
        // user's private contact-book notes/nicknames/tags.
        assert!(
            service
                .search_contacts_and_public(bob, "alice.secret.login@example.com", None)
                .await
                .expect("search by external email")
                .is_empty()
        );
        assert!(
            service
                .search_contacts_and_public(alice, "carol", None)
                .await
                .expect("search hidden private profile")
                .is_empty()
        );
        assert!(
            service
                .search_contacts_and_public(carol, "Bobby Summit", None)
                .await
                .expect("carol cannot search alice's private nickname")
                .is_empty()
        );
        assert!(
            service
                .search_contacts_and_public(bob, "vip", None)
                .await
                .expect("bob cannot search alice's private tag")
                .is_empty()
        );

        // Alice CAN search her own private nickname for Bob, and Bob CAN find public Alice.
        let alice_hits = service
            .search_contacts_and_public(alice, "Bobby", None)
            .await
            .expect("alice searches own contact nickname");
        assert_eq!(alice_hits.len(), 1);
        assert_eq!(alice_hits[0].account.account_id, bob);
        assert!(alice_hits[0].in_contact_book);
        assert_eq!(alice_hits[0].nickname.as_deref(), Some("Bobby Summit"));
        assert_no_external_email_leak(&alice_hits, &forbidden_emails);

        let bob_hits = service
            .search_contacts_and_public(bob, "alice", None)
            .await
            .expect("bob searches public profile alice");
        assert_eq!(bob_hits.len(), 1);
        assert_eq!(bob_hits[0].account.account_id, alice);
        assert_eq!(
            bob_hits[0].account.rox_email.as_deref(),
            Some("alice@rox.one")
        );
        assert!(!bob_hits[0].in_contact_book);
        assert_no_external_email_leak(&bob_hits, &forbidden_emails);

        // Even after opening a DM, sending messages, becoming friends, and building
        // notifications, external login emails never appear in any response DTO.
        let dm_thread = service
            .get_or_create_dm_thread(bob, alice)
            .await
            .expect("bob opens DM with alice");
        assert_no_external_email_leak(&dm_thread, &forbidden_emails);

        let dm_msg = service
            .send_dm_message(bob, alice, "Hello Alice!")
            .await
            .expect("bob messages alice");
        assert_no_external_email_leak(&dm_msg, &forbidden_emails);

        let req = service
            .send_friend_request(bob, alice)
            .await
            .expect("bob sends friend request");
        assert_eq!(req.status, FriendshipStatus::Pending);
        let req_tab = service
            .list_friend_requests(alice)
            .await
            .expect("alice friend requests tab");
        assert_no_external_email_leak(&req_tab, &forbidden_emails);

        service
            .accept_friend_request(alice, bob)
            .await
            .expect("alice accepts");
        let friends = service.list_friends(bob).await.expect("bob friends tab");
        assert_eq!(friends.len(), 1);
        assert_eq!(
            friends[0].account.rox_email.as_deref(),
            Some("alice@rox.one")
        );
        assert_no_external_email_leak(&friends, &forbidden_emails);

        let notif = service
            .build_notification(bob, alice, SocialNotificationKind::DmMessageReceived)
            .await
            .expect("notification payload");
        assert_no_external_email_leak(&notif, &forbidden_emails);
    }

    #[tokio::test]
    async fn t12_mutual_friendship_handles_cross_requests_and_blocks_third_party_tampering() {
        let store = Arc::new(InMemorySocialStore::new());
        let service = SocialService::new(Arc::clone(&store));

        let alice = seed_account(
            &store,
            "alice",
            "Alice",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "alice@example.net",
        );
        let bob = seed_account(
            &store,
            "bob",
            "Bob",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "bob@example.net",
        );
        let carol = seed_account(
            &store,
            "carol",
            "Carol",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "carol@example.net",
        );

        // Alice sends friend request to Bob.
        let first = service
            .send_friend_request(alice, bob)
            .await
            .expect("alice sends friend request");
        assert_eq!(first.status, FriendshipStatus::Pending);
        assert!(first.account_low < first.account_high);
        assert_eq!(first.initiator_account_id, alice);
        assert_eq!(store.friendship_row_count(), 1);

        // Repeating the same request is idempotent and creates no duplicate row.
        let repeat = service
            .send_friend_request(alice, bob)
            .await
            .expect("idempotent retry");
        assert_eq!(repeat.status, FriendshipStatus::Pending);
        assert_eq!(store.friendship_row_count(), 1);

        // Initiator cannot self-accept.
        assert_eq!(
            service.accept_friend_request(alice, bob).await,
            Err(SocialError::Forbidden)
        );

        // Third party Carol cannot accept, decline, cancel, or remove (Alice, Bob).
        for action in [
            FriendshipAction::Accept,
            FriendshipAction::Decline,
            FriendshipAction::Cancel,
            FriendshipAction::Remove,
        ] {
            assert_eq!(
                service.act_on_friendship(carol, alice, bob, action).await,
                Err(SocialError::Forbidden)
            );
        }

        // Cross-request: Bob sends friend request to Alice -> automatically confirms
        // mutual friendship on the single canonical row with zero duplicates.
        let confirmed = service
            .send_friend_request(bob, alice)
            .await
            .expect("cross-request auto-accepts");
        assert_eq!(confirmed.status, FriendshipStatus::Accepted);
        assert_eq!(confirmed.account_low, first.account_low);
        assert_eq!(confirmed.account_high, first.account_high);
        assert_eq!(store.friendship_row_count(), 1);

        assert_eq!(service.list_friends(alice).await.unwrap().len(), 1);
        assert_eq!(service.list_friends(bob).await.unwrap().len(), 1);
        assert!(
            service
                .list_friend_requests(alice)
                .await
                .unwrap()
                .incoming
                .is_empty()
        );
        assert!(
            service
                .list_friend_requests(alice)
                .await
                .unwrap()
                .outgoing
                .is_empty()
        );

        // Third party Carol still cannot remove an accepted friendship between Alice and Bob.
        assert_eq!(
            service
                .act_on_friendship(carol, alice, bob, FriendshipAction::Remove)
                .await,
            Err(SocialError::Forbidden)
        );

        // Alice removes the friendship; canonical row transitions to Removed.
        let removed = service
            .remove_friend(alice, bob)
            .await
            .expect("alice removes friend");
        assert_eq!(removed.status, FriendshipStatus::Removed);
        assert_eq!(store.friendship_row_count(), 1);
        assert!(service.list_friends(alice).await.unwrap().is_empty());
        assert!(service.list_friends(bob).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn t12_dm_policy_single_thread_and_block_overrides_all_rules_including_existing_dm() {
        let store = Arc::new(InMemorySocialStore::new());
        let service = SocialService::new(Arc::clone(&store));

        let alice = seed_account(
            &store,
            "alice",
            "Alice",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "alice@example.net",
        );
        let bob = seed_account(
            &store,
            "bob",
            "Bob",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "bob@example.net",
        );
        let carol = seed_account(
            &store,
            "carol",
            "Carol",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Friends,
            "carol@example.net",
        );
        let dave = seed_account(
            &store,
            "dave",
            "Dave",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Nobody,
            "dave@example.net",
        );

        // Adding Bob or Carol to Alice's personal contact book NEVER makes them friends
        // and NEVER relaxes their DmPolicy.
        service
            .upsert_contact_book_entry(alice, bob, UpsertContactBookInput::default())
            .await
            .expect("alice adds bob");
        service
            .upsert_contact_book_entry(alice, carol, UpsertContactBookInput::default())
            .await
            .expect("alice adds carol");

        let check_bob = service
            .check_dm_access(alice, bob)
            .await
            .expect("dm check bob");
        assert_eq!(check_bob.decision, DmAccessDecision::RequireMessageRequest);

        assert_eq!(
            service.get_or_create_dm_thread(alice, carol).await,
            Err(SocialError::DmNotAllowed(DmDenyReason::FriendsOnly))
        );

        // DmPolicy::Nobody rejects new DMs even for accepted friends.
        service.send_friend_request(alice, dave).await.unwrap();
        service.accept_friend_request(dave, alice).await.unwrap();
        assert_eq!(
            service.get_or_create_dm_thread(alice, dave).await,
            Err(SocialError::DmNotAllowed(DmDenyReason::Nobody))
        );

        // DmPolicy::Friends allows DM once mutual friendship is accepted.
        service.send_friend_request(alice, carol).await.unwrap();
        service.accept_friend_request(carol, alice).await.unwrap();
        let carol_thread = service
            .get_or_create_dm_thread(alice, carol)
            .await
            .expect("friends can open DM");
        assert_eq!(carol_thread.state, DmThreadState::Active);

        // Under default DmPolicy::Requests, opening a DM creates ONE deterministic thread
        // in PendingRequest state and prevents uncontrolled follow-up spam until accepted.
        let t1 = service
            .get_or_create_dm_thread(alice, bob)
            .await
            .expect("alice starts DM request");
        assert_eq!(t1.state, DmThreadState::PendingRequest);
        let t1_again = service
            .get_or_create_dm_thread(alice, bob)
            .await
            .expect("idempotent get_or_create");
        assert_eq!(t1_again.thread_id, t1.thread_id);
        assert_eq!(store.dm_thread_count(), 2); // (alice, carol) and (alice, bob)

        // First request message succeeds; second message before acceptance is rejected.
        service
            .send_dm_message(alice, bob, "Hi Bob, can we chat?")
            .await
            .expect("initial request message");
        assert_eq!(
            service
                .send_dm_message(alice, bob, "Are you there???")
                .await,
            Err(SocialError::DmRequestPending)
        );

        // Bob accepts the DM request (same single thread ID!), they also become friends,
        // and Alice subscribes to Bob's published channel.
        let accepted_thread = service
            .accept_dm_request(bob, alice)
            .await
            .expect("bob accepts DM request");
        assert_eq!(accepted_thread.thread_id, t1.thread_id);
        assert_eq!(accepted_thread.state, DmThreadState::Active);
        let reversed_lookup = service
            .get_or_create_dm_thread(bob, alice)
            .await
            .expect("reversed pair returns exact same thread");
        assert_eq!(reversed_lookup.thread_id, t1.thread_id);

        service
            .send_dm_message(alice, bob, "Awesome, thanks for accepting!")
            .await
            .expect("active DM allows messages");

        service.send_friend_request(alice, bob).await.unwrap();
        service.accept_friend_request(bob, alice).await.unwrap();
        assert_eq!(service.list_friends(alice).await.unwrap().len(), 3); // dave, carol, bob

        let bob_channel_id = Uuid::now_v7();
        store.register_published_channel(PublishedChannelInfo {
            id: bob_channel_id,
            owner_kind: ChannelOwnerKind::Account,
            owner_id: bob,
            owner_handle: Some("bob".to_owned()),
            slug: "updates".to_owned(),
            title: "Bob Updates".to_owned(),
            subscription_policy: ChannelSubscriptionPolicy::Open,
            is_published: true,
        });
        service
            .subscribe_to_channel(alice, bob_channel_id)
            .await
            .expect("alice subscribes to bob channel");
        assert_eq!(service.list_subscriptions(alice).await.unwrap().len(), 1);

        // === BLOCK OVERRIDES ALL RULES (INCLUDING EXISTING ACTIVE DM THREAD) ===
        service
            .block_account(bob, alice, Some("unwanted".to_owned()))
            .await
            .expect("bob blocks alice");

        // 1. Existing friendship is severed immediately.
        assert!(
            service
                .list_friends(bob)
                .await
                .unwrap()
                .iter()
                .all(|f| f.account.account_id != alice)
        );
        // 2. Friend requests blocked in both directions.
        assert_eq!(
            service.send_friend_request(alice, bob).await,
            Err(SocialError::Blocked)
        );
        assert_eq!(
            service.send_friend_request(bob, alice).await,
            Err(SocialError::Blocked)
        );
        // 3. Previously existing Active DM thread is blocked in both directions!
        assert_eq!(
            service.get_or_create_dm_thread(alice, bob).await,
            Err(SocialError::Blocked)
        );
        assert_eq!(
            service
                .send_dm_message(alice, bob, "Still trying to write")
                .await,
            Err(SocialError::Blocked)
        );
        assert_eq!(
            service
                .send_dm_message(bob, alice, "Blocked either way")
                .await,
            Err(SocialError::Blocked)
        );
        let blocked_check = service.check_dm_access(alice, bob).await.unwrap();
        assert_eq!(
            blocked_check.decision,
            DmAccessDecision::Deny(DmDenyReason::Blocked)
        );
        assert_eq!(blocked_check.existing_thread_id, None);
        // 4. Notifications blocked in both directions.
        assert!(!service.can_deliver_notification(alice, bob).await.unwrap());
        assert!(!service.can_deliver_notification(bob, alice).await.unwrap());
        assert_eq!(
            service
                .build_notification(alice, bob, SocialNotificationKind::DmMessageReceived)
                .await,
            Err(SocialError::Blocked)
        );
        // 5. Contact book writes blocked in both directions.
        assert_eq!(
            service
                .upsert_contact_book_entry(alice, bob, UpsertContactBookInput::default())
                .await,
            Err(SocialError::Blocked)
        );
        // 6. Published channel subscription severed and re-subscribing rejected.
        assert!(service.list_subscriptions(alice).await.unwrap().is_empty());
        assert_eq!(
            service.subscribe_to_channel(alice, bob_channel_id).await,
            Err(SocialError::Blocked)
        );

        // === UNBLOCK RESTORES INTERACTION PER CURRENT DM POLICY ===
        assert!(service.unblock_account(bob, alice).await.unwrap());
        assert!(!service.is_blocked_either_way(alice, bob).await.unwrap());

        // Subscription and notifications work again.
        service
            .subscribe_to_channel(alice, bob_channel_id)
            .await
            .expect("alice can re-subscribe after unblock");
        assert!(service.can_deliver_notification(alice, bob).await.unwrap());

        // Existing DM thread can be resumed now that block is lifted.
        let resumed = service
            .send_dm_message(alice, bob, "Thanks for unblocking!")
            .await
            .expect("DM works after unblock");
        assert_eq!(resumed.thread_id, t1.thread_id);
    }

    #[tokio::test]
    async fn t12_abuse_report_and_anti_enumeration_rate_limit() {
        let store = Arc::new(InMemorySocialStore::new());
        let tight_limits = SocialRateLimitConfig {
            search: SocialRateLimitRule {
                max_requests: 3,
                window_secs: 60,
            },
            abuse_report: SocialRateLimitRule {
                max_requests: 2,
                window_secs: 60,
            },
            ..SocialRateLimitConfig::default()
        };
        let service = SocialService::with_rate_limits(Arc::clone(&store), tight_limits);

        let reporter = seed_account(
            &store,
            "reporter",
            "Reporter",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "reporter@example.net",
        );
        let offender = seed_account(
            &store,
            "offender",
            "Offender",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Everyone,
            "offender@example.net",
        );

        // Self-report on Account is rejected, and invalid category characters are rejected.
        assert!(matches!(
            service
                .submit_abuse_report(
                    reporter,
                    CreateAbuseReportInput {
                        target_kind: AbuseTargetKind::Account,
                        target_id: reporter,
                        category: "spam".to_owned(),
                        summary: None,
                    },
                )
                .await,
            Err(SocialError::InvalidInput(_))
        ));
        assert!(matches!(
            service
                .submit_abuse_report(
                    reporter,
                    CreateAbuseReportInput {
                        target_kind: AbuseTargetKind::Account,
                        target_id: offender,
                        category: "bad category!".to_owned(),
                        summary: None,
                    },
                )
                .await,
            Err(SocialError::InvalidInput(_))
        ));

        // Submit two valid minimal reports -> land in Open moderation queue.
        let r1 = service
            .submit_abuse_report(
                reporter,
                CreateAbuseReportInput {
                    target_kind: AbuseTargetKind::Account,
                    target_id: offender,
                    category: "spam".to_owned(),
                    summary: Some("Unsolicited phishing links".to_owned()),
                },
            )
            .await
            .expect("first abuse report");
        assert_eq!(r1.status, AbuseReportStatus::Open);

        let r2 = service
            .submit_abuse_report(
                reporter,
                CreateAbuseReportInput {
                    target_kind: AbuseTargetKind::Message,
                    target_id: Uuid::now_v7(),
                    category: "harassment".to_owned(),
                    summary: None,
                },
            )
            .await
            .expect("second abuse report");
        assert_eq!(r2.status, AbuseReportStatus::Open);

        // Third abuse report within the 60s window hits rate limit (anti-spam).
        assert!(matches!(
            service
                .submit_abuse_report(
                    reporter,
                    CreateAbuseReportInput {
                        target_kind: AbuseTargetKind::Channel,
                        target_id: Uuid::now_v7(),
                        category: "spam".to_owned(),
                        summary: None,
                    },
                )
                .await,
            Err(SocialError::RateLimited {
                action: SocialRateLimitAction::AbuseReport,
                ..
            })
        ));

        // Moderation queue processing transitions Open -> Reviewing -> Resolved.
        let queue = service
            .list_abuse_report_queue(Some(AbuseReportStatus::Open), None)
            .await
            .expect("open queue");
        assert_eq!(queue.len(), 2);

        let resolved = service
            .update_abuse_report_status(r1.id, AbuseReportStatus::Resolved)
            .await
            .expect("resolve report");
        assert_eq!(resolved.status, AbuseReportStatus::Resolved);
        assert_eq!(
            service
                .list_abuse_report_queue(Some(AbuseReportStatus::Open), None)
                .await
                .unwrap()
                .len(),
            1
        );

        // Anti-enumeration rate limit on social search: 3 allowed, 4th blocked with RateLimited.
        for query in ["off", "offen", "offender"] {
            let hits = service
                .search_contacts_and_public(reporter, query, None)
                .await
                .expect("within search rate limit");
            assert_eq!(hits.len(), 1);
        }
        assert!(matches!(
            service
                .search_contacts_and_public(reporter, "offender", None)
                .await,
            Err(SocialError::RateLimited {
                action: SocialRateLimitAction::Search,
                ..
            })
        ));
    }

    #[tokio::test]
    async fn t12_hidden_profile_hides_channels_and_rox_email_and_unblocked_dm_rechecks_policy() {
        let store = Arc::new(InMemorySocialStore::new());
        let service = SocialService::new(Arc::clone(&store));

        let alice = seed_account(
            &store,
            "alice",
            "Alice",
            SocialProfileVisibility::Public,
            true,
            DmPolicy::Everyone,
            "alice.login@example.net",
        );
        let bob = seed_account(
            &store,
            "bob",
            "Bob",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Friends,
            "bob.login@example.net",
        );
        let carol = seed_account(
            &store,
            "carol",
            "Carol",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "carol.login@example.net",
        );

        // 1. While Alice's profile is public with show_rox_email = true, her rox_email
        //    is exposed in social summaries and her published channel can be subscribed.
        let public_summary = store.get_account_summary(alice).await.unwrap();
        assert_eq!(public_summary.rox_email.as_deref(), Some("alice@rox.one"));

        let alice_channel_id = Uuid::now_v7();
        store.register_published_channel(PublishedChannelInfo {
            id: alice_channel_id,
            owner_kind: ChannelOwnerKind::Account,
            owner_id: alice,
            owner_handle: Some("alice".to_owned()),
            slug: "updates".to_owned(),
            title: "Alice Updates".to_owned(),
            subscription_policy: ChannelSubscriptionPolicy::Open,
            is_published: true,
        });

        service
            .subscribe_to_channel(bob, alice_channel_id)
            .await
            .expect("bob subscribes while alice profile is public");
        assert_eq!(service.list_subscriptions(bob).await.unwrap().len(), 1);

        // 2. When Alice hides her profile (visibility = private), her rox_email is
        //    immediately hidden even with show_rox_email = true, existing subscriptions
        //    disappear from list_subscriptions, and new subscriptions are rejected.
        store.set_account_visibility(alice, SocialProfileVisibility::Private);

        let hidden_summary = store.get_account_summary(alice).await.unwrap();
        assert_eq!(hidden_summary.rox_email, None);
        assert!(service.list_subscriptions(bob).await.unwrap().is_empty());
        assert_eq!(
            service.subscribe_to_channel(carol, alice_channel_id).await,
            Err(SocialError::NotFound)
        );

        // 3. Previously active DM thread between Alice & Bob:
        //    Establish friendship and an active DM thread while friends.
        service.send_friend_request(alice, bob).await.unwrap();
        service.accept_friend_request(bob, alice).await.unwrap();
        let active_msg = service
            .send_dm_message(alice, bob, "Hey Bob while we are friends")
            .await
            .expect("friends can DM under DmPolicy::Friends");
        assert_eq!(active_msg.body, "Hey Bob while we are friends");

        // Bob blocks Alice (severing friendship) and later unblocks Alice.
        service.block_account(bob, alice, None).await.unwrap();
        assert!(service.unblock_account(bob, alice).await.unwrap());

        // Because Bob's policy is DmPolicy::Friends and friendship was severed,
        // sending to the old/unblocked DM thread MUST be rejected!
        assert_eq!(
            service.check_dm_access(alice, bob).await.unwrap().decision,
            DmAccessDecision::Deny(DmDenyReason::FriendsOnly)
        );
        assert_eq!(
            service
                .send_dm_message(alice, bob, "Trying to bypass Friends policy after unblock")
                .await,
            Err(SocialError::DmNotAllowed(DmDenyReason::FriendsOnly))
        );

        // Re-befriending restores access under DmPolicy::Friends, then switching to
        // DmPolicy::Nobody rejects sends on the existing active thread immediately.
        service.send_friend_request(alice, bob).await.unwrap();
        service.accept_friend_request(bob, alice).await.unwrap();
        service
            .send_dm_message(alice, bob, "Friends again")
            .await
            .expect("re-friended DM succeeds");

        service.set_dm_policy(bob, DmPolicy::Nobody).await.unwrap();
        assert_eq!(
            service.check_dm_access(alice, bob).await.unwrap().decision,
            DmAccessDecision::Deny(DmDenyReason::Nobody)
        );
        assert_eq!(
            service
                .send_dm_message(alice, bob, "Trying to bypass Nobody policy on old thread")
                .await,
            Err(SocialError::DmNotAllowed(DmDenyReason::Nobody))
        );
    }

    #[cfg(feature = "axum")]
    #[tokio::test]
    async fn t12_social_http_router_tabs_dm_check_reports_and_rate_limit() {
        use axum::body::Body;
        use axum::http::{HeaderMap, Request, StatusCode};
        use http_body_util::BodyExt;
        use tower::ServiceExt;

        struct MapAuth {
            tokens: HashMap<String, Uuid>,
        }

        impl SocialAuthResolver for MapAuth {
            fn resolve_account_id<'a>(&'a self, headers: &'a HeaderMap) -> SocialFuture<'a, Uuid> {
                Box::pin(async move {
                    let token = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.strip_prefix("Bearer "));
                    token
                        .and_then(|t| self.tokens.get(t).copied())
                        .ok_or(SocialError::Unauthorized)
                })
            }
        }

        let store = Arc::new(InMemorySocialStore::new());
        let alice = seed_account(
            &store,
            "alice",
            "Alice",
            SocialProfileVisibility::Public,
            true,
            DmPolicy::Requests,
            "alice.private@example.com",
        );
        let bob = seed_account(
            &store,
            "bob",
            "Bob",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "bob.private@example.org",
        );

        let service = Arc::new(SocialService::with_rate_limits(
            Arc::clone(&store),
            SocialRateLimitConfig {
                search: SocialRateLimitRule {
                    max_requests: 1,
                    window_secs: 60,
                },
                ..SocialRateLimitConfig::default()
            },
        ));
        let auth = Arc::new(MapAuth {
            tokens: HashMap::from([
                ("alice-token".to_owned(), alice),
                ("bob-token".to_owned(), bob),
            ]),
        });
        let app = social_router(service, auth);

        // Unauthenticated requests fail closed with 401.
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/social/contacts")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Upsert contact book entry + read All tab.
        let put_contact = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/social/contacts/{bob}"))
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"nickname":"B","privateNote":"secret","tags":["team"],"isFavorite":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_contact.status(), StatusCode::OK);
        let body = put_contact.into_body().collect().await.unwrap().to_bytes();
        let body_str = std::str::from_utf8(&body).unwrap();
        assert!(!body_str.contains("bob.private@example.org"));

        // DM check endpoint returns RequireMessageRequest for non-friend Bob.
        let dm_check = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/social/dm/check/{bob}"))
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dm_check.status(), StatusCode::OK);
        let dm_bytes = dm_check.into_body().collect().await.unwrap().to_bytes();
        let dm_json: serde_json::Value = serde_json::from_slice(&dm_bytes).unwrap();
        assert_eq!(dm_json["decision"], "require_message_request");

        // Abuse report endpoint returns 201 Created.
        let report_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/social/reports")
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"targetKind":"account","targetId":"{bob}","category":"spam","summary":"test"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(report_resp.status(), StatusCode::CREATED);

        // Search works once, then returns 429 Too Many Requests with Retry-After header.
        let first_search = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/social/search?q=bob")
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(first_search.status(), StatusCode::OK);

        let second_search = app
            .oneshot(
                Request::builder()
                    .uri("/social/search?q=bob")
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(second_search.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(second_search.headers().contains_key("retry-after"));
    }
}
