use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::bot_limit::LimitSource;
use crate::pg_bot_limits::test::{limits, noon, set_size, user};
use crate::pg_bot_limits::{LimitScope, test::insert_user};

const OWNER: &str = "macro|owner@example.com";
const ADMIN: &str = "macro|admin@example.com";
const MEMBER: &str = "macro|member@example.com";
const STRANGER: &str = "macro|stranger@example.com";
const TEAM: Uuid = Uuid::from_u128(4);
const DOLLAR: i64 = 1_000_000;

async fn team(pool: &PgPool) {
    for id in [OWNER, ADMIN, MEMBER, STRANGER] {
        insert_user(pool, id).await;
    }
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id) VALUES ($1, 'Team', $2)",
        TEAM,
        OWNER,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO team_user (user_id, team_id, team_role)
           VALUES ($2, $1, 'owner'), ($3, $1, 'admin'), ($4, $1, 'member')"#,
        TEAM,
        OWNER,
        ADMIN,
        MEMBER,
    )
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn admins_set_their_team_and_each_member_within_what_rox_allows(pool: PgPool) {
    team(&pool).await;
    let read = async |id: &str| {
        let limit = limits(&pool).day(&user(id), noon()).await.unwrap().limit;
        (limit.micros / DOLLAR, limit.source)
    };
    let set = |who: &'static str, member: Option<&'static str>, dollars: Option<i64>| {
        let (pool, dollars) = (pool.clone(), dollars.map(|dollars| dollars * DOLLAR));
        async move { set_team_limit(&pool, &user(who), member, dollars).await }
    };

    set(ADMIN, None, Some(20)).await.unwrap();
    let after = set(OWNER, Some(MEMBER), Some(5)).await.unwrap();
    assert_eq!(after.limit_micros, Some(20 * DOLLAR));
    assert_eq!(after.allowed_micros, 50 * DOLLAR);
    let theirs: Vec<_> = after
        .members
        .iter()
        .map(|member| (member.user_id.as_str(), member.limit_micros))
        .collect();
    assert_eq!(
        theirs,
        [(ADMIN, None), (MEMBER, Some(5 * DOLLAR)), (OWNER, None)]
    );
    assert_eq!(read(ADMIN).await, (20, LimitSource::Team));
    assert_eq!(read(MEMBER).await, (5, LimitSource::Team));
    assert_eq!(read(STRANGER).await, (50, LimitSource::Default));

    // Rox's own sizes stay above theirs, whichever was set last.
    set_size(&pool, LimitScope::User(user(MEMBER)), Some(3 * DOLLAR)).await;
    assert_eq!(read(MEMBER).await, (3, LimitSource::User));
    let refused = set(ADMIN, Some(MEMBER), Some(4)).await;
    assert!(matches!(
        refused,
        Err(TeamLimitError::OutOfRange { allowed_micros }) if allowed_micros == 3 * DOLLAR
    ));
    assert!(matches!(
        set(ADMIN, None, Some(51)).await,
        Err(TeamLimitError::OutOfRange { .. })
    ));
    set_size(&pool, LimitScope::Team(TEAM), Some(80 * DOLLAR)).await;
    set(ADMIN, None, Some(80)).await.unwrap();
    assert_eq!(read(ADMIN).await, (80, LimitSource::Team));

    set(ADMIN, None, None).await.unwrap();
    assert_eq!(read(OWNER).await, (80, LimitSource::Team));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_admins_see_and_set_only_their_teams_people(pool: PgPool) {
    team(&pool).await;
    for who in [MEMBER, STRANGER] {
        let who = user(who);
        assert!(matches!(
            team_limits(&pool, &who).await,
            Err(TeamLimitError::NotAdmin)
        ));
        assert!(matches!(
            set_team_limit(&pool, &who, None, Some(0)).await,
            Err(TeamLimitError::NotAdmin)
        ));
    }
    assert!(matches!(
        set_team_limit(&pool, &user(ADMIN), Some(STRANGER), Some(0)).await,
        Err(TeamLimitError::NotMember)
    ));

    // A size a team set is gone with their membership.
    set_team_limit(&pool, &user(ADMIN), Some(MEMBER), Some(0))
        .await
        .unwrap();
    sqlx::query!("DELETE FROM team_user WHERE user_id = $1", MEMBER)
        .execute(&pool)
        .await
        .unwrap();
    let left = limits(&pool).day(&user(MEMBER), noon()).await.unwrap();
    assert_eq!(left.limit.source, LimitSource::Default);
}
