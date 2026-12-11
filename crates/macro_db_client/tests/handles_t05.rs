//! T05 unified handle registry tests (RX-03).
//!
//! Runs offline against `HandleRegistryEngine`, which mirrors the SQL
//! invariants of the `handles` table without requiring a live PostgreSQL
//! instance or real-time sleeps.

use chrono::{DateTime, Duration, Utc};
use macro_db_client::user::handles::{
    HandleError, HandleOwnerKind, HandleRegistryEngine, HandleState, default_reservation_ttl,
};
use uuid::Uuid;

fn base_time() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-11T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

#[test]
fn t05_competing_human_and_team_claims_share_one_namespace_without_suffixes() {
    let mut engine = HandleRegistryEngine::new();
    let now = base_time();
    let account_id = Uuid::new_v4();
    let team_id = Uuid::new_v4();

    let claimed = engine
        .claim_handle_for_account(account_id, "acme", None, now)
        .expect("human claims acme");
    assert_eq!(claimed.normalized, "acme");
    assert_eq!(claimed.owner_kind, HandleOwnerKind::Account);
    assert_eq!(claimed.state, HandleState::Active);

    assert!(matches!(
        engine.claim_handle_for_team(team_id, "ACME", now),
        Err(HandleError::AlreadyTaken)
    ));
    assert_eq!(engine.active_handle_for_team(team_id), None);
    assert_eq!(engine.len(), 1);

    let second_account = Uuid::new_v4();
    let team_claimed = engine
        .claim_handle_for_team(team_id, "Studio", now)
        .expect("team claims studio");
    assert_eq!(team_claimed.normalized, "studio");
    assert_eq!(team_claimed.owner_kind, HandleOwnerKind::Team);

    assert!(matches!(
        engine.reserve_handle("studio", Uuid::new_v4(), default_reservation_ttl(), now),
        Err(HandleError::AlreadyTaken)
    ));
    assert!(matches!(
        engine.claim_handle_for_account(second_account, "STUDIO", None, now),
        Err(HandleError::AlreadyTaken)
    ));
    assert_eq!(engine.active_handle_for_account(second_account), None);
}

#[test]
fn t05_case_variants_collide_in_reservations_and_claims() {
    let mut engine = HandleRegistryEngine::new();
    let now = base_time();
    let res_a = Uuid::new_v4();
    let res_b = Uuid::new_v4();
    let account_a = Uuid::new_v4();

    let reserved = engine
        .reserve_handle("  Alice  ", res_a, default_reservation_ttl(), now)
        .expect("first reservation succeeds");
    assert_eq!(reserved.handle, "alice");
    assert_eq!(reserved.expires_at, now + Duration::minutes(15));

    assert!(matches!(
        engine.reserve_handle(
            "ALICE",
            res_b,
            default_reservation_ttl(),
            now + Duration::seconds(1),
        ),
        Err(HandleError::AlreadyTaken)
    ));

    let claimed = engine
        .claim_handle_for_account(account_a, "aLiCe", Some(res_a), now + Duration::minutes(5))
        .expect("owner claims reserved handle");
    assert_eq!(claimed.normalized, "alice");
    assert_eq!(claimed.account_id, Some(account_a));
}

#[test]
fn t05_expired_reservation_transfers_to_new_attempt_and_old_attempt_cannot_reclaim() {
    let mut engine = HandleRegistryEngine::new();
    let t0 = base_time();
    let res_a = Uuid::new_v4();
    let res_b = Uuid::new_v4();
    let account_a = Uuid::new_v4();
    let account_b = Uuid::new_v4();

    let hold_a = engine
        .reserve_handle("ada", res_a, default_reservation_ttl(), t0)
        .expect("attempt A reserves ada");
    assert_eq!(hold_a.expires_at, t0 + Duration::minutes(15));

    assert!(matches!(
        engine.reserve_handle(
            "ada",
            res_b,
            default_reservation_ttl(),
            t0 + Duration::seconds(15 * 60 - 1),
        ),
        Err(HandleError::AlreadyTaken)
    ));

    let extended = engine
        .extend_reservation(
            "ada",
            res_a,
            default_reservation_ttl(),
            t0 + Duration::minutes(10),
        )
        .expect("extend live reservation");
    assert_eq!(extended.expires_at, t0 + Duration::minutes(25));

    let t_expired = t0 + Duration::minutes(25);
    assert!(matches!(
        engine.extend_reservation("ada", res_a, default_reservation_ttl(), t_expired),
        Err(HandleError::ReservationExpired)
    ));
    assert!(matches!(
        engine.claim_handle_for_account(account_a, "ada", Some(res_a), t_expired),
        Err(HandleError::ReservationExpired)
    ));

    let hold_b = engine
        .reserve_handle("ada", res_b, default_reservation_ttl(), t_expired)
        .expect("attempt B takes expired reservation");
    assert_eq!(hold_b.reservation_id, res_b);
    assert!(hold_b.version > extended.version);

    assert!(matches!(
        engine.extend_reservation(
            "ada",
            res_a,
            default_reservation_ttl(),
            t_expired + Duration::seconds(5),
        ),
        Err(HandleError::ReservationExpired)
    ));
    assert!(matches!(
        engine.claim_handle_for_account(
            account_a,
            "ada",
            Some(res_a),
            t_expired + Duration::seconds(5),
        ),
        Err(HandleError::ReservationExpired)
    ));

    let claimed_b = engine
        .claim_handle_for_account(
            account_b,
            "ada",
            Some(res_b),
            t_expired + Duration::minutes(1),
        )
        .expect("attempt B claims ada");
    assert_eq!(claimed_b.account_id, Some(account_b));
    assert_eq!(engine.active_handle_for_account(account_a), None);

    assert!(matches!(
        engine.claim_handle_for_account(
            account_a,
            "ada",
            Some(res_a),
            t_expired + Duration::minutes(2),
        ),
        Err(HandleError::AlreadyTaken)
    ));
}

#[test]
fn t05_retired_handles_cannot_be_reused_by_anyone() {
    let mut engine = HandleRegistryEngine::new();
    let now = base_time();
    let account_a = Uuid::new_v4();
    let account_b = Uuid::new_v4();
    let team_id = Uuid::new_v4();

    engine
        .claim_handle_for_account(account_a, "founder", None, now)
        .expect("claim founder");
    let retired = engine.retire_handle("founder").expect("retire founder");
    assert_eq!(retired.state, HandleState::Retired);
    assert_eq!(retired.account_id, None);
    assert_eq!(retired.team_id, None);

    assert!(matches!(
        engine.reserve_handle("founder", Uuid::new_v4(), default_reservation_ttl(), now),
        Err(HandleError::AlreadyTaken)
    ));
    assert!(matches!(
        engine.claim_handle_for_account(account_b, "FOUNDER", None, now),
        Err(HandleError::AlreadyTaken)
    ));
    assert!(matches!(
        engine.claim_handle_for_team(team_id, "founder", now),
        Err(HandleError::AlreadyTaken)
    ));
    assert!(matches!(
        engine.claim_handle_for_account(account_a, "founder", None, now),
        Err(HandleError::AlreadyTaken)
    ));
}

#[test]
fn t05_rejects_rox_one_web_routes_and_system_reserved_entries() {
    let mut engine = HandleRegistryEngine::new();
    let now = base_time();
    let account_id = Uuid::new_v4();
    let team_id = Uuid::new_v4();

    for route in [
        "app",
        "login",
        "account",
        "docs",
        "pricing",
        "booking-links",
        "delete-account",
        "replace-apps",
    ] {
        assert!(
            matches!(
                engine.reserve_handle(route, Uuid::new_v4(), default_reservation_ttl(), now),
                Err(HandleError::InvalidOrReserved)
            ),
            "expected {route} to be rejected for reserve"
        );
        assert!(
            matches!(
                engine.claim_handle_for_account(account_id, route, None, now),
                Err(HandleError::InvalidOrReserved)
            ),
            "expected {route} to be rejected for account"
        );
        assert!(
            matches!(
                engine.claim_handle_for_team(team_id, route, now),
                Err(HandleError::InvalidOrReserved)
            ),
            "expected {route} to be rejected for team"
        );
    }

    engine.seed_system_reserved("future-route");
    assert!(matches!(
        engine.reserve_handle(
            "future-route",
            Uuid::new_v4(),
            default_reservation_ttl(),
            now
        ),
        Err(HandleError::AlreadyTaken)
    ));
    assert!(matches!(
        engine.claim_handle_for_account(account_id, "future-route", None, now),
        Err(HandleError::AlreadyTaken)
    ));
}

#[test]
fn t05_forbids_changing_an_already_active_handle_for_account_and_team() {
    let mut engine = HandleRegistryEngine::new();
    let now = base_time();
    let account_id = Uuid::new_v4();
    let team_id = Uuid::new_v4();

    engine
        .claim_handle_for_account(account_id, "grace", None, now)
        .expect("initial account claim");
    assert_eq!(
        engine
            .claim_handle_for_account(account_id, "GRACE", None, now)
            .expect("idempotent repeat")
            .normalized,
        "grace"
    );
    assert!(matches!(
        engine.claim_handle_for_account(account_id, "hopper", None, now),
        Err(HandleError::HandleChangeDisabled)
    ));
    assert_eq!(engine.active_handle_for_account(account_id), Some("grace"));
    assert!(engine.get("hopper").is_none());

    engine
        .claim_handle_for_team(team_id, "compiler", now)
        .expect("initial team claim");
    assert_eq!(
        engine
            .claim_handle_for_team(team_id, "COMPILER", now)
            .expect("idempotent team repeat")
            .normalized,
        "compiler"
    );
    assert!(matches!(
        engine.claim_handle_for_team(team_id, "cobol", now),
        Err(HandleError::HandleChangeDisabled)
    ));
    assert_eq!(engine.active_handle_for_team(team_id), Some("compiler"));
    assert!(engine.get("cobol").is_none());
}
