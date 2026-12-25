//! The log in Postgres: `agent_result_evidence` holds a session's head and
//! `agent_result_evidence_event` its events.

use agent_evidence_core::chain::{Event, Head, Link};
use agent_evidence_core::facts::FactKind;
use agent_evidence_core::ports::{EvidenceLog, Tail};
use agent_session_id::AgentSessionId;
use sqlx::PgPool;

#[cfg(test)]
mod test;

/// Postgres-backed [`EvidenceLog`].
#[derive(Clone)]
pub struct PgEvidenceLog {
    pool: PgPool,
}

impl PgEvidenceLog {
    /// Read and append through `pool`, which must be the primary: an append
    /// follows from what was just read.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn link(hash: Vec<u8>) -> Result<Link, rootcause::Report> {
    <[u8; 32]>::try_from(hash)
        .map(Link::from_bytes)
        .map_err(|hash| rootcause::report!("a stored hash has {} bytes", hash.len()))
}

impl EvidenceLog for PgEvidenceLog {
    #[tracing::instrument(skip(self), err, fields(agent.session.id = %session))]
    async fn tail(
        &self,
        session: AgentSessionId,
        kind: FactKind,
    ) -> Result<Tail, rootcause::Report> {
        let row = sqlx::query!(
            r#"
            SELECT head.event_count, head.head_hash, (
                SELECT event.payload
                FROM agent_result_evidence_event event
                WHERE event.agent_session_id = $1 AND event.kind = $2
                ORDER BY event.sequence DESC
                LIMIT 1
            ) AS latest
            FROM agent_result_evidence head
            WHERE head.agent_session_id = $1
            "#,
            session.as_uuid(),
            kind.to_string(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| rootcause::report!(error))?;
        Ok(match row {
            Some(row) => Tail {
                head: Head {
                    events: row.event_count,
                    link: link(row.head_hash)?,
                },
                latest: row.latest,
            },
            None => Tail {
                head: Head::EMPTY,
                latest: None,
            },
        })
    }

    #[tracing::instrument(skip_all, err, fields(agent.session.id = %session, sequence = event.sequence, kind = event.kind))]
    async fn append(
        &self,
        session: AgentSessionId,
        event: &Event,
    ) -> Result<bool, rootcause::Report> {
        let appended = sqlx::query!(
            r#"
            WITH head AS (
                INSERT INTO agent_result_evidence AS head (agent_session_id, event_count, head_hash)
                VALUES ($1, $2, $6)
                ON CONFLICT (agent_session_id) DO UPDATE SET
                    event_count = EXCLUDED.event_count,
                    head_hash = EXCLUDED.head_hash
                WHERE head.event_count = EXCLUDED.event_count - 1
                RETURNING head.agent_session_id
            )
            INSERT INTO agent_result_evidence_event
                (agent_session_id, sequence, kind, payload, recorded_at, hash)
            SELECT head.agent_session_id, $2, $3, $4, $5, $6
            FROM head
            "#,
            session.as_uuid(),
            event.sequence,
            event.kind,
            event.payload,
            event.recorded_at,
            event.link.as_bytes().as_slice(),
        )
        .execute(&self.pool)
        .await
        .map_err(|error| rootcause::report!(error))?;
        Ok(appended.rows_affected() == 1)
    }

    #[tracing::instrument(skip(self), err, fields(agent.session.id = %session))]
    async fn read(
        &self,
        session: AgentSessionId,
        after: i64,
        limit: usize,
    ) -> Result<(Head, Vec<Event>), rootcause::Report> {
        // One statement, so the head and the events are of the same moment.
        let rows = sqlx::query!(
            r#"
            SELECT head.event_count, head.head_hash,
                   event.sequence AS "sequence?", event.kind AS "kind?",
                   event.payload AS "payload?", event.recorded_at AS "recorded_at?",
                   event.hash AS "hash?"
            FROM agent_result_evidence head
            LEFT JOIN agent_result_evidence_event event
                ON event.agent_session_id = head.agent_session_id
                AND event.sequence > $2
            WHERE head.agent_session_id = $1
            ORDER BY event.sequence
            LIMIT $3
            "#,
            session.as_uuid(),
            after,
            limit as i64,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|error| rootcause::report!(error))?;
        let mut head = Head::EMPTY;
        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            head = Head {
                events: row.event_count,
                link: link(row.head_hash)?,
            };
            if let (Some(sequence), Some(kind), Some(payload), Some(recorded_at), Some(hash)) = (
                row.sequence,
                row.kind,
                row.payload,
                row.recorded_at,
                row.hash,
            ) {
                events.push(Event {
                    sequence,
                    kind,
                    payload,
                    recorded_at,
                    link: link(hash)?,
                });
            }
        }
        Ok((head, events))
    }
}
