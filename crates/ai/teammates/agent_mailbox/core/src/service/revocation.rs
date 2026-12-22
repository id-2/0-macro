//! Revoking an agent's address: its mailbox and mail stay, readable by its
//! team admins and the agent, but nothing is sent from it and no new mail is
//! taken in. Its queued sends fail. Final until the teammate is removed,
//! whose release still deletes the mailbox.

use chrono::Utc;
use rox_user_id::user_id::RoxUserIdStr;

use super::{AgentMailboxService, internal};
use crate::models::{AddressDependents, AddressRevocation, AgentMailboxError};
use crate::ports::{
    AgentDirectory, AgentMailboxRepository, MailChanges, MailProvider, TeammatesRollout,
};

impl<Repository, Provider, Directory, Rollout, Changes>
    AgentMailboxService<Repository, Provider, Directory, Rollout, Changes>
where
    Repository: AgentMailboxRepository,
    Provider: MailProvider,
    Directory: AgentDirectory,
    Rollout: TeammatesRollout,
    Changes: MailChanges,
{
    /// Revoke the agent's address for `revoked_by`, one of its team admins,
    /// whom team_agents checked. Its queued sends fail in the same
    /// transaction; a send already handed to the provider still goes out.
    /// Safe to repeat: a repeat answers the first revocation and fails
    /// nothing. `NotFound` while the agent has no ready mailbox. Never
    /// gated, like release.
    #[tracing::instrument(
        name = "agent_mailbox.revoke",
        skip_all,
        fields(agent_mailbox.failed_sends),
        err
    )]
    pub async fn revoke(
        &self,
        agent: &RoxUserIdStr<'_>,
        revoked_by: &RoxUserIdStr<'_>,
    ) -> Result<AddressRevocation, AgentMailboxError> {
        let revoked = self
            .repository
            .revoke(agent, revoked_by, Utc::now())
            .await
            .map_err(internal)?
            .ok_or(AgentMailboxError::NotFound)?;
        tracing::Span::current().record("agent_mailbox.failed_sends", revoked.failed.len());
        if !revoked.failed.is_empty() {
            self.changes.changed(agent, &revoked.failed);
        }
        Ok(revoked.revocation)
    }

    /// What depends on the agent's address: its unsent sends, its open mail
    /// expectations and the routines it owns, for its team admins to see
    /// before they revoke it. Never makes a mailbox.
    #[tracing::instrument(name = "agent_mailbox.address_dependents", skip_all, err)]
    pub async fn address_dependents(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> Result<AddressDependents, AgentMailboxError> {
        self.repository
            .address_dependents(agent)
            .await
            .map_err(internal)
    }
}
