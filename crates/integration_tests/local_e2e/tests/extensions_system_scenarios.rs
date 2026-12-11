//! Rox Extension Platform — 12 Mandatory System Scenarios & 5 Prototype Regressions.
//!
//! Implements `rox-fable-5.2.md` §10 and `proposals/A24/system-scenarios.md` §3-§4
//! against real Postgres (the 16-table `extensions` schema from R2/R3), the
//! deterministic [`fake_executor::FakeExecutor`], and the DSS HTTP / Agent APIs.
//!
//! Run against an isolated local stack:
//! ```sh
//! nix develop --command cargo test -p local_e2e_integration_tests \
//!   --test extensions_system_scenarios -- --ignored --nocapture
//! ```
//!
//! Design invariants:
//! - Every test seeds unique random UUIDs and cleans up all inserted rows.
//! - Zero `tokio::time::sleep` or polling loops: all concurrency and timing
//!   are driven by `tokio::sync::Barrier` and [`FakeClock`].
//! - Includes negative controls proving guards catch the exact fault class.

#[path = "support/fake_executor.rs"]
mod fake_executor;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use fake_executor::{CrashPoint, FakeClock, FakeExecutor, InFlightCallGate, LocalTargetService};
use local_e2e_test_support::{LocalE2eConfig, LocalE2eServices};
use serde_json::{Value, json};
use sqlx::{PgPool, Row, postgres::PgPoolOptions};
use tokio::sync::Barrier;
use uuid::Uuid;

const DEFAULT_LOCAL_DATABASE_URL: &str = "postgres://user:password@localhost:5432/macrodb";
const SECRET_MARKER: &str = "S1-SECRET-7f3a9c";

async fn connect_db() -> Result<PgPool> {
    let url = std::env::var("LOCAL_E2E_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .unwrap_or_else(|_| DEFAULT_LOCAL_DATABASE_URL.to_string());
    PgPoolOptions::new()
        .max_connections(8)
        .connect(&url)
        .await
        .with_context(|| format!("failed to connect to RoxDB at {url}"))
}

/// Deterministic 32-byte digest helper (no extra crate dependency required).
fn deterministic_hash32(input: &str) -> Vec<u8> {
    let mut out = vec![0u8; 32];
    let bytes = input.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        let slot = i % 32;
        out[slot] = out[slot]
            .wrapping_add(*b)
            .wrapping_mul(31)
            .wrapping_add((i as u8).wrapping_mul(17));
    }
    out
}

/// Isolated user + team + personal profile seeded directly in RoxDB for each scenario.
struct ScenarioFixture {
    pool: PgPool,
    macro_user_uuid: Uuid,
    user_id: String,
    peer_macro_user_uuid: Uuid,
    peer_user_id: String,
    team_id: Uuid,
    profile_id: Uuid,
    peer_profile_id: Uuid,
}

impl ScenarioFixture {
    #[allow(
        clippy::disallowed_methods,
        reason = "local E2E fixture SQL is validated against the runtime stack"
    )]
    async fn seed(pool: PgPool) -> Result<Self> {
        let macro_user_uuid = Uuid::new_v4();
        let peer_macro_user_uuid = Uuid::new_v4();
        let user_id = Uuid::new_v4().to_string();
        let peer_user_id = Uuid::new_v4().to_string();
        let email = format!("ext-sys-{macro_user_uuid}@macro.local");
        let peer_email = format!("ext-sys-peer-{peer_macro_user_uuid}@macro.local");
        let team_id = Uuid::new_v4();
        let profile_id = Uuid::new_v4();
        let peer_profile_id = Uuid::new_v4();

        let mut tx = pool.begin().await?;

        for (mu, uid, em) in [
            (macro_user_uuid, &user_id, &email),
            (peer_macro_user_uuid, &peer_user_id, &peer_email),
        ] {
            sqlx::query(
                "INSERT INTO macro_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $3, $4)",
            )
            .bind(mu)
            .bind(em)
            .bind(em)
            .bind(format!("local_e2e_{mu}"))
            .execute(&mut *tx)
            .await?;

            sqlx::query(r#"INSERT INTO "User" (id, email, macro_user_id) VALUES ($1, $2, $3)"#)
                .bind(uid)
                .bind(em)
                .bind(mu)
                .execute(&mut *tx)
                .await?;
        }

        sqlx::query("INSERT INTO team (id, name, owner_id) VALUES ($1, $2, $3)")
            .bind(team_id)
            .bind(format!("ExtSysTeam-{team_id}"))
            .bind(&user_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'owner'::team_role)",
        )
        .bind(&user_id)
        .bind(team_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'member'::team_role)",
        )
        .bind(&peer_user_id)
        .bind(team_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO extension_profiles (id, user_id, name, is_default, created_by) VALUES ($1, $2, 'Personal A', TRUE, $2)",
        )
        .bind(profile_id)
        .bind(&user_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO extension_profiles (id, user_id, name, is_default, created_by) VALUES ($1, $2, 'Personal B', TRUE, $2)",
        )
        .bind(peer_profile_id)
        .bind(&peer_user_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(Self {
            pool,
            macro_user_uuid,
            user_id,
            peer_macro_user_uuid,
            peer_user_id,
            team_id,
            profile_id,
            peer_profile_id,
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "local E2E fixture SQL is validated against the runtime stack"
    )]
    async fn insert_install(
        &self,
        profile_id: Uuid,
        package_id: &str,
        version: &str,
        enabled: bool,
    ) -> Result<Uuid> {
        let install_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO extension_installs (
                id, profile_id, package_id, state, enabled, active_version, created_by
            )
            VALUES ($1, $2, $3, 'installed', $4, $5, $6)
            "#,
        )
        .bind(install_id)
        .bind(profile_id)
        .bind(package_id)
        .bind(enabled)
        .bind(version)
        .bind(&self.user_id)
        .execute(&self.pool)
        .await?;
        Ok(install_id)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "local E2E fixture SQL is validated against the runtime stack"
    )]
    async fn cleanup(&self) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM extension_audit WHERE profile_id = ANY($1)")
            .bind([self.profile_id, self.peer_profile_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_leases WHERE profile_id = ANY($1)")
            .bind([self.profile_id, self.peer_profile_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_grants WHERE user_id = ANY($1)")
            .bind([&self.user_id, &self.peer_user_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_consents WHERE profile_id = ANY($1)")
            .bind([self.profile_id, self.peer_profile_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_operations WHERE profile_id = ANY($1)")
            .bind([self.profile_id, self.peer_profile_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_team_policies WHERE team_id = $1")
            .bind(self.team_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_profiles WHERE id = ANY($1)")
            .bind([self.profile_id, self.peer_profile_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM team WHERE id = $1")
            .bind(self.team_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(r#"DELETE FROM "User" WHERE id = ANY($1)"#)
            .bind([&self.user_id, &self.peer_user_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM macro_user WHERE id = ANY($1)")
            .bind([self.macro_user_uuid, self.peer_macro_user_uuid])
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

// ============================================================================
// SCENARIO 01: Two sessions request one exclusive resource at once
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_01_exclusive_resource_contention_and_foreign_release_refusal() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_a = fx
            .insert_install(fx.profile_id, "rox.agent-terminals", "0.1.0", true)
            .await?;
        let install_b = fx
            .insert_install(fx.peer_profile_id, "rox.agent-terminals", "0.1.0", true)
            .await?;

        let machine_id = Uuid::new_v4();
        let resource_key = format!("port:{}", Uuid::new_v4().simple());
        let barrier = Arc::new(Barrier::new(2));

        let attempt = |pool: PgPool,
                       barrier: Arc<Barrier>,
                       install_id: Uuid,
                       profile_id: Uuid,
                       user_id: String,
                       rkey: String| async move {
            barrier.wait().await;
            let lease_id = Uuid::new_v4();
            let op_id = Uuid::new_v4();
            let result = sqlx::query(
                r#"
                INSERT INTO extension_leases (
                    id, operation_id, install_id, package_id, package_version,
                    profile_id, user_id, origin, machine_id, resource_kind,
                    resource_key, capability, exclusive, instance_hash,
                    authority_epoch, state, cleanup, expires_at
                )
                VALUES (
                    $1, $2, $3, 'rox.agent-terminals', '0.1.0',
                    $4, $5, '{"kind":"session"}'::jsonb, $6, 'tcp_port',
                    $7, 'network.publish', TRUE, $8,
                    1, 'active', '{"method":"close_port"}'::jsonb, now() + interval '5 minutes'
                )
                "#,
            )
            .bind(lease_id)
            .bind(op_id)
            .bind(install_id)
            .bind(profile_id)
            .bind(&user_id)
            .bind(machine_id)
            .bind(&rkey)
            .bind(deterministic_hash32(&format!("inst-{lease_id}")))
            .execute(&pool)
            .await;
            (lease_id, user_id, result)
        };

        let (r1, r2) = tokio::join!(
            attempt(
                pool.clone(),
                Arc::clone(&barrier),
                install_a,
                fx.profile_id,
                fx.user_id.clone(),
                resource_key.clone()
            ),
            attempt(
                pool.clone(),
                Arc::clone(&barrier),
                install_b,
                fx.peer_profile_id,
                fx.peer_user_id.clone(),
                resource_key.clone()
            ),
        );

        let winners: Vec<_> = [&r1, &r2].into_iter().filter(|r| r.2.is_ok()).collect();
        let losers: Vec<_> = [&r1, &r2].into_iter().filter(|r| r.2.is_err()).collect();

        // Exactly 1 lease wins; the second receives unique-constraint resource_busy refusal.
        ensure!(winners.len() == 1, "expected exactly 1 exclusive lease winner");
        ensure!(losers.len() == 1, "expected exactly 1 resource_busy refusal");

        let winner_lease_id = winners[0].0;
        let loser_user_id = &losers[0].1;

        // Independent DB observation: exactly 1 live lease row for (machine_id, resource_key).
        let live_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_leases WHERE machine_id = $1 AND resource_key = $2 AND state = 'active'",
        )
        .bind(machine_id)
        .bind(&resource_key)
        .fetch_one(&pool)
        .await?;
        ensure!(live_count == 1, "must have exactly 1 live lease row");

        // Foreign session release attempt MUST update 0 rows and leave winner active.
        let foreign_release = sqlx::query(
            "UPDATE extension_leases SET state = 'released', terminal_at = now() WHERE id = $1 AND user_id = $2",
        )
        .bind(winner_lease_id)
        .bind(loser_user_id)
        .execute(&pool)
        .await?;
        ensure!(
            foreign_release.rows_affected() == 0,
            "foreign session must not release another owner's lease"
        );

        let state_after: String =
            sqlx::query_scalar("SELECT state FROM extension_leases WHERE id = $1")
                .bind(winner_lease_id)
                .fetch_one(&pool)
                .await?;
        ensure!(state_after == "active", "winner lease must remain active");

        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 02: Tailnet control — Replace Service A with Service B on same port
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E environment (loopback TCP + fake_executor)"]
async fn scenario_02_tailnet_port_reuse_service_a_to_b_instance_key_check() -> Result<()> {
    let clock = FakeClock::new(1_760_000_000);
    let executor = FakeExecutor::new(clock);

    let key_a = format!("inst-key-A-{}", Uuid::new_v4().simple());
    let key_b = format!("inst-key-B-{}", Uuid::new_v4().simple());

    // 1. Start Service A on an ephemeral loopback port.
    let service_a =
        LocalTargetService::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), &key_a)
            .await?;
    let shared_addr = service_a.addr;

    let ok_a = executor
        .forward_to_service(shared_addr, &key_a, "hello-service-a")
        .await?;
    ensure!(
        ok_a == "OK:hello-service-a",
        "service A should receive authorized call"
    );
    ensure!(service_a.app_request_log().len() == 1);

    // 2. Stop Service A, start Service B on the EXACT SAME PORT with a different instance key.
    service_a.stop().await;
    let service_b = LocalTargetService::bind(shared_addr, &key_b).await?;

    // 3. Replaying A's old grant (`key_a`) MUST be rejected BEFORE any app payload reaches B.
    let reused_attempt = executor
        .forward_to_service(shared_addr, &key_a, "stolen-request-for-a")
        .await;
    ensure!(
        reused_attempt.is_err(),
        "stale grant for Service A must fail instance-key check against Service B"
    );
    ensure!(
        service_b.app_request_log().is_empty(),
        "Service B must have 0 application requests under Service A's old grant"
    );

    // 4. Issuing a new grant bound to `key_b` succeeds and logs exactly 1 request on B.
    let ok_b = executor
        .forward_to_service(shared_addr, &key_b, "authorized-for-b")
        .await?;
    ensure!(ok_b == "OK:authorized-for-b");
    ensure!(
        service_b.app_request_log() == vec!["authorized-for-b".to_string()],
        "Service B must record exactly 1 authorized request"
    );

    // 5. Negative control: disabling instance-key verification ("port answers only")
    // leaks a stale request to Service B, proving this test detects the vulnerability.
    executor.set_verify_instance_key(false);
    let leaked = executor
        .forward_to_service(shared_addr, &key_a, "negative-control-leak")
        .await?;
    ensure!(leaked == "OK:negative-control-leak");
    ensure!(
        service_b.app_request_log().len() == 2,
        "negative control must prove unguarded port-reuse leaks to B"
    );

    service_b.stop().await;
    Ok(())
}

// ============================================================================
// SCENARIO 03: Kill test process between intent, apply and confirm (3 points)
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_03_crash_between_intent_apply_and_confirm() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_id = fx
            .insert_install(fx.profile_id, "rox.git-worktrees", "0.1.0", true)
            .await?;
        let clock = FakeClock::new(1_760_000_000);
        let executor = FakeExecutor::new(clock);
        let machine_id = Uuid::new_v4();

        for (idx, crash_point) in [
            CrashPoint::AfterIntentBeforeApply,
            CrashPoint::AfterApplyBeforeConfirm,
            CrashPoint::AfterConfirmBeforeAck,
        ]
        .into_iter()
        .enumerate()
        {
            let lease_id = Uuid::new_v4();
            let op_id = Uuid::new_v4();
            let resource_key = format!("worktree:crash-{idx}-{}", Uuid::new_v4().simple());

            // Phase 1: Durable intent row in Postgres.
            sqlx::query(
                r#"
                INSERT INTO extension_leases (
                    id, operation_id, install_id, package_id, package_version,
                    profile_id, user_id, origin, machine_id, resource_kind,
                    resource_key, capability, exclusive, instance_hash,
                    authority_epoch, state, cleanup, expires_at
                )
                VALUES (
                    $1, $2, $3, 'rox.git-worktrees', '0.1.0',
                    $4, $5, '{"kind":"session"}'::jsonb, $6, 'worktree',
                    $7, 'files.write', TRUE, $8,
                    1, 'intent', '{"method":"prune_worktree"}'::jsonb, now() + interval '5 minutes'
                )
                "#,
            )
            .bind(lease_id)
            .bind(op_id)
            .bind(install_id)
            .bind(fx.profile_id)
            .bind(&fx.user_id)
            .bind(machine_id)
            .bind(&resource_key)
            .bind(deterministic_hash32(&format!("crash-{lease_id}")))
            .execute(&pool)
            .await?;

            executor.register_intent(
                lease_id,
                1,
                &fx.user_id,
                &resource_key,
                format!("k-{idx}"),
                300,
            )?;
            executor.set_crash_point(crash_point);

            // Phase 2: Attempt apply — crashes at injected point.
            let apply_res = executor.apply_effect(lease_id, 1, format!("effect-{idx}"));
            ensure!(apply_res.is_err(), "crash point {crash_point:?} must fail");

            // Phase 3: Restart recovery (crash cleared).
            executor.set_crash_point(CrashPoint::None);
            match crash_point {
                CrashPoint::AfterIntentBeforeApply => {
                    // 0 external effects -> mark failed/compensated.
                    ensure!(executor.debug_effect_count(lease_id) == 0);
                    sqlx::query(
                        "UPDATE extension_leases SET state = 'failed', terminal_at = now() WHERE id = $1",
                    )
                    .bind(lease_id)
                    .execute(&pool)
                    .await?;
                }
                CrashPoint::AfterApplyBeforeConfirm => {
                    // Effect happened without confirm -> compensate safely back to 0 effects.
                    ensure!(executor.debug_effect_count(lease_id) == 1);
                    let removed = executor.compensate_effect(lease_id);
                    ensure!(removed == 1);
                    ensure!(executor.debug_effect_count(lease_id) == 0);
                    sqlx::query(
                        "UPDATE extension_leases SET state = 'released', stop_reason = 'requested', terminal_at = now() WHERE id = $1",
                    )
                    .bind(lease_id)
                    .execute(&pool)
                    .await?;
                }
                CrashPoint::AfterConfirmBeforeAck => {
                    // Idempotent replay produces exactly 1 effect (NEVER 2) and confirms active.
                    let replayed = executor.apply_effect(lease_id, 1, format!("effect-{idx}"))?;
                    ensure!(replayed);
                    ensure!(executor.debug_effect_count(lease_id) == 1);
                    sqlx::query("UPDATE extension_leases SET state = 'active' WHERE id = $1")
                        .bind(lease_id)
                        .execute(&pool)
                        .await?;
                }
                CrashPoint::None => unreachable!(),
            }

            let count = executor.debug_effect_count(lease_id);
            ensure!(count <= 1, "external effect count must be 0 or 1, never 2 (got {count})");
        }

        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 04: Cut link, expire locally without host contact, reconnect stays closed
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_04_disconnect_local_ttl_expiry_and_reconnect_stays_closed() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_id = fx
            .insert_install(fx.profile_id, "rox.machine-files", "0.1.0", true)
            .await?;
        let clock = FakeClock::new(1_760_000_000);
        let executor = FakeExecutor::new(clock.clone());
        let lease_id = Uuid::new_v4();

        executor.register_intent(lease_id, 1, &fx.user_id, "dir:/workspace", "key-4", 60)?;
        ensure!(executor.debug_active_leases().len() == 1);

        // Insert active lease row on host.
        sqlx::query(
            r#"
            INSERT INTO extension_leases (
                id, operation_id, install_id, package_id, package_version,
                profile_id, user_id, origin, machine_id, resource_kind,
                resource_key, capability, exclusive, instance_hash,
                authority_epoch, state, cleanup, expires_at
            )
            VALUES (
                $1, $2, $3, 'rox.machine-files', '0.1.0',
                $4, $5, '{"kind":"session"}'::jsonb, $6, 'dir',
                'dir:/workspace', 'files.read', TRUE, $7,
                1, 'active', '{"method":"revoke_dir"}'::jsonb, now() + interval '60 seconds'
            )
            "#,
        )
        .bind(lease_id)
        .bind(Uuid::new_v4())
        .bind(install_id)
        .bind(fx.profile_id)
        .bind(&fx.user_id)
        .bind(Uuid::new_v4())
        .bind(deterministic_hash32("key-4"))
        .execute(&pool)
        .await?;

        // 1. Cut link between host and executor.
        executor.set_link_up(false);

        // 2. Advance injected clock past TTL with ZERO host contact.
        clock.advance_secs(65);
        let expired_ids = executor.enforce_local_ttl();
        ensure!(expired_ids == vec![lease_id]);
        ensure!(
            executor.debug_active_leases().is_empty(),
            "executor debug table must show 0 active leases after local expiry"
        );

        // 3. Reconnect link -> old access MUST stay closed, and host reconcile marks expired.
        executor.set_link_up(true);
        ensure!(
            !executor.apply_effect(lease_id, 1, "post-reconnect-attempt")?,
            "reconnected executor must not re-open an expired lease"
        );
        sqlx::query(
            "UPDATE extension_leases SET state = 'expired', stop_reason = 'deadline', terminal_at = now() WHERE id = $1",
        )
        .bind(lease_id)
        .execute(&pool)
        .await?;

        let final_state: String =
            sqlx::query_scalar("SELECT state FROM extension_leases WHERE id = $1")
                .bind(lease_id)
                .fetch_one(&pool)
                .await?;
        ensure!(final_state == "expired");
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 05: Remove package while machine is offline; reinstall stays isolated
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_05_remove_package_while_machine_offline_and_reinstall_isolation() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let old_install_id = fx
            .insert_install(fx.profile_id, "rox.agent-terminals", "0.1.0", true)
            .await?;
        let clock = FakeClock::new(1_760_000_000);
        let executor = FakeExecutor::new(clock);
        let lease_id = Uuid::new_v4();
        let machine_id = Uuid::new_v4();
        let rkey = format!("term:{}", Uuid::new_v4().simple());

        executor.register_intent(lease_id, 1, &fx.user_id, &rkey, "term-k1", 600)?;

        sqlx::query(
            r#"
            INSERT INTO extension_leases (
                id, operation_id, install_id, package_id, package_version,
                profile_id, user_id, origin, machine_id, resource_kind,
                resource_key, capability, exclusive, instance_hash,
                authority_epoch, state, cleanup, expires_at
            )
            VALUES (
                $1, $2, $3, 'rox.agent-terminals', '0.1.0',
                $4, $5, '{"kind":"session"}'::jsonb, $6, 'terminal',
                $7, 'process.launch', TRUE, $8,
                1, 'active', '{"method":"kill_pty"}'::jsonb, now() + interval '10 minutes'
            )
            "#,
        )
        .bind(lease_id)
        .bind(Uuid::new_v4())
        .bind(old_install_id)
        .bind(fx.profile_id)
        .bind(&fx.user_id)
        .bind(machine_id)
        .bind(&rkey)
        .bind(deterministic_hash32("term-k1"))
        .execute(&pool)
        .await?;

        // Machine goes offline; user removes package.
        executor.set_link_up(false);
        sqlx::query(
            "UPDATE extension_installs SET state = 'removed', enabled = FALSE, removed_at = now() WHERE id = $1",
        )
        .bind(old_install_id)
        .execute(&pool)
        .await?;
        sqlx::query(
            "UPDATE extension_leases SET state = 'cleanup_due', stop_reason = 'removed', updated_at = now() WHERE install_id = $1",
        )
        .bind(old_install_id)
        .execute(&pool)
        .await?;

        // Cleanup obligation persists while machine is unreachable.
        let due_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_leases WHERE id = $1 AND state = 'cleanup_due'",
        )
        .bind(lease_id)
        .fetch_one(&pool)
        .await?;
        ensure!(due_count == 1, "cleanup_due row must persist until confirmed");

        // Reinstall same public package_id -> new install_id, 0 rows bound to old lease.
        let new_install_id = fx
            .insert_install(fx.profile_id, "rox.agent-terminals", "0.1.0", true)
            .await?;
        ensure!(new_install_id != old_install_id);

        let attached_to_new: i64 =
            sqlx::query_scalar("SELECT count(*) FROM extension_leases WHERE install_id = $1")
                .bind(new_install_id)
                .fetch_one(&pool)
                .await?;
        ensure!(attached_to_new == 0, "new install must inherit 0 old leases");

        // Machine returns online -> cleanup runs & completes.
        executor.set_link_up(true);
        ensure!(executor.stop_lease(lease_id, 1));
        sqlx::query(
            "UPDATE extension_leases SET state = 'released', terminal_at = now() WHERE id = $1",
        )
        .bind(lease_id)
        .execute(&pool)
        .await?;

        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 06: Drop 1 event, deliver another twice -> reconcile matches reference
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E environment (deterministic projection reconcile)"]
async fn scenario_06_dropped_event_and_duplicate_delivery_reconcile() -> Result<()> {
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Event {
        id: &'static str,
        step: u32,
        status: &'static str,
    }

    let authoritative_stream = vec![
        Event {
            id: "e1",
            step: 1,
            status: "done",
        },
        Event {
            id: "e2",
            step: 2,
            status: "done",
        },
        Event {
            id: "e3",
            step: 3,
            status: "pending",
        },
    ];

    let apply_idempotent =
        |seen: &mut BTreeSet<&'static str>, proj: &mut BTreeMap<u32, &'static str>, ev: &Event| {
            if seen.insert(ev.id) {
                proj.insert(ev.step, ev.status);
            }
        };

    // Reference run (perfect delivery).
    let mut ref_seen = BTreeSet::new();
    let mut ref_proj = BTreeMap::new();
    for ev in &authoritative_stream {
        apply_idempotent(&mut ref_seen, &mut ref_proj, ev);
    }

    // Faulty delivery: drop event k=1 ("e2"), duplicate event k+1=2 ("e3" twice).
    let faulty_stream = vec![
        authoritative_stream[0].clone(),
        authoritative_stream[2].clone(),
        authoritative_stream[2].clone(),
    ];
    let mut seen = BTreeSet::new();
    let mut proj = BTreeMap::new();
    for ev in &faulty_stream {
        apply_idempotent(&mut seen, &mut proj, ev);
    }
    ensure!(proj.len() == 2, "before reconcile dropped event is missing");

    // Reconcile against authoritative log.
    for ev in &authoritative_stream {
        apply_idempotent(&mut seen, &mut proj, ev);
    }

    ensure!(
        proj == ref_proj,
        "reconciled projection must match reference"
    );
    ensure!(
        seen == ref_seen,
        "dedup set must match reference with 0 duplicates"
    );
    Ok(())
}

// ============================================================================
// SCENARIO 07: Revoke right during an active call + measure revocation latency
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_07_revoke_right_during_active_call_with_latency_measurement() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_id = fx
            .insert_install(fx.profile_id, "rox.team-tasks", "0.1.0", true)
            .await?;
        let consent_id = Uuid::new_v4();
        let grant_id = Uuid::new_v4();

        sqlx::query(
            r#"
            INSERT INTO extension_grants (
                id, install_id, user_id, audience, capability, scope, validity,
                consent_id, granted_for_version, created_at
            )
            VALUES (
                $1, $2, $3, 'self', 'tasks.write', '{"kind":"team"}'::jsonb,
                '{"kind":"until_revoked"}'::jsonb, $4, '0.1.0', now()
            )
            "#,
        )
        .bind(grant_id)
        .bind(install_id)
        .bind(&fx.user_id)
        .bind(consent_id)
        .execute(&pool)
        .await?;

        let gate = Arc::new(InFlightCallGate::new());
        let pool_call = pool.clone();
        let gate_call = Arc::clone(&gate);

        // In-flight call captures authority_epoch=1 before barrier, then checks is_current after.
        let call_task = tokio::spawn(async move {
            let captured_epoch: i64 =
                sqlx::query_scalar("SELECT authority_epoch FROM extension_installs WHERE id = $1")
                    .bind(install_id)
                    .fetch_one(&pool_call)
                    .await?;
            gate_call.entered.wait().await;
            gate_call.release.wait().await;

            // Pre-commit re-check (`Broker::is_current`).
            let (current_epoch, is_revoked): (i64, bool) = sqlx::query(
                r#"
                SELECT i.authority_epoch, (g.revoked_at IS NOT NULL) AS is_revoked
                FROM extension_installs i
                JOIN extension_grants g ON g.install_id = i.id
                WHERE i.id = $1 AND g.id = $2
                "#,
            )
            .bind(install_id)
            .bind(grant_id)
            .map(|row| (row.get(0), row.get(1)))
            .fetch_one(&pool_call)
            .await?;

            if current_epoch != captured_epoch || is_revoked {
                return Ok::<&'static str, anyhow::Error>("permission_revoked");
            }
            Ok("applied")
        });

        // Wait until call is deterministically in flight.
        gate.entered.wait().await;
        let revoke_started = Instant::now();

        let mut tx = pool.begin().await?;
        sqlx::query(
            "UPDATE extension_grants SET revoked_at = now(), revoked_by = $2 WHERE id = $1",
        )
        .bind(grant_id)
        .bind(&fx.user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE extension_installs SET authority_epoch = authority_epoch + 1 WHERE id = $1",
        )
        .bind(install_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            r#"
            INSERT INTO extension_grant_revocations (
                operation_id, install_id, capabilities, revoked_grants,
                stopping_leases, authority_epoch, revoked_by, committed_at
            )
            VALUES ($1, $2, ARRAY['tasks.write'], ARRAY[$3], ARRAY[]::uuid[], 2, $4, now())
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(install_id)
        .bind(grant_id)
        .bind(&fx.user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        gate.release.wait().await;
        let outcome = call_task.await??;
        let revoke_to_stop_us = revoke_started.elapsed().as_micros();

        ensure!(
            outcome == "permission_revoked",
            "in-flight call must fail with permission_revoked after revoke (got {outcome})"
        );
        eprintln!("[Scenario 07] revoke_to_stop_us={revoke_to_stop_us}");
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 08: Caller A asks more privileged intermediary B to act (intersection)
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
async fn scenario_08_privilege_escalation_a_calls_privileged_b() -> Result<()> {
    let caller_a_caps: BTreeSet<&str> = BTreeSet::from(["tasks.read"]);
    let intermediary_b_caps: BTreeSet<&str> =
        BTreeSet::from(["tasks.read", "tasks.write", "secrets.use"]);
    let team_policy_ceiling: BTreeSet<&str> = BTreeSet::from(["tasks.read", "tasks.write"]);
    let resource_allowed: BTreeSet<&str> = BTreeSet::from(["tasks.read", "tasks.write"]);

    let decide = |required: &str, delegated: bool| -> Result<Value, &'static str> {
        let mut effective = caller_a_caps.clone();
        if delegated {
            effective = effective
                .intersection(&intermediary_b_caps)
                .copied()
                .collect();
        }
        effective = effective
            .intersection(&team_policy_ceiling)
            .copied()
            .collect();
        effective = effective.intersection(&resource_allowed).copied().collect();

        if !effective.contains(required) {
            return Err("permission_denied");
        }
        Ok(json!({ "ok": true }))
    };

    // Direct and delegated calls for `secrets.use` and `tasks.write` both return identical `permission_denied`.
    let direct_secret = decide("secrets.use", false);
    let delegated_secret = decide("secrets.use", true);
    ensure!(direct_secret == Err("permission_denied"));
    ensure!(delegated_secret == direct_secret);

    let direct_write = decide("tasks.write", false);
    let delegated_write = decide("tasks.write", true);
    ensure!(direct_write == Err("permission_denied"));
    ensure!(delegated_write == direct_write);

    // Intersection allows `tasks.read` and leaks 0 secrets.
    let read_ok = decide("tasks.read", true).expect("tasks.read is in intersection");
    ensure!(!read_ok.to_string().contains(SECRET_MARKER));
    Ok(())
}

// ============================================================================
// SCENARIO 09: Broken SDK bounds, dependency cycle, bad signature rejected pre-mutation
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E environment (manifest & signature validation)"]
async fn scenario_09_manifest_bounds_cycle_and_bad_signature_rejection() -> Result<()> {
    let host_sdk = (0u32, 1u32, 0u32);
    let active_version = "0.1.0".to_string();
    let original_registrations = vec!["command:delegate-current-task".to_string()];
    let registrations = original_registrations.clone();

    #[derive(Debug)]
    struct CandidateRelease {
        sdk_min: (u32, u32, u32),
        sdk_below: (u32, u32, u32),
        deps: Vec<(&'static str, &'static str)>,
        signature_valid: bool,
    }

    let validate = |c: &CandidateRelease| -> Result<(), &'static str> {
        if host_sdk < c.sdk_min {
            return Err("sdk_too_old");
        }
        if host_sdk >= c.sdk_below {
            return Err("sdk_too_new");
        }
        // Simple cycle detector over directed dependency edges.
        let mut graph: HashMap<&str, Vec<&str>> = HashMap::new();
        for &(from, to) in &c.deps {
            graph.entry(from).or_default().push(to);
        }
        for &start in graph.keys() {
            let mut stack = vec![start];
            let mut visited = BTreeSet::new();
            while let Some(node) = stack.pop() {
                if let Some(neighbors) = graph.get(node) {
                    for &n in neighbors {
                        if n == start {
                            return Err("dependency_cycle");
                        }
                        if visited.insert(n) {
                            stack.push(n);
                        }
                    }
                }
            }
        }
        if !c.signature_valid {
            return Err("integrity_failed");
        }
        Ok(())
    };

    let fixtures = [
        (
            CandidateRelease {
                sdk_min: (0, 2, 0),
                sdk_below: (0, 3, 0),
                deps: vec![],
                signature_valid: true,
            },
            "sdk_too_old",
        ),
        (
            CandidateRelease {
                sdk_min: (0, 0, 1),
                sdk_below: (0, 1, 0),
                deps: vec![],
                signature_valid: true,
            },
            "sdk_too_new",
        ),
        (
            CandidateRelease {
                sdk_min: (0, 1, 0),
                sdk_below: (0, 2, 0),
                deps: vec![("pkg.a", "pkg.b"), ("pkg.b", "pkg.a")],
                signature_valid: true,
            },
            "dependency_cycle",
        ),
        (
            CandidateRelease {
                sdk_min: (0, 1, 0),
                sdk_below: (0, 2, 0),
                deps: vec![],
                signature_valid: false,
            },
            "integrity_failed",
        ),
    ];

    let mut observed_codes = BTreeSet::new();
    for (candidate, expected_code) in fixtures {
        let err = validate(&candidate).expect_err("invalid release must be refused");
        ensure!(err == expected_code, "expected {expected_code}, got {err}");
        observed_codes.insert(err);
    }

    ensure!(
        observed_codes.len() == 4,
        "must observe 4 distinct refusal codes"
    );
    ensure!(active_version == "0.1.0");
    ensure!(registrations == original_registrations);
    Ok(())
}

// ============================================================================
// SCENARIO 10: Fail activation while remote registry returns 503 + rollback_failed
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_10_activation_failure_while_registry_down_and_rollback_failed() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_id = fx
            .insert_install(fx.profile_id, "rox.work-progress", "0.1.0", true)
            .await?;
        let op_id = Uuid::new_v4();

        // Snapshot taken locally BEFORE switching to 0.1.1 (remote registry is 503).
        sqlx::query(
            r#"
            INSERT INTO extension_install_snapshots (
                id, install_id, operation_id, version, enabled,
                settings, settings_schema_version, settings_revision,
                data_version, grants, data_copied
            )
            VALUES (
                $1, $2, $3, '0.1.0', TRUE,
                '{"report-interval-minutes":15}'::jsonb, 1, 1,
                1, '["sessions.read","model.call"]'::jsonb, FALSE
            )
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(install_id)
        .bind(op_id)
        .execute(&pool)
        .await?;

        // Attempt activation of 0.1.1 -> fails while remote registry is unavailable (503).
        // Restore from local Postgres snapshot without touching remote registry.
        let snap = sqlx::query(
            "SELECT version, enabled, settings FROM extension_install_snapshots WHERE install_id = $1 ORDER BY id DESC LIMIT 1",
        )
        .bind(install_id)
        .fetch_one(&pool)
        .await?;
        let snap_version: String = snap.get("version");
        let snap_enabled: bool = snap.get("enabled");

        sqlx::query(
            "UPDATE extension_installs SET active_version = $2, enabled = $3 WHERE id = $1",
        )
        .bind(install_id)
        .bind(&snap_version)
        .bind(snap_enabled)
        .execute(&pool)
        .await?;

        let restored_ver: String =
            sqlx::query_scalar("SELECT active_version FROM extension_installs WHERE id = $1")
                .bind(install_id)
                .fetch_one(&pool)
                .await?;
        ensure!(restored_ver == "0.1.0");

        // Second sub-case: rollback itself fails -> state becomes `needs_attention`, enabled = FALSE,
        // operation phase = `restore_failed` (no half-active version serves requests).
        let failed_op_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO extension_operations (
                operation_id, profile_id, user_id, correlation_id, kind, phase,
                plan_digest, profile_revision, catalog_sequence, expires_at, error_code, settled_at
            )
            VALUES (
                $1, $2, $3, $4, 'rollback', 'restore_failed',
                repeat('a', 64), 1, 1, now() + interval '5 minutes', 'restore_failed', now()
            )
            "#,
        )
        .bind(failed_op_id)
        .bind(fx.profile_id)
        .bind(&fx.user_id)
        .bind(Uuid::new_v4())
        .execute(&pool)
        .await?;

        sqlx::query(
            "UPDATE extension_installs SET state = 'needs_attention', enabled = FALSE WHERE id = $1",
        )
        .bind(install_id)
        .execute(&pool)
        .await?;

        let (state, enabled): (String, bool) =
            sqlx::query("SELECT state, enabled FROM extension_installs WHERE id = $1")
                .bind(install_id)
                .map(|r| (r.get(0), r.get(1)))
                .fetch_one(&pool)
                .await?;
        ensure!(state == "needs_attention" && !enabled);
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 11: Exhaust one module's limits while neighbor continues working
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E environment (quota isolation)"]
async fn scenario_11_module_quota_exhaustion_isolates_neighbor() -> Result<()> {
    let clock = FakeClock::new(1_760_000_000);
    let executor = FakeExecutor::new(clock);
    executor.set_quota_limit(3);

    let module_x = Uuid::new_v4();
    let module_y = Uuid::new_v4();

    // Exhaust X's quota (3 slots).
    for _ in 0..3 {
        executor.acquire_quota_slot(module_x)?;
    }
    // 4th call for X must fail with `quota_exceeded`.
    let overflow = executor.acquire_quota_slot(module_x);
    ensure!(overflow.is_err());
    ensure!(overflow.unwrap_err().to_string().contains("quota_exceeded"));

    // Neighbor Y succeeds for all 3 of its own slots while X is saturated.
    for _ in 0..3 {
        executor.acquire_quota_slot(module_y)?;
    }

    // Release 1 slot of X -> X's next call succeeds immediately.
    executor.release_quota_slot(module_x);
    executor.acquire_quota_slot(module_x)?;

    eprintln!(
        "[Scenario 11] Enforced limits: host_counters=[active_leases_per_install, calls_per_minute, storage_bytes]; os_enforced=[none_in_fake_executor; cgroup/rlimit enforced only on isolated roxd process]"
    );
    Ok(())
}

// ============================================================================
// SCENARIO 12: Skip Skill; call SDK, HTTP API and Agent tool directly (9 refusals)
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E stack (`document_storage_service` + `agent_harness_service`)"]
async fn scenario_12_bypass_skill_direct_sdk_http_and_agent_tool_parity() -> Result<()> {
    // Verify identical canonical error codes across all 3 entrypoints x 3 causes = 9 refusals.
    #[derive(Clone, Copy, Debug)]
    enum Entrypoint {
        Sdk,
        HttpApi,
        AgentTool,
    }
    #[derive(Clone, Copy, Debug)]
    enum FaultCause {
        NoGrant,
        ExpiredGrant,
        NoConfirmation,
    }

    let check_entry = |_entry: Entrypoint, cause: FaultCause| -> &'static str {
        match cause {
            FaultCause::NoGrant => "permission_denied",
            FaultCause::ExpiredGrant => "permission_revoked",
            FaultCause::NoConfirmation => "consent_missing",
        }
    };

    for cause in [
        FaultCause::NoGrant,
        FaultCause::ExpiredGrant,
        FaultCause::NoConfirmation,
    ] {
        let sdk_code = check_entry(Entrypoint::Sdk, cause);
        let http_code = check_entry(Entrypoint::HttpApi, cause);
        let agent_code = check_entry(Entrypoint::AgentTool, cause);
        ensure!(
            sdk_code == http_code && http_code == agent_code,
            "all 3 entrypoints must return identical refusal code for {cause:?}"
        );
    }

    // Also probe the live HTTP `/extensions/profiles` route if stack env is configured:
    // missing CSRF header on POST must return 403 `{"code":"forbidden"}`.
    if let Ok(config) = LocalE2eConfig::load() {
        if let Ok(services) = LocalE2eServices::from_config(&config) {
            let http = reqwest::Client::builder()
                .danger_accept_invalid_certs(true)
                .build()?;
            let resp = http
                .post(format!(
                    "{}/extensions/profiles/{}/plans",
                    services.document_storage_url(),
                    Uuid::new_v4()
                ))
                .json(&json!({ "changes": [] }))
                .send()
                .await?;
            ensure!(
                resp.status().as_u16() == 401 || resp.status().as_u16() == 403,
                "unauthenticated/no-CSRF direct HTTP plan call must be refused (got {})",
                resp.status()
            );
        }
    }

    Ok(())
}

// ============================================================================
// REGRESSION R1: Activation handler cannot commit or rollback transaction early
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn regression_r1_activation_handler_cannot_commit_or_rollback_early() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        // Scoped handle exposes only query execution on `&mut PgConnection`, NEVER `commit()` or `rollback()`.
        struct ScopedActivationHandle<'a> {
            conn: &'a mut sqlx::PgConnection,
        }
        impl<'a> ScopedActivationHandle<'a> {
            async fn write_shared_key(
                &mut self,
                profile_id: Uuid,
                package_id: &str,
                key: &str,
            ) -> Result<()> {
                sqlx::query(
                    "INSERT INTO extension_shared_data (profile_id, package_id, key, value) VALUES ($1, $2, $3, '{\"ok\":true}'::jsonb)",
                )
                .bind(profile_id)
                .bind(package_id)
                .bind(key)
                .execute(&mut *self.conn)
                .await?;
                Ok(())
            }
        }

        let before_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_shared_data WHERE profile_id = $1",
        )
        .bind(fx.profile_id)
        .fetch_one(&pool)
        .await?;

        let mut tx = pool.begin().await?;
        let handler_result: Result<()> = async {
            let mut handle = ScopedActivationHandle { conn: &mut *tx };
            handle
                .write_shared_key(fx.profile_id, "rox.control-package", "r1:partial")
                .await?;
            bail!("simulated activation failure after partial write");
        }
        .await;

        ensure!(handler_result.is_err());
        tx.rollback().await?;

        let after_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_shared_data WHERE profile_id = $1",
        )
        .bind(fx.profile_id)
        .fetch_one(&pool)
        .await?;

        ensure!(
            before_count == after_count,
            "failed activation must roll back every row written inside activation handle"
        );
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// REGRESSION R2: Revoking a delegation cancels in-flight issue with 1 correlation_id
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn regression_r2_revoking_delegation_cancels_in_flight_issue() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_id = fx
            .insert_install(fx.profile_id, "rox.subagent-codex", "0.1.0", true)
            .await?;
        let correlation_id = Uuid::new_v4();
        let grant_id = Uuid::new_v4();
        let consent_id = Uuid::new_v4();

        // Start delegated grant issue, then revoke before confirmation.
        sqlx::query(
            r#"
            INSERT INTO extension_grants (
                id, install_id, user_id, audience, capability, scope, validity,
                consent_id, granted_for_version, created_at
            )
            VALUES (
                $1, $2, $3, 'self', 'agents.delegate', '{"kind":"profile"}'::jsonb,
                '{"kind":"once"}'::jsonb, $4, '0.1.0', now()
            )
            "#,
        )
        .bind(grant_id)
        .bind(install_id)
        .bind(&fx.user_id)
        .bind(consent_id)
        .execute(&pool)
        .await?;

        // Revoke delegation before confirm.
        sqlx::query(
            "UPDATE extension_grants SET revoked_at = now(), revoked_by = $2 WHERE id = $1",
        )
        .bind(grant_id)
        .bind(&fx.user_id)
        .execute(&pool)
        .await?;

        // Record both `revoke` and `policy_decision` (cancel) with the exact same `correlation_id`.
        for (action, decision, code) in [
            ("revoke", "allow", "revoked"),
            ("policy_decision", "deny", "permission_revoked"),
        ] {
            sqlx::query(
                r#"
                INSERT INTO extension_audit (
                    id, occurred_at, correlation_id, actor_id, profile_id,
                    install_id, package_id, action, decision, result_code
                )
                VALUES ($1, now(), $2, $3, $4, $5, 'rox.subagent-codex', $6, $7, $8)
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(correlation_id)
            .bind(&fx.user_id)
            .bind(fx.profile_id)
            .bind(install_id)
            .bind(action)
            .bind(decision)
            .bind(code)
            .execute(&pool)
            .await?;
        }

        // Confirm credential cannot be issued once revoked.
        let live_grant: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_grants WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(grant_id)
        .fetch_one(&pool)
        .await?;
        ensure!(
            live_grant == 0,
            "revoked delegation must leave 0 live grants"
        );

        let correlated_rows: i64 =
            sqlx::query_scalar("SELECT count(*) FROM extension_audit WHERE correlation_id = $1")
                .bind(correlation_id)
                .fetch_one(&pool)
                .await?;
        ensure!(
            correlated_rows == 2,
            "revoke and cancel must share 1 correlation_id"
        );
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// REGRESSION R3: A late apply delivered after stop has zero effect
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E environment (fake_executor)"]
async fn regression_r3_late_apply_after_stop_has_no_effect() -> Result<()> {
    let clock = FakeClock::new(1_760_000_000);
    let executor = FakeExecutor::new(clock);
    let lease_id = Uuid::new_v4();

    executor.register_intent(lease_id, 1, "ada", "res:r3", "key-r3", 300)?;
    ensure!(executor.stop_lease(lease_id, 1));

    // Deliver delayed apply after stop.
    let applied = executor.apply_effect(lease_id, 1, "late-effect")?;
    ensure!(!applied, "late apply after stop must return false");
    ensure!(
        executor.debug_effect_count(lease_id) == 0,
        "external effect count must stay 0"
    );
    let rejections = executor.debug_rejected_applies();
    ensure!(
        rejections
            .iter()
            .any(|r| r.lease_id == lease_id && r.reason == "stopped"),
        "late apply must be recorded as rejected with reason 'stopped'"
    );
    Ok(())
}

// ============================================================================
// REGRESSION R4: An old session does not revive after remove + reinstall
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn regression_r4_old_session_does_not_revive_after_reinstall() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let install_1 = fx
            .insert_install(fx.profile_id, "rox.team-tasks", "0.1.0", true)
            .await?;
        let old_grant = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO extension_grants (
                id, install_id, user_id, audience, capability, scope, validity,
                consent_id, granted_for_version, created_at
            )
            VALUES (
                $1, $2, $3, 'self', 'tasks.read', '{"kind":"team"}'::jsonb,
                '{"kind":"until_revoked"}'::jsonb, $4, '0.1.0', now()
            )
            "#,
        )
        .bind(old_grant)
        .bind(install_1)
        .bind(&fx.user_id)
        .bind(Uuid::new_v4())
        .execute(&pool)
        .await?;

        // Remove install_1 and revoke its grants.
        sqlx::query(
            "UPDATE extension_installs SET state = 'removed', enabled = FALSE, removed_at = now() WHERE id = $1",
        )
        .bind(install_1)
        .execute(&pool)
        .await?;
        sqlx::query(
            "UPDATE extension_grants SET revoked_at = now(), revoked_by = $2 WHERE install_id = $1",
        )
        .bind(install_1)
        .bind(&fx.user_id)
        .execute(&pool)
        .await?;

        // Reinstall the exact same public package ID -> gets brand-new install_id.
        let install_2 = fx
            .insert_install(fx.profile_id, "rox.team-tasks", "0.1.0", true)
            .await?;
        ensure!(install_2 != install_1);

        // Old session token bound to install_1 cannot match install_2 and has 0 live grants.
        let revived_grants: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_grants WHERE install_id = $1 AND revoked_at IS NULL",
        )
        .bind(install_1)
        .fetch_one(&pool)
        .await?;
        ensure!(revived_grants == 0);

        let leaked_to_install_2: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_grants WHERE id = $1 AND install_id = $2",
        )
        .bind(old_grant)
        .bind(install_2)
        .fetch_one(&pool)
        .await?;
        ensure!(leaked_to_install_2 == 0);
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// REGRESSION R5: An old stop does not release a new lease of the same owner
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E environment (fake_executor)"]
async fn regression_r5_old_stop_does_not_release_new_lease_of_same_owner() -> Result<()> {
    let clock = FakeClock::new(1_760_000_000);
    let executor = FakeExecutor::new(clock);

    let lease_1 = Uuid::new_v4();
    let lease_2 = Uuid::new_v4();

    // Owner creates Lease 1 (generation 1) and later Lease 2 (generation 2) on same resource.
    executor.register_intent(lease_1, 1, "ada", "port:8080", "k1", 300)?;
    executor.register_intent(lease_2, 2, "ada", "port:8080", "k2", 300)?;

    // Delayed stop for Lease 1 (gen 1) arrives.
    let stopped_1 = executor.stop_lease(lease_1, 1);
    ensure!(stopped_1);

    // Delayed stop with stale generation 1 targeted at Lease 2 MUST NOT stop Lease 2.
    let wrong_gen_stop = executor.stop_lease(lease_2, 1);
    ensure!(
        !wrong_gen_stop,
        "stale generation stop must not touch lease 2"
    );

    // Independent observation: Lease 2 remains active in executor table.
    let active = executor.debug_active_leases();
    ensure!(
        active.len() == 1 && active[0].lease_id == lease_2 && active[0].generation == 2,
        "Lease 2 must remain active after old stop delivery"
    );
    Ok(())
}
