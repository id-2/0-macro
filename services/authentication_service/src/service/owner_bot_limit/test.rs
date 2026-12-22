use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;

use super::super::owner_team_limits;
use super::*;

const USER: &str = "macro|bot-limit@example.com";
const TEAM: Uuid = Uuid::from_u128(7);

async fn setup(conn: &mut PgConnection) {
    let account = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, 'u', 'u', 'u')",
        account,
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, 'u', $2)"#,
        USER,
        account,
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id) VALUES ($1, 'Team', $2)",
        TEAM,
        USER,
    )
    .execute(conn)
    .await
    .unwrap();
}

async fn change(conn: &mut PgConnection, input: Value) -> Result<Change, ChangeError> {
    let (change, prepared) = owner_team_limits::prepare(conn, &input).await?;
    prepared
        .apply(conn, Uuid::from_u128(1), Uuid::from_u128(2))
        .await?;
    Ok(change)
}

fn set(target: Value, limit_micros: Value) -> Value {
    json!({ "action": "set_bot_daily_limit", "target": target, "limit_micros": limit_micros })
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_owner_sets_the_size_for_everyone_a_team_and_a_user(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    setup(&mut conn).await;
    let everyone = json!({ "scope": "platform" });
    let team = json!({ "scope": "team", "team_id": TEAM });
    let user = json!({ "scope": "user", "user_id": USER });

    change(&mut conn, set(everyone, json!(40_000_000)))
        .await
        .unwrap();
    change(&mut conn, set(team, json!(30_000_000)))
        .await
        .unwrap();
    let changed = change(&mut conn, set(user.clone(), json!(0)))
        .await
        .unwrap();
    assert!(!changed.after.to_string().contains("example.com"));
    // A team's other limits are replaced whole; this one isn't among them.
    let others = json!({ "action": "upsert_team_limits", "team_id": TEAM, "max_members": 5 });
    change(&mut conn, others).await.unwrap();

    let query = json!({ "bot_limit_user_id": USER });
    let read = owner_team_limits::read(&mut conn, query).await.unwrap();
    assert_eq!(read["teams"][0]["bot_daily_limit_micros"], 30_000_000);
    assert_eq!(
        read["bot_daily_limit"],
        json!({
            "default_micros": 50_000_000,
            "platform_micros": 40_000_000,
            "user": { "user_id": USER, "limit_micros": 0 },
        })
    );

    let removed = change(&mut conn, set(user, Value::Null)).await.unwrap();
    assert_eq!(removed.before["bot_daily_limit"]["limit_micros"], 0);
    let query = json!({ "bot_limit_user_id": USER });
    let read = owner_team_limits::read(&mut conn, query).await.unwrap();
    assert!(read["bot_daily_limit"]["user"]["limit_micros"].is_null());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_size_that_does_not_fit_or_is_for_no_one_is_refused(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    setup(&mut conn).await;
    let everyone = json!({ "scope": "platform" });
    for limit in [json!(-1), json!(MAX_LIMIT_MICROS + 1), json!(1.5)] {
        let refused = change(&mut conn, set(everyone.clone(), limit)).await;
        assert!(matches!(refused, Err(ChangeError::Invalid)));
    }
    for target in [
        json!({ "scope": "team", "team_id": Uuid::from_u128(8) }),
        json!({ "scope": "user", "user_id": "macro|nobody@example.com" }),
    ] {
        let refused = change(&mut conn, set(target, json!(1))).await;
        assert!(matches!(refused, Err(ChangeError::Missing)));
    }
}
