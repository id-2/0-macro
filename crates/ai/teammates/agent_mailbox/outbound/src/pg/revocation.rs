//! Revoked addresses: `agent_mailboxes.revoked_at`, and what depends on an
//! address before it is revoked.

#[cfg(test)]
mod test;

use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;

use super::{PgAgentMailboxError, PgAgentMailboxRepository, send_state_from_name};
use agent_mailbox_core::models::{
    AddressDependents, AddressRevocation, DependentExpectation, DependentRoutine, DependentSend,
    ProviderMessageId, RevokedAddress, SendFailure,
};
use agent_mailbox_core::service::MAX_QUEUED_SENDS;

/// Most routines listed as an address's dependents.
const MAX_LISTED_ROUTINES: i64 = 100;

impl PgAgentMailboxRepository {
    /// Under the mailbox row's lock, which `reserve_send` and `queue_send`
    /// take too, so no send is counted or queued past the revoke. Sends the
    /// relay claimed (`sending`) are left to it: it fails each one it has
    /// not counted yet.
    pub(super) async fn revoke_address(
        &self,
        agent: &RoxUserIdStr<'_>,
        revoked_by: &RoxUserIdStr<'_>,
        now: DateTime<Utc>,
    ) -> Result<Option<RevokedAddress>, PgAgentMailboxError> {
        let mut transaction = self.pool.begin().await?;
        let mailbox = sqlx::query!(
            "SELECT ready, revoked_at FROM agent_mailboxes WHERE user_id = $1 FOR UPDATE",
            agent.as_ref(),
        )
        .fetch_optional(&mut *transaction)
        .await?;
        let Some(mailbox) = mailbox.filter(|mailbox| mailbox.ready) else {
            return Ok(None);
        };
        if let Some(revoked_at) = mailbox.revoked_at {
            return Ok(Some(RevokedAddress {
                revocation: AddressRevocation {
                    revoked_at,
                    failed_sends: 0,
                },
                failed: Vec::new(),
            }));
        }

        // As stored (to the microsecond), so a repeat answers the same time.
        let revoked_at = sqlx::query_scalar!(
            r#"
            UPDATE agent_mailboxes SET revoked_at = $2, revoked_by = $3
            WHERE user_id = $1
            RETURNING revoked_at AS "revoked_at!"
            "#,
            agent.as_ref(),
            now,
            revoked_by.as_ref(),
        )
        .fetch_one(&mut *transaction)
        .await?;
        let failed = sqlx::query_scalar!(
            r#"
            UPDATE agent_mailbox_messages
            SET send_state = 'failed', send_at = NULL, send_error = $2
            WHERE user_id = $1 AND send_state = 'queued'
            RETURNING message_id
            "#,
            agent.as_ref(),
            SendFailure::AddressRevoked.as_ref(),
        )
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;

        Ok(Some(RevokedAddress {
            revocation: AddressRevocation {
                revoked_at,
                failed_sends: u32::try_from(failed.len())
                    .map_err(|_| PgAgentMailboxError::Corrupt("failed send count"))?,
            },
            failed: failed.into_iter().map(ProviderMessageId).collect(),
        }))
    }

    /// Its unsent sends (at most a full queue), its open expectations (at
    /// most ten) and the first routines it owns, each by an index.
    pub(super) async fn dependents(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> Result<AddressDependents, PgAgentMailboxError> {
        let sends = sqlx::query!(
            r#"
            SELECT message_id, subject, to_addresses, cc_addresses,
                send_state AS "send_state!", send_at
            FROM agent_mailbox_messages
            WHERE user_id = $1 AND send_state IN ('queued', 'sending')
            ORDER BY send_at, message_id
            LIMIT $2
            "#,
            agent.as_ref(),
            i64::from(MAX_QUEUED_SENDS),
        )
        .fetch_all(&self.pool)
        .await?;
        let queued_sends = sends
            .into_iter()
            .map(|row| {
                Ok(DependentSend {
                    id: ProviderMessageId(row.message_id),
                    subject: row.subject,
                    recipients: row.to_addresses.into_iter().chain(row.cc_addresses).collect(),
                    send_state: send_state_from_name(&row.send_state)?,
                    send_at: row.send_at,
                })
            })
            .collect::<Result<_, PgAgentMailboxError>>()?;

        let mut expectations: Vec<DependentExpectation> = self
            .expectations_open(agent)
            .await?
            .into_iter()
            .map(|expectation| DependentExpectation {
                from_domain: expectation.from_domain.as_str().to_owned(),
                until: expectation.until,
            })
            .collect();
        expectations.sort_by(|left, right| left.until.cmp(&right.until));

        let routines = sqlx::query_as!(
            DependentRoutine,
            r#"
            SELECT id, name, enabled FROM scheduled_action
            WHERE owner = $1
            ORDER BY name, id
            LIMIT $2
            "#,
            agent.as_ref(),
            MAX_LISTED_ROUTINES,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(AddressDependents {
            queued_sends,
            expectations,
            routines,
        })
    }
}
