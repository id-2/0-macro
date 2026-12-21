use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::generate_uuid_v7;
use serde_json::json;

use super::*;
use crate::pg_scheduled_action_repo::test::{
    USER_A, insert_user, sample_action, test_repo, user_owner,
};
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
    let parent = repo
        .create_action(sample_action(user_owner(USER_A), "parent"), None)
        .await
        .unwrap()
        .id
        .unwrap();
    let child_action = ScheduledAction {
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
    let bot = generate_uuid_v7();
    sqlx::query!(
        r#"INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
           VALUES ($1, 'owned', 'Agent', 'usage-agent', true, $2)"#,
        bot,
        USER_A,
    )
    .execute(&pool)
    .await
    .unwrap();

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
        })
    );
    for talking in [chat, ended, cut_off] {
        assert_eq!(
            sessions.find(talking).await.unwrap(),
            Some(BotSession {
                bot_id: bot,
                running: None,
            })
        );
    }
    // No user owns Rox's own agent.
    assert_eq!(sessions.find(rox).await.unwrap(), None);
    assert_eq!(sessions.find(generate_uuid_v7()).await.unwrap(), None);
}
