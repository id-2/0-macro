use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};

use super::*;

const TEAM: Uuid = Uuid::from_u128(7);

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("team_people"))
)]
async fn lists_the_teams_people_without_agents_or_closed_accounts(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let mut people = PgTeamSeenRepo::new(pool)
        .team_people(TEAM)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    people.sort_by_key(|person| person.user_id.to_string());

    let found: Vec<_> = people
        .iter()
        .map(|person| {
            (
                person.user_id.to_string(),
                person.seen_at.map(|at| at.to_rfc3339()),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("macro|never@example.com".to_string(), None),
            (
                "macro|seen@example.com".to_string(),
                Some("2026-12-01T10:00:00+00:00".to_string())
            ),
        ]
    );
    Ok(())
}
