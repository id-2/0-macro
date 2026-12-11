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
    assert_eq!(bob_messages[0].attachments[0].content_type, "application/pdf");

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
        .process_inbound(make_payload("nobody@rox.one", "<u1b@external.example>"), now)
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
            .process_inbound(
                make_payload(forbidden_target, "<u4@external.example>"),
                now,
            )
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
