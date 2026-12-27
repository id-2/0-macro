//! Graded agent access to a person's objects, separate from whether the
//! agent may read them, and the selectors that name a fragment.
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(test)]
mod test;

/// Longest object id, in characters.
pub const MAX_OBJECT_ID: usize = 200;
/// Longest attachment id in an email selector, in characters.
pub const MAX_ATTACHMENT_ID: usize = 200;
/// Most characters one document range may select.
pub const MAX_FRAGMENT_CHARS: u32 = 100_000;
/// Longest request reason, in characters.
pub const MAX_REASON: usize = 500;

/// The kinds of object graded access covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentObjectKind)]
pub enum ObjectKind {
    /// One email message.
    EmailMessage,
    /// A document.
    Document,
}

impl ObjectKind {
    /// Stored text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EmailMessage => "email_message",
            Self::Document => "document",
        }
    }

    /// Parse stored text.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "email_message" => Some(Self::EmailMessage),
            "document" => Some(Self::Document),
            _ => None,
        }
    }

    /// The only properties a `ReadMetadata` holder sees. Titles, subjects,
    /// senders and bodies are content and stay out.
    pub fn metadata_fields(self) -> &'static [&'static str] {
        match self {
            Self::EmailMessage => &["id", "type", "date", "labels", "has_attachments"],
            Self::Document => &["id", "type", "updated_at"],
        }
    }
}

/// How far an agent may go with an object, lowest first. Ordering is
/// monotonic: each level includes the ones below it. Sending content to an
/// external model is a separate flag, never a level.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentObjectAccessLevel)]
pub enum AccessLevel {
    /// The agent does not learn the object exists.
    Hidden,
    /// Its id, type and a placeholder title.
    Discover,
    /// Its kind's allow-listed properties ([`ObjectKind::metadata_fields`]).
    ReadMetadata,
    /// Only the selected fragment.
    ReadFragment,
    /// All of its content.
    ReadContent,
    /// Change it.
    Modify,
}

impl AccessLevel {
    /// What an agent had before graded levels existed; an agent with no
    /// default keeps it.
    pub const CURRENT_BEHAVIOUR: Self = Self::ReadContent;

    /// Stored text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Discover => "discover",
            Self::ReadMetadata => "read_metadata",
            Self::ReadFragment => "read_fragment",
            Self::ReadContent => "read_content",
            Self::Modify => "modify",
        }
    }

    /// Parse stored text.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "hidden" => Some(Self::Hidden),
            "discover" => Some(Self::Discover),
            "read_metadata" => Some(Self::ReadMetadata),
            "read_fragment" => Some(Self::ReadFragment),
            "read_content" => Some(Self::ReadContent),
            "modify" => Some(Self::Modify),
            _ => None,
        }
    }
}

/// Which part of an email message a fragment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentObjectEmailPart)]
pub enum EmailPart {
    /// The message body.
    Body,
    /// One attachment, named by `attachment_id`.
    Attachment,
}

/// A character range of a document, `start` inclusive, `end` exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = AgentObjectCharRange)]
pub struct CharRange {
    /// First character.
    pub start: u32,
    /// One past the last character.
    pub end: u32,
}

/// The fragment an agent asks for or was granted.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(untagged, deny_unknown_fields)]
#[schema(as = AgentObjectFragment)]
pub enum FragmentSelector {
    /// `{part: "body"}` or `{part: "attachment", attachment_id}`.
    Email {
        /// Body or one attachment.
        part: EmailPart,
        /// The attachment, exactly when `part` is `attachment`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attachment_id: Option<String>,
    },
    /// `{range: {start, end}}`, in characters.
    Document {
        /// The selected characters.
        range: CharRange,
    },
}

/// Why a selector is unusable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SelectorError {
    /// An email selector for a document, or the reverse.
    #[error("the selector does not fit this kind of object")]
    WrongKind,
    /// An attachment without an id, or a body with one.
    #[error("an attachment selector needs an attachment id and a body selector none")]
    Attachment,
    /// An empty, reversed or oversized range.
    #[error("the range must select between 1 and {MAX_FRAGMENT_CHARS} characters")]
    Range,
}

impl FragmentSelector {
    /// Whether this selector is well formed for `kind`.
    pub fn validate(&self, kind: ObjectKind) -> Result<(), SelectorError> {
        match (self, kind) {
            (
                Self::Email {
                    part,
                    attachment_id,
                },
                ObjectKind::EmailMessage,
            ) => match (part, attachment_id) {
                (EmailPart::Body, None) => Ok(()),
                (EmailPart::Attachment, Some(id))
                    if !id.is_empty() && id.chars().count() <= MAX_ATTACHMENT_ID =>
                {
                    Ok(())
                }
                _ => Err(SelectorError::Attachment),
            },
            (Self::Document { range }, ObjectKind::Document) => {
                if range.start < range.end && range.end - range.start <= MAX_FRAGMENT_CHARS {
                    Ok(())
                } else {
                    Err(SelectorError::Range)
                }
            }
            _ => Err(SelectorError::WrongKind),
        }
    }

    /// Whether a grant of `self` lets the agent read `wanted`: the same email
    /// part, or a document range inside this one.
    pub fn covers(&self, wanted: &Self) -> bool {
        match (self, wanted) {
            (Self::Document { range: granted }, Self::Document { range }) => {
                granted.start <= range.start && range.end <= granted.end
            }
            (Self::Email { .. }, Self::Email { .. }) => self == wanted,
            _ => false,
        }
    }
}

/// One of a person's objects.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ObjectRef {
    /// Its kind.
    pub kind: ObjectKind,
    /// Its id, as its own domain spells it.
    pub id: String,
}

impl ObjectRef {
    /// The object with its id spelled the way it is stored. An agent can
    /// spell a message's UUID in other ways that open the same message; the
    /// levels and grants on it are found by text.
    pub fn canonical(self) -> Self {
        let id = match self.kind {
            ObjectKind::EmailMessage => Uuid::parse_str(&self.id).map(|id| id.to_string()),
            ObjectKind::Document => return self,
        };
        Self {
            id: id.unwrap_or(self.id),
            kind: self.kind,
        }
    }
}

/// A person's standing level for one agent and object kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentDefault {
    /// The agent.
    pub agent: RoxUserIdStr<'static>,
    /// The person whose objects these are.
    pub owner: RoxUserIdStr<'static>,
    /// The kind of object.
    pub kind: ObjectKind,
    /// Never [`AccessLevel::ReadFragment`], which needs a selector.
    pub level: AccessLevel,
    /// Whether content may go to an external model.
    pub external_model: bool,
}

/// A level a person granted an agent on one object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// Grant id, UUIDv7.
    pub id: Uuid,
    /// The agent.
    pub agent: RoxUserIdStr<'static>,
    /// The person who granted it.
    pub owner: RoxUserIdStr<'static>,
    /// The object.
    pub object: ObjectRef,
    /// The level.
    pub level: AccessLevel,
    /// The fragment, exactly when `level` is [`AccessLevel::ReadFragment`].
    pub fragment: Option<FragmentSelector>,
    /// Whether what it lets the agent read may go to an external model.
    pub external_model: bool,
    /// The task it is for. `None`: the object's standing level, which
    /// replaces the kind's default.
    pub task: Option<Uuid>,
    /// The approved request it came from.
    pub request: Option<Uuid>,
    /// When it was granted.
    pub created_at: DateTime<Utc>,
    /// When it stops counting.
    pub expires_at: Option<DateTime<Utc>>,
}

impl Grant {
    /// What approving `request` grants: exactly what was asked, for its task
    /// only.
    pub fn for_request(
        request: &AccessRequest,
        created_at: DateTime<Utc>,
        expires_at: Option<DateTime<Utc>>,
    ) -> Self {
        Self {
            id: Uuid::now_v7(),
            agent: request.agent.clone(),
            owner: request.owner.clone(),
            object: request.object.clone(),
            level: request.level,
            fragment: request.fragment.clone(),
            external_model: request.external_model,
            task: Some(request.task),
            request: Some(request.id),
            created_at,
            expires_at,
        }
    }

    /// Whether it still counts at `now`.
    pub fn is_live(&self, now: DateTime<Utc>) -> bool {
        self.expires_at.is_none_or(|expires| now < expires)
    }
}

/// What the agent is about to do with an object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    /// Learn it exists.
    Discover,
    /// Read its allow-listed properties.
    ReadMetadata,
    /// Read one fragment.
    ReadFragment(FragmentSelector),
    /// Read all of it.
    ReadContent,
    /// Change it.
    Modify,
    /// Send what it read to an external model: one fragment, or `None` for
    /// all of it.
    ExternalModel(Option<FragmentSelector>),
}

impl Need {
    /// Stored text.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Discover => "discover",
            Self::ReadMetadata => "read_metadata",
            Self::ReadFragment(_) => "read_fragment",
            Self::ReadContent => "read_content",
            Self::Modify => "modify",
            Self::ExternalModel(_) => "external_model",
        }
    }
}

/// Why a need was refused. Never carries content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentObjectDenyReason)]
pub enum DenyReason {
    /// Nothing the agent holds reaches the needed level.
    BelowLevel,
    /// A grant would allow it, but for another task.
    OutsideTask,
    /// The agent may read it but not send it to an external model.
    ExternalModel,
}

impl DenyReason {
    /// Stored text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BelowLevel => "below_level",
            Self::OutsideTask => "outside_task",
            Self::ExternalModel => "external_model",
        }
    }

    /// Parse stored text.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "below_level" => Some(Self::BelowLevel),
            "outside_task" => Some(Self::OutsideTask),
            "external_model" => Some(Self::ExternalModel),
            _ => None,
        }
    }
}

/// The answer to one need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Go ahead.
    Allow,
    /// Refused, and why.
    Deny(DenyReason),
}

/// A logged refusal: who, which object, what and why; no content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denial {
    /// Denial id, UUIDv7.
    pub id: Uuid,
    /// The agent.
    pub agent: RoxUserIdStr<'static>,
    /// The person whose object it is.
    pub owner: RoxUserIdStr<'static>,
    /// The object.
    pub object: ObjectRef,
    /// [`Need::as_str`] of what was refused.
    pub need: String,
    /// Why.
    pub reason: DenyReason,
    /// The task the agent was working on.
    pub task: Option<Uuid>,
    /// When.
    pub decided_at: DateTime<Utc>,
}

/// Lifecycle of an access request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = AgentObjectRequestStatus)]
pub enum RequestStatus {
    /// Waiting for the person.
    Open,
    /// Approved: a grant for its task exists.
    Approved,
    /// The person denied it.
    Denied,
    /// Unanswered past its expiry.
    Expired,
}

impl RequestStatus {
    /// Stored text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Approved => "approved",
            Self::Denied => "denied",
            Self::Expired => "expired",
        }
    }

    /// Parse stored text.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "open" => Some(Self::Open),
            "approved" => Some(Self::Approved),
            "denied" => Some(Self::Denied),
            "expired" => Some(Self::Expired),
            _ => None,
        }
    }
}

/// How a person answers an open request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Grant it for the request's task, until `expires_at` if set.
    Approve {
        /// When the grant stops counting.
        expires_at: Option<DateTime<Utc>>,
    },
    /// Refuse it.
    Deny,
}

/// An agent's ask for a level on one object, for one task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessRequest {
    /// Request id, UUIDv7.
    pub id: Uuid,
    /// The asking agent.
    pub agent: RoxUserIdStr<'static>,
    /// The person asked, whose object it is.
    pub owner: RoxUserIdStr<'static>,
    /// The object.
    pub object: ObjectRef,
    /// The level asked for; never [`AccessLevel::Hidden`].
    pub level: AccessLevel,
    /// The fragment, exactly when `level` is [`AccessLevel::ReadFragment`].
    pub fragment: Option<FragmentSelector>,
    /// Whether it also asks to send what it reads to an external model.
    pub external_model: bool,
    /// The task it is for.
    pub task: Uuid,
    /// Why, in the agent's words; untrusted, never logged.
    pub reason: String,
    /// [`crate::contents::digest`] of the document text `fragment` selected
    /// when the agent asked. A range names positions, so an edit could put
    /// other text under one the person approved.
    pub fragment_digest: Option<Vec<u8>>,
    /// Stored status; see [`Self::status_at`].
    pub status: RequestStatus,
    /// When it was answered.
    pub answered_at: Option<DateTime<Utc>>,
    /// When it was made.
    pub created_at: DateTime<Utc>,
    /// When an unanswered request lapses.
    pub expires_at: DateTime<Utc>,
}

impl AccessRequest {
    /// Status as of `now`: an open request past its expiry is expired even
    /// before it is marked.
    pub fn status_at(&self, now: DateTime<Utc>) -> RequestStatus {
        if self.status == RequestStatus::Open && now >= self.expires_at {
            RequestStatus::Expired
        } else {
            self.status
        }
    }
}
