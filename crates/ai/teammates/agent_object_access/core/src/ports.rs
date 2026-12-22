//! Storage the service needs.
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::models::{
    AccessRequest, AgentDefault, Answer, Denial, Grant, ObjectKind, ObjectRef,
};

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AccessError {
    /// No such request for this person.
    #[error("not found")]
    NotFound,
    /// An open request already asks for this, or the request is no longer open.
    #[error("conflict")]
    Conflict,
    /// The input breaks a rule; the text says which.
    #[error("invalid: {0}")]
    Invalid(String),
    /// Storage failed; the caller must treat the need as refused.
    #[error("unavailable")]
    Unavailable,
}

/// Graded access storage.
#[async_trait]
pub trait AccessRepository: Send + Sync + 'static {
    /// The person's default for the agent and kind, if they set one.
    async fn default_for(
        &self,
        agent: &RoxUserIdStr<'_>,
        owner: &RoxUserIdStr<'_>,
        kind: ObjectKind,
    ) -> Result<Option<AgentDefault>, AccessError>;

    /// Set or replace the person's default for the agent and kind.
    async fn set_default(&self, default: &AgentDefault) -> Result<(), AccessError>;

    /// The agent's unrevoked grants on the object, expired ones included.
    async fn grants_on(
        &self,
        agent: &RoxUserIdStr<'_>,
        object: &ObjectRef,
    ) -> Result<Vec<Grant>, AccessError>;

    /// Make `grant` (no task) the object's standing level for its agent,
    /// revoking the one before it, at `now`.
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

    /// The person's open, unexpired requests, newest first.
    async fn open_requests_for(
        &self,
        owner: &RoxUserIdStr<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<AccessRequest>, AccessError>;

    /// Answer the person's open request at `now` and, on approval, store
    /// `grant` with it atomically. [`AccessError::NotFound`] when it is not
    /// theirs; [`AccessError::Conflict`] when it is no longer open.
    async fn answer(
        &self,
        owner: &RoxUserIdStr<'_>,
        request: Uuid,
        answer: Answer,
        grant: impl for<'r> FnOnce(&'r AccessRequest) -> Option<Grant> + Send,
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
