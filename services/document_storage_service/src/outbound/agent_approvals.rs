//! What approvals and graded agent access need from other domains: agent teammate admission from
//! `team_agents`, and current channel participants, both read fresh on every
//! call.
use agent_approvals_core::ports::{ApprovalAgent, ApprovalAgents, ApprovalChannels, ApprovalError};
use agent_credentials::AgentCreators;
use agent_object_access_core::ports::{AccessError, AgentOwners};
use hosted_runtimes_core::agent::ComputerAgents;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::PgPool;
use team_agents_core::{
    admission::{AdmissionError, AgentAdmission},
    ports::AgentAccounts,
};
use uuid::Uuid;

/// Admits the agent teammates `team_agents` admits: an enabled account in its
/// team, a responsible human and a live computer.
pub struct AdmittedApprovalAgents<Accounts, Computers, Creators> {
    pub admission: AgentAdmission<Accounts, Computers, Creators>,
}

#[async_trait::async_trait]
impl<Accounts: AgentAccounts, Computers: ComputerAgents, Creators: AgentCreators> ApprovalAgents
    for AdmittedApprovalAgents<Accounts, Computers, Creators>
{
    #[tracing::instrument(name = "agent_approvals.admit", skip_all, err, fields(admitted = tracing::field::Empty))]
    async fn resolve(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> Result<Option<ApprovalAgent>, ApprovalError> {
        let agent = match self.admission.resolve(user).await {
            Ok(Some(agent)) => Some(ApprovalAgent {
                agent_user_id: agent.agent_user_id,
                team_id: agent.team_id,
                responsible_human: agent.responsible_human_user_id,
            }),
            Ok(None) | Err(AdmissionError::NotAdmitted(_)) => None,
            Err(AdmissionError::Unavailable) => return Err(ApprovalError::Unavailable),
        };
        tracing::Span::current().record("admitted", agent.is_some());
        Ok(agent)
    }
}

#[async_trait::async_trait]
impl<
    Accounts: AgentAccounts + 'static,
    Computers: ComputerAgents + 'static,
    Creators: AgentCreators + 'static,
> AgentOwners for AdmittedApprovalAgents<Accounts, Computers, Creators>
{
    #[tracing::instrument(name = "agent_object_access.admit", skip_all, err, fields(admitted = tracing::field::Empty))]
    async fn responsible_human(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> Result<Option<RoxUserIdStr<'static>>, AccessError> {
        let owner = match self.admission.resolve(user).await {
            Ok(Some(agent)) => Some(agent.responsible_human_user_id),
            Ok(None) | Err(AdmissionError::NotAdmitted(_)) => None,
            Err(AdmissionError::Unavailable) => return Err(AccessError::Unavailable),
        };
        tracing::Span::current().record("admitted", owner.is_some());
        Ok(owner)
    }
}

/// Current participants, from `comms_channel_participants`.
pub struct PgApprovalChannels {
    pub pool: PgPool,
}

#[async_trait::async_trait]
impl ApprovalChannels for PgApprovalChannels {
    #[tracing::instrument(name = "agent_approvals.channel_participants", skip_all, fields(channel_id = %channel, user_count = users.len()), err)]
    async fn participants(
        &self,
        channel: Uuid,
        users: &[RoxUserIdStr<'static>],
    ) -> Result<Vec<RoxUserIdStr<'static>>, ApprovalError> {
        let users: Vec<String> = users.iter().map(ToString::to_string).collect();
        let present = sqlx::query_scalar!(
            "SELECT user_id FROM comms_channel_participants WHERE channel_id=$1 AND user_id=ANY($2) AND left_at IS NULL",
            channel,
            &users
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ApprovalError::Unavailable)?;
        present
            .into_iter()
            .map(|user| {
                RoxUserIdStr::parse_from_str(&user)
                    .map(CowLike::into_owned)
                    .map_err(|_| ApprovalError::Unavailable)
            })
            .collect()
    }
}
