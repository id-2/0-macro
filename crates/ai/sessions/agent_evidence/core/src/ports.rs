//! What the evidence service needs from outside.

use agent_session_core::model::AgentSessionId;
use rox_uuid::Uuid;

use crate::chain::{Event, Head};
use crate::facts::{Actions, Changes, Checks, FactKind, Setup};

/// Reads the current facts of a session.
pub trait SessionFacts: Send + Sync + 'static {
    /// Who runs it; `None` when the session is gone.
    fn setup(
        &self,
        session: AgentSessionId,
    ) -> impl Future<Output = Result<Option<Setup>, rootcause::Report>> + Send;

    /// Its latest captured result.
    fn changes(
        &self,
        session: AgentSessionId,
    ) -> impl Future<Output = Result<Option<Changes>, rootcause::Report>> + Send;

    /// The id of its latest result. `None` when that is not known: the last
    /// capture is still running or did not end with a result.
    fn latest_result(
        &self,
        session: AgentSessionId,
    ) -> impl Future<Output = Result<Option<Uuid>, rootcause::Report>> + Send;

    /// What its agent did in the workspace; `None` when nothing.
    fn actions(
        &self,
        session: AgentSessionId,
    ) -> impl Future<Output = Result<Option<Actions>, rootcause::Report>> + Send;

    /// The checks known for `head_sha` in `repository`; `None` when the
    /// session's pull request is in another one.
    fn checks(
        &self,
        session: AgentSessionId,
        repository: &str,
        head_sha: &str,
    ) -> impl Future<Output = Result<Option<Checks>, rootcause::Report>> + Send;
}

/// The end of a log, as far as adding one fact needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tail {
    /// Where the log ends.
    pub head: Head,
    /// The last payload of the kind asked about.
    pub latest: Option<String>,
}

/// The append-only log.
pub trait EvidenceLog: Send + Sync + 'static {
    /// The head, and the last payload of `kind`.
    fn tail(
        &self,
        session: AgentSessionId,
        kind: FactKind,
    ) -> impl Future<Output = Result<Tail, rootcause::Report>> + Send;

    /// Append `event` and move the head to it. `false`, with nothing written,
    /// when the log no longer ends right before it.
    fn append(
        &self,
        session: AgentSessionId,
        event: &Event,
    ) -> impl Future<Output = Result<bool, rootcause::Report>> + Send;

    /// The first `limit` events after position `after`, in order, and the head
    /// at that same moment.
    fn read(
        &self,
        session: AgentSessionId,
        after: i64,
        limit: usize,
    ) -> impl Future<Output = Result<(Head, Vec<Event>), rootcause::Report>> + Send;
}
