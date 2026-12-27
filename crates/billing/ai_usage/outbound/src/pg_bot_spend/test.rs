use super::*;
use crate::PgUsageRepo;
use ai_usage_core::{
    AiFeature, CompletionUsage, RoutineUsage, Usage, UsageAmount, UsageApiParams, UsageRepo,
};
use chrono::TimeZone;
use rox_db_migrator::ROX_DB_MIGRATIONS;

const BOT: Uuid = Uuid::from_u128(1);
const OTHER_BOT: Uuid = Uuid::from_u128(2);
const MORNING: Uuid = Uuid::from_u128(10);
const CHILD: Uuid = Uuid::from_u128(11);
const EVENING: Uuid = Uuid::from_u128(12);

const RATES: FallbackTokenRates = FallbackTokenRates {
    input: 5.0,
    output: 25.0,
    cache_read: 0.5,
    cache_write: 6.25,
};

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from("macro|owner@example.com".to_owned()).unwrap()
}

fn at(day: u32, hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap()
}

fn run(routine_id: Uuid, root_id: Uuid, run: u128) -> Option<RoutineUsage> {
    Some(RoutineUsage {
        routine_id,
        root_id,
        run_id: Some(Uuid::from_u128(run)),
        step: None,
    })
}

/// Record a call of a million input tokens that cost `total`; one without a
/// price costs $5 at the fallback rate. A call of a run is background work.
async fn spend(
    pool: &PgPool,
    user: RoxUserIdStr<'static>,
    bot_id: Uuid,
    routine: Option<RoutineUsage>,
    created_at: DateTime<Utc>,
    total: Option<f32>,
) {
    let feature = if routine.is_some() {
        AiFeature::BotBackground
    } else {
        AiFeature::AgentSession
    };
    // Names the row, whose time and price the repository can't set.
    let model = rox_uuid::generate_uuid_v7().to_string();
    PgUsageRepo::new(pool.clone())
        .insert_usage(
            &CompletionUsage {
                feature,
                user,
                entity: None,
                agent_api_key_id: None,
                agent_session_id: None,
                agent_user_id: None,
                bot_id: Some(bot_id),
                routine,
                sponsorship_hold_id: None,
                cost: Usage {
                    amount: UsageAmount::Tokens {
                        input: 1_000_000,
                        output: 0,
                        cache_read: 0,
                        cache_write: 0,
                    },
                    model: model.clone(),
                    price: None,
                    created_at,
                },
            },
            false,
        )
        .await
        .unwrap();
    sqlx::query!(
        "UPDATE ai_usage SET created_at = $2, total = $3 WHERE model = $1",
        model,
        created_at,
        total,
    )
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn bot_spend_sums_by_owner_day_and_automation(pool: PgPool) {
    let stranger = RoxUserIdStr::try_from("macro|stranger@example.com".to_owned()).unwrap();
    let morning = |id| run(MORNING, MORNING, id);
    let evening = |id| run(EVENING, EVENING, id);
    for (user, bot, routine, when, total) in [
        (owner(), BOT, morning(100), at(20, 23), Some(7.0)),
        (owner(), BOT, morning(101), at(21, 0), Some(1.0)),
        (owner(), BOT, morning(101), at(21, 1), Some(0.5)),
        (
            owner(),
            BOT,
            run(CHILD, MORNING, 102),
            at(21, 2),
            Some(0.25),
        ),
        (owner(), BOT, evening(103), at(21, 3), None),
        (owner(), BOT, None, at(21, 4), Some(3.0)),
        (owner(), OTHER_BOT, evening(104), at(21, 5), Some(2.0)),
        (stranger, BOT, morning(105), at(21, 6), Some(9.0)),
    ] {
        spend(&pool, user, bot, routine, when, total).await;
    }
    let reader = PgBotSpend::new(pool.clone(), RATES);

    // Both bots' background work of the day, without the conversation.
    let limit = reader.background_spend(&owner(), at(21, 0)).await.unwrap();
    assert_eq!(limit.cost_micros, 8_750_000);
    assert_eq!(limit.calls, 5);
    assert_eq!(limit.input_tokens, 5_000_000);

    // The same work by bot and by run, at the same prices.
    let mut by_bot: Vec<_> = reader
        .background_by_bot(&owner(), at(21, 0))
        .await
        .unwrap()
        .into_iter()
        .map(|bot| (bot.bot_id, bot.cost_micros))
        .collect();
    by_bot.sort_unstable();
    assert_eq!(
        by_bot,
        [(Some(BOT), 6_750_000), (Some(OTHER_BOT), 2_000_000)]
    );
    let mut by_run: Vec<_> = reader
        .run_costs(&[101, 103, 999].map(Uuid::from_u128))
        .await
        .unwrap()
        .into_iter()
        .map(|run| (run.run_id.as_u128(), run.cost_micros))
        .collect();
    by_run.sort_unstable();
    assert_eq!(by_run, [(101, 1_500_000), (103, 5_000_000)]);

    let window = SpendWindow {
        from: at(20, 0),
        until: at(22, 0),
    };
    let days: Vec<_> = reader
        .daily_spend(&owner(), BOT, window)
        .await
        .unwrap()
        .into_iter()
        .map(|day| {
            (
                day.day.to_string(),
                day.background.cost_micros,
                day.conversation.cost_micros,
            )
        })
        .collect();
    assert_eq!(
        days,
        vec![
            ("2026-12-20".to_owned(), 7_000_000, 0),
            ("2026-12-21".to_owned(), 6_750_000, 3_000_000),
        ]
    );

    let today = SpendWindow {
        from: at(21, 0),
        until: at(22, 0),
    };
    let automations: Vec<_> = reader
        .automation_spend(&owner(), BOT, today)
        .await
        .unwrap()
        .into_iter()
        .map(|automation| {
            (
                automation.automation_id,
                automation.runs,
                automation.spend.cost_micros,
            )
        })
        .collect();
    // Together the day's background spend.
    assert_eq!(
        automations,
        vec![(EVENING, 1, 5_000_000), (MORNING, 2, 1_750_000)]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_deleted_bots_spend_stays_in_its_owners_totals(pool: PgPool) {
    sqlx::query!(
        r#"INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
           VALUES ($1, 'owned', 'Agent', 'agent', true, 'macro|owner@example.com')"#,
        BOT,
    )
    .execute(&pool)
    .await
    .unwrap();
    let background = run(MORNING, MORNING, 100);
    spend(&pool, owner(), BOT, background, at(21, 1), Some(1.0)).await;
    spend(&pool, owner(), BOT, None, at(21, 2), Some(2.0)).await;

    sqlx::query!("DELETE FROM bots WHERE id = $1", BOT)
        .execute(&pool)
        .await
        .unwrap();

    let rows = PgUsageRepo::new(pool.clone())
        .query_usage(&UsageApiParams {
            include_users: vec![owner()],
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(
        rows.iter().map(|row| row.bot_id).collect::<Vec<_>>(),
        vec![Some(BOT), Some(BOT)]
    );
    let limit = PgBotSpend::new(pool, RATES)
        .background_spend(&owner(), at(21, 0))
        .await
        .unwrap();
    assert_eq!(limit.cost_micros, 1_000_000);
}
