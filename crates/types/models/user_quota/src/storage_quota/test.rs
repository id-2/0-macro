use std::sync::{Arc, Barrier};
use std::thread;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::{
    DEFAULT_PHYSICAL_POOL_ID, PERSONAL_QUOTA_BYTES, PhysicalPoolState, ReservationState,
    StorageOwner, StorageQuotaEngine, StorageQuotaError, TEAM_BASE_QUOTA_BYTES,
};

const GB: i64 = 1_000_000_000;
const TB: i64 = 1_000_000_000_000;

fn large_healthy_pool(now: DateTime<Utc>) -> PhysicalPoolState {
    PhysicalPoolState::new_healthy(DEFAULT_PHYSICAL_POOL_ID, 100 * TB, 0, 0, now)
}

fn commit_bytes(engine: &StorageQuotaEngine, owner: StorageOwner, bytes: i64, now: DateTime<Utc>) {
    let upload_id = Uuid::now_v7();
    engine
        .reserve_upload_at(owner, upload_id, bytes, 0, Duration::seconds(60), now)
        .expect("reserve should succeed");
    engine
        .commit_upload_at(upload_id, bytes, now)
        .expect("commit should succeed");
}

#[test]
fn decimal_constants_and_boundary_values_u_and_b() {
    assert_eq!(PERSONAL_QUOTA_BYTES, 1_000_000_000_000);
    assert_eq!(TEAM_BASE_QUOTA_BYTES, 10_000_000_000);

    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));
    let account_id = Uuid::now_v7();
    let team_id = Uuid::now_v7();
    engine.register_account(account_id);
    engine.register_team(team_id);

    let personal = StorageOwner::account(account_id);
    let team = StorageOwner::team(team_id);

    // Reject bytes <= 0.
    let zero_err = engine
        .reserve_upload_at(personal, Uuid::now_v7(), 0, 0, Duration::seconds(60), now)
        .expect_err("0 bytes must be rejected");
    assert!(matches!(zero_err, StorageQuotaError::InvalidByteCount(0)));

    let neg_err = engine
        .reserve_upload_at(personal, Uuid::now_v7(), -1, 0, Duration::seconds(60), now)
        .expect_err("negative bytes must be rejected");
    assert!(matches!(neg_err, StorageQuotaError::InvalidByteCount(-1)));

    // U + 1 rejected on personal account.
    let over_u = engine
        .reserve_upload_at(
            personal,
            Uuid::now_v7(),
            PERSONAL_QUOTA_BYTES + 1,
            0,
            Duration::seconds(60),
            now,
        )
        .expect_err("U + 1 must fail");
    assert!(matches!(
        over_u,
        StorageQuotaError::QuotaExceeded {
            requested_bytes,
            available_bytes,
            ..
        } if requested_bytes == PERSONAL_QUOTA_BYTES + 1 && available_bytes == PERSONAL_QUOTA_BYTES
    ));

    // U - 1 succeeds, then +1 reaches exact U, then +1 fails.
    let u_minus_1 = Uuid::now_v7();
    engine
        .reserve_upload_at(
            personal,
            u_minus_1,
            PERSONAL_QUOTA_BYTES - 1,
            0,
            Duration::seconds(60),
            now,
        )
        .expect("U - 1 must succeed");
    engine
        .commit_upload_at(u_minus_1, PERSONAL_QUOTA_BYTES - 1, now)
        .expect("commit U - 1 must succeed");
    assert_eq!(
        engine.personal_summary(account_id).unwrap().available_bytes,
        1
    );

    let last_byte = Uuid::now_v7();
    engine
        .reserve_upload_at(personal, last_byte, 1, 0, Duration::seconds(60), now)
        .expect("final byte reaching exact U must succeed");
    engine
        .commit_upload_at(last_byte, 1, now)
        .expect("commit final byte must succeed");
    assert_eq!(
        engine.personal_summary(account_id).unwrap().available_bytes,
        0
    );

    let past_u = engine
        .reserve_upload_at(personal, Uuid::now_v7(), 1, 0, Duration::seconds(60), now)
        .expect_err("exceeding U by 1 byte must fail");
    assert!(matches!(past_u, StorageQuotaError::QuotaExceeded { .. }));

    // Team without contributors has exact base quota B = 10 GB.
    let over_b = engine
        .reserve_upload_at(
            team,
            Uuid::now_v7(),
            TEAM_BASE_QUOTA_BYTES + 1,
            0,
            Duration::seconds(60),
            now,
        )
        .expect_err("B + 1 without contributors must fail");
    assert!(matches!(
        over_b,
        StorageQuotaError::QuotaExceeded {
            requested_bytes,
            available_bytes,
            ..
        } if requested_bytes == TEAM_BASE_QUOTA_BYTES + 1 && available_bytes == TEAM_BASE_QUOTA_BYTES
    ));

    let exact_b = Uuid::now_v7();
    engine
        .reserve_upload_at(
            team,
            exact_b,
            TEAM_BASE_QUOTA_BYTES,
            0,
            Duration::seconds(60),
            now,
        )
        .expect("exact B must succeed");
    engine
        .commit_upload_at(exact_b, TEAM_BASE_QUOTA_BYTES, now)
        .expect("commit exact B must succeed");
    assert_eq!(engine.team_summary(team_id).unwrap().available_bytes, 0);

    engine
        .verify_invariants()
        .expect("all invariants must hold after boundary checks");
}

#[test]
fn plan_example_team_ceiling_allocation_and_no_double_counting() {
    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));

    let m1 = Uuid::from_u128(1);
    let m2 = Uuid::from_u128(2);
    let m3 = Uuid::from_u128(3);
    let team_id = Uuid::now_v7();

    engine.register_account(m1);
    engine.register_account(m2);
    engine.register_account(m3);
    engine.register_team(team_id);

    // 3 members with personal usage: 200 GB, 100 GB, 0 GB.
    commit_bytes(&engine, StorageOwner::account(m1), 200 * GB, now);
    commit_bytes(&engine, StorageOwner::account(m2), 100 * GB, now);

    // All 3 explicitly consent up to U = 1 TB.
    engine
        .set_contribution(m1, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();
    engine
        .set_contribution(m2, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();
    engine
        .set_contribution(m3, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();

    // Ceiling = 10 + 800 + 900 + 1000 = 2710 GB.
    let summary_before = engine.team_summary(team_id).unwrap();
    assert_eq!(summary_before.ceiling_bytes, 2_710 * GB);
    assert_eq!(summary_before.available_bytes, 2_710 * GB);

    // Team writes 510 GB (10 GB base + 500 GB contributed).
    commit_bytes(&engine, StorageOwner::team(team_id), 510 * GB, now);

    let summary_after = engine.team_summary(team_id).unwrap();
    assert_eq!(summary_after.used_bytes, 510 * GB);
    assert_eq!(summary_after.ceiling_bytes, 2_710 * GB);
    assert_eq!(summary_after.total_contributed_allocated_bytes, 500 * GB);
    assert_eq!(summary_after.available_bytes, 2_200 * GB);

    // Deterministic account_id ASC allocation puts the 500 GB overflow on m1 first.
    let p1 = engine.personal_summary(m1).unwrap();
    assert_eq!(p1.used_bytes, 200 * GB);
    assert_eq!(p1.allocated_to_team_bytes, 500 * GB);
    assert_eq!(p1.available_bytes, 300 * GB);

    // Additional personal usage (+100 GB by m1) decreases BOTH personal and team available by exactly 100 GB.
    commit_bytes(&engine, StorageOwner::account(m1), 100 * GB, now);

    let p1_after = engine.personal_summary(m1).unwrap();
    assert_eq!(p1_after.used_bytes, 300 * GB);
    assert_eq!(p1_after.allocated_to_team_bytes, 500 * GB);
    assert_eq!(p1_after.available_bytes, 200 * GB);

    let team_after_personal = engine.team_summary(team_id).unwrap();
    assert_eq!(team_after_personal.ceiling_bytes, 2_610 * GB);
    assert_eq!(team_after_personal.available_bytes, 2_100 * GB);

    // 5 empty members consenting U -> ceiling 5010 GB.
    let team_five = Uuid::now_v7();
    engine.register_team(team_five);
    for _ in 0..5 {
        let member = Uuid::now_v7();
        engine.register_account(member);
        engine
            .set_contribution(member, team_five, PERSONAL_QUOTA_BYTES)
            .unwrap();
    }
    let five_summary = engine.team_summary(team_five).unwrap();
    assert_eq!(five_summary.ceiling_bytes, 5_010 * GB);
    assert_eq!(five_summary.available_bytes, 5_010 * GB);

    engine
        .verify_invariants()
        .expect("invariants must hold for plan example");
}

#[test]
fn t13_parallel_reserves_only_one_succeeds_for_10gb_remaining() {
    let now = Utc::now();
    let engine = Arc::new(StorageQuotaEngine::new(large_healthy_pool(now)));

    // Case A: Team with exact 10 GB remaining (base B = 10 GB, no contributors).
    let team_id = Uuid::now_v7();
    engine.register_team(team_id);
    let team_owner = StorageOwner::team(team_id);

    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let eng = Arc::clone(&engine);
        let bar = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            bar.wait();
            eng.reserve_upload_at(
                team_owner,
                Uuid::now_v7(),
                8 * GB,
                0,
                Duration::seconds(60),
                now,
            )
        }));
    }

    let results: Vec<_> = handles
        .into_iter()
        .map(|h| h.join().expect("thread must not panic"))
        .collect();
    let ok_count = results.iter().filter(|r| r.is_ok()).count();
    let quota_err_count = results
        .iter()
        .filter(|r| matches!(r, Err(StorageQuotaError::QuotaExceeded { .. })))
        .count();

    assert_eq!(
        ok_count, 1,
        "exactly one 8 GB reserve must succeed out of 10 GB"
    );
    assert_eq!(
        quota_err_count, 1,
        "second 8 GB reserve must fail with QuotaExceeded"
    );

    let team_summary = engine.team_summary(team_id).unwrap();
    assert_eq!(team_summary.reserved_bytes, 8 * GB);
    assert_eq!(team_summary.available_bytes, 2 * GB);

    // Case B: Personal account with 10 GB remaining (990 GB already used).
    let account_id = Uuid::now_v7();
    engine.register_account(account_id);
    let personal_owner = StorageOwner::account(account_id);
    commit_bytes(&engine, personal_owner, 990 * GB, now);

    let barrier2 = Arc::new(Barrier::new(2));
    let mut handles2 = Vec::new();
    for _ in 0..2 {
        let eng = Arc::clone(&engine);
        let bar = Arc::clone(&barrier2);
        handles2.push(thread::spawn(move || {
            bar.wait();
            eng.reserve_upload_at(
                personal_owner,
                Uuid::now_v7(),
                8 * GB,
                0,
                Duration::seconds(60),
                now,
            )
        }));
    }

    let results2: Vec<_> = handles2
        .into_iter()
        .map(|h| h.join().expect("thread must not panic"))
        .collect();
    assert_eq!(results2.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results2
            .iter()
            .filter(|r| matches!(r, Err(StorageQuotaError::QuotaExceeded { .. })))
            .count(),
        1
    );

    let personal_summary = engine.personal_summary(account_id).unwrap();
    assert_eq!(personal_summary.reserved_bytes, 8 * GB);
    assert_eq!(personal_summary.available_bytes, 2 * GB);

    engine
        .verify_invariants()
        .expect("all invariants must hold after T13 concurrent races");
}

#[test]
fn one_funded_team_per_account_across_linked_profiles() {
    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));

    let account_id = Uuid::now_v7();
    let team_a = Uuid::now_v7();
    let team_b = Uuid::now_v7();

    engine.register_account(account_id);
    engine.register_team(team_a);
    engine.register_team(team_b);

    // Two distinct login profiles linked to the same immutable account_id.
    engine
        .link_profile("macro|alice@work.example", account_id)
        .unwrap();
    engine
        .link_profile("macro|alice@rox.one", account_id)
        .unwrap();

    // First profile funds Team A.
    let contrib = engine
        .set_contribution_for_profile("macro|alice@work.example", team_a, 500 * GB)
        .expect("funding first team via profile 1 must succeed");
    assert_eq!(contrib.team_id, team_a);
    assert_eq!(contrib.consented_cap_bytes, 500 * GB);

    // Second profile attempting to fund Team B MUST fail with AlreadyFundingAnotherTeam.
    let err = engine
        .set_contribution_for_profile("macro|alice@rox.one", team_b, 200 * GB)
        .expect_err("funding a second team via linked profile must be rejected");
    assert!(matches!(
        err,
        StorageQuotaError::AlreadyFundingAnotherTeam {
            account_id: a,
            existing_team_id,
            requested_team_id,
        } if a == account_id && existing_team_id == team_a && requested_team_id == team_b
    ));

    // Team B remains at base B = 10 GB; no byte allocated twice.
    assert_eq!(
        engine.team_summary(team_b).unwrap().ceiling_bytes,
        TEAM_BASE_QUOTA_BYTES
    );

    // Updating Team A via the second linked profile succeeds because it is the same funded Team.
    let updated = engine
        .set_contribution_for_profile("macro|alice@rox.one", team_a, 600 * GB)
        .expect("updating the already funded team must succeed");
    assert_eq!(updated.consented_cap_bytes, 600 * GB);

    engine
        .verify_invariants()
        .expect("invariants must hold across linked profiles");
}

#[test]
fn zero_contribution_gives_no_team_bytes_and_spends_no_personal_quota() {
    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));

    let account_id = Uuid::now_v7();
    let team_id = Uuid::now_v7();
    engine.register_account(account_id);
    engine.register_team(team_id);

    // Default before explicit consent: C_i = 0, A_i = 0.
    let personal_default = engine.personal_summary(account_id).unwrap();
    assert_eq!(personal_default.consented_cap_bytes, 0);
    assert_eq!(personal_default.allocated_to_team_bytes, 0);
    assert_eq!(personal_default.available_bytes, PERSONAL_QUOTA_BYTES);

    // Explicitly setting C_i = 0 yields 0 team capacity and 0 personal allocation.
    let contrib = engine.set_contribution(account_id, team_id, 0).unwrap();
    assert_eq!(contrib.consented_cap_bytes, 0);
    assert_eq!(contrib.allocated_bytes, 0);

    let team_summary = engine.team_summary(team_id).unwrap();
    assert_eq!(team_summary.ceiling_bytes, TEAM_BASE_QUOTA_BYTES);
    assert_eq!(team_summary.active_contributor_count, 0);

    // Team cannot exceed B = 10 GB even with a C_i = 0 member.
    let err = engine
        .reserve_upload_at(
            StorageOwner::team(team_id),
            Uuid::now_v7(),
            TEAM_BASE_QUOTA_BYTES + 1,
            0,
            Duration::seconds(60),
            now,
        )
        .expect_err("C_i = 0 must not expand team capacity");
    assert!(matches!(err, StorageQuotaError::QuotaExceeded { .. }));

    // Member keeps full 1 TB personal quota.
    assert_eq!(
        engine.personal_summary(account_id).unwrap().available_bytes,
        PERSONAL_QUOTA_BYTES
    );

    engine.verify_invariants().unwrap();
}

#[test]
fn reservation_lifecycle_idempotency_and_actual_exceeds_reserved() {
    let t0 = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(t0));
    let account_id = Uuid::now_v7();
    let owner = StorageOwner::account(account_id);
    engine.register_account(account_id);

    // 1. Reserve 100 GB, reject commit with actual > reserved, then commit 70 GB twice idempotently.
    let commit_id = Uuid::now_v7();
    engine
        .reserve_upload_at(owner, commit_id, 100 * GB, 0, Duration::seconds(60), t0)
        .unwrap();

    let over_err = engine
        .commit_upload_at(commit_id, 100 * GB + 1, t0)
        .expect_err("actual_bytes > reserved_bytes must be rejected");
    assert!(matches!(
        over_err,
        StorageQuotaError::ActualExceedsReservation {
            upload_id,
            reserved_bytes,
            actual_bytes,
        } if upload_id == commit_id && reserved_bytes == 100 * GB && actual_bytes == 100 * GB + 1
    ));

    // Commit smaller actual size (70 GB) releases unused 30 GB back to available capacity.
    let committed_1 = engine.commit_upload_at(commit_id, 70 * GB, t0).unwrap();
    assert_eq!(committed_1.state, ReservationState::Committed);
    assert_eq!(committed_1.actual_bytes, Some(70 * GB));

    // Repeating commit with same actual_bytes is idempotent and does not double-charge.
    let committed_2 = engine.commit_upload_at(commit_id, 70 * GB, t0).unwrap();
    assert_eq!(committed_2, committed_1);

    // Calling release or expire on an already committed upload fails without mutating counters.
    assert!(matches!(
        engine.release_upload_at(commit_id, t0),
        Err(StorageQuotaError::ReservationAlreadyFinalized {
            state: ReservationState::Committed,
            ..
        })
    ));
    assert!(matches!(
        engine.expire_upload(commit_id, t0 + Duration::seconds(120)),
        Err(StorageQuotaError::ReservationAlreadyFinalized {
            state: ReservationState::Committed,
            ..
        })
    ));

    let summary_after_commit = engine.personal_summary(account_id).unwrap();
    assert_eq!(summary_after_commit.used_bytes, 70 * GB);
    assert_eq!(summary_after_commit.reserved_bytes, 0);
    assert_eq!(summary_after_commit.available_bytes, 930 * GB);

    // 2. Release idempotency.
    let release_id = Uuid::now_v7();
    engine
        .reserve_upload_at(owner, release_id, 50 * GB, 0, Duration::seconds(60), t0)
        .unwrap();
    let rel_1 = engine.release_upload_at(release_id, t0).unwrap();
    assert_eq!(rel_1.state, ReservationState::Released);
    let rel_2 = engine.release_upload_at(release_id, t0).unwrap();
    assert_eq!(rel_2, rel_1);
    assert!(matches!(
        engine.commit_upload_at(release_id, 10 * GB, t0),
        Err(StorageQuotaError::ReservationAlreadyFinalized {
            state: ReservationState::Released,
            ..
        })
    ));

    // 3. Expire idempotency and TTL enforcement.
    let expire_id = Uuid::now_v7();
    engine
        .reserve_upload_at(owner, expire_id, 40 * GB, 0, Duration::seconds(60), t0)
        .unwrap();
    assert!(
        engine
            .expire_stale_reservations(t0 + Duration::seconds(59))
            .is_empty()
    );

    let expired = engine.expire_stale_reservations(t0 + Duration::seconds(60));
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].upload_id, expire_id);
    assert_eq!(expired[0].state, ReservationState::Expired);

    // Repeating expire_upload is idempotent.
    let exp_again = engine
        .expire_upload(expire_id, t0 + Duration::seconds(120))
        .unwrap();
    assert_eq!(exp_again.state, ReservationState::Expired);
    assert!(matches!(
        engine.commit_upload_at(expire_id, 10 * GB, t0 + Duration::seconds(120)),
        Err(StorageQuotaError::ReservationAlreadyFinalized {
            state: ReservationState::Expired,
            ..
        })
    ));

    // Final counters reflect ONLY the 70 GB committed upload.
    let final_summary = engine.personal_summary(account_id).unwrap();
    assert_eq!(final_summary.used_bytes, 70 * GB);
    assert_eq!(final_summary.reserved_bytes, 0);
    assert_eq!(final_summary.available_bytes, 930 * GB);
    assert_eq!(engine.physical_pool_state().reserved_bytes, 0);
    assert_eq!(engine.physical_pool_state().usage_bytes, Some(70 * GB));

    engine.verify_invariants().unwrap();
}

#[test]
fn t14_contributor_exit_triggers_non_destructive_deficit_and_recovery() {
    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));

    let alice = Uuid::from_u128(10);
    let bob = Uuid::from_u128(20);
    let charlie = Uuid::from_u128(30);
    let team_id = Uuid::now_v7();

    engine.register_account(alice);
    engine.register_account(bob);
    engine.register_account(charlie);
    engine.register_team(team_id);

    // Alice has 100 GB personal usage and consents full U = 1 TB.
    // Bob has 1000 GB personal usage (0 free capacity) and consents U.
    commit_bytes(&engine, StorageOwner::account(alice), 100 * GB, now);
    commit_bytes(
        &engine,
        StorageOwner::account(bob),
        PERSONAL_QUOTA_BYTES,
        now,
    );
    engine
        .set_contribution(alice, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();
    engine
        .set_contribution(bob, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();

    // Team writes 510 GB (10 GB base + 500 GB from Alice).
    commit_bytes(&engine, StorageOwner::team(team_id), 510 * GB, now);
    assert_eq!(
        engine
            .personal_summary(alice)
            .unwrap()
            .allocated_to_team_bytes,
        500 * GB
    );
    assert_eq!(
        engine.personal_summary(alice).unwrap().available_bytes,
        400 * GB
    );

    let physical_usage_before_leave = engine.physical_pool_state().usage_bytes;

    // Alice leaves Team while Bob has 0 available capacity -> Team enters deficit without deleting anything.
    let outcome = engine.leave_team(alice, team_id).unwrap();
    assert_eq!(outcome.released_allocated_bytes, 500 * GB);
    assert_eq!(outcome.team_deficit_bytes, 500 * GB);
    assert_eq!(outcome.personal_available_bytes, 900 * GB);

    // Alice's personal quota is 100% restored; zero bytes transferred to Alice.
    let alice_after = engine.personal_summary(alice).unwrap();
    assert_eq!(alice_after.used_bytes, 100 * GB);
    assert_eq!(alice_after.allocated_to_team_bytes, 0);
    assert_eq!(alice_after.funded_team_id, None);
    assert_eq!(alice_after.available_bytes, 900 * GB);

    // Team preserves all 510 GB (nothing deleted), enters deficit mode (500 GB), physical pool unchanged.
    let team_in_deficit = engine.team_summary(team_id).unwrap();
    assert_eq!(team_in_deficit.used_bytes, 510 * GB);
    assert_eq!(team_in_deficit.deficit_bytes, 500 * GB);
    assert_eq!(team_in_deficit.available_bytes, 0);
    assert_eq!(
        engine.physical_pool_state().usage_bytes,
        physical_usage_before_leave,
        "deficit must remain counted once in physical pool without double-subtraction"
    );

    // New write-increasing operation on Team MUST fail with TeamInDeficit.
    let write_err = engine
        .reserve_upload_at(
            StorageOwner::team(team_id),
            Uuid::now_v7(),
            1 * GB,
            0,
            Duration::seconds(60),
            now,
        )
        .expect_err("writes must be blocked while team is in deficit");
    assert!(matches!(
        write_err,
        StorageQuotaError::TeamInDeficit {
            team_id: tid,
            deficit_bytes: 500_000_000_000,
        } if tid == team_id
    ));

    // Reading/exporting summaries and deleting objects STILL work in deficit mode and pay down deficit.
    engine
        .delete_object(StorageOwner::team(team_id), 200 * GB)
        .expect("delete_object must work while team is in deficit");
    let team_after_delete = engine.team_summary(team_id).unwrap();
    assert_eq!(team_after_delete.used_bytes, 310 * GB);
    assert_eq!(team_after_delete.deficit_bytes, 300 * GB);
    assert_eq!(team_after_delete.available_bytes, 0);

    // Adding new contributor Charlie with 1 TB resolves the remaining 300 GB deficit.
    let charlie_contrib = engine
        .set_contribution(charlie, team_id, PERSONAL_QUOTA_BYTES)
        .expect("adding contributor must resolve deficit");
    assert_eq!(charlie_contrib.allocated_bytes, 300 * GB);

    let team_recovered = engine.team_summary(team_id).unwrap();
    assert_eq!(team_recovered.deficit_bytes, 0);
    assert_eq!(team_recovered.ceiling_bytes, 1_010 * GB);
    assert_eq!(team_recovered.available_bytes, 700 * GB);

    // Team writes succeed again after deficit is resolved.
    commit_bytes(&engine, StorageOwner::team(team_id), 50 * GB, now);
    assert_eq!(engine.team_summary(team_id).unwrap().used_bytes, 360 * GB);
    assert_eq!(
        engine.team_summary(team_id).unwrap().available_bytes,
        650 * GB
    );

    engine
        .verify_invariants()
        .expect("all invariants must hold across T14 deficit and recovery");
}

/// AE15 via contribution lowering (not exit): capping a member below the
/// covered team usage rejects new team growth locally, leaves every existing
/// byte untouched, keeps unrelated actions working, and recovers on restore.
#[test]
fn ae15_lowering_contribution_blocks_team_growth_without_deleting_data() {
    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));

    let alice = Uuid::from_u128(110);
    let team_id = Uuid::now_v7();
    engine.register_account(alice);
    engine.register_team(team_id);

    commit_bytes(&engine, StorageOwner::account(alice), 100 * GB, now);
    engine
        .set_contribution(alice, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();
    // Shared disk occupied: 10 GB base + 500 GB covered by Alice.
    commit_bytes(&engine, StorageOwner::team(team_id), 510 * GB, now);
    assert_eq!(engine.team_summary(team_id).unwrap().deficit_bytes, 0);

    // Lowering Alice's cap below the covered usage enters deficit mode.
    engine
        .update_contribution(alice, team_id, 100 * GB)
        .unwrap();
    let deficit = engine.team_summary(team_id).unwrap();
    assert_eq!(deficit.ceiling_bytes, 110 * GB);
    assert_eq!(deficit.deficit_bytes, 400 * GB);
    assert_eq!(deficit.available_bytes, 0);

    // New team growth is rejected locally with the deficit cause.
    let write_err = engine
        .reserve_upload_at(
            StorageOwner::team(team_id),
            Uuid::now_v7(),
            1 * GB,
            0,
            Duration::seconds(60),
            now,
        )
        .expect_err("writes must be blocked while team is in deficit");
    assert!(matches!(
        write_err,
        StorageQuotaError::TeamInDeficit {
            deficit_bytes: 400_000_000_000,
            ..
        }
    ));

    // No bytes were deleted by the transition.
    assert_eq!(engine.team_summary(team_id).unwrap().used_bytes, 510 * GB);

    // Unaffected actions keep working: reads, personal writes, paydown.
    assert_eq!(
        engine.personal_summary(alice).unwrap().available_bytes,
        800 * GB
    );
    let personal_upload = Uuid::now_v7();
    engine
        .reserve_upload_at(
            StorageOwner::account(alice),
            personal_upload,
            1 * GB,
            0,
            Duration::seconds(60),
            now,
        )
        .expect("personal writes must keep working in team deficit");
    engine.release_upload(personal_upload).unwrap();
    engine
        .delete_object(StorageOwner::team(team_id), 100 * GB)
        .expect("paydown must work while team is in deficit");
    assert_eq!(
        engine.team_summary(team_id).unwrap().deficit_bytes,
        300 * GB
    );

    // Recovery: restoring the cap clears the deficit and reopens team writes.
    engine
        .update_contribution(alice, team_id, PERSONAL_QUOTA_BYTES)
        .unwrap();
    let recovered = engine.team_summary(team_id).unwrap();
    assert_eq!(recovered.deficit_bytes, 0);
    assert_eq!(recovered.available_bytes, 500 * GB);
    let team_upload = Uuid::now_v7();
    engine
        .reserve_upload_at(
            StorageOwner::team(team_id),
            team_upload,
            1 * GB,
            0,
            Duration::seconds(60),
            now,
        )
        .expect("team writes must resume after recovery");
    engine.release_upload(team_upload).unwrap();
    assert_eq!(engine.team_summary(team_id).unwrap().used_bytes, 410 * GB);

    engine
        .verify_invariants()
        .expect("all invariants must hold across AE15 cap lowering and recovery");
}

#[test]
fn transfer_ownership_and_reconciliation_zero_drift() {
    let now = Utc::now();
    let engine = StorageQuotaEngine::new(large_healthy_pool(now));

    let alice = Uuid::now_v7();
    let bob = Uuid::now_v7();
    let team_id = Uuid::now_v7();
    engine.register_account(alice);
    engine.register_account(bob);
    engine.register_team(team_id);

    let alice_owner = StorageOwner::account(alice);
    let bob_owner = StorageOwner::account(bob);
    let team_owner = StorageOwner::team(team_id);

    engine.set_contribution(alice, team_id, 500 * GB).unwrap();

    // Alice uploads 120 GB, holds one 30 GB active reservation.
    commit_bytes(&engine, alice_owner, 120 * GB, now);
    let pending_upload = Uuid::now_v7();
    engine
        .reserve_upload_at(
            alice_owner,
            pending_upload,
            30 * GB,
            0,
            Duration::seconds(60),
            now,
        )
        .unwrap();

    // Transfer 80 GB from Alice -> Team (idempotent on same transfer upload_id).
    let transfer_id = Uuid::now_v7();
    let receipt_1 = engine
        .transfer_ownership_at(alice_owner, team_owner, 80 * GB, transfer_id, now)
        .expect("transfer Alice -> Team must succeed");
    let receipt_2 = engine
        .transfer_ownership_at(alice_owner, team_owner, 80 * GB, transfer_id, now)
        .expect("repeating transfer with same upload_id must be idempotent");
    assert_eq!(receipt_1.transferred_bytes, 80 * GB);
    assert_eq!(receipt_2, receipt_1);

    // Transfer exceeding receiver quota fails without modifying source.
    commit_bytes(&engine, bob_owner, 990 * GB, now);
    let fail_transfer = engine
        .transfer_ownership_at(team_owner, bob_owner, 20 * GB, Uuid::now_v7(), now)
        .expect_err("transfer exceeding receiver quota must fail");
    assert!(matches!(
        fail_transfer,
        StorageQuotaError::QuotaExceeded { .. }
    ));
    assert_eq!(engine.team_summary(team_id).unwrap().used_bytes, 80 * GB);

    // Reconcile both owners against live object totals: delta MUST be 0.
    let alice_report = engine.reconcile_owner_usage(alice_owner, 40 * GB).unwrap();
    assert!(alice_report.is_consistent());
    assert_eq!(alice_report.used_delta_bytes, 0);
    assert_eq!(alice_report.reserved_delta_bytes, 0);
    assert_eq!(alice_report.ledger_reserved_bytes, 30 * GB);

    let team_report = engine.reconcile_owner_usage(team_owner, 80 * GB).unwrap();
    assert!(team_report.is_consistent());
    assert_eq!(team_report.used_delta_bytes, 0);
    assert_eq!(team_report.reserved_delta_bytes, 0);
    assert_eq!(team_report.allocation_delta_bytes, 0);
    assert_eq!(team_report.contributor_allocated_bytes, 70 * GB);

    // Non-zero observed drift is reported accurately.
    let drift_report = engine.reconcile_owner_usage(team_owner, 75 * GB).unwrap();
    assert!(!drift_report.is_consistent());
    assert_eq!(drift_report.used_delta_bytes, 5 * GB);

    engine.verify_invariants().unwrap();
}

#[test]
fn shared_physical_pool_parallel_race_staleness_and_encryption_overhead() {
    let now = Utc::now();
    // Physical pool: limit 100 GB, usage 85 GB, safety_margin 5 GB => safe_available = 10 GB.
    let pool =
        PhysicalPoolState::new_healthy(DEFAULT_PHYSICAL_POOL_ID, 100 * GB, 85 * GB, 5 * GB, now);
    let engine = Arc::new(StorageQuotaEngine::new(pool));

    let account_id = Uuid::now_v7();
    let team_id = Uuid::now_v7();
    engine.register_account(account_id);
    engine.register_team(team_id);

    let personal_owner = StorageOwner::account(account_id);
    let team_owner = StorageOwner::team(team_id);

    // Two parallel reserves (personal 6 GB + team 6 GB) competing for 10 GB physical pool -> exactly 1 succeeds!
    let barrier = Arc::new(Barrier::new(2));
    let eng1 = Arc::clone(&engine);
    let bar1 = Arc::clone(&barrier);
    let t1 = thread::spawn(move || {
        bar1.wait();
        eng1.reserve_upload_at(
            personal_owner,
            Uuid::now_v7(),
            6 * GB,
            0,
            Duration::seconds(60),
            now,
        )
    });

    let eng2 = Arc::clone(&engine);
    let bar2 = Arc::clone(&barrier);
    let t2 = thread::spawn(move || {
        bar2.wait();
        eng2.reserve_upload_at(
            team_owner,
            Uuid::now_v7(),
            6 * GB,
            0,
            Duration::seconds(60),
            now,
        )
    });

    let r1 = t1.join().expect("thread 1 must not panic");
    let r2 = t2.join().expect("thread 2 must not panic");

    let successes = [r1.is_ok(), r2.is_ok()]
        .into_iter()
        .filter(|ok| *ok)
        .count();
    let physical_exhausted = [
        matches!(r1, Err(StorageQuotaError::PhysicalPoolExhausted { .. })),
        matches!(r2, Err(StorageQuotaError::PhysicalPoolExhausted { .. })),
    ]
    .into_iter()
    .filter(|m| *m)
    .count();

    assert_eq!(
        successes, 1,
        "only one 6 GB reserve fits inside 10 GB physical pool"
    );
    assert_eq!(
        physical_exhausted, 1,
        "losing reserve must fail with PhysicalPoolExhausted"
    );

    let pool_after = engine.physical_pool_state();
    assert_eq!(pool_after.reserved_bytes, 6 * GB);
    assert_eq!(pool_after.safe_available(now).unwrap(), 4 * GB);

    // Encryption overhead counts against physical pool safe_available (4 GB left; 3.5 GB + 0.6 GB = 4.1 GB fails).
    let overhead_err = engine
        .reserve_upload_at(
            personal_owner,
            Uuid::now_v7(),
            3_500_000_000,
            600_000_000,
            Duration::seconds(60),
            now,
        )
        .expect_err("encryption overhead pushing past physical safe_available must fail");
    assert!(matches!(
        overhead_err,
        StorageQuotaError::PhysicalPoolExhausted {
            requested_bytes: 4_100_000_000,
            available_bytes: 4_000_000_000,
            ..
        }
    ));

    // Stale physical observation pauses writes in strict mode.
    let stale_time = now + Duration::seconds(pool_after.max_age_secs + 1);
    let stale_err = engine
        .reserve_upload_at(
            personal_owner,
            Uuid::now_v7(),
            1 * GB,
            0,
            Duration::seconds(60),
            stale_time,
        )
        .expect_err("stale physical pool observation must pause writes");
    assert!(matches!(
        stale_err,
        StorageQuotaError::PhysicalPoolUnknownOrStale { .. }
    ));

    // Unknown physical limit (`None`) pauses writes in strict mode.
    engine.observe_physical_pool(None, Some(85 * GB), 5 * GB, now);
    let unknown_err = engine
        .reserve_upload_at(
            personal_owner,
            Uuid::now_v7(),
            1 * GB,
            0,
            Duration::seconds(60),
            now,
        )
        .expect_err("unknown physical limit must pause writes");
    assert!(matches!(
        unknown_err,
        StorageQuotaError::PhysicalPoolUnknownOrStale { .. }
    ));

    engine
        .verify_invariants()
        .expect("invariants must hold across physical pool tests");
}
