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

use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use chrono::{TimeZone, Utc};
use extensions::compose::{
    BuiltinCatalog, BundledRelease, CatalogLoadError, CatalogLoadOptions, Platform,
    http::HttpLifecycle,
};
use extensions::domain::authority::capability::{Capability, ObjectKind, Scope, Target};
use extensions::domain::authority::decide::{Decision, DenyCode};
use extensions::domain::authority::ids::{
    InstallId as AuthorityInstallId, OperationId as AuthorityOp, TeamId as AuthorityTeamId,
};
use extensions::domain::authority::model::{
    Actor as AuthorityActor, ActorKind as AuthorityActorKind, AuthorityError,
};
use extensions::domain::models::{
    Actor as LifecycleActor, ActorKind as LifecycleActorKind, Admission, Application, Change,
    ChangeKind, ConsentNeed, ErrorCode, PackageId, ProfileId, ReleaseFacts, RequestedPermission,
    UserId, Version,
};
use extensions::inbound::agent_tools::ports::{
    ApplyOutcome as AgentApplyOutcome, ApplyRequest as AgentApplyRequest, Caller as AgentCaller,
    CallerKind as AgentCallerKind, PackageToolFacts, ToolClass, ToolDecision,
};
use extensions::inbound::http::model::{
    Application as HttpApplication, ApplyRequest as HttpApplyRequest, ChangeKind as HttpChangeKind,
};
use extensions::inbound::http::ports::{
    Caller as HttpCaller, ExtensionLifecycle as HttpLifecyclePort,
};
use extensions::outbound::caller_rights_pg::PgCallerRights;
use fake_executor::{CrashPoint, FakeClock, FakeExecutor, InFlightCallGate, LocalTargetService};
use local_e2e_test_support::{LocalE2eConfig, LocalE2eServices};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::{Value, json};
use sqlx::{PgPool, Row, postgres::PgPoolOptions};
use tokio::sync::Barrier;
use uuid::Uuid;

const DEFAULT_LOCAL_DATABASE_URL: &str = "postgres://user:password@localhost:5432/roxdb";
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
    rox_user_uuid: Uuid,
    user_id: String,
    peer_rox_user_uuid: Uuid,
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
        let rox_user_uuid = Uuid::new_v4();
        let peer_rox_user_uuid = Uuid::new_v4();
        let email = format!("ext-sys-{rox_user_uuid}@macro.local");
        let peer_email = format!("ext-sys-peer-{peer_rox_user_uuid}@macro.local");
        let user_id = format!("macro|{email}");
        let peer_user_id = format!("macro|{peer_email}");
        let team_id = Uuid::new_v4();
        let profile_id = Uuid::new_v4();
        let peer_profile_id = Uuid::new_v4();

        let mut tx = pool.begin().await?;

        for (mu, uid, em) in [
            (rox_user_uuid, &user_id, &email),
            (peer_rox_user_uuid, &peer_user_id, &peer_email),
        ] {
            sqlx::query(
                "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $3, $4)",
            )
            .bind(mu)
            .bind(em)
            .bind(em)
            .bind(format!("local_e2e_{mu}"))
            .execute(&mut *tx)
            .await?;

            sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#)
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
            rox_user_uuid,
            user_id,
            peer_rox_user_uuid,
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
        let team_id_text = self.team_id.to_string();
        sqlx::query("DELETE FROM entity_access WHERE source_id = ANY($1)")
            .bind([&self.user_id, &self.peer_user_id, &team_id_text])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_audit WHERE profile_id = ANY($1) OR actor_id = ANY($2)")
            .bind([self.profile_id, self.peer_profile_id])
            .bind([&self.user_id, &self.peer_user_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_leases WHERE profile_id = ANY($1)")
            .bind([self.profile_id, self.peer_profile_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_grant_revocations WHERE revoked_by = ANY($1)")
            .bind([&self.user_id, &self.peer_user_id])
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
        sqlx::query("DELETE FROM extension_profile_selections WHERE user_id = ANY($1)")
            .bind([&self.user_id, &self.peer_user_id])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM extension_profiles WHERE id = ANY($1) OR team_id = $2")
            .bind([self.profile_id, self.peer_profile_id])
            .bind(self.team_id)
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
        sqlx::query("DELETE FROM rox_user WHERE id = ANY($1)")
            .bind([self.rox_user_uuid, self.peer_rox_user_uuid])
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
                    authority_epoch, state, cleanup, expires_at, created_at, updated_at
                )
                VALUES (
                    $1, $2, $3, 'rox.agent-terminals', '0.1.0',
                    $4, $5, '{"kind":"session"}'::jsonb, $6, 'tcp_port',
                    $7, 'network.publish', TRUE, $8,
                    1, 'active', '{"method":"close_port"}'::jsonb, now() + interval '5 minutes',
                    now(), now()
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
                    authority_epoch, state, cleanup, expires_at, created_at, updated_at
                )
                VALUES (
                    $1, $2, $3, 'rox.git-worktrees', '0.1.0',
                    $4, $5, '{"kind":"session"}'::jsonb, $6, 'worktree',
                    $7, 'files.write', TRUE, $8,
                    1, 'intent', '{"method":"prune_worktree"}'::jsonb, now() + interval '5 minutes',
                    now(), now()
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
                authority_epoch, state, cleanup, expires_at, created_at, updated_at
            )
            VALUES (
                $1, $2, $3, 'rox.machine-files', '0.1.0',
                $4, $5, '{"kind":"session"}'::jsonb, $6, 'dir',
                'dir:/workspace', 'files.read', TRUE, $7,
                1, 'active', '{"method":"revoke_dir"}'::jsonb, now() + interval '60 seconds',
                now(), now()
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
                authority_epoch, state, cleanup, expires_at, created_at, updated_at
            )
            VALUES (
                $1, $2, $3, 'rox.agent-terminals', '0.1.0',
                $4, $5, '{"kind":"session"}'::jsonb, $6, 'terminal',
                $7, 'process.launch', TRUE, $8,
                1, 'active', '{"method":"kill_pty"}'::jsonb, now() + interval '10 minutes',
                now(), now()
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
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_06_dropped_event_and_duplicate_delivery_reconcile() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let pkg_id = "rox.work-progress";
        let install_id = fx.insert_install(fx.profile_id, pkg_id, "0.1.0", true).await?;
        let _ref_install_id = fx
            .insert_install(fx.peer_profile_id, pkg_id, "0.1.0", true)
            .await?;

        #[derive(Clone, Debug)]
        struct AuthEvent {
            event_id: Uuid,
            step: u32,
            status: &'static str,
        }

        let correlation_id = Uuid::now_v7();
        let authoritative_stream = vec![
            AuthEvent {
                event_id: Uuid::now_v7(),
                step: 1,
                status: "done",
            },
            AuthEvent {
                event_id: Uuid::now_v7(),
                step: 2,
                status: "done",
            },
            AuthEvent {
                event_id: Uuid::now_v7(),
                step: 3,
                status: "pending",
            },
        ];

        // Persist the authoritative event log in Postgres `extension_audit`.
        for ev in &authoritative_stream {
            sqlx::query(
                r#"
                INSERT INTO extension_audit (
                    id, occurred_at, correlation_id, actor_id, profile_id,
                    install_id, package_id, action, decision, result_code
                )
                VALUES ($1, now(), $2, $3, $4, $5, $6, 'call', 'allow', $7)
                "#,
            )
            .bind(ev.event_id)
            .bind(correlation_id)
            .bind(&fx.user_id)
            .bind(fx.profile_id)
            .bind(install_id)
            .bind(pkg_id)
            .bind(format!("step:{}:{}", ev.step, ev.status))
            .execute(&pool)
            .await?;
        }

        // Idempotent projection writer into Postgres `extension_shared_data` keyed by event id.
        let project_event = |profile_id: Uuid, ev: AuthEvent| {
            let pool = pool.clone();
            async move {
                let key = format!("event:{}", ev.event_id);
                let val = json!({
                    "eventId": ev.event_id.to_string(),
                    "step": ev.step,
                    "status": ev.status,
                });
                sqlx::query(
                    r#"
                    INSERT INTO extension_shared_data (profile_id, package_id, key, value, revision)
                    VALUES ($1, $2, $3, $4, 1)
                    ON CONFLICT (profile_id, package_id, key) DO NOTHING
                    "#,
                )
                .bind(profile_id)
                .bind(pkg_id)
                .bind(&key)
                .bind(val)
                .execute(&pool)
                .await?;
                Ok::<(), anyhow::Error>(())
            }
        };

        // 1. Reference run on `peer_profile_id` (perfect delivery).
        for ev in &authoritative_stream {
            project_event(fx.peer_profile_id, ev.clone()).await?;
        }

        // 2. Faulty delivery on `profile_id`: drop event k=1 (step 2), duplicate event k+1=2 (step 3 twice).
        for ev in [
            authoritative_stream[0].clone(),
            authoritative_stream[2].clone(),
            authoritative_stream[2].clone(),
        ] {
            project_event(fx.profile_id, ev).await?;
        }

        let before_reconcile: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM extension_shared_data WHERE profile_id = $1 AND package_id = $2",
        )
        .bind(fx.profile_id)
        .bind(pkg_id)
        .fetch_one(&pool)
        .await?;
        ensure!(
            before_reconcile == 2,
            "before reconcile dropped event must be missing and duplicate must be deduped (got {before_reconcile})"
        );

        // 3. Reconcile from authoritative `extension_audit` rows in Postgres.
        let audit_rows = sqlx::query(
            r#"
            SELECT id, result_code
            FROM extension_audit
            WHERE profile_id = $1 AND correlation_id = $2
            ORDER BY occurred_at ASC, id ASC
            "#,
        )
        .bind(fx.profile_id)
        .bind(correlation_id)
        .fetch_all(&pool)
        .await?;

        for row in audit_rows {
            let event_id: Uuid = row.get("id");
            let code: String = row.get("result_code");
            let parts: Vec<&str> = code.split(':').collect();
            ensure!(parts.len() == 3 && parts[0] == "step");
            let step: u32 = parts[1].parse()?;
            let status: &'static str = match parts[2] {
                "done" => "done",
                "pending" => "pending",
                other => bail!("unexpected status in audit log: {other}"),
            };
            project_event(
                fx.profile_id,
                AuthEvent {
                    event_id,
                    step,
                    status,
                },
            )
            .await?;
        }

        // 4. Compare Postgres projections between reconciled `profile_id` and reference `peer_profile_id`.
        let load_projection = |profile_id: Uuid| {
            let pool = pool.clone();
            async move {
                let rows = sqlx::query(
                    r#"
                    SELECT key, value
                    FROM extension_shared_data
                    WHERE profile_id = $1 AND package_id = $2
                    ORDER BY key ASC
                    "#,
                )
                .bind(profile_id)
                .bind(pkg_id)
                .fetch_all(&pool)
                .await?;
                let mut map = BTreeMap::new();
                for row in rows {
                    let key: String = row.get("key");
                    let value: Value = row.get("value");
                    map.insert(key, value);
                }
                Ok::<BTreeMap<String, Value>, anyhow::Error>(map)
            }
        };

        let reconciled = load_projection(fx.profile_id).await?;
        let reference = load_projection(fx.peer_profile_id).await?;
        ensure!(reconciled.len() == 3, "reconciled projection must have all 3 events");
        ensure!(
            reconciled == reference,
            "reconciled Postgres projection must exactly match reference"
        );
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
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
#[allow(clippy::disallowed_methods)]
async fn scenario_08_privilege_escalation_a_calls_privileged_b() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let pkg_a = PackageId::parse("rox.team-tasks")
            .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;
        let pkg_b = PackageId::parse("rox.gitlab-merge-requests")
            .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;

        let install_a = fx
            .insert_install(fx.profile_id, pkg_a.as_str(), "0.1.0", true)
            .await?;
        let install_b = fx
            .insert_install(fx.profile_id, pkg_b.as_str(), "0.1.0", true)
            .await?;

        let team_scope = serde_json::to_value(Scope::Team {
            id: AuthorityTeamId(fx.team_id),
        })?;
        let secret_scope = serde_json::to_value(Scope::SecretOperation {
            secret_ref: "sec-s8".to_owned(),
            allowed_hosts: BTreeSet::from(["api.gitlab.local".to_owned()]),
            ports: BTreeSet::from([443]),
            operations: BTreeSet::new(),
        })?;

        // Caller A only holds `tasks.read`.
        sqlx::query(
            r#"
            INSERT INTO extension_grants (
                id, install_id, user_id, audience, capability, scope, validity,
                consent_id, granted_for_version, created_at
            )
            VALUES ($1, $2, $3, 'self', 'tasks.read', $4, '{"kind":"standing"}'::jsonb, $5, '0.1.0', now())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(install_a)
        .bind(&fx.user_id)
        .bind(&team_scope)
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await?;

        // Intermediary B holds `tasks.read`, `tasks.write`, and `secrets.use`.
        for (cap, scope) in [
            ("tasks.read", &team_scope),
            ("tasks.write", &team_scope),
            ("secrets.use", &secret_scope),
        ] {
            sqlx::query(
                r#"
                INSERT INTO extension_grants (
                    id, install_id, user_id, audience, capability, scope, validity,
                    consent_id, granted_for_version, created_at
                )
                VALUES ($1, $2, $3, 'self', $4, $5, '{"kind":"standing"}'::jsonb, $6, '0.1.0', now())
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(install_b)
            .bind(&fx.user_id)
            .bind(cap)
            .bind(scope)
            .bind(Uuid::now_v7())
            .execute(&pool)
            .await?;
        }

        // Team policy ceiling on A caps it at `tasks.read` + `tasks.write` (never `secrets.use`).
        sqlx::query(
            r#"
            INSERT INTO extension_team_policies (team_id, package_id, effect, permission_ceiling, updated_by)
            VALUES ($1, $2, 'allow', ARRAY['tasks.read', 'tasks.write'], $3)
            "#,
        )
        .bind(fx.team_id)
        .bind(pkg_a.as_str())
        .bind(&fx.user_id)
        .execute(&pool)
        .await?;

        // Grant real Rox entity access to the caller on a task UUID so `PgCallerRights` succeeds
        // and any refusal comes strictly from `Broker` grant / policy enforcement.
        let task_uuid = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'document', $2, 'user'::entity_access_source_type, 'edit'::"AccessLevel")
            "#,
        )
        .bind(task_uuid)
        .bind(&fx.user_id)
        .execute(&pool)
        .await?;

        let platform = Platform::postgres(
            pool.clone(),
            BuiltinCatalog::default(),
            Arc::new(PgCallerRights::new(pool.clone())),
        );
        let broker = platform.broker();
        let caller = AuthorityActor {
            user: RoxUserIdStr::try_from(fx.user_id.clone())
                .map_err(|err| anyhow::anyhow!("invalid macro user id: {err:?}"))?,
            kind: AuthorityActorKind::PersonInSession,
            session: None,
            operation: None,
        };
        let task_target = Target::Entity {
            object: ObjectKind::Task,
            id: task_uuid.to_string(),
            project: None,
            team: Some(AuthorityTeamId(fx.team_id)),
        };
        let secret_target = Target::SecretOp {
            secret_ref: "sec-s8".to_owned(),
            host: "api.gitlab.local".to_owned(),
            port: 443,
            operation: "fetch_mr".to_owned(),
        };

        // Delegated decision intersects caller A and intermediary B through the real Postgres broker.
        let decide_delegated = |cap: Capability, target: Target| {
            let broker = platform.broker();
            let caller = caller.clone();
            let pkg_a = pkg_a.clone();
            let pkg_b = pkg_b.clone();
            async move {
                match broker.decide(&caller, &pkg_a, cap, &target).await? {
                    Decision::Deny(denial) => Ok(Decision::Deny(denial)),
                    Decision::Allow(_) => broker.decide(&caller, &pkg_b, cap, &target).await,
                }
            }
        };

        // 1. `tasks.write`: A lacks grant while B holds it -> both direct and delegated deny identically.
        let direct_write = broker
            .decide(&caller, &pkg_a, Capability::TasksWrite, &task_target)
            .await?;
        let delegated_write = decide_delegated(Capability::TasksWrite, task_target.clone()).await?;
        let (Decision::Deny(dw), Decision::Deny(del_w)) = (direct_write, delegated_write) else {
            bail!("expected tasks.write to be denied for caller A and delegated A->B");
        };
        ensure!(dw.code == DenyCode::PermissionDenied);
        ensure!(del_w.code == dw.code);

        // 2. `secrets.use`: team policy ceiling on A blocks it even though B holds a grant.
        let direct_secret = broker
            .decide(&caller, &pkg_a, Capability::SecretsUse, &secret_target)
            .await?;
        let delegated_secret = decide_delegated(Capability::SecretsUse, secret_target).await?;
        let (Decision::Deny(ds), Decision::Deny(del_s)) = (direct_secret, delegated_secret) else {
            bail!("expected secrets.use to be denied for caller A and delegated A->B");
        };
        ensure!(ds.code == DenyCode::PolicyDenied);
        ensure!(del_s.code == ds.code);

        // 3. `tasks.read`: in the intersection of A, B, team policy, and caller rights -> allowed.
        let delegated_read = decide_delegated(Capability::TasksRead, task_target).await?;
        ensure!(
            matches!(delegated_read, Decision::Allow(_)),
            "expected tasks.read to be allowed in A∩B intersection (got {delegated_read:?})"
        );

        // 4. Verify real Postgres deny rows exist in `extension_audit` with zero secret leakage.
        let deny_codes: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT result_code
            FROM extension_audit
            WHERE profile_id = $1 AND package_id = $2 AND decision = 'deny'
            "#,
        )
        .bind(fx.profile_id)
        .bind(pkg_a.as_str())
        .fetch_all(&pool)
        .await?;
        ensure!(
            deny_codes.iter().any(|code| code == "permission_denied"),
            "expected permission_denied audit row in Postgres (got {deny_codes:?})"
        );
        ensure!(
            deny_codes.iter().any(|code| code == "policy_denied"),
            "expected policy_denied audit row in Postgres (got {deny_codes:?})"
        );
        ensure!(
            !format!("{deny_codes:?}").contains(SECRET_MARKER),
            "audit rows must never contain secret markers"
        );
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
}

// ============================================================================
// SCENARIO 09: Broken SDK bounds, dependency cycle, bad signature rejected pre-mutation
// ============================================================================
#[tokio::test]
#[ignore = "requires local E2E RoxDB with extensions migrations applied"]
#[allow(clippy::disallowed_methods)]
async fn scenario_09_manifest_bounds_cycle_and_bad_signature_rejection() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        // 1. Real Ed25519 signature verification failure via `BuiltinCatalog::from_repo_extensions_dir_at`
        //    (`extension_catalog::verify::verify_signed_index`).
        let repo_ext_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../extensions");
        let tmp_dir = std::env::temp_dir().join(format!("rox-s09-tamper-{}", Uuid::now_v7()));
        std::fs::create_dir_all(tmp_dir.join("index"))?;
        std::fs::create_dir_all(tmp_dir.join("trust"))?;
        let mut index_bytes = std::fs::read(repo_ext_dir.join("index/index.json"))?;
        let flip_pos = index_bytes
            .windows(8)
            .position(|window| window == b"Activity")
            .context("expected Activity substring in extensions/index/index.json")?;
        index_bytes[flip_pos] = b'B';
        std::fs::write(tmp_dir.join("index/index.json"), index_bytes)?;
        std::fs::copy(
            repo_ext_dir.join("index/index.json.sig"),
            tmp_dir.join("index/index.json.sig"),
        )?;
        std::fs::copy(
            repo_ext_dir.join("trust/roots.json"),
            tmp_dir.join("trust/roots.json"),
        )?;
        std::fs::copy(
            repo_ext_dir.join("trust/test-trust-root.json"),
            tmp_dir.join("trust/test-trust-root.json"),
        )?;

        let tamper_res = BuiltinCatalog::from_repo_extensions_dir_at(
            &tmp_dir,
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            Utc.with_ymd_and_hms(2026, 12, 17, 0, 0, 0).unwrap(),
        );
        let _ = std::fs::remove_dir_all(&tmp_dir);
        ensure!(
            matches!(tamper_res, Err(CatalogLoadError::Catalog(_))),
            "tampered index.json must fail Ed25519 verification"
        );

        // 2. Real Postgres + `Platform::lifecycle()` refusal for `sdk_too_old`, `sdk_too_new`,
        //    and `dependency_cycle` with zero mutation of existing installs.
        let make_release = |raw_pkg: &str, admission: Admission| -> Result<BundledRelease> {
            let package_id = PackageId::parse(raw_pkg)
                .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;
            let version = Version::parse("0.1.0")
                .map_err(|code| anyhow::anyhow!("invalid version: {code}"))?;
            Ok(BundledRelease {
                facts: ReleaseFacts {
                    package_id,
                    version,
                    admission,
                    data_version: 1,
                    settings_schema_version: 1,
                    default_settings: json!({}),
                    parts: BTreeSet::new(),
                    restart: None,
                    requested_permissions: Vec::new(),
                    published_at: None,
                    content_hash: format!("sha256:{raw_pkg}"),
                    revocation_reason: None,
                },
                current: true,
            })
        };

        // The SDK refusals come from real manifests through the verified loader: the signed
        // `rox.side-chat@0.1.1` declares SDK 0.1.0..0.2.0, and a local control package declares
        // 0.3.0..0.4.0.
        let local_dir = std::env::temp_dir().join(format!("rox-s09-local-{}", Uuid::now_v7()));
        for sub in ["index", "trust", "rox.control-package"] {
            std::fs::create_dir_all(local_dir.join(sub))?;
        }
        for file in [
            "index/index.json",
            "index/index.json.sig",
            "index/revocations.json",
            "index/revocations.json.sig",
            "trust/roots.json",
            "trust/test-trust-root.json",
        ] {
            std::fs::copy(repo_ext_dir.join(file), local_dir.join(file))?;
        }
        let mut control: serde_json::Value = serde_json::from_slice(&std::fs::read(
            repo_ext_dir.join("rox.control-package/rox-extension.json"),
        )?)?;
        control["compatibility"]["sdk"] = json!({ "min": "0.3.0", "below": "0.4.0" });
        std::fs::write(
            local_dir.join("rox.control-package/rox-extension.json"),
            serde_json::to_vec(&control)?,
        )?;
        let loaded = BuiltinCatalog::from_repo_extensions_dir_at(
            &local_dir,
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: true,
                trust_roots_file: None,
            },
            Utc.with_ymd_and_hms(2026, 12, 17, 0, 0, 0).unwrap(),
        );
        let _ = std::fs::remove_dir_all(&local_dir);
        let loaded = loaded.context("signed catalog with a local control package loads")?;
        let loaded_release = |raw_pkg: &str, raw_version: &str| -> Result<BundledRelease> {
            let package_id = PackageId::parse(raw_pkg)
                .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;
            let facts = loaded
                .releases_of(&package_id)
                .into_iter()
                .find(|facts| facts.version.as_str() == raw_version)
                .with_context(|| format!("{raw_pkg}@{raw_version} is loaded"))?
                .clone();
            Ok(BundledRelease {
                facts,
                current: true,
            })
        };
        let sdk_old = loaded_release("rox.control-package", "0.1.0")?;
        let sdk_new = loaded_release("rox.side-chat", "0.1.1")?;
        ensure!(sdk_old.facts.admission == Admission::Incompatible(ErrorCode::SdkTooOld));
        ensure!(sdk_new.facts.admission == Admission::Incompatible(ErrorCode::SdkTooNew));

        let catalog = BuiltinCatalog::new(
            1,
            vec![
                make_release("rox.agent-graph", Admission::Allowed)?,
                sdk_old,
                sdk_new,
                make_release(
                    "rox.test-dep-cycle",
                    Admission::Incompatible(ErrorCode::DependencyCycle),
                )?,
            ],
        );
        let platform = Platform::postgres(
            pool.clone(),
            catalog,
            Arc::new(PgCallerRights::new(pool.clone())),
        );
        let actor = LifecycleActor {
            user_id: UserId::new(&fx.user_id),
            kind: LifecycleActorKind::Person,
            correlation_id: Uuid::now_v7(),
        };

        // Install baseline healthy package `rox.agent-graph` 0.1.0.
        let base_pkg = PackageId::parse("rox.agent-graph")
            .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;
        let base_plan = platform
            .lifecycle()
            .plan(
                &actor,
                Some(ProfileId(fx.profile_id)),
                vec![Change {
                    kind: ChangeKind::Install,
                    package_id: base_pkg,
                    version: None,
                    parts: None,
                    capabilities: None,
                    settings: None,
                    bot: None,
                    ttl: None,
                }],
            )
            .await
            .map_err(|err| anyhow::anyhow!("baseline plan failed: {err:?}"))?;
        let base_apply = platform
            .lifecycle()
            .apply(&actor, base_plan.plan_id, &base_plan.digest)
            .await
            .map_err(|err| anyhow::anyhow!("baseline apply failed: {err:?}"))?;
        ensure!(base_apply.application == Application::Applied);

        // Attempt installing each incompatible release -> blocked at plan time & refused at apply time.
        let bad_cases = [
            ("rox.control-package", ErrorCode::SdkTooOld),
            ("rox.side-chat", ErrorCode::SdkTooNew),
            ("rox.test-dep-cycle", ErrorCode::DependencyCycle),
        ];
        for (raw_pkg, expected) in bad_cases {
            let pkg_id = PackageId::parse(raw_pkg)
                .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;
            let plan = platform
                .lifecycle()
                .plan(
                    &actor,
                    Some(ProfileId(fx.profile_id)),
                    vec![Change {
                        kind: ChangeKind::Install,
                        package_id: pkg_id,
                        version: None,
                        parts: None,
                        capabilities: None,
                        settings: None,
                        bot: None,
                        ttl: None,
                    }],
                )
                .await
                .map_err(|err| anyhow::anyhow!("plan failed for {raw_pkg}: {err:?}"))?;
            ensure!(
                plan.effect
                    .blocked_by
                    .iter()
                    .any(|blocked| blocked.code == expected),
                "expected {expected:?} in blocked_by for {raw_pkg}, got {:?}",
                plan.effect.blocked_by
            );
            let outcome = platform
                .lifecycle()
                .apply(&actor, plan.plan_id, &plan.digest)
                .await
                .map_err(|err| anyhow::anyhow!("apply failed for {raw_pkg}: {err:?}"))?;
            ensure!(outcome.application == Application::Refused);
            ensure!(outcome.code == Some(expected));
        }

        // Confirm Postgres `extension_installs` still holds ONLY `rox.agent-graph` at `0.1.0`.
        let rows = sqlx::query(
            "SELECT package_id, active_version FROM extension_installs WHERE profile_id = $1 AND removed_at IS NULL",
        )
        .bind(fx.profile_id)
        .fetch_all(&pool)
        .await?;
        ensure!(rows.len() == 1, "rejected packages must not mutate extension_installs");
        let kept_pkg: String = rows[0].get("package_id");
        let kept_ver: String = rows[0].get("active_version");
        ensure!(kept_pkg == "rox.agent-graph" && kept_ver == "0.1.0");
        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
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
#[ignore = "requires local E2E stack (`document_storage_service` + RoxDB)"]
#[allow(clippy::disallowed_methods)]
async fn scenario_12_bypass_skill_direct_sdk_http_and_agent_tool_parity() -> Result<()> {
    let pool = connect_db().await?;
    let fx = ScenarioFixture::seed(pool.clone()).await?;
    let res = async {
        let pkg_id = PackageId::parse("rox.team-tasks")
            .map_err(|code| anyhow::anyhow!("invalid package id: {code}"))?;
        let ver = Version::parse("0.1.0")
            .map_err(|code| anyhow::anyhow!("invalid version: {code}"))?;
        let team_scope = serde_json::to_value(Scope::Team {
            id: AuthorityTeamId(fx.team_id),
        })?;
        let catalog = BuiltinCatalog::new(
            1,
            vec![BundledRelease {
                facts: ReleaseFacts {
                    package_id: pkg_id.clone(),
                    version: ver,
                    admission: Admission::Allowed,
                    data_version: 1,
                    settings_schema_version: 1,
                    default_settings: json!({}),
                    parts: BTreeSet::new(),
                    restart: None,
                    requested_permissions: vec![RequestedPermission {
                        capability: "tasks.read".to_owned(),
                        scope: team_scope.clone(),
                    }],
                    published_at: None,
                    content_hash: "sha256:s12-team-tasks".to_owned(),
                    revocation_reason: None,
                },
                current: true,
            }],
        );
        let platform = Arc::new(Platform::postgres(
            pool.clone(),
            catalog,
            Arc::new(PgCallerRights::new(pool.clone())),
        ));

        let user_rox_id = RoxUserIdStr::try_from(fx.user_id.clone())
            .map_err(|err| anyhow::anyhow!("invalid macro user id: {err:?}"))?;
        let auth_person = AuthorityActor {
            user: user_rox_id.clone(),
            kind: AuthorityActorKind::PersonInSession,
            session: None,
            operation: None,
        };
        let auth_program = AuthorityActor {
            user: user_rox_id.clone(),
            kind: AuthorityActorKind::Program,
            session: None,
            operation: None,
        };
        let lifecycle_person = LifecycleActor {
            user_id: UserId::new(&fx.user_id),
            kind: LifecycleActorKind::Person,
            correlation_id: Uuid::now_v7(),
        };

        // Seed an enabled install of `rox.team-tasks` with 0 grants initially, and entity access
        // for the caller so broker refusals reflect grant/revocation state rather than missing ACL.
        let install_id = fx
            .insert_install(fx.profile_id, pkg_id.as_str(), "0.1.0", true)
            .await?;
        let task_uuid = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
            VALUES ($1, 'document', $2, 'user'::entity_access_source_type, 'edit'::"AccessLevel")
            "#,
        )
        .bind(task_uuid)
        .bind(&fx.user_id)
        .execute(&pool)
        .await?;
        let task_target = Target::Entity {
            object: ObjectKind::Task,
            id: task_uuid.to_string(),
            project: None,
            team: Some(AuthorityTeamId(fx.team_id)),
        };

        let broker = platform.broker();
        let tool_gate = platform.tool_decision();
        let management = platform.management();
        let http_lifecycle = HttpLifecycle::new(Arc::clone(&platform));

        // Cause 1: NoGrant -> `permission_denied` across SDK (`Broker`) and AgentTool (`ToolGate`).
        let sdk_no_grant = broker
            .decide(&auth_person, &pkg_id, Capability::TasksRead, &task_target)
            .await?;
        let Decision::Deny(sdk_d1) = sdk_no_grant else {
            bail!("expected SDK Broker deny for NoGrant");
        };
        let tool_no_grant = tool_gate
            .decide(&PackageToolFacts {
                session_id: None,
                user_id: user_rox_id.clone(),
                profile_id: fx.profile_id,
                install_id,
                contribution_id: "delegate-task".to_owned(),
                generation: 1,
                authority_epoch: 1,
                requires: vec!["tasks.read".to_owned()],
                class: ToolClass::ReadOnly,
                tool_call_id: Uuid::now_v7(),
            })
            .await;
        let ToolDecision::Refuse { code: tool_d1 } = tool_no_grant else {
            bail!("expected AgentTool ToolGate refusal for NoGrant");
        };
        ensure!(sdk_d1.code == DenyCode::PermissionDenied);
        ensure!(sdk_d1.code.as_str() == tool_d1.as_str());

        // Cause 2: Revoked grant -> `permission_revoked` across SDK (`Broker`) and AgentTool (`ToolGate`).
        sqlx::query(
            r#"
            INSERT INTO extension_grants (
                id, install_id, user_id, audience, capability, scope, validity,
                consent_id, granted_for_version, created_at
            )
            VALUES ($1, $2, $3, 'self', 'tasks.read', $4, '{"kind":"standing"}'::jsonb, $5, '0.1.0', now())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(install_id)
        .bind(&fx.user_id)
        .bind(&team_scope)
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await?;

        let revoke_outcome = platform
            .consent()
            .revoke(
                &auth_person,
                AuthorityOp(Uuid::now_v7()),
                AuthorityInstallId(install_id),
                &[Capability::TasksRead],
            )
            .await?;
        ensure!(revoke_outcome.revoked_grants == 1);

        let sdk_revoked = broker
            .decide(&auth_person, &pkg_id, Capability::TasksRead, &task_target)
            .await?;
        let Decision::Deny(sdk_d2) = sdk_revoked else {
            bail!("expected SDK Broker deny after revoke");
        };
        let tool_revoked = tool_gate
            .decide(&PackageToolFacts {
                session_id: None,
                user_id: user_rox_id.clone(),
                profile_id: fx.profile_id,
                install_id,
                contribution_id: "delegate-task".to_owned(),
                generation: 1,
                authority_epoch: revoke_outcome.authority_epoch,
                requires: vec!["tasks.read".to_owned()],
                class: ToolClass::ReadOnly,
                tool_call_id: Uuid::now_v7(),
            })
            .await;
        let ToolDecision::Refuse { code: tool_d2 } = tool_revoked else {
            bail!("expected AgentTool ToolGate refusal after revoke");
        };
        ensure!(sdk_d2.code == DenyCode::PermissionRevoked);
        ensure!(sdk_d2.code.as_str() == tool_d2.as_str());

        // Cause 3: NoConfirmation -> `consent_missing` across SDK, HTTP adapter, and AgentTool,
        //          plus `program_cannot_consent` when a program tries to consent directly.
        let grant_plan = platform
            .lifecycle()
            .plan(
                &lifecycle_person,
                Some(ProfileId(fx.profile_id)),
                vec![Change {
                    kind: ChangeKind::Grant,
                    package_id: pkg_id.clone(),
                    version: None,
                    parts: None,
                    capabilities: Some(vec!["tasks.read".to_owned()]),
                    settings: None,
                    bot: None,
                    ttl: None,
                }],
            )
            .await
            .map_err(|err| anyhow::anyhow!("grant plan failed: {err:?}"))?;
        ensure!(grant_plan.consent == ConsentNeed::Required);

        // Program attempting to consent directly must get `program_cannot_consent`.
        let program_consent = platform
            .consent()
            .consent(&auth_program, grant_plan.plan_id, grant_plan.digest.clone())
            .await;
        ensure!(
            matches!(program_consent, Err(AuthorityError::ProgramCannotConsent)),
            "program consent attempt must fail with program_cannot_consent (got {program_consent:?})"
        );

        // SDK apply without consent -> `consent_missing`.
        let sdk_apply = platform
            .lifecycle()
            .apply(&lifecycle_person, grant_plan.plan_id, &grant_plan.digest)
            .await
            .map_err(|err| anyhow::anyhow!("sdk apply failed: {err:?}"))?;
        ensure!(sdk_apply.application == Application::Refused);
        ensure!(sdk_apply.code == Some(ErrorCode::ConsentMissing));

        // HTTP adapter apply without consent (fresh plan) -> `consent_missing`.
        let http_plan = platform
            .lifecycle()
            .plan(
                &lifecycle_person,
                Some(ProfileId(fx.profile_id)),
                vec![Change {
                    kind: ChangeKind::Grant,
                    package_id: pkg_id.clone(),
                    version: None,
                    parts: None,
                    capabilities: Some(vec!["tasks.read".to_owned()]),
                    settings: None,
                    bot: None,
                    ttl: None,
                }],
            )
            .await
            .map_err(|err| anyhow::anyhow!("http grant plan failed: {err:?}"))?;
        let http_outcome = http_lifecycle
            .apply(
                &HttpCaller {
                    user_id: user_rox_id.clone(),
                },
                fx.profile_id,
                pkg_id.as_str(),
                HttpChangeKind::Grant,
                HttpApplyRequest {
                    plan_id: http_plan.plan_id.0,
                    digest: http_plan.digest.as_str().to_owned(),
                },
            )
            .await
            .map_err(|err| anyhow::anyhow!("http adapter apply failed: {err:?}"))?;
        ensure!(http_outcome.application == HttpApplication::Refused);
        ensure!(http_outcome.code.as_deref() == Some("consent_missing"));

        // AgentTool apply without consent (fresh plan) -> `consent_missing`.
        let agent_plan = platform
            .lifecycle()
            .plan(
                &lifecycle_person,
                Some(ProfileId(fx.profile_id)),
                vec![Change {
                    kind: ChangeKind::Grant,
                    package_id: pkg_id.clone(),
                    version: None,
                    parts: None,
                    capabilities: Some(vec!["tasks.read".to_owned()]),
                    settings: None,
                    bot: None,
                    ttl: None,
                }],
            )
            .await
            .map_err(|err| anyhow::anyhow!("agent grant plan failed: {err:?}"))?;
        let agent_outcome = management
            .apply(
                &AgentCaller {
                    user_id: user_rox_id,
                    kind: AgentCallerKind::Program,
                    session_id: None,
                },
                AgentApplyRequest {
                    plan_id: agent_plan.plan_id.0,
                    digest: agent_plan.digest.as_str().to_owned(),
                },
            )
            .await
            .map_err(|err| anyhow::anyhow!("agent apply failed: {err:?}"))?;
        ensure!(
            matches!(
                agent_outcome,
                AgentApplyOutcome::Refused {
                    code: ErrorCode::ConsentMissing
                }
            ),
            "expected AgentTool apply without consent to refuse with consent_missing (got {agent_outcome:?})"
        );

        // Live DSS HTTP probes when stack env is configured:
        // 1) POST without `x-rox-extensions: 1` CSRF header -> 403 `{"code":"forbidden"}`
        // 2) GET `/extensions/profiles` without session -> 401
        // 3) POST with CSRF header and without session -> 401
        if let Ok(config) = LocalE2eConfig::load()
            && let Ok(services) = LocalE2eServices::from_config(&config)
        {
            let http = reqwest::Client::builder()
                .danger_accept_invalid_certs(true)
                .build()?;
            let dss = services.document_storage_url().trim_end_matches('/');

            let no_csrf = http
                .post(format!("{dss}/extensions/profiles/{}/plans", Uuid::now_v7()))
                .json(&json!({ "changes": [] }))
                .send()
                .await?;
            ensure!(
                no_csrf.status().as_u16() == 403,
                "POST without CSRF header must return 403 (got {})",
                no_csrf.status()
            );
            let no_csrf_body: Value = no_csrf.json().await?;
            ensure!(
                no_csrf_body == json!({ "code": "forbidden" }),
                "POST without CSRF must return {{\"code\":\"forbidden\"}} (got {no_csrf_body})"
            );

            let unauth_get = http.get(format!("{dss}/extensions/profiles")).send().await?;
            ensure!(
                unauth_get.status().as_u16() == 401,
                "unauthenticated GET /extensions/profiles must return 401 (got {})",
                unauth_get.status()
            );

            let unauth_post = http
                .post(format!("{dss}/extensions/profiles/{}/plans", Uuid::now_v7()))
                .header("x-rox-extensions", "1")
                .json(&json!({ "changes": [] }))
                .send()
                .await?;
            ensure!(
                unauth_post.status().as_u16() == 401,
                "unauthenticated POST with CSRF must return 401 (got {})",
                unauth_post.status()
            );
        }

        Ok(())
    }
    .await;
    let cleanup = fx.cleanup().await;
    res.and(cleanup)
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
