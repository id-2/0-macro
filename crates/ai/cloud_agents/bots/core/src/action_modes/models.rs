//! What the owner chose for a bot, what the bot asked, and what it did.

use ai_toolset::action_policy::{Action, ActionDetails, ActionMode, ActionType};
use bot_id::BotId;
use chrono::{DateTime, TimeDelta, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// How long the owner may approve what a bot asked. Later it does nothing.
pub const REQUEST_LIFETIME: TimeDelta = TimeDelta::hours(24);

/// Who changes a bot's permissions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    /// The account.
    pub user: RoxUserIdStr<'static>,
    /// Whether a program acts with the account, rather than its person.
    pub is_program: bool,
}

/// The mode of one type of action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActionModeSetting {
    /// The type of action.
    pub action_type: ActionType,
    /// What the bot does about it.
    pub mode: ActionMode,
}

/// The owner's standing permission, as they see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActionGrant {
    /// Its id.
    pub id: Uuid,
    /// The type of action it covers.
    pub action_type: ActionType,
    /// The one automation it is for; absent when it is the bot's own.
    pub automation_id: Option<Uuid>,
    /// Who may be reached besides the owner's own addresses.
    pub recipients: Vec<String>,
    /// When the owner gave it.
    pub granted_at: DateTime<Utc>,
}

/// One type of action an automation's card shows, and whom it reaches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationAction {
    /// The type of action.
    pub action_type: ActionType,
    /// Who the card names, normalized or not.
    pub recipients: Vec<String>,
}

/// Where something a bot asked stands.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    ToSchema,
    strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum RequestStatus {
    /// Waiting for the owner.
    Pending,
    /// Approved, and not done yet.
    Approved,
    /// Declined.
    Denied,
    /// Not answered, or not done, in time.
    Expired,
    /// Withdrawn, as when the bot is paused.
    Cancelled,
    /// Approved and done. An approval is good for one time.
    Executed,
}

impl RequestStatus {
    /// The status as it is stored.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

/// Something a bot asked its owner to approve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActionRequest {
    /// Its id.
    pub id: Uuid,
    /// The bot.
    #[schema(value_type = Uuid)]
    pub bot_id: BotId,
    /// The session it asked in.
    pub session_id: Uuid,
    /// The type of action; absent for one the policy doesn't know.
    pub action_type: Option<ActionType>,
    /// The tool, or the method and path of the request.
    pub operation: String,
    /// One line saying what it does, in the owner's language when it asked.
    pub summary: String,
    /// What else to say of it, for a client that words it itself.
    pub details: ActionDetails,
    /// Whom it reaches, where the call says so.
    pub recipients: Vec<String>,
    /// Exactly what would be done.
    #[schema(value_type = Object)]
    pub content: serde_json::Value,
    /// Where it stands.
    pub status: RequestStatus,
    /// When it was asked.
    pub created_at: DateTime<Utc>,
    /// When it stops being answerable.
    pub expires_at: DateTime<Utc>,
}

/// A request about to be stored.
#[derive(Clone, Debug)]
pub struct NewActionRequest {
    /// Its id.
    pub id: Uuid,
    /// The bot.
    pub bot_id: BotId,
    /// The owner who may answer it.
    pub owner: RoxUserIdStr<'static>,
    /// The session it asked in.
    pub session_id: Uuid,
    /// What it asked to do.
    pub action: Action,
    /// One line saying what it does, in the owner's language.
    pub summary: String,
    /// The hash of [`Self::action`]'s operation and content.
    pub digest: String,
    /// Whether a program asked: its request was answered at once, so nobody
    /// is waiting for the owner yet.
    pub from_program: bool,
    /// When it was asked.
    pub created_at: DateTime<Utc>,
    /// When it stops being answerable.
    pub expires_at: DateTime<Utc>,
}

/// Whether an external action happened.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    ToSchema,
    strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ActionOutcome {
    /// It was let through.
    Executed,
    /// A trial run only drafted it.
    Draft,
}

impl ActionOutcome {
    /// The outcome as it is stored.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

/// One external action, for the owner's record of what the bot did. It is
/// written before the action, so it may name one that then failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExternalAction {
    /// Its id.
    pub id: Uuid,
    /// The bot.
    #[schema(value_type = Uuid)]
    pub bot_id: BotId,
    /// The session it acted in; a routine run's id is its session's.
    pub session_id: Uuid,
    /// The type of action; absent for one the policy doesn't know.
    pub action_type: Option<ActionType>,
    /// One line saying what it does, in the owner's language back then.
    pub summary: String,
    /// What else to say of it, for a client that words it itself.
    pub details: ActionDetails,
    /// Whom it reaches, where the call says so.
    pub recipients: Vec<String>,
    /// Whether it happened.
    pub outcome: ActionOutcome,
    /// The grant that allowed it.
    pub grant_id: Option<Uuid>,
    /// The owner's approval that allowed it.
    pub request_id: Option<Uuid>,
    /// Exactly what a draft would have done; absent for an action that
    /// happened, and for a draft too large to keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Object, nullable = false)]
    pub content: Option<serde_json::Value>,
    /// When.
    pub created_at: DateTime<Utc>,
}

/// The personal bot behind a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionBot {
    /// The bot.
    pub bot_id: BotId,
    /// Its owner.
    pub owner: RoxUserIdStr<'static>,
    /// Whether the owner themselves started the turn in progress.
    pub asked_by_owner: bool,
    /// Whether the bot was deleted while the session went on.
    pub deleted: bool,
}

/// What the owner chose that bears on one type of action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredPolicy {
    /// Their mode, when they chose one.
    pub mode: Option<ActionMode>,
    /// Their own addresses, normalized.
    pub owner_addresses: Vec<String>,
    /// The live grants they gave the bot for the type.
    pub grants: Vec<ai_toolset::action_policy::Grant>,
}
