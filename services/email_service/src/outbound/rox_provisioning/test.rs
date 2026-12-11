use super::*;
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    routing::post,
};

#[tokio::test]
async fn provisions_through_the_existing_contract_with_bearer_auth() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route(
        "/api/provision",
        post(|headers: HeaderMap| async move {
            assert_eq!(
                headers
                    .get(axum::http::header::AUTHORIZATION)
                    .and_then(|value| value.to_str().ok()),
                Some("Bearer loopback-rox-token")
            );
            Json(serde_json::json!({
                "address": "ada@example.com",
                "username": "ada@example.com",
                "password": "loopback-only-password",
                "jmapUrl": "http://127.0.0.1/jmap"
            }))
        }),
    );
    let server = tokio::spawn(axum::serve(listener, app).into_future());

    let mailbox = RoxMailboxProvisioner::new(
        reqwest::Url::parse(&format!("{origin}/api/provision")).unwrap(),
    )
    .provision("loopback-rox-token")
    .await
    .unwrap();

    assert_eq!(mailbox.address, "ada@example.com");
    assert_eq!(mailbox.username, "ada@example.com");
    assert_eq!(mailbox.jmap_url, "http://127.0.0.1/jmap");
    assert_eq!(mailbox.password(), "loopback-only-password");
    let debug_output = format!("{mailbox:?}");
    assert!(!debug_output.contains("loopback-only-password"));
    assert!(debug_output.contains("[REDACTED]"));
    server.abort();
}

#[tokio::test]
async fn unauthorized_response_does_not_read_or_expose_a_body() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route(
        "/api/provision",
        post(|| async {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"password": "must-not-be-read"})),
            )
        }),
    );
    let server = tokio::spawn(axum::serve(listener, app).into_future());

    let error = match RoxMailboxProvisioner::new(
        reqwest::Url::parse(&format!("{origin}/api/provision")).unwrap(),
    )
    .provision("loopback-rox-token")
    .await
    {
        Err(error) => error,
        Ok(_) => panic!("unauthorized provisioning unexpectedly succeeded"),
    };

    assert!(matches!(error, RoxProvisioningError::Unauthorized));
    assert!(!error.to_string().contains("must-not-be-read"));
    server.abort();
}

#[tokio::test]
async fn t07_handle_conflict_marks_blocked_and_never_attaches_foreign_mailbox() {
    let foreign_owner_id = Uuid::now_v7();
    let requester_account_id = Uuid::now_v7();
    let historical_requester_id = Uuid::now_v7();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route(
        "/api/provision",
        post(move |Json(body): Json<serde_json::Value>| async move {
            let requested_handle = body["handle"].as_str().unwrap_or_default();
            if requested_handle == "alice" {
                (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({
                        "ownerAccountId": foreign_owner_id,
                        "ownerKind": "account"
                    })),
                )
            } else {
                (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({
                        "ownerKind": "historical"
                    })),
                )
            }
        }),
    );
    let server = tokio::spawn(axum::serve(listener, app).into_future());

    let store = InMemoryRoxMailboxStore::new();
    let provisioner = RoxMailboxProvisioner::new(
        reqwest::Url::parse(&format!("{origin}/api/provision")).unwrap(),
    );

    // 1. 409 Conflict owned by a different account must mark requester blocked and never attach.
    let alice_handle = MailboxHandle::parse("alice").unwrap();
    let error = provisioner
        .provision_for_account(
            &store,
            requester_account_id,
            &alice_handle,
            "loopback-rox-token",
            None,
        )
        .await
        .expect_err("foreign 409 conflict must not attach mailbox");

    assert!(matches!(
        error,
        RoxProvisioningError::ForeignMailboxConflict
    ));
    let blocked = store
        .snapshot_by_account(requester_account_id)
        .expect("conflict must record blocked state in rox_mailboxes");
    assert_eq!(blocked.state, RoxMailboxState::Blocked);
    assert!(!blocked.inbound_ready);
    assert!(!blocked.outbound_ready);
    assert!(!blocked.accepts_inbound());
    assert!(!blocked.allows_outbound());

    // 2. 409 Conflict owned by a historical/service address also transitions to blocked.
    let legacy_handle = MailboxHandle::parse("legacy-user").unwrap();
    let historical_err = provisioner
        .provision_for_account(
            &store,
            historical_requester_id,
            &legacy_handle,
            "loopback-rox-token",
            None,
        )
        .await
        .expect_err("historical 409 conflict must not attach mailbox");
    assert!(matches!(
        historical_err,
        RoxProvisioningError::ForeignMailboxConflict
    ));
    let blocked_hist = store
        .snapshot_by_account(historical_requester_id)
        .expect("historical conflict must record blocked state");
    assert_eq!(blocked_hist.state, RoxMailboxState::Blocked);
    assert!(!blocked_hist.inbound_ready);
    assert!(!blocked_hist.outbound_ready);

    // 3. Another account trying to claim an already-owned handle in local store is rejected
    // without modifying the existing owner's record.
    let bob_account = Uuid::now_v7();
    let bob_handle = MailboxHandle::parse("bob").unwrap();
    store
        .upsert_state(
            bob_account,
            &bob_handle,
            RoxMailboxState::OutboundReady,
            true,
            true,
        )
        .await
        .unwrap();

    let intruder_account = Uuid::now_v7();
    let intruder_err = provisioner
        .provision_for_account(
            &store,
            intruder_account,
            &bob_handle,
            "loopback-rox-token",
            None,
        )
        .await
        .expect_err("cannot steal locally owned handle");
    assert!(matches!(
        intruder_err,
        RoxProvisioningError::ForeignMailboxConflict
    ));
    let bob_status = store.snapshot_by_account(bob_account).unwrap();
    assert_eq!(bob_status.state, RoxMailboxState::OutboundReady);
    assert!(bob_status.inbound_ready);
    assert!(bob_status.outbound_ready);

    server.abort();
}

#[tokio::test]
async fn rejects_untrusted_cleartext_and_unverified_endpoints_before_sending_token() {
    let cases = [
        ("http://mail.rox.one/api/provision", true),
        ("https://evil.example/api/provision", true),
        ("https://mail.rox.one.evil.example/api/provision", true),
        ("https://user:pass@mail.rox.one/api/provision", true),
        ("https://mail.rox.one/api/provision", false),
    ];

    for (raw_url, verified) in cases {
        let url = reqwest::Url::parse(raw_url).unwrap();
        let provisioner = RoxMailboxProvisioner::new(url)
            .with_allow_loopback(false)
            .with_host_verified(verified);
        let err = provisioner
            .provision("must-never-leave-process")
            .await
            .expect_err(raw_url);
        assert!(
            matches!(err, RoxProvisioningError::UntrustedEndpoint),
            "expected UntrustedEndpoint for {raw_url} (verified={verified}), got {err:?}"
        );
    }

    let trusted = RoxMailboxProvisioner::production_verified(true).unwrap();
    assert!(trusted.validate_endpoint().is_ok());

    let unverified_prod = RoxMailboxProvisioner::production_verified(false).unwrap();
    assert!(matches!(
        unverified_prod.validate_endpoint(),
        Err(RoxProvisioningError::UntrustedEndpoint)
    ));
}

#[tokio::test]
async fn connecting_rox_mailbox_preserves_existing_primary_gmail_or_outlook() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route(
        "/api/provision",
        post(|Json(body): Json<serde_json::Value>| async move {
            let address = body["address"].as_str().unwrap().to_owned();
            let account_id = body["accountId"].as_str().unwrap().to_owned();
            Json(serde_json::json!({
                "address": address,
                "username": address,
                "password": "ephemeral-jmap-secret",
                "jmapUrl": "http://127.0.0.1/jmap",
                "ownerAccountId": account_id,
                "inboundReady": true,
                "outboundReady": true
            }))
        }),
    );
    let server = tokio::spawn(axum::serve(listener, app).into_future());

    let store = InMemoryRoxMailboxStore::new();
    let provisioner = RoxMailboxProvisioner::new(
        reqwest::Url::parse(&format!("{origin}/api/provision")).unwrap(),
    );

    let gmail_primary = PrimaryMailboxSelection {
        provider: PrimaryMailboxProvider::Gmail,
        address: "user@gmail.example".to_owned(),
    };
    let alice_id = Uuid::now_v7();
    let alice_handle = MailboxHandle::parse("alice").unwrap();
    let alice_outcome = provisioner
        .provision_for_account(
            &store,
            alice_id,
            &alice_handle,
            "loopback-token",
            Some(&gmail_primary),
        )
        .await
        .unwrap();
    assert_eq!(alice_outcome.primary_mailbox, gmail_primary);
    assert_eq!(alice_outcome.status.state, RoxMailboxState::OutboundReady);
    assert!(!alice_outcome.status.forwarding_only);

    let outlook_primary = PrimaryMailboxSelection {
        provider: PrimaryMailboxProvider::Outlook,
        address: "user@outlook.example".to_owned(),
    };
    let bob_id = Uuid::now_v7();
    let bob_handle = MailboxHandle::parse("bob").unwrap();
    let bob_outcome = provisioner
        .provision_for_account(
            &store,
            bob_id,
            &bob_handle,
            "loopback-token",
            Some(&outlook_primary),
        )
        .await
        .unwrap();
    assert_eq!(bob_outcome.primary_mailbox, outlook_primary);

    let carol_id = Uuid::now_v7();
    let carol_handle = MailboxHandle::parse("carol").unwrap();
    let carol_outcome = provisioner
        .provision_for_account(&store, carol_id, &carol_handle, "loopback-token", None)
        .await
        .unwrap();
    assert_eq!(
        carol_outcome.primary_mailbox,
        PrimaryMailboxSelection {
            provider: PrimaryMailboxProvider::Rox,
            address: format!("carol@{ROX_MAIL_DOMAIN}"),
        }
    );

    server.abort();
}

#[tokio::test]
async fn mailbox_state_round_trip_and_strict_handle_lookup_without_catch_all() {
    for (state, raw) in [
        (RoxMailboxState::Reserved, "reserved"),
        (RoxMailboxState::InboundReady, "inbound_ready"),
        (RoxMailboxState::OutboundReady, "outbound_ready"),
        (RoxMailboxState::NeedsSetup, "needs_setup"),
        (RoxMailboxState::Blocked, "blocked"),
    ] {
        assert_eq!(state.as_str(), raw);
        assert_eq!(RoxMailboxState::parse_db(raw).unwrap(), state);
    }
    assert!(matches!(
        RoxMailboxState::parse_db("catch_all"),
        Err(RoxProvisioningError::InvalidState)
    ));

    let store = InMemoryRoxMailboxStore::new();
    let account_id = Uuid::now_v7();
    let handle = MailboxHandle::parse("dana").unwrap();
    let status = store
        .upsert_state(
            account_id,
            &handle,
            RoxMailboxState::InboundReady,
            true,
            false,
        )
        .await
        .unwrap();
    assert!(status.forwarding_only);
    assert!(status.accepts_inbound());
    assert!(!status.allows_outbound());

    assert_eq!(
        store.get_by_handle("DANA").await.unwrap(),
        Some(status.clone())
    );
    for forbidden in ["*", "postmaster", "admin", "nobody", "dana@rox.one", ""] {
        assert!(
            store.get_by_handle(forbidden).await.unwrap().is_none(),
            "lookup must not resolve {forbidden:?}"
        );
    }
}
