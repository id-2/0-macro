//! Revoking an agent's address: the mail stays, nothing more goes out or
//! comes in.

use super::*;
use crate::service::queued::SEND_LEASE;

fn ada() -> RoxUserIdStr<'static> {
    user("macro|ada@agents.macro.invalid")
}

fn admin() -> RoxUserIdStr<'static> {
    user("macro|grace@example.com")
}

fn inbound(id: &str, at: DateTime<Utc>) -> MailMessage {
    MailMessage {
        id: ProviderMessageId(id.to_owned()),
        mailbox: ProviderMailboxId("inbox-ada-lovelace".to_owned()),
        thread_id: None,
        direction: MessageDirection::Inbound,
        from: "grace@example.com".to_owned(),
        to: vec!["ada-lovelace@example.net".to_owned()],
        cc: vec![],
        subject: id.to_owned(),
        text_body: Some(format!("Body of {id}")),
        html_body: None,
        created_at: Some(at),
        injection_risk: InjectionRisk::None,
        headers: BTreeMap::new(),
        attachment_count: 0,
    }
}

/// Ten sends fill the hour, so the next one queues.
async fn fill_the_hour(service: &Service) {
    for key in 0..10 {
        service
            .send(&ada(), Uuid::from_u128(key), message())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn a_revoke_fails_the_queued_sends_and_a_repeat_changes_nothing() {
    let service = service();
    fill_the_hour(&service).await;
    let SendOutcome::Queued(queued) = service
        .send(&ada(), Uuid::from_u128(100), message())
        .await
        .unwrap()
    else {
        panic!("not queued");
    };
    service.changes.take();

    let first = service.revoke(&ada(), &admin()).await.unwrap();
    let again = service.revoke(&ada(), &admin()).await.unwrap();

    assert_eq!(first.failed_sends, 1);
    assert_eq!(again.failed_sends, 0, "a repeat fails nothing");
    assert_eq!(again.revoked_at, first.revoked_at, "a repeat keeps the first time");
    let unsent = service.repository.unsent();
    assert_eq!(unsent.len(), 1);
    assert_eq!(unsent[0].message.send_state, Some(SendState::Failed));
    assert_eq!(unsent[0].failure, Some(SendFailure::AddressRevoked));
    assert_eq!(
        service.changes.take(),
        vec![(ada().as_ref().to_owned(), vec![queued.id.0])],
        "the failed send is a change hint; the repeat makes none"
    );
    assert_eq!(
        service.address(&ada()).await.unwrap().revoked_at,
        Some(first.revoked_at)
    );
}

#[tokio::test]
async fn an_agent_without_a_ready_mailbox_has_nothing_to_revoke() {
    let service = service();

    let revoked = service.revoke(&ada(), &admin()).await;

    assert!(matches!(revoked, Err(AgentMailboxError::NotFound)));
}

#[tokio::test]
async fn a_revoked_address_sends_replies_and_expects_nothing() {
    let service = service();
    service.provider.lock().messages = vec![inbound("before", Utc::now())];
    service
        .send(&ada(), Uuid::from_u128(1), message())
        .await
        .unwrap();
    service.revoke(&ada(), &admin()).await.unwrap();

    let send = service
        .send(&ada(), Uuid::from_u128(2), message())
        .await;
    let reply = service
        .reply(
            &ada(),
            &ProviderMessageId("before".to_owned()),
            Uuid::from_u128(3),
            ReplyMessage {
                text_body: "Thanks".to_owned(),
            },
        )
        .await;
    let expect = service
        .expect(&ada(), "example.com", Utc::now() + chrono::Duration::minutes(5))
        .await;
    let retried = service
        .send(&ada(), Uuid::from_u128(1), message())
        .await;

    assert!(matches!(send, Err(AgentMailboxError::AddressRevoked)));
    assert!(matches!(reply, Err(AgentMailboxError::AddressRevoked)));
    assert!(matches!(expect, Err(AgentMailboxError::AddressRevoked)));
    assert!(
        matches!(retried, Ok(SendOutcome::Sent(_))),
        "a retry of a send made before the revoke answers it as it stands: {retried:?}"
    );
    assert_eq!(service.provider.lock().sends.len(), 1);
}

#[tokio::test]
async fn the_relay_fails_a_send_queued_before_the_revoke_it_finds_still_due() {
    let service = service();
    fill_the_hour(&service).await;
    service
        .send(&ada(), Uuid::from_u128(100), message())
        .await
        .unwrap();
    // Claimed by a relay that stopped as the revoke ran: the revoke leaves
    // `sending` to the relay, which fails it before counting it.
    service.repository.rewind(chrono::Duration::hours(2));
    let claimed = service
        .repository
        .claim_due_sends(10, SEND_LEASE)
        .await
        .unwrap();
    assert_eq!(claimed.len(), 1);
    service.revoke(&ada(), &admin()).await.unwrap();
    service.repository.rewind(SEND_LEASE * 2);

    let sent = service.send_due().await.unwrap();

    assert_eq!(sent, 0);
    assert_eq!(
        service.repository.unsent()[0].failure,
        Some(SendFailure::AddressRevoked)
    );
    assert_eq!(service.provider.lock().sends.len(), 10, "nothing more went out");
}

#[tokio::test]
async fn mail_from_before_the_revoke_stays_readable_and_later_mail_is_never_shown() {
    let service = service();
    service.address(&ada()).await.unwrap();
    let before = inbound("before", Utc::now() - chrono::Duration::hours(1));
    service.provider.lock().messages = vec![before.clone()];
    service.revoke(&ada(), &admin()).await.unwrap();
    let after = inbound("after", Utc::now() + chrono::Duration::minutes(1));
    service.provider.lock().messages.push(after.clone());

    let page = MessagePage {
        cursor: None,
        limit: None,
    };
    let own = service.list_messages(&ada(), page.clone()).await.unwrap();
    let overseen = service.existing_messages(&ada(), page).await.unwrap();
    let read_before = service.existing_message(&ada(), &before.id).await;
    let read_after = service.read_message(&ada(), &after.id).await;
    service.walk_next().await.unwrap();
    let indexed = service.indexed_messages(&ada(), None).await.unwrap();

    let ids = |list: &MessageList| -> Vec<String> {
        list.messages.iter().map(|message| message.id.0.clone()).collect()
    };
    assert_eq!(ids(&own), vec!["before"]);
    assert_eq!(ids(&overseen), vec!["before"]);
    assert!(read_before.is_ok());
    assert!(matches!(read_after, Err(AgentMailboxError::NotFound)));
    assert_eq!(
        indexed
            .messages
            .iter()
            .map(|message| message.message_id.0.as_str())
            .collect::<Vec<_>>(),
        vec!["before"],
        "a walk after the revoke indexes only the earlier mail"
    );
}

#[tokio::test]
async fn the_dependents_list_the_unsent_sends_and_open_expectations() {
    let service = service();
    service
        .expect(&ada(), "example.com", Utc::now() + chrono::Duration::minutes(5))
        .await
        .unwrap();
    fill_the_hour(&service).await;
    let SendOutcome::Queued(queued) = service
        .send(&ada(), Uuid::from_u128(100), message())
        .await
        .unwrap()
    else {
        panic!("not queued");
    };

    let dependents = service.address_dependents(&ada()).await.unwrap();

    assert_eq!(
        dependents
            .queued_sends
            .iter()
            .map(|send| (&send.id, send.subject.as_str(), send.send_state))
            .collect::<Vec<_>>(),
        vec![(&queued.id, "Hello", SendState::Queued)]
    );
    assert_eq!(
        dependents
            .expectations
            .iter()
            .map(|expectation| expectation.from_domain.as_str())
            .collect::<Vec<_>>(),
        vec!["example.com"]
    );
}
