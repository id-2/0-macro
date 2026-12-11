//! Public profile allowlist projections, explicitly published channels, and
//! read-only channel subscriptions (RX-07).
//!
//! # Security invariants
//! - Public reads (`GET /public/profiles/{handle}` and
//!   `GET /public/profiles/{handle}/channels/{slug}`) emit only allowlisted
//!   fields matching `rox-one-web`'s `PublicProfileProjection` contract.
//!   External login emails, internal IDs, member lists, groups, API keys,
//!   plans, quotas, activity, and private file attachments are never projected.
//! - Private profiles (`visibility = 'private'`) and non-existent handles return
//!   an identical `404 Not Found` response so handle existence cannot be leaked.
//! - Existing internal channel visibility (`ChannelType::Public`) never grants
//!   anonymous web access. Only channels explicitly listed in
//!   `published_channels` with `published_at IS NOT NULL AND unpublished_at IS NULL`
//!   and only explicitly published public entries are served.
//! - Unpublishing a channel or setting the owner's profile to `private`
//!   immediately revokes access for both anonymous visitors and existing
//!   subscribers, and bumps `public_profiles.version` for edge cache invalidation.

use chrono::{DateTime, Utc};
use macro_user_id::handle::{MailboxHandle, ROX_MAIL_DOMAIN};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use thiserror::Error;
use uuid::Uuid;

const MAX_DISPLAY_NAME_LEN: usize = 120;
const MAX_BIO_LEN: usize = 500;
const MAX_LINK_LABEL_LEN: usize = 64;
const MAX_LINKS: usize = 10;
const MAX_CHANNELS: usize = 50;
const MAX_POSTS: usize = 100;
const MAX_POST_TITLE_LEN: usize = 180;
const MAX_POST_BODY_LEN: usize = 4000;
const MAX_URL_LEN: usize = 2048;

const BLOCKED_AVATAR_PATH_PREFIXES: &[&str] = &["/dss", "/private", "/internal", "/api/files"];

const PRIVATE_AVATAR_QUERY_KEYS: &[&str] = &[
    "access_token",
    "auth",
    "awsaccesskeyid",
    "googleaccessid",
    "key",
    "sig",
    "signature",
    "token",
    "x-amz-algorithm",
    "x-amz-credential",
    "x-amz-date",
    "x-amz-expires",
    "x-amz-security-token",
    "x-amz-signature",
    "x-amz-signedheaders",
    "x-goog-algorithm",
    "x-goog-credential",
    "x-goog-date",
    "x-goog-expires",
    "x-goog-signature",
];

/// Boxed `Send` future returned by [`PublicProfileStore`] methods.
pub type StoreFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, PublicProfileError>> + Send + 'a>>;

/// Kind of entity that owns a public profile or published channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileOwnerKind {
    /// Personal Rox account (`owner_kind = 'account'`).
    Account,
    /// Rox Team (`owner_kind = 'team'`).
    Team,
}

impl ProfileOwnerKind {
    /// Returns the PostgreSQL `owner_kind` text value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Team => "team",
        }
    }

    /// Parses the PostgreSQL `owner_kind` text value.
    pub fn parse(value: &str) -> Result<Self, PublicProfileError> {
        match value {
            "account" => Ok(Self::Account),
            "team" => Ok(Self::Team),
            other => Err(PublicProfileError::Storage(format!(
                "invalid owner_kind: {other}"
            ))),
        }
    }
}

/// Stable owner identity for a public profile (`(owner_kind, owner_id)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileOwner {
    /// Owner kind (`account` or `team`).
    pub kind: ProfileOwnerKind,
    /// Owner UUID (`account_id` or `team_id`).
    pub id: Uuid,
}

impl ProfileOwner {
    /// Creates an account profile owner.
    pub fn account(account_id: Uuid) -> Self {
        Self {
            kind: ProfileOwnerKind::Account,
            id: account_id,
        }
    }

    /// Creates a team profile owner.
    pub fn team(team_id: Uuid) -> Self {
        Self {
            kind: ProfileOwnerKind::Team,
            id: team_id,
        }
    }
}

/// Public visibility mode for a profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileVisibility {
    /// Hidden from public web and anonymous readers (default).
    #[default]
    Private,
    /// Explicitly published on `rox.one/@<handle>`.
    Public,
}

impl ProfileVisibility {
    /// Returns the PostgreSQL `visibility` text value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Public => "public",
        }
    }

    /// Parses the PostgreSQL `visibility` text value.
    pub fn parse(value: &str) -> Result<Self, PublicProfileError> {
        match value {
            "private" => Ok(Self::Private),
            "public" => Ok(Self::Public),
            other => Err(PublicProfileError::Storage(format!(
                "invalid visibility: {other}"
            ))),
        }
    }
}

/// Direct-message intake policy stored on `public_profiles.dm_policy`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DmPolicy {
    /// Anyone may message directly.
    Everyone,
    /// Unknown senders go through message requests (default).
    #[default]
    Requests,
    /// Only accepted friends may message.
    Friends,
    /// Direct messaging is disabled.
    Nobody,
}

impl DmPolicy {
    /// Returns the PostgreSQL `dm_policy` text value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Requests => "requests",
            Self::Friends => "friends",
            Self::Nobody => "nobody",
        }
    }

    /// Parses the PostgreSQL `dm_policy` text value.
    pub fn parse(value: &str) -> Result<Self, PublicProfileError> {
        match value {
            "everyone" => Ok(Self::Everyone),
            "requests" => Ok(Self::Requests),
            "friends" => Ok(Self::Friends),
            "nobody" => Ok(Self::Nobody),
            other => Err(PublicProfileError::Storage(format!(
                "invalid dm_policy: {other}"
            ))),
        }
    }
}

/// Subscription policy for an explicitly published channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelSubscriptionPolicy {
    /// Any authenticated Rox account can subscribe immediately.
    #[default]
    Open,
    /// Subscriptions require explicit owner approval.
    Approval,
    /// New subscriptions are closed.
    Closed,
}

impl ChannelSubscriptionPolicy {
    /// Returns the PostgreSQL `subscription_policy` text value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Approval => "approval",
            Self::Closed => "closed",
        }
    }

    /// Parses the PostgreSQL `subscription_policy` text value.
    pub fn parse(value: &str) -> Result<Self, PublicProfileError> {
        match value {
            "open" => Ok(Self::Open),
            "approval" => Ok(Self::Approval),
            "closed" => Ok(Self::Closed),
            other => Err(PublicProfileError::Storage(format!(
                "invalid subscription_policy: {other}"
            ))),
        }
    }
}

/// Interactive actions allowed on a public profile page (`rox-one-web` contract).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllowedProfileAction {
    /// Subscribe to published channels.
    Subscribe,
    /// Add owner to the viewer's personal contact book.
    AddContact,
    /// Send a friend request to a personal account.
    AddFriend,
    /// Start a message or message request.
    Message,
    /// Submit a join application to a Team.
    ApplyTeam,
}

/// Validated external link displayed on a public profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfileLink {
    /// Human-readable label shown to visitors.
    pub label: String,
    /// Safe public `https://` destination URL.
    pub url: String,
}

/// Strictly allowlisted published channel entry (`rox-one-web` contract).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicChannelPost {
    /// Public post identifier.
    pub id: String,
    /// Optional post headline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Public body text (never internal attachments, quotes, or private docs).
    pub body: String,
    /// RFC 3339 publication timestamp.
    pub published_at: String,
}

/// Strictly allowlisted published channel projection (`rox-one-web` contract).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicChannelProjection {
    /// Canonical lowercase channel slug.
    pub slug: String,
    /// Public channel title.
    pub title: String,
    /// Optional public channel description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Subscription policy (`open` | `approval` | `closed`).
    pub subscription_policy: ChannelSubscriptionPolicy,
    /// Explicit publication flag required by `rox-one-web`'s fail-closed sanitizer.
    pub published: bool,
    /// RFC 3339 timestamp when the channel was published.
    pub published_at: String,
    /// Explicitly published public entries.
    pub posts: Vec<PublicChannelPost>,
}

/// Strictly allowlisted public profile projection (`rox-one-web` contract).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfileProjection {
    /// Explicit public visibility marker required by `rox-one-web`'s fail-closed sanitizer.
    pub visibility: ProfileVisibility,
    /// Owner kind (`account` or `team`).
    pub kind: ProfileOwnerKind,
    /// Canonical lowercase handle without `@`.
    pub handle: String,
    /// Public display name.
    pub display_name: String,
    /// Optional public biography.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    /// Optional validated public `https://` avatar URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    /// Explicit opt-in flag indicating whether `<handle>@rox.one` is shown.
    pub show_rox_email: bool,
    /// First-party `<handle>@rox.one` address; present ONLY when `kind == Account && show_rox_email`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rox_email: Option<String>,
    /// Validated public `https://` links.
    pub links: Vec<PublicProfileLink>,
    /// Active explicitly published channels.
    pub channels: Vec<PublicChannelProjection>,
    /// Bounded public actions for the owner kind.
    pub allowed_actions: Vec<AllowedProfileAction>,
    /// Search-engine indexing opt-in (defaults to `false`).
    pub allow_indexing: bool,
    /// Monotonic version string used for edge cache invalidation.
    pub version: String,
}

/// Response payload for `GET /public/profiles/{handle}/channels/{slug}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicChannelPageProjection {
    /// Owner's allowlisted public profile projection.
    pub profile: PublicProfileProjection,
    /// Requested allowlisted published channel projection.
    pub channel: PublicChannelProjection,
}

/// Internal stored representation of a `public_profiles` row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfileRecord {
    /// Owner `(owner_kind, owner_id)`.
    pub owner: ProfileOwner,
    /// Current visibility (`private` or `public`).
    pub visibility: ProfileVisibility,
    /// Optional public display name.
    pub display_name: Option<String>,
    /// Optional public bio.
    pub bio: Option<String>,
    /// Optional public `https://` avatar URL.
    pub avatar_public_url: Option<String>,
    /// Validated public `https://` links.
    pub links: Vec<PublicProfileLink>,
    /// Whether `<handle>@rox.one` may be projected for account profiles.
    pub show_rox_email: bool,
    /// Whether search engines may index the public profile.
    pub allow_indexing: bool,
    /// Direct-message intake policy.
    pub dm_policy: DmPolicy,
    /// Monotonic optimistic-lock and cache-invalidation version.
    pub version: i64,
    /// Timestamp of the last mutation.
    pub updated_at: DateTime<Utc>,
}

/// Internal stored representation of a `published_channels` row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedChannelRecord {
    /// Unique published-channel record ID.
    pub id: Uuid,
    /// Owner `(owner_kind, owner_id)`.
    pub owner: ProfileOwner,
    /// Internal channel ID associated with this publication.
    pub channel_id: Uuid,
    /// Canonical lowercase public slug.
    pub slug: String,
    /// Public channel title.
    pub title: String,
    /// Optional public channel description.
    pub description: Option<String>,
    /// Timestamp when publication became active.
    pub published_at: Option<DateTime<Utc>>,
    /// Timestamp when publication was revoked (`None` while active).
    pub unpublished_at: Option<DateTime<Utc>>,
    /// Subscription policy for this channel.
    pub subscription_policy: ChannelSubscriptionPolicy,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

impl PublishedChannelRecord {
    /// Returns `true` iff the channel is currently published and not revoked.
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.unpublished_at.is_none()
            && self
                .published_at
                .is_some_and(|published_at| published_at <= now)
    }
}

/// Explicitly published entry attached to a [`PublishedChannelRecord`].
///
/// Kept strictly separate from internal channel messages, attachments, and
/// document references so internal history can never be served publicly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedChannelPostRecord {
    /// Public post identifier.
    pub id: String,
    /// Parent `published_channels.id`.
    pub published_channel_id: Uuid,
    /// Optional headline.
    pub title: Option<String>,
    /// Public post body.
    pub body: String,
    /// Publication timestamp.
    pub published_at: DateTime<Utc>,
    /// Optional revocation timestamp.
    pub unpublished_at: Option<DateTime<Utc>>,
}

impl PublishedChannelPostRecord {
    /// Returns `true` iff the entry is active at `now`.
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.unpublished_at.is_none() && self.published_at <= now
    }
}

/// Stored representation of a `channel_subscriptions` row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSubscriptionRecord {
    /// Subscriber's immutable Rox `account_id`.
    pub account_id: Uuid,
    /// Target `published_channels.id`.
    pub published_channel_id: Uuid,
    /// Whether notifications are enabled for this subscription.
    pub notifications_enabled: bool,
    /// Last-read timestamp cursor.
    pub read_cursor: Option<DateTime<Utc>>,
    /// Subscription creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// Explicit capability boundary granted by a channel subscription.
///
/// Subscriptions are strictly read-only views over the published feed: they
/// never grant write access to the channel, internal history access, team
/// membership, or access to private documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionAccessCapabilities {
    /// Subscriber can read explicitly published posts while active.
    pub can_read_published_feed: bool,
    /// Always `false`: subscriptions never grant write access to a channel.
    pub can_write_channel: bool,
    /// Always `false`: subscriptions never expose internal channel history.
    pub can_read_internal_history: bool,
    /// Always `false`: subscriptions never grant Team visibility or membership.
    pub can_read_team_members: bool,
    /// Always `false`: subscriptions never grant access to private documents.
    pub can_access_private_documents: bool,
}

impl SubscriptionAccessCapabilities {
    /// Returns the sole valid read-only capability set for a channel subscriber.
    pub const fn read_only_published() -> Self {
        Self {
            can_read_published_feed: true,
            can_write_channel: false,
            can_read_internal_history: false,
            can_read_team_members: false,
            can_access_private_documents: false,
        }
    }
}

/// Authenticated subscriber's read-only view of an active published channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscribedChannelFeed {
    /// Subscriber's subscription record.
    pub subscription: ChannelSubscriptionRecord,
    /// Canonical handle of the channel owner.
    pub owner_handle: String,
    /// Owner kind (`account` or `team`).
    pub owner_kind: ProfileOwnerKind,
    /// Strictly allowlisted published channel and its published posts.
    pub channel: PublicChannelProjection,
    /// Effective read-only access capabilities.
    pub access: SubscriptionAccessCapabilities,
}

/// Active handle binding resolved from the unified `handles` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveHandleBinding {
    /// Canonical lowercase handle.
    pub handle: String,
    /// Bound owner (`account` or `team`).
    pub owner: ProfileOwner,
}

/// Authenticated actor performing a profile, publication, or subscription call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileActor {
    /// Caller's immutable Rox `account_id`.
    pub account_id: Uuid,
    /// Team IDs where the caller holds owner or admin authority.
    pub admin_team_ids: Vec<Uuid>,
}

impl ProfileActor {
    /// Creates an actor representing an account with no team admin roles.
    pub fn account(account_id: Uuid) -> Self {
        Self {
            account_id,
            admin_team_ids: Vec::new(),
        }
    }

    /// Creates an actor with explicit team admin memberships.
    pub fn with_admin_teams(account_id: Uuid, admin_team_ids: Vec<Uuid>) -> Self {
        Self {
            account_id,
            admin_team_ids,
        }
    }

    /// Returns `true` iff this actor may manage `owner`'s profile and channels.
    pub fn can_manage(&self, owner: ProfileOwner) -> bool {
        match owner.kind {
            ProfileOwnerKind::Account => self.account_id == owner.id,
            ProfileOwnerKind::Team => self.admin_team_ids.contains(&owner.id),
        }
    }
}

/// Audit action emitted when a profile or channel publication changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileAuditAction {
    /// Profile visibility transitioned from `private` to `public`.
    ProfilePublished,
    /// Profile visibility transitioned from `public` to `private`.
    ProfileHidden,
    /// Profile metadata updated without changing visibility.
    ProfileUpdated,
    /// Channel explicitly published.
    ChannelPublished,
    /// Channel immediately unpublished.
    ChannelUnpublished,
}

/// Structured audit event recorded for profile and publication mutations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileAuditEvent {
    /// Target profile owner.
    pub owner: ProfileOwner,
    /// Account that performed the mutation.
    pub actor_account_id: Uuid,
    /// Mutation kind.
    pub action: ProfileAuditAction,
    /// Resulting `public_profiles.version`.
    pub profile_version: i64,
    /// Channel slug for channel publication events.
    pub channel_slug: Option<String>,
    /// Event timestamp.
    pub occurred_at: DateTime<Utc>,
}

/// Input payload for updating an account or team public profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePublicProfileInput {
    /// Optimistic lock version (`0` when creating a profile for the first time).
    pub expected_version: i64,
    /// Optional visibility update (`private` or `public`).
    pub visibility: Option<ProfileVisibility>,
    /// Optional display name update (empty string clears).
    pub display_name: Option<String>,
    /// Optional biography update (empty string clears).
    pub bio: Option<String>,
    /// Optional public `https://` avatar URL update (empty string clears).
    pub avatar_url: Option<String>,
    /// Optional replacement list of validated public `https://` links.
    pub links: Option<Vec<PublicProfileLink>>,
    /// Optional opt-in to display `<handle>@rox.one` (account profiles only).
    pub show_rox_email: Option<bool>,
    /// Optional opt-in to allow search-engine indexing.
    pub allow_indexing: Option<bool>,
    /// Optional DM intake policy update.
    pub dm_policy: Option<DmPolicy>,
}

/// Input payload for publishing a channel under an owner's profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishChannelInput {
    /// Underlying internal channel ID.
    pub channel_id: Uuid,
    /// Public slug (`[a-z0-9][a-z0-9_-]{0,63}`, excluding `"join"`).
    pub slug: String,
    /// Public channel title.
    pub title: String,
    /// Optional public channel description.
    pub description: Option<String>,
    /// Subscription policy (`open`, `approval`, or `closed`).
    #[serde(default)]
    pub subscription_policy: ChannelSubscriptionPolicy,
}

/// Input payload for explicitly publishing a single entry in a published channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishChannelPostInput {
    /// Public identifier of the entry.
    pub id: String,
    /// Optional headline.
    pub title: Option<String>,
    /// Public text body (plain text/markdown, never private attachments).
    pub body: String,
}

/// Input payload for updating a subscriber's own subscription settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSubscriptionInput {
    /// Optional notifications toggle.
    pub notifications_enabled: Option<bool>,
    /// Optional read cursor update.
    pub read_cursor: Option<DateTime<Utc>>,
}

/// Domain errors returned by [`PublicProfileService`].
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PublicProfileError {
    /// Profile, channel, or subscription does not exist or is hidden/unpublished.
    #[error("not found")]
    NotFound,
    /// Caller lacks owner/admin permission for the requested mutation.
    #[error("forbidden")]
    Forbidden,
    /// Authentication is missing or invalid.
    #[error("unauthorized")]
    Unauthorized,
    /// Input failed validation (e.g. unsafe URL, invalid slug, oversized text).
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Optimistic lock check failed on `public_profiles.version`.
    #[error("version conflict: expected {expected}, actual {actual}")]
    VersionConflict {
        /// Version supplied by the caller.
        expected: i64,
        /// Current stored version.
        actual: i64,
    },
    /// Channel does not accept new subscriptions (`subscription_policy = 'closed'`).
    #[error("subscriptions are closed for this channel")]
    SubscriptionsClosed,
    /// Channel requires owner approval before subscribing (`subscription_policy = 'approval'`).
    #[error("subscription requires owner approval")]
    SubscriptionApprovalRequired,
    /// Underlying persistence failure.
    #[error("storage error: {0}")]
    Storage(String),
}

/// Result of publishing or unpublishing a channel, including the bumped profile version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPublicationOutcome {
    /// Updated `published_channels` record.
    pub channel: PublishedChannelRecord,
    /// Incremented `public_profiles.version` for edge cache invalidation.
    pub profile_version: i64,
}

/// Persistence port for public profiles, published channels, and subscriptions.
pub trait PublicProfileStore: Send + Sync {
    /// Resolves an active handle (`handles.state = 'active'`) to its owner.
    fn resolve_active_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> StoreFuture<'a, Option<ActiveHandleBinding>>;

    /// Resolves an owner's active handle from `handles`.
    fn find_active_handle_by_owner<'a>(
        &'a self,
        owner: ProfileOwner,
    ) -> StoreFuture<'a, Option<String>>;

    /// Loads a stored `public_profiles` row by owner.
    fn get_profile_by_owner<'a>(
        &'a self,
        owner: ProfileOwner,
    ) -> StoreFuture<'a, Option<PublicProfileRecord>>;

    /// Creates (`expected_version == 0`) or updates (`expected_version > 0`)
    /// a `public_profiles` row with optimistic version checking.
    fn save_profile_with_version<'a>(
        &'a self,
        record: PublicProfileRecord,
        expected_version: i64,
    ) -> StoreFuture<'a, PublicProfileRecord>;

    /// Lists active published channels (`published_at <= now AND unpublished_at IS NULL`).
    fn list_active_published_channels<'a>(
        &'a self,
        owner: ProfileOwner,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, Vec<PublishedChannelRecord>>;

    /// Finds an active published channel by `(owner, slug)`.
    fn get_active_published_channel_by_slug<'a>(
        &'a self,
        owner: ProfileOwner,
        slug: &'a str,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, Option<PublishedChannelRecord>>;

    /// Finds a `published_channels` row by primary key regardless of active status.
    fn get_published_channel_by_id<'a>(
        &'a self,
        published_channel_id: Uuid,
    ) -> StoreFuture<'a, Option<PublishedChannelRecord>>;

    /// Publishes (or re-publishes) a channel and increments `public_profiles.version`.
    fn publish_channel<'a>(
        &'a self,
        record: PublishedChannelRecord,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, ChannelPublicationOutcome>;

    /// Immediately marks a published channel as unpublished (`unpublished_at = now`)
    /// and increments `public_profiles.version`.
    fn unpublish_channel<'a>(
        &'a self,
        owner: ProfileOwner,
        slug: &'a str,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, ChannelPublicationOutcome>;

    /// Loads explicitly published posts for a published channel (never internal messages).
    fn list_active_published_posts<'a>(
        &'a self,
        published_channel_id: Uuid,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, Vec<PublishedChannelPostRecord>>;

    /// Stores an explicitly published post on a published channel and bumps profile version.
    fn publish_channel_post<'a>(
        &'a self,
        owner: ProfileOwner,
        post: PublishedChannelPostRecord,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, i64>;

    /// Idempotently creates a subscription in `channel_subscriptions`.
    fn upsert_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, ChannelSubscriptionRecord>;

    /// Removes a subscription from `channel_subscriptions`.
    fn delete_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> StoreFuture<'a, bool>;

    /// Loads a single subscription by `(account_id, published_channel_id)`.
    fn get_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> StoreFuture<'a, Option<ChannelSubscriptionRecord>>;

    /// Lists all subscriptions owned by `account_id`.
    fn list_subscriptions<'a>(
        &'a self,
        account_id: Uuid,
    ) -> StoreFuture<'a, Vec<ChannelSubscriptionRecord>>;

    /// Updates `notifications_enabled` and/or `read_cursor` on a subscriber's row.
    fn update_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
        input: UpdateSubscriptionInput,
    ) -> StoreFuture<'a, ChannelSubscriptionRecord>;

    /// Records a structured audit event for profile/publication mutations.
    fn record_audit_event<'a>(&'a self, event: ProfileAuditEvent) -> StoreFuture<'a, ()>;

    /// Returns `true` if either account has blocked the other in `account_blocks`.
    fn is_account_blocked_either_way<'a>(
        &'a self,
        account_a: Uuid,
        account_b: Uuid,
    ) -> StoreFuture<'a, bool>;
}

/// Validates and normalizes a public channel slug (`[a-z0-9][a-z0-9_-]{0,63}`, not `"join"`).
pub fn parse_channel_slug(raw: &str) -> Result<String, PublicProfileError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.len() > 64 || normalized == "join" {
        return Err(PublicProfileError::InvalidInput(
            "invalid channel slug".to_owned(),
        ));
    }
    let bytes = normalized.as_bytes();
    let first_ok = bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit();
    let rest_ok = bytes.iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_' || *byte == b'-'
    });
    if !first_ok || !rest_ok {
        return Err(PublicProfileError::InvalidInput(
            "invalid channel slug".to_owned(),
        ));
    }
    Ok(normalized)
}

/// Validates an external profile link URL.
///
/// Strictly requires `https://`, rejects `javascript:`, `data:`, `http://`,
/// embedded credentials, control characters, and private/internal hosts or IPs.
pub fn validate_public_link_url(raw: &str) -> Result<String, PublicProfileError> {
    validate_https_public_url(raw, false)
}

/// Validates a public avatar URL.
///
/// Enforces all [`validate_public_link_url`] rules and additionally blocks
/// internal/private storage path prefixes (`/dss/`, `/private/`, `/internal/`,
/// `/api/files/`), path traversal (`..`), and presigned/auth query parameters.
pub fn validate_public_avatar_url(raw: &str) -> Result<String, PublicProfileError> {
    validate_https_public_url(raw, true)
}

fn validate_https_public_url(
    raw: &str,
    reject_private_paths_and_signed_query: bool,
) -> Result<String, PublicProfileError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_URL_LEN {
        return Err(PublicProfileError::InvalidInput(
            "url must be non-empty and at most 2048 bytes".to_owned(),
        ));
    }
    if trimmed
        .bytes()
        .any(|b| b <= 0x1F || b == 0x7F || b.is_ascii_whitespace())
    {
        return Err(PublicProfileError::InvalidInput(
            "url contains forbidden control or whitespace characters".to_owned(),
        ));
    }

    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return Err(PublicProfileError::InvalidInput(
            "url must use https:// scheme".to_owned(),
        ));
    };
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(PublicProfileError::InvalidInput(
            "only https:// URLs are allowed".to_owned(),
        ));
    }

    let split_idx = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..split_idx];
    let suffix = &rest[split_idx..];

    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return Err(PublicProfileError::InvalidInput(
            "url authority is invalid or contains credentials".to_owned(),
        ));
    }

    validate_public_authority(authority)?;

    if reject_private_paths_and_signed_query {
        validate_avatar_path_and_query(suffix)?;
    }

    Ok(format!("https://{rest}"))
}

fn validate_public_authority(authority: &str) -> Result<(), PublicProfileError> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let Some((ipv6_str, remainder)) = after_open.split_once(']') else {
            return Err(PublicProfileError::InvalidInput(
                "malformed IPv6 host".to_owned(),
            ));
        };
        if !remainder.is_empty() {
            let Some(port_str) = remainder.strip_prefix(':') else {
                return Err(PublicProfileError::InvalidInput(
                    "malformed port after IPv6 host".to_owned(),
                ));
            };
            validate_port(port_str)?;
        }
        let addr: Ipv6Addr = ipv6_str.parse().map_err(|_| {
            PublicProfileError::InvalidInput("invalid IPv6 host address".to_owned())
        })?;
        if is_private_or_non_global_ipv6(addr) {
            return Err(PublicProfileError::InvalidInput(
                "private or internal IPv6 host is not allowed".to_owned(),
            ));
        }
        return Ok(());
    }

    let host = match authority.rsplit_once(':') {
        Some((h, port_str)) => {
            validate_port(port_str)?;
            h
        }
        None => authority,
    };

    let normalized_host = host.to_ascii_lowercase();
    let trimmed_host = normalized_host.trim_end_matches('.');
    if trimmed_host.is_empty()
        || trimmed_host.starts_with('.')
        || trimmed_host.starts_with('-')
        || trimmed_host.ends_with('-')
        || trimmed_host.contains("..")
        || !trimmed_host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
    {
        return Err(PublicProfileError::InvalidInput(
            "invalid hostname syntax".to_owned(),
        ));
    }

    if is_private_or_internal_hostname(trimmed_host) {
        return Err(PublicProfileError::InvalidInput(
            "private or internal host is not allowed".to_owned(),
        ));
    }

    Ok(())
}

fn validate_port(port_str: &str) -> Result<(), PublicProfileError> {
    if port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(PublicProfileError::InvalidInput("invalid port".to_owned()));
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| PublicProfileError::InvalidInput("invalid port".to_owned()))?;
    if port == 0 {
        return Err(PublicProfileError::InvalidInput("invalid port".to_owned()));
    }
    Ok(())
}

fn is_private_or_internal_hostname(host: &str) -> bool {
    if matches!(
        host,
        "localhost"
            | "0.0.0.0"
            | "minio"
            | "drive.google.com"
            | "docs.google.com"
            | "googleapis.com"
            | "www.googleapis.com"
            | "metadata.google.internal"
    ) || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".home.arpa")
        || host.ends_with(".googleapis.com")
        || !host.contains('.')
    {
        return true;
    }

    if let Ok(ipv4) = host.parse::<Ipv4Addr>() {
        return is_private_or_non_global_ipv4(ipv4);
    }

    // Reject numeric/octal/hex IP obfuscations such as `0177.0.0.1` or `0x7f.0.0.1`.
    let looks_like_numeric_ip = host.split('.').all(|label| {
        !label.is_empty()
            && (label.bytes().all(|b| b.is_ascii_digit())
                || label.strip_prefix("0x").is_some_and(|hex| {
                    !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())
                }))
    });
    if looks_like_numeric_ip {
        return true;
    }

    false
}

fn is_private_or_non_global_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19))
        || a >= 240
}

fn is_private_or_non_global_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_private_or_non_global_ipv4(v4);
    }
    let segs = ip.segments();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || segs[..6] == [0, 0, 0, 0, 0, 0]
        || (segs[0] & 0xfe00) == 0xfc00
        || (segs[0] & 0xffc0) == 0xfe80
        || (segs[0] & 0xffc0) == 0xfec0
        || (segs[0] == 0x2001 && segs[1] == 0x0db8)
}

fn validate_avatar_path_and_query(suffix: &str) -> Result<(), PublicProfileError> {
    let without_fragment = suffix.split('#').next().unwrap_or("");
    let (raw_path, raw_query) = match without_fragment.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (without_fragment, None),
    };

    let decoded_once = percent_decode_ascii(raw_path)?;
    let decoded_twice = percent_decode_ascii(&decoded_once)?;
    if decoded_twice.contains('\0') || decoded_twice.contains('\\') || decoded_twice.contains("..")
    {
        return Err(PublicProfileError::InvalidInput(
            "avatar path contains forbidden traversal sequence".to_owned(),
        ));
    }

    let collapsed = collapse_slashes(&decoded_twice).to_ascii_lowercase();
    for prefix in BLOCKED_AVATAR_PATH_PREFIXES {
        if collapsed == *prefix || collapsed.starts_with(&format!("{prefix}/")) {
            return Err(PublicProfileError::InvalidInput(
                "private or internal avatar URL path is not allowed".to_owned(),
            ));
        }
    }

    if let Some(query) = raw_query {
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let raw_key = pair.split('=').next().unwrap_or("");
            let key = percent_decode_ascii(raw_key)?.to_ascii_lowercase();
            if PRIVATE_AVATAR_QUERY_KEYS.contains(&key.as_str()) {
                return Err(PublicProfileError::InvalidInput(
                    "presigned or authenticated avatar URL is not allowed".to_owned(),
                ));
            }
        }
    }

    Ok(())
}

fn percent_decode_ascii(input: &str) -> Result<String, PublicProfileError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return Err(PublicProfileError::InvalidInput(
                    "malformed percent encoding in url".to_owned(),
                ));
            }
            let hi = from_hex_nibble(bytes[idx + 1])?;
            let lo = from_hex_nibble(bytes[idx + 2])?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).map_err(|_| {
        PublicProfileError::InvalidInput("url contains non-UTF-8 percent encoding".to_owned())
    })
}

fn from_hex_nibble(byte: u8) -> Result<u8, PublicProfileError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(PublicProfileError::InvalidInput(
            "malformed percent encoding in url".to_owned(),
        )),
    }
}

fn collapse_slashes(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut prev_slash = false;
    for ch in path.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            out.push(ch);
            prev_slash = false;
        }
    }
    out
}

fn sanitize_text(raw: &str, max_len: usize, allow_newlines: bool) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|ch| {
            if *ch == '\n' || *ch == '\t' {
                allow_newlines
            } else {
                !ch.is_control()
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(max_len).collect())
}

fn compute_allowed_actions(
    kind: ProfileOwnerKind,
    dm_policy: DmPolicy,
) -> Vec<AllowedProfileAction> {
    match kind {
        ProfileOwnerKind::Account => {
            let mut actions = vec![
                AllowedProfileAction::Subscribe,
                AllowedProfileAction::AddContact,
                AllowedProfileAction::AddFriend,
            ];
            if dm_policy != DmPolicy::Nobody {
                actions.push(AllowedProfileAction::Message);
            }
            actions
        }
        ProfileOwnerKind::Team => vec![
            AllowedProfileAction::Subscribe,
            AllowedProfileAction::ApplyTeam,
        ],
    }
}

fn project_channel(
    record: &PublishedChannelRecord,
    posts: &[PublishedChannelPostRecord],
    now: DateTime<Utc>,
) -> Option<PublicChannelProjection> {
    if !record.is_active(now) {
        return None;
    }
    let slug = parse_channel_slug(&record.slug).ok()?;
    let published_at = record.published_at?.to_rfc3339();
    let title =
        sanitize_text(&record.title, MAX_DISPLAY_NAME_LEN, false).unwrap_or_else(|| slug.clone());
    let description = record
        .description
        .as_deref()
        .and_then(|value| sanitize_text(value, MAX_BIO_LEN, true));

    let projected_posts: Vec<PublicChannelPost> = posts
        .iter()
        .filter(|post| post.is_active(now))
        .take(MAX_POSTS)
        .filter_map(|post| {
            let id = sanitize_text(&post.id, 128, false)?;
            let body = sanitize_text(&post.body, MAX_POST_BODY_LEN, true)?;
            let title = post
                .title
                .as_deref()
                .and_then(|value| sanitize_text(value, MAX_POST_TITLE_LEN, false));
            Some(PublicChannelPost {
                id,
                title,
                body,
                published_at: post.published_at.to_rfc3339(),
            })
        })
        .collect();

    Some(PublicChannelProjection {
        slug,
        title,
        description,
        subscription_policy: record.subscription_policy,
        published: true,
        published_at,
        posts: projected_posts,
    })
}

fn project_profile(
    handle: &MailboxHandle,
    record: &PublicProfileRecord,
    channels: Vec<PublicChannelProjection>,
) -> Option<PublicProfileProjection> {
    if record.visibility != ProfileVisibility::Public {
        return None;
    }

    let display_name = record
        .display_name
        .as_deref()
        .and_then(|value| sanitize_text(value, MAX_DISPLAY_NAME_LEN, false))
        .unwrap_or_else(|| format!("@{}", handle.as_str()));
    let bio = record
        .bio
        .as_deref()
        .and_then(|value| sanitize_text(value, MAX_BIO_LEN, true));
    let avatar_url = record
        .avatar_public_url
        .as_deref()
        .and_then(|url| validate_public_avatar_url(url).ok());

    let show_rox_email = record.owner.kind == ProfileOwnerKind::Account && record.show_rox_email;
    let rox_email = show_rox_email.then(|| format!("{}@{ROX_MAIL_DOMAIN}", handle.as_str()));

    let links: Vec<PublicProfileLink> = record
        .links
        .iter()
        .take(MAX_LINKS)
        .filter_map(|link| {
            let url = validate_public_link_url(&link.url).ok()?;
            let label = sanitize_text(&link.label, MAX_LINK_LABEL_LEN, false)?;
            Some(PublicProfileLink { label, url })
        })
        .collect();

    Some(PublicProfileProjection {
        visibility: ProfileVisibility::Public,
        kind: record.owner.kind,
        handle: handle.as_str().to_owned(),
        display_name,
        bio,
        avatar_url,
        show_rox_email,
        rox_email,
        links,
        channels,
        allowed_actions: compute_allowed_actions(record.owner.kind, record.dm_policy),
        allow_indexing: record.allow_indexing,
        version: record.version.to_string(),
    })
}

/// Domain service enforcing allowlist projections, ownership/admin checks,
/// optimistic locking, immediate unpublish revocation, and read-only subscriptions.
pub struct PublicProfileService<S: PublicProfileStore> {
    store: Arc<S>,
}

impl<S: PublicProfileStore> Clone for PublicProfileService<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
        }
    }
}

impl<S: PublicProfileStore> PublicProfileService<S> {
    /// Creates a new service backed by `store`.
    pub fn new(store: Arc<S>) -> Self {
        Self { store }
    }

    /// Returns a reference to the underlying store.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Loads an anonymous public profile projection (`GET /public/profiles/{handle}`).
    ///
    /// Returns [`PublicProfileError::NotFound`] identically for invalid handles,
    /// non-existent handles, and private profiles (`visibility = 'private'`).
    pub async fn get_public_profile(
        &self,
        raw_handle: &str,
    ) -> Result<PublicProfileProjection, PublicProfileError> {
        self.get_public_profile_at(raw_handle, Utc::now()).await
    }

    /// Time-parameterized version of [`Self::get_public_profile`] for deterministic testing.
    pub async fn get_public_profile_at(
        &self,
        raw_handle: &str,
        now: DateTime<Utc>,
    ) -> Result<PublicProfileProjection, PublicProfileError> {
        let handle = MailboxHandle::parse_normalized(raw_handle)
            .map_err(|_| PublicProfileError::NotFound)?;
        let binding = self
            .store
            .resolve_active_handle(handle.as_str())
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        let profile = self
            .store
            .get_profile_by_owner(binding.owner)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if profile.visibility != ProfileVisibility::Public {
            return Err(PublicProfileError::NotFound);
        }

        let active_channels = self
            .store
            .list_active_published_channels(binding.owner, now)
            .await?;

        let mut projected_channels = Vec::with_capacity(active_channels.len().min(MAX_CHANNELS));
        for channel in active_channels.into_iter().take(MAX_CHANNELS) {
            let posts = self
                .store
                .list_active_published_posts(channel.id, now)
                .await?;
            if let Some(projected) = project_channel(&channel, &posts, now) {
                projected_channels.push(projected);
            }
        }

        project_profile(&handle, &profile, projected_channels).ok_or(PublicProfileError::NotFound)
    }

    /// Loads an anonymous published channel page (`GET /public/profiles/{handle}/channels/{slug}`).
    ///
    /// Fails closed with [`PublicProfileError::NotFound`] whenever the owner's
    /// profile is hidden (`visibility = 'private'`) OR the channel is unpublished.
    pub async fn get_public_channel(
        &self,
        raw_handle: &str,
        raw_slug: &str,
    ) -> Result<PublicChannelPageProjection, PublicProfileError> {
        self.get_public_channel_at(raw_handle, raw_slug, Utc::now())
            .await
    }

    /// Time-parameterized version of [`Self::get_public_channel`] for deterministic testing.
    pub async fn get_public_channel_at(
        &self,
        raw_handle: &str,
        raw_slug: &str,
        now: DateTime<Utc>,
    ) -> Result<PublicChannelPageProjection, PublicProfileError> {
        let handle = MailboxHandle::parse_normalized(raw_handle)
            .map_err(|_| PublicProfileError::NotFound)?;
        let slug = parse_channel_slug(raw_slug).map_err(|_| PublicProfileError::NotFound)?;

        let binding = self
            .store
            .resolve_active_handle(handle.as_str())
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        let profile_record = self
            .store
            .get_profile_by_owner(binding.owner)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if profile_record.visibility != ProfileVisibility::Public {
            return Err(PublicProfileError::NotFound);
        }

        let channel_record = self
            .store
            .get_active_published_channel_by_slug(binding.owner, &slug, now)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if !channel_record.is_active(now) {
            return Err(PublicProfileError::NotFound);
        }

        let channel_posts = self
            .store
            .list_active_published_posts(channel_record.id, now)
            .await?;
        let target_channel = project_channel(&channel_record, &channel_posts, now)
            .ok_or(PublicProfileError::NotFound)?;

        let active_channels = self
            .store
            .list_active_published_channels(binding.owner, now)
            .await?;
        let mut projected_channels = Vec::with_capacity(active_channels.len().min(MAX_CHANNELS));
        for channel in active_channels.into_iter().take(MAX_CHANNELS) {
            if channel.id == channel_record.id {
                projected_channels.push(target_channel.clone());
                continue;
            }
            let posts = self
                .store
                .list_active_published_posts(channel.id, now)
                .await?;
            if let Some(projected) = project_channel(&channel, &posts, now) {
                projected_channels.push(projected);
            }
        }

        let profile = project_profile(&handle, &profile_record, projected_channels)
            .ok_or(PublicProfileError::NotFound)?;

        Ok(PublicChannelPageProjection {
            profile,
            channel: target_channel,
        })
    }

    /// Updates an account or team public profile with owner/admin authorization,
    /// strict URL validation, optimistic version locking, and audit logging.
    pub async fn update_public_profile(
        &self,
        actor: &ProfileActor,
        owner: ProfileOwner,
        input: UpdatePublicProfileInput,
    ) -> Result<PublicProfileRecord, PublicProfileError> {
        if !actor.can_manage(owner) {
            return Err(PublicProfileError::Forbidden);
        }
        if input.expected_version < 0 {
            return Err(PublicProfileError::InvalidInput(
                "expected_version must be non-negative".to_owned(),
            ));
        }

        let now = Utc::now();
        let existing = self.store.get_profile_by_owner(owner).await?;
        let previous_visibility = existing
            .as_ref()
            .map_or(ProfileVisibility::Private, |row| row.visibility);

        let mut next = existing.unwrap_or(PublicProfileRecord {
            owner,
            visibility: ProfileVisibility::Private,
            display_name: None,
            bio: None,
            avatar_public_url: None,
            links: Vec::new(),
            show_rox_email: false,
            allow_indexing: false,
            dm_policy: DmPolicy::Requests,
            version: 0,
            updated_at: now,
        });

        if let Some(visibility) = input.visibility {
            next.visibility = visibility;
        }
        if let Some(display_name) = input.display_name {
            next.display_name = sanitize_text(&display_name, MAX_DISPLAY_NAME_LEN, false);
        }
        if let Some(bio) = input.bio {
            next.bio = sanitize_text(&bio, MAX_BIO_LEN, true);
        }
        if let Some(avatar_url) = input.avatar_url {
            if avatar_url.trim().is_empty() {
                next.avatar_public_url = None;
            } else {
                next.avatar_public_url = Some(validate_public_avatar_url(&avatar_url)?);
            }
        }
        if let Some(links) = input.links {
            if links.len() > MAX_LINKS {
                return Err(PublicProfileError::InvalidInput(format!(
                    "at most {MAX_LINKS} links are allowed"
                )));
            }
            let mut validated_links = Vec::with_capacity(links.len());
            for link in links {
                let url = validate_public_link_url(&link.url)?;
                let label =
                    sanitize_text(&link.label, MAX_LINK_LABEL_LEN, false).ok_or_else(|| {
                        PublicProfileError::InvalidInput("link label must not be empty".to_owned())
                    })?;
                validated_links.push(PublicProfileLink { label, url });
            }
            next.links = validated_links;
        }
        if let Some(show_rox_email) = input.show_rox_email {
            next.show_rox_email = owner.kind == ProfileOwnerKind::Account && show_rox_email;
        } else if owner.kind != ProfileOwnerKind::Account {
            next.show_rox_email = false;
        }
        if let Some(allow_indexing) = input.allow_indexing {
            next.allow_indexing = allow_indexing;
        }
        if let Some(dm_policy) = input.dm_policy {
            next.dm_policy = dm_policy;
        }
        next.updated_at = now;

        let saved = self
            .store
            .save_profile_with_version(next, input.expected_version)
            .await?;

        let action = match (previous_visibility, saved.visibility) {
            (ProfileVisibility::Private, ProfileVisibility::Public) => {
                ProfileAuditAction::ProfilePublished
            }
            (ProfileVisibility::Public, ProfileVisibility::Private) => {
                ProfileAuditAction::ProfileHidden
            }
            _ => ProfileAuditAction::ProfileUpdated,
        };

        tracing::info!(
            owner_kind = owner.kind.as_str(),
            owner_id = %owner.id,
            actor_account_id = %actor.account_id,
            action = ?action,
            profile_version = saved.version,
            "public profile updated"
        );

        self.store
            .record_audit_event(ProfileAuditEvent {
                owner,
                actor_account_id: actor.account_id,
                action,
                profile_version: saved.version,
                channel_slug: None,
                occurred_at: now,
            })
            .await?;

        Ok(saved)
    }

    /// Explicitly publishes a channel under `owner`'s profile and bumps `public_profiles.version`.
    pub async fn publish_channel(
        &self,
        actor: &ProfileActor,
        owner: ProfileOwner,
        input: PublishChannelInput,
    ) -> Result<ChannelPublicationOutcome, PublicProfileError> {
        if !actor.can_manage(owner) {
            return Err(PublicProfileError::Forbidden);
        }

        let slug = parse_channel_slug(&input.slug)?;
        let title = sanitize_text(&input.title, MAX_DISPLAY_NAME_LEN, false).ok_or_else(|| {
            PublicProfileError::InvalidInput("channel title must not be empty".to_owned())
        })?;
        let description = input
            .description
            .as_deref()
            .and_then(|value| sanitize_text(value, MAX_BIO_LEN, true));

        let now = Utc::now();
        let record = PublishedChannelRecord {
            id: Uuid::now_v7(),
            owner,
            channel_id: input.channel_id,
            slug: slug.clone(),
            title,
            description,
            published_at: Some(now),
            unpublished_at: None,
            subscription_policy: input.subscription_policy,
            created_at: now,
        };

        let outcome = self.store.publish_channel(record, now).await?;

        tracing::info!(
            owner_kind = owner.kind.as_str(),
            owner_id = %owner.id,
            actor_account_id = %actor.account_id,
            channel_slug = %slug,
            profile_version = outcome.profile_version,
            "channel published"
        );

        self.store
            .record_audit_event(ProfileAuditEvent {
                owner,
                actor_account_id: actor.account_id,
                action: ProfileAuditAction::ChannelPublished,
                profile_version: outcome.profile_version,
                channel_slug: Some(slug),
                occurred_at: now,
            })
            .await?;

        Ok(outcome)
    }

    /// Immediately unpublishes a channel (`unpublished_at = NOW()`) and bumps
    /// `public_profiles.version` for cache invalidation.
    pub async fn unpublish_channel(
        &self,
        actor: &ProfileActor,
        owner: ProfileOwner,
        raw_slug: &str,
    ) -> Result<ChannelPublicationOutcome, PublicProfileError> {
        if !actor.can_manage(owner) {
            return Err(PublicProfileError::Forbidden);
        }
        let slug = parse_channel_slug(raw_slug)?;
        let now = Utc::now();

        let outcome = self.store.unpublish_channel(owner, &slug, now).await?;

        tracing::info!(
            owner_kind = owner.kind.as_str(),
            owner_id = %owner.id,
            actor_account_id = %actor.account_id,
            channel_slug = %slug,
            profile_version = outcome.profile_version,
            "channel unpublished"
        );

        self.store
            .record_audit_event(ProfileAuditEvent {
                owner,
                actor_account_id: actor.account_id,
                action: ProfileAuditAction::ChannelUnpublished,
                profile_version: outcome.profile_version,
                channel_slug: Some(slug),
                occurred_at: now,
            })
            .await?;

        Ok(outcome)
    }

    /// Explicitly publishes a public entry into an already-published channel.
    ///
    /// Only the channel owner/admin may publish entries; subscribers receive
    /// [`PublicProfileError::Forbidden`].
    pub async fn publish_channel_post(
        &self,
        actor: &ProfileActor,
        owner: ProfileOwner,
        raw_slug: &str,
        input: PublishChannelPostInput,
    ) -> Result<i64, PublicProfileError> {
        if !actor.can_manage(owner) {
            return Err(PublicProfileError::Forbidden);
        }

        let slug = parse_channel_slug(raw_slug)?;
        let id = sanitize_text(&input.id, 128, false).ok_or_else(|| {
            PublicProfileError::InvalidInput("post id must not be empty".to_owned())
        })?;
        let body = sanitize_text(&input.body, MAX_POST_BODY_LEN, true).ok_or_else(|| {
            PublicProfileError::InvalidInput("post body must not be empty".to_owned())
        })?;
        let title = input
            .title
            .as_deref()
            .and_then(|value| sanitize_text(value, MAX_POST_TITLE_LEN, false));

        let now = Utc::now();
        let channel = self
            .store
            .get_active_published_channel_by_slug(owner, &slug, now)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        let post = PublishedChannelPostRecord {
            id,
            published_channel_id: channel.id,
            title,
            body,
            published_at: now,
            unpublished_at: None,
        };

        self.store.publish_channel_post(owner, post, now).await
    }

    /// Subscribes an authenticated account to an actively published channel.
    ///
    /// Subscription grants strictly read-only published feed access and NEVER
    /// grants write access, internal history, team access, or private documents.
    pub async fn subscribe_channel(
        &self,
        actor: &ProfileActor,
        raw_handle: &str,
        raw_slug: &str,
    ) -> Result<ChannelSubscriptionRecord, PublicProfileError> {
        let now = Utc::now();
        let handle = MailboxHandle::parse_normalized(raw_handle)
            .map_err(|_| PublicProfileError::NotFound)?;
        let slug = parse_channel_slug(raw_slug).map_err(|_| PublicProfileError::NotFound)?;

        let binding = self
            .store
            .resolve_active_handle(handle.as_str())
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        let profile = self
            .store
            .get_profile_by_owner(binding.owner)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if profile.visibility != ProfileVisibility::Public {
            return Err(PublicProfileError::NotFound);
        }

        let channel = self
            .store
            .get_active_published_channel_by_slug(binding.owner, &slug, now)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if !channel.is_active(now) {
            return Err(PublicProfileError::NotFound);
        }

        if binding.owner.kind == ProfileOwnerKind::Account
            && actor.account_id != binding.owner.id
            && self
                .store
                .is_account_blocked_either_way(actor.account_id, binding.owner.id)
                .await?
        {
            return Err(PublicProfileError::Forbidden);
        }

        match channel.subscription_policy {
            ChannelSubscriptionPolicy::Open => {}
            ChannelSubscriptionPolicy::Approval => {
                return Err(PublicProfileError::SubscriptionApprovalRequired);
            }
            ChannelSubscriptionPolicy::Closed => {
                return Err(PublicProfileError::SubscriptionsClosed);
            }
        }

        self.store
            .upsert_subscription(actor.account_id, channel.id, now)
            .await
    }

    /// Unsubscribes an authenticated account from a published channel.
    pub async fn unsubscribe_channel(
        &self,
        actor: &ProfileActor,
        published_channel_id: Uuid,
    ) -> Result<bool, PublicProfileError> {
        self.store
            .delete_subscription(actor.account_id, published_channel_id)
            .await
    }

    /// Updates notification preference or read cursor for the caller's own subscription.
    pub async fn update_subscription(
        &self,
        actor: &ProfileActor,
        published_channel_id: Uuid,
        input: UpdateSubscriptionInput,
    ) -> Result<ChannelSubscriptionRecord, PublicProfileError> {
        self.store
            .update_subscription(actor.account_id, published_channel_id, input)
            .await
    }

    /// Reads a subscribed channel's published feed.
    ///
    /// Re-verifies on every call that:
    /// 1. The caller is subscribed to `published_channel_id`.
    /// 2. The channel is still actively published (`unpublished_at IS NULL`).
    /// 3. The channel owner's profile is still `visibility = 'public'` with an active handle.
    ///
    /// Returns [`PublicProfileError::NotFound`] immediately if the channel was
    /// unpublished or the owner hid their profile.
    pub async fn read_subscribed_feed(
        &self,
        actor: &ProfileActor,
        published_channel_id: Uuid,
    ) -> Result<SubscribedChannelFeed, PublicProfileError> {
        self.read_subscribed_feed_at(actor, published_channel_id, Utc::now())
            .await
    }

    /// Time-parameterized version of [`Self::read_subscribed_feed`] for deterministic testing.
    pub async fn read_subscribed_feed_at(
        &self,
        actor: &ProfileActor,
        published_channel_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<SubscribedChannelFeed, PublicProfileError> {
        let subscription = self
            .store
            .get_subscription(actor.account_id, published_channel_id)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        let channel_record = self
            .store
            .get_published_channel_by_id(published_channel_id)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if !channel_record.is_active(now) {
            return Err(PublicProfileError::NotFound);
        }

        let profile = self
            .store
            .get_profile_by_owner(channel_record.owner)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        if profile.visibility != ProfileVisibility::Public {
            return Err(PublicProfileError::NotFound);
        }

        let owner_handle = self
            .store
            .find_active_handle_by_owner(channel_record.owner)
            .await?
            .ok_or(PublicProfileError::NotFound)?;

        let posts = self
            .store
            .list_active_published_posts(channel_record.id, now)
            .await?;
        let projected_channel =
            project_channel(&channel_record, &posts, now).ok_or(PublicProfileError::NotFound)?;

        Ok(SubscribedChannelFeed {
            subscription,
            owner_handle,
            owner_kind: channel_record.owner.kind,
            channel: projected_channel,
            access: SubscriptionAccessCapabilities::read_only_published(),
        })
    }

    /// Lists only currently accessible subscribed channels for `actor`,
    /// automatically filtering out unpublished channels and hidden profiles.
    pub async fn list_active_subscribed_feeds(
        &self,
        actor: &ProfileActor,
    ) -> Result<Vec<SubscribedChannelFeed>, PublicProfileError> {
        let now = Utc::now();
        let subscriptions = self.store.list_subscriptions(actor.account_id).await?;
        let mut feeds = Vec::new();
        for subscription in subscriptions {
            if let Ok(feed) = self
                .read_subscribed_feed_at(actor, subscription.published_channel_id, now)
                .await
            {
                feeds.push(feed);
            }
        }
        Ok(feeds)
    }
}

/// Deterministic in-memory implementation of [`PublicProfileStore`] for tests and local harnesses.
#[derive(Default)]
pub struct InMemoryPublicProfileStore {
    state: RwLock<InMemoryState>,
}

#[derive(Default)]
struct InMemoryState {
    handles: HashMap<String, ActiveHandleBinding>,
    profiles: HashMap<ProfileOwner, PublicProfileRecord>,
    channels: HashMap<Uuid, PublishedChannelRecord>,
    posts: HashMap<Uuid, Vec<PublishedChannelPostRecord>>,
    subscriptions: HashMap<(Uuid, Uuid), ChannelSubscriptionRecord>,
    blocks: HashSet<(Uuid, Uuid)>,
    audit_events: Vec<ProfileAuditEvent>,
}

impl InMemoryPublicProfileStore {
    /// Creates an empty in-memory store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an active handle binding in the in-memory `handles` table.
    pub fn bind_active_handle(
        &self,
        raw_handle: &str,
        owner: ProfileOwner,
    ) -> Result<String, PublicProfileError> {
        let handle = MailboxHandle::parse_normalized(raw_handle).map_err(|_| {
            PublicProfileError::InvalidInput("invalid or reserved handle".to_owned())
        })?;
        let normalized = handle.as_str().to_owned();
        let mut guard = self
            .state
            .write()
            .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
        guard.handles.insert(
            normalized.clone(),
            ActiveHandleBinding {
                handle: normalized.clone(),
                owner,
            },
        );
        Ok(normalized)
    }

    /// Returns a snapshot of recorded audit events.
    pub fn audit_events(&self) -> Vec<ProfileAuditEvent> {
        self.state
            .read()
            .map(|guard| guard.audit_events.clone())
            .unwrap_or_default()
    }

    /// Records a directional block (`blocker -> blocked`) in the in-memory `account_blocks` table.
    pub fn block_account_pair(&self, blocker: Uuid, blocked: Uuid) {
        if let Ok(mut guard) = self.state.write() {
            guard.blocks.insert((blocker, blocked));
        }
    }
}

fn bump_in_memory_profile_version(
    state: &mut InMemoryState,
    owner: ProfileOwner,
    now: DateTime<Utc>,
) -> i64 {
    let entry = state.profiles.entry(owner).or_insert(PublicProfileRecord {
        owner,
        visibility: ProfileVisibility::Private,
        display_name: None,
        bio: None,
        avatar_public_url: None,
        links: Vec::new(),
        show_rox_email: false,
        allow_indexing: false,
        dm_policy: DmPolicy::Requests,
        version: 0,
        updated_at: now,
    });
    entry.version += 1;
    entry.updated_at = now;
    entry.version
}

impl PublicProfileStore for InMemoryPublicProfileStore {
    fn resolve_active_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> StoreFuture<'a, Option<ActiveHandleBinding>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard.handles.get(handle).cloned())
        })
    }

    fn find_active_handle_by_owner<'a>(
        &'a self,
        owner: ProfileOwner,
    ) -> StoreFuture<'a, Option<String>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard
                .handles
                .values()
                .find(|binding| binding.owner == owner)
                .map(|binding| binding.handle.clone()))
        })
    }

    fn get_profile_by_owner<'a>(
        &'a self,
        owner: ProfileOwner,
    ) -> StoreFuture<'a, Option<PublicProfileRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard.profiles.get(&owner).cloned())
        })
    }

    fn save_profile_with_version<'a>(
        &'a self,
        mut record: PublicProfileRecord,
        expected_version: i64,
    ) -> StoreFuture<'a, PublicProfileRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let current_version = guard
                .profiles
                .get(&record.owner)
                .map_or(0, |row| row.version);
            if current_version != expected_version {
                return Err(PublicProfileError::VersionConflict {
                    expected: expected_version,
                    actual: current_version,
                });
            }
            record.version = current_version + 1;
            guard.profiles.insert(record.owner, record.clone());
            Ok(record)
        })
    }

    fn list_active_published_channels<'a>(
        &'a self,
        owner: ProfileOwner,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, Vec<PublishedChannelRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let mut channels: Vec<PublishedChannelRecord> = guard
                .channels
                .values()
                .filter(|ch| ch.owner == owner && ch.is_active(now))
                .cloned()
                .collect();
            channels.sort_by(|a, b| {
                b.published_at
                    .cmp(&a.published_at)
                    .then_with(|| a.slug.cmp(&b.slug))
            });
            channels.truncate(MAX_CHANNELS);
            Ok(channels)
        })
    }

    fn get_active_published_channel_by_slug<'a>(
        &'a self,
        owner: ProfileOwner,
        slug: &'a str,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, Option<PublishedChannelRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard
                .channels
                .values()
                .find(|ch| ch.owner == owner && ch.slug == slug && ch.is_active(now))
                .cloned())
        })
    }

    fn get_published_channel_by_id<'a>(
        &'a self,
        published_channel_id: Uuid,
    ) -> StoreFuture<'a, Option<PublishedChannelRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard.channels.get(&published_channel_id).cloned())
        })
    }

    fn publish_channel<'a>(
        &'a self,
        mut record: PublishedChannelRecord,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, ChannelPublicationOutcome> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;

            if let Some(existing_id) = guard
                .channels
                .values()
                .find(|ch| ch.owner == record.owner && ch.slug == record.slug)
                .map(|ch| ch.id)
            {
                record.id = existing_id;
            }
            record.published_at = Some(now);
            record.unpublished_at = None;
            guard.channels.insert(record.id, record.clone());
            let profile_version = bump_in_memory_profile_version(&mut guard, record.owner, now);

            Ok(ChannelPublicationOutcome {
                channel: record,
                profile_version,
            })
        })
    }

    fn unpublish_channel<'a>(
        &'a self,
        owner: ProfileOwner,
        slug: &'a str,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, ChannelPublicationOutcome> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;

            let existing_id = guard
                .channels
                .values()
                .find(|ch| {
                    ch.owner == owner
                        && ch.slug == slug
                        && ch.published_at.is_some()
                        && ch.unpublished_at.is_none()
                })
                .map(|ch| ch.id)
                .ok_or(PublicProfileError::NotFound)?;

            let updated = {
                let channel = guard
                    .channels
                    .get_mut(&existing_id)
                    .ok_or(PublicProfileError::NotFound)?;
                channel.unpublished_at = Some(now);
                channel.clone()
            };

            let profile_version = bump_in_memory_profile_version(&mut guard, owner, now);
            Ok(ChannelPublicationOutcome {
                channel: updated,
                profile_version,
            })
        })
    }

    fn list_active_published_posts<'a>(
        &'a self,
        published_channel_id: Uuid,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, Vec<PublishedChannelPostRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let mut posts: Vec<PublishedChannelPostRecord> = guard
                .posts
                .get(&published_channel_id)
                .into_iter()
                .flatten()
                .filter(|post| post.is_active(now))
                .cloned()
                .collect();
            posts.sort_by(|a, b| {
                b.published_at
                    .cmp(&a.published_at)
                    .then_with(|| a.id.cmp(&b.id))
            });
            posts.truncate(MAX_POSTS);
            Ok(posts)
        })
    }

    fn publish_channel_post<'a>(
        &'a self,
        owner: ProfileOwner,
        post: PublishedChannelPostRecord,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, i64> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let entries = guard.posts.entry(post.published_channel_id).or_default();
            if let Some(existing) = entries.iter_mut().find(|item| item.id == post.id) {
                *existing = post;
            } else {
                entries.push(post);
            }
            Ok(bump_in_memory_profile_version(&mut guard, owner, now))
        })
    }

    fn upsert_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
        now: DateTime<Utc>,
    ) -> StoreFuture<'a, ChannelSubscriptionRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let entry = guard
                .subscriptions
                .entry((account_id, published_channel_id))
                .or_insert(ChannelSubscriptionRecord {
                    account_id,
                    published_channel_id,
                    notifications_enabled: true,
                    read_cursor: None,
                    created_at: now,
                });
            Ok(entry.clone())
        })
    }

    fn delete_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> StoreFuture<'a, bool> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard
                .subscriptions
                .remove(&(account_id, published_channel_id))
                .is_some())
        })
    }

    fn get_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> StoreFuture<'a, Option<ChannelSubscriptionRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard
                .subscriptions
                .get(&(account_id, published_channel_id))
                .cloned())
        })
    }

    fn list_subscriptions<'a>(
        &'a self,
        account_id: Uuid,
    ) -> StoreFuture<'a, Vec<ChannelSubscriptionRecord>> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let mut subs: Vec<ChannelSubscriptionRecord> = guard
                .subscriptions
                .values()
                .filter(|sub| sub.account_id == account_id)
                .cloned()
                .collect();
            subs.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            Ok(subs)
        })
    }

    fn update_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
        input: UpdateSubscriptionInput,
    ) -> StoreFuture<'a, ChannelSubscriptionRecord> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            let sub = guard
                .subscriptions
                .get_mut(&(account_id, published_channel_id))
                .ok_or(PublicProfileError::NotFound)?;
            if let Some(enabled) = input.notifications_enabled {
                sub.notifications_enabled = enabled;
            }
            if let Some(cursor) = input.read_cursor {
                sub.read_cursor = Some(cursor);
            }
            Ok(sub.clone())
        })
    }

    fn record_audit_event<'a>(&'a self, event: ProfileAuditEvent) -> StoreFuture<'a, ()> {
        Box::pin(async move {
            let mut guard = self
                .state
                .write()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            guard.audit_events.push(event);
            Ok(())
        })
    }

    fn is_account_blocked_either_way<'a>(
        &'a self,
        account_a: Uuid,
        account_b: Uuid,
    ) -> StoreFuture<'a, bool> {
        Box::pin(async move {
            let guard = self
                .state
                .read()
                .map_err(|_| PublicProfileError::Storage("in-memory lock poisoned".to_owned()))?;
            Ok(guard.blocks.contains(&(account_a, account_b))
                || guard.blocks.contains(&(account_b, account_a)))
        })
    }
}

#[cfg(feature = "outbound")]
mod pg {
    use super::*;
    use sqlx::postgres::PgRow;
    use sqlx::{PgPool, Row as _};

    /// PostgreSQL adapter backed by `handles`, `public_profiles`,
    /// `published_channels`, and `channel_subscriptions`.
    ///
    /// Uses runtime `sqlx::query` calls so offline `.sqlx` caches are untouched,
    /// and never queries internal channel history, attachments, or private tables.
    #[derive(Clone, Debug)]
    pub struct PgPublicProfileStore {
        pool: PgPool,
    }

    impl PgPublicProfileStore {
        /// Wraps a PostgreSQL connection pool.
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }
    }

    fn map_sqlx_err(err: sqlx::Error) -> PublicProfileError {
        PublicProfileError::Storage(err.to_string())
    }

    fn row_to_profile(row: &PgRow) -> Result<PublicProfileRecord, PublicProfileError> {
        let owner_kind_str: String = row.try_get("owner_kind").map_err(map_sqlx_err)?;
        let owner_id: Uuid = row.try_get("owner_id").map_err(map_sqlx_err)?;
        let visibility_str: String = row.try_get("visibility").map_err(map_sqlx_err)?;
        let display_name: Option<String> = row.try_get("display_name").map_err(map_sqlx_err)?;
        let bio: Option<String> = row.try_get("bio").map_err(map_sqlx_err)?;
        let avatar_public_url: Option<String> =
            row.try_get("avatar_public_url").map_err(map_sqlx_err)?;
        let links_json: String = row.try_get("links_json").map_err(map_sqlx_err)?;
        let links: Vec<PublicProfileLink> = serde_json::from_str(&links_json).unwrap_or_default();
        let show_rox_email: bool = row.try_get("show_rox_email").map_err(map_sqlx_err)?;
        let allow_indexing: bool = row.try_get("allow_indexing").map_err(map_sqlx_err)?;
        let dm_policy_str: String = row.try_get("dm_policy").map_err(map_sqlx_err)?;
        let version: i64 = row.try_get("version").map_err(map_sqlx_err)?;
        let updated_at: DateTime<Utc> = row.try_get("updated_at").map_err(map_sqlx_err)?;

        Ok(PublicProfileRecord {
            owner: ProfileOwner {
                kind: ProfileOwnerKind::parse(&owner_kind_str)?,
                id: owner_id,
            },
            visibility: ProfileVisibility::parse(&visibility_str)?,
            display_name,
            bio,
            avatar_public_url,
            links,
            show_rox_email,
            allow_indexing,
            dm_policy: DmPolicy::parse(&dm_policy_str)?,
            version,
            updated_at,
        })
    }

    fn row_to_published_channel(row: &PgRow) -> Result<PublishedChannelRecord, PublicProfileError> {
        let id: Uuid = row.try_get("id").map_err(map_sqlx_err)?;
        let owner_kind_str: String = row.try_get("owner_kind").map_err(map_sqlx_err)?;
        let owner_id: Uuid = row.try_get("owner_id").map_err(map_sqlx_err)?;
        let channel_id: Uuid = row.try_get("channel_id").map_err(map_sqlx_err)?;
        let slug: String = row.try_get("slug").map_err(map_sqlx_err)?;
        let title: String = row.try_get("title").map_err(map_sqlx_err)?;
        let description: Option<String> = row.try_get("description").map_err(map_sqlx_err)?;
        let published_at: Option<DateTime<Utc>> =
            row.try_get("published_at").map_err(map_sqlx_err)?;
        let unpublished_at: Option<DateTime<Utc>> =
            row.try_get("unpublished_at").map_err(map_sqlx_err)?;
        let policy_str: String = row.try_get("subscription_policy").map_err(map_sqlx_err)?;
        let created_at: DateTime<Utc> = row.try_get("created_at").map_err(map_sqlx_err)?;

        Ok(PublishedChannelRecord {
            id,
            owner: ProfileOwner {
                kind: ProfileOwnerKind::parse(&owner_kind_str)?,
                id: owner_id,
            },
            channel_id,
            slug,
            title,
            description,
            published_at,
            unpublished_at,
            subscription_policy: ChannelSubscriptionPolicy::parse(&policy_str)?,
            created_at,
        })
    }

    fn row_to_subscription(row: &PgRow) -> Result<ChannelSubscriptionRecord, PublicProfileError> {
        Ok(ChannelSubscriptionRecord {
            account_id: row.try_get("account_id").map_err(map_sqlx_err)?,
            published_channel_id: row.try_get("published_channel_id").map_err(map_sqlx_err)?,
            notifications_enabled: row.try_get("notifications_enabled").map_err(map_sqlx_err)?,
            read_cursor: row.try_get("read_cursor").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        })
    }

    impl PublicProfileStore for PgPublicProfileStore {
        fn resolve_active_handle<'a>(
            &'a self,
            handle: &'a str,
        ) -> StoreFuture<'a, Option<ActiveHandleBinding>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT normalized, owner_kind, COALESCE(account_id, team_id) AS owner_id \
                     FROM handles \
                     WHERE normalized = $1 \
                       AND state = 'active' \
                       AND owner_kind IN ('account', 'team') \
                       AND COALESCE(account_id, team_id) IS NOT NULL \
                     LIMIT 1",
                )
                .bind(handle)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                match row {
                    Some(row) => {
                        let normalized: String = row.try_get("normalized").map_err(map_sqlx_err)?;
                        let owner_kind: String = row.try_get("owner_kind").map_err(map_sqlx_err)?;
                        let owner_id: Uuid = row.try_get("owner_id").map_err(map_sqlx_err)?;
                        Ok(Some(ActiveHandleBinding {
                            handle: normalized,
                            owner: ProfileOwner {
                                kind: ProfileOwnerKind::parse(&owner_kind)?,
                                id: owner_id,
                            },
                        }))
                    }
                    None => Ok(None),
                }
            })
        }

        fn find_active_handle_by_owner<'a>(
            &'a self,
            owner: ProfileOwner,
        ) -> StoreFuture<'a, Option<String>> {
            Box::pin(async move {
                let sql = match owner.kind {
                    ProfileOwnerKind::Account => {
                        "SELECT normalized FROM handles \
                         WHERE state = 'active' AND owner_kind = 'account' AND account_id = $1 \
                         LIMIT 1"
                    }
                    ProfileOwnerKind::Team => {
                        "SELECT normalized FROM handles \
                         WHERE state = 'active' AND owner_kind = 'team' AND team_id = $1 \
                         LIMIT 1"
                    }
                };
                let row = sqlx::query(sql)
                    .bind(owner.id)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(map_sqlx_err)?;
                match row {
                    Some(row) => Ok(Some(row.try_get("normalized").map_err(map_sqlx_err)?)),
                    None => Ok(None),
                }
            })
        }

        fn get_profile_by_owner<'a>(
            &'a self,
            owner: ProfileOwner,
        ) -> StoreFuture<'a, Option<PublicProfileRecord>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT owner_kind, owner_id, visibility, display_name, bio, \
                            avatar_public_url, links::text AS links_json, show_rox_email, \
                            allow_indexing, dm_policy, version, updated_at \
                     FROM public_profiles \
                     WHERE owner_kind = $1 AND owner_id = $2",
                )
                .bind(owner.kind.as_str())
                .bind(owner.id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_profile).transpose()
            })
        }

        fn save_profile_with_version<'a>(
            &'a self,
            mut record: PublicProfileRecord,
            expected_version: i64,
        ) -> StoreFuture<'a, PublicProfileRecord> {
            Box::pin(async move {
                let links_json = serde_json::to_string(&record.links)
                    .map_err(|err| PublicProfileError::Storage(err.to_string()))?;
                let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

                let new_version: Option<i64> = if expected_version == 0 {
                    let row = sqlx::query(
                        "INSERT INTO public_profiles ( \
                             owner_kind, owner_id, visibility, display_name, bio, \
                             avatar_public_url, links, show_rox_email, allow_indexing, \
                             dm_policy, version, updated_at \
                         ) VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb, $8, $9, $10, 1, $11) \
                         ON CONFLICT (owner_kind, owner_id) DO NOTHING \
                         RETURNING version",
                    )
                    .bind(record.owner.kind.as_str())
                    .bind(record.owner.id)
                    .bind(record.visibility.as_str())
                    .bind(&record.display_name)
                    .bind(&record.bio)
                    .bind(&record.avatar_public_url)
                    .bind(&links_json)
                    .bind(record.show_rox_email)
                    .bind(record.allow_indexing)
                    .bind(record.dm_policy.as_str())
                    .bind(record.updated_at)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(map_sqlx_err)?;
                    match row {
                        Some(r) => Some(r.try_get("version").map_err(map_sqlx_err)?),
                        None => None,
                    }
                } else {
                    let row = sqlx::query(
                        "UPDATE public_profiles \
                         SET visibility = $3, \
                             display_name = $4, \
                             bio = $5, \
                             avatar_public_url = $6, \
                             links = $7::jsonb, \
                             show_rox_email = $8, \
                             allow_indexing = $9, \
                             dm_policy = $10, \
                             version = version + 1, \
                             updated_at = $11 \
                         WHERE owner_kind = $1 AND owner_id = $2 AND version = $12 \
                         RETURNING version",
                    )
                    .bind(record.owner.kind.as_str())
                    .bind(record.owner.id)
                    .bind(record.visibility.as_str())
                    .bind(&record.display_name)
                    .bind(&record.bio)
                    .bind(&record.avatar_public_url)
                    .bind(&links_json)
                    .bind(record.show_rox_email)
                    .bind(record.allow_indexing)
                    .bind(record.dm_policy.as_str())
                    .bind(record.updated_at)
                    .bind(expected_version)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(map_sqlx_err)?;
                    match row {
                        Some(r) => Some(r.try_get("version").map_err(map_sqlx_err)?),
                        None => None,
                    }
                };

                let Some(version) = new_version else {
                    let actual_row = sqlx::query(
                        "SELECT version FROM public_profiles \
                         WHERE owner_kind = $1 AND owner_id = $2",
                    )
                    .bind(record.owner.kind.as_str())
                    .bind(record.owner.id)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(map_sqlx_err)?;
                    let actual = match actual_row {
                        Some(r) => r.try_get::<i64, _>("version").map_err(map_sqlx_err)?,
                        None => 0,
                    };
                    tx.rollback().await.map_err(map_sqlx_err)?;
                    return Err(PublicProfileError::VersionConflict {
                        expected: expected_version,
                        actual,
                    });
                };

                tx.commit().await.map_err(map_sqlx_err)?;
                record.version = version;
                Ok(record)
            })
        }

        fn list_active_published_channels<'a>(
            &'a self,
            owner: ProfileOwner,
            now: DateTime<Utc>,
        ) -> StoreFuture<'a, Vec<PublishedChannelRecord>> {
            Box::pin(async move {
                let rows = sqlx::query(
                    "SELECT id, owner_kind, owner_id, channel_id, slug, title, description, \
                            published_at, unpublished_at, subscription_policy, created_at \
                     FROM published_channels \
                     WHERE owner_kind = $1 \
                       AND owner_id = $2 \
                       AND published_at IS NOT NULL \
                       AND published_at <= $3 \
                       AND unpublished_at IS NULL \
                     ORDER BY published_at DESC, slug ASC \
                     LIMIT 50",
                )
                .bind(owner.kind.as_str())
                .bind(owner.id)
                .bind(now)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                rows.iter().map(row_to_published_channel).collect()
            })
        }

        fn get_active_published_channel_by_slug<'a>(
            &'a self,
            owner: ProfileOwner,
            slug: &'a str,
            now: DateTime<Utc>,
        ) -> StoreFuture<'a, Option<PublishedChannelRecord>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT id, owner_kind, owner_id, channel_id, slug, title, description, \
                            published_at, unpublished_at, subscription_policy, created_at \
                     FROM published_channels \
                     WHERE owner_kind = $1 \
                       AND owner_id = $2 \
                       AND slug = $3 \
                       AND published_at IS NOT NULL \
                       AND published_at <= $4 \
                       AND unpublished_at IS NULL \
                     LIMIT 1",
                )
                .bind(owner.kind.as_str())
                .bind(owner.id)
                .bind(slug)
                .bind(now)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_published_channel).transpose()
            })
        }

        fn get_published_channel_by_id<'a>(
            &'a self,
            published_channel_id: Uuid,
        ) -> StoreFuture<'a, Option<PublishedChannelRecord>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT id, owner_kind, owner_id, channel_id, slug, title, description, \
                            published_at, unpublished_at, subscription_policy, created_at \
                     FROM published_channels \
                     WHERE id = $1",
                )
                .bind(published_channel_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_published_channel).transpose()
            })
        }

        fn publish_channel<'a>(
            &'a self,
            record: PublishedChannelRecord,
            now: DateTime<Utc>,
        ) -> StoreFuture<'a, ChannelPublicationOutcome> {
            Box::pin(async move {
                let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

                let channel_row = sqlx::query(
                    "INSERT INTO published_channels ( \
                         id, owner_kind, owner_id, channel_id, slug, title, description, \
                         published_at, unpublished_at, subscription_policy, created_at \
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULL, $9, $10) \
                     ON CONFLICT (owner_kind, owner_id, slug) DO UPDATE \
                     SET channel_id = EXCLUDED.channel_id, \
                         title = EXCLUDED.title, \
                         description = EXCLUDED.description, \
                         published_at = EXCLUDED.published_at, \
                         unpublished_at = NULL, \
                         subscription_policy = EXCLUDED.subscription_policy \
                     RETURNING id, owner_kind, owner_id, channel_id, slug, title, description, \
                               published_at, unpublished_at, subscription_policy, created_at",
                )
                .bind(record.id)
                .bind(record.owner.kind.as_str())
                .bind(record.owner.id)
                .bind(record.channel_id)
                .bind(&record.slug)
                .bind(&record.title)
                .bind(&record.description)
                .bind(now)
                .bind(record.subscription_policy.as_str())
                .bind(record.created_at)
                .fetch_one(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                let channel = row_to_published_channel(&channel_row)?;

                let version_row = sqlx::query(
                    "INSERT INTO public_profiles (owner_kind, owner_id, version, updated_at) \
                     VALUES ($1, $2, 1, $3) \
                     ON CONFLICT (owner_kind, owner_id) DO UPDATE \
                     SET version = public_profiles.version + 1, \
                         updated_at = EXCLUDED.updated_at \
                     RETURNING version",
                )
                .bind(record.owner.kind.as_str())
                .bind(record.owner.id)
                .bind(now)
                .fetch_one(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                let profile_version: i64 = version_row.try_get("version").map_err(map_sqlx_err)?;

                tx.commit().await.map_err(map_sqlx_err)?;
                Ok(ChannelPublicationOutcome {
                    channel,
                    profile_version,
                })
            })
        }

        fn unpublish_channel<'a>(
            &'a self,
            owner: ProfileOwner,
            slug: &'a str,
            now: DateTime<Utc>,
        ) -> StoreFuture<'a, ChannelPublicationOutcome> {
            Box::pin(async move {
                let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

                let channel_row = sqlx::query(
                    "UPDATE published_channels \
                     SET unpublished_at = $4 \
                     WHERE owner_kind = $1 \
                       AND owner_id = $2 \
                       AND slug = $3 \
                       AND published_at IS NOT NULL \
                       AND unpublished_at IS NULL \
                     RETURNING id, owner_kind, owner_id, channel_id, slug, title, description, \
                               published_at, unpublished_at, subscription_policy, created_at",
                )
                .bind(owner.kind.as_str())
                .bind(owner.id)
                .bind(slug)
                .bind(now)
                .fetch_optional(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                let Some(channel_row) = channel_row else {
                    tx.rollback().await.map_err(map_sqlx_err)?;
                    return Err(PublicProfileError::NotFound);
                };
                let channel = row_to_published_channel(&channel_row)?;

                let version_row = sqlx::query(
                    "INSERT INTO public_profiles (owner_kind, owner_id, version, updated_at) \
                     VALUES ($1, $2, 1, $3) \
                     ON CONFLICT (owner_kind, owner_id) DO UPDATE \
                     SET version = public_profiles.version + 1, \
                         updated_at = EXCLUDED.updated_at \
                     RETURNING version",
                )
                .bind(owner.kind.as_str())
                .bind(owner.id)
                .bind(now)
                .fetch_one(&mut *tx)
                .await
                .map_err(map_sqlx_err)?;

                let profile_version: i64 = version_row.try_get("version").map_err(map_sqlx_err)?;

                tx.commit().await.map_err(map_sqlx_err)?;
                Ok(ChannelPublicationOutcome {
                    channel,
                    profile_version,
                })
            })
        }

        fn list_active_published_posts<'a>(
            &'a self,
            _published_channel_id: Uuid,
            _now: DateTime<Utc>,
        ) -> StoreFuture<'a, Vec<PublishedChannelPostRecord>> {
            // Never read internal channel_message or attachment tables; public
            // posts come only from an explicit published-posts store once migrated.
            Box::pin(async { Ok(Vec::new()) })
        }

        fn publish_channel_post<'a>(
            &'a self,
            owner: ProfileOwner,
            _post: PublishedChannelPostRecord,
            now: DateTime<Utc>,
        ) -> StoreFuture<'a, i64> {
            Box::pin(async move {
                let row = sqlx::query(
                    "INSERT INTO public_profiles (owner_kind, owner_id, version, updated_at) \
                     VALUES ($1, $2, 1, $3) \
                     ON CONFLICT (owner_kind, owner_id) DO UPDATE \
                     SET version = public_profiles.version + 1, \
                         updated_at = EXCLUDED.updated_at \
                     RETURNING version",
                )
                .bind(owner.kind.as_str())
                .bind(owner.id)
                .bind(now)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.try_get("version").map_err(map_sqlx_err)
            })
        }

        fn upsert_subscription<'a>(
            &'a self,
            account_id: Uuid,
            published_channel_id: Uuid,
            now: DateTime<Utc>,
        ) -> StoreFuture<'a, ChannelSubscriptionRecord> {
            Box::pin(async move {
                sqlx::query(
                    "INSERT INTO channel_subscriptions ( \
                         account_id, published_channel_id, notifications_enabled, created_at \
                     ) VALUES ($1, $2, TRUE, $3) \
                     ON CONFLICT (account_id, published_channel_id) DO NOTHING",
                )
                .bind(account_id)
                .bind(published_channel_id)
                .bind(now)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                let row = sqlx::query(
                    "SELECT account_id, published_channel_id, notifications_enabled, \
                            read_cursor, created_at \
                     FROM channel_subscriptions \
                     WHERE account_id = $1 AND published_channel_id = $2",
                )
                .bind(account_id)
                .bind(published_channel_id)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row_to_subscription(&row)
            })
        }

        fn delete_subscription<'a>(
            &'a self,
            account_id: Uuid,
            published_channel_id: Uuid,
        ) -> StoreFuture<'a, bool> {
            Box::pin(async move {
                let result = sqlx::query(
                    "DELETE FROM channel_subscriptions \
                     WHERE account_id = $1 AND published_channel_id = $2",
                )
                .bind(account_id)
                .bind(published_channel_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(result.rows_affected() > 0)
            })
        }

        fn get_subscription<'a>(
            &'a self,
            account_id: Uuid,
            published_channel_id: Uuid,
        ) -> StoreFuture<'a, Option<ChannelSubscriptionRecord>> {
            Box::pin(async move {
                let row = sqlx::query(
                    "SELECT account_id, published_channel_id, notifications_enabled, \
                            read_cursor, created_at \
                     FROM channel_subscriptions \
                     WHERE account_id = $1 AND published_channel_id = $2",
                )
                .bind(account_id)
                .bind(published_channel_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                row.as_ref().map(row_to_subscription).transpose()
            })
        }

        fn list_subscriptions<'a>(
            &'a self,
            account_id: Uuid,
        ) -> StoreFuture<'a, Vec<ChannelSubscriptionRecord>> {
            Box::pin(async move {
                let rows = sqlx::query(
                    "SELECT account_id, published_channel_id, notifications_enabled, \
                            read_cursor, created_at \
                     FROM channel_subscriptions \
                     WHERE account_id = $1 \
                     ORDER BY created_at DESC \
                     LIMIT 200",
                )
                .bind(account_id)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                rows.iter().map(row_to_subscription).collect()
            })
        }

        fn update_subscription<'a>(
            &'a self,
            account_id: Uuid,
            published_channel_id: Uuid,
            input: UpdateSubscriptionInput,
        ) -> StoreFuture<'a, ChannelSubscriptionRecord> {
            Box::pin(async move {
                let row = sqlx::query(
                    "UPDATE channel_subscriptions \
                     SET notifications_enabled = COALESCE($3, notifications_enabled), \
                         read_cursor = COALESCE($4, read_cursor) \
                     WHERE account_id = $1 AND published_channel_id = $2 \
                     RETURNING account_id, published_channel_id, notifications_enabled, \
                               read_cursor, created_at",
                )
                .bind(account_id)
                .bind(published_channel_id)
                .bind(input.notifications_enabled)
                .bind(input.read_cursor)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

                let row = row.ok_or(PublicProfileError::NotFound)?;
                row_to_subscription(&row)
            })
        }

        fn record_audit_event<'a>(&'a self, event: ProfileAuditEvent) -> StoreFuture<'a, ()> {
            Box::pin(async move {
                tracing::info!(
                    owner_kind = event.owner.kind.as_str(),
                    owner_id = %event.owner.id,
                    actor_account_id = %event.actor_account_id,
                    action = ?event.action,
                    profile_version = event.profile_version,
                    channel_slug = ?event.channel_slug,
                    "public profile audit event"
                );
                Ok(())
            })
        }

        #[allow(
            clippy::disallowed_methods,
            reason = "runtime query for additive account_blocks table"
        )]
        fn is_account_blocked_either_way<'a>(
            &'a self,
            account_a: Uuid,
            account_b: Uuid,
        ) -> StoreFuture<'a, bool> {
            Box::pin(async move {
                let blocked: bool = sqlx::query_scalar(
                    "SELECT EXISTS( \
                         SELECT 1 FROM account_blocks \
                         WHERE (blocker_account_id = $1 AND blocked_account_id = $2) \
                            OR (blocker_account_id = $2 AND blocked_account_id = $1) \
                     )",
                )
                .bind(account_a)
                .bind(account_b)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
                Ok(blocked)
            })
        }
    }
}

#[cfg(feature = "outbound")]
pub use pg::PgPublicProfileStore;

#[cfg(feature = "inbound")]
mod http {
    use super::*;
    use axum::extract::{Path, State};
    use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
    use axum::response::{IntoResponse, Response};
    use axum::routing::{get, patch, post};
    use axum::{Json, Router};

    /// Cache-Control header applied to public profile and published channel responses.
    pub const PUBLIC_PROFILE_CACHE_CONTROL: &str = "public, max-age=60, must-revalidate";

    /// Resolves an authenticated [`ProfileActor`] from incoming HTTP headers.
    ///
    /// Implementations must fail closed with [`PublicProfileError::Unauthorized`]
    /// when no verified caller identity is present.
    pub trait PublicProfileAuthResolver: Send + Sync {
        /// Authenticates the incoming request headers into a verified [`ProfileActor`].
        fn resolve_actor<'a>(&'a self, headers: &'a HeaderMap) -> StoreFuture<'a, ProfileActor>;
    }

    #[derive(Serialize)]
    struct ErrorBody {
        error: &'static str,
    }

    fn identical_not_found_response() -> Response {
        let mut headers = HeaderMap::new();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            HeaderName::from_static("x-robots-tag"),
            HeaderValue::from_static("noindex, nofollow"),
        );
        (
            StatusCode::NOT_FOUND,
            headers,
            Json(ErrorBody { error: "not_found" }),
        )
            .into_response()
    }

    fn error_to_response(err: PublicProfileError) -> Response {
        match err {
            PublicProfileError::NotFound => identical_not_found_response(),
            PublicProfileError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                Json(ErrorBody {
                    error: "unauthorized",
                }),
            )
                .into_response(),
            PublicProfileError::Forbidden
            | PublicProfileError::SubscriptionsClosed
            | PublicProfileError::SubscriptionApprovalRequired => (
                StatusCode::FORBIDDEN,
                Json(ErrorBody { error: "forbidden" }),
            )
                .into_response(),
            PublicProfileError::InvalidInput(_) => (
                StatusCode::BAD_REQUEST,
                Json(ErrorBody {
                    error: "invalid_input",
                }),
            )
                .into_response(),
            PublicProfileError::VersionConflict { .. } => (
                StatusCode::CONFLICT,
                Json(ErrorBody {
                    error: "version_conflict",
                }),
            )
                .into_response(),
            PublicProfileError::Storage(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorBody {
                    error: "internal_error",
                }),
            )
                .into_response(),
        }
    }

    fn public_projection_headers(allow_indexing: bool, version: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(PUBLIC_PROFILE_CACHE_CONTROL),
        );
        headers.insert(
            HeaderName::from_static("x-robots-tag"),
            if allow_indexing {
                HeaderValue::from_static("index, follow")
            } else {
                HeaderValue::from_static("noindex, nofollow")
            },
        );
        if let Ok(etag) = HeaderValue::from_str(&format!("\"v{version}\"")) {
            headers.insert(header::ETAG, etag);
        }
        headers
    }

    /// Builds the anonymous public projection HTTP router matching the `rox-one-web` contract:
    /// - `GET /public/profiles/{handle}`
    /// - `GET /public/profiles/{handle}/channels/{slug}`
    pub fn public_profiles_router<S: PublicProfileStore + 'static>(
        service: Arc<PublicProfileService<S>>,
    ) -> Router {
        Router::new()
            .route(
                "/public/profiles/{handle}",
                get(get_public_profile_handler::<S>),
            )
            .route(
                "/public/profiles/{handle}/channels/{slug}",
                get(get_public_channel_handler::<S>),
            )
            .with_state(service)
    }

    struct ManagementState<S: PublicProfileStore, A: PublicProfileAuthResolver> {
        service: Arc<PublicProfileService<S>>,
        auth: Arc<A>,
    }

    impl<S: PublicProfileStore, A: PublicProfileAuthResolver> Clone for ManagementState<S, A> {
        fn clone(&self) -> Self {
            Self {
                service: Arc::clone(&self.service),
                auth: Arc::clone(&self.auth),
            }
        }
    }

    /// Builds the authenticated profile, channel publication, and subscription HTTP router.
    pub fn public_profiles_management_router<S, A>(
        service: Arc<PublicProfileService<S>>,
        auth: Arc<A>,
    ) -> Router
    where
        S: PublicProfileStore + 'static,
        A: PublicProfileAuthResolver + 'static,
    {
        let state = ManagementState { service, auth };
        Router::new()
            .route(
                "/account/profile",
                patch(patch_account_profile_handler::<S, A>),
            )
            .route(
                "/teams/{team_id}/profile",
                patch(patch_team_profile_handler::<S, A>),
            )
            .route(
                "/account/channels/publish",
                post(publish_account_channel_handler::<S, A>),
            )
            .route(
                "/account/channels/{slug}/unpublish",
                post(unpublish_account_channel_handler::<S, A>),
            )
            .route(
                "/teams/{team_id}/channels/publish",
                post(publish_team_channel_handler::<S, A>),
            )
            .route(
                "/teams/{team_id}/channels/{slug}/unpublish",
                post(unpublish_team_channel_handler::<S, A>),
            )
            .route(
                "/public/profiles/{handle}/channels/{slug}/subscribe",
                post(subscribe_channel_handler::<S, A>),
            )
            .route(
                "/channel-subscriptions",
                get(list_subscriptions_handler::<S, A>),
            )
            .route(
                "/channel-subscriptions/{published_channel_id}",
                patch(update_subscription_handler::<S, A>)
                    .delete(unsubscribe_channel_handler::<S, A>),
            )
            .route(
                "/channel-subscriptions/{published_channel_id}/feed",
                get(read_subscribed_feed_handler::<S, A>),
            )
            .with_state(state)
    }

    /// Builds a combined HTTP router mounting both anonymous public projections and
    /// authenticated profile/publication/subscription management routes.
    pub fn full_public_profiles_router<S, A>(
        service: Arc<PublicProfileService<S>>,
        auth: Arc<A>,
    ) -> Router
    where
        S: PublicProfileStore + 'static,
        A: PublicProfileAuthResolver + 'static,
    {
        public_profiles_router(Arc::clone(&service))
            .merge(public_profiles_management_router(service, auth))
    }

    async fn get_public_profile_handler<S: PublicProfileStore>(
        State(service): State<Arc<PublicProfileService<S>>>,
        Path(handle): Path<String>,
    ) -> Response {
        match service.get_public_profile(&handle).await {
            Ok(projection) => {
                let headers =
                    public_projection_headers(projection.allow_indexing, &projection.version);
                (StatusCode::OK, headers, Json(projection)).into_response()
            }
            Err(err) => error_to_response(err),
        }
    }

    async fn get_public_channel_handler<S: PublicProfileStore>(
        State(service): State<Arc<PublicProfileService<S>>>,
        Path((handle, slug)): Path<(String, String)>,
    ) -> Response {
        match service.get_public_channel(&handle, &slug).await {
            Ok(page) => {
                let headers =
                    public_projection_headers(page.profile.allow_indexing, &page.profile.version);
                (StatusCode::OK, headers, Json(page)).into_response()
            }
            Err(err) => error_to_response(err),
        }
    }

    async fn patch_account_profile_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Json(input): Json<UpdatePublicProfileInput>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        let owner = ProfileOwner::account(actor.account_id);
        match state
            .service
            .update_public_profile(&actor, owner, input)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn patch_team_profile_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path(team_id): Path<Uuid>,
        Json(input): Json<UpdatePublicProfileInput>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        let owner = ProfileOwner::team(team_id);
        match state
            .service
            .update_public_profile(&actor, owner, input)
            .await
        {
            Ok(record) => (StatusCode::OK, Json(record)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn publish_account_channel_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Json(input): Json<PublishChannelInput>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        let owner = ProfileOwner::account(actor.account_id);
        match state.service.publish_channel(&actor, owner, input).await {
            Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn unpublish_account_channel_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path(slug): Path<String>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        let owner = ProfileOwner::account(actor.account_id);
        match state.service.unpublish_channel(&actor, owner, &slug).await {
            Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn publish_team_channel_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path(team_id): Path<Uuid>,
        Json(input): Json<PublishChannelInput>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        let owner = ProfileOwner::team(team_id);
        match state.service.publish_channel(&actor, owner, input).await {
            Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn unpublish_team_channel_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path((team_id, slug)): Path<(Uuid, String)>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        let owner = ProfileOwner::team(team_id);
        match state.service.unpublish_channel(&actor, owner, &slug).await {
            Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn subscribe_channel_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path((handle, slug)): Path<(String, String)>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .subscribe_channel(&actor, &handle, &slug)
            .await
        {
            Ok(sub) => (StatusCode::OK, Json(sub)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn unsubscribe_channel_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path(published_channel_id): Path<Uuid>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .unsubscribe_channel(&actor, published_channel_id)
            .await
        {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn update_subscription_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path(published_channel_id): Path<Uuid>,
        Json(input): Json<UpdateSubscriptionInput>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .update_subscription(&actor, published_channel_id, input)
            .await
        {
            Ok(sub) => (StatusCode::OK, Json(sub)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn read_subscribed_feed_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
        Path(published_channel_id): Path<Uuid>,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        match state
            .service
            .read_subscribed_feed(&actor, published_channel_id)
            .await
        {
            Ok(feed) => (StatusCode::OK, Json(feed)).into_response(),
            Err(err) => error_to_response(err),
        }
    }

    async fn list_subscriptions_handler<S, A>(
        State(state): State<ManagementState<S, A>>,
        headers: HeaderMap,
    ) -> Response
    where
        S: PublicProfileStore,
        A: PublicProfileAuthResolver,
    {
        let actor = match state.auth.resolve_actor(&headers).await {
            Ok(actor) => actor,
            Err(err) => return error_to_response(err),
        };
        match state.service.list_active_subscribed_feeds(&actor).await {
            Ok(feeds) => (StatusCode::OK, Json(feeds)).into_response(),
            Err(err) => error_to_response(err),
        }
    }
}

#[cfg(feature = "inbound")]
pub use http::{
    PUBLIC_PROFILE_CACHE_CONTROL, PublicProfileAuthResolver, full_public_profiles_router,
    public_profiles_management_router, public_profiles_router,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[tokio::test]
    async fn t10_public_profile_allowlist_hides_private_fields_and_returns_identical_404_when_hidden_or_missing()
     {
        let store = Arc::new(InMemoryPublicProfileStore::new());
        let service = Arc::new(PublicProfileService::new(Arc::clone(&store)));

        let alice_id = Uuid::now_v7();
        let stranger_id = Uuid::now_v7();
        let alice_owner = ProfileOwner::account(alice_id);
        let alice_actor = ProfileActor::account(alice_id);
        let stranger_actor = ProfileActor::account(stranger_id);

        store.bind_active_handle("alice", alice_owner).unwrap();

        // Hidden by default: missing handle and private handle behave identically.
        let missing_err = service
            .get_public_profile("nonexistent_user")
            .await
            .unwrap_err();
        let private_err = service.get_public_profile("alice").await.unwrap_err();
        assert_eq!(missing_err, PublicProfileError::NotFound);
        assert_eq!(private_err, PublicProfileError::NotFound);

        // Stranger cannot modify Alice's profile.
        let forbidden = service
            .update_public_profile(
                &stranger_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    visibility: Some(ProfileVisibility::Public),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert_eq!(forbidden, PublicProfileError::Forbidden);

        // Publish Alice's profile.
        let saved = service
            .update_public_profile(
                &alice_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    visibility: Some(ProfileVisibility::Public),
                    display_name: Some("Alice".to_owned()),
                    bio: Some("Systems engineer".to_owned()),
                    avatar_url: Some("https://cdn.rox.one/avatars/alice.png".to_owned()),
                    links: Some(vec![PublicProfileLink {
                        label: "Site".to_owned(),
                        url: "https://alice.example.com".to_owned(),
                    }]),
                    show_rox_email: Some(true),
                    allow_indexing: Some(false),
                    dm_policy: Some(DmPolicy::Requests),
                },
            )
            .await
            .unwrap();
        assert_eq!(saved.version, 1);

        // Optimistic lock rejects stale expected_version.
        let conflict = service
            .update_public_profile(
                &alice_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    bio: Some("stale write".to_owned()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert_eq!(
            conflict,
            PublicProfileError::VersionConflict {
                expected: 0,
                actual: 1
            }
        );

        // Publish a channel under Alice's profile.
        let internal_channel_id = Uuid::now_v7();
        let pub_outcome = service
            .publish_channel(
                &alice_actor,
                alice_owner,
                PublishChannelInput {
                    channel_id: internal_channel_id,
                    slug: "updates".to_owned(),
                    title: "Updates".to_owned(),
                    description: Some("Public changelog".to_owned()),
                    subscription_policy: ChannelSubscriptionPolicy::Open,
                },
            )
            .await
            .unwrap();
        assert_eq!(pub_outcome.profile_version, 2);

        let version_after_post = service
            .publish_channel_post(
                &alice_actor,
                alice_owner,
                "updates",
                PublishChannelPostInput {
                    id: "post-1".to_owned(),
                    title: Some("Hello".to_owned()),
                    body: "First public update".to_owned(),
                },
            )
            .await
            .unwrap();
        assert_eq!(version_after_post, 3);

        // Verify strict allowlist JSON shape and zero internal/private fields.
        let projection = service.get_public_profile("ALICE").await.unwrap();
        let json = serde_json::to_value(&projection).unwrap();
        let obj = json.as_object().unwrap();

        let keys: BTreeSet<&str> = obj.keys().map(String::as_str).collect();
        let expected_keys: BTreeSet<&str> = [
            "visibility",
            "kind",
            "handle",
            "displayName",
            "bio",
            "avatarUrl",
            "showRoxEmail",
            "roxEmail",
            "links",
            "channels",
            "allowedActions",
            "allowIndexing",
            "version",
        ]
        .into_iter()
        .collect();
        assert_eq!(keys, expected_keys);

        let serialized = serde_json::to_string(&json).unwrap();
        assert!(!serialized.contains(&alice_id.to_string()));
        assert!(!serialized.contains(&internal_channel_id.to_string()));
        assert!(!serialized.contains("macro|"));
        assert!(!serialized.contains("quota"));
        assert!(!serialized.contains("apiKey"));
        assert!(!serialized.contains("members"));
        assert!(!serialized.contains("loginEmail"));
        assert!(!serialized.contains("attachments"));
        assert_eq!(json["kind"], "account");
        assert_eq!(json["handle"], "alice");
        assert_eq!(json["roxEmail"], "alice@rox.one");
        assert_eq!(json["allowIndexing"], false);
        assert_eq!(json["version"], "3");
        assert_eq!(
            json["allowedActions"],
            serde_json::json!(["subscribe", "add_contact", "add_friend", "message"])
        );

        let channel_page = service
            .get_public_channel("alice", "updates")
            .await
            .unwrap();
        assert_eq!(channel_page.channel.slug, "updates");
        assert_eq!(channel_page.channel.posts.len(), 1);

        // Hiding the profile immediately revokes BOTH profile and all its published channels,
        // increments version for cache invalidation, and records ProfileHidden audit event.
        let hidden = service
            .update_public_profile(
                &alice_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 3,
                    visibility: Some(ProfileVisibility::Private),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(hidden.version, 4);

        assert_eq!(
            service.get_public_profile("alice").await.unwrap_err(),
            PublicProfileError::NotFound
        );
        assert_eq!(
            service
                .get_public_channel("alice", "updates")
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );

        let audit_actions: Vec<ProfileAuditAction> = store
            .audit_events()
            .into_iter()
            .map(|event| event.action)
            .collect();
        assert!(audit_actions.contains(&ProfileAuditAction::ProfilePublished));
        assert!(audit_actions.contains(&ProfileAuditAction::ChannelPublished));
        assert!(audit_actions.contains(&ProfileAuditAction::ProfileHidden));

        #[cfg(feature = "inbound")]
        {
            use axum::body::Body;
            use axum::http::{Request, StatusCode};
            use http_body_util::BodyExt as _;
            use tower::ServiceExt as _;

            let router = public_profiles_router(Arc::clone(&service));

            let hidden_resp = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/public/profiles/alice")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let missing_resp = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/public/profiles/does_not_exist")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(hidden_resp.status(), StatusCode::NOT_FOUND);
            assert_eq!(missing_resp.status(), StatusCode::NOT_FOUND);
            assert_eq!(
                hidden_resp.headers().get("cache-control"),
                missing_resp.headers().get("cache-control")
            );
            assert_eq!(
                hidden_resp.headers().get("x-robots-tag"),
                missing_resp.headers().get("x-robots-tag")
            );
            let hidden_body = hidden_resp.into_body().collect().await.unwrap().to_bytes();
            let missing_body = missing_resp.into_body().collect().await.unwrap().to_bytes();
            assert_eq!(hidden_body, missing_body);
        }
    }

    #[tokio::test]
    async fn t10_rejects_unsafe_links_and_private_avatar_urls_and_controls_rox_email_and_noindex() {
        let store = Arc::new(InMemoryPublicProfileStore::new());
        let service = Arc::new(PublicProfileService::new(Arc::clone(&store)));

        let alice_id = Uuid::now_v7();
        let alice_owner = ProfileOwner::account(alice_id);
        let alice_actor = ProfileActor::account(alice_id);
        store.bind_active_handle("alice", alice_owner).unwrap();

        let unsafe_links = [
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "http://example.com",
            "https://localhost/admin",
            "https://127.0.0.1/secret",
            "https://169.254.169.254/latest/meta-data/",
            "https://10.0.0.5/internal",
            "https://[::1]/loopback",
            "https://user:pass@example.com/",
            "https://minio/bucket/key",
            "https://service.internal/metrics",
            "https://drive.google.com/file/d/secret",
        ];

        for bad_url in unsafe_links {
            let err = service
                .update_public_profile(
                    &alice_actor,
                    alice_owner,
                    UpdatePublicProfileInput {
                        expected_version: 0,
                        visibility: Some(ProfileVisibility::Public),
                        links: Some(vec![PublicProfileLink {
                            label: "Bad".to_owned(),
                            url: bad_url.to_owned(),
                        }]),
                        ..Default::default()
                    },
                )
                .await
                .unwrap_err();
            assert!(
                matches!(err, PublicProfileError::InvalidInput(_)),
                "expected InvalidInput for link {bad_url}, got {err:?}"
            );
        }

        let unsafe_avatars = [
            "javascript:alert(1)",
            "data:image/png;base64,AAAA",
            "http://cdn.rox.one/avatars/alice.png",
            "https://cdn.rox.one/dss/files/private.png",
            "https://cdn.rox.one/%64ss/files/private.png",
            "https://cdn.rox.one/private/avatar.png",
            "https://cdn.rox.one/api/files/123",
            "https://cdn.rox.one/avatars/alice.png?X-Amz-Signature=deadbeef",
            "https://cdn.rox.one/avatars/alice.png?token=secret",
            "https://192.168.1.10/avatar.png",
            "https://drive.google.com/uc?id=123",
        ];

        for bad_avatar in unsafe_avatars {
            let err = service
                .update_public_profile(
                    &alice_actor,
                    alice_owner,
                    UpdatePublicProfileInput {
                        expected_version: 0,
                        visibility: Some(ProfileVisibility::Public),
                        avatar_url: Some(bad_avatar.to_owned()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap_err();
            assert!(
                matches!(err, PublicProfileError::InvalidInput(_)),
                "expected InvalidInput for avatar {bad_avatar}, got {err:?}"
            );
        }

        // Valid https URLs succeed, roxEmail defaults to omitted, allowIndexing defaults to false.
        let v1 = service
            .update_public_profile(
                &alice_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    visibility: Some(ProfileVisibility::Public),
                    display_name: Some("Alice".to_owned()),
                    avatar_url: Some("https://cdn.rox.one/avatars/alice.png".to_owned()),
                    links: Some(vec![PublicProfileLink {
                        label: "Blog".to_owned(),
                        url: "https://example.com/blog".to_owned(),
                    }]),
                    show_rox_email: Some(false),
                    allow_indexing: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(v1.version, 1);

        let proj_hidden_email = service.get_public_profile("alice").await.unwrap();
        assert_eq!(proj_hidden_email.rox_email, None);
        assert!(!proj_hidden_email.show_rox_email);
        assert!(!proj_hidden_email.allow_indexing);

        #[cfg(feature = "inbound")]
        {
            use axum::body::Body;
            use axum::http::{Request, StatusCode};
            use tower::ServiceExt as _;

            let router = public_profiles_router(Arc::clone(&service));
            let resp = router
                .oneshot(
                    Request::builder()
                        .uri("/public/profiles/alice")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(
                resp.headers().get("cache-control").unwrap(),
                PUBLIC_PROFILE_CACHE_CONTROL
            );
            assert_eq!(
                resp.headers().get("x-robots-tag").unwrap(),
                "noindex, nofollow"
            );
        }

        // Opting into rox_email and indexing projects them cleanly.
        service
            .update_public_profile(
                &alice_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 1,
                    show_rox_email: Some(true),
                    allow_indexing: Some(true),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let proj_opted_in = service.get_public_profile("alice").await.unwrap();
        assert_eq!(proj_opted_in.rox_email.as_deref(), Some("alice@rox.one"));
        assert!(proj_opted_in.show_rox_email);
        assert!(proj_opted_in.allow_indexing);

        // Team profiles never emit roxEmail even if requested, and expose team actions.
        let team_id = Uuid::now_v7();
        let team_owner = ProfileOwner::team(team_id);
        let team_admin = ProfileActor::with_admin_teams(alice_id, vec![team_id]);
        store.bind_active_handle("acme", team_owner).unwrap();

        service
            .update_public_profile(
                &team_admin,
                team_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    visibility: Some(ProfileVisibility::Public),
                    display_name: Some("Acme".to_owned()),
                    show_rox_email: Some(true),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        let team_proj = service.get_public_profile("acme").await.unwrap();
        assert_eq!(team_proj.kind, ProfileOwnerKind::Team);
        assert_eq!(team_proj.rox_email, None);
        assert!(!team_proj.show_rox_email);
        assert_eq!(
            team_proj.allowed_actions,
            vec![
                AllowedProfileAction::Subscribe,
                AllowedProfileAction::ApplyTeam
            ]
        );
    }

    #[tokio::test]
    async fn t11_subscription_reads_only_published_feed_never_internal_history_or_write_access_and_rechecks_on_unpublish()
     {
        let store = Arc::new(InMemoryPublicProfileStore::new());
        let service = Arc::new(PublicProfileService::new(Arc::clone(&store)));

        let owner_id = Uuid::now_v7();
        let team_id = Uuid::now_v7();
        let subscriber_id = Uuid::now_v7();
        let bystander_id = Uuid::now_v7();

        let team_owner = ProfileOwner::team(team_id);
        let team_admin = ProfileActor::with_admin_teams(owner_id, vec![team_id]);
        let subscriber = ProfileActor::account(subscriber_id);
        let bystander = ProfileActor::account(bystander_id);

        store.bind_active_handle("roxteam", team_owner).unwrap();

        service
            .update_public_profile(
                &team_admin,
                team_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    visibility: Some(ProfileVisibility::Public),
                    display_name: Some("Rox Team".to_owned()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        // Simulate an internal team channel with private history/attachments that must NEVER leak.
        let internal_channel_id = Uuid::now_v7();
        let internal_secret_history = [
            "INTERNAL-SECRET-MESSAGE-DO-NOT-LEAK",
            "private-attachment://dss/secret.pdf",
            "private-doc-quote://confidential-roadmap",
        ];

        // Even before explicit publication in `published_channels`, channel is unreachable publicly.
        assert_eq!(
            service
                .get_public_channel("roxteam", "releases")
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );

        let published = service
            .publish_channel(
                &team_admin,
                team_owner,
                PublishChannelInput {
                    channel_id: internal_channel_id,
                    slug: "releases".to_owned(),
                    title: "Release Notes".to_owned(),
                    description: Some("Public announcements".to_owned()),
                    subscription_policy: ChannelSubscriptionPolicy::Open,
                },
            )
            .await
            .unwrap();

        // Explicitly publish one public entry (separate from internal history).
        service
            .publish_channel_post(
                &team_admin,
                team_owner,
                "releases",
                PublishChannelPostInput {
                    id: "rel-1".to_owned(),
                    title: Some("v1.0".to_owned()),
                    body: "Public release note".to_owned(),
                },
            )
            .await
            .unwrap();

        // Closed channel rejects subscriptions.
        service
            .publish_channel(
                &team_admin,
                team_owner,
                PublishChannelInput {
                    channel_id: Uuid::now_v7(),
                    slug: "closed-feed".to_owned(),
                    title: "Closed Feed".to_owned(),
                    description: None,
                    subscription_policy: ChannelSubscriptionPolicy::Closed,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            service
                .subscribe_channel(&subscriber, "roxteam", "closed-feed")
                .await
                .unwrap_err(),
            PublicProfileError::SubscriptionsClosed
        );

        // Subscriber subscribes to the open published channel.
        let sub = service
            .subscribe_channel(&subscriber, "roxteam", "releases")
            .await
            .unwrap();
        assert_eq!(sub.account_id, subscriber_id);
        assert_eq!(sub.published_channel_id, published.channel.id);
        assert!(sub.notifications_enabled);

        // Subscriber can update their own subscription preferences/read cursor; bystander cannot.
        let read_cursor = Utc::now();
        let updated_sub = service
            .update_subscription(
                &subscriber,
                published.channel.id,
                UpdateSubscriptionInput {
                    notifications_enabled: Some(false),
                    read_cursor: Some(read_cursor),
                },
            )
            .await
            .unwrap();
        assert!(!updated_sub.notifications_enabled);
        assert_eq!(updated_sub.read_cursor, Some(read_cursor));
        assert_eq!(
            service
                .update_subscription(
                    &bystander,
                    published.channel.id,
                    UpdateSubscriptionInput {
                        notifications_enabled: Some(true),
                        read_cursor: None,
                    },
                )
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );

        // Both guest and subscriber see ONLY explicitly published posts and NEVER internal history.
        let guest_page = service
            .get_public_channel("roxteam", "releases")
            .await
            .unwrap();
        let sub_feed = service
            .read_subscribed_feed(&subscriber, published.channel.id)
            .await
            .unwrap();

        assert_eq!(guest_page.channel.posts.len(), 1);
        assert_eq!(sub_feed.channel.posts, guest_page.channel.posts);
        let feed_json = serde_json::to_string(&sub_feed).unwrap();
        for secret in internal_secret_history {
            assert!(!feed_json.contains(secret));
        }

        // Subscription grants strictly read-only published feed capabilities: no write/team/doc access.
        assert!(sub_feed.access.can_read_published_feed);
        assert!(!sub_feed.access.can_write_channel);
        assert!(!sub_feed.access.can_read_internal_history);
        assert!(!sub_feed.access.can_read_team_members);
        assert!(!sub_feed.access.can_access_private_documents);

        // Subscriber cannot write/publish to the channel or modify the team profile.
        assert_eq!(
            service
                .publish_channel_post(
                    &subscriber,
                    team_owner,
                    "releases",
                    PublishChannelPostInput {
                        id: "injected".to_owned(),
                        title: None,
                        body: "unauthorized post".to_owned(),
                    },
                )
                .await
                .unwrap_err(),
            PublicProfileError::Forbidden
        );
        assert_eq!(
            service
                .update_public_profile(
                    &subscriber,
                    team_owner,
                    UpdatePublicProfileInput {
                        expected_version: 1,
                        bio: Some("hijack".to_owned()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap_err(),
            PublicProfileError::Forbidden
        );

        // Unpublishing immediately sets unpublished_at, bumps version, and revokes access for
        // BOTH anonymous guests AND existing subscribers.
        let version_before_unpublish = store
            .get_profile_by_owner(team_owner)
            .await
            .unwrap()
            .unwrap()
            .version;
        let unpub = service
            .unpublish_channel(&team_admin, team_owner, "releases")
            .await
            .unwrap();
        assert!(unpub.channel.unpublished_at.is_some());
        assert_eq!(unpub.profile_version, version_before_unpublish + 1);

        assert_eq!(
            service
                .get_public_channel("roxteam", "releases")
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );
        assert_eq!(
            service
                .read_subscribed_feed(&subscriber, published.channel.id)
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );
        assert!(
            service
                .list_active_subscribed_feeds(&subscriber)
                .await
                .unwrap()
                .is_empty()
        );

        // Re-publishing restores subscriber access, then hiding the profile IMMEDIATELY revokes
        // subscriber access again on re-check.
        let republished = service
            .publish_channel(
                &team_admin,
                team_owner,
                PublishChannelInput {
                    channel_id: internal_channel_id,
                    slug: "releases".to_owned(),
                    title: "Release Notes".to_owned(),
                    description: Some("Public announcements".to_owned()),
                    subscription_policy: ChannelSubscriptionPolicy::Open,
                },
            )
            .await
            .unwrap();
        assert_eq!(republished.channel.id, published.channel.id);
        assert!(
            service
                .read_subscribed_feed(&subscriber, published.channel.id)
                .await
                .is_ok()
        );

        service
            .update_public_profile(
                &team_admin,
                team_owner,
                UpdatePublicProfileInput {
                    expected_version: republished.profile_version,
                    visibility: Some(ProfileVisibility::Private),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        assert_eq!(
            service
                .get_public_channel("roxteam", "releases")
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );
        assert_eq!(
            service
                .read_subscribed_feed(&subscriber, published.channel.id)
                .await
                .unwrap_err(),
            PublicProfileError::NotFound
        );
    }

    #[tokio::test]
    async fn t11_blocked_user_cannot_subscribe_via_public_profiles() {
        let store = Arc::new(InMemoryPublicProfileStore::new());
        let service = Arc::new(PublicProfileService::new(Arc::clone(&store)));

        let alice_id = Uuid::now_v7();
        let bob_id = Uuid::now_v7();
        let carol_id = Uuid::now_v7();
        let dave_id = Uuid::now_v7();

        let alice_owner = ProfileOwner::account(alice_id);
        let alice_actor = ProfileActor::account(alice_id);
        let bob_actor = ProfileActor::account(bob_id);
        let carol_actor = ProfileActor::account(carol_id);
        let dave_actor = ProfileActor::account(dave_id);

        store.bind_active_handle("alice", alice_owner).unwrap();
        service
            .update_public_profile(
                &alice_actor,
                alice_owner,
                UpdatePublicProfileInput {
                    expected_version: 0,
                    visibility: Some(ProfileVisibility::Public),
                    display_name: Some("Alice".to_owned()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        let published = service
            .publish_channel(
                &alice_actor,
                alice_owner,
                PublishChannelInput {
                    channel_id: Uuid::now_v7(),
                    slug: "notes".to_owned(),
                    title: "Alice Notes".to_owned(),
                    description: None,
                    subscription_policy: ChannelSubscriptionPolicy::Open,
                },
            )
            .await
            .unwrap();

        // Owner blocks subscriber (Alice blocks Bob) -> Forbidden.
        store.block_account_pair(alice_id, bob_id);
        assert_eq!(
            service
                .subscribe_channel(&bob_actor, "alice", "notes")
                .await
                .unwrap_err(),
            PublicProfileError::Forbidden
        );
        assert!(
            store
                .get_subscription(bob_id, published.channel.id)
                .await
                .unwrap()
                .is_none()
        );

        // Subscriber blocks owner (Carol blocks Alice) -> Forbidden either way.
        store.block_account_pair(carol_id, alice_id);
        assert_eq!(
            service
                .subscribe_channel(&carol_actor, "alice", "notes")
                .await
                .unwrap_err(),
            PublicProfileError::Forbidden
        );
        assert!(
            store
                .get_subscription(carol_id, published.channel.id)
                .await
                .unwrap()
                .is_none()
        );

        // Non-blocked account (Dave) can still subscribe normally.
        let sub = service
            .subscribe_channel(&dave_actor, "alice", "notes")
            .await
            .expect("unblocked account can subscribe");
        assert_eq!(sub.account_id, dave_id);
        assert_eq!(sub.published_channel_id, published.channel.id);
    }

    #[cfg(feature = "inbound")]
    #[tokio::test]
    async fn public_profiles_http_router_enforces_contract_and_auth() {
        use axum::body::Body;
        use axum::http::{HeaderMap, Request, StatusCode};
        use http_body_util::BodyExt as _;
        use tower::ServiceExt as _;

        struct TestAuthResolver {
            tokens: HashMap<String, ProfileActor>,
        }

        impl PublicProfileAuthResolver for TestAuthResolver {
            fn resolve_actor<'a>(
                &'a self,
                headers: &'a HeaderMap,
            ) -> StoreFuture<'a, ProfileActor> {
                Box::pin(async move {
                    let token = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.strip_prefix("Bearer "));
                    token
                        .and_then(|t| self.tokens.get(t).cloned())
                        .ok_or(PublicProfileError::Unauthorized)
                })
            }
        }

        let store = Arc::new(InMemoryPublicProfileStore::new());
        let service = Arc::new(PublicProfileService::new(Arc::clone(&store)));
        let alice_id = Uuid::now_v7();
        let bob_id = Uuid::now_v7();
        let alice_owner = ProfileOwner::account(alice_id);
        store.bind_active_handle("alice", alice_owner).unwrap();

        let mut tokens = HashMap::new();
        tokens.insert("alice-token".to_owned(), ProfileActor::account(alice_id));
        tokens.insert("bob-token".to_owned(), ProfileActor::account(bob_id));
        let auth = Arc::new(TestAuthResolver { tokens });
        let router = full_public_profiles_router(Arc::clone(&service), auth);

        // Unauthenticated PATCH fails closed with 401.
        let unauth_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/account/profile")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"expectedVersion":0,"visibility":"public"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

        // Alice publishes her profile via PATCH /account/profile.
        let patch_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/account/profile")
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"expectedVersion":0,"visibility":"public","displayName":"Alice","showRoxEmail":true,"allowIndexing":false}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_resp.status(), StatusCode::OK);

        // Alice publishes a channel.
        let pub_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/account/channels/publish")
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"channelId":"{}","slug":"news","title":"News","subscriptionPolicy":"open"}}"#,
                        Uuid::now_v7()
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);

        // GET /public/profiles/alice/channels/news returns { profile, channel } + headers.
        let ch_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/public/profiles/alice/channels/news")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ch_resp.status(), StatusCode::OK);
        assert_eq!(
            ch_resp.headers().get("cache-control").unwrap(),
            PUBLIC_PROFILE_CACHE_CONTROL
        );
        assert_eq!(
            ch_resp.headers().get("x-robots-tag").unwrap(),
            "noindex, nofollow"
        );
        let ch_bytes = ch_resp.into_body().collect().await.unwrap().to_bytes();
        let ch_json: serde_json::Value = serde_json::from_slice(&ch_bytes).unwrap();
        assert_eq!(ch_json["profile"]["handle"], "alice");
        assert_eq!(ch_json["profile"]["roxEmail"], "alice@rox.one");
        assert_eq!(ch_json["channel"]["slug"], "news");
        assert_eq!(ch_json["channel"]["published"], true);

        // Bob subscribes via POST /public/profiles/alice/channels/news/subscribe.
        let sub_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/public/profiles/alice/channels/news/subscribe")
                    .header("authorization", "Bearer bob-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sub_resp.status(), StatusCode::OK);
        let sub_bytes = sub_resp.into_body().collect().await.unwrap().to_bytes();
        let sub_json: serde_json::Value = serde_json::from_slice(&sub_bytes).unwrap();
        let published_channel_id = sub_json["publishedChannelId"].as_str().unwrap();

        // Bob reads feed while published -> 200 OK.
        let feed_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/channel-subscriptions/{published_channel_id}/feed"
                    ))
                    .header("authorization", "Bearer bob-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(feed_resp.status(), StatusCode::OK);

        // Alice unpublishes -> Bob's feed and anonymous channel route immediately return 404.
        let unpub_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/account/channels/news/unpublish")
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unpub_resp.status(), StatusCode::OK);

        let feed_after = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/channel-subscriptions/{published_channel_id}/feed"
                    ))
                    .header("authorization", "Bearer bob-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(feed_after.status(), StatusCode::NOT_FOUND);

        let public_after = router
            .oneshot(
                Request::builder()
                    .uri("/public/profiles/alice/channels/news")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(public_after.status(), StatusCode::NOT_FOUND);
    }
}
