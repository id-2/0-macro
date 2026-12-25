//! Recording evidence and reading it back.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use agent_changes_core::service::AfterCapture;
use agent_fold_core::model::TurnSignal;
use agent_session_core::model::AgentSessionId;
use agent_session_core::ports::SessionTurnObserver;
use agent_session_core::session::StopReason;
use chrono::Utc;
use entity_access_core::models::{
    EditAccessLevel, EntityAccessReceipt, EntityType, RequiredPermission, ViewAccessLevel,
};
use rox_uuid::Uuid;
use tracing::Instrument as _;

use crate::card::Card;
use crate::chain::{Event, verify};
use crate::facts::{Decision, Fact, Review};
use crate::ports::{EvidenceLog, SessionFacts};

#[cfg(test)]
pub(crate) mod test;

/// Appends lose to a concurrent one at most this often before giving up.
const MAX_APPEND_ATTEMPTS: usize = 5;

/// Why evidence could not be served.
#[derive(Debug, thiserror::Error)]
pub enum EvidenceError {
    /// The caller may not do this.
    #[error("the caller may not act on this session's evidence")]
    Forbidden,
    /// The session's result is no longer the one the reviewer saw.
    #[error("the result changed since it was opened")]
    ResultMoved,
    /// Reading or writing failed.
    #[error("evidence storage failed: {0}")]
    Storage(rootcause::Report),
}

/// What the inbound adapter asks for.
pub trait AgentEvidence: Send + Sync + 'static {
    /// The card of the session the receipt names.
    fn card(
        &self,
        access: &EntityAccessReceipt<ViewAccessLevel>,
    ) -> impl Future<Output = Result<Card, EvidenceError>> + Send;

    /// Record a person's decision on result `changeset_id`. The caller has
    /// proved that a person, not a program, is asking.
    fn review(
        &self,
        access: &EntityAccessReceipt<EditAccessLevel>,
        changeset_id: Uuid,
        decision: Decision,
    ) -> impl Future<Output = Result<Card, EvidenceError>> + Send;
}

/// Records evidence from `Facts` in `Log`.
pub struct AgentEvidenceService<Facts, Log> {
    facts: Facts,
    log: Log,
}

impl<Facts: SessionFacts, Log: EvidenceLog> AgentEvidenceService<Facts, Log> {
    /// Build the service from its ports.
    pub fn new(facts: Facts, log: Log) -> Self {
        Self { facts, log }
    }

    /// Record who runs `session`, if that is new.
    pub async fn record_setup(&self, session: AgentSessionId) -> Result<(), rootcause::Report> {
        if let Some(setup) = self.facts.setup(session).await? {
            self.record(session, &Fact::Setup(setup)).await?;
        }
        Ok(())
    }

    /// Record everything about `session` that changed since the last time.
    #[tracing::instrument(skip(self), err(Debug), fields(agent.session.id = %session))]
    pub async fn observe(&self, session: AgentSessionId) -> Result<(), rootcause::Report> {
        self.record_setup(session).await?;
        if let Some(actions) = self.facts.actions(session).await? {
            self.record(session, &Fact::Actions(actions)).await?;
        }
        let Some(changes) = self.facts.changes(session).await? else {
            return Ok(());
        };
        let checks = match &changes.head_sha {
            Some(head_sha) => self.facts.checks(session, head_sha).await?,
            None => None,
        };
        self.record(session, &Fact::Changes(changes)).await?;
        if let Some(checks) = checks {
            self.record(session, &Fact::Checks(checks)).await?;
        }
        Ok(())
    }

    /// Append `fact` unless it repeats the last one of its kind.
    async fn record(&self, session: AgentSessionId, fact: &Fact) -> Result<(), rootcause::Report> {
        let payload = serde_json::to_string(fact)
            .map_err(|error| rootcause::report!("serialize evidence: {error}"))?;
        for _ in 0..MAX_APPEND_ATTEMPTS {
            let tail = self.log.tail(session, fact.kind()).await?;
            if tail.latest.as_ref() == Some(&payload) {
                return Ok(());
            }
            let event = Event::next(
                session,
                &tail.head,
                fact.kind(),
                payload.clone(),
                Utc::now(),
            );
            if self.log.append(session, &event).await? {
                return Ok(());
            }
        }
        Err(rootcause::report!(
            "the evidence log kept moving; {} was not recorded",
            fact.kind()
        ))
    }

    async fn read(&self, session: AgentSessionId) -> Result<Card, EvidenceError> {
        let (head, events) = self
            .log
            .read(session)
            .await
            .map_err(EvidenceError::Storage)?;
        let (integrity, facts) = verify(session, &head, &events);
        let card = Card::new(integrity, facts);
        if card.verdict == crate::card::Verdict::Tampered {
            tracing::error!(%session, ?integrity, "an evidence log does not verify");
        }
        Ok(card)
    }
}

impl<Facts: SessionFacts, Log: EvidenceLog> AgentEvidence for AgentEvidenceService<Facts, Log> {
    async fn card(
        &self,
        access: &EntityAccessReceipt<ViewAccessLevel>,
    ) -> Result<Card, EvidenceError> {
        let session = session_of(access)?;
        // Checks end long after the turn. The card still shows what is logged
        // when this fails.
        if let Err(error) = self.observe(session).await {
            tracing::warn!(?error, %session, "could not bring evidence up to date");
        }
        self.read(session).await
    }

    async fn review(
        &self,
        access: &EntityAccessReceipt<EditAccessLevel>,
        changeset_id: Uuid,
        decision: Decision,
    ) -> Result<Card, EvidenceError> {
        let session = session_of(access)?;
        let reviewer = access
            .get_authenticated_user()
            .map_err(|_| EvidenceError::Forbidden)?
            .to_string();
        // What was decided on must be in the log before the decision.
        self.observe(session)
            .await
            .map_err(EvidenceError::Storage)?;
        let current = self.read(session).await?.changes;
        if current.map(|changes| changes.changeset_id) != Some(changeset_id) {
            return Err(EvidenceError::ResultMoved);
        }
        let review = Review {
            changeset_id,
            reviewer,
            decision,
        };
        self.record(session, &Fact::Review(review))
            .await
            .map_err(EvidenceError::Storage)?;
        self.read(session).await
    }
}

fn session_of<T: RequiredPermission>(
    access: &EntityAccessReceipt<T>,
) -> Result<AgentSessionId, EvidenceError> {
    if access.entity().entity_type != EntityType::AgentSession {
        return Err(EvidenceError::Forbidden);
    }
    Uuid::parse_str(&access.entity().entity_id)
        .map(AgentSessionId::new_from_uuid)
        .map_err(|_| EvidenceError::Forbidden)
}

/// Records evidence as a session's turns go by: the setup when its first turn
/// is under way, the rest once a turn's changes were captured.
///
/// Both are told on tasks that must not wait, so this only spawns.
pub struct RecordTurns<Facts, Log> {
    evidence: Arc<AgentEvidenceService<Facts, Log>>,
    /// Sessions whose first turn this process has seen start.
    started: Mutex<HashSet<AgentSessionId>>,
}

impl<Facts: SessionFacts, Log: EvidenceLog> RecordTurns<Facts, Log> {
    /// Record through `evidence`.
    pub fn new(evidence: Arc<AgentEvidenceService<Facts, Log>>) -> Self {
        Self {
            evidence,
            started: Mutex::new(HashSet::new()),
        }
    }

    fn started(&self) -> MutexGuard<'_, HashSet<AgentSessionId>> {
        self.started.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn turn_under_way(&self, session: AgentSessionId) {
        if !self.started().insert(session) {
            return;
        }
        let evidence = Arc::clone(&self.evidence);
        let span = tracing::info_span!("agent.evidence.start", agent.session.id = %session);
        tokio::spawn(
            async move {
                if let Err(error) = evidence.record_setup(session).await {
                    tracing::warn!(?error, %session, "could not record how a session started");
                }
            }
            .instrument(span),
        );
    }
}

impl<Facts: SessionFacts, Log: EvidenceLog> SessionTurnObserver for RecordTurns<Facts, Log> {
    fn signal(&self, id: AgentSessionId, signal: TurnSignal) {
        if matches!(signal, TurnSignal::Progressed { .. }) {
            self.turn_under_way(id);
        }
    }

    fn session_stopped(&self, id: AgentSessionId, _reason: StopReason) {
        self.started().remove(&id);
    }

    fn runtime_closed(&self, _id: AgentSessionId) {}

    fn runtime_credential(&self, _id: AgentSessionId, _stale: bool) {}
}

impl<Facts: SessionFacts, Log: EvidenceLog> AfterCapture for RecordTurns<Facts, Log> {
    fn after_capture(&self, session: AgentSessionId) {
        let evidence = Arc::clone(&self.evidence);
        let span = tracing::info_span!("agent.evidence.turn", agent.session.id = %session);
        tokio::spawn(
            async move {
                if let Err(error) = evidence.observe(session).await {
                    tracing::warn!(?error, %session, "could not record a turn's evidence");
                }
            }
            .instrument(span),
        );
    }
}
