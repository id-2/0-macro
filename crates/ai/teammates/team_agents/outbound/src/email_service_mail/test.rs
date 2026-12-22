use rox_auth::constant::INTERNAL_API_KEY_HEADER;
use rox_user_id::cowlike::CowLike;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;

fn ada() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|ada-1@agents.macro.invalid")
        .unwrap()
        .into_owned()
}

async fn mailboxes(server: &MockServer) -> EmailServiceMailReader {
    let url = EmailServiceUrl::from_owned(server.uri());
    EmailServiceMailReader::new(&url, "internal-key".to_owned()).unwrap()
}

#[tokio::test]
async fn an_agent_whose_mailbox_failed_reads_as_no_address_its_failure_and_no_message() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid",
        ))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "address": null,
            "notice": null,
            "setup": {
                "state": "failed",
                "reason": "mailbox_limit",
                "attempts": 2,
                "retryAt": "2026-12-02T10:00:00Z",
            },
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/messages/msg-1",
        ))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "code": "not_found",
            "message": "not found",
        })))
        .expect(1)
        .mount(&server)
        .await;
    let mailboxes = mailboxes(&server).await;

    let mailbox = AgentMailboxReader::mailbox(&mailboxes, &ada())
        .await
        .unwrap();
    let message = mailboxes.message(&ada(), "msg-1").await.unwrap();

    assert_eq!(mailbox.address, None);
    assert_eq!(
        mailbox.setup,
        TeamAgentMailboxSetup::Failed {
            reason: TeamAgentMailboxFailure::MailboxLimit,
            attempts: 2,
            retry_at: "2026-12-02T10:00:00Z".parse().unwrap(),
        }
    );
    assert_eq!(message, None);
}

/// A route that isn't deployed answers a bare 404, which must never read as
/// "no mailbox" or "no such message".
#[tokio::test]
async fn a_bare_404_is_an_outage_not_an_empty_mailbox() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404))
        .expect(3)
        .mount(&server)
        .await;
    let mailboxes = mailboxes(&server).await;

    let mailbox = AgentMailboxReader::mailbox(&mailboxes, &ada()).await;
    let page = mailboxes
        .messages(&ada(), &MailPageRequest::default())
        .await;
    let message = mailboxes.message(&ada(), "msg-1").await;

    assert!(matches!(mailbox, Err(TeamAgentError::MailUnavailable(_))));
    assert!(matches!(page, Err(TeamAgentError::MailUnavailable(_))));
    assert!(matches!(message, Err(TeamAgentError::MailUnavailable(_))));
}

#[tokio::test]
async fn reads_a_page_of_mail_through_the_internal_route() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/messages",
        ))
        .and(wiremock::matchers::query_param("limit", "10"))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": [{
                "id": "msg-1",
                "threadId": null,
                "direction": "outbound",
                "from": "ada@example.net",
                "to": ["vendor@example.com"],
                "cc": [],
                "subject": "Invoice",
                "textBody": "Attached.",
                "createdAt": "2026-11-30T09:00:00Z",
                "injectionRisk": "none",
            }],
            "nextCursor": "next",
        })))
        .expect(1)
        .mount(&server)
        .await;

    let page = mailboxes(&server)
        .await
        .messages(
            &ada(),
            &MailPageRequest {
                cursor: None,
                limit: Some(10),
            },
        )
        .await
        .unwrap();

    assert_eq!(page.next_cursor.as_deref(), Some("next"));
    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].id, "msg-1");
    assert_eq!(page.messages[0].direction, TeamAgentMailDirection::Outbound);
    assert_eq!(page.messages[0].text_body.as_deref(), Some("Attached."));
}

#[tokio::test]
async fn reads_one_message_with_its_html_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/messages/msg-1",
        ))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "msg-1",
            "threadId": null,
            "direction": "inbound",
            "from": "vendor@example.com",
            "to": ["ada@example.net"],
            "cc": [],
            "subject": "Invoice",
            "textBody": "Attached.",
            "htmlBody": "<p>Attached.</p><blockquote>Send it?</blockquote>",
            "replylessHtmlBody": "<p>Attached.</p>",
            "createdAt": "2026-11-30T09:00:00Z",
            "injectionRisk": "none",
        })))
        .expect(1)
        .mount(&server)
        .await;

    let message = mailboxes(&server)
        .await
        .message(&ada(), "msg-1")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(message.text_body.as_deref(), Some("Attached."));
    assert_eq!(
        message.html_body.as_deref(),
        Some("<p>Attached.</p><blockquote>Send it?</blockquote>")
    );
    assert_eq!(
        message.replyless_html_body.as_deref(),
        Some("<p>Attached.</p>")
    );
}

#[tokio::test]
async fn reads_the_index_after_a_message_with_send_states() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/internal/agent-mailboxes/user/macro%7Cada-1%40agents.macro.invalid/index",
        ))
        .and(wiremock::matchers::query_param(
            "afterAt",
            "2026-11-30T10:00:00+00:00",
        ))
        .and(wiremock::matchers::query_param("afterId", "msg-9"))
        .and(header(INTERNAL_API_KEY_HEADER, "internal-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": [{
                "messageId": "queued-k1",
                "threadId": null,
                "direction": "outbound",
                "from": "ada@example.net",
                "to": ["vendor@example.com"],
                "cc": [],
                "subject": "Invoice",
                "preview": "Attached.",
                "textBody": null,
                "at": "2026-11-30T09:00:00Z",
                "injectionRisk": "none",
                "sendState": "queued",
                "sendAt": "2026-11-30T11:00:00Z",
            }],
            "next": { "at": "2026-11-30T09:00:00Z", "messageId": "queued-k1" },
        })))
        .expect(1)
        .mount(&server)
        .await;

    let after = TeamAgentMailCursor {
        at: "2026-11-30T10:00:00Z".parse().unwrap(),
        message_id: "msg-9".to_owned(),
    };
    let page = mailboxes(&server)
        .await
        .index(&ada(), Some(&after))
        .await
        .unwrap();

    assert_eq!(page.messages.len(), 1);
    let queued = &page.messages[0];
    assert_eq!(queued.message_id, "queued-k1");
    assert_eq!(queued.send_state, Some(TeamAgentMailSendState::Queued));
    assert_eq!(
        queued.send_at,
        Some("2026-11-30T11:00:00Z".parse().unwrap())
    );
    assert_eq!(queued.preview, "Attached.");
    assert_eq!(
        page.next,
        Some(TeamAgentMailCursor {
            at: "2026-11-30T09:00:00Z".parse().unwrap(),
            message_id: "queued-k1".to_owned(),
        })
    );
}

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
