use std::sync::Arc;

use ai_usage_core::FallbackTokenRates;
use ai_usage_outbound::PgBotSpend;
use chrono::TimeZone;
use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::bot_limit::{BotLimits, LimitSource};

const USER: &str = "macro|owner@example.com";
const STRANGER: &str = "macro|stranger@example.com";
const BOT: Uuid = Uuid::from_u128(1);
const DELETED: Uuid = Uuid::from_u128(2);
const TEAM_AGENT: Uuid = Uuid::from_u128(3);
const TEAM: Uuid = Uuid::from_u128(4);
const DOLLAR: i64 = 1_000_000;

pub(crate) fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(id.to_owned()).unwrap()
}

pub(crate) fn noon() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap()
}

pub(crate) fn limits(pool: &PgPool) -> BotLimits {
    let rates = FallbackTokenRates {
        input: 5.0,
        output: 25.0,
        cache_read: 0.5,
        cache_write: 6.25,
    };
    let spend = PgBotSpend::new(pool.clone(), rates);
    BotLimits::new(Arc::new(PgBotLimits::new(pool.clone(), spend)))
}

pub(crate) async fn insert_user(pool: &PgPool, id: &str) {
    let email = id.trim_start_matches("macro|");
    let account = rox_uuid::generate_uuid_v7();
    sqlx::query!(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)",
        account,
        email,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
        id,
        email,
        account,
    )
    .execute(pool)
    .await
    .unwrap();
}

/// `USER` with a personal bot and a deleted one, in a team that has an agent.
async fn setup(pool: &PgPool) {
    insert_user(pool, USER).await;
    insert_user(pool, STRANGER).await;
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id) VALUES ($1, 'Team', $2)",
        TEAM,
        USER,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'owner')",
        USER,
        TEAM,
    )
    .execute(pool)
    .await
    .unwrap();
    for (id, deleted) in [(BOT, false), (DELETED, true)] {
        sqlx::query!(
            r#"INSERT INTO bots
                   (id, kind, name, handle, has_agent, owner_user_id, personal, deleted_at)
               VALUES ($1, 'owned', 'Bot', $1::uuid::text, true, $2, true,
                       CASE WHEN $3 THEN now() END)"#,
            id,
            USER,
            deleted,
        )
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query!(
        r#"INSERT INTO bots (id, kind, name, handle, has_agent, team_id)
           VALUES ($1, 'owned', 'Agent', 'agent', true, $2)"#,
        TEAM_AGENT,
        TEAM,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn spend(pool: &PgPool, bot: Uuid, feature: &str, at: DateTime<Utc>, dollars: f32) {
    sqlx::query!(
        r#"INSERT INTO ai_usage
               (id, feature, user_id, model, input_tokens, output_tokens, total, created_at, bot_id)
           VALUES ($1, $2, $3, 'model', 1, 1, $4, $5, $6)"#,
        rox_uuid::generate_uuid_v7(),
        feature,
        USER,
        dollars,
        at,
        bot,
    )
    .execute(pool)
    .await
    .unwrap();
}

pub(crate) async fn set_size(pool: &PgPool, scope: LimitScope, micros: Option<i64>) {
    let mut conn = pool.acquire().await.unwrap();
    store_size(&mut conn, &scope, micros, Uuid::from_u128(5))
        .await
        .unwrap();
    assert_eq!(lock_size(&mut conn, &scope).await.unwrap(), micros);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_day_counts_all_bots_background_work_since_midnight_utc(pool: PgPool) {
    setup(&pool).await;
    let midnight = Utc.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap();
    let yesterday = midnight - chrono::Duration::milliseconds(1);
    spend(&pool, BOT, "bot_background", yesterday, 9.0).await;
    spend(&pool, BOT, "bot_background", midnight, 1.5).await;
    spend(&pool, BOT, "agent_session", noon(), 7.0).await;
    // Deleting a bot doesn't give its spend back.
    spend(&pool, DELETED, "bot_background", noon(), 2.0).await;

    let day = limits(&pool).day(&user(USER), noon()).await.unwrap();

    assert_eq!(day.spent_micros, 3_500_000);
    let bots: Vec<_> = day
        .bots
        .iter()
        .map(|b| (b.bot_id, b.spent_micros))
        .collect();
    assert_eq!(bots, [(BOT, 1_500_000)]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_size_is_read_for_the_user_then_the_team_then_the_platform(pool: PgPool) {
    setup(&pool).await;
    let limits = limits(&pool);
    let read = async |id: &str| limits.day(&user(id), noon()).await.unwrap().limit;

    assert_eq!(read(USER).await.source, LimitSource::Default);
    set_size(&pool, LimitScope::Platform, Some(30 * DOLLAR)).await;
    assert_eq!(read(USER).await.source, LimitSource::Platform);
    set_size(&pool, LimitScope::Team(TEAM), Some(20 * DOLLAR)).await;
    assert_eq!(read(USER).await.source, LimitSource::Team);
    set_size(&pool, LimitScope::User(user(USER)), Some(15 * DOLLAR)).await;
    set_size(&pool, LimitScope::User(user(USER)), Some(10 * DOLLAR)).await;
    let own = read(USER).await;
    assert_eq!((own.micros, own.source), (10 * DOLLAR, LimitSource::User));

    // Not in the team, and not that user.
    let other = read(STRANGER).await;
    assert_eq!(
        (other.micros, other.source),
        (30 * DOLLAR, LimitSource::Platform)
    );

    set_size(&pool, LimitScope::User(user(USER)), None).await;
    assert_eq!(read(USER).await.source, LimitSource::Team);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_bots_owner_sets_its_caps(pool: PgPool) {
    setup(&pool).await;
    let limits = limits(&pool);
    let both = BotCapsChange {
        daily_cap_micros: Some(Some(8 * DOLLAR)),
        run_cap_micros: Some(Some(2 * DOLLAR)),
    };
    for (who, bot) in [
        (STRANGER, BOT),
        (USER, DELETED),
        (USER, TEAM_AGENT),
        (USER, Uuid::from_u128(99)),
    ] {
        let refused = limits.set_caps(&user(who), bot, both).await;
        assert!(
            matches!(refused, Err(BotLimitError::UnknownBot)),
            "{who} {bot}"
        );
    }

    limits.set_caps(&user(USER), BOT, both).await.unwrap();
    // One is removed; the other wasn't named, so it stays.
    let uncapped = BotCapsChange {
        daily_cap_micros: Some(None),
        run_cap_micros: None,
    };
    limits.set_caps(&user(USER), BOT, uncapped).await.unwrap();

    let day = limits.day(&user(USER), noon()).await.unwrap();
    let caps = day.bot(BOT).unwrap().caps;
    assert_eq!(caps.daily_micros, None);
    assert_eq!(caps.run_micros, Some(2 * DOLLAR));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_message_is_claimed_once_a_day(pool: PgPool) {
    setup(&pool).await;
    let limits = limits(&pool);
    let today = noon().date_naive();
    let claim = async |day, notice| {
        limits
            .store()
            .claim_notice(&user(USER), day, notice)
            .await
            .unwrap()
    };

    assert!(claim(today, LimitNotice::Warning).await);
    assert!(!claim(today, LimitNotice::Warning).await);
    assert!(claim(today, LimitNotice::Spent).await);
    limits
        .store()
        .release_notice(&user(USER), today, LimitNotice::Spent)
        .await
        .unwrap();
    assert!(claim(today, LimitNotice::Spent).await);

    let tomorrow = today.succ_opt().unwrap();
    assert!(claim(tomorrow, LimitNotice::Warning).await);
}
