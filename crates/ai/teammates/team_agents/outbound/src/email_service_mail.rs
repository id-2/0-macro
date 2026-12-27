//! An agent's mailbox through email_service's internal gRPC API: what the
//! agent's team admins see of it, and the revoke of its address they
//! confirm. Never makes a mailbox.

<<<<<<< HEAD
use std::time::Duration;

use agent_mailbox_core::models::{
    AddressDependents, AddressRevocation, IndexPage, IndexedMessage, MessageList,
    OverseenMailMessage, SendState,
||||||| 969dd62ca1
use std::time::Duration;

use agent_mailbox_core::models::{
    IndexPage, IndexedMessage, MessageList, OverseenMailMessage, SendState,
=======
use email_service_rpc::api::{
    IndexCursor, IndexedMessage, InjectionRisk as RpcInjectionRisk, MailMessage, MailboxSetup,
    MessageDirection, MessagePage, OverseenMessage, ProvisionFailure, SendState,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
};
<<<<<<< HEAD
use agent_mailbox_core::wire::{
    AgentMailboxErrorBody, AgentMailboxErrorCode, ExistingAgentMailboxResponse,
    RevokeAgentMailboxRequest,
};
use rootcause::{Report, prelude::ResultExt};
use rox_auth::constant::INTERNAL_API_KEY_HEADER;
||||||| 969dd62ca1
use agent_mailbox_core::wire::{
    AgentMailboxErrorBody, AgentMailboxErrorCode, ExistingAgentMailboxResponse,
};
use rootcause::{Report, prelude::ResultExt};
use rox_auth::constant::INTERNAL_API_KEY_HEADER;
=======
use email_service_rpc::client::EmailRpcClient;
use email_service_rpc::{AgentMailboxes, CallError, ErrorCode};
use rox_user_id::cowlike::CowLike;
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
use rox_user_id::user_id::RoxUserIdStr;

use team_agents_core::{
    models::TeamAgentError,
    oversight::{
        AgentMailboxReader, InjectionRisk, MailList, MailPageRequest, TeamAgentDependentExpectation,
        TeamAgentDependentRoutine, TeamAgentDependentSend, TeamAgentMail,
        TeamAgentMailCursor, TeamAgentMailDirection, TeamAgentMailEntry, TeamAgentMailIndexPage,
        TeamAgentMailSendState, TeamAgentMailbox, TeamAgentMailboxDependents, TeamAgentMailboxFailure,
        TeamAgentMailboxRevocation, TeamAgentMailboxSetup,
    },
};

#[cfg(test)]
mod test;

/// Reads agent mailboxes through email_service's [`AgentMailboxes`].
#[derive(Clone)]
pub struct EmailServiceMailReader<Mailboxes = EmailRpcClient> {
    mailboxes: Mailboxes,
}

impl<Mailboxes: AgentMailboxes> EmailServiceMailReader<Mailboxes> {
    /// A reader over `mailboxes`, the process's email service client.
    pub fn new(mailboxes: Mailboxes) -> Self {
        Self { mailboxes }
    }
}

<<<<<<< HEAD
impl EmailServiceMailReader {
    /// `path` under the agent's internal mailbox route.
    fn url(&self, agent: &RoxUserIdStr<'_>, path: &str) -> String {
        format!(
            "{}/internal/agent-mailboxes/user/{}{path}",
            self.base_url,
            urlencoding::encode(agent.as_ref())
        )
    }

    /// GET `path` under the agent's internal mailbox route.
    async fn read(
        &self,
        agent: &RoxUserIdStr<'_>,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<reqwest::Response, Report> {
        self.send(self.client.get(self.url(agent, path)).query(query))
            .await
    }

    /// Send `request` with trace context and the internal key.
    async fn send(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response, Report> {
        let mut trace_headers = reqwest::header::HeaderMap::new();
        rox_tower_layers::inject_trace_headers(&mut trace_headers);
        let response = request
            .headers(trace_headers)
            .header(INTERNAL_API_KEY_HEADER, &self.internal_key)
            .send()
            .await
            // The URL carries the agent's user id, an email: keep it out of
            // the error, which is logged.
            .map_err(reqwest::Error::without_url)
            .context("email_service unreachable")?;
        tracing::Span::current().record("http.status", response.status().as_u16());
        Ok(response)
    }

    /// The typed refusal of a failed read, or an error when the answer
    /// carries none: a bare `404` from a route that isn't deployed is an
    /// outage, never "no mailbox" or "no such message".
    async fn refusal(response: reqwest::Response) -> Result<AgentMailboxErrorCode, Report> {
        let status = response.status();
        let refused: AgentMailboxErrorBody = response
            .json()
            .await
            .map_err(reqwest::Error::without_url)
            .context("email_service refused an agent mailbox read without a reason")
            .attach(format!("status: {status}"))?;
        Ok(refused.code)
    }

    /// Read a JSON body, keeping the URL out of the error.
    async fn json<Body: serde::de::DeserializeOwned>(
        response: reqwest::Response,
    ) -> Result<Body, Report> {
        let status = response.status();
        if !status.is_success() {
            return Err(
                rootcause::report!("email_service refused an agent mailbox read")
                    .attach(format!("status: {status}")),
            );
        }
        Ok(response
            .json()
            .await
            .map_err(reqwest::Error::without_url)
            .context("email_service answered an unreadable agent mailbox body")?)
    }
||||||| 969dd62ca1
impl EmailServiceMailReader {
    /// GET `path` under the agent's internal mailbox route, with trace
    /// context and the internal key.
    async fn read(
        &self,
        agent: &RoxUserIdStr<'_>,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<reqwest::Response, Report> {
        let url = format!(
            "{}/internal/agent-mailboxes/user/{}{path}",
            self.base_url,
            urlencoding::encode(agent.as_ref())
        );
        let mut trace_headers = reqwest::header::HeaderMap::new();
        rox_tower_layers::inject_trace_headers(&mut trace_headers);
        let response = self
            .client
            .get(url)
            .query(query)
            .headers(trace_headers)
            .header(INTERNAL_API_KEY_HEADER, &self.internal_key)
            .send()
            .await
            // The URL carries the agent's user id, an email: keep it out of
            // the error, which is logged.
            .map_err(reqwest::Error::without_url)
            .context("email_service unreachable")?;
        tracing::Span::current().record("http.status", response.status().as_u16());
        Ok(response)
    }

    /// The typed refusal of a failed read, or an error when the answer
    /// carries none: a bare `404` from a route that isn't deployed is an
    /// outage, never "no mailbox" or "no such message".
    async fn refusal(response: reqwest::Response) -> Result<AgentMailboxErrorCode, Report> {
        let status = response.status();
        let refused: AgentMailboxErrorBody = response
            .json()
            .await
            .map_err(reqwest::Error::without_url)
            .context("email_service refused an agent mailbox read without a reason")
            .attach(format!("status: {status}"))?;
        Ok(refused.code)
    }

    /// Read a JSON body, keeping the URL out of the error.
    async fn json<Body: serde::de::DeserializeOwned>(
        response: reqwest::Response,
    ) -> Result<Body, Report> {
        let status = response.status();
        if !status.is_success() {
            return Err(
                rootcause::report!("email_service refused an agent mailbox read")
                    .attach(format!("status: {status}")),
            );
        }
        Ok(response
            .json()
            .await
            .map_err(reqwest::Error::without_url)
            .context("email_service answered an unreadable agent mailbox body")?)
    }
=======
/// A failed read the reader has no answer of its own for: a refusal it does
/// not expect, or email_service unreachable or failing.
fn unavailable(error: impl CallError) -> TeamAgentError {
    TeamAgentError::MailUnavailable(rootcause::Report::new(error).into_dynamic())
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
}

fn setup(setup: MailboxSetup) -> TeamAgentMailboxSetup {
    match setup {
        MailboxSetup::Ready { .. } => TeamAgentMailboxSetup::Ready,
        MailboxSetup::Pending => TeamAgentMailboxSetup::Pending,
        MailboxSetup::Failed {
            reason,
            attempts,
            retry_at,
        } => TeamAgentMailboxSetup::Failed {
            reason: match reason {
                ProvisionFailure::MailboxLimit => TeamAgentMailboxFailure::MailboxLimit,
                ProvisionFailure::ProviderUnavailable => {
                    TeamAgentMailboxFailure::ProviderUnavailable
                }
                ProvisionFailure::Rejected => TeamAgentMailboxFailure::Rejected,
                ProvisionFailure::KeyRefused => TeamAgentMailboxFailure::KeyRefused,
                ProvisionFailure::TeammatesOff => TeamAgentMailboxFailure::TeammatesOff,
                ProvisionFailure::Internal => TeamAgentMailboxFailure::Internal,
            },
            attempts,
            retry_at,
        },
    }
}

/// A message of a list; listings carry no bodies.
fn listed_mail(message: MailMessage) -> TeamAgentMail {
    mail(OverseenMessage {
        message,
        html_body: None,
        replyless_html_body: None,
    })
}

fn mail(overseen: OverseenMessage) -> TeamAgentMail {
    let OverseenMessage {
        message,
        html_body,
        replyless_html_body,
    } = overseen;
    TeamAgentMail {
        id: message.id,
        thread_id: message.thread_id,
        direction: direction(message.direction),
        from: message.from,
        to: message.to,
        cc: message.cc,
        subject: message.subject,
        text_body: message.text_body,
        html_body,
        replyless_html_body,
        created_at: message.created_at,
    }
}

impl<Mailboxes: AgentMailboxes> AgentMailboxReader for EmailServiceMailReader<Mailboxes> {
    #[tracing::instrument(
        name = "agent_mailbox.read_request",
        skip_all,
        fields(operation = "mailbox"),
        err
    )]
    async fn mailbox(&self, agent: &RoxUserIdStr<'_>) -> Result<TeamAgentMailbox, TeamAgentError> {
        // A null address is the agent having no mailbox yet; reading never
        // makes one.
        let mailbox = self
            .mailboxes
            .mailbox(agent.clone().into_owned())
            .await
            .map_err(unavailable)?;
        Ok(TeamAgentMailbox {
            address: mailbox.address,
            notice: mailbox.notice,
            setup: setup(mailbox.setup),
            revoked_at: mailbox.revoked_at,
        })
    }

    #[tracing::instrument(
        name = "agent_mailbox.read_request",
        skip_all,
        fields(operation = "messages"),
        err
    )]
    async fn messages(
        &self,
        agent: &RoxUserIdStr<'_>,
        page: &MailPageRequest,
    ) -> Result<MailList, TeamAgentError> {
        let page = MessagePage {
            cursor: page.cursor.clone(),
            limit: page.limit,
        };
        let list = self
            .mailboxes
            .messages(agent.clone().into_owned(), page)
            .await
            .map_err(|error| match error.code() {
                // The host refuses a bad limit or cursor as invalid.
                Some(ErrorCode::InvalidRequest) => TeamAgentError::InvalidMailPage,
                _ => unavailable(error),
            })?;
        Ok(MailList {
            messages: list.messages.into_iter().map(listed_mail).collect(),
            next_cursor: list.next_cursor,
        })
    }

    #[tracing::instrument(
        name = "agent_mailbox.read_request",
        skip_all,
        fields(operation = "message"),
        err
    )]
    async fn message(
        &self,
        agent: &RoxUserIdStr<'_>,
        message_id: &str,
    ) -> Result<Option<TeamAgentMail>, TeamAgentError> {
        match self
            .mailboxes
            .message(agent.clone().into_owned(), message_id.to_owned())
            .await
        {
            Ok(message) => Ok(Some(mail(message))),
            Err(error) => absent(error),
        }
    }

    #[tracing::instrument(
        name = "agent_mailbox.read_request",
        skip_all,
        fields(operation = "index"),
        err
    )]
    async fn index(
        &self,
        agent: &RoxUserIdStr<'_>,
        after: Option<&TeamAgentMailCursor>,
    ) -> Result<TeamAgentMailIndexPage, TeamAgentError> {
        let after = after.map(|after| IndexCursor {
            at: after.at,
            message_id: after.message_id.clone(),
        });
        let page = self
            .mailboxes
            .indexed_messages(agent.clone().into_owned(), after)
            .await
            .map_err(|error| match error.code() {
                Some(ErrorCode::InvalidRequest) => TeamAgentError::InvalidMailPage,
                _ => unavailable(error),
            })?;
        Ok(TeamAgentMailIndexPage {
            messages: page.messages.into_iter().map(entry).collect(),
            next: page.next.map(|next| TeamAgentMailCursor {
                at: next.at,
                message_id: next.message_id,
            }),
        })
    }

    #[tracing::instrument(
        name = "agent_mailbox.read_request",
        skip_all,
        fields(operation = "index_entry"),
        err
    )]
    async fn index_entry(
        &self,
        agent: &RoxUserIdStr<'_>,
        message_id: &str,
    ) -> Result<Option<TeamAgentMailEntry>, TeamAgentError> {
        match self
            .mailboxes
            .indexed_message(agent.clone().into_owned(), message_id.to_owned())
            .await
        {
            Ok(message) => Ok(Some(entry(message))),
            Err(error) => absent(error),
        }
    }

    #[tracing::instrument(
        name = "agent_mailbox.read_request",
        skip_all,
        fields(operation = "dependents", http.status = tracing::field::Empty),
        err
    )]
    async fn dependents(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> Result<TeamAgentMailboxDependents, TeamAgentError> {
        let response = self
            .read(agent, "/dependents", &[])
            .await
            .map_err(TeamAgentError::MailUnavailable)?;
        let found: AddressDependents = Self::json(response)
            .await
            .map_err(TeamAgentError::MailUnavailable)?;
        Ok(dependents(found))
    }

    #[tracing::instrument(
        name = "agent_mailbox.revoke_request",
        skip_all,
        fields(http.status = tracing::field::Empty),
        err
    )]
    async fn revoke(
        &self,
        agent: &RoxUserIdStr<'_>,
        revoked_by: &RoxUserIdStr<'_>,
    ) -> Result<Option<TeamAgentMailboxRevocation>, TeamAgentError> {
        let response = self
            .send(
                self.client
                    .post(self.url(agent, "/revoke"))
                    .json(&RevokeAgentMailboxRequest {
                        revoked_by: revoked_by.as_ref().to_owned(),
                    }),
            )
            .await
            .map_err(TeamAgentError::MailUnavailable)?;
        if !response.status().is_success() {
            let code = Self::refusal(response)
                .await
                .map_err(TeamAgentError::MailUnavailable)?;
            return match code {
                AgentMailboxErrorCode::NotFound => Ok(None),
                other => Err(TeamAgentError::MailUnavailable(rootcause::report!(
                    "email_service refused an agent mailbox revoke: {other}"
                ))),
            };
        }
        let revocation: AddressRevocation = Self::json(response)
            .await
            .map_err(TeamAgentError::MailUnavailable)?;
        Ok(Some(TeamAgentMailboxRevocation {
            revoked_at: revocation.revoked_at,
            failed_sends: revocation.failed_sends,
        }))
    }
}

fn send_state(state: SendState) -> TeamAgentMailSendState {
    match state {
        SendState::Queued => TeamAgentMailSendState::Queued,
        SendState::Sending => TeamAgentMailSendState::Sending,
        SendState::Sent => TeamAgentMailSendState::Sent,
        SendState::Failed => TeamAgentMailSendState::Failed,
    }
}

fn dependents(dependents: AddressDependents) -> TeamAgentMailboxDependents {
    TeamAgentMailboxDependents {
        queued_sends: dependents
            .queued_sends
            .into_iter()
            .map(|send| TeamAgentDependentSend {
                id: send.id.0,
                subject: send.subject,
                recipients: send.recipients,
                send_state: send_state(send.send_state),
                send_at: send.send_at,
            })
            .collect(),
        expectations: dependents
            .expectations
            .into_iter()
            .map(|expectation| TeamAgentDependentExpectation {
                from_domain: expectation.from_domain,
                until: expectation.until,
            })
            .collect(),
        routines: dependents
            .routines
            .into_iter()
            .map(|routine| TeamAgentDependentRoutine {
                id: routine.id,
                name: routine.name,
                enabled: routine.enabled,
            })
            .collect(),
    }
}

/// A one-message read that failed. Not found: not in the agent's mailbox,
/// or it has none. Invalid: not an id the provider would issue, so in no
/// mailbox either. Anything else, a transport failure included, is an
/// outage, never "no such message".
fn absent<Found>(error: impl CallError) -> Result<Option<Found>, TeamAgentError> {
    match error.code() {
        Some(ErrorCode::NotFound | ErrorCode::InvalidRequest) => Ok(None),
        _ => Err(unavailable(error)),
    }
}

fn direction(direction: MessageDirection) -> TeamAgentMailDirection {
    match direction {
        MessageDirection::Inbound => TeamAgentMailDirection::Inbound,
        MessageDirection::Outbound => TeamAgentMailDirection::Outbound,
    }
}

fn injection_risk(risk: RpcInjectionRisk) -> InjectionRisk {
    match risk {
        RpcInjectionRisk::None => InjectionRisk::None,
        RpcInjectionRisk::Low => InjectionRisk::Low,
        RpcInjectionRisk::Medium => InjectionRisk::Medium,
        RpcInjectionRisk::High => InjectionRisk::High,
    }
}

fn entry(message: IndexedMessage) -> TeamAgentMailEntry {
    TeamAgentMailEntry {
        message_id: message.message_id,
        thread_id: message.thread_id,
        direction: direction(message.direction),
        from: message.from,
        to: message.to,
        cc: message.cc,
        subject: message.subject,
        preview: message.preview,
        text_body: message.text_body,
        at: message.at,
        injection_risk: injection_risk(message.injection_risk),
        send_state: message.send_state.map(send_state),
        send_at: message.send_at,
    }
}
