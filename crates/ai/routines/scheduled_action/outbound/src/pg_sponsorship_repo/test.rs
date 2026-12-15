use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::PgPool;

use scheduled_action_core::ports::ScheduledActionRepo;
use scheduled_action_core::sponsorship::{
    NewSponsorshipConsent, SponsorshipPauseReason, SponsorshipStatus, SponsorshipTerm,
    SponsorshipTriggerSummary,
};

use super::*;
use crate::pg_payer_resolver::PgPayerResolver;
use crate::pg_scheduled_action_repo::test::{
    insert_user, sample_action, test_repo, user_owner,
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
    sqlx::query(
        "INSERT INTO account_user_links (account_id, user_profile_id) VALUES ($1, $2)",
    )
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
    sqlx::query(
        "INSERT INTO account_user_links (account_id, user_profile_id) VALUES ($1, $2)",
    )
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
async fn confirmation_supersedes_prior_confirmed_consent_and_pause_disables_schedule(
    pool: PgPool,
) {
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

    repo.pause_paid_runs(action_id, SponsorshipPauseReason::CeilingReached)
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
