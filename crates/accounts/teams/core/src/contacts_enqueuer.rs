//! Outbound port for the contacts changes team membership causes.
//!
//! The teams service uses this port to publish explicit connections between a
//! joining user and their teammates, and to tell members whose teammates
//! changed which contacts to re-read, without depending on a particular queue
//! or contacts service implementation.

use rox_user_id::user_id::RoxUserIdStr;
use std::convert::Infallible;

/// Enqueues the contacts changes a team membership change causes.
pub trait ContactsEnqueuer: Clone + Send + Sync + 'static {
    /// Error type returned by enqueue operations.
    type Err: std::fmt::Display + std::fmt::Debug + Send;

    /// Enqueues owned pairs of users that should be connected.
    fn enqueue_contact_connections(
        &self,
        connections: Vec<(RoxUserIdStr<'static>, RoxUserIdStr<'static>)>,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;

    /// Tells each user's clients to re-read `changed`. Teammates are computed
    /// from the roster, so nothing is written. Empty means unknown: the
    /// clients fall back to their periodic scan.
    fn directory_changed(
        &self,
        users: Vec<RoxUserIdStr<'static>>,
        changed: Vec<RoxUserIdStr<'static>>,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;
}

/// No-op contact enqueuer for callers that do not need contact synchronization.
#[derive(Clone, Debug)]
pub struct NoOpContactsEnqueuer;

impl ContactsEnqueuer for NoOpContactsEnqueuer {
    type Err = Infallible;

    async fn enqueue_contact_connections(
        &self,
        _connections: Vec<(RoxUserIdStr<'static>, RoxUserIdStr<'static>)>,
    ) -> Result<(), Self::Err> {
        Ok(())
    }

    async fn directory_changed(
        &self,
        _users: Vec<RoxUserIdStr<'static>>,
        _changed: Vec<RoxUserIdStr<'static>>,
    ) -> Result<(), Self::Err> {
        Ok(())
    }
}
