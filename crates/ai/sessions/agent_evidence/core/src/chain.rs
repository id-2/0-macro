//! The log's hash chain.

use agent_session_core::model::AgentSessionId;
use chrono::{DateTime, Utc};
use sha2::{Digest as _, Sha256};

use crate::facts::{Fact, FactKind};

#[cfg(test)]
mod test;

/// A link of the chain: the hash of an event and everything before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link([u8; 32]);

impl Link {
    /// What the first event links to.
    pub const GENESIS: Self = Self([0; 32]);

    /// Wrap a stored hash.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The hash.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Where a log ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    /// How many events it has.
    pub events: i64,
    /// The last event's hash.
    pub link: Link,
}

impl Head {
    /// The head of a log with no events.
    pub const EMPTY: Self = Self {
        events: 0,
        link: Link::GENESIS,
    };
}

/// One event as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Its position, from 1.
    pub sequence: i64,
    /// Its kind.
    pub kind: String,
    /// The fact, in the exact bytes that were hashed.
    pub payload: String,
    /// When it was recorded, in whole microseconds as Postgres keeps them.
    pub recorded_at: DateTime<Utc>,
    /// Its hash.
    pub link: Link,
}

impl Event {
    /// The event that follows `head` in the log of `session`.
    pub fn next(
        session: AgentSessionId,
        head: &Head,
        kind: FactKind,
        payload: String,
        now: DateTime<Utc>,
    ) -> Self {
        let mut event = Self {
            sequence: head.events + 1,
            kind: kind.to_string(),
            payload,
            recorded_at: DateTime::from_timestamp_micros(now.timestamp_micros()).unwrap_or(now),
            link: Link::GENESIS,
        };
        event.link = event.hash(session, &head.link);
        event
    }

    fn hash(&self, session: AgentSessionId, previous: &Link) -> Link {
        let mut hasher = Sha256::new();
        hasher.update(session.as_uuid().as_bytes());
        hasher.update(self.sequence.to_be_bytes());
        hasher.update(self.recorded_at.timestamp_micros().to_be_bytes());
        // Lengths keep text from moving between the two fields unnoticed.
        for text in [&self.kind, &self.payload] {
            hasher.update((text.len() as u64).to_be_bytes());
            hasher.update(text.as_bytes());
        }
        hasher.update(previous.as_bytes());
        Link(hasher.finalize().into())
    }
}

/// Whether the log is as it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integrity {
    /// Every event links to the one before it, and the last one is the head.
    Intact,
    /// The log was edited at or before this position.
    Broken {
        /// The first position that does not verify.
        sequence: i64,
    },
}

/// Recompute the chain of `session` and read its facts back. Facts from a
/// broken position on are left out.
#[must_use]
pub fn verify(session: AgentSessionId, head: &Head, events: &[Event]) -> (Integrity, Vec<Fact>) {
    let mut previous = Link::GENESIS;
    let mut facts = Vec::with_capacity(events.len());
    for (sequence, event) in (1_i64..).zip(events) {
        let fact = serde_json::from_str::<Fact>(&event.payload)
            .ok()
            .filter(|fact| fact.kind().to_string() == event.kind);
        match fact {
            Some(fact)
                if event.sequence == sequence && event.hash(session, &previous) == event.link =>
            {
                facts.push(fact);
            }
            _ => return (Integrity::Broken { sequence }, facts),
        }
        previous = event.link;
    }
    let verified = facts.len() as i64;
    if head.events != verified || head.link != previous {
        return (
            Integrity::Broken {
                sequence: verified + 1,
            },
            facts,
        );
    }
    (Integrity::Intact, facts)
}
