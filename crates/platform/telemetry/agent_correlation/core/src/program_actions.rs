//! Asking whether a personal bot's program may make a request.
//!
//! The scope a credential signs says which lists a request is held to. A
//! personal bot's ([`crate::SessionScope::PersonalBot`]) instead depends on
//! what its owner chose for the bot, so the service handling the request asks
//! here first.

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

/// A request a personal bot's program sent.
#[derive(Clone, Copy, Debug)]
pub struct ProgramRequest<'a> {
    /// The agent session whose program sent it, from the validated
    /// correlation.
    pub session: Uuid,
    /// The HTTP method.
    pub method: &'a str,
    /// The path as it was sent.
    pub path: &'a str,
    /// The query as it was sent.
    pub query: Option<&'a str>,
    /// The JSON body; for any other body, its type, size and hash.
    pub body: &'a Value,
}

/// What becomes of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramVerdict {
    /// Handle it within the bot's scope: it may not share, or start tools.
    Allow,
    /// What the owner chose for the bot allows this, so handle it as theirs.
    AllowAsOwner,
    /// The owner approved exactly this, so handle it as theirs, and it may
    /// start another agent.
    Approved,
    /// Don't handle it.
    Refuse(ProgramRefusal),
}

/// Why a request was not handled, for the program and the model reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramRefusal {
    /// A stable name for the reason.
    pub code: &'static str,
    /// What the model should know and do.
    pub message: String,
    /// The approval request the owner can answer, when there is one.
    pub request_id: Option<Uuid>,
}

/// Decides what a personal bot's program may do. Object-safe: services hold
/// it erased, next to the correlation lookup.
#[async_trait]
pub trait ProgramActions: Send + Sync {
    /// Decide `request`, and record it when it reaches outside the owner's
    /// workspace. A request that was not recorded must not be handled, so
    /// that is an error.
    async fn review(
        &self,
        request: ProgramRequest<'_>,
    ) -> Result<ProgramVerdict, rootcause::Report>;
}
