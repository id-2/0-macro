//! Verification suite for RX-06: Team creation with `@handle`, v2 encrypted
//! invite links (`https://rox.one/@handle/join/<code>`), `POST /public/invites/exchange`,
//! unified v2 + legacy revocation, serialized last-use races, and Team join applications
//! (tests T08 & T09).

use std::{
    sync::{Arc, Barrier},
    thread,
};

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use chrono::{Duration, Utc};
use serde_json::{Value, json};
use teams::{
    domain::{
        model::{CreateTeamError, TeamRole, TeamVisibility, is_generic_email_domain},
        team_service::{
            applications::{
                InMemoryTeamApplicationsEngine, TeamJoinApplicationError, TeamJoinApplicationStatus,
            },
            invite_link_v2::{
                ExchangeInviteRequest, INVITE_INTENT_TTL_SECS, InMemoryInviteLinkV2Engine,
                InviteExchangeError, InviteExchangeService, InviteLinkV2CryptoError,
                InviteLinkV2Keyring, InviteLinkV2KeyringError, InviteRedeemError,
                InviteRedeemOutcome, TEAM_BASE_QUOTA_BYTES,
                TEAM_INVITE_V2_ALLOW_EPHEMERAL_KEYS_ENV, TEAM_INVITE_V2_ENC_KEY_ENV,
                TEAM_INVITE_V2_HMAC_KEY_ENV, format_v2_invite_url,
            },
        },
    },
    inbound::axum_router::invite_link_v2::{PublicInvitesRouterState, public_invites_full_router},
    outbound::pg_invite_link_v2::PgInviteLinkV2Store,
};
use tower::ServiceExt;
use uuid::Uuid;

fn test_keyring() -> InviteLinkV2Keyring {
    InviteLinkV2Keyring::new([0x11; 32], [0x22; 32])
}

async fn send_exchange(
    engine: Arc<InMemoryInviteLinkV2Engine>,
    body: Value,
) -> (StatusCode, Value) {
    let router: axum::Router =
        public_invites_full_router(PublicInvitesRouterState { service: engine });
    let request = Request::builder()
        .method("POST")
        .uri("/public/invites/exchange")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("build exchange request");

    let response = router.oneshot(request).await.expect("exchange response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read body");
    let json_body: Value = serde_json::from_slice(&bytes).expect("parse json body");
    (status, json_body)
}

#[test]
fn t08_team_creation_is_idempotent_and_get_preview_never_joins_or_bills() {
    let engine = InMemoryInviteLinkV2Engine::new(test_keyring());
    let owner = Uuid::now_v7();
    let visitor = Uuid::now_v7();
    let now = Utc::now();

    // `rox.one` must never be treated as a corporate auto-join domain.
    assert!(is_generic_email_domain("rox.one"));
    assert!(is_generic_email_domain("ROX.ONE"));

    // Reserved or invalid handles are rejected via MailboxHandle::parse_normalized.
    assert!(matches!(
        engine.create_team_idempotent("idem-bad-1", owner, "Acme", "docs", None, None, now),
        Err(CreateTeamError::InvalidHandle(_))
    ));
    assert!(matches!(
        engine.create_team_idempotent("idem-bad-2", owner, "Acme", "..bad", None, None, now),
        Err(CreateTeamError::InvalidHandle(_))
    ));
    // Negative storage contribution cap is rejected.
    assert!(matches!(
        engine.create_team_idempotent(
            "idem-bad-3",
            owner,
            "Acme",
            "acme-team",
            None,
            Some(-1),
            now
        ),
        Err(CreateTeamError::InvalidStorageContribution(-1))
    ));

    // First creation binds normalized `@handle`, private profile, 10 GB base quota,
    // 0 default storage contribution, generation-1 v2 invite, and one outbox event.
    let first = engine
        .create_team_idempotent(
            "idem-create-1",
            owner,
            "Acme Labs",
            "  Acme.Labs  ",
            None,
            None,
            now,
        )
        .expect("create team");
    assert_eq!(first.handle, "acme.labs");
    assert_eq!(first.visibility, TeamVisibility::Private);
    assert_eq!(first.base_quota_bytes, TEAM_BASE_QUOTA_BYTES);
    assert_eq!(first.storage_contribution_cap_bytes, 0);
    assert_eq!(first.initial_invite.generation, 1);
    assert_eq!(
        first.initial_invite.url,
        format_v2_invite_url("acme.labs", &first.initial_invite.code)
    );
    assert!(
        first
            .initial_invite
            .url
            .starts_with("https://rox.one/@acme.labs/join/")
    );

    // Retrying with the same idempotency key is strictly idempotent.
    let retry = engine
        .create_team_idempotent(
            "idem-create-1",
            owner,
            "Acme Labs",
            "acme.labs",
            None,
            None,
            now,
        )
        .expect("idempotent retry");
    assert_eq!(retry.team_id, first.team_id);
    assert_eq!(retry.handle, first.handle);
    assert_eq!(retry.initial_invite.id, first.initial_invite.id);
    assert_eq!(retry.initial_invite.code, first.initial_invite.code);
    assert_eq!(retry.outbox_event_id, first.outbox_event_id);
    assert_eq!(engine.outbox_events_for_team(first.team_id).len(), 1);
    assert_eq!(engine.member_count(first.team_id), 1);
    assert_eq!(engine.billed_seat_count(first.team_id), 0);

    // Another account cannot claim the same handle.
    let other_owner = Uuid::now_v7();
    assert!(matches!(
        engine.create_team_idempotent(
            "idem-other",
            other_owner,
            "Other",
            "ACME.LABS",
            None,
            None,
            now
        ),
        Err(CreateTeamError::HandleTaken)
    ));

    // GET / bot unfurl preview NEVER joins, NEVER increments uses_count, NEVER bills.
    for _ in 0..5 {
        let preview = engine
            .preview_get_link("v2", Some("acme.labs"), &first.initial_invite.code, now)
            .expect("preview succeeds");
        assert_eq!(preview.team_id, first.team_id);
        assert_eq!(preview.team_name, "Acme Labs");
    }
    assert_eq!(engine.member_count(first.team_id), 1);
    assert_eq!(engine.billed_seat_count(first.team_id), 0);
    assert_eq!(engine.link_uses_count(first.initial_invite.id), 0);

    // Exchanging link -> opaque 15-minute intentToken ALSO never joins or bills.
    let exchanged = engine
        .exchange_invite_to_intent_at(
            &ExchangeInviteRequest {
                format: "v2".to_owned(),
                handle: Some("acme.labs".to_owned()),
                code: first.initial_invite.code.clone(),
            },
            now,
        )
        .expect("exchange succeeds");
    assert_ne!(exchanged.intent_token, first.initial_invite.code);
    assert_eq!(
        exchanged.expires_at,
        now + Duration::seconds(INVITE_INTENT_TTL_SECS)
    );
    assert_eq!(engine.member_count(first.team_id), 1);
    assert_eq!(engine.billed_seat_count(first.team_id), 0);
    assert_eq!(engine.link_uses_count(first.initial_invite.id), 0);

    // Only explicit authenticated POST redemption joins and increments uses_count / seats.
    let redeemed = engine
        .redeem_intent(
            &exchanged.intent_token,
            visitor,
            now + Duration::seconds(30),
        )
        .expect("explicit POST redeem joins");
    assert_eq!(
        redeemed,
        InviteRedeemOutcome::Joined {
            team_id: first.team_id,
            account_id: visitor,
            uses_count: 1,
        }
    );
    assert_eq!(engine.member_count(first.team_id), 2);
    assert_eq!(engine.billed_seat_count(first.team_id), 1);
    assert_eq!(engine.link_uses_count(first.initial_invite.id), 1);

    // Single-use intentToken cannot be replayed.
    assert_eq!(
        engine.redeem_intent(
            &exchanged.intent_token,
            Uuid::now_v7(),
            now + Duration::seconds(31)
        ),
        Err(InviteRedeemError::IntentAlreadyConsumed)
    );
}

#[tokio::test]
async fn t09_revocation_of_both_formats_handle_mismatch_expiry_and_last_use_race() {
    let engine = Arc::new(InMemoryInviteLinkV2Engine::new(test_keyring()));
    let owner = Uuid::now_v7();
    let now = Utc::now();

    let created = engine
        .create_team_idempotent("idem-t09", owner, "Rocket", "rocket-hq", None, None, now)
        .expect("create team");
    let team_id = created.team_id;
    let legacy_code = Uuid::new_v4().to_string();
    engine.register_legacy_link(team_id, &legacy_code);

    // 1. HTTP contract checks on POST /public/invites/exchange.
    let (status, body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-hq",
            "code": created.initial_invite.code,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["intentToken"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(body["expiresAt"].as_str().is_some());

    // Invalid format -> 400 Bad Request ("invalid").
    let (status, body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v99",
            "handle": "rocket-hq",
            "code": created.initial_invite.code,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid");

    // Unknown code -> 404 Not Found ("invalid").
    let (status, body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-hq",
            "code": "nonexistent-secret-code",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "invalid");

    // Handle mismatch -> 403 Forbidden ("handle_mismatch").
    let (status, body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "other-team",
            "code": created.initial_invite.code,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "handle_mismatch");

    // Legacy link works prior to revocation.
    let (status, _) = send_exchange(
        engine.clone(),
        json!({
            "format": "legacy",
            "code": legacy_code,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 2. Unified revocation immediately blocks BOTH v2 and legacy with 410 Gone ("revoked").
    engine.revoke_all_team_links(team_id, now);
    let (v2_status, v2_body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-hq",
            "code": created.initial_invite.code,
        }),
    )
    .await;
    assert_eq!(v2_status, StatusCode::GONE);
    assert_eq!(v2_body["code"], "revoked");

    let (legacy_status, legacy_body) = send_exchange(
        engine.clone(),
        json!({
            "format": "legacy",
            "code": legacy_code,
        }),
    )
    .await;
    assert_eq!(legacy_status, StatusCode::GONE);
    assert_eq!(legacy_body["code"], "revoked");

    // 3. Expiry returns 409 Conflict ("expired").
    let expired_link = engine
        .mint_or_rotate_v2_link(
            team_id,
            owner,
            Some(5),
            Some(now - Duration::seconds(1)),
            now,
        )
        .expect("mint expired link");
    let (exp_status, exp_body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-hq",
            "code": expired_link.code,
        }),
    )
    .await;
    assert_eq!(exp_status, StatusCode::CONFLICT);
    assert_eq!(exp_body["code"], "expired");

    // 4. Handle change immediately blocks old handle (403) and revokes old code (410).
    let pre_rename_link = engine
        .mint_or_rotate_v2_link(team_id, owner, None, None, now)
        .expect("mint pre-rename link");
    engine
        .change_team_handle(team_id, "rocket-v2", now)
        .expect("change handle");

    let (old_handle_status, old_handle_body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-hq",
            "code": pre_rename_link.code,
        }),
    )
    .await;
    assert_eq!(old_handle_status, StatusCode::FORBIDDEN);
    assert_eq!(old_handle_body["code"], "handle_mismatch");

    let (replayed_code_status, replayed_code_body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-v2",
            "code": pre_rename_link.code,
        }),
    )
    .await;
    assert_eq!(replayed_code_status, StatusCode::GONE);
    assert_eq!(replayed_code_body["code"], "revoked");

    // 5. Last-use serialization race (`max_uses = 1`): 8 concurrent joiners -> exactly 1 winner.
    let one_use_link = engine
        .mint_or_rotate_v2_link(team_id, owner, Some(1), None, now)
        .expect("mint single-use link");
    let joiner_count = 8;
    let barrier = Arc::new(Barrier::new(joiner_count));
    let mut handles = Vec::with_capacity(joiner_count);
    for _ in 0..joiner_count {
        let eng = engine.clone();
        let bar = barrier.clone();
        let code = one_use_link.code.clone();
        let account = Uuid::now_v7();
        handles.push(thread::spawn(move || {
            bar.wait();
            eng.consume_v2_code_directly("rocket-v2", &code, account, now)
        }));
    }
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let winners = outcomes
        .iter()
        .filter(|o| matches!(o, Ok(InviteRedeemOutcome::Joined { .. })))
        .count();
    let exhausted = outcomes
        .iter()
        .filter(|o| matches!(o, Err(InviteRedeemError::LinkExpiredOrExhausted)))
        .count();
    assert_eq!(winners, 1);
    assert_eq!(exhausted, joiner_count - 1);
    assert_eq!(engine.link_uses_count(one_use_link.id), 1);
    assert_eq!(engine.member_count(team_id), 2);
    assert_eq!(engine.billed_seat_count(team_id), 1);

    // After max_uses is reached, exchange returns 409 Conflict ("expired").
    let (maxed_status, maxed_body) = send_exchange(
        engine.clone(),
        json!({
            "format": "v2",
            "handle": "rocket-v2",
            "code": one_use_link.code,
        }),
    )
    .await;
    assert_eq!(maxed_status, StatusCode::CONFLICT);
    assert_eq!(maxed_body["code"], "expired");

    // 6. Race between last use (`max_uses = 1`) and admin revocation: at most 1 winner,
    // never overuse, and subsequent attempts are rejected.
    let race_link = engine
        .mint_or_rotate_v2_link(team_id, owner, Some(1), None, now)
        .expect("mint race link");
    let race_barrier = Arc::new(Barrier::new(5));
    let mut race_threads = Vec::new();
    for _ in 0..4 {
        let eng = engine.clone();
        let bar = race_barrier.clone();
        let code = race_link.code.clone();
        let account = Uuid::now_v7();
        race_threads.push(thread::spawn(move || {
            bar.wait();
            eng.consume_v2_code_directly("rocket-v2", &code, account, now)
        }));
    }
    {
        let eng = engine.clone();
        let bar = race_barrier.clone();
        thread::spawn(move || {
            bar.wait();
            eng.revoke_all_team_links(team_id, now);
        })
        .join()
        .unwrap();
    }
    let race_outcomes: Vec<_> = race_threads
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    let race_winners = race_outcomes
        .iter()
        .filter(|o| matches!(o, Ok(InviteRedeemOutcome::Joined { .. })))
        .count();
    assert!(
        race_winners <= 1,
        "expected at most 1 winner, got {race_winners}"
    );
    assert_eq!(engine.link_uses_count(race_link.id), race_winners as i32);
    assert_eq!(engine.billed_seat_count(team_id), 1 + race_winners);
}

#[test]
fn t09_concurrent_application_approvals_create_at_most_one_membership_and_reject_other_team_member()
{
    let engine = Arc::new(InMemoryTeamApplicationsEngine::new());
    let team_a = Uuid::now_v7();
    let team_b = Uuid::now_v7();
    let owner_a = Uuid::now_v7();
    let admin_a = Uuid::now_v7();
    let plain_member_a = Uuid::now_v7();
    let owner_b = Uuid::now_v7();
    let applicant = Uuid::now_v7();
    let applicant_already_on_b = Uuid::now_v7();
    let applicant_who_joins_b_later = Uuid::now_v7();
    let now = Utc::now();

    engine.register_team(team_a, owner_a);
    engine.add_member(team_a, admin_a, TeamRole::Admin);
    engine.add_member(team_a, plain_member_a, TeamRole::Member);
    engine.register_team(team_b, owner_b);
    engine.add_member(team_b, applicant_already_on_b, TeamRole::Member);

    // 1. Account already on Team B cannot submit an application to Team A.
    assert!(matches!(
        engine.submit_application(team_a, applicant_already_on_b, Some("hi".into()), now),
        Err(TeamJoinApplicationError::AlreadyInAnotherTeam)
    ));
    assert_eq!(engine.billed_seat_count(team_a), 0);

    // 2. Submitting an application never bills a seat or creates membership.
    let app = engine
        .submit_application(team_a, applicant, Some("Would love to join!".into()), now)
        .expect("submit application");
    assert_eq!(app.status, TeamJoinApplicationStatus::Pending);
    assert_eq!(engine.billed_seat_count(team_a), 0);
    assert_eq!(engine.account_team(applicant), None);

    // Duplicate pending application for the same (team_id, account_id) is rejected.
    assert!(matches!(
        engine.submit_application(team_a, applicant, None, now),
        Err(TeamJoinApplicationError::AlreadyPending)
    ));

    // Plain member cannot list or approve applications.
    assert!(matches!(
        engine.list_applications(team_a, plain_member_a, None),
        Err(TeamJoinApplicationError::Forbidden(_))
    ));
    assert!(matches!(
        engine.approve_application(app.id, plain_member_a, now),
        Err(TeamJoinApplicationError::Forbidden(_))
    ));
    assert_eq!(engine.billed_seat_count(team_a), 0);

    // Admin listing does not bill or mutate status.
    let listed = engine
        .list_applications(team_a, admin_a, Some(TeamJoinApplicationStatus::Pending))
        .expect("admin lists pending applications");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, app.id);
    assert_eq!(engine.billed_seat_count(team_a), 0);

    // 3. Two admins concurrently approving the SAME pending application ->
    // exactly ONE succeeds, ONE fails with NotPending(Approved), and only ONE
    // membership / seat / bonus is created.
    let barrier = Arc::new(Barrier::new(2));
    let t1 = {
        let eng = engine.clone();
        let bar = barrier.clone();
        let app_id = app.id;
        thread::spawn(move || {
            bar.wait();
            eng.approve_application(app_id, owner_a, now)
        })
    };
    let t2 = {
        let eng = engine.clone();
        let bar = barrier.clone();
        let app_id = app.id;
        thread::spawn(move || {
            bar.wait();
            eng.approve_application(app_id, admin_a, now)
        })
    };
    let r1 = t1.join().unwrap();
    let r2 = t2.join().unwrap();

    let results = [r1, r2];
    let ok_count = results
        .iter()
        .filter(|r| matches!(r, Ok(res) if res.membership_created && res.application.status == TeamJoinApplicationStatus::Approved))
        .count();
    let conflict_count = results
        .iter()
        .filter(|r| {
            matches!(
                r,
                Err(TeamJoinApplicationError::NotPending(
                    TeamJoinApplicationStatus::Approved
                ))
            )
        })
        .count();
    assert_eq!(ok_count, 1);
    assert_eq!(conflict_count, 1);
    assert_eq!(engine.account_team(applicant), Some(team_a));
    assert_eq!(engine.billed_seat_count(team_a), 1);
    assert_eq!(engine.bonus_grant_count(team_a, applicant), 1);
    assert_eq!(engine.team_member_count(team_a), 4);

    // 4. Applicant submits to Team A, joins Team B before review, then Team A
    // approval rejects with AlreadyInAnotherTeam without billing Team A.
    let app2 = engine
        .submit_application(team_a, applicant_who_joins_b_later, None, now)
        .expect("submit app2");
    engine.add_member(team_b, applicant_who_joins_b_later, TeamRole::Member);
    assert!(matches!(
        engine.approve_application(app2.id, owner_a, now),
        Err(TeamJoinApplicationError::AlreadyInAnotherTeam)
    ));
    assert_eq!(
        engine.account_team(applicant_who_joins_b_later),
        Some(team_b)
    );
    assert_eq!(engine.billed_seat_count(team_a), 1);
    assert_eq!(
        engine.bonus_grant_count(team_a, applicant_who_joins_b_later),
        0
    );

    // 5. Withdraw and reject lifecycle transitions.
    let withdrawn = engine
        .withdraw_application(app2.id, applicant_who_joins_b_later, now)
        .expect("withdraw app2");
    assert_eq!(withdrawn.status, TeamJoinApplicationStatus::Withdrawn);

    let third_applicant = Uuid::now_v7();
    let app3 = engine
        .submit_application(team_a, third_applicant, None, now)
        .expect("submit app3");
    let rejected = engine
        .reject_application(app3.id, admin_a, now)
        .expect("reject app3");
    assert_eq!(rejected.status, TeamJoinApplicationStatus::Rejected);
    assert_eq!(engine.billed_seat_count(team_a), 1);
}

#[test]
fn t09_aes_256_gcm_and_hmac_index_support_recopy_without_plaintext_in_storage() {
    let keyring = test_keyring();
    let engine = InMemoryInviteLinkV2Engine::new(keyring.clone());
    let owner = Uuid::now_v7();
    let now = Utc::now();

    let created = engine
        .create_team_idempotent(
            "idem-crypto",
            owner,
            "Vault Team",
            "vault-team",
            None,
            None,
            now,
        )
        .expect("create team");
    let original_code = created.initial_invite.code.clone();
    let original_url = created.initial_invite.url.clone();

    // Stored record keeps ONLY HMAC index + AES-256-GCM ciphertext (never plaintext!).
    let stored = engine
        .stored_v2_record(created.initial_invite.id)
        .expect("stored v2 record");
    assert_eq!(stored.token_hmac.len(), 32);
    assert!(keyring.verify_hmac(&original_code, &stored.token_hmac));
    assert!(!keyring.verify_hmac("wrong-code", &stored.token_hmac));
    assert!(
        !stored
            .token_ciphertext
            .windows(original_code.len())
            .any(|window| window == original_code.as_bytes()),
        "ciphertext must never contain plaintext code"
    );
    assert!(
        !stored
            .token_hmac
            .windows(original_code.len().min(stored.token_hmac.len()))
            .any(|window| window == &original_code.as_bytes()[..window.len()]),
        "hmac must never contain plaintext code"
    );

    // Debug output across all sensitive types redacts codes and keys.
    assert!(!format!("{stored:?}").contains(&original_code));
    assert!(!format!("{:?}", created.initial_invite).contains(&original_code));
    assert!(!format!("{keyring:?}").contains("11"));
    let req = ExchangeInviteRequest {
        format: "v2".to_owned(),
        handle: Some("vault-team".to_owned()),
        code: original_code.clone(),
    };
    assert!(!format!("{req:?}").contains(&original_code));

    // Re-copying returns the exact same code and URL without rotating generation.
    let copied_again = engine
        .get_active_v2_link(created.team_id)
        .expect("decrypt active link")
        .expect("active link exists");
    assert_eq!(copied_again.generation, 1);
    assert_eq!(copied_again.code, original_code);
    assert_eq!(copied_again.url, original_url);

    // Wrong AAD (different team_id or generation) or tampered ciphertext fails decryption.
    assert!(matches!(
        keyring.decrypt_code(Uuid::now_v7(), 1, &stored.token_ciphertext),
        Err(InviteLinkV2CryptoError::DecryptionFailed)
    ));
    assert!(matches!(
        keyring.decrypt_code(created.team_id, 2, &stored.token_ciphertext),
        Err(InviteLinkV2CryptoError::DecryptionFailed)
    ));
    let mut tampered = stored.token_ciphertext.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xFF;
    assert!(matches!(
        keyring.decrypt_code(created.team_id, 1, &tampered),
        Err(InviteLinkV2CryptoError::DecryptionFailed)
    ));

    // Rotating bumps generation to 2 and revokes generation 1 immediately.
    let rotated = engine
        .mint_or_rotate_v2_link(created.team_id, owner, None, None, now)
        .expect("rotate link");
    assert_eq!(rotated.generation, 2);
    assert_ne!(rotated.code, original_code);
    assert_eq!(
        engine.exchange_invite_to_intent_at(&req, now),
        Err(InviteExchangeError::Revoked)
    );
}

#[cfg(feature = "outbound")]
#[tokio::test]
#[allow(
    clippy::disallowed_methods,
    reason = "integration test reads DATABASE_URL and uses runtime sqlx queries for additive M-4 tables"
)]
async fn m4_pg_invite_intent_created_on_replica_a_redeems_exactly_once_on_replica_b() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let pool = sqlx::PgPool::connect(&database_url)
        .await
        .expect("connect to test PostgreSQL");

    let keyring = test_keyring();
    let replica_a = PgInviteLinkV2Store::new(pool.clone(), keyring.clone());
    let replica_b = PgInviteLinkV2Store::new(pool.clone(), keyring.clone());

    let team_id = Uuid::now_v7();
    let owner_id = Uuid::now_v7();
    let joiner_account_id = Uuid::now_v7();
    let handle = format!("m4-team-{}", &team_id.simple().to_string()[..12]);

    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(joiner_account_id)
        .execute(&pool)
        .await
        .expect("insert joiner account");

    sqlx::query(
        r#"
        INSERT INTO handles (normalized, owner_kind, team_id, state)
        VALUES ($1, 'team', $2, 'active')
        "#,
    )
    .bind(&handle)
    .bind(team_id)
    .execute(&pool)
    .await
    .expect("insert active team handle");

    let mut mint_tx = pool.begin().await.expect("begin mint tx");
    let (link_record, raw_code) = PgInviteLinkV2Store::mint_or_rotate_in_tx(
        &mut mint_tx,
        &keyring,
        team_id,
        owner_id,
        Some(5),
        None,
    )
    .await
    .expect("mint v2 link in PostgreSQL");
    mint_tx.commit().await.expect("commit minted v2 link");

    // 1. Replica A exchanges the invite code into a single-use intent persisted in PostgreSQL.
    let exchanged = replica_a
        .exchange_invite_to_intent(ExchangeInviteRequest {
            format: "v2".to_owned(),
            handle: Some(handle.clone()),
            code: raw_code.clone(),
        })
        .await
        .expect("replica A exchanges invite into PG intent");

    let (pending_status, stored_hash): (String, Vec<u8>) = sqlx::query_as(
        "SELECT status, token_hash FROM team_invite_intents WHERE invite_id = $1 LIMIT 1",
    )
    .bind(link_record.id)
    .fetch_one(&pool)
    .await
    .expect("intent row exists in team_invite_intents");
    assert_eq!(pending_status, "pending");
    assert_eq!(
        stored_hash.as_slice(),
        keyring
            .compute_intent_hmac(&exchanged.intent_token)
            .as_slice()
    );
    assert_ne!(stored_hash.as_slice(), exchanged.intent_token.as_bytes());

    let uses_before: i32 =
        sqlx::query_scalar("SELECT uses_count FROM team_invite_links_v2 WHERE id = $1")
            .bind(link_record.id)
            .fetch_one(&pool)
            .await
            .expect("read uses_count before redeem");
    assert_eq!(uses_before, 0);

    // 2. Replica B (a completely separate PgInviteLinkV2Store instance) redeems the intent once.
    let mut redeem_tx = pool.begin().await.expect("begin redeem tx on replica B");
    let redeemed_team = replica_b
        .redeem_intent_for_account_in_tx(
            &mut redeem_tx,
            &exchanged.intent_token,
            Some(joiner_account_id),
        )
        .await
        .expect("replica B redeems intent created on replica A");
    redeem_tx.commit().await.expect("commit redeem tx");
    assert_eq!(redeemed_team, team_id);

    let (consumed_status, consumed_by, has_consumed_at): (String, Option<Uuid>, bool) =
        sqlx::query_as(
            r#"
            SELECT status, consumed_by_account_id, consumed_at IS NOT NULL
            FROM team_invite_intents
            WHERE token_hash = $1
            "#,
        )
        .bind(
            keyring
                .compute_intent_hmac(&exchanged.intent_token)
                .as_slice(),
        )
        .fetch_one(&pool)
        .await
        .expect("fetch consumed intent row");
    assert_eq!(consumed_status, "consumed");
    assert_eq!(consumed_by, Some(joiner_account_id));
    assert!(has_consumed_at);

    let uses_after: i32 =
        sqlx::query_scalar("SELECT uses_count FROM team_invite_links_v2 WHERE id = $1")
            .bind(link_record.id)
            .fetch_one(&pool)
            .await
            .expect("read uses_count after redeem");
    assert_eq!(uses_after, 1);

    // 3. Second redemption fails on BOTH Replica B and Replica A, and uses_count stays 1.
    let mut replay_tx = pool.begin().await.expect("begin replay tx");
    let replay_err = replica_b
        .redeem_intent_for_account_in_tx(
            &mut replay_tx,
            &exchanged.intent_token,
            Some(joiner_account_id),
        )
        .await
        .expect_err("second redemption on replica B must fail");
    assert_eq!(replay_err, InviteRedeemError::IntentAlreadyConsumed);
    replay_tx.rollback().await.expect("rollback replay tx");

    let mut replay_tx_a = pool.begin().await.expect("begin replay tx on replica A");
    let replay_err_a = replica_a
        .redeem_intent_for_account_in_tx(
            &mut replay_tx_a,
            &exchanged.intent_token,
            Some(joiner_account_id),
        )
        .await
        .expect_err("second redemption on replica A must fail");
    assert_eq!(replay_err_a, InviteRedeemError::IntentAlreadyConsumed);
    replay_tx_a.rollback().await.expect("rollback replay tx A");

    let uses_after_replay: i32 =
        sqlx::query_scalar("SELECT uses_count FROM team_invite_links_v2 WHERE id = $1")
            .bind(link_record.id)
            .fetch_one(&pool)
            .await
            .expect("read uses_count after replay");
    assert_eq!(uses_after_replay, 1);

    // 4. Expired intent cannot be redeemed on Replica B.
    let expiring = replica_a
        .exchange_invite_to_intent(ExchangeInviteRequest {
            format: "v2".to_owned(),
            handle: Some(handle.clone()),
            code: raw_code,
        })
        .await
        .expect("replica A exchanges second intent");
    sqlx::query(
        "UPDATE team_invite_intents SET expires_at = NOW() - INTERVAL '1 minute' WHERE token_hash = $1",
    )
    .bind(keyring.compute_intent_hmac(&expiring.intent_token).as_slice())
    .execute(&pool)
    .await
    .expect("expire intent in PG");

    let mut expired_tx = pool.begin().await.expect("begin expired redeem tx");
    let expired_err = replica_b
        .redeem_intent_for_account_in_tx(
            &mut expired_tx,
            &expiring.intent_token,
            Some(joiner_account_id),
        )
        .await
        .expect_err("expired intent must fail redemption");
    assert_eq!(expired_err, InviteRedeemError::IntentExpired);
    expired_tx.rollback().await.expect("rollback expired tx");

    // Cleanup test fixtures.
    sqlx::query("DELETE FROM team_invite_intents WHERE team_id = $1")
        .bind(team_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM team_invite_links_v2 WHERE team_id = $1")
        .bind(team_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM handles WHERE normalized = $1")
        .bind(&handle)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(joiner_account_id)
        .execute(&pool)
        .await
        .unwrap();
}

#[test]
fn p2_2_keyring_try_from_env_fails_closed_when_keys_missing_or_malformed() {
    let valid_hmac = "stable-hmac-secret-material-for-replica-sync-01";
    let valid_enc = "stable-enc-secret-material-for-replica-sync-02";

    // Both keys unset -> fail closed.
    let err = InviteLinkV2Keyring::try_from_env_with_lookup(|_| None)
        .expect_err("unset keys must fail closed");
    assert_eq!(
        err,
        InviteLinkV2KeyringError::MissingEnvVar(TEAM_INVITE_V2_HMAC_KEY_ENV)
    );

    // Non-truthy ephemeral opt-in values must still fail closed.
    for opt_in in ["", "0", "false", "no", "yes"] {
        let err = InviteLinkV2Keyring::try_from_env_with_lookup(|key| {
            (key == TEAM_INVITE_V2_ALLOW_EPHEMERAL_KEYS_ENV).then(|| opt_in.to_owned())
        })
        .expect_err("non-truthy opt-in must fail closed");
        assert_eq!(
            err,
            InviteLinkV2KeyringError::MissingEnvVar(TEAM_INVITE_V2_HMAC_KEY_ENV)
        );
    }

    // Missing encryption key -> fail closed even if ephemeral opt-in is set.
    let err = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
        TEAM_INVITE_V2_HMAC_KEY_ENV => Some(valid_hmac.to_owned()),
        TEAM_INVITE_V2_ALLOW_EPHEMERAL_KEYS_ENV => Some("1".to_owned()),
        _ => None,
    })
    .expect_err("missing enc key must fail closed");
    assert_eq!(
        err,
        InviteLinkV2KeyringError::MissingEnvVar(TEAM_INVITE_V2_ENC_KEY_ENV)
    );

    // Missing HMAC key -> fail closed even if ephemeral opt-in is set.
    let err = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
        TEAM_INVITE_V2_ENC_KEY_ENV => Some(valid_enc.to_owned()),
        TEAM_INVITE_V2_ALLOW_EPHEMERAL_KEYS_ENV => Some("1".to_owned()),
        _ => None,
    })
    .expect_err("missing hmac key must fail closed");
    assert_eq!(
        err,
        InviteLinkV2KeyringError::MissingEnvVar(TEAM_INVITE_V2_HMAC_KEY_ENV)
    );

    // Malformed keys (empty, too short, embedded whitespace, bad prefixed encodings, all-zero).
    let malformed_values = [
        "",
        "   ",
        "too-short-key",
        "contains spaces and is longer than thirty-two characters",
        "contains\nnewline-and-is-longer-than-thirty-two-chars",
        "base64:not-valid-32-byte-base64-payload-longer-than-32",
        "hex:zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        "0000000000000000000000000000000000000000000000000000000000000000",
    ];
    for bad in malformed_values {
        let err = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
            TEAM_INVITE_V2_HMAC_KEY_ENV => Some(bad.to_owned()),
            TEAM_INVITE_V2_ENC_KEY_ENV => Some(valid_enc.to_owned()),
            _ => None,
        })
        .expect_err("malformed hmac key must fail closed");
        assert!(
            matches!(
                err,
                InviteLinkV2KeyringError::InvalidKey {
                    env_var: TEAM_INVITE_V2_HMAC_KEY_ENV,
                    ..
                }
            ),
            "expected InvalidKey for HMAC key {bad:?}, got {err:?}"
        );
        if !bad.trim().is_empty() {
            assert!(
                !err.to_string().contains(bad.trim()),
                "error message must never echo secret material"
            );
        }

        let err = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
            TEAM_INVITE_V2_HMAC_KEY_ENV => Some(valid_hmac.to_owned()),
            TEAM_INVITE_V2_ENC_KEY_ENV => Some(bad.to_owned()),
            _ => None,
        })
        .expect_err("malformed enc key must fail closed");
        assert!(
            matches!(
                err,
                InviteLinkV2KeyringError::InvalidKey {
                    env_var: TEAM_INVITE_V2_ENC_KEY_ENV,
                    ..
                }
            ),
            "expected InvalidKey for ENC key {bad:?}, got {err:?}"
        );
    }

    // Identical raw 256-bit keys for HMAC and encryption must be rejected.
    let same_hex = "11".repeat(32);
    let err = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
        TEAM_INVITE_V2_HMAC_KEY_ENV | TEAM_INVITE_V2_ENC_KEY_ENV => Some(same_hex.clone()),
        _ => None,
    })
    .expect_err("identical raw 256-bit keys must be rejected");
    assert_eq!(err, InviteLinkV2KeyringError::IdenticalKeys);
}

#[test]
fn p2_2_keyring_try_from_env_is_deterministic_across_simulated_processes() {
    let hex_hmac = "a1".repeat(32);
    let hex_enc = "b2".repeat(32);
    let b64_hmac = "ERERERERERERERERERERERERERERERERERERERERERE";
    let b64_enc = "IiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiI";

    let scenarios = [
        (
            "passphrase-derived",
            "prod-shared-hmac-secret-material-v2-alpha",
            "prod-shared-aes-secret-material-v2-beta",
        ),
        ("hex-32-bytes", hex_hmac.as_str(), hex_enc.as_str()),
        ("base64url-32-bytes", b64_hmac, b64_enc),
    ];

    let team_id = Uuid::now_v7();
    let code = InviteLinkV2Keyring::generate_code();
    let intent_token = InviteLinkV2Keyring::generate_intent_token();

    for (label, hmac_val, enc_val) in scenarios {
        // Two independent simulated authentication processes reading the same env vars.
        let task_a = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
            TEAM_INVITE_V2_HMAC_KEY_ENV => Some(hmac_val.to_owned()),
            TEAM_INVITE_V2_ENC_KEY_ENV => Some(enc_val.to_owned()),
            _ => None,
        })
        .unwrap_or_else(|err| panic!("task_a failed for {label}: {err}"));

        let task_b = InviteLinkV2Keyring::try_from_env_with_lookup(|key| match key {
            TEAM_INVITE_V2_HMAC_KEY_ENV => Some(format!("  {hmac_val}  ")),
            TEAM_INVITE_V2_ENC_KEY_ENV => Some(format!("  {enc_val}  ")),
            _ => None,
        })
        .unwrap_or_else(|err| panic!("task_b failed for {label}: {err}"));

        assert_eq!(
            task_a.compute_hmac(&code),
            task_b.compute_hmac(&code),
            "HMAC digests must match across replicas for {label}"
        );
        assert_eq!(
            task_a.compute_intent_hmac(&intent_token),
            task_b.compute_intent_hmac(&intent_token),
            "intent HMAC digests must match across replicas for {label}"
        );
        assert!(task_b.verify_hmac(&code, &task_a.compute_hmac(&code)));

        let ciphertext = task_a
            .encrypt_code(team_id, 1, &code)
            .expect("task_a encrypts invite code");
        let decrypted = task_b
            .decrypt_code(team_id, 1, &ciphertext)
            .expect("task_b decrypts invite code minted by task_a");
        assert_eq!(decrypted, code);
    }
}

#[test]
fn p2_2_keyring_explicit_dev_opt_in_and_ephemeral_for_tests() {
    // Explicit single-node dev opt-in works only when both key vars are unset.
    let dev_a = InviteLinkV2Keyring::try_from_env_with_lookup(|key| {
        (key == TEAM_INVITE_V2_ALLOW_EPHEMERAL_KEYS_ENV).then(|| "1".to_owned())
    })
    .expect("explicit dev opt-in should succeed");
    let dev_b = InviteLinkV2Keyring::try_from_env_with_lookup(|key| {
        (key == TEAM_INVITE_V2_ALLOW_EPHEMERAL_KEYS_ENV).then(|| "true".to_owned())
    })
    .expect("explicit dev opt-in ('true') should succeed");

    let code = InviteLinkV2Keyring::generate_code();
    assert_eq!(
        dev_a.compute_hmac(&code),
        dev_b.compute_hmac(&code),
        "single-node dev opt-in must share one process-local keyring"
    );

    // Explicit test helper generates independent random keyrings per call.
    let test_a = InviteLinkV2Keyring::ephemeral_for_tests();
    let test_b = InviteLinkV2Keyring::ephemeral_for_tests();
    assert_ne!(test_a.compute_hmac(&code), test_b.compute_hmac(&code));
    let team_id = Uuid::now_v7();
    let ciphertext = test_a.encrypt_code(team_id, 1, &code).expect("encrypt");
    assert_eq!(
        test_a
            .decrypt_code(team_id, 1, &ciphertext)
            .expect("decrypt"),
        code
    );
    assert!(matches!(
        test_b.decrypt_code(team_id, 1, &ciphertext),
        Err(InviteLinkV2CryptoError::DecryptionFailed)
    ));
}
