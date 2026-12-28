use chrono::TimeZone;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::{Pool, Postgres};

use super::*;

const TEAM: Uuid = Uuid::from_u128(7);

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("team_usage"))
)]
async fn adds_up_each_persons_usage_on_the_team(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = PgTeamUsageRepo::new(pool);
    let since = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
    let lead = MemberUsage {
        user_id: RoxUserIdStr::parse_from_str("macro|lead@example.com")
            .unwrap()
            .into_owned(),
        counted_since: Some(since),
        input_tokens: 60,
        output_tokens: 6,
        cached_tokens: 1100,
        agent_sessions: 2,
        routine_runs: 1,
        disk: Some(MemberDisk {
            used_bytes: 25,
            quota_bytes: 1000,
            complete: false,
        }),
        connected_models: vec![ConnectedModel::Claude, ConnectedModel::Codex],
    };
    let member = MemberUsage {
        user_id: RoxUserIdStr::parse_from_str("macro|member@example.com")
            .unwrap()
            .into_owned(),
        counted_since: None,
        input_tokens: 0,
        output_tokens: 0,
        cached_tokens: 0,
        agent_sessions: 0,
        routine_runs: 0,
        disk: None,
        connected_models: vec![ConnectedModel::Cursor],
    };

    let team = repo.usage(TEAM, &UsageScope::Team, since).await?;
    assert_eq!(team, [lead, member.clone()]);

    let person = |id: &str| -> anyhow::Result<UsageScope> {
        Ok(UsageScope::Member(
            RoxUserIdStr::parse_from_str(id)?.into_owned(),
        ))
    };
    let own = person("macro|member@example.com")?;
    assert_eq!(repo.usage(TEAM, &own, since).await?, [member]);

    let outsider = person("macro|other@example.com")?;
    assert_eq!(repo.usage(TEAM, &outsider, since).await?, []);
    Ok(())
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("team_consumption"))
)]
async fn leaves_out_what_was_used_before_joining(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let since = Utc.with_ymd_and_hms(2026, 12, 9, 0, 0, 0).unwrap();
    let joined = Utc.with_ymd_and_hms(2026, 12, 10, 8, 0, 0).unwrap();

    let team = PgTeamUsageRepo::new(pool)
        .usage(TEAM, &UsageScope::Team, since)
        .await?;

    let late = team
        .iter()
        .find(|it| it.user_id.as_ref() == "macro|late@example.com")
        .expect("on the team");
    assert_eq!((late.counted_since, late.input_tokens), (Some(joined), 7));
    Ok(())
}
