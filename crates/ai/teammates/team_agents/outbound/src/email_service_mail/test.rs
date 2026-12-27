use std::sync::Mutex;

use email_service_rpc::EmailRpcError;
use email_service_rpc::api::{ExistingMailbox, IndexPage, MessageList};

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
<<<<<<< HEAD

#[tokio::test]
async fn an_index_entry_outside_the_mailbox_is_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/index/msg-1",
        ))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "code": "not_found",
            "message": "not found",
        })))
        .expect(1)
        .mount(&server)
        .await;

    let entry = mailboxes(&server)
        .await
        .index_entry(&ada(), "msg-1")
        .await
        .unwrap();

    assert_eq!(entry, None);
}

#[tokio::test]
async fn a_revoke_sends_the_admin_and_a_missing_mailbox_has_nothing_to_revoke() {
    let server = MockServer::start().await;
    let revoke_path = "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/revoke";
    Mock::given(method("POST"))
        .and(path(revoke_path))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .and(wiremock::matchers::body_json(serde_json::json!({
            "revokedBy": "macro|grace@example.com",
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "revokedAt": "2026-12-22T10:00:00Z",
            "failedSends": 3,
        })))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    let mailboxes = mailboxes(&server).await;
    let grace = RoxUserIdStr::parse_from_str("macro|grace@example.com").unwrap();

    let revoked = mailboxes.revoke(&ada(), &grace).await.unwrap();
    Mock::given(method("POST"))
        .and(path(revoke_path))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "code": "not_found",
            "message": "not found",
        })))
        .mount(&server)
        .await;
    let missing = mailboxes.revoke(&ada(), &grace).await.unwrap();

    assert_eq!(
        revoked,
        Some(TeamAgentMailboxRevocation {
            revoked_at: "2026-12-22T10:00:00Z".parse().unwrap(),
            failed_sends: 3,
        })
    );
    assert_eq!(missing, None);
}

#[tokio::test]
async fn the_dependents_read_as_the_admins_see_them_and_an_outage_is_no_empty_list() {
    let server = MockServer::start().await;
    let dependents_path =
        "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/dependents";
    Mock::given(method("GET"))
        .and(path(dependents_path))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "queuedSends": [{
                "id": "queued-1",
                "subject": "Hello",
                "recipients": ["grace@example.com"],
                "sendState": "sending",
                "sendAt": "2026-12-22T11:00:00Z",
            }],
            "expectations": [{ "fromDomain": "example.com", "until": "2026-12-22T12:00:00Z" }],
            "routines": [{
                "id": "0193f5d0-0000-7000-8000-000000000001",
                "name": "Weekly digest",
                "enabled": false,
            }],
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let mailboxes = mailboxes(&server).await;

    let found = mailboxes.dependents(&ada()).await.unwrap();
    Mock::given(method("GET"))
        .and(path(dependents_path))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let outage = mailboxes.dependents(&ada()).await;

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
||||||| 969dd62ca1

#[tokio::test]
async fn an_index_entry_outside_the_mailbox_is_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/index/msg-1",
        ))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "code": "not_found",
            "message": "not found",
        })))
        .expect(1)
        .mount(&server)
        .await;

    let entry = mailboxes(&server)
        .await
        .index_entry(&ada(), "msg-1")
        .await
        .unwrap();

    assert_eq!(entry, None);
}
=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
