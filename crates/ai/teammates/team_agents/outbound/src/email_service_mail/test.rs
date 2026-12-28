use std::sync::Mutex;

use email_service_rpc::EmailRpcError;
use email_service_rpc::api::{
    AddressRevocation, DependentExpectation, DependentRoutine, DependentSend, ExistingMailbox,
    IndexPage, MessageList,
};

use super::*;

const AGENT: &str = "macro|ada-1@agents.macro.invalid";

fn ada() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned()
}

/// How the fake email service answers every call.
#[derive(Clone, Copy)]
enum Answer {
    /// Its fixed mail.
    Mail,
    /// A refusal with this code.
    Refused(ErrorCode),
    /// Nothing: the service cannot be reached.
    Unreachable,
}

/// email_service's agent mailboxes: answers every call as `answer` and
/// remembers what it was asked.
struct FakeMailboxes {
    answer: Answer,
    asked: Mutex<Vec<String>>,
}

impl FakeMailboxes {
    fn answering(answer: Answer) -> EmailServiceMailReader<Self> {
        EmailServiceMailReader::new(Self {
            answer,
            asked: Mutex::default(),
        })
    }

    fn answer<Value>(&self, asked: String, mail: Value) -> Result<Value, EmailRpcError> {
        self.asked.lock().unwrap().push(asked);
        match self.answer {
            Answer::Mail => Ok(mail),
            Answer::Refused(code) => Err(EmailRpcError::Service {
                code,
                message: "refused".to_owned(),
            }),
            Answer::Unreachable => Err(EmailRpcError::Unavailable("connection refused".to_owned())),
        }
    }
}

fn outbound() -> MailMessage {
    MailMessage {
        id: "msg-1".to_owned(),
        thread_id: None,
        direction: MessageDirection::Outbound,
        from: "ada@example.net".to_owned(),
        to: vec!["vendor@example.com".to_owned()],
        cc: vec![],
        subject: "Invoice".to_owned(),
        text_body: Some("Attached.".to_owned()),
        created_at: Some("2026-11-30T09:00:00Z".parse().unwrap()),
        injection_risk: RpcInjectionRisk::None,
    }
}

fn queued() -> IndexedMessage {
    IndexedMessage {
        message_id: "queued-k1".to_owned(),
        thread_id: None,
        direction: MessageDirection::Outbound,
        from: "ada@example.net".to_owned(),
        to: vec!["vendor@example.com".to_owned()],
        cc: vec![],
        subject: "Invoice".to_owned(),
        preview: "Attached.".to_owned(),
        text_body: None,
        at: "2026-11-30T09:00:00Z".parse().unwrap(),
        injection_risk: RpcInjectionRisk::Medium,
        send_state: Some(SendState::Queued),
        send_at: Some("2026-11-30T11:00:00Z".parse().unwrap()),
    }
}

impl AgentMailboxes for FakeMailboxes {
    type Error = EmailRpcError;

    async fn mailbox(
        &self,
        agent: RoxUserIdStr<'static>,
    ) -> Result<ExistingMailbox, EmailRpcError> {
        self.answer(
            format!("mailbox {}", agent.as_ref()),
            ExistingMailbox {
                address: None,
                notice: None,
                setup: MailboxSetup::Failed {
                    reason: ProvisionFailure::MailboxLimit,
                    attempts: 2,
                    retry_at: "2026-12-02T10:00:00Z".parse().unwrap(),
                },
                revoked_at: None,
            },
        )
    }

    async fn messages(
        &self,
        agent: RoxUserIdStr<'static>,
        page: MessagePage,
    ) -> Result<MessageList, EmailRpcError> {
        self.answer(
            format!("messages {} {page:?}", agent.as_ref()),
            MessageList {
                messages: vec![outbound()],
                next_cursor: Some("next".to_owned()),
            },
        )
    }

    async fn message(
        &self,
        agent: RoxUserIdStr<'static>,
        message_id: String,
    ) -> Result<OverseenMessage, EmailRpcError> {
        self.answer(
            format!("message {} {message_id}", agent.as_ref()),
            OverseenMessage {
                message: outbound(),
                html_body: Some("<p>Attached.</p><blockquote>Send it?</blockquote>".to_owned()),
                replyless_html_body: Some("<p>Attached.</p>".to_owned()),
            },
        )
    }

    async fn indexed_messages(
        &self,
        agent: RoxUserIdStr<'static>,
        after: Option<IndexCursor>,
    ) -> Result<IndexPage, EmailRpcError> {
        self.answer(
            format!("index {} {after:?}", agent.as_ref()),
            IndexPage {
                messages: vec![queued()],
                next: Some(IndexCursor {
                    at: "2026-11-30T09:00:00Z".parse().unwrap(),
                    message_id: "queued-k1".to_owned(),
                }),
            },
        )
    }

    async fn indexed_message(
        &self,
        agent: RoxUserIdStr<'static>,
        message_id: String,
    ) -> Result<IndexedMessage, EmailRpcError> {
        self.answer(format!("indexed {} {message_id}", agent.as_ref()), queued())
    }

    async fn provision(&self, _agent: RoxUserIdStr<'static>) -> Result<(), EmailRpcError> {
        unreachable!("the reader never makes a mailbox")
    }

    async fn release(&self, _agent: RoxUserIdStr<'static>) -> Result<(), EmailRpcError> {
        unreachable!("the reader never deletes a mailbox")
    }

    async fn address_dependents(
        &self,
        agent: RoxUserIdStr<'static>,
    ) -> Result<AddressDependents, EmailRpcError> {
        self.answer(
            format!("dependents {}", agent.as_ref()),
            AddressDependents {
                queued_sends: vec![DependentSend {
                    id: "queued-1".to_owned(),
                    subject: "Hello".to_owned(),
                    recipients: vec!["grace@example.com".to_owned()],
                    send_state: SendState::Sending,
                    send_at: Some("2026-12-22T11:00:00Z".parse().unwrap()),
                }],
                expectations: vec![DependentExpectation {
                    from_domain: "example.com".to_owned(),
                    until: "2026-12-22T12:00:00Z".parse().unwrap(),
                }],
                routines: vec![DependentRoutine {
                    id: "0193f5d0-0000-7000-8000-000000000001".parse().unwrap(),
                    name: "Weekly digest".to_owned(),
                    enabled: false,
                }],
            },
        )
    }

    async fn revoke(
        &self,
        agent: RoxUserIdStr<'static>,
        revoked_by: RoxUserIdStr<'static>,
    ) -> Result<AddressRevocation, EmailRpcError> {
        self.answer(
            format!("revoke {} {}", agent.as_ref(), revoked_by.as_ref()),
            AddressRevocation {
                revoked_at: "2026-12-22T10:00:00Z".parse().unwrap(),
                failed_sends: 3,
            },
        )
    }
}

#[tokio::test]
async fn an_agent_whose_mailbox_failed_reads_as_no_address_and_its_failure() {
    let mailboxes = FakeMailboxes::answering(Answer::Mail);

    let mailbox = AgentMailboxReader::mailbox(&mailboxes, &ada())
        .await
        .unwrap();

    assert_eq!(
        mailbox,
        TeamAgentMailbox {
            address: None,
            notice: None,
            setup: TeamAgentMailboxSetup::Failed {
                reason: TeamAgentMailboxFailure::MailboxLimit,
                attempts: 2,
                retry_at: "2026-12-02T10:00:00Z".parse().unwrap(),
            },
            revoked_at: None,
        }
    );
    assert_eq!(
        *mailboxes.mailboxes.asked.lock().unwrap(),
        vec![format!("mailbox {AGENT}")]
    );
}

/// A message outside the mailbox, or an id no mailbox could hold, is no
/// message.
#[tokio::test]
async fn a_message_not_found_or_invalid_is_none() {
    for code in [ErrorCode::NotFound, ErrorCode::InvalidRequest] {
        let mailboxes = FakeMailboxes::answering(Answer::Refused(code));

        assert_eq!(mailboxes.message(&ada(), "msg-1").await.unwrap(), None);
        assert_eq!(mailboxes.index_entry(&ada(), "msg-1").await.unwrap(), None);
    }
}

/// An unreachable service or an unexpected refusal must never read as "no
/// mailbox" or "no such message".
#[tokio::test]
async fn an_unreachable_service_or_another_refusal_is_an_outage() {
    for answer in [Answer::Unreachable, Answer::Refused(ErrorCode::Internal)] {
        let mailboxes = FakeMailboxes::answering(answer);

        let mailbox = AgentMailboxReader::mailbox(&mailboxes, &ada()).await;
        let page = mailboxes
            .messages(&ada(), &MailPageRequest::default())
            .await;
        let message = mailboxes.message(&ada(), "msg-1").await;
        let index = mailboxes.index(&ada(), None).await;
        let entry = mailboxes.index_entry(&ada(), "msg-1").await;

        assert!(matches!(mailbox, Err(TeamAgentError::MailUnavailable(_))));
        assert!(matches!(page, Err(TeamAgentError::MailUnavailable(_))));
        assert!(matches!(message, Err(TeamAgentError::MailUnavailable(_))));
        assert!(matches!(index, Err(TeamAgentError::MailUnavailable(_))));
        assert!(matches!(entry, Err(TeamAgentError::MailUnavailable(_))));
    }
}

#[tokio::test]
async fn a_refused_page_is_an_invalid_page() {
    let mailboxes = FakeMailboxes::answering(Answer::Refused(ErrorCode::InvalidRequest));

    let page = mailboxes
        .messages(&ada(), &MailPageRequest::default())
        .await;
    let index = mailboxes.index(&ada(), None).await;

    assert!(matches!(page, Err(TeamAgentError::InvalidMailPage)));
    assert!(matches!(index, Err(TeamAgentError::InvalidMailPage)));
}

#[tokio::test]
async fn reads_a_page_of_mail() {
    let mailboxes = FakeMailboxes::answering(Answer::Mail);

    let page = mailboxes
        .messages(
            &ada(),
            &MailPageRequest {
                cursor: Some("previous".to_owned()),
                limit: Some(10),
            },
        )
        .await
        .unwrap();

    assert_eq!(
        page,
        MailList {
            messages: vec![TeamAgentMail {
                id: "msg-1".to_owned(),
                thread_id: None,
                direction: TeamAgentMailDirection::Outbound,
                from: "ada@example.net".to_owned(),
                to: vec!["vendor@example.com".to_owned()],
                cc: vec![],
                subject: "Invoice".to_owned(),
                text_body: Some("Attached.".to_owned()),
                html_body: None,
                replyless_html_body: None,
                created_at: Some("2026-11-30T09:00:00Z".parse().unwrap()),
            }],
            next_cursor: Some("next".to_owned()),
        }
    );
    assert_eq!(
        *mailboxes.mailboxes.asked.lock().unwrap(),
        vec![format!(
            "messages {AGENT} {:?}",
            MessagePage {
                cursor: Some("previous".to_owned()),
                limit: Some(10),
            }
        )]
    );
}

#[tokio::test]
async fn reads_one_message_with_its_html_body() {
    let mailboxes = FakeMailboxes::answering(Answer::Mail);

    let message = mailboxes.message(&ada(), "msg-1").await.unwrap().unwrap();

    assert_eq!(
        message.html_body.as_deref(),
        Some("<p>Attached.</p><blockquote>Send it?</blockquote>")
    );
    assert_eq!(
        message.replyless_html_body.as_deref(),
        Some("<p>Attached.</p>")
    );
    assert_eq!(
        *mailboxes.mailboxes.asked.lock().unwrap(),
        vec![format!("message {AGENT} msg-1")]
    );
}

#[tokio::test]
async fn reads_the_index_after_a_message_with_send_states() {
    let mailboxes = FakeMailboxes::answering(Answer::Mail);
    let after = TeamAgentMailCursor {
        at: "2026-11-30T10:00:00Z".parse().unwrap(),
        message_id: "msg-9".to_owned(),
    };

    let page = mailboxes.index(&ada(), Some(&after)).await.unwrap();

    assert_eq!(
        page,
        TeamAgentMailIndexPage {
            messages: vec![TeamAgentMailEntry {
                message_id: "queued-k1".to_owned(),
                thread_id: None,
                direction: TeamAgentMailDirection::Outbound,
                from: "ada@example.net".to_owned(),
                to: vec!["vendor@example.com".to_owned()],
                cc: vec![],
                subject: "Invoice".to_owned(),
                preview: "Attached.".to_owned(),
                text_body: None,
                at: "2026-11-30T09:00:00Z".parse().unwrap(),
                injection_risk: InjectionRisk::Medium,
                send_state: Some(TeamAgentMailSendState::Queued),
                send_at: Some("2026-11-30T11:00:00Z".parse().unwrap()),
            }],
            next: Some(TeamAgentMailCursor {
                at: "2026-11-30T09:00:00Z".parse().unwrap(),
                message_id: "queued-k1".to_owned(),
            }),
        }
    );
    assert_eq!(
        *mailboxes.mailboxes.asked.lock().unwrap(),
        vec![format!(
            "index {AGENT} {:?}",
            Some(IndexCursor {
                at: "2026-11-30T10:00:00Z".parse().unwrap(),
                message_id: "msg-9".to_owned(),
            })
        )]
    );
}

#[tokio::test]
async fn a_revoke_names_the_admin_and_a_missing_mailbox_has_nothing_to_revoke() {
    let grace = RoxUserIdStr::parse_from_str("macro|grace@example.com").unwrap();
    let mailboxes = FakeMailboxes::answering(Answer::Mail);

    let revoked = AgentMailboxReader::revoke(&mailboxes, &ada(), &grace)
        .await
        .unwrap();
    let missing = AgentMailboxReader::revoke(
        &FakeMailboxes::answering(Answer::Refused(ErrorCode::NotFound)),
        &ada(),
        &grace,
    )
    .await
    .unwrap();
    let outage = AgentMailboxReader::revoke(
        &FakeMailboxes::answering(Answer::Unreachable),
        &ada(),
        &grace,
    )
    .await;

    assert_eq!(
        revoked,
        Some(TeamAgentMailboxRevocation {
            revoked_at: "2026-12-22T10:00:00Z".parse().unwrap(),
            failed_sends: 3,
        })
    );
    assert_eq!(
        *mailboxes.mailboxes.asked.lock().unwrap(),
        vec![format!("revoke {AGENT} macro|grace@example.com")]
    );
    assert_eq!(missing, None);
    assert!(matches!(outage, Err(TeamAgentError::MailUnavailable(_))));
}

#[tokio::test]
async fn the_dependents_read_as_the_admins_see_them_and_an_outage_is_no_empty_list() {
    let found = FakeMailboxes::answering(Answer::Mail)
        .dependents(&ada())
        .await
        .unwrap();
    let outage = FakeMailboxes::answering(Answer::Unreachable)
        .dependents(&ada())
        .await;

    assert_eq!(
        found,
        TeamAgentMailboxDependents {
            queued_sends: vec![TeamAgentDependentSend {
                id: "queued-1".to_owned(),
                subject: "Hello".to_owned(),
                recipients: vec!["grace@example.com".to_owned()],
                send_state: TeamAgentMailSendState::Sending,
                send_at: Some("2026-12-22T11:00:00Z".parse().unwrap()),
            }],
            expectations: vec![TeamAgentDependentExpectation {
                from_domain: "example.com".to_owned(),
                until: "2026-12-22T12:00:00Z".parse().unwrap(),
            }],
            routines: vec![TeamAgentDependentRoutine {
                id: "0193f5d0-0000-7000-8000-000000000001".parse().unwrap(),
                name: "Weekly digest".to_owned(),
                enabled: false,
            }],
        }
    );
    assert!(matches!(outage, Err(TeamAgentError::MailUnavailable(_))));
}
