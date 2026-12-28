//! Domain models for the support desk.

use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::Serialize;
use std::collections::HashSet;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// The handle every team starts with. It names no team in particular, so a
/// team that kept it is called by its name instead.
const UNSET_TEAM_HANDLE: &str = "MACRO";

/// `comms_channels.name` holds 255 characters.
const MAX_CHANNEL_NAME_CHARS: usize = 255;

/// Name members see on support's messages.
pub const SUPPORT_NAME: &str = "Служба поддержки Rox";

/// Who support is and who answers for it.
#[derive(Debug, Clone)]
pub struct SupportSettings {
    /// The shared account members talk to.
    pub support_user: RoxUserIdStr<'static>,
    /// The people who read and answer as the support user.
    pub operators: HashSet<RoxUserIdStr<'static>>,
}

impl SupportSettings {
    /// Parse a support account and a comma-separated operator list, both given
    /// as email addresses.
    pub fn parse(support_email: &str, operator_emails: &str) -> anyhow::Result<Self> {
        let parse = |email: &str| {
            RoxUserIdStr::try_from_email(email.trim())
                .map_err(|_| anyhow::anyhow!("support settings hold an invalid email address"))
        };
        Ok(Self {
            support_user: parse(support_email)?,
            operators: operator_emails
                .split(',')
                .filter(|email| !email.trim().is_empty())
                .map(parse)
                .collect::<Result<_, _>>()?,
        })
    }
}

/// Whose support channel it is, by an id that never changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupportOwner {
    /// A workspace: all its members share the channel.
    Team(Uuid),
    /// Someone who belongs to no workspace, by user id.
    Person(String),
}

/// The workspace or person a support channel belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportClient {
    /// Stable identity.
    pub owner: SupportOwner,
    /// Workspace or person name.
    pub name: String,
    /// Stored handle.
    pub slug: String,
}

impl SupportClient {
    /// The handle shown: its own one, or the name while a workspace still has
    /// the handle every workspace starts with.
    pub fn handle(&self) -> &str {
        if self.slug == UNSET_TEAM_HANDLE {
            &self.name
        } else {
            &self.slug
        }
    }

    /// Name of the support channel.
    pub fn channel_name(&self) -> String {
        format!("Служба поддержки x {}", self.handle())
            .chars()
            .take(MAX_CHANNEL_NAME_CHARS)
            .collect()
    }
}

/// The latest message of a support channel.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SupportLastMessage {
    /// Author id.
    pub sender_id: String,
    /// Beginning of the message body.
    pub content: String,
    /// When it was posted.
    pub created_at: DateTime<Utc>,
}

/// One support conversation in the operators' list.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SupportChannelSummary {
    /// Channel id.
    pub channel_id: Uuid,
    /// Stable workspace id; absent for a person without a workspace.
    pub team_id: Option<Uuid>,
    /// Workspace name, or the person's.
    pub team_name: String,
    /// Workspace handle, or its name while no handle was chosen; or the
    /// person's handle.
    pub team_handle: String,
    /// People in the channel, without support.
    pub member_count: i64,
    /// Messages from members this operator has not read.
    pub unread_count: i64,
    /// The latest message, absent in a new channel.
    pub last_message: Option<SupportLastMessage>,
}

/// A person in a support channel with their connection state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SupportParticipant {
    /// User id.
    pub user_id: String,
    /// Whether this is the support user.
    pub is_support: bool,
    /// Whether they are connected now; absent when presence is unavailable.
    pub online: Option<bool>,
    /// When they were last connected, if known.
    pub last_online_at: Option<DateTime<Utc>>,
}

/// What the support desk is for the signed-in person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SupportViewer {
    /// Whether they answer as support.
    pub is_operator: bool,
    /// Support's account, present for operators and members of a support channel.
    pub support_user_id: Option<String>,
    /// The support channel of the person's workspace, or their own.
    pub channel_id: Option<Uuid>,
}

/// Failures of support desk operations.
#[derive(Debug, thiserror::Error)]
pub enum SupportError {
    /// No such support channel for this person. Also the answer to people who
    /// may not know that it exists.
    #[error("support channel not found")]
    NotFound,
    /// A dependency failed.
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}
