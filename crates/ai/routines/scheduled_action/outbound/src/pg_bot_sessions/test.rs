use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::generate_uuid_v7;
use serde_json::json;

use super::*;
use crate::pg_bot_routines::test::{bots_routine, insert_agent};
use crate::pg_scheduled_action_repo::test::{
    USER_A, insert_user, sample_action, test_repo, user_owner,
};
use scheduled_action_core::block_reasons::BotRoutine;
use scheduled_action_core::models::{ActionExecutionRecord, ScheduledAction, SubRoutine};
use scheduled_action_core::ports::ScheduledActionRepo;

/// A session of `bot` opened `age` ago, by a run of `routine` when given.
async fn session(pool: &PgPool, bot: Uuid, routine: Option<Uuid>, age: Duration) -> Uuid {
    let id = generate_uuid_v7();
    let source = routine.map(|_| generate_uuid_v7());
    if let Some(source) = source {
        sqlx::query!(
            r#"INSERT INTO agent_session_source (id, kind, routine_id, routine_firing)
               VALUES ($1, 'routine', $2, 'scheduled')"#,
            source,
            routine,
        )
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query!(
        r#"INSERT INTO agent_session
               (id, owner_id, bot_id, model, harness, workspace, for_warming, source_id, created_at)
           VALUES ($1, $2, $3, 'test-model', 'in-memory', '', false, $4, $5)"#,
        id,
        USER_A,
        bot,
        source,
        Utc::now() - age,
    )
    .execute(pool)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bots_session_is_its_routines_run_only_while_the_run_lasts(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let repo = test_repo(pool.clone());
    let bot = insert_agent(&pool, USER_A, "usage-agent", "in-memory").await;
    let parent = bots_routine(&pool, USER_A, bot, &[]).await.id.unwrap();
    let child_action = ScheduledAction {
        bot: Some(BotRoutine::new(bot)),
        sub_routine: Some(SubRoutine {
            parent_id: parent,
            created_by_run_id: generate_uuid_v7(),
            key: None,
            paused_by_parent: false,
        }),
        ..sample_action(user_owner(USER_A), "child")
    };
    let child = repo
        .create_action(child_action, None)
        .await
        .unwrap()
        .id
        .unwrap();
    let bot = bot.as_uuid();

    let minutes = Duration::minutes;
    let running = session(&pool, bot, Some(child), minutes(1)).await;
    let chat = session(&pool, bot, None, minutes(1)).await;
    let ended = session(&pool, bot, Some(parent), minutes(10)).await;
    let cut_off = session(&pool, bot, Some(parent), minutes(60)).await;
    let rox_agent = bot_id::ROX_NEW_BOT_ID.as_uuid();
    let rox = session(&pool, rox_agent, Some(parent), minutes(1)).await;
    let end_time = Utc::now() - minutes(2);
    repo.create_execution_record(ActionExecutionRecord {
        id: Some(ended),
        action_id: parent,
        resource_id: None,
        start_time: end_time - minutes(8),
        end_time,
        is_success: true,
        result: json!({}),
        created_at: end_time,
    })
    .await
    .unwrap();

    let sessions = PgBotSessions::new(pool);
    assert_eq!(
        sessions.find(running).await.unwrap(),
        Some(BotSession {
            bot_id: bot,
            running: Some(RoutineUsage {
                routine_id: child,
                root_id: parent,
                run_id: Some(running),
                step: None,
            }),
            held_to_limit: true,
        })
    );
    for talking in [chat, ended, cut_off] {
        assert_eq!(
            sessions.find(talking).await.unwrap(),
            Some(BotSession {
                bot_id: bot,
                running: None,
                held_to_limit: false,
            })
        );
    }
    // No user owns Rox's own agent.
    assert_eq!(sessions.find(rox).await.unwrap(), None);
    assert_eq!(sessions.find(generate_uuid_v7()).await.unwrap(), None);
}

/// Only a run the daily limit admits is background work: any other would be
/// spent from no limit at all.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_of_a_routine_that_isnt_the_bots_own_is_no_background_work(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let repo = test_repo(pool.clone());
    let personal = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let external = insert_agent(&pool, USER_A, "coder", "cursor").await;
    let unbound = repo
        .create_action(sample_action(user_owner(USER_A), "mixed"), None)
        .await
        .unwrap()
        .id;
    let of_personal = bots_routine(&pool, USER_A, personal, &[]).await.id;
    let of_external = bots_routine(&pool, USER_A, external, &[]).await.id;
    let sessions = PgBotSessions::new(pool.clone());

    for (bot, routine, held_to_limit) in [
        (personal, of_personal, true),
        (personal, unbound, false),
        (external, of_external, false),
        (external, of_personal, false),
    ] {
        let run = session(&pool, bot.as_uuid(), routine, Duration::minutes(1)).await;
        let found = sessions.find(run).await.unwrap().unwrap();
        assert_eq!(found.running.map(|run| run.routine_id), routine);
        assert_eq!(found.held_to_limit, held_to_limit, "{bot} in {routine:?}");
    }
}
