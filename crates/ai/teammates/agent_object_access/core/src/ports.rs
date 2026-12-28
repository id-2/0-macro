//! Storage the service needs.
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{AccessRequest, AgentDefault, Answer, Denial, DenyReason, Grant, ObjectRef};

/// What the agent holds on one object.
#[derive(Clone, Debug, Default)]
pub struct Holdings {
    /// The person's default for the object's kind.
    pub default: Option<AgentDefault>,
    /// Unrevoked, unexpired grants, the standing one first.
    pub grants: Vec<Grant>,
}

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AccessError {
    /// No such request for this person.
    #[error("not found")]
    NotFound,
    /// An open request already asks for this, the request is no longer open,
    /// or a concurrent change won.
    #[error("conflict")]
    Conflict,
    /// The input breaks a rule; the text says which.
    #[error("invalid: {0}")]
    Invalid(String),
    /// Nothing the agent holds allows it.
    #[error("refused: {}", .0.as_str())]
    Refused(DenyReason),
    /// The approved part of the document was edited since the agent asked.
    #[error("changed since it was asked for")]
    Changed,
    /// The object or attachment has no text form.
    #[error("no text")]
    NoText,
    /// Storage failed; the caller must treat the need as refused.
    #[error("unavailable")]
    Unavailable,
}

/// Who an agent works for, owned by the agent teammates domain.
#[async_trait]
pub trait AgentOwners: Send + Sync + 'static {
    /// The responsible human of an admitted agent; `None` for anyone else.
    async fn responsible_human(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> Result<Option<RoxUserIdStr<'static>>, AccessError>;
}

/// Graded access storage.
#[async_trait]
pub trait AccessRepository: Send + Sync + 'static {
    /// What the agent holds on the person's object, read in one snapshot:
    /// the person's default for the kind, if set, and the unrevoked grants
    /// that have not expired by the database's clock, the standing one
    /// first, then `task`'s.
    async fn holdings(
        &self,
        agent: &RoxUserIdStr<'_>,
        owner: &RoxUserIdStr<'_>,
        object: &ObjectRef,
        task: Option<Uuid>,
    ) -> Result<Holdings, AccessError>;

    /// Every default the person set, by agent, then kind.
    async fn defaults_of(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<AgentDefault>, AccessError>;

    /// The person's unrevoked, unexpired grants, newest first.
    async fn grants_of(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<Grant>, AccessError>;

    /// Set or replace the person's default for the agent and kind.
    async fn set_default(&self, default: &AgentDefault) -> Result<(), AccessError>;

    /// Make `grant` (no task) the object's standing level for its agent and
    /// person, revoking the one before it, at `now`; [`AccessError::Conflict`]
    /// when a concurrent replacement won. A grant with a task or request,
    /// or one that has expired by the time the old level is locked, is
    /// [`AccessError::Invalid`] and changes nothing.
    async fn set_standing(&self, grant: &Grant, now: DateTime<Utc>) -> Result<(), AccessError>;

    /// Revoke the person's grant; whether it was live.
    async fn revoke(
        &self,
        owner: &RoxUserIdStr<'_>,
        grant: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, AccessError>;

    /// Store a new open request; [`AccessError::Conflict`] when an open,
    /// unexpired one already asks for the same level on the object for the
    /// task.
    async fn open_request(
        &self,
        request: &AccessRequest,
        now: DateTime<Utc>,
    ) -> Result<(), AccessError>;

    /// One of the agent's own requests.
    async fn request_of_agent(
        &self,
        agent: &RoxUserIdStr<'_>,
        request: Uuid,
    ) -> Result<Option<AccessRequest>, AccessError>;

    /// The person's open, unexpired requests, newest first.
    async fn open_requests_for(
        &self,
        owner: &RoxUserIdStr<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<AccessRequest>, AccessError>;

    /// Answer the person's open request and, on approval, store
    /// [`Grant::for_request`] with it atomically; expiry is judged at
    /// `now` or, if later, once the request is locked.
    /// [`AccessError::NotFound`] when it is not theirs;
    /// [`AccessError::Conflict`] when it is no longer open.
    async fn answer(
        &self,
        owner: &RoxUserIdStr<'_>,
        request: Uuid,
        answer: Answer,
        now: DateTime<Utc>,
    ) -> Result<AccessRequest, AccessError>;

    /// Log a refusal.
    async fn record_denial(&self, denial: &Denial) -> Result<(), AccessError>;

    /// The person's logged refusals, newest first.
    async fn denials_for(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<Denial>, AccessError>;
}
