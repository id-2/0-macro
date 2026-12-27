use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::extensions_journal::test::{SESSION, insert_log, insert_session, message, prompt};

async fn turns_in_log(pool: &PgPool, session_id: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT content #>> '{params,prompt,0,text}' FROM agent_session_log
         WHERE agent_session_id = $1 AND direction = 'to_runtime'
         ORDER BY created_at, id",
    )
    .bind(session_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_fork_copies_the_log_up_to_a_turn(pool: PgPool) {
    insert_session(&pool).await;
    insert_log(
        &pool,
        vec![
            prompt(json!(1), "first"),
            message("one"),
            prompt(json!(2), "second"),
            message("two"),
        ],
    )
    .await;
    let fork = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, for_warming)
         SELECT $1, owner_id, bot_id, model, harness, workspace, false
         FROM agent_session WHERE id = $2",
    )
    .bind(fork)
    .bind(SESSION)
    .execute(&pool)
    .await
    .unwrap();

    let whole = ForkLog::read(&pool, SESSION, None).await.unwrap();
    assert_eq!((whole.turns, whole.ids.len()), (2, 4));

    let log = ForkLog::read(&pool, SESSION, Some(1)).await.unwrap();
    assert_eq!((log.turns, log.ids.len()), (1, 2));
    let mut connection = pool.acquire().await.unwrap();
    log.insert(&mut connection, fork).await.unwrap();
    assert_eq!(turns_in_log(&pool, fork).await, ["first"]);
    assert_eq!(turns_in_log(&pool, SESSION).await, ["first", "second"]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_session_too_long_to_copy_is_refused(pool: PgPool) {
    insert_session(&pool).await;
    let mut rows = vec![prompt(json!(1), "first"), message("one")];
    rows.push(prompt(json!(2), "second"));
    rows.extend((0..MAX_FORK_LOG_ROWS).map(|_| message("part")));
    insert_log(&pool, rows).await;

    let refused = ForkLog::read(&pool, SESSION, None).await.err().unwrap();
    assert_eq!(refused.code, "quota_exceeded");
    // Its first turn is short enough.
    let log = ForkLog::read(&pool, SESSION, Some(1)).await.unwrap();
    assert_eq!(log.ids.len(), 2);
}
