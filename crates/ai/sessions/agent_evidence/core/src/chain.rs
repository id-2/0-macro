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

/// Recomputes the chain of a session as its events are read, in order, and
/// keeps the latest fact of each kind, for reviews that of each result.
#[derive(Debug)]
pub struct Verification {
    session: AgentSessionId,
    verified: Head,
    broken: bool,
    facts: Vec<Fact>,
}

impl Verification {
    /// Start at the beginning of the log of `session`.
    #[must_use]
    pub const fn new(session: AgentSessionId) -> Self {
        Self {
            session,
            verified: Head::EMPTY,
            broken: false,
            facts: Vec::new(),
        }
    }

    /// Check the events that follow the ones already added. Facts from a
    /// broken position on are left out.
    pub fn add(&mut self, events: &[Event]) {
        for event in events {
            if self.broken {
                return;
            }
            let fact = serde_json::from_str::<Fact>(&event.payload)
                .ok()
                .filter(|fact| fact.kind().to_string() == event.kind)
                .filter(|_| {
                    event.sequence == self.verified.events + 1
                        && event.hash(self.session, &self.verified.link) == event.link
                });
            let Some(fact) = fact else {
                self.broken = true;
                return;
            };
            self.facts.retain(|known| !fact.replaces(known));
            self.facts.push(fact);
            self.verified = Head {
                events: event.sequence,
                link: event.link,
            };
        }
    }

    /// Whether an added event did not verify; adding more changes nothing.
    #[must_use]
    pub const fn is_broken(&self) -> bool {
        self.broken
    }

    /// The position of the last event that verified.
    #[must_use]
    pub const fn position(&self) -> i64 {
        self.verified.events
    }

    /// The verdict on a log that ends at `head`, and the latest facts.
    #[must_use]
    pub fn finish(self, head: &Head) -> (Integrity, Vec<Fact>) {
        let integrity = if self.broken || self.verified != *head {
            Integrity::Broken {
                sequence: self.verified.events + 1,
            }
        } else {
            Integrity::Intact
        };
        (integrity, self.facts)
    }
}
