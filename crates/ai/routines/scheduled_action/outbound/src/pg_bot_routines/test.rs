use std::sync::Arc;

use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::generate_uuid_v7;
use serde_json::{Value, json};

use super::*;
use crate::pg_event_run_repo::PgEventRunRepo;
use crate::pg_scheduled_action_repo::test::{
    USER_A, USER_B, insert_user, sample_action, test_repo, user_owner,
};
use scheduled_action_core::block_reasons::{BotRoutine, BotRoutines, RoutinePriority};
use scheduled_action_core::event_runs::{AdmissionResult, EventRunRepository};
use scheduled_action_core::event_trigger::EventReference;
use scheduled_action_core::models::{ActionPolicyError, AlreadyRunningError, ScheduledAction};
use scheduled_action_core::ports::ScheduledActionRepo;
use scheduled_action_core::run_stops::RunStops;

/// `owner`'s agent on `harness`.
pub(crate) async fn insert_agent(pool: &PgPool, owner: &str, handle: &str, harness: &str) -> BotId {
    let id = generate_uuid_v7();
    sqlx::query!(
        r#"INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
           VALUES ($1, 'owned', 'Agent', $2, true, $3)"#,
        id,
        handle,
        owner,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO agent_configs
               (bot_id, instructions, harness, default_model, channel_scope, is_coding)
           VALUES ($1, '', $2, 'claude-opus-4-5', 'all', false)"#,
        id,
        harness,
    )
    .execute(pool)
    .await
    .unwrap();
    BotId::new_from_uuid(id)
}

/// A daily routine of `bot`, blocked by `reasons`.
pub(crate) async fn bots_routine(
    pool: &PgPool,
    owner: &'static str,
    bot: BotId,
    reasons: &[BlockReason],
) -> ScheduledAction {
    let action = ScheduledAction {
        bot: Some(BotRoutine {
            block_reasons: reasons.to_vec(),
            ..BotRoutine::new(bot)
        }),
        ..sample_action(user_owner(owner), "bot's")
    };
    test_repo(pool.clone())
        .create_action(action, None)
        .await
        .unwrap()
}

fn user(id: &'static str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap()
}

async fn stored(pool: &PgPool, id: Uuid) -> ScheduledAction {
    test_repo(pool.clone())
        .get_action(&id)
        .await
        .unwrap()
        .unwrap()
}

async fn reasons(pool: &PgPool, id: Uuid) -> Vec<BlockReason> {
    stored(pool, id).await.bot.unwrap().block_reasons
}

fn service(
    pool: &PgPool,
) -> BotRoutines<impl ScheduledActionRepo + scheduled_action_core::ports::SubRoutines> {
    BotRoutines::new(
        Arc::new(test_repo(pool.clone())),
        Arc::new(PgBotRoutines::new(pool.clone())),
        RunStops::default(),
    )
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_routine_runs_only_when_its_owner_has_it_on_and_nothing_blocks_it(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let routine = bots_routine(&pool, USER_A, bot, &[]).await;
    let id = routine.id.unwrap();
    let (repo, bots) = (test_repo(pool.clone()), service(&pool));
    let scope = BlockScope::Routine(id);
    let claim = async || {
        let routine = stored(&pool, id).await;
        let token = repo
            .claim_action(&id, routine.configuration_revision, routine.next_run_at)
            .await?;
        repo.release_action(&id, token).await
    };
    let is_polled = async || {
        !repo
            .get_next_unclaimed_actions(10)
            .await
            .unwrap()
            .is_empty()
    };

    for reason in [BlockReason::DailyLimit, BlockReason::MissingConnection] {
        assert_eq!(bots.add_reason(&scope, reason).await.unwrap(), [id]);
        // Told once: the second time it is no news.
        assert!(bots.add_reason(&scope, reason).await.unwrap().is_empty());
    }
    assert!(claim().await.unwrap_err().is::<AlreadyRunningError>());
    assert!(!is_polled().await);

    bots.clear_reason(&scope, BlockReason::DailyLimit)
        .await
        .unwrap();
    assert_eq!(
        reasons(&pool, id).await,
        [BlockReason::MissingConnection],
        "one reason lifted leaves the other"
    );
    assert!(claim().await.is_err());

    // Off by its owner meanwhile: lifting the last reason doesn't switch it on.
    let off = stored(&pool, id).await;
    repo.update_action(
        ScheduledAction {
            enabled: false,
            configuration_revision: off.configuration_revision.next().unwrap(),
            ..off
        },
        None,
        None,
    )
    .await
    .unwrap();
    bots.clear_reason(&scope, BlockReason::MissingConnection)
        .await
        .unwrap();
    let cleared = stored(&pool, id).await;
    assert!(!cleared.enabled);
    assert!(!is_polled().await);
    claim().await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn what_came_due_while_a_routine_was_blocked_is_not_made_up_for(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let daily = bots_routine(&pool, USER_A, bot, &[BlockReason::BotPaused])
        .await
        .id
        .unwrap();
    let watching = bots_routine(&pool, USER_A, bot, &[]).await.id.unwrap();
    let missed = Utc::now() - Duration::hours(3);
    sqlx::query!(
        "UPDATE scheduled_action SET next_run_at = $2 WHERE id = $1",
        daily,
        missed,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"UPDATE scheduled_action
           SET trigger_type = 'events', schedule = NULL, timezone = NULL, next_run_at = NULL,
               event_filters = '[{"events":["document.updated"]}]', event_activated_at = $2
           WHERE id = $1"#,
        watching,
        Utc::now() - Duration::days(1),
    )
    .execute(&pool)
    .await
    .unwrap();
    let events = PgEventRunRepo::new(pool.clone());
    let revision = stored(&pool, watching).await.configuration_revision;
    let event = || -> EventReference {
        serde_json::from_value(json!({
            "event_id": generate_uuid_v7(), "event_name": "document.updated",
            "entity_id": generate_uuid_v7(), "message_id": null,
        }))
        .unwrap()
    };
    let while_running = event();
    assert_eq!(
        events
            .admit(watching, revision, &while_running)
            .await
            .unwrap(),
        AdmissionResult::Admitted
    );
    let bots = service(&pool);
    let scope = BlockScope::Bot {
        owner: user(USER_A),
        bot_id: bot,
    };
    bots.add_reason(&scope, BlockReason::BotPaused)
        .await
        .unwrap();
    let while_paused = event();
    assert_eq!(
        events
            .admit(watching, revision, &while_paused)
            .await
            .unwrap(),
        AdmissionResult::Ineligible
    );

    bots.clear_reason(&scope, BlockReason::BotPaused)
        .await
        .unwrap();

    assert!(stored(&pool, daily).await.next_run_at.unwrap() > Utc::now());
    let page = 10.try_into().unwrap();
    assert!(events.pending_runs(page).await.unwrap().is_empty());
    // Delivered late, it is still from before the resume.
    assert_eq!(
        events
            .admit(watching, revision, &while_paused)
            .await
            .unwrap(),
        AdmissionResult::Ineligible
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_routine_saved_while_its_bot_is_paused_waits_for_the_bot(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let mut routine = bots_routine(&pool, USER_A, bot, &[]).await;
    sqlx::query!(
        "UPDATE bots SET paused_at = now(), paused_by = 'owner' WHERE id = $1",
        bot.as_uuid(),
    )
    .execute(&pool)
    .await
    .unwrap();

    let new = bots_routine(&pool, USER_A, bot, &[]).await;
    assert_eq!(new.bot.unwrap().block_reasons, [BlockReason::BotPaused]);
    for _ in 0..2 {
        routine.configuration_revision = routine.configuration_revision.next().unwrap();
        let saved = test_repo(pool.clone())
            .update_action(routine.clone(), None, None)
            .await
            .unwrap();
        assert_eq!(saved.bot.unwrap().block_reasons, [BlockReason::BotPaused]);
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn routines_that_wait_for_an_app_are_found_with_their_task(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let gone = insert_agent(&pool, USER_A, "gone", "in-memory").await;
    let missing = [BlockReason::AwaitingDryRun, BlockReason::MissingConnection];
    let waits = bots_routine(&pool, USER_A, bot, &missing).await;
    bots_routine(&pool, USER_A, bot, &missing[..1]).await;
    bots_routine(&pool, USER_A, gone, &missing).await;
    sqlx::query!(
        "UPDATE bots SET deleted_at = now() WHERE id = $1",
        gone.as_uuid(),
    )
    .execute(&pool)
    .await
    .unwrap();

    let found = PgBotRoutines::new(pool.clone())
        .waiting_for_apps()
        .await
        .unwrap();
    assert_eq!(
        found,
        [WaitingForApps {
            id: waits.id.unwrap(),
            owner: user(USER_A),
            task: waits.task,
        }]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_routine_is_stored_once_under_the_id_it_has(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let routine = ScheduledAction {
        id: Some(generate_uuid_v7()),
        ..sample_action(user_owner(USER_A), "mine")
    };
    let repo = test_repo(pool.clone());

    let created = repo.create_action(routine.clone(), None).await.unwrap();
    assert_eq!(created.id, routine.id);
    assert!(repo.create_action(routine, None).await.is_err());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn resuming_a_bot_keeps_what_else_stops_its_routines(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    insert_user(&pool, USER_B).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let other = insert_agent(&pool, USER_A, "news", "in-memory").await;
    let foreign = insert_agent(&pool, USER_B, "mail", "in-memory").await;
    let kept = [BlockReason::Failures, BlockReason::AwaitingDryRun];
    let stopped = bots_routine(&pool, USER_A, bot, &kept).await.id.unwrap();
    let important = bots_routine(&pool, USER_A, other, &[]).await.id.unwrap();
    let theirs = bots_routine(&pool, USER_B, foreign, &[]).await.id.unwrap();
    let unbound = test_repo(pool.clone())
        .create_action(sample_action(user_owner(USER_A), "unbound"), None)
        .await
        .unwrap();
    let store = PgBotRoutines::new(pool.clone());
    let preferences = RoutinePreferences {
        priority: Some(RoutinePriority::Important),
        quiet: Some(true),
    };
    assert!(store.set_preferences(important, preferences).await.unwrap());
    assert!(
        !store
            .set_preferences(unbound.id.unwrap(), preferences)
            .await
            .unwrap()
    );
    let bots = service(&pool);

    let of_bot = BlockScope::Bot {
        owner: user(USER_A),
        bot_id: bot,
    };
    assert_eq!(
        bots.add_reason(&of_bot, BlockReason::BotPaused)
            .await
            .unwrap(),
        [stopped]
    );
    bots.clear_reason(&of_bot, BlockReason::BotPaused)
        .await
        .unwrap();
    assert_eq!(reasons(&pool, stopped).await, kept);
    let refused = bots
        .clear_reason(&of_bot, BlockReason::Failures)
        .await
        .unwrap_err();
    assert!(matches!(
        refused.downcast_ref(),
        Some(ActionPolicyError::NeedsOwner(_))
    ));

    // The warning stops normal routines, the limit all of them, and only the
    // owner's.
    let normal = BlockScope::Owner {
        owner: user(USER_A),
        priority: Some(RoutinePriority::Normal),
    };
    let all = BlockScope::Owner {
        owner: user(USER_A),
        priority: None,
    };
    assert_eq!(
        bots.add_reason(&normal, BlockReason::DailyLimit)
            .await
            .unwrap(),
        [stopped]
    );
    assert_eq!(
        bots.add_reason(&all, BlockReason::DailyLimit)
            .await
            .unwrap(),
        [important]
    );
    assert!(reasons(&pool, theirs).await.is_empty());
    assert_eq!(stored(&pool, unbound.id.unwrap()).await.bot, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn deleting_a_bot_deletes_its_routines_and_no_others(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let other = insert_agent(&pool, USER_A, "news", "in-memory").await;
    for _ in 0..3 {
        bots_routine(&pool, USER_A, bot, &[]).await;
    }
    let kept = bots_routine(&pool, USER_A, other, &[]).await.id;
    let bots = service(&pool);

    assert_eq!(
        bots.delete_all_for_bot(&user(USER_A), bot).await.unwrap(),
        3
    );
    assert_eq!(
        bots.delete_all_for_bot(&user(USER_A), bot).await.unwrap(),
        0
    );

    let left = test_repo(pool.clone())
        .get_owned_actions(&user(USER_A))
        .await
        .unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, kept);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_edit_never_lifts_what_blocks_a_routine(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let read = bots_routine(&pool, USER_A, bot, &[]).await;
    let id = read.id.unwrap();
    let bots = service(&pool);
    bots.add_reason(&BlockScope::Routine(id), BlockReason::DailyLimit)
        .await
        .unwrap();

    // Written from a copy read before the limit was reached.
    let mut edited = ScheduledAction {
        name: "Renamed".into(),
        configuration_revision: read.configuration_revision.next().unwrap(),
        ..read
    };
    edited.bot.as_mut().unwrap().block_reasons = vec![BlockReason::AwaitingDryRun];
    let updated = test_repo(pool.clone())
        .update_action(edited, None, None)
        .await
        .unwrap();

    assert_eq!(
        updated.bot.unwrap().block_reasons,
        [BlockReason::DailyLimit, BlockReason::AwaitingDryRun]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_an_owners_bot_on_the_built_in_runtime_is_personal(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    insert_user(&pool, USER_B).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let external = insert_agent(&pool, USER_A, "coder", "cursor").await;
    let bots = PgBotRoutines::new(pool.clone());

    assert!(bots.is_personal(&user(USER_A), bot).await.unwrap());
    assert!(!bots.is_personal(&user(USER_B), bot).await.unwrap());
    assert!(!bots.is_personal(&user(USER_A), external).await.unwrap());

    for (agent, expected) in [(bot, Some(bot)), (external, None)] {
        let session = generate_uuid_v7();
        sqlx::query!(
            r#"INSERT INTO agent_session
                   (id, owner_id, bot_id, model, harness, workspace, for_warming)
               VALUES ($1, $2, $3, 'test-model', 'in-memory', '', false)"#,
            session,
            USER_A,
            agent.as_uuid(),
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(bots.of_session(session).await.unwrap(), expected);
    }
}

/// Routines that ran a personal bot before they could belong to one are bound
/// to it as they are, switched on and with nothing to wait for.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn existing_routines_of_a_personal_bot_are_bound_and_keep_running(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    insert_user(&pool, USER_B).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let external = insert_agent(&pool, USER_A, "coder", "cursor").await;
    let foreign = insert_agent(&pool, USER_B, "mail", "in-memory").await;
    let ask = |bot: BotId| json!({ "type": "agent", "agent": { "bot_id": bot }, "instructions": "Summarize" });
    let code = json!({ "type": "code", "title": "File it", "source": "" });
    let single =
        |bot: BotId| json!({ "agent": { "bot_id": bot }, "prompt": "", "user_prompt": "x" });
    let cases: Vec<(Value, bool)> = vec![
        (single(bot), true),
        (json!({ "steps": [ask(bot)] }), true),
        (json!({ "steps": [code, ask(bot)] }), false),
        (
            json!({ "steps": [ask(bot)], "sub_routines": [{ "id": "later" }] }),
            false,
        ),
        (single(external), false),
        (single(foreign), false),
        (
            json!({ "model": "m", "prompt": "", "user_prompt": "x" }),
            false,
        ),
    ];
    let mut routines = Vec::new();
    for (task, bound) in cases {
        let action = ScheduledAction {
            task,
            ..sample_action(user_owner(USER_A), "old")
        };
        let created = test_repo(pool.clone())
            .create_action(action, None)
            .await
            .unwrap();
        routines.push((created.id.unwrap(), bound));
    }

    let mut tx = pool.begin().await.unwrap();
    sqlx::raw_sql(include_str!(
        "../../../../../../rox_db/rox_db_client/migrations/20261221230010_bind_existing_routines_to_bots.sql"
    ))
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let check = async |paused: bool| {
        for (id, bound) in &routines {
            let routine = stored(&pool, *id).await;
            assert!(routine.enabled);
            let mut binding = BotRoutine::new(bot);
            if paused {
                binding.block_reasons = vec![BlockReason::BotPaused];
            }
            assert_eq!(routine.bot, bound.then_some(binding), "{}", routine.task);
        }
    };
    check(false).await;

    // The release still running saves them as it did before; the new one binds
    // the same ones later.
    let repeat = PgBotRoutines::new(pool.clone());
    for paused in [false, true] {
        sqlx::query!("UPDATE scheduled_action SET bot_id = NULL")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query!(
            "UPDATE bots SET paused_at = CASE WHEN $2 THEN now() END,
                             paused_by = CASE WHEN $2 THEN 'owner' END
             WHERE id = $1",
            bot.as_uuid(),
            paused,
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(repeat.bind_unbound().await.unwrap(), 2);
        assert_eq!(repeat.bind_unbound().await.unwrap(), 0);
        check(paused).await;
    }
}
