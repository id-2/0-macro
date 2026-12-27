use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::PgPool;

use scheduled_action_core::ports::ScheduledActionRepo;
use scheduled_action_core::sponsorship::{
    NewSponsorshipConsent, SponsorshipHoldRequest, SponsorshipHoldState, SponsorshipPauseReason,
    SponsorshipReserveOutcome, SponsorshipStatus, SponsorshipTerm, SponsorshipTriggerSummary,
};

use super::*;
use crate::pg_payer_resolver::PgPayerResolver;
use crate::pg_scheduled_action_repo::PgScheduledActionRepo;
use crate::pg_scheduled_action_repo::test::{
    NoBots, insert_user, sample_action, test_repo, user_owner,
};

const USER: &str = "macro|sponsor-adapter@rox.one";

fn user(id: &'static str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).expect("valid user id")
}

fn consent(action_id: Uuid, ceiling_micro_usd: i64, digest: &str) -> NewSponsorshipConsent {
    consent_starting_at(
        action_id,
        ceiling_micro_usd,
        digest,
        Utc::now() - Duration::minutes(1),
    )
}

fn consent_starting_at(
    action_id: Uuid,
    ceiling_micro_usd: i64,
    digest: &str,
    starts_at: DateTime<Utc>,
) -> NewSponsorshipConsent {
    NewSponsorshipConsent {
        action_id,
        configuration_revision: 0,
        scope_digest: digest.to_owned(),
        terms_digest: digest.to_owned(),
        job_name: "sponsored".to_owned(),
        actions_snapshot: Vec::new(),
        trigger_snapshot: SponsorshipTriggerSummary {
            kind: "cron".to_owned(),
            description: "Schedule".to_owned(),
            has_conditions: false,
        },
        payer_user_id: USER.to_owned(),
        payer_account_id: None,
        membership_generation: 0,
        team_id: None,
        term: SponsorshipTerm {
            starts_at,
            ends_at: None,
        },
        ceiling_micro_usd,
        confirmed_by_user_id: USER.to_owned(),
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn personal_payer_without_team_account_has_zero_generation_and_no_seat(pool: PgPool) {
    insert_user(&pool, USER).await;

    let context = PgPayerResolver::new(pool)
        .payer_context(&user(USER), None, None)
        .await
        .expect("payer context should resolve");

    assert_eq!(context.payer_user_id, user(USER));
    assert_eq!(context.payer_account_id, None);
    assert_eq!(context.membership_generation, 0);
    assert_eq!(context.team_id, None);
    assert!(context.payer_eligible);
    assert_eq!(context.spent_micro_usd, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn active_team_seat_reports_generation_and_team_and_conflicts_are_ineligible(pool: PgPool) {
    insert_user(&pool, USER).await;
    let account_id = Uuid::now_v7();
    let team_id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status) VALUES ($1, 'active')")
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("account should insert");
    sqlx::query("INSERT INTO account_user_links (account_id, user_profile_id) VALUES ($1, $2)")
        .bind(account_id)
        .bind(USER)
        .execute(&pool)
        .await
        .expect("account link should insert");
    sqlx::query(
        "INSERT INTO team (id, name, owner_id, slug) VALUES ($1, 'Sponsor team', $2, 'SPONSOR')",
    )
    .bind(team_id)
    .bind(USER)
    .execute(&pool)
    .await
    .expect("team should insert");
    sqlx::query(
        "INSERT INTO owner_team_membership_history
             (version, account_id, team_id, user_profile_id, role, valid_from)
         VALUES (42, $1, $2, $3, 'owner', now())",
    )
    .bind(account_id)
    .bind(team_id)
    .bind(USER)
    .execute(&pool)
    .await
    .expect("membership history should insert");

    let resolver = PgPayerResolver::new(pool.clone());
    let context = resolver
        .payer_context(&user(USER), None, None)
        .await
        .expect("payer context should resolve");
    assert_eq!(context.payer_account_id, Some(account_id));
    assert_eq!(context.membership_generation, 42);
    assert_eq!(context.team_id, Some(team_id));
    assert!(context.payer_eligible);

    sqlx::query("UPDATE accounts SET status = 'suspended' WHERE id = $1")
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("account should update");
    assert!(
        !resolver
            .payer_context(&user(USER), None, None)
            .await
            .expect("payer context should resolve")
            .payer_eligible
    );

    sqlx::query("UPDATE accounts SET status = 'active' WHERE id = $1")
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("account should update");
    // New membership writers reject a second seat; seed the legacy conflict
    // shape directly so the resolver's conflict check is exercised.
    sqlx::query("ALTER TABLE team_user DISABLE TRIGGER USER")
        .execute(&pool)
        .await
        .expect("team_user triggers should disable");
    sqlx::query("ALTER TABLE account_user_links DISABLE TRIGGER USER")
        .execute(&pool)
        .await
        .expect("account_user_links triggers should disable");
    let second_profile = "macro|sponsor-second-profile@rox.one";
    insert_user(&pool, second_profile).await;
    sqlx::query("INSERT INTO account_user_links (account_id, user_profile_id) VALUES ($1, $2)")
        .bind(account_id)
        .bind(second_profile)
        .execute(&pool)
        .await
        .expect("second account link should insert");
    sqlx::query(
        "INSERT INTO team_user (user_id, team_id, team_role)
         VALUES ($1, $3, 'owner'), ($2, $3, 'member')",
    )
    .bind(USER)
    .bind(second_profile)
    .bind(team_id)
    .execute(&pool)
    .await
    .expect("team seats should insert");
    sqlx::query("ALTER TABLE team_user ENABLE TRIGGER USER")
        .execute(&pool)
        .await
        .expect("team_user triggers should enable");
    sqlx::query("ALTER TABLE account_user_links ENABLE TRIGGER USER")
        .execute(&pool)
        .await
        .expect("account_user_links triggers should enable");
    assert!(
        !resolver
            .payer_context(&user(USER), None, None)
            .await
            .expect("payer context should resolve")
            .payer_eligible
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn confirmation_supersedes_prior_confirmed_consent_and_pause_disables_schedule(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let action_id = actions
        .create_action(sample_action(user_owner(USER), "sponsored"), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let repo = PgSponsorshipRepo::new(pool.clone(), actions);

    repo.insert_confirmed_consent(consent(action_id, 1_000_000, "digest-1"))
        .await
        .expect("first consent should confirm");
    let second = repo
        .insert_confirmed_consent(consent(action_id, 2_000_000, "digest-2"))
        .await
        .expect("second consent should confirm");
    assert_eq!(second.terms_version, 2);

    let statuses: Vec<(i64, String)> = sqlx::query_as(
        "SELECT terms_version, status FROM scheduled_sponsorship_consents
         WHERE action_id = $1 ORDER BY terms_version",
    )
    .bind(action_id)
    .fetch_all(&pool)
    .await
    .expect("consent statuses should load");
    assert_eq!(
        statuses,
        vec![(1, "superseded".to_owned()), (2, "confirmed".to_owned())]
    );
    let confirmed_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM scheduled_sponsorship_consents
         WHERE action_id = $1 AND status = 'confirmed'",
    )
    .bind(action_id)
    .fetch_one(&pool)
    .await
    .expect("confirmed consent should count");
    assert_eq!(confirmed_count, 1);

    repo.pause_paid_runs(
        action_id,
        Some(second.terms_version),
        SponsorshipPauseReason::CeilingReached,
    )
    .await
    .expect("consent should pause");
    let (_, latest) = repo
        .load_latest_for_action(action_id)
        .await
        .expect("latest consent should load");
    let latest = latest.expect("paused consent should remain readable");
    assert_eq!(latest.status, SponsorshipStatus::Paused);
    assert_eq!(
        latest.pause_reason,
        Some(SponsorshipPauseReason::CeilingReached)
    );
    let enabled: bool = sqlx::query_scalar("SELECT enabled FROM scheduled_action WHERE id = $1")
        .bind(action_id)
        .fetch_one(&pool)
        .await
        .expect("schedule enabled flag should load");
    assert!(!enabled);
}

async fn schedule_enabled(pool: &PgPool, action_id: Uuid) -> bool {
    sqlx::query_scalar("SELECT enabled FROM scheduled_action WHERE id = $1")
        .bind(action_id)
        .fetch_one(pool)
        .await
        .expect("schedule enabled flag should load")
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_pause_decided_on_older_terms_leaves_newly_confirmed_ones_running(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let action_id = actions
        .create_action(sample_action(user_owner(USER), "sponsored"), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let repo = PgSponsorshipRepo::new(pool.clone(), actions);

    // The owner confirms between the check that found the ceiling reached (or
    // no consent at all) and the pause it asks for.
    let old = repo
        .insert_confirmed_consent(consent(action_id, 1_000_000, "digest-1"))
        .await
        .expect("first consent should confirm");
    repo.insert_confirmed_consent(consent(action_id, 2_000_000, "digest-2"))
        .await
        .expect("second consent should confirm");
    for (judged, reason) in [
        (
            Some(old.terms_version),
            SponsorshipPauseReason::CeilingReached,
        ),
        (None, SponsorshipPauseReason::MissingConsent),
    ] {
        repo.pause_paid_runs(action_id, judged, reason)
            .await
            .expect("a late pause should not fail");
        let (_, latest) = repo
            .load_latest_for_action(action_id)
            .await
            .expect("latest consent should load");
        let latest = latest.expect("the new consent should be readable");
        assert_eq!(latest.status, SponsorshipStatus::Confirmed, "{judged:?}");
        assert_eq!(latest.pause_reason, None, "{judged:?}");
        assert!(schedule_enabled(&pool, action_id).await, "{judged:?}");
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_pause_without_any_consent_disables_the_schedule(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let action_id = actions
        .create_action(sample_action(user_owner(USER), "sponsored"), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    assert!(schedule_enabled(&pool, action_id).await);
    PgSponsorshipRepo::new(pool.clone(), actions)
        .pause_paid_runs(action_id, None, SponsorshipPauseReason::MissingConsent)
        .await
        .expect("the pause should apply");
    assert!(!schedule_enabled(&pool, action_id).await);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn revoke_disables_schedule_and_returns_revoked_consent(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let action_id = actions
        .create_action(sample_action(user_owner(USER), "sponsored"), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let repo = PgSponsorshipRepo::new(pool.clone(), actions);
    repo.insert_confirmed_consent(consent(action_id, 1_000_000, "digest"))
        .await
        .expect("consent should confirm");

    let revoked = repo
        .revoke_consent(action_id, &user(USER))
        .await
        .expect("consent should revoke")
        .expect("revoked consent should be returned");
    assert_eq!(revoked.status, SponsorshipStatus::Revoked);
    assert_eq!(
        revoked.pause_reason,
        Some(SponsorshipPauseReason::ConsentRevoked)
    );
    let enabled: bool = sqlx::query_scalar("SELECT enabled FROM scheduled_action WHERE id = $1")
        .bind(action_id)
        .fetch_one(&pool)
        .await
        .expect("schedule enabled flag should load");
    assert!(!enabled);
}

async fn spend(pool: &PgPool, action_id: Uuid, terms_version: i64) -> i64 {
    sqlx::query_scalar(
        "SELECT spent_micro_usd FROM scheduled_sponsorship_spend
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_version)
    .fetch_one(pool)
    .await
    .expect("spend ledger should load")
}

async fn insert_usage(
    pool: &PgPool,
    user_profile: &str,
    root_id: Option<Uuid>,
    routine_id: Option<Uuid>,
    session_id: Option<Uuid>,
    total: Option<f32>,
    count_usage: bool,
    agent_api_key_id: Option<Uuid>,
    created_at: DateTime<Utc>,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_usage (
             id, feature, user_id, model, input_tokens, output_tokens, total, created_at,
             count_usage, agent_api_key_id, agent_session_id, routine_id, routine_root_id
         )
         VALUES ($1, 'automation', $2, 'test-model', 0, 0, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(user_profile)
    .bind(total)
    .bind(created_at)
    .bind(count_usage)
    .bind(agent_api_key_id)
    .bind(session_id)
    .bind(routine_id)
    .bind(root_id)
    .execute(pool)
    .await
    .expect("usage should insert");
    id
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn usage_rows_maintain_the_terms_ledger_once_and_respect_filters(pool: PgPool) {
    insert_user(&pool, USER).await;
    let account_id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status) VALUES ($1, 'active')")
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("account should insert");
    sqlx::query("INSERT INTO account_user_links (account_id, user_profile_id) VALUES ($1, $2)")
        .bind(account_id)
        .bind(USER)
        .execute(&pool)
        .await
        .expect("account link should insert");
    let actions = Arc::new(test_repo(pool.clone()));
    let action_id = actions
        .create_action(sample_action(user_owner(USER), "sponsored"), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let repo = PgSponsorshipRepo::new(pool.clone(), actions);
    let term_start = Utc::now() - Duration::minutes(10);
    let confirmed = repo
        .insert_confirmed_consent(consent_starting_at(
            action_id, 5_000_000, "digest", term_start,
        ))
        .await
        .expect("consent should confirm");
    let terms_version = confirmed.terms_version;
    assert_eq!(spend(&pool, action_id, terms_version).await, 0);

    // Before the term starts is never counted.
    insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        None,
        Some(0.0001),
        true,
        None,
        term_start - Duration::seconds(1),
    )
    .await;
    assert_eq!(spend(&pool, action_id, terms_version).await, 0);

    // Either routine identifier counts once.
    let root_usage = insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        None,
        Some(0.0001),
        true,
        None,
        term_start + Duration::seconds(1),
    )
    .await;
    insert_usage(
        &pool,
        USER,
        None,
        Some(action_id),
        None,
        Some(0.0002),
        true,
        None,
        term_start + Duration::seconds(2),
    )
    .await;
    assert_eq!(spend(&pool, action_id, terms_version).await, 300);

    // A session execution record counts once even when the routine id also matches.
    let execution_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO action_execution_record
             (id, action_id, start_time, end_time, is_success)
         VALUES ($1, $2, $3, $4, true)",
    )
    .bind(execution_id)
    .bind(action_id)
    .bind(term_start + Duration::minutes(1))
    .bind(term_start + Duration::minutes(2))
    .execute(&pool)
    .await
    .expect("execution record should insert");
    let session_usage = insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        Some(execution_id),
        Some(0.0003),
        true,
        None,
        term_start + Duration::minutes(2),
    )
    .await;
    assert_eq!(spend(&pool, action_id, terms_version).await, 600);

    // Personal-key rows and non-counted rows never count.
    let key_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
         VALUES ($1, 'owned', 'Agent', 'agent', true, $2)",
    )
    .bind(key_id)
    .bind(USER)
    .execute(&pool)
    .await
    .expect("bot should insert");
    sqlx::query(
        "INSERT INTO agent_api_keys
             (bot_id, provider, key_ciphertext, encryption_version, kms_key_id, key_prefix)
         VALUES ($1, 'anthropic', '\\x01'::bytea, 1, 'kms-key', 'sk-ant-')",
    )
    .bind(key_id)
    .execute(&pool)
    .await
    .expect("agent key should insert");
    insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        None,
        Some(0.0004),
        true,
        Some(key_id),
        term_start + Duration::minutes(3),
    )
    .await;
    insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        None,
        Some(0.0005),
        false,
        None,
        term_start + Duration::minutes(3),
    )
    .await;
    assert_eq!(spend(&pool, action_id, terms_version).await, 600);

    // An unpriced row uses the same fallback token prices as the old query.
    let fallback_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_usage (
             id, feature, user_id, model, input_tokens, output_tokens,
             cache_read_input_tokens, cache_write_input_tokens,
             created_at, count_usage, routine_root_id
         )
         VALUES ($1, 'automation', $2, 'test-model', 2, 1, 2, 4, $3, true, $4)",
    )
    .bind(fallback_id)
    .bind(USER)
    .bind(term_start + Duration::minutes(4))
    .bind(action_id)
    .execute(&pool)
    .await
    .expect("fallback usage should insert");
    assert_eq!(spend(&pool, action_id, terms_version).await, 661);

    // Delete and price recalculation apply their deltas once.
    sqlx::query("DELETE FROM ai_usage WHERE id = $1")
        .bind(session_usage)
        .execute(&pool)
        .await
        .expect("usage should delete");
    assert_eq!(spend(&pool, action_id, terms_version).await, 361);
    sqlx::query("UPDATE ai_usage SET total = 0.00025 WHERE id = $1")
        .bind(root_usage)
        .execute(&pool)
        .await
        .expect("usage should reprice");
    assert_eq!(spend(&pool, action_id, terms_version).await, 511);

    // The resolver reads the maintained ledger instead of summing history.
    sqlx::query(
        "UPDATE scheduled_sponsorship_spend SET spent_micro_usd = 999
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_version)
    .execute(&pool)
    .await
    .expect("ledger should update");
    let context = repo
        .resolve_payer_context(&user(USER), Some(action_id), Some(term_start))
        .await
        .expect("payer context should resolve");
    assert_eq!(context.spent_micro_usd, 999);

    // A missing ledger row for confirmed terms refuses rather than reading zero.
    sqlx::query(
        "DELETE FROM scheduled_sponsorship_spend WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_version)
    .execute(&pool)
    .await
    .expect("ledger should delete");
    let error = repo
        .resolve_payer_context(&user(USER), Some(action_id), Some(term_start))
        .await
        .expect_err("missing ledger must refuse");
    assert!(
        error
            .to_string()
            .contains("missing sponsorship spend ledger")
    );
}

#[sqlx::test(migrations = false)]
async fn migration_backfills_confirmed_terms_and_starts_empty_terms_at_zero(pool: PgPool) {
    use sqlx::migrate::Migrator;
    use std::borrow::Cow;

    sqlx::raw_sql("DROP SCHEMA public CASCADE; CREATE SCHEMA public;")
        .execute(&pool)
        .await
        .expect("schema should reset");
    Migrator {
        migrations: Cow::Owned(
            ROX_DB_MIGRATIONS
                .iter()
                .filter(|migration| migration.version < 20261215080000)
                .cloned()
                .collect(),
        ),
        ..Migrator::DEFAULT
    }
    .run(&pool)
    .await
    .expect("previous schema should migrate");

    insert_user(&pool, USER).await;
    let action_id = Uuid::now_v7();
    let empty_action_id = Uuid::now_v7();
    for id in [action_id, empty_action_id] {
        sqlx::query(
            "INSERT INTO scheduled_action
                 (id, owner, name, schedule, kind, timezone, task, next_run_at, enabled)
             VALUES ($1, $2, 'sponsored', '0 0 9 * * *', 'Agent', 'UTC', '{}'::jsonb, now(), true)",
        )
        .bind(id)
        .bind(USER)
        .execute(&pool)
        .await
        .expect("scheduled action should insert");
    }
    let term_start = Utc::now() - Duration::minutes(10);
    for id in [action_id, empty_action_id] {
        let terms_version: i64 = sqlx::query_scalar(
            "INSERT INTO scheduled_sponsorship_terms
                 (action_id, configuration_revision, scope_digest, terms_digest, job_name,
                  actions_snapshot, trigger_snapshot, user_id, payer_account_id,
                  membership_generation, term_starts_at, ceiling_micro_usd)
             VALUES ($1, 0, 'digest', 'digest', 'sponsored', '[]', '{}', $2, NULL, 0, $3, 5000000)
             RETURNING terms_version",
        )
        .bind(id)
        .bind(USER)
        .bind(term_start)
        .fetch_one(&pool)
        .await
        .expect("terms should insert");
        sqlx::query(
            "INSERT INTO scheduled_sponsorship_consents
                 (action_id, terms_version, user_id, membership_generation, status, confirmed_by_user_id)
             VALUES ($1, $2, $3, 0, 'confirmed', $3)",
        )
        .bind(id)
        .bind(terms_version)
        .bind(USER)
        .execute(&pool)
        .await
        .expect("consent should insert");
    }

    // The old predicate counted both matching rows after the term started;
    // their sum is 2.8 micro-USD, which the old resolver truncated to 2.
    for (total, at, counted) in [
        (0.0001_f32, term_start - Duration::seconds(1), true),
        (0.0000014_f32, term_start + Duration::seconds(1), true),
        (0.0000014_f32, term_start + Duration::seconds(2), true),
        (0.0009_f32, term_start + Duration::seconds(3), false),
    ] {
        sqlx::query(
            "INSERT INTO ai_usage (
                 id, feature, user_id, model, input_tokens, output_tokens, total, created_at,
                 count_usage, routine_root_id
             )
             VALUES ($1, 'automation', $2, 'test-model', 0, 0, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(USER)
        .bind(total)
        .bind(at)
        .bind(counted)
        .bind(action_id)
        .execute(&pool)
        .await
        .expect("usage should insert");
    }

    ROX_DB_MIGRATIONS
        .run(&pool)
        .await
        .expect("new schema should migrate");

    let versions: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "SELECT action_id, terms_version, spent_micro_usd
         FROM scheduled_sponsorship_spend
         ORDER BY action_id",
    )
    .fetch_all(&pool)
    .await
    .expect("ledger rows should load");
    let action_spend = versions
        .iter()
        .find(|(id, _, _)| *id == action_id)
        .map(|(_, _, spent)| *spent);
    let empty_spend = versions
        .iter()
        .find(|(id, _, _)| *id == empty_action_id)
        .map(|(_, _, spent)| *spent);
    assert_eq!(action_spend, Some(2));
    assert_eq!(empty_spend, Some(0));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn reconfirmation_creates_a_zero_ledger_for_the_new_terms_version(pool: PgPool) {
    insert_user(&pool, USER).await;
    let account_id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status) VALUES ($1, 'active')")
        .bind(account_id)
        .execute(&pool)
        .await
        .expect("account should insert");
    sqlx::query("INSERT INTO account_user_links (account_id, user_profile_id) VALUES ($1, $2)")
        .bind(account_id)
        .bind(USER)
        .execute(&pool)
        .await
        .expect("account link should insert");
    let actions = Arc::new(test_repo(pool.clone()));
    let action_id = actions
        .create_action(sample_action(user_owner(USER), "sponsored"), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let repo = PgSponsorshipRepo::new(pool.clone(), actions);
    let first_start = Utc::now() - Duration::minutes(10);
    let first = repo
        .insert_confirmed_consent(consent_starting_at(
            action_id,
            5_000_000,
            "digest-1",
            first_start,
        ))
        .await
        .expect("first consent should confirm");
    insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        None,
        Some(0.001),
        true,
        None,
        first_start + Duration::minutes(1),
    )
    .await;
    assert_eq!(spend(&pool, action_id, first.terms_version).await, 1000);

    let second_start = Utc::now() - Duration::seconds(1);
    let second = repo
        .insert_confirmed_consent(consent_starting_at(
            action_id,
            5_000_000,
            "digest-2",
            second_start,
        ))
        .await
        .expect("second consent should confirm");
    assert_eq!(spend(&pool, action_id, first.terms_version).await, 1000);
    assert_eq!(spend(&pool, action_id, second.terms_version).await, 0);
    let context = repo
        .resolve_payer_context(&user(USER), Some(action_id), Some(second_start))
        .await
        .expect("new terms payer context should resolve");
    assert_eq!(context.spent_micro_usd, 0);

    // A hold from the previous terms version settles its own ledger even when
    // the later usage row would also match the current terms by action id.
    let hold_id = Uuid::now_v7();
    let invocation_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO scheduled_sponsorship_holds
             (id, action_id, terms_version, invocation_id, amount_micro_usd,
              state, expires_at)
         VALUES ($1, $2, $3, $4, 5000, 'held', now() + interval '10 minutes')",
    )
    .bind(hold_id)
    .bind(action_id)
    .bind(first.terms_version)
    .bind(invocation_id)
    .execute(&pool)
    .await
    .expect("hold should insert");
    sqlx::query(
        "UPDATE scheduled_sponsorship_spend SET held_micro_usd = 5000
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(first.terms_version)
    .execute(&pool)
    .await
    .expect("hold should be reserved in the ledger");
    let usage_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_usage (
             id, feature, user_id, model, input_tokens, output_tokens,
             total, created_at, count_usage, routine_root_id, sponsorship_hold_id
         )
         VALUES ($1, 'automation', $2, 'test-model', 0, 0, $3, $4, true, $5, $6)",
    )
    .bind(usage_id)
    .bind(USER)
    .bind(0.002_f32)
    .bind(Utc::now())
    .bind(action_id)
    .bind(hold_id)
    .execute(&pool)
    .await
    .expect("held usage should insert");
    assert_eq!(spend(&pool, action_id, first.terms_version).await, 3000);
    assert_eq!(spend(&pool, action_id, second.terms_version).await, 0);
    let (held, state, settled_usage): (i64, String, Option<Uuid>) = sqlx::query_as(
        "SELECT s.held_micro_usd, h.state, h.usage_id
         FROM scheduled_sponsorship_spend s
         JOIN scheduled_sponsorship_holds h
           ON h.action_id = s.action_id AND h.terms_version = s.terms_version
         WHERE h.id = $1 AND s.action_id = $2 AND s.terms_version = $3",
    )
    .bind(hold_id)
    .bind(action_id)
    .bind(first.terms_version)
    .fetch_one(&pool)
    .await
    .expect("hold should load");
    assert_eq!(held, 0);
    assert_eq!(state, "settled");
    assert_eq!(settled_usage, Some(usage_id));
}

async fn sponsored(
    actions: &PgScheduledActionRepo<NoBots>,
    repo: &PgSponsorshipRepo<NoBots>,
    ceiling_micro_usd: i64,
    name: &str,
) -> (Uuid, i64) {
    let action_id = actions
        .create_action(sample_action(user_owner(USER), name), None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let confirmed = repo
        .insert_confirmed_consent(consent(
            action_id,
            ceiling_micro_usd,
            &format!("digest-{name}"),
        ))
        .await
        .expect("consent should confirm");
    (action_id, confirmed.terms_version)
}

fn hold_request(
    action_id: Uuid,
    terms_version: i64,
    invocation_id: Uuid,
    amount_micro_usd: i64,
) -> SponsorshipHoldRequest {
    SponsorshipHoldRequest {
        action_id,
        terms_version,
        invocation_id,
        amount_micro_usd,
        expires_at: Utc::now() + Duration::minutes(5),
    }
}

async fn ledger(pool: &PgPool, action_id: Uuid, terms_version: i64) -> (i64, i64) {
    sqlx::query_as(
        "SELECT spent_micro_usd, held_micro_usd FROM scheduled_sponsorship_spend
         WHERE action_id = $1 AND terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_version)
    .fetch_one(pool)
    .await
    .expect("spend ledger should load")
}

async fn hold_count(pool: &PgPool, action_id: Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM scheduled_sponsorship_holds WHERE action_id = $1")
        .bind(action_id)
        .fetch_one(pool)
        .await
        .expect("hold count should load")
}

async fn insert_hold_usage(
    pool: &PgPool,
    user_profile: &str,
    root_id: Uuid,
    total: f32,
    hold_id: Uuid,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_usage (
             id, feature, user_id, model, input_tokens, output_tokens, total, created_at,
             count_usage, routine_root_id, sponsorship_hold_id
         )
         VALUES ($1, 'automation', $2, 'test-model', 0, 0, $3, now(), true, $4, $5)",
    )
    .bind(id)
    .bind(user_profile)
    .bind(total)
    .bind(root_id)
    .bind(hold_id)
    .execute(pool)
    .await
    .expect("hold usage should insert");
    id
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn concurrent_reservations_at_ceiling_yield_one_hold(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 100, "concurrent").await;

    let (first, second) = tokio::join!(
        repo.reserve_hold(hold_request(action_id, terms_version, Uuid::now_v7(), 60,)),
        repo.reserve_hold(hold_request(action_id, terms_version, Uuid::now_v7(), 60,))
    );
    let mut reserved = 0;
    let mut ceiling_reached = 0;
    for outcome in [first, second] {
        match outcome.expect("reserve should not error") {
            SponsorshipReserveOutcome::Reserved(_) => reserved += 1,
            SponsorshipReserveOutcome::CeilingReached => ceiling_reached += 1,
            other => panic!("unexpected reserve outcome: {other:?}"),
        }
    }
    assert_eq!(reserved, 1);
    assert_eq!(ceiling_reached, 1);
    assert_eq!(hold_count(&pool, action_id).await, 1);
    assert_eq!(ledger(&pool, action_id, terms_version).await, (0, 60));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn concurrent_duplicate_invocation_returns_existing_without_double_hold(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 500, "duplicate").await;
    let invocation_id = Uuid::now_v7();

    let (first, second) = tokio::join!(
        repo.reserve_hold(hold_request(action_id, terms_version, invocation_id, 60,)),
        repo.reserve_hold(hold_request(action_id, terms_version, invocation_id, 60,))
    );
    let mut holds = Vec::new();
    let mut reserved = 0;
    let mut existing = 0;
    for outcome in [first, second] {
        match outcome.expect("reserve should not error") {
            SponsorshipReserveOutcome::Reserved(hold) => {
                reserved += 1;
                holds.push(hold);
            }
            SponsorshipReserveOutcome::Existing(hold) => {
                existing += 1;
                holds.push(hold);
            }
            other => panic!("unexpected reserve outcome: {other:?}"),
        }
    }
    assert_eq!(reserved, 1);
    assert_eq!(existing, 1);
    assert_eq!(holds[0].id, holds[1].id);
    assert_eq!(hold_count(&pool, action_id).await, 1);
    assert_eq!(ledger(&pool, action_id, terms_version).await, (0, 60));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn same_invocation_with_different_amount_is_rejected(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 500, "different").await;
    let invocation_id = Uuid::now_v7();

    let reserved = repo
        .reserve_hold(hold_request(action_id, terms_version, invocation_id, 60))
        .await
        .expect("first reserve should succeed");
    let SponsorshipReserveOutcome::Reserved(first) = reserved else {
        panic!("first reserve should insert a hold");
    };
    let error = repo
        .reserve_hold(hold_request(action_id, terms_version, invocation_id, 70))
        .await
        .expect_err("different amount must conflict");
    assert!(error.to_string().contains("different terms"));
    let replay = repo
        .reserve_hold(hold_request(action_id, terms_version, invocation_id, 60))
        .await
        .expect("same request should replay");
    let SponsorshipReserveOutcome::Existing(second) = replay else {
        panic!("same request should return existing hold");
    };
    assert_eq!(first.id, second.id);
    assert_eq!(hold_count(&pool, action_id).await, 1);
    assert_eq!(ledger(&pool, action_id, terms_version).await, (0, 60));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn ceiling_equality_is_accepted_and_overflow_rejected(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 100, "ceiling").await;
    insert_usage(
        &pool,
        USER,
        Some(action_id),
        None,
        None,
        Some(0.00004),
        true,
        None,
        Utc::now(),
    )
    .await;
    assert_eq!(ledger(&pool, action_id, terms_version).await, (40, 0));

    let outcome = repo
        .reserve_hold(hold_request(action_id, terms_version, Uuid::now_v7(), 60))
        .await
        .expect("ceiling equality reserve should not error");
    assert!(matches!(outcome, SponsorshipReserveOutcome::Reserved(_)));

    let over = repo
        .reserve_hold(hold_request(action_id, terms_version, Uuid::now_v7(), 1))
        .await
        .expect("overflow reserve should return outcome");
    assert!(matches!(over, SponsorshipReserveOutcome::CeilingReached));
    assert_eq!(hold_count(&pool, action_id).await, 1);
    assert_eq!(ledger(&pool, action_id, terms_version).await, (40, 60));
    let context = repo
        .resolve_payer_context(&user(USER), Some(action_id), Some(Utc::now()))
        .await
        .expect("payer context should resolve");
    assert_eq!(context.spent_micro_usd, 40);
    assert_eq!(context.held_micro_usd, 60);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn release_hold_only_releases_held_and_is_idempotent(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 1000, "release").await;

    let invocation_id = Uuid::now_v7();
    let SponsorshipReserveOutcome::Reserved(hold) = repo
        .reserve_hold(hold_request(action_id, terms_version, invocation_id, 100))
        .await
        .expect("reserve should succeed")
    else {
        panic!("reserve should insert a hold");
    };
    let wrong = repo
        .release_hold(hold.id, Uuid::now_v7())
        .await
        .expect_err("wrong invocation must not release");
    assert!(wrong.to_string().contains("does not belong"));
    assert_eq!(ledger(&pool, action_id, terms_version).await, (0, 100));

    repo.release_hold(hold.id, invocation_id)
        .await
        .expect("held hold should release");
    repo.release_hold(hold.id, invocation_id)
        .await
        .expect("released hold should replay");
    let (held, state): (i64, String) = sqlx::query_as(
        "SELECT s.held_micro_usd, h.state
         FROM scheduled_sponsorship_spend s
         JOIN scheduled_sponsorship_holds h
           ON h.action_id = s.action_id AND h.terms_version = s.terms_version
         WHERE h.id = $1",
    )
    .bind(hold.id)
    .fetch_one(&pool)
    .await
    .expect("hold should load");
    assert_eq!(held, 0);
    assert_eq!(state, "released");

    let settled_invocation = Uuid::now_v7();
    let SponsorshipReserveOutcome::Reserved(settled_hold) = repo
        .reserve_hold(hold_request(
            action_id,
            terms_version,
            settled_invocation,
            100,
        ))
        .await
        .expect("settled reserve should succeed")
    else {
        panic!("reserve should insert a hold");
    };
    insert_hold_usage(&pool, USER, action_id, 0.00005, settled_hold.id).await;
    let error = repo
        .release_hold(settled_hold.id, settled_invocation)
        .await
        .expect_err("settled hold must not release");
    assert!(error.to_string().contains("cannot be released"));

    let forfeited_invocation = Uuid::now_v7();
    let SponsorshipHoldRequest {
        action_id: forfeit_action,
        terms_version: forfeit_terms,
        invocation_id: forfeit_invocation_id,
        amount_micro_usd: forfeit_amount,
        ..
    } = hold_request(action_id, terms_version, forfeited_invocation, 100);
    let SponsorshipReserveOutcome::Reserved(forfeited_hold) = repo
        .reserve_hold(SponsorshipHoldRequest {
            action_id: forfeit_action,
            terms_version: forfeit_terms,
            invocation_id: forfeit_invocation_id,
            amount_micro_usd: forfeit_amount,
            expires_at: Utc::now() - Duration::minutes(1),
        })
        .await
        .expect("forfeited reserve should succeed")
    else {
        panic!("reserve should insert a hold");
    };
    assert_eq!(
        repo.forfeit_expired_holds(Utc::now(), 10)
            .await
            .expect("expired sweep should succeed"),
        1
    );
    let error = repo
        .release_hold(forfeited_hold.id, forfeited_invocation)
        .await
        .expect_err("forfeited hold must not release");
    assert!(error.to_string().contains("cannot be released"));
    let state: String =
        sqlx::query_scalar("SELECT state FROM scheduled_sponsorship_holds WHERE id = $1")
            .bind(forfeited_hold.id)
            .fetch_one(&pool)
            .await
            .expect("forfeited hold should load");
    assert_eq!(state, SponsorshipHoldState::Forfeited.as_db());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn expired_sweep_forfeits_each_hold_once_in_bounded_batches(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 1000, "sweep").await;

    for _ in 0..2 {
        let outcome = repo
            .reserve_hold(hold_request(action_id, terms_version, Uuid::now_v7(), 100))
            .await
            .expect("reserve should succeed");
        assert!(matches!(outcome, SponsorshipReserveOutcome::Reserved(_)));
    }
    sqlx::query(
        "UPDATE scheduled_sponsorship_holds
         SET expires_at = now() - interval '1 minute'
         WHERE action_id = $1",
    )
    .bind(action_id)
    .execute(&pool)
    .await
    .expect("holds should expire");
    assert_eq!(ledger(&pool, action_id, terms_version).await, (0, 200));

    let now = Utc::now();
    assert_eq!(
        repo.forfeit_expired_holds(now, 1)
            .await
            .expect("first sweep should succeed"),
        1
    );
    assert_eq!(ledger(&pool, action_id, terms_version).await, (100, 100));
    assert_eq!(
        repo.forfeit_expired_holds(now, 1)
            .await
            .expect("second sweep should succeed"),
        1
    );
    assert_eq!(ledger(&pool, action_id, terms_version).await, (200, 0));
    assert_eq!(
        repo.forfeit_expired_holds(now, 10)
            .await
            .expect("third sweep should succeed"),
        0
    );
    assert_eq!(ledger(&pool, action_id, terms_version).await, (200, 0));
    let all_forfeited: bool = sqlx::query_scalar(
        "SELECT bool_and(state = 'forfeited') FROM scheduled_sponsorship_holds
         WHERE action_id = $1",
    )
    .bind(action_id)
    .fetch_one(&pool)
    .await
    .expect("hold states should load");
    assert!(all_forfeited);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn late_usage_after_forfeit_settles_without_double_count(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 1000, "late").await;
    let invocation_id = Uuid::now_v7();
    let SponsorshipReserveOutcome::Reserved(hold) = repo
        .reserve_hold(hold_request(action_id, terms_version, invocation_id, 100))
        .await
        .expect("reserve should succeed")
    else {
        panic!("reserve should insert a hold");
    };
    sqlx::query("UPDATE scheduled_sponsorship_holds SET expires_at = now() - interval '1 minute' WHERE id = $1")
        .bind(hold.id)
        .execute(&pool)
        .await
        .expect("hold should expire");
    assert_eq!(
        repo.forfeit_expired_holds(Utc::now(), 10)
            .await
            .expect("sweep should succeed"),
        1
    );
    assert_eq!(ledger(&pool, action_id, terms_version).await, (100, 0));

    let usage_id = insert_hold_usage(&pool, USER, action_id, 0.00005, hold.id).await;
    assert_eq!(ledger(&pool, action_id, terms_version).await, (50, 0));
    let (state, settled_usage): (String, Option<Uuid>) =
        sqlx::query_as("SELECT state, usage_id FROM scheduled_sponsorship_holds WHERE id = $1")
            .bind(hold.id)
            .fetch_one(&pool)
            .await
            .expect("hold should load");
    assert_eq!(state, "settled");
    assert_eq!(settled_usage, Some(usage_id));
    assert_eq!(
        repo.forfeit_expired_holds(Utc::now(), 10)
            .await
            .expect("second sweep should succeed"),
        0
    );
    assert_eq!(ledger(&pool, action_id, terms_version).await, (50, 0));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn actual_cost_or_reprice_above_hold_pauses_schedule_with_ceiling_reached(pool: PgPool) {
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let repo = PgSponsorshipRepo::new(pool.clone(), Arc::clone(&actions));
    let (action_id, terms_version) = sponsored(&actions, &repo, 1000, "overage").await;

    let SponsorshipReserveOutcome::Reserved(hold) = repo
        .reserve_hold(hold_request(action_id, terms_version, Uuid::now_v7(), 100))
        .await
        .expect("reserve should succeed")
    else {
        panic!("reserve should insert a hold");
    };
    insert_hold_usage(&pool, USER, action_id, 0.0002, hold.id).await;
    assert_eq!(ledger(&pool, action_id, terms_version).await, (200, 0));

    let (status, reason, enabled): (String, Option<String>, bool) = sqlx::query_as(
        "SELECT c.status, c.pause_reason, a.enabled
         FROM scheduled_sponsorship_consents c
         JOIN scheduled_action a ON a.id = c.action_id
         WHERE c.action_id = $1 AND c.terms_version = $2",
    )
    .bind(action_id)
    .bind(terms_version)
    .fetch_one(&pool)
    .await
    .expect("consent state should load");
    assert_eq!(status, "paused");
    assert_eq!(reason.as_deref(), Some("ceiling_reached"));
    assert!(!enabled);

    // Reprice below the hold, then above it on a fresh consent.
    let (second_action, second_terms) = sponsored(&actions, &repo, 1000, "reprice").await;
    let SponsorshipReserveOutcome::Reserved(second_hold) = repo
        .reserve_hold(hold_request(
            second_action,
            second_terms,
            Uuid::now_v7(),
            100,
        ))
        .await
        .expect("second reserve should succeed")
    else {
        panic!("reserve should insert a hold");
    };
    let usage_id = insert_hold_usage(&pool, USER, second_action, 0.00005, second_hold.id).await;
    assert_eq!(ledger(&pool, second_action, second_terms).await, (50, 0));
    sqlx::query("UPDATE ai_usage SET total = 0.0002 WHERE id = $1")
        .bind(usage_id)
        .execute(&pool)
        .await
        .expect("usage should reprice");
    assert_eq!(ledger(&pool, second_action, second_terms).await, (200, 0));
    let (status, reason, enabled): (String, Option<String>, bool) = sqlx::query_as(
        "SELECT c.status, c.pause_reason, a.enabled
         FROM scheduled_sponsorship_consents c
         JOIN scheduled_action a ON a.id = c.action_id
         WHERE c.action_id = $1 AND c.terms_version = $2",
    )
    .bind(second_action)
    .bind(second_terms)
    .fetch_one(&pool)
    .await
    .expect("repriced consent state should load");
    assert_eq!(status, "paused");
    assert_eq!(reason.as_deref(), Some("ceiling_reached"));
    assert!(!enabled);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_refused_step_is_stored_as_paid_and_pauses_the_schedule(pool: PgPool) {
    use scheduled_action_core::sponsorship::{RepositorySponsorshipGate, ScheduledSponsorshipGate};
    insert_user(&pool, USER).await;
    let actions = Arc::new(test_repo(pool.clone()));
    let mut hidden = sample_action(user_owner(USER), "judged free");
    hidden.task = serde_json::json!({ "steps": [{
        "type": "code",
        "title": "Decide",
        "source": "export {}",
    }] });
    let id = actions
        .create_action(hidden, None)
        .await
        .expect("action should create")
        .id
        .unwrap();
    let gate =
        RepositorySponsorshipGate::new(Arc::new(PgSponsorshipRepo::new(pool.clone(), actions)));

    gate.authorize_spending(id, Some(0))
        .await
        .expect_err("no consent was given");

    let (paid_code, enabled): (serde_json::Value, bool) =
        sqlx::query_as("SELECT task -> 'paid_code', enabled FROM scheduled_action WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("action should load");
    assert_eq!(paid_code, serde_json::json!([{ "index": 0 }]));
    assert!(!enabled);
}
