use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};
use team_usage_core::report::{DayConsumption, TeamConsumption};

use super::*;

const TEAM: Uuid = Uuid::from_u128(7);
const NANO: u64 = 1_000_000_000;

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).expect("a real day")
}

fn december() -> ReportPeriod {
    ReportPeriod::new(day(1), day(31), at(28, 9)).expect("a period")
}

fn at(day: u32, hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap()
}

fn on(date: u32, used: Consumption) -> DayConsumption {
    DayConsumption {
        day: day(date),
        used,
    }
}

async fn report(pool: Pool<Postgres>, period: ReportPeriod) -> anyhow::Result<TeamConsumption> {
    let rows = PgTeamUsageRepo::new(pool).consumption(TEAM, period).await?;
    Ok(TeamConsumption::new(period, at(28, 9), rows))
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../fixtures", scripts("team_consumption"))
)]
async fn counts_each_call_once_while_its_caller_was_on_the_team(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let report = report(pool, december()).await?;

    let november = |day| Some(Utc.with_ymd_and_hms(2026, 11, day, 0, 0, 0).unwrap());
    assert_eq!(report.recorded_since, november(1));
    let members: Vec<_> = report
        .members
        .iter()
        .map(|it| {
            (
                it.user_id.as_ref(),
                it.seat,
                it.counted_since,
                it.used.total.calls,
                it.used.total.cost_nano_usd,
            )
        })
        .collect();
    assert_eq!(
        members,
        [
            (
                "macro|gone@example.com",
                MemberSeat::Former,
                november(20),
                1,
                NANO
            ),
            (
                "macro|owner@example.com",
                MemberSeat::Current,
                november(1),
                6,
                938_500_000
            ),
            (
                "macro|late@example.com",
                MemberSeat::Current,
                Some(at(10, 8)),
                1,
                125_000_000
            ),
            (
                "macro|unlinked@example.com",
                MemberSeat::Current,
                None,
                0,
                0
            ),
        ]
    );

    let owner = &report.members[1];
    assert_eq!(
        owner.disk,
        Some(MemberDisk {
            used_bytes: 25,
            quota_bytes: 1000,
            complete: true,
        })
    );
    assert_eq!(
        owner.used.days,
        [
            on(
                1,
                Consumption {
                    calls: 1,
                    input_tokens: 10,
                    output_tokens: 1,
                    cached_tokens: 1100,
                    cost_nano_usd: 250_000_000,
                    ..Consumption::default()
                }
            ),
            on(
                5,
                Consumption {
                    calls: 4,
                    input_tokens: 120,
                    output_tokens: 12,
                    audio_ms: 1500,
                    cost_nano_usd: 188_500_000,
                    browser_cost_nano_usd: 125_000_000,
                    unpriced_calls: 1,
                    own_key_calls: 1,
                    ..Consumption::default()
                }
            ),
            on(
                31,
                Consumption {
                    calls: 1,
                    input_tokens: 20,
                    output_tokens: 2,
                    cost_nano_usd: 500_000_000,
                    ..Consumption::default()
                }
            ),
        ]
    );
    let resources: Vec<_> = owner
        .used
        .resources
        .iter()
        .map(|it| (it.resource.model.as_str(), it.used.calls))
        .collect();
    assert_eq!(
        resources,
        [
            ("dear", 2),
            (BROWSER_TIME, 0),
            ("whisper-1", 1),
            ("cheap", 1),
            ("dear", 1),
            ("nameless", 1),
        ]
    );
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../fixtures", scripts("team_consumption"))
)]
async fn days_resources_and_members_have_the_same_sum(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let report = report(pool, december()).await?;

    let sum = |parts: Vec<Consumption>| {
        parts
            .into_iter()
            .fold(Consumption::default(), |mut total, part| {
                total += part;
                total
            })
    };
    let team = report.team;
    assert_eq!(team.total.calls, 8);
    assert_eq!(
        sum(team.resources.iter().map(|it| it.used).collect()),
        team.total
    );
    assert_eq!(
        sum(report.members.iter().map(|it| it.used.total).collect()),
        team.total
    );
    for member in report.members {
        assert_eq!(
            sum(member.used.resources.iter().map(|it| it.used).collect()),
            member.used.total
        );
    }
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../fixtures", scripts("team_consumption"))
)]
async fn a_period_lists_only_who_was_on_the_team_in_it(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let ids = |report: &TeamConsumption| {
        let mut ids: Vec<_> = report
            .members
            .iter()
            .map(|it| it.user_id.as_ref().to_owned())
            .collect();
        ids.sort();
        ids
    };
    let first = ReportPeriod::new(day(2), day(2), at(28, 9))?;
    let first = report(pool.clone(), first).await?;
    assert_eq!(
        ids(&first),
        [
            "macro|gone@example.com",
            "macro|owner@example.com",
            "macro|unlinked@example.com"
        ]
    );
    assert_eq!(first.team, Default::default());

    let last = ReportPeriod::new(day(16), day(28), at(28, 9))?;
    let last = report(pool, last).await?;
    assert_eq!(
        ids(&last),
        [
            "macro|late@example.com",
            "macro|owner@example.com",
            "macro|unlinked@example.com"
        ]
    );
    Ok(())
}

/// stats.rox.one gets its figures from the same `ai_usage` rows, per person,
/// without teams: this is the query of its sync, for one person's calls.
#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../../fixtures", scripts("team_consumption"))
)]
async fn agrees_with_the_public_statistics(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let period = december();
    let public = sqlx::query!(
        r#"
        SELECT COUNT(*) as "calls!",
               SUM(a.input_tokens)::bigint as "input_tokens!",
               SUM(a.output_tokens)::bigint as "output_tokens!",
               COUNT(*) FILTER (WHERE a.agent_api_key_id IS NOT NULL) as "own_key_calls!",
               SUM(COALESCE(a.total, 0)::float8) FILTER (WHERE a.agent_api_key_id IS NULL)
                   as "cost_usd!"
        FROM ai_usage a
        JOIN "User" u ON u.id = a.user_id
        WHERE a.user_id = 'macro|owner@example.com' AND a.created_at >= $1 AND a.created_at < $2
        "#,
        period.start(),
        period.end(),
    )
    .fetch_one(&pool)
    .await?;

    let report = report(pool, period).await?;
    let used = report
        .members
        .iter()
        .find(|it| it.user_id.as_ref() == "macro|owner@example.com")
        .map(|it| it.used.total)
        .expect("the owner");

    // Browser time is one more row there, not a call to a model.
    assert_eq!(count(public.calls)?, used.calls + 1);
    assert_eq!(count(public.input_tokens)?, used.input_tokens);
    assert_eq!(count(public.output_tokens)?, used.output_tokens);
    assert_eq!(count(public.own_key_calls)?, used.own_key_calls);
    let cost_usd = used.cost_nano_usd as f64 / NANO as f64;
    assert!((public.cost_usd - cost_usd).abs() < 1e-8);
    Ok(())
}
