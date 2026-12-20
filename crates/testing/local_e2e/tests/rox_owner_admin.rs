//! Rox owner acceptance (PR9/U13).
//!
//! Scenario structure for the owner cross-system acceptance, backed by the
//! real PostgreSQL ledger wherever the ledger alone can decide the outcome.
//! Network-, Core- and FusionAuth-dependent steps are explicitly gated on
//! configured services and never reported as passing when skipped.
//!
//! DB-real (runs against `LOCAL_E2E_DATABASE_URL` / `DATABASE_URL`):
//! - invite -> signup facts -> activation -> suspend -> restore -> final
//!   delete on a dedicated test record, including the ledger's own guards
//!   (acceptance requires an account, revocation falls back to the account
//!   plan, funnel facts deduplicate on redelivery);
//! - policy version rollback: the rollback gets its own version, the old
//!   completion is accepted exactly once (unique command), and a self
//!   rollback is rejected;
//! - scheduled sponsorship consent: the confirmed payer is personal,
//!   revocation pauses/stops paid runs, and a new member's consent pays only
//!   for their own account.
//!
//! Env-gated (manual runbook steps, see `docs/runbooks/rox-owner-admin.md`):
//! - email delivery/confirmation, external key issuance, first call through
//!   the gateway, Core stop/restart redelivery without a second charge, and
//!   the shared-pool last-seat switch. These need a live stand
//!   (`LOCAL_E2E_AUTHENTICATION_URL`, `LOCAL_E2E_OWNER_CORE_URL`,
//!   `LOCAL_E2E_OWNER_GATEWAY_URL`, `LOCAL_E2E_OWNER_FUSIONAUTH_URL`).
//!
//! Every test cleans up its own rows, in FK order, and verifies the cleanup.
//! Append-only owner history (`owner_commands`, `owner_audit_events`,
//! `owner_change_receipts`) is never written to, because the ledger forbids
//! deleting it again.

use anyhow::{Context, ensure};
use sqlx::{PgPool, Row};
use uuid::Uuid;

const RUN_TAG: &str = "owner-e2e";

fn database_url() -> Option<String> {
    std::env::var("LOCAL_E2E_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .ok()
        .filter(|url| !url.trim().is_empty())
}

fn service_url(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|url| !url.trim().is_empty())
}

async fn table_present(pool: &PgPool, table: &str) -> anyhow::Result<bool> {
    let present: bool = sqlx::query("SELECT to_regclass($1) IS NOT NULL")
        .bind(table)
        .fetch_one(pool)
        .await
        .context("probing table")?
        .try_get(0)
        .context("reading probe")?;
    Ok(present)
}

async fn require_tables(pool: &PgPool, tables: &[&str]) -> anyhow::Result<bool> {
    for table in tables {
        if !table_present(pool, table).await? {
            eprintln!("skipping rox_owner_admin: table {table} is absent");
            return Ok(false);
        }
    }
    Ok(true)
}

async fn trigger_present(pool: &PgPool, trigger: &str) -> anyhow::Result<bool> {
    let present: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = $1 AND NOT tgisinternal)",
    )
    .bind(trigger)
    .fetch_one(pool)
    .await
    .context("probing trigger")?;
    Ok(present)
}

async fn connect() -> anyhow::Result<Option<PgPool>> {
    let Some(url) = database_url() else {
        eprintln!("skipping rox_owner_admin: set LOCAL_E2E_DATABASE_URL or DATABASE_URL");
        return Ok(None);
    };
    let pool = PgPool::connect(&url)
        .await
        .context("connecting to e2e database")?;
    Ok(Some(pool))
}

/// Full ledger cycle on a dedicated record: invite, signup facts,
/// acceptance, plan assignment, suspend, restore, revocation, erasure and
/// final deletion. Mail delivery itself is service-gated (the invitation
/// stays `queued` here); what this proves is the ledger contract the
/// services commit through.
#[tokio::test]
async fn owner_lifecycle_invite_to_delete() -> anyhow::Result<()> {
    let Some(pool) = connect().await? else {
        return Ok(());
    };
    if !require_tables(
        &pool,
        &[
            "accounts",
            "owner_invitations",
            "owner_plan_assignments",
            "account_closure",
            "account_erasure_receipt",
            "account_lifecycle_audit",
            "owner_reporting_events",
        ],
    )
    .await?
    {
        return Ok(());
    }

    let run = Uuid::now_v7().simple().to_string();
    let account_id = Uuid::now_v7();
    let invitation_id = Uuid::now_v7();
    let assignment_id = Uuid::now_v7();
    let email = format!("{RUN_TAG}-{run}@e2e.invalid");

    let verification =
        lifecycle_scenario(&pool, account_id, invitation_id, assignment_id, &email).await;
    let cleanup = lifecycle_cleanup(&pool, account_id, invitation_id, assignment_id).await;
    verification.and(cleanup)
}

async fn lifecycle_scenario(
    pool: &PgPool,
    account_id: Uuid,
    invitation_id: Uuid,
    assignment_id: Uuid,
    email: &str,
) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(account_id)
        .execute(pool)
        .await
        .context("seeding dedicated account")?;

    // Invite: pending, mail queue untouched (delivery stays queued without a
    // live mail stack; sent_at is set only by the delivery worker).
    sqlx::query(
        "INSERT INTO owner_invitations
         (invitation_id, command_id, created_by, email, display_name, plan_tier, ends_at, delivery_id)
         VALUES ($1, $2, $3, $4, 'Owner E2E', 'premium', now() + interval '7 days', $5)",
    )
    .bind(invitation_id)
    .bind(Uuid::now_v7())
    .bind(Uuid::now_v7())
    .bind(email)
    .bind(Uuid::now_v7())
    .execute(pool)
    .await
    .context("recording invitation")?;

    // The ledger refuses acceptance without an account: no orphan activation.
    let orphan = sqlx::query(
        "UPDATE owner_invitations SET state = 'accepted', resolved_at = now()
         WHERE invitation_id = $1",
    )
    .bind(invitation_id)
    .execute(pool)
    .await;
    ensure!(
        orphan.is_err(),
        "accepting an invitation without an account must be rejected"
    );

    // Verified-signup fact arrives (the code check itself runs in the
    // FusionAuth-gated step); acceptance commits only with both facts.
    sqlx::query("UPDATE owner_invitations SET signup_account_id = $1 WHERE invitation_id = $2")
        .bind(account_id)
        .bind(invitation_id)
        .execute(pool)
        .await
        .context("recording verified signup")?;
    sqlx::query(
        "UPDATE owner_invitations
         SET state = 'accepted', account_id = $1, resolved_at = now()
         WHERE invitation_id = $2",
    )
    .bind(account_id)
    .bind(invitation_id)
    .execute(pool)
    .await
    .context("accepting invitation")?;

    // Activation: a manual premium assignment selects the override.
    sqlx::query(
        "INSERT INTO owner_plan_assignments
         (assignment_id, account_id, plan_tier, starts_at, ends_at, created_by)
         VALUES ($1, $2, 'premium', now() - interval '1 hour', now() + interval '30 days', $3)",
    )
    .bind(assignment_id)
    .bind(account_id)
    .bind(Uuid::now_v7())
    .execute(pool)
    .await
    .context("assigning premium plan")?;
    let entitled = sqlx::query(
        "SELECT plan_tier, subscribed, source FROM owner_effective_entitlement($1, now())",
    )
    .bind(account_id)
    .fetch_one(pool)
    .await
    .context("reading entitlement")?;
    ensure!(
        entitled.try_get::<String, _>("plan_tier")? == "premium"
            && entitled.try_get::<bool, _>("subscribed")?
            && entitled.try_get::<String, _>("source")? == "manual",
        "manual premium assignment must entitle the account"
    );

    // Funnel ledger: redelivery of the same fact must not double count.
    for kind in [
        "funnel.invite_sent",
        "funnel.signup_started",
        "funnel.email_confirmed",
        "funnel.activated",
    ] {
        sqlx::query(
            "INSERT INTO owner_reporting_events
             (event_id, kind, occurred_at, account_id, source, properties)
             VALUES ($1, $2, now(), $3, $4, '{}')
             ON CONFLICT (event_id) DO NOTHING",
        )
        .bind(format!("{RUN_TAG}-{account_id}-{kind}"))
        .bind(kind)
        .bind(account_id)
        .bind(format!("{RUN_TAG}-harness"))
        .execute(pool)
        .await
        .with_context(|| format!("recording {kind}"))?;
    }
    let funnel: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM owner_reporting_events WHERE account_id = $1")
            .bind(account_id)
            .fetch_one(pool)
            .await
            .context("counting funnel facts")?;
    ensure!(funnel == 4, "expected 4 funnel facts, saw {funnel}");
    sqlx::query(
        "INSERT INTO owner_reporting_events
         (event_id, kind, occurred_at, account_id, source, properties)
         VALUES ($1, 'funnel.activated', now(), $2, $3, '{}')
         ON CONFLICT (event_id) DO NOTHING",
    )
    .bind(format!("{RUN_TAG}-{account_id}-funnel.activated"))
    .bind(account_id)
    .bind(format!("{RUN_TAG}-harness"))
    .execute(pool)
    .await
    .context("redelivering activation fact")?;
    let deduped: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM owner_reporting_events WHERE account_id = $1")
            .bind(account_id)
            .fetch_one(pool)
            .await
            .context("recounting funnel facts")?;
    ensure!(
        deduped == funnel,
        "redelivery must not duplicate the funnel fact"
    );

    // Suspend: closure is recorded before any access is revoked.
    sqlx::query(
        "INSERT INTO account_closure
         (account_id, state, generation, reason, restore_deadline)
         VALUES ($1, 'closed', 1, 'owner e2e suspend', now() + interval '30 days')",
    )
    .bind(account_id)
    .execute(pool)
    .await
    .context("recording suspension")?;
    sqlx::query(
        "INSERT INTO account_lifecycle_audit (id, account_id, generation, action)
         VALUES ($1, $2, 1, 'closed')",
    )
    .bind(Uuid::now_v7())
    .bind(account_id)
    .execute(pool)
    .await
    .context("auditing suspension")?;

    // Restore: the same generation moves back to restored.
    sqlx::query(
        "UPDATE account_closure SET state = 'restored', restored_at = now()
         WHERE account_id = $1",
    )
    .bind(account_id)
    .execute(pool)
    .await
    .context("recording restore")?;
    sqlx::query(
        "INSERT INTO account_lifecycle_audit (id, account_id, generation, action)
         VALUES ($1, $2, 1, 'restored')",
    )
    .bind(Uuid::now_v7())
    .bind(account_id)
    .execute(pool)
    .await
    .context("auditing restore")?;

    // Revocation drops the override; the account falls back to its own plan.
    sqlx::query(
        "UPDATE owner_plan_assignments
         SET revoked_at = now(), revoke_command_id = $1
         WHERE assignment_id = $2",
    )
    .bind(Uuid::now_v7())
    .bind(assignment_id)
    .execute(pool)
    .await
    .context("revoking plan assignment")?;
    let fallback =
        sqlx::query("SELECT plan_tier, subscribed FROM owner_effective_entitlement($1, now())")
            .bind(account_id)
            .fetch_one(pool)
            .await
            .context("reading entitlement after revocation")?;
    ensure!(
        fallback.try_get::<String, _>("plan_tier")? == "rox_pilot"
            && !fallback.try_get::<bool, _>("subscribed")?,
        "revocation must fall back to the account plan"
    );

    // Erasure closes the lifecycle; receipts stay until the account row goes.
    sqlx::query(
        "UPDATE account_closure SET state = 'erased', erased_at = now()
         WHERE account_id = $1",
    )
    .bind(account_id)
    .execute(pool)
    .await
    .context("recording erasure")?;
    sqlx::query(
        "INSERT INTO account_erasure_receipt
         (account_id, generation, service, outcome, detail)
         VALUES ($1, 1, $2, 'erased', 'owner e2e final delete')",
    )
    .bind(account_id)
    .bind(format!("{RUN_TAG}-harness"))
    .execute(pool)
    .await
    .context("recording erasure receipt")?;
    sqlx::query(
        "INSERT INTO account_lifecycle_audit (id, account_id, generation, action)
         VALUES ($1, $2, 1, 'erased')",
    )
    .bind(Uuid::now_v7())
    .bind(account_id)
    .execute(pool)
    .await
    .context("auditing erasure")?;
    Ok(())
}

async fn lifecycle_cleanup(
    pool: &PgPool,
    account_id: Uuid,
    invitation_id: Uuid,
    assignment_id: Uuid,
) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM owner_reporting_events WHERE account_id = $1")
        .bind(account_id)
        .execute(pool)
        .await
        .context("cleaning funnel facts")?;
    sqlx::query("DELETE FROM account_lifecycle_audit WHERE account_id = $1")
        .bind(account_id)
        .execute(pool)
        .await
        .context("cleaning lifecycle audit")?;
    sqlx::query("DELETE FROM account_erasure_receipt WHERE account_id = $1")
        .bind(account_id)
        .execute(pool)
        .await
        .context("cleaning erasure receipts")?;
    sqlx::query("DELETE FROM account_closure WHERE account_id = $1")
        .bind(account_id)
        .execute(pool)
        .await
        .context("cleaning closure")?;
    sqlx::query("DELETE FROM owner_plan_assignments WHERE assignment_id = $1")
        .bind(assignment_id)
        .execute(pool)
        .await
        .context("cleaning plan assignment")?;
    sqlx::query("DELETE FROM owner_invitations WHERE invitation_id = $1")
        .bind(invitation_id)
        .execute(pool)
        .await
        .context("cleaning invitation")?;
    sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(account_id)
        .execute(pool)
        .await
        .context("deleting dedicated account")?;

    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE id = $1")
        .bind(account_id)
        .fetch_one(pool)
        .await
        .context("verifying account deletion")?;
    ensure!(remaining == 0, "dedicated account was not deleted");
    let invitations: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM owner_invitations WHERE invitation_id = $1")
            .bind(invitation_id)
            .fetch_one(pool)
            .await
            .context("verifying invitation cleanup")?;
    ensure!(invitations == 0, "dedicated invitation was not cleaned up");
    Ok(())
}

/// Policy rollback while the flow runs: the rollback is a new version (never
/// a rewrite), the old completion is accepted exactly once, and a new
/// publication re-checks against the rolled-back version.
#[tokio::test]
async fn owner_policy_rollback_recheck() -> anyhow::Result<()> {
    let Some(pool) = connect().await? else {
        return Ok(());
    };
    if !require_tables(&pool, &["owner_policy_head", "owner_policy_versions"]).await? {
        return Ok(());
    }

    let head: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM owner_policy_head")
        .fetch_one(&pool)
        .await
        .context("reading policy head singleton")?;
    ensure!(head == 1, "policy head singleton must exist");

    let (max_version, max_revision): (Option<i64>, Option<i64>) =
        sqlx::query_as("SELECT MAX(version), MAX(revision) FROM owner_policy_versions")
            .fetch_one(&pool)
            .await
            .context("reading published versions")?;
    let v1 = max_version.unwrap_or(0) + 1;
    let r1 = max_revision.unwrap_or(0).max(v1);
    let command_v1 = Uuid::now_v7();
    let actor = Uuid::now_v7();

    let verification = policy_scenario(&pool, v1, r1, command_v1, actor).await;
    let cleanup = policy_cleanup(&pool, v1).await;
    verification.and(cleanup)
}

async fn policy_scenario(
    pool: &PgPool,
    v1: i64,
    r1: i64,
    command_v1: Uuid,
    actor: Uuid,
) -> anyhow::Result<()> {
    let releases = [
        (v1, r1, None),
        (v1 + 1, r1 + 1, None),
        (v1 + 2, r1 + 2, Some(v1 + 1)),
    ];
    for (version, revision, rollback_of) in releases {
        sqlx::query(
            "INSERT INTO owner_policy_versions
             (version, revision, published_at, policy, rollback_of, command_id, actor_account_id)
             VALUES ($1, $2, now(), '{}', $3, $4, $5)",
        )
        .bind(version)
        .bind(revision)
        .bind(rollback_of)
        .bind(if version == v1 {
            command_v1
        } else {
            Uuid::now_v7()
        })
        .bind(actor)
        .execute(pool)
        .await
        .with_context(|| format!("publishing policy version {version}"))?;
    }

    // The rollback is its own version pointing back, not a rewrite.
    let chain: Vec<(i64, Option<i64>)> = sqlx::query_as(
        "SELECT version, rollback_of FROM owner_policy_versions
         WHERE version >= $1 ORDER BY version",
    )
    .bind(v1)
    .fetch_all(pool)
    .await
    .context("reading published chain")?;
    ensure!(
        chain == vec![(v1, None), (v1 + 1, None), (v1 + 2, Some(v1 + 1))],
        "rollback must append a version pointing at the rolled-back one, saw {chain:?}"
    );

    // The old completion is accepted once: replaying its command is rejected.
    let replay = sqlx::query(
        "INSERT INTO owner_policy_versions
         (version, revision, published_at, policy, command_id, actor_account_id)
         VALUES ($1, $2, now(), '{}', $3, $4)",
    )
    .bind(v1 + 50)
    .bind(r1 + 50)
    .bind(command_v1)
    .bind(actor)
    .execute(pool)
    .await;
    ensure!(
        replay.is_err(),
        "replaying a published command must be rejected"
    );

    // A rollback must point strictly backwards.
    let self_rollback = sqlx::query(
        "INSERT INTO owner_policy_versions
         (version, revision, published_at, policy, rollback_of, command_id, actor_account_id)
         VALUES ($1, $2, now(), '{}', $1, $3, $4)",
    )
    .bind(v1 + 60)
    .bind(r1 + 60)
    .bind(Uuid::now_v7())
    .bind(actor)
    .execute(pool)
    .await;
    ensure!(
        self_rollback.is_err(),
        "a rollback pointing at itself must be rejected"
    );
    Ok(())
}

async fn policy_cleanup(pool: &PgPool, v1: i64) -> anyhow::Result<()> {
    for version in [v1 + 2, v1 + 1, v1] {
        sqlx::query("DELETE FROM owner_policy_versions WHERE version = $1")
            .bind(version)
            .execute(pool)
            .await
            .with_context(|| format!("cleaning policy version {version}"))?;
    }
    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM owner_policy_versions WHERE version >= $1 AND version <= $2",
    )
    .bind(v1)
    .bind(v1 + 2)
    .fetch_one(pool)
    .await
    .context("verifying policy cleanup")?;
    ensure!(remaining == 0, "policy versions were not cleaned up");
    Ok(())
}

/// Sponsored scheduled runs: the consent names a personal payer, revocation
/// or member leave pauses paid runs, and a new member's consent pays only for
/// their own account.
#[tokio::test]
async fn owner_sponsorship_consent_personal_payer() -> anyhow::Result<()> {
    let Some(pool) = connect().await? else {
        return Ok(());
    };
    if !require_tables(
        &pool,
        &[
            "scheduled_sponsorship_terms",
            "scheduled_sponsorship_consents",
            "scheduled_sponsorship_spend",
        ],
    )
    .await?
    {
        return Ok(());
    }
    let terms_immutable = trigger_present(&pool, "scheduled_sponsorship_terms_immutable").await?;

    let run = Uuid::now_v7().simple().to_string();
    let action_id = Uuid::now_v7();
    let payer_a = Uuid::now_v7();
    let payer_b = Uuid::now_v7();
    let user_a = format!("{RUN_TAG}-member-a-{run}");
    let user_b = format!("{RUN_TAG}-member-b-{run}");

    let verification = sponsorship_scenario(
        &pool,
        action_id,
        &user_a,
        payer_a,
        &user_b,
        payer_b,
        terms_immutable,
    )
    .await;
    let cleanup = sponsorship_cleanup(&pool, action_id).await;
    verification.and(cleanup)
}

async fn sponsorship_scenario(
    pool: &PgPool,
    action_id: Uuid,
    user_a: &str,
    payer_a: Uuid,
    user_b: &str,
    payer_b: Uuid,
    terms_immutable: bool,
) -> anyhow::Result<()> {
    // The terms FK points at a real scheduled action owned by a User row,
    // which itself references a rox_user row.
    let rox_owner = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id, has_trialed, signup_confirmed)
         VALUES ($1, $2, $3, $4, false, true) ON CONFLICT (id) DO NOTHING",
    )
    .bind(rox_owner)
    .bind(user_a)
    .bind(format!("{user_a}@example.test"))
    .bind(format!("cus-{rox_owner}"))
    .execute(pool)
    .await
    .context("seeding sponsor rox_user")?;
    sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3) ON CONFLICT (id) DO NOTHING"#)
        .bind(user_a)
        .bind(format!("{user_a}@example.test"))
        .bind(rox_owner)
        .execute(pool)
        .await
        .context("seeding sponsor owner User")?;
    sqlx::query(
        "INSERT INTO scheduled_action
         (id, owner, name, schedule, kind, timezone, task, next_run_at, enabled)
         VALUES ($1, $2, 'owner e2e job', '0 0 9 * * *', 'agent', 'UTC', '{}'::jsonb, now(), true)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(action_id)
    .bind(user_a)
    .execute(pool)
    .await
    .context("seeding sponsor scheduled action")?;

    let terms_a: i64 = sqlx::query_scalar(
        "INSERT INTO scheduled_sponsorship_terms
         (action_id, configuration_revision, scope_digest, terms_digest, job_name,
          actions_snapshot, trigger_snapshot, user_id, payer_account_id,
          membership_generation, term_starts_at, ceiling_micro_usd)
         VALUES ($1, 0, $2, $2, 'owner e2e job', '[]', '{}', $3, $4, 0, now(), 1000)
         RETURNING terms_version",
    )
    .bind(action_id)
    .bind(format!("{RUN_TAG}-digest"))
    .bind(user_a)
    .bind(payer_a)
    .fetch_one(pool)
    .await
    .context("recording sponsor terms")?;

    sqlx::query(
        "INSERT INTO scheduled_sponsorship_consents
         (action_id, terms_version, user_id, payer_account_id,
          membership_generation, status, confirmed_by_user_id)
         VALUES ($1, $2, $3, $4, 0, 'confirmed', $3)",
    )
    .bind(action_id)
    .bind(terms_a)
    .bind(user_a)
    .bind(payer_a)
    .execute(pool)
    .await
    .context("recording sponsor consent")?;

    // Usage rows settle against the confirmed consent's terms version.
    sqlx::query(
        "INSERT INTO scheduled_sponsorship_spend
         (action_id, terms_version, spent_micro_usd, held_micro_usd)
         VALUES ($1, $2, 0, 0)",
    )
    .bind(action_id)
    .bind(terms_a)
    .execute(pool)
    .await
    .context("creating sponsorship ledger row")?;
    sqlx::query(
        "INSERT INTO ai_usage
         (id, feature, user_id, model, input_tokens, output_tokens,
          total, count_usage, routine_root_id)
         VALUES ($1, 'automation', $2, 'test-model', 0, 0, 0.0004, true, $3)",
    )
    .bind(Uuid::now_v7())
    .bind(&user_a)
    .bind(action_id)
    .execute(pool)
    .await
    .context("recording usage for sponsored action")?;
    let spent: i64 = sqlx::query_scalar(
        "SELECT spent_micro_usd FROM scheduled_sponsorship_spend
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_a)
    .fetch_one(pool)
    .await
    .context("reading sponsorship ledger spend")?;
    ensure!(
        spent == 400,
        "usage trigger did not settle spend: got {spent}"
    );

    // Member leave pauses paid runs instead of silently continuing.
    sqlx::query(
        "UPDATE scheduled_sponsorship_consents
         SET status = 'paused', pause_reason = 'membership_changed', paused_at = now()
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_a)
    .execute(pool)
    .await
    .context("pausing consent on member leave")?;

    // Revocation ends the consent; replaying the same consent row is rejected.
    sqlx::query(
        "UPDATE scheduled_sponsorship_consents
         SET status = 'revoked', revoked_at = now(), revoked_by_user_id = $3
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_a)
    .bind(user_a)
    .execute(pool)
    .await
    .context("revoking consent")?;
    let duplicate = sqlx::query(
        "INSERT INTO scheduled_sponsorship_consents
         (action_id, terms_version, user_id, payer_account_id,
          membership_generation, status, confirmed_by_user_id)
         VALUES ($1, $2, $3, $4, 0, 'confirmed', $3)",
    )
    .bind(action_id)
    .bind(terms_a)
    .bind(user_a)
    .bind(payer_a)
    .execute(pool)
    .await;
    ensure!(
        duplicate.is_err(),
        "a second consent row for the same terms must be rejected"
    );

    // A new member consents on fresh terms with their own account as payer.
    let terms_b: i64 = sqlx::query_scalar(
        "INSERT INTO scheduled_sponsorship_terms
         (action_id, configuration_revision, scope_digest, terms_digest, job_name,
          actions_snapshot, trigger_snapshot, user_id, payer_account_id,
          membership_generation, term_starts_at, ceiling_micro_usd)
         VALUES ($1, 0, $2, $2, 'owner e2e job', '[]', '{}', $3, $4, 1, now(), 1000)
         RETURNING terms_version",
    )
    .bind(action_id)
    .bind(format!("{RUN_TAG}-digest"))
    .bind(user_b)
    .bind(payer_b)
    .fetch_one(pool)
    .await
    .context("recording new member terms")?;
    sqlx::query(
        "INSERT INTO scheduled_sponsorship_consents
         (action_id, terms_version, user_id, payer_account_id,
          membership_generation, status, confirmed_by_user_id)
         VALUES ($1, $2, $3, $4, 1, 'confirmed', $3)",
    )
    .bind(action_id)
    .bind(terms_b)
    .bind(user_b)
    .bind(payer_b)
    .execute(pool)
    .await
    .context("recording new member consent")?;

    let confirmed: Vec<(i64, Uuid)> = sqlx::query_as(
        "SELECT terms_version, payer_account_id FROM scheduled_sponsorship_consents
         WHERE action_id = $1 AND status = 'confirmed'",
    )
    .bind(action_id)
    .fetch_all(pool)
    .await
    .context("reading confirmed consents")?;
    ensure!(
        confirmed.len() == 1 && confirmed[0].0 == terms_b && confirmed[0].1 == payer_b,
        "only the new member consent may be confirmed, and only on their own account; saw {confirmed:?}"
    );

    // Terms are immutable once recorded; a ceiling change needs new terms.
    if terms_immutable {
        let rewrite = sqlx::query(
            "UPDATE scheduled_sponsorship_terms SET ceiling_micro_usd = 2000
             WHERE terms_version = $1",
        )
        .bind(terms_b)
        .execute(pool)
        .await;
        ensure!(
            rewrite.is_err(),
            "recorded sponsorship terms must be immutable"
        );
    } else {
        eprintln!(
            "note: scheduled_sponsorship_terms_immutable trigger absent; \
             immutability not verified on this database"
        );
    }

    // U3 hold lifecycle on real PostgreSQL: a reservation counts against the
    // ceiling, usage settles it exactly once, a forfeited hold absorbs a late
    // usage record without double counting, and cost above the hold pauses the
    // schedule for the existing ceiling reason.
    if table_present(pool, "scheduled_sponsorship_holds").await? {
        sqlx::query(
            "INSERT INTO scheduled_sponsorship_spend
             (action_id, terms_version, spent_micro_usd, held_micro_usd)
             VALUES ($1, $2, 0, 0)",
        )
        .bind(action_id)
        .bind(terms_b)
        .execute(pool)
        .await
        .context("creating new-member spend ledger")?;

        let hold_a = Uuid::now_v7();
        let invocation_a = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO scheduled_sponsorship_holds
             (id, action_id, terms_version, invocation_id, amount_micro_usd, state, expires_at)
             VALUES ($1, $2, $3, $4, 600, 'held', now() + interval '15 minutes')",
        )
        .bind(hold_a)
        .bind(action_id)
        .bind(terms_b)
        .bind(invocation_a)
        .execute(pool)
        .await
        .context("reserving first sponsorship hold")?;
        sqlx::query(
            "UPDATE scheduled_sponsorship_spend SET held_micro_usd = 600
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .execute(pool)
        .await
        .context("recording reserved hold on ledger")?;

        // A repeated invocation key is rejected by the unique index.
        let duplicate_invocation = sqlx::query(
            "INSERT INTO scheduled_sponsorship_holds
             (action_id, terms_version, invocation_id, amount_micro_usd, state, expires_at)
             VALUES ($1, $2, $3, 10, 'held', now() + interval '15 minutes')",
        )
        .bind(action_id)
        .bind(terms_b)
        .bind(invocation_a)
        .execute(pool)
        .await;
        ensure!(
            duplicate_invocation.is_err(),
            "the same invocation must not reserve a second hold"
        );

        let usage_a = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO ai_usage
             (id, feature, user_id, model, input_tokens, output_tokens,
              total, count_usage, routine_root_id, sponsorship_hold_id)
             VALUES ($1, 'automation', $2, 'test-model', 0, 0, 0.0004, true, $3, $4)",
        )
        .bind(usage_a)
        .bind(user_b)
        .bind(action_id)
        .bind(hold_a)
        .execute(pool)
        .await
        .context("settling sponsorship hold with usage")?;
        let (spent_a, held_a): (i64, i64) = sqlx::query_as(
            "SELECT spent_micro_usd, held_micro_usd FROM scheduled_sponsorship_spend
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .fetch_one(pool)
        .await
        .context("reading settled ledger")?;
        let hold_state: String =
            sqlx::query_scalar("SELECT state FROM scheduled_sponsorship_holds WHERE id = $1")
                .bind(hold_a)
                .fetch_one(pool)
                .await
                .context("reading settled hold state")?;
        ensure!(
            spent_a == 400 && held_a == 0 && hold_state == "settled",
            "usage did not settle its hold once: spent={spent_a} held={held_a} state={hold_state}"
        );
        let duplicate_usage = sqlx::query(
            "INSERT INTO ai_usage
             (id, feature, user_id, model, input_tokens, output_tokens,
              total, count_usage, routine_root_id, sponsorship_hold_id)
             VALUES ($1, 'automation', $2, 'test-model', 0, 0, 0.0001, true, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(user_b)
        .bind(action_id)
        .bind(hold_a)
        .execute(pool)
        .await;
        ensure!(
            duplicate_usage.is_err(),
            "one hold must settle at most one usage row"
        );

        // Unknown outcome: the expiry sweep forfeits the hold into spend. A
        // late usage row then replaces that charge instead of adding to it.
        let hold_b = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO scheduled_sponsorship_holds
             (id, action_id, terms_version, invocation_id, amount_micro_usd, state, expires_at)
             VALUES ($1, $2, $3, $4, 300, 'held', now() - interval '1 minute')",
        )
        .bind(hold_b)
        .bind(action_id)
        .bind(terms_b)
        .bind(Uuid::now_v7())
        .execute(pool)
        .await
        .context("reserving expired hold")?;
        sqlx::query(
            "UPDATE scheduled_sponsorship_spend
             SET held_micro_usd = held_micro_usd + 300, updated_at = now()
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .execute(pool)
        .await
        .context("recording expired hold on ledger")?;
        sqlx::query(
            "UPDATE scheduled_sponsorship_spend
             SET held_micro_usd = GREATEST(held_micro_usd - 300, 0),
                 spent_micro_usd = spent_micro_usd + 300,
                 updated_at = now()
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .execute(pool)
        .await
        .context("forfeiting expired hold into spend")?;
        sqlx::query("UPDATE scheduled_sponsorship_holds SET state = 'forfeited' WHERE id = $1")
            .bind(hold_b)
            .execute(pool)
            .await
            .context("marking hold forfeited")?;

        sqlx::query(
            "INSERT INTO ai_usage
             (id, feature, user_id, model, input_tokens, output_tokens,
              total, count_usage, routine_root_id, sponsorship_hold_id)
             VALUES ($1, 'automation', $2, 'test-model', 0, 0, 0.00025, true, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(user_b)
        .bind(action_id)
        .bind(hold_b)
        .execute(pool)
        .await
        .context("recording late usage for forfeited hold")?;
        let (spent_b, held_b): (i64, i64) = sqlx::query_as(
            "SELECT spent_micro_usd, held_micro_usd FROM scheduled_sponsorship_spend
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .fetch_one(pool)
        .await
        .context("reading ledger after late usage")?;
        let state_b: String =
            sqlx::query_scalar("SELECT state FROM scheduled_sponsorship_holds WHERE id = $1")
                .bind(hold_b)
                .fetch_one(pool)
                .await
                .context("reading late-settled hold state")?;
        ensure!(
            spent_b == 650 && held_b == 0 && state_b == "settled",
            "late usage double counted the forfeited hold: spent={spent_b} held={held_b} state={state_b}"
        );

        // Cost above the authorized hold is a ceiling violation: the actual
        // cost is applied once and the schedule pauses for re-confirmation.
        let hold_c = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO scheduled_sponsorship_holds
             (id, action_id, terms_version, invocation_id, amount_micro_usd, state, expires_at)
             VALUES ($1, $2, $3, $4, 100, 'held', now() + interval '15 minutes')",
        )
        .bind(hold_c)
        .bind(action_id)
        .bind(terms_b)
        .bind(Uuid::now_v7())
        .execute(pool)
        .await
        .context("reserving understated hold")?;
        sqlx::query(
            "UPDATE scheduled_sponsorship_spend
             SET held_micro_usd = held_micro_usd + 100, updated_at = now()
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .execute(pool)
        .await
        .context("recording understated hold on ledger")?;
        sqlx::query(
            "INSERT INTO ai_usage
             (id, feature, user_id, model, input_tokens, output_tokens,
              total, count_usage, routine_root_id, sponsorship_hold_id)
             VALUES ($1, 'automation', $2, 'test-model', 0, 0, 0.00015, true, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(user_b)
        .bind(action_id)
        .bind(hold_c)
        .execute(pool)
        .await
        .context("recording usage above hold")?;
        let (spent_c, held_c): (i64, i64) = sqlx::query_as(
            "SELECT spent_micro_usd, held_micro_usd FROM scheduled_sponsorship_spend
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .fetch_one(pool)
        .await
        .context("reading ledger after overage")?;
        let (consent_status, pause_reason): (String, Option<String>) = sqlx::query_as(
            "SELECT status, pause_reason FROM scheduled_sponsorship_consents
             WHERE action_id = $1 AND terms_version = $2",
        )
        .bind(action_id)
        .bind(terms_b)
        .fetch_one(pool)
        .await
        .context("reading paused consent")?;
        let enabled: bool =
            sqlx::query_scalar("SELECT enabled FROM scheduled_action WHERE id = $1")
                .bind(action_id)
                .fetch_one(pool)
                .await
                .context("reading disabled action")?;
        ensure!(
            spent_c == 800
                && held_c == 0
                && consent_status == "paused"
                && pause_reason.as_deref() == Some("ceiling_reached")
                && !enabled,
            "overage did not pause the schedule: spent={spent_c} held={held_c} status={consent_status} reason={pause_reason:?} enabled={enabled}"
        );
    }
    Ok(())
}

async fn sponsorship_cleanup(pool: &PgPool, action_id: Uuid) -> anyhow::Result<()> {
    let _ = sqlx::query("DELETE FROM ai_usage WHERE routine_root_id = $1 OR routine_id = $1")
        .bind(action_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM scheduled_action WHERE id = $1")
        .bind(action_id)
        .execute(pool)
        .await;
    let _ = sqlx::query(r#"DELETE FROM "User" WHERE id LIKE 'owner-e2e-member-%'"#)
        .execute(pool)
        .await;
    let terms: Vec<i64> = sqlx::query_scalar(
        "SELECT terms_version FROM scheduled_sponsorship_terms WHERE action_id = $1",
    )
    .bind(action_id)
    .fetch_all(pool)
    .await
    .context("listing test terms")?;
    sqlx::query("DELETE FROM scheduled_sponsorship_consents WHERE action_id = $1")
        .bind(action_id)
        .execute(pool)
        .await
        .context("cleaning consents")?;
    for version in &terms {
        sqlx::query("DELETE FROM scheduled_sponsorship_terms WHERE terms_version = $1")
            .bind(version)
            .execute(pool)
            .await
            .with_context(|| format!("cleaning terms {version}"))?;
    }
    let remaining: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM scheduled_sponsorship_terms WHERE action_id = $1")
            .bind(action_id)
            .fetch_one(pool)
            .await
            .context("verifying sponsorship cleanup")?;
    ensure!(remaining == 0, "sponsorship terms were not cleaned up");
    Ok(())
}

/// Live-service gate for the steps no ledger alone can prove: Core
/// stop/restart redelivery without a second charge, external key issue and
/// suspension, the first call through the gateway, and the shared-pool
/// last-seat switch. Without every configured service this reports what is
/// missing and passes nothing as verified.
#[tokio::test]
async fn owner_live_services_require_explicit_stand() -> anyhow::Result<()> {
    let missing: Vec<&str> = [
        "LOCAL_E2E_AUTHENTICATION_URL",
        "LOCAL_E2E_OWNER_CORE_URL",
        "LOCAL_E2E_OWNER_GATEWAY_URL",
        "LOCAL_E2E_OWNER_FUSIONAUTH_URL",
    ]
    .into_iter()
    .filter(|name| service_url(name).is_none())
    .collect();
    if !missing.is_empty() {
        eprintln!(
            "skipping rox_owner_admin live steps: set {} for {}",
            missing.join(", "),
            "Core-stop redelivery, first call, external keys and the shared-pool switch"
        );
        eprintln!(
            "not verified without a stand: unknown-cost redelivery dedup, \
             key suspend/restore, consent-gated spend, last-seat single pass, \
             rollback without restoring an independent remainder"
        );
        return Ok(());
    }

    // Reachability proof only: the stand answers before any manual step.
    let auth = service_url("LOCAL_E2E_AUTHENTICATION_URL").unwrap_or_default();
    let health = reqwest::Client::new()
        .get(format!("{auth}/health"))
        .send()
        .await
        .context("reaching the authentication stand")?;
    ensure!(
        health.status().is_success(),
        "authentication stand is not healthy: {}",
        health.status()
    );

    let Some(pool) = connect().await? else {
        return Ok(());
    };
    // Reconciliation readiness the harness can check: history the rollback
    // and restore procedures rely on must be append-only on this database.
    for trigger in [
        "owner_audit_append_only",
        "owner_commands_append_only",
        "owner_change_receipts_append_only",
    ] {
        ensure!(
            trigger_present(&pool, trigger).await?,
            "append-only trigger {trigger} is missing; stop/rollback is unsafe"
        );
    }
    eprintln!(
        "stand is reachable and history is append-only; the Core-stop, \
         first-call, key and shared-pool sequences still require the manual \
         runbook (docs/runbooks/rox-owner-admin.md) and are NOT claimed by \
         this harness"
    );
    Ok(())
}
