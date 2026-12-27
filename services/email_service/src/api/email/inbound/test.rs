use super::*;
use axum::{Router, body::Body, http::Request, routing::post};
use tower::ServiceExt;

fn setup_two_mailboxes() -> (
    Arc<InMemoryInboundStore>,
    Arc<InboundEmailProcessor>,
    Uuid,
    Uuid,
) {
    let store = Arc::new(InMemoryInboundStore::new());
    let alice_id = Uuid::now_v7();
    let bob_id = Uuid::now_v7();

    store.register_mailbox(InboundMailboxRecord::new(
        alice_id,
        &MailboxHandle::parse("alice").unwrap(),
        true,
        true,
        false,
    ));
    store.register_mailbox(InboundMailboxRecord::new(
        bob_id,
        &MailboxHandle::parse("bob").unwrap(),
        true,
        true,
        false,
    ));

    let processor = Arc::new(InboundEmailProcessor::new(
        store.clone(),
        store.clone(),
        Some("test-rox-inbound-hmac-secret".to_owned()),
        Some("test-internal-api-key".to_owned()),
    ));

    (store, processor, alice_id, bob_id)
}

#[tokio::test]
async fn t07_two_mailboxes_deliver_and_reply_without_mixing_or_duplicates() {
    let (store, processor, alice_id, bob_id) = setup_two_mailboxes();
    let now = 1_760_000_000i64;

    // 1. Alice sends an initial message to Bob (with multipart MIME + XSS + attachment).
    let sender_check = processor
        .verify_outbound_sender(alice_id, "alice@rox.one")
        .await
        .unwrap();
    assert_eq!(sender_check.account_id, alice_id);

    let raw_mime = concat!(
        "Subject: Project kickoff\r\n",
        "Content-Type: multipart/mixed; boundary=\"mix123\"\r\n",
        "\r\n",
        "--mix123\r\n",
        "Content-Type: text/plain; charset=utf-8\r\n",
        "\r\n",
        "Hi Bob, welcome to Rox!\r\n",
        "--mix123\r\n",
        "Content-Type: text/html; charset=utf-8\r\n",
        "\r\n",
        "<p onclick=\"evil()\">Hi <b>Bob</b><script>alert(1)</script><a href=\"javascript:steal()\">link</a></p>\r\n",
        "--mix123\r\n",
        "Content-Type: application/pdf; name=\"../../brief.pdf\"\r\n",
        "Content-Disposition: attachment; filename=\"../../brief.pdf\"\r\n",
        "\r\n",
        "%PDF-1.7 sample\r\n",
        "--mix123--\r\n"
    );

    let first_delivery = processor
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "alice@rox.one".to_owned(),
                envelope_to: "bob@rox.one".to_owned(),
                message_id: "<msg-1@rox.one>".to_owned(),
                in_reply_to: None,
                references: vec![],
                subject: None,
                from_header: Some("Alice <alice@rox.one>".to_owned()),
                to_headers: vec!["bob@rox.one".to_owned()],
                text_body: None,
                html_body: None,
                raw_mime: Some(raw_mime.to_owned()),
                attachments: vec![],
                received_at_unix: Some(now),
            },
            now,
        )
        .await
        .unwrap();

    assert!(first_delivery.accepted);
    assert!(!first_delivery.deduplicated);
    assert_eq!(first_delivery.recipient_account_id, bob_id);
    assert_eq!(first_delivery.recipient_address, "bob@rox.one");

    // Mailboxes must not mix: Bob has 1 message, Alice has 0.
    assert_eq!(store.messages_for_account(alice_id).len(), 0);
    let bob_messages = store.messages_for_account(bob_id);
    assert_eq!(bob_messages.len(), 1);
    assert_eq!(bob_messages[0].subject, "Project kickoff");
    assert_eq!(
        bob_messages[0].text_body.as_deref(),
        Some("Hi Bob, welcome to Rox!")
    );
    let sanitized_html = bob_messages[0].html_body.as_deref().unwrap();
    assert!(!sanitized_html.contains("<script"));
    assert!(!sanitized_html.contains("onclick"));
    assert!(!sanitized_html.contains("javascript:"));
    assert!(sanitized_html.contains("<b>Bob</b>"));
    assert_eq!(bob_messages[0].attachments.len(), 1);
    assert_eq!(bob_messages[0].attachments[0].filename, "brief.pdf");
    assert_eq!(
        bob_messages[0].attachments[0].content_type,
        "application/pdf"
    );

    // 2. Redelivering the exact same Message-ID to Bob is idempotent and deduplicated.
    let duplicate_delivery = processor
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "alice@rox.one".to_owned(),
                envelope_to: "BOB@ROX.ONE".to_owned(),
                message_id: "msg-1@rox.one".to_owned(),
                in_reply_to: None,
                references: vec![],
                subject: Some("Project kickoff".to_owned()),
                from_header: None,
                to_headers: vec![],
                text_body: Some("duplicate body".to_owned()),
                html_body: None,
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now + 10),
            },
            now + 10,
        )
        .await
        .unwrap();

    assert!(duplicate_delivery.accepted);
    assert!(duplicate_delivery.deduplicated);
    assert_eq!(
        duplicate_delivery.stored_message_id,
        first_delivery.stored_message_id
    );
    assert_eq!(duplicate_delivery.thread_id, first_delivery.thread_id);
    assert_eq!(store.messages_for_account(bob_id).len(), 1);

    // 3. Bob replies to Alice: Bob's outbound sender check succeeds, and Alice gets her own isolated thread.
    processor
        .verify_outbound_sender(bob_id, "bob@rox.one")
        .await
        .unwrap();
    let bob_reply_to_alice = processor
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "bob@rox.one".to_owned(),
                envelope_to: "alice@rox.one".to_owned(),
                message_id: "<msg-2@rox.one>".to_owned(),
                in_reply_to: Some("<msg-1@rox.one>".to_owned()),
                references: vec!["<msg-1@rox.one>".to_owned()],
                subject: Some("Re: Project kickoff".to_owned()),
                from_header: Some("bob@rox.one".to_owned()),
                to_headers: vec!["alice@rox.one".to_owned()],
                text_body: Some("Thanks Alice!".to_owned()),
                html_body: None,
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now + 20),
            },
            now + 20,
        )
        .await
        .unwrap();

    assert!(!bob_reply_to_alice.deduplicated);
    assert_eq!(bob_reply_to_alice.recipient_account_id, alice_id);
    // Threads are strictly isolated per mailbox.
    assert_ne!(bob_reply_to_alice.thread_id, first_delivery.thread_id);

    // 4. Alice replies back to Bob with In-Reply-To / References pointing to <msg-1@rox.one>:
    // must attach to Bob's ORIGINAL thread_id.
    let alice_followup_to_bob = processor
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "alice@rox.one".to_owned(),
                envelope_to: "bob@rox.one".to_owned(),
                message_id: "<msg-3@rox.one>".to_owned(),
                in_reply_to: Some("<msg-2@rox.one>".to_owned()),
                references: vec!["<msg-1@rox.one> <msg-2@rox.one>".to_owned()],
                subject: Some("Re: Project kickoff".to_owned()),
                from_header: Some("alice@rox.one".to_owned()),
                to_headers: vec!["bob@rox.one".to_owned()],
                text_body: Some("See you at 10am!".to_owned()),
                html_body: None,
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now + 30),
            },
            now + 30,
        )
        .await
        .unwrap();

    assert!(!alice_followup_to_bob.deduplicated);
    assert_eq!(alice_followup_to_bob.recipient_account_id, bob_id);
    assert_eq!(alice_followup_to_bob.thread_id, first_delivery.thread_id);

    assert_eq!(store.messages_for_account(alice_id).len(), 1);
    assert_eq!(store.messages_for_account(bob_id).len(), 2);
    assert_eq!(store.total_message_count(), 3);
}

#[tokio::test]
async fn t07_forbids_catch_all_and_unknown_or_blocked_recipients() {
    let (store, processor, _alice_id, _bob_id) = setup_two_mailboxes();
    let now = 1_760_000_000i64;

    let blocked_id = Uuid::now_v7();
    store.register_mailbox(InboundMailboxRecord::new(
        blocked_id,
        &MailboxHandle::parse("blocked-user").unwrap(),
        true,
        true,
        true,
    ));

    let reserved_id = Uuid::now_v7();
    store.register_mailbox(InboundMailboxRecord::new(
        reserved_id,
        &MailboxHandle::parse("reserved-user").unwrap(),
        false,
        false,
        false,
    ));

    let make_payload = |envelope_to: &str, msg_id: &str| InboundEmailPayload {
        envelope_from: "sender@external.example".to_owned(),
        envelope_to: envelope_to.to_owned(),
        message_id: msg_id.to_owned(),
        in_reply_to: None,
        references: vec![],
        subject: Some("Probe".to_owned()),
        from_header: None,
        to_headers: vec!["alice@rox.one".to_owned()],
        text_body: Some("Should never route to catch-all".to_owned()),
        html_body: None,
        raw_mime: None,
        attachments: vec![],
        received_at_unix: Some(now),
    };

    // Unknown valid handle -> 404 Not Found.
    let unknown_err = processor
        .process_inbound(
            make_payload("ghostuser@rox.one", "<u1@external.example>"),
            now,
        )
        .await
        .unwrap_err();
    assert_eq!(unknown_err, InboundEmailError::UnknownRecipient);
    assert_eq!(unknown_err.status_code(), StatusCode::NOT_FOUND);

    // Reserved system address (`nobody`) -> CatchAllForbidden (403).
    let reserved_err = processor
        .process_inbound(
            make_payload("nobody@rox.one", "<u1b@external.example>"),
            now,
        )
        .await
        .unwrap_err();
    assert_eq!(reserved_err, InboundEmailError::CatchAllForbidden);
    assert_eq!(reserved_err.status_code(), StatusCode::FORBIDDEN);

    // Blocked mailbox -> 403 Forbidden.
    let blocked_err = processor
        .process_inbound(
            make_payload("blocked-user@rox.one", "<u2@external.example>"),
            now,
        )
        .await
        .unwrap_err();
    assert_eq!(blocked_err, InboundEmailError::RecipientBlocked);
    assert_eq!(blocked_err.status_code(), StatusCode::FORBIDDEN);

    // Not inbound_ready (reserved / needs_setup) -> 403 Forbidden.
    let not_ready_err = processor
        .process_inbound(
            make_payload("reserved-user@rox.one", "<u3@external.example>"),
            now,
        )
        .await
        .unwrap_err();
    assert_eq!(not_ready_err, InboundEmailError::RecipientNotReady);
    assert_eq!(not_ready_err.status_code(), StatusCode::FORBIDDEN);

    // Catch-all, wildcard, reserved service handles, plus-aliases, and foreign domains -> 403 Forbidden.
    for forbidden_target in [
        "*@rox.one",
        "catchall@rox.one",
        "catch-all@rox.one",
        "postmaster@rox.one",
        "admin@rox.one",
        "alice+tag@rox.one",
        "alice@other.example",
        "alice@rox.one, bob@rox.one",
    ] {
        let err = processor
            .process_inbound(make_payload(forbidden_target, "<u4@external.example>"), now)
            .await
            .unwrap_err();
        assert_eq!(
            err,
            InboundEmailError::CatchAllForbidden,
            "expected CatchAllForbidden for {forbidden_target}"
        );
        assert_eq!(err.status_code(), StatusCode::FORBIDDEN);
    }

    // Zero messages were stored or misrouted to alice/bob.
    assert_eq!(store.total_message_count(), 0);
}

#[tokio::test]
async fn t07_forbids_spoofing_another_users_from_address() {
    let (store, processor, alice_id, bob_id) = setup_two_mailboxes();

    let forwarding_only_id = Uuid::now_v7();
    store.register_mailbox(InboundMailboxRecord::new(
        forwarding_only_id,
        &MailboxHandle::parse("carol").unwrap(),
        true,
        false,
        false,
    ));

    // Owner sending from their own outbound-ready address succeeds.
    let alice_ok = processor
        .verify_outbound_sender(alice_id, "alice@rox.one")
        .await
        .unwrap();
    assert_eq!(alice_ok.account_id, alice_id);

    // Alice attempting to send from Bob's address is rejected.
    let alice_spoof = processor
        .verify_outbound_sender(alice_id, "bob@rox.one")
        .await
        .unwrap_err();
    assert_eq!(alice_spoof, InboundEmailError::SenderSpoofingDenied);
    assert_eq!(alice_spoof.status_code(), StatusCode::FORBIDDEN);

    // Bob attempting to send from Alice's address is rejected.
    let bob_spoof = processor
        .verify_outbound_sender(bob_id, "ALICE@ROX.ONE")
        .await
        .unwrap_err();
    assert_eq!(bob_spoof, InboundEmailError::SenderSpoofingDenied);
    assert_eq!(bob_spoof.status_code(), StatusCode::FORBIDDEN);

    // Unknown or non-Rox addresses are rejected.
    for unauthorized in ["nobody@rox.one", "admin@rox.one", "alice@external.example"] {
        let err = processor
            .verify_outbound_sender(alice_id, unauthorized)
            .await
            .unwrap_err();
        assert_eq!(err, InboundEmailError::UnauthorizedSender);
        assert_eq!(err.status_code(), StatusCode::FORBIDDEN);
    }

    // Forwarding-only mailbox (`outbound_ready = false`) cannot send outbound.
    let not_ready = processor
        .verify_outbound_sender(forwarding_only_id, "carol@rox.one")
        .await
        .unwrap_err();
    assert_eq!(not_ready, InboundEmailError::SenderNotReady);
    assert_eq!(not_ready.status_code(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn t07_hmac_signature_verification_rejects_forged_or_replayed_inbound() {
    let (store, processor, _alice_id, bob_id) = setup_two_mailboxes();
    let now = 1_760_000_000i64;
    let secret = "test-rox-inbound-hmac-secret";

    let app = Router::new()
        .route(
            "/inbound",
            post(
                move |State(proc): State<Arc<InboundEmailProcessor>>,
                      headers: HeaderMap,
                      body: Bytes| async move {
                    proc.handle_http_request_at(&headers, &body, now)
                        .await
                        .map(Json)
                },
            ),
        )
        .with_state(processor.clone());

    let payload = InboundEmailPayload {
        envelope_from: "alice@rox.one".to_owned(),
        envelope_to: "bob@rox.one".to_owned(),
        message_id: "<hmac-msg-1@rox.one>".to_owned(),
        in_reply_to: None,
        references: vec![],
        subject: Some("Signed delivery".to_owned()),
        from_header: None,
        to_headers: vec![],
        text_body: Some("Verified inbound payload".to_owned()),
        html_body: None,
        raw_mime: None,
        attachments: vec![],
        received_at_unix: Some(now),
    };
    let raw_body = serde_json::to_vec(&payload).unwrap();

    // 1. Missing auth headers -> 401 Unauthorized.
    let unauth_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .body(Body::from(raw_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

    // 2. Forged signature -> 401 Unauthorized (even if valid internal key is also sent).
    let forged_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .header(ROX_INBOUND_TIMESTAMP_HEADER, now.to_string())
                .header(
                    ROX_INBOUND_SIGNATURE_HEADER,
                    "0000000000000000000000000000000000000000000000000000000000000000",
                )
                .header(INTERNAL_API_KEY_HEADER, "test-internal-api-key")
                .body(Body::from(raw_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forged_resp.status(), StatusCode::UNAUTHORIZED);

    // 3. Replayed timestamp (> 5 minutes old) with valid signature -> 401 Unauthorized.
    let stale_ts = now - DEFAULT_REPLAY_WINDOW_SECS - 1;
    let stale_sig = compute_inbound_signature(secret, stale_ts, &raw_body);
    let replay_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .header(ROX_INBOUND_TIMESTAMP_HEADER, stale_ts.to_string())
                .header(ROX_INBOUND_SIGNATURE_HEADER, format!("sha256={stale_sig}"))
                .body(Body::from(raw_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::UNAUTHORIZED);

    // 4. Future-skewed timestamp (> 5 minutes ahead) -> 401 Unauthorized.
    let future_ts = now + DEFAULT_REPLAY_WINDOW_SECS + 1;
    let future_sig = compute_inbound_signature(secret, future_ts, &raw_body);
    let future_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .header(ROX_INBOUND_TIMESTAMP_HEADER, future_ts.to_string())
                .header(ROX_INBOUND_SIGNATURE_HEADER, future_sig)
                .body(Body::from(raw_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(future_resp.status(), StatusCode::UNAUTHORIZED);

    // 5. Tampered body after signing -> 401 Unauthorized.
    let valid_sig = compute_inbound_signature(secret, now, &raw_body);
    let mut tampered_body = raw_body.clone();
    tampered_body.push(b' ');
    let tampered_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .header(ROX_INBOUND_TIMESTAMP_HEADER, now.to_string())
                .header(ROX_INBOUND_SIGNATURE_HEADER, valid_sig.clone())
                .body(Body::from(tampered_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tampered_resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(store.total_message_count(), 0);

    // 6. Valid HMAC-SHA256 signature within 5-minute window -> 200 OK.
    let valid_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .header(ROX_INBOUND_TIMESTAMP_HEADER, now.to_string())
                .header(ROX_INBOUND_SIGNATURE_HEADER, format!("sha256={valid_sig}"))
                .body(Body::from(raw_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(valid_resp.status(), StatusCode::OK);
    let resp_bytes = axum::body::to_bytes(valid_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed_resp: InboundEmailResponse = serde_json::from_slice(&resp_bytes).unwrap();
    assert!(parsed_resp.accepted);
    assert!(!parsed_resp.deduplicated);
    assert_eq!(parsed_resp.recipient_account_id, bob_id);
    assert_eq!(store.messages_for_account(bob_id).len(), 1);

    // 7. Valid InternalOnly API key without HMAC headers -> 200 OK (and deduplicates the same Message-ID).
    let internal_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/inbound")
                .header("content-type", "application/json")
                .header(INTERNAL_API_KEY_HEADER, "test-internal-api-key")
                .body(Body::from(raw_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(internal_resp.status(), StatusCode::OK);
    let internal_bytes = axum::body::to_bytes(internal_resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let internal_parsed: InboundEmailResponse = serde_json::from_slice(&internal_bytes).unwrap();
    assert!(internal_parsed.accepted);
    assert!(internal_parsed.deduplicated);
    assert_eq!(store.messages_for_account(bob_id).len(), 1);
}

#[test]
fn t07_sanitize_html_strips_entity_encoded_schemes_and_style_and_form_tags() {
    let dirty = concat!(
        "<style>body { background: url(https://tracker.example/x); }</style>",
        "<p>Hello <b>Rox</b></p>",
        "<form action=\"https://phish.example/steal\"><input name=\"password\" /></form>",
        "<a href=\"&#106;avascript:alert(1)\">dec</a>",
        "<a href=\"&#x6A;avascript:alert(2)\">hex</a>",
        "<a href=\"&#0000106avascript&#58;alert(3)\">nosemi</a>",
        "<a href=\"java&#x09;script&colon;alert(4)\">tab</a>",
        "<a href=\"&#x76;bscript:msgbox(1)\">vbs</a>",
        "<a href=\"&#100;ata:text/html,&lt;script&gt;alert(5)&lt;/script&gt;\">data</a>",
        "<a href=\"https://rox.one/docs\">safe</a>",
    );

    let clean = sanitize_html(dirty);

    assert!(clean.contains("<p>Hello <b>Rox</b></p>"));
    assert!(clean.contains("<a href=\"https://rox.one/docs\">safe</a>"));
    assert!(!clean.contains("<style"));
    assert!(!clean.contains("tracker.example"));
    assert!(!clean.contains("<form"));
    assert!(!clean.contains("phish.example"));
    assert!(!clean.contains("&#106;"));
    assert!(!clean.contains("&#x6A;"));
    assert!(!clean.contains("&#0000106"));
    assert!(!clean.contains("java&#x09;script"));
    assert!(!clean.contains("&#x76;bscript"));
    assert!(!clean.contains("&#100;ata:"));
    assert!(clean.contains("<a>dec</a>"));
    assert!(clean.contains("<a>hex</a>"));
    assert!(clean.contains("<a>nosemi</a>"));
    assert!(clean.contains("<a>tab</a>"));
    assert!(clean.contains("<a>vbs</a>"));
    assert!(clean.contains("<a>data</a>"));
}

#[derive(Clone)]
struct StubSenderProvider {
    addresses: Vec<email_core::senders::SendAsAddress>,
}

impl email_core::senders::EmailSenderProvider for StubSenderProvider {
    fn send_as<'a>(
        &'a self,
        _link: &'a email_core::models::Link,
        _refresh: bool,
    ) -> email_core::senders::SendAsFuture<'a> {
        let addresses = self.addresses.clone();
        Box::pin(async move { Ok(addresses) })
    }
}

fn make_test_link(
    rox_id: &str,
    fusion_user_id: Uuid,
    email_address: &str,
    provider: email_core::models::UserProvider,
) -> email_core::models::Link {
    email_core::models::Link {
        id: Uuid::now_v7(),
        rox_id: rox_user_id::user_id::RoxUserIdStr::try_from(rox_id.to_owned()).unwrap(),
        fusionauth_user_id: fusion_user_id.to_string(),
        email_address: rox_user_id::email::EmailStr::try_from(email_address.to_owned()).unwrap(),
        provider,
        is_sync_active: true,
        is_primary: true,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

#[tokio::test]
async fn outbound_sender_if_rox_and_provider_wrapper_allow_owner_and_reject_blocked_or_foreign() {
    use crate::composition::api::RoxVerifiedSenderProvider;
    use email_core::{
        models::UserProvider,
        senders::{EmailSenderProvider, SendAsAddress},
    };

    assert!(is_rox_email_address("alice@rox.one"));
    assert!(is_rox_email_address("ALICE@ROX.ONE"));
    assert!(is_rox_email_address("Alice <alice@rox.one>"));
    assert!(is_rox_email_address("*@rox.one"));
    assert!(is_rox_email_address("ok@example.com, spoof@rox.one"));
    assert!(!is_rox_email_address("alice@example.com"));
    assert!(!is_rox_email_address("alice@rox.one.evil.example"));

    let (store, processor, alice_id, bob_id) = setup_two_mailboxes();
    let blocked_id = Uuid::now_v7();
    store.register_mailbox(InboundMailboxRecord::new(
        blocked_id,
        &MailboxHandle::parse("suspended-carol").unwrap(),
        true,
        true,
        true,
    ));

    let alice_fusion = Uuid::now_v7();
    let bob_fusion = Uuid::now_v7();
    let blocked_fusion = Uuid::now_v7();
    store.register_account_link(alice_id, "macro|alice@example.com", Some(alice_fusion));
    store.register_account_link(bob_id, "macro|bob@example.com", Some(bob_fusion));
    store.register_account_link(blocked_id, "macro|carol@example.com", Some(blocked_fusion));

    // Owner sending from active @rox.one succeeds.
    let ok_rox = processor
        .verify_outbound_sender_if_rox(
            "macro|alice@example.com",
            Some(alice_fusion),
            "alice@rox.one",
        )
        .await
        .unwrap();
    assert_eq!(ok_rox.unwrap().account_id, alice_id);

    // Non-@rox.one addresses pass through unconstrained.
    let ok_external = processor
        .verify_outbound_sender_if_rox(
            "macro|alice@example.com",
            Some(alice_fusion),
            "alice@example.com",
        )
        .await
        .unwrap();
    assert!(ok_external.is_none());

    // Foreign @rox.one handle is rejected (403).
    let foreign_err = processor
        .verify_outbound_sender_if_rox("macro|alice@example.com", Some(alice_fusion), "bob@rox.one")
        .await
        .unwrap_err();
    assert_eq!(foreign_err, InboundEmailError::SenderSpoofingDenied);
    assert_eq!(foreign_err.status_code(), StatusCode::FORBIDDEN);

    // Blocked/suspended @rox.one handle is rejected (403).
    let blocked_err = processor
        .verify_outbound_sender_if_rox(
            "macro|carol@example.com",
            Some(blocked_fusion),
            "suspended-carol@rox.one",
        )
        .await
        .unwrap_err();
    assert_eq!(blocked_err, InboundEmailError::SenderNotReady);
    assert_eq!(blocked_err.status_code(), StatusCode::FORBIDDEN);

    // Unlinked caller attempting @rox.one fails closed (403).
    let unlinked_err = processor
        .verify_outbound_sender_if_rox("macro|unlinked@example.com", None, "alice@rox.one")
        .await
        .unwrap_err();
    assert_eq!(unlinked_err, InboundEmailError::UnauthorizedSender);
    assert_eq!(unlinked_err.status_code(), StatusCode::FORBIDDEN);

    // RoxVerifiedSenderProvider filters foreign/blocked/unknown @rox.one aliases from Gmail send-as.
    let stub = StubSenderProvider {
        addresses: vec![
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from(
                    "alice@example.com".to_owned(),
                )
                .unwrap(),
                display_name: Some("Alice".to_owned()),
                verified: true,
            },
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from("alice@rox.one".to_owned())
                    .unwrap(),
                display_name: Some("Alice Rox".to_owned()),
                verified: true,
            },
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from("bob@rox.one".to_owned())
                    .unwrap(),
                display_name: Some("Bob Spoof".to_owned()),
                verified: true,
            },
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from(
                    "suspended-carol@rox.one".to_owned(),
                )
                .unwrap(),
                display_name: Some("Carol".to_owned()),
                verified: true,
            },
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from("ghost@rox.one".to_owned())
                    .unwrap(),
                display_name: None,
                verified: true,
            },
        ],
    };
    let wrapped = RoxVerifiedSenderProvider::new(stub, store.clone());

    let gmail_link = make_test_link(
        "macro|alice@example.com",
        alice_fusion,
        "alice@example.com",
        UserProvider::Gmail,
    );
    let filtered = wrapped.send_as(&gmail_link, true).await.unwrap();
    let allowed_emails: Vec<&str> = filtered
        .iter()
        .map(|addr| addr.email_address.0.as_ref())
        .collect();
    assert_eq!(allowed_emails, vec!["alice@example.com", "alice@rox.one"]);

    // Rox link owned by active Alice is verified; Rox link for suspended Carol or foreign handle fails closed.
    let alice_rox_link = make_test_link(
        "macro|alice@example.com",
        alice_fusion,
        "alice@rox.one",
        UserProvider::Rox,
    );
    let alice_rox_senders = wrapped.send_as(&alice_rox_link, true).await.unwrap();
    assert_eq!(alice_rox_senders.len(), 1);
    assert_eq!(
        alice_rox_senders[0].email_address.0.as_ref(),
        "alice@rox.one"
    );

    let carol_rox_link = make_test_link(
        "macro|carol@example.com",
        blocked_fusion,
        "suspended-carol@rox.one",
        UserProvider::Rox,
    );
    assert!(
        wrapped
            .send_as(&carol_rox_link, true)
            .await
            .unwrap()
            .is_empty()
    );

    let spoofed_rox_link = make_test_link(
        "macro|alice@example.com",
        alice_fusion,
        "bob@rox.one",
        UserProvider::Rox,
    );
    assert!(
        wrapped
            .send_as(&spoofed_rox_link, true)
            .await
            .unwrap()
            .is_empty()
    );
}

async fn connect_test_db() -> Option<sqlx::PgPool> {
    let database_url = std::env::var("DATABASE_URL").ok()?;
    Some(
        sqlx::PgPool::connect(&database_url)
            .await
            .expect("connect to DATABASE_URL"),
    )
}

async fn insert_pg_account_and_mailbox(
    pool: &sqlx::PgPool,
    account_id: Uuid,
    account_status: &str,
    handle: &str,
    mailbox_state: &str,
    inbound_ready: bool,
    outbound_ready: bool,
    profile_id: Option<&str>,
    rox_user_id: Option<Uuid>,
) {
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, $2, 'rox_pilot')")
        .bind(account_id)
        .bind(account_status)
        .execute(pool)
        .await
        .expect("insert test account");

    sqlx::query(
        r#"
        INSERT INTO rox_mailboxes (account_id, handle, state, inbound_ready, outbound_ready)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(account_id)
    .bind(handle)
    .bind(mailbox_state)
    .bind(inbound_ready)
    .bind(outbound_ready)
    .execute(pool)
    .await
    .expect("insert test rox_mailbox");

    if let Some(profile_id) = profile_id {
        sqlx::query(
            r#"
            INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
            VALUES ($1, $2, $3, TRUE)
            "#,
        )
        .bind(account_id)
        .bind(rox_user_id)
        .bind(profile_id)
        .execute(pool)
        .await
        .expect("insert test account_user_link");
    }
}

async fn cleanup_pg_fixtures(pool: &sqlx::PgPool, account_ids: &[Uuid], handles: &[&str]) {
    for &handle in handles {
        let _ = sqlx::query("DELETE FROM rox_inbound_deliveries WHERE recipient_handle = $1")
            .bind(handle)
            .execute(pool)
            .await;
    }
    for &account_id in account_ids {
        let _ = sqlx::query("DELETE FROM rox_mailboxes WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM account_user_links WHERE account_id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
        let _ = sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(account_id)
            .execute(pool)
            .await;
    }
}

#[tokio::test]
async fn pg_inbound_store_persists_and_deduplicates_across_two_replicas() {
    let Some(pool_a) = connect_test_db().await else {
        return;
    };
    let pool_b = connect_test_db()
        .await
        .expect("second replica pool must connect");

    let suffix = Uuid::new_v4().simple().to_string();
    let short = &suffix[..10];
    let bob_handle = format!("inbbob{short}");
    let suspended_handle = format!("inbsusp{short}");
    let bob_address = format!("{bob_handle}@rox.one");
    let suspended_address = format!("{suspended_handle}@rox.one");

    let bob_id = Uuid::now_v7();
    let suspended_id = Uuid::now_v7();

    insert_pg_account_and_mailbox(
        &pool_a,
        bob_id,
        "active",
        &bob_handle,
        "outbound_ready",
        true,
        true,
        None,
        None,
    )
    .await;
    insert_pg_account_and_mailbox(
        &pool_a,
        suspended_id,
        "suspended",
        &suspended_handle,
        "outbound_ready",
        true,
        true,
        None,
        None,
    )
    .await;

    let store_replica_a = Arc::new(PgInboundStore::new(pool_a.clone()));
    let store_replica_b = Arc::new(PgInboundStore::new(pool_b.clone()));
    let processor_a = InboundEmailProcessor::new(
        store_replica_a.clone(),
        store_replica_a,
        Some("replica-hmac-secret".to_owned()),
        Some("replica-internal-key".to_owned()),
    );
    let processor_b = InboundEmailProcessor::new(
        store_replica_b.clone(),
        store_replica_b,
        Some("replica-hmac-secret".to_owned()),
        Some("replica-internal-key".to_owned()),
    );

    let now = 1_760_000_500i64;
    let msg_id_1 = format!("<pg-m4-1-{short}@external.example>");
    let msg_id_2 = format!("<pg-m4-2-{short}@external.example>");

    // 1. Replica A persists the first delivery with sanitized HTML.
    let first = processor_a
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "sender@external.example".to_owned(),
                envelope_to: bob_address.clone(),
                message_id: msg_id_1.clone(),
                in_reply_to: None,
                references: vec![],
                subject: Some("Multi-replica hello".to_owned()),
                from_header: None,
                to_headers: vec![bob_address.clone()],
                text_body: Some("Hello across replicas".to_owned()),
                html_body: Some(
                    "<p onclick=\"evil()\">Safe<script>alert(1)</script></p>".to_owned(),
                ),
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now),
            },
            now,
        )
        .await
        .unwrap();

    assert!(first.accepted);
    assert!(!first.deduplicated);
    assert_eq!(first.recipient_account_id, bob_id);
    assert_eq!(first.recipient_address, bob_address);

    // 2. Replica B receives a duplicate webhook for the exact same (recipient_handle, message_id)
    //    and deduplicates idempotently via PostgreSQL ON CONFLICT DO NOTHING.
    let duplicate = processor_b
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "sender@external.example".to_owned(),
                envelope_to: bob_address.to_ascii_uppercase(),
                message_id: msg_id_1.trim_matches(['<', '>']).to_owned(),
                in_reply_to: None,
                references: vec![],
                subject: Some("Duplicate webhook payload".to_owned()),
                from_header: None,
                to_headers: vec![],
                text_body: Some("Should not overwrite".to_owned()),
                html_body: None,
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now + 15),
            },
            now + 15,
        )
        .await
        .unwrap();

    assert!(duplicate.accepted);
    assert!(duplicate.deduplicated);
    assert_eq!(duplicate.stored_message_id, first.stored_message_id);
    assert_eq!(duplicate.thread_id, first.thread_id);

    let persisted_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM rox_inbound_deliveries WHERE recipient_handle = $1",
    )
    .bind(&bob_handle)
    .fetch_one(&pool_a)
    .await
    .unwrap();
    assert_eq!(persisted_count, 1);

    let (stored_subject, stored_html): (String, Option<String>) = sqlx::query_as(
        "SELECT subject, sanitized_html_body FROM rox_inbound_deliveries WHERE id = $1",
    )
    .bind(first.stored_message_id)
    .fetch_one(&pool_b)
    .await
    .unwrap();
    assert_eq!(stored_subject, "Multi-replica hello");
    let clean_html = stored_html.expect("sanitized_html_body persisted");
    assert!(clean_html.contains("<p>Safe</p>"));
    assert!(!clean_html.contains("<script"));
    assert!(!clean_html.contains("onclick"));

    // 3. Reply delivered to Replica B threads onto the original root message persisted by Replica A.
    let reply = processor_b
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "sender@external.example".to_owned(),
                envelope_to: bob_address.clone(),
                message_id: msg_id_2,
                in_reply_to: Some(msg_id_1),
                references: vec![],
                subject: Some("Re: Multi-replica hello".to_owned()),
                from_header: None,
                to_headers: vec![],
                text_body: Some("Follow-up".to_owned()),
                html_body: None,
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now + 30),
            },
            now + 30,
        )
        .await
        .unwrap();
    assert!(!reply.deduplicated);
    assert_eq!(reply.thread_id, first.thread_id);

    // 4. Suspended account is rejected fail-closed even if rox_mailboxes.state is outbound_ready.
    let suspended_err = processor_a
        .process_inbound(
            InboundEmailPayload {
                envelope_from: "sender@external.example".to_owned(),
                envelope_to: suspended_address,
                message_id: format!("<pg-m4-susp-{short}@external.example>"),
                in_reply_to: None,
                references: vec![],
                subject: Some("Should be blocked".to_owned()),
                from_header: None,
                to_headers: vec![],
                text_body: Some("Nope".to_owned()),
                html_body: None,
                raw_mime: None,
                attachments: vec![],
                received_at_unix: Some(now + 40),
            },
            now + 40,
        )
        .await
        .unwrap_err();
    assert_eq!(suspended_err, InboundEmailError::RecipientBlocked);
    assert_eq!(suspended_err.status_code(), StatusCode::FORBIDDEN);

    cleanup_pg_fixtures(
        &pool_a,
        &[bob_id, suspended_id],
        &[&bob_handle, &suspended_handle],
    )
    .await;
}

#[tokio::test]
async fn pg_outbound_sender_verification_allows_active_owner_and_rejects_suspended_or_foreign() {
    use crate::composition::api::RoxVerifiedSenderProvider;
    use crate::outbound::rox_provisioning::{
        RoxOutboundSenderError, verify_pg_outbound_sender_if_rox,
    };
    use email_core::{
        models::UserProvider,
        senders::{EmailSenderProvider, SendAsAddress},
    };

    let Some(pool) = connect_test_db().await else {
        return;
    };

    let suffix = Uuid::new_v4().simple().to_string();
    let short = &suffix[..10];
    let alice_handle = format!("outalice{short}");
    let bob_handle = format!("outbob{short}");
    let carol_handle = format!("outcarol{short}");
    let dave_handle = format!("outdave{short}");

    let alice_addr = format!("{alice_handle}@rox.one");
    let bob_addr = format!("{bob_handle}@rox.one");
    let carol_addr = format!("{carol_handle}@rox.one");
    let dave_addr = format!("{dave_handle}@rox.one");

    let alice_profile = format!("macro|pg-alice-{short}@example.com");
    let bob_profile = format!("macro|pg-bob-{short}@example.com");
    let carol_profile = format!("macro|pg-carol-{short}@example.com");
    let dave_profile = format!("macro|pg-dave-{short}@example.com");
    let unlinked_profile = format!("macro|pg-unlinked-{short}@example.com");

    let alice_id = Uuid::now_v7();
    let bob_id = Uuid::now_v7();
    let carol_id = Uuid::now_v7();
    let dave_id = Uuid::now_v7();

    let alice_fusion = Uuid::now_v7();
    let bob_fusion = Uuid::now_v7();
    let carol_fusion = Uuid::now_v7();
    let dave_fusion = Uuid::now_v7();

    insert_pg_account_and_mailbox(
        &pool,
        alice_id,
        "active",
        &alice_handle,
        "outbound_ready",
        true,
        true,
        Some(&alice_profile),
        Some(alice_fusion),
    )
    .await;
    insert_pg_account_and_mailbox(
        &pool,
        bob_id,
        "active",
        &bob_handle,
        "outbound_ready",
        true,
        true,
        Some(&bob_profile),
        Some(bob_fusion),
    )
    .await;
    // Suspended account whose mailbox row still reads outbound_ready -> must be rejected!
    insert_pg_account_and_mailbox(
        &pool,
        carol_id,
        "suspended",
        &carol_handle,
        "outbound_ready",
        true,
        true,
        Some(&carol_profile),
        Some(carol_fusion),
    )
    .await;
    // Active account whose mailbox row is blocked -> must be rejected!
    insert_pg_account_and_mailbox(
        &pool,
        dave_id,
        "active",
        &dave_handle,
        "blocked",
        false,
        false,
        Some(&dave_profile),
        Some(dave_fusion),
    )
    .await;

    let pg_store = Arc::new(PgInboundStore::new(pool.clone()));
    let processor = InboundEmailProcessor::new(pg_store.clone(), pg_store.clone(), None, None);

    // 1. Active owner allowed on HTTP/domain processor and worker PG verifier.
    let alice_ok = processor
        .verify_outbound_sender_if_rox(&alice_profile, Some(alice_fusion), &alice_addr)
        .await
        .unwrap()
        .expect("active owner @rox.one must be verified");
    assert_eq!(alice_ok.account_id, alice_id);
    assert!(
        verify_pg_outbound_sender_if_rox(&pool, &alice_profile, Some(alice_fusion), &alice_addr)
            .await
            .unwrap()
            .is_some()
    );

    // 2. Non-@rox.one address passes through unconstrained.
    assert!(
        processor
            .verify_outbound_sender_if_rox(
                &alice_profile,
                Some(alice_fusion),
                "alice@external.example",
            )
            .await
            .unwrap()
            .is_none()
    );

    // 3. Foreign @rox.one handle rejected (Alice spoofing Bob).
    let foreign_err = processor
        .verify_outbound_sender_if_rox(&alice_profile, Some(alice_fusion), &bob_addr)
        .await
        .unwrap_err();
    assert_eq!(foreign_err, InboundEmailError::SenderSpoofingDenied);
    assert_eq!(
        verify_pg_outbound_sender_if_rox(&pool, &alice_profile, Some(alice_fusion), &bob_addr)
            .await
            .unwrap_err(),
        RoxOutboundSenderError::SenderSpoofingDenied
    );

    // 4. Suspended account rejected fail-closed.
    let suspended_err = processor
        .verify_outbound_sender_if_rox(&carol_profile, Some(carol_fusion), &carol_addr)
        .await
        .unwrap_err();
    assert_eq!(suspended_err, InboundEmailError::SenderNotReady);
    assert_eq!(
        verify_pg_outbound_sender_if_rox(&pool, &carol_profile, Some(carol_fusion), &carol_addr)
            .await
            .unwrap_err(),
        RoxOutboundSenderError::SenderNotReady
    );

    // 5. Blocked mailbox rejected fail-closed.
    let blocked_err = processor
        .verify_outbound_sender_if_rox(&dave_profile, Some(dave_fusion), &dave_addr)
        .await
        .unwrap_err();
    assert_eq!(blocked_err, InboundEmailError::SenderNotReady);

    // 6. Unlinked caller attempting @rox.one fails closed.
    let unlinked_err = processor
        .verify_outbound_sender_if_rox(&unlinked_profile, None, &alice_addr)
        .await
        .unwrap_err();
    assert_eq!(unlinked_err, InboundEmailError::UnauthorizedSender);

    // 7. RoxVerifiedSenderProvider backed by PgInboundStore allows only active owner's @rox.one.
    let stub = StubSenderProvider {
        addresses: vec![
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from(alice_addr.clone()).unwrap(),
                display_name: None,
                verified: true,
            },
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from(bob_addr.clone()).unwrap(),
                display_name: None,
                verified: true,
            },
            SendAsAddress {
                email_address: rox_user_id::email::EmailStr::try_from(carol_addr.clone()).unwrap(),
                display_name: None,
                verified: true,
            },
        ],
    };
    let wrapped = RoxVerifiedSenderProvider::new(stub, pg_store);
    let alice_gmail_link = make_test_link(
        &alice_profile,
        alice_fusion,
        "alice@example.com",
        UserProvider::Gmail,
    );
    let allowed = wrapped.send_as(&alice_gmail_link, true).await.unwrap();
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].email_address.0.as_ref(), alice_addr);

    let carol_rox_link =
        make_test_link(&carol_profile, carol_fusion, &carol_addr, UserProvider::Rox);
    assert!(
        wrapped
            .send_as(&carol_rox_link, true)
            .await
            .unwrap()
            .is_empty()
    );

    cleanup_pg_fixtures(
        &pool,
        &[alice_id, bob_id, carol_id, dave_id],
        &[&alice_handle, &bob_handle, &carol_handle, &dave_handle],
    )
    .await;
}

fn payload_of(raw_mime: String) -> InboundEmailPayload {
    InboundEmailPayload {
        envelope_from: "someone@example.com".to_owned(),
        envelope_to: "bob@rox.one".to_owned(),
        message_id: "<raw@example.com>".to_owned(),
        in_reply_to: None,
        references: vec![],
        subject: None,
        from_header: None,
        to_headers: vec![],
        text_body: None,
        html_body: None,
        raw_mime: Some(raw_mime),
        attachments: vec![],
        received_at_unix: None,
    }
}

async fn delivered(payload: InboundEmailPayload) -> StoredInboundMessage {
    let (store, processor, _, bob_id) = setup_two_mailboxes();
    processor
        .process_inbound(payload, 1_760_000_000)
        .await
        .unwrap();
    store.messages_for_account(bob_id).remove(0)
}

#[tokio::test]
async fn raw_mail_is_stored_decoded() {
    // The subject and text are "Привет", the HTML is windows-1251, and the
    // file holds "file" and is named "кот.txt".
    let message = delivered(payload_of(
        concat!(
            "Subject: =?UTF-8?B?0J/RgNC40LLQtdGC?=\r\n",
            "Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n",
            "--b\r\n",
            "Content-Type: multipart/alternative; boundary=\"c\"\r\n\r\n",
            "--c\r\n",
            "Content-Type: text/plain; charset=utf-8\r\n",
            "Content-Transfer-Encoding: base64\r\n\r\n",
            "0J/RgNC40LLQtdGC\r\n",
            "--c\r\n",
            "Content-Type: text/html; charset=windows-1251\r\n",
            "Content-Transfer-Encoding: quoted-printable\r\n\r\n",
            "<p>=CF=F0=E8=E2=E5=F2=\r\n!</p><script>x()</script>\r\n",
            "--c--\r\n",
            "--b\r\n",
            "Content-Type: text/plain\r\n",
            "Content-Disposition: attachment; filename*=UTF-8''%D0%BA%D0%BE%D1%82.txt\r\n",
            "Content-Transfer-Encoding: base64\r\n\r\n",
            "ZmlsZQ==\r\n",
            "--b--\r\n",
        )
        .to_owned(),
    ))
    .await;
    assert_eq!(message.subject, "Привет");
    assert_eq!(message.text_body.as_deref(), Some("Привет"));
    assert_eq!(message.html_body.as_deref(), Some("<p>Привет!</p>"));
    let [file] = message.attachments.as_slice() else {
        panic!("one attachment: {:?}", message.attachments);
    };
    assert_eq!((file.filename.as_str(), file.size_bytes), ("кот.txt", 4));
    assert!(!file.is_inline);
}

#[tokio::test]
async fn a_subject_copied_from_the_header_is_decoded() {
    let mut payload = payload_of("\r\ntext".to_owned());
    payload.subject = Some("=?UTF-8?B?0J/RgNC40LLQtdGC?=".to_owned());
    assert_eq!(delivered(payload).await.subject, "Привет");
}

#[tokio::test]
async fn a_nul_character_does_not_reach_storage() {
    // The base64 body is "a\0b".
    let mut payload = payload_of("Content-Transfer-Encoding: base64\r\n\r\nYQBi\r\n".to_owned());
    payload.html_body = Some("<p>c\0d</p>".to_owned());
    let message = delivered(payload).await;
    assert_eq!(message.text_body.as_deref(), Some("ab"));
    assert_eq!(message.html_body.as_deref(), Some("<p>cd</p>"));
}

#[tokio::test]
async fn a_body_with_a_broken_encoding_is_kept() {
    let message = delivered(payload_of(
        "Content-Transfer-Encoding: base64\r\n\r\nplain, not base64!\r\n".to_owned(),
    ))
    .await;
    assert_eq!(message.text_body.as_deref(), Some("plain, not base64!"));
}

/// The payload is a string, so its bytes are UTF-8 even where the letter names
/// another charset or none.
#[tokio::test]
async fn text_that_was_not_encoded_is_kept() {
    for charset in ["", "; charset=windows-1251", "; charset=us-ascii"] {
        let raw = format!("Content-Type: text/plain{charset}\r\n\r\nПривет\r\n");
        let message = delivered(payload_of(raw)).await;
        assert_eq!(message.text_body.as_deref(), Some("Привет"), "{charset}");
    }
    let unnamed = "Content-Transfer-Encoding: base64\r\n\r\n0J/RgNC40LLQtdGC\r\n";
    let message = delivered(payload_of(unnamed.to_owned())).await;
    assert_eq!(message.text_body.as_deref(), Some("Привет"));
}

#[test]
fn a_letter_too_costly_to_parse_is_kept_as_its_source() {
    let nested: String = (0..20_000)
        .map(|level| format!("Content-Type: multipart/mixed; boundary={level}\n\n--{level}\n"))
        .collect();
    let flat =
        "Content-Type: multipart/mixed; boundary=b\n\n".to_owned() + &"--b\n\nx\n".repeat(100_000);
    let words = format!("Subject: {}\n\ntext", "=?".repeat(500_000));
    for source in [nested, flat, words] {
        let parsed = parse_safe_mime(&source).unwrap();
        assert_eq!(parsed.text_body, Some(source));
    }

    let dump = "\n".to_owned() + &"-- a removed line\n".repeat(2_000);
    assert_ne!(parse_safe_mime(&dump).unwrap().text_body, Some(dump));
}
