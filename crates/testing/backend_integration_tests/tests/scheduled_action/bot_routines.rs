//! Routines of a personal bot, from the API through the event queue and the
//! shared executor to their stored runs.

use scheduled_action_core::block_reasons::{BlockReason, BlockScope, BotRoutineRepo as _};

use super::*;

/// `USER`'s personal bot named `handle`.
async fn personal_bot(pool: &PgPool, handle: &str) -> Uuid {
    let id = generate_uuid_v7();
    sqlx::query!(
        r#"INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
           VALUES ($1, 'owned', 'Bot', $2, true, $3)"#,
        id,
        handle,
        USER,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO agent_configs
               (bot_id, instructions, harness, default_model, channel_scope, is_coding)
           VALUES ($1, '', 'in-memory', 'claude-opus-4-5', 'all', false)"#,
        id,
    )
    .execute(pool)
    .await
    .unwrap();
    id
}

/// A routine that asks `bot` when any of `events` happens.
fn asking(bot: Uuid, events: Value) -> Value {
    json!({"name":"bot's", "kind":"Agent",
        "trigger":{"type":"events", "filters":[{"events": events}]},
        "task":{"agent":{"bot_id": bot}, "prompt":"", "user_prompt":"task"}, "enabled":false})
}

/// Create the routine, try it out as its owner does, and switch it on.
async fn create_tried(h: &Harness, routine: Value) -> Value {
    let id = action_id(&h.create(routine).await);
    let url = format!("/scheduled-actions/{id}/enabled");
    let on = json!({"enabled": true});
    let (status, refused) = request(&h.app, "PUT", &url, on.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");

    PgBotRoutines::new(h.pool.clone())
        .clear_reason(&BlockScope::Routine(id), BlockReason::AwaitingDryRun)
        .await
        .unwrap();
    let (status, switched) = request(&h.app, "PUT", &url, on).await;
    assert_eq!(status, StatusCode::OK, "{switched}");
    after_activation().await;
    switched
}

fn mentioning_the_owner() -> IncomingEvent {
    let id = generate_uuid_v7();
    let envelope = json!({"event_type":"message.mentioned", "metadata":{
        "parent":{"type":"channel", "id":generate_uuid_v7()}, "message_id":id, "root_id":id,
        "sender":ACTOR, "content":"hello",
        "mentioned":{"entity_type":"user", "entity_id":USER}, "created_at":Utc::now()
    }});
    let messages_core::events::MessageTopicEvent::Mentioned(data) =
        serde_json::from_value(envelope).unwrap()
    else {
        panic!("expected a mention");
    };
    event(EventPayload::Message(MessageFact::Mentioned(data)))
}

fn call(metadata: Value, event_type: &str) -> IncomingEvent {
    let envelope = json!({"event_type": event_type, "metadata": metadata});
    event(EventPayload::Call(
        serde_json::from_value(envelope).unwrap(),
    ))
}

fn event(payload: EventPayload) -> IncomingEvent {
    IncomingEvent {
        event_id: generate_uuid_v7(),
        schema_version: 1,
        routine_id: None,
        payload,
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn each_kind_of_event_a_bot_watches_gives_one_run(pool: PgPool) {
    let h = Harness::new(pool, FakeRunner::default()).await;
    let bot = personal_bot(&h.pool, "mail").await;
    let inbox = own_inbox(&h.pool).await;
    let now = Utc::now();
    let started = call(
        json!({"call_id":generate_uuid_v7(), "channel_id":null, "created_by":USER,
            "created_at":now, "recording_enabled":false}),
        "call.started",
    );
    let ended = call(
        json!({"call_id":generate_uuid_v7(), "channel_id":null, "created_by":ACTOR,
            "started_at":now, "ended_at":now, "duration_ms":1, "participant_count":1,
            "participants":[USER], "has_recording":false,
            "archive_reason":"last_participant_left"}),
        "call.record_archived",
    );
    let events = [
        ("email.message_received", received(USER, inbox)),
        (
            "channel.message_posted",
            incoming("channel.message_posted", ACTOR),
        ),
        ("channel.mentioned", mentioning_the_owner()),
        ("call.started", started),
        ("call.ended", ended),
    ];
    let mut expected = Vec::new();
    for (name, event) in &events {
        let routine = create_tried(&h, asking(bot, json!([name]))).await;
        assert_eq!(routine["bot"]["bot_id"], json!(bot), "{routine}");
        let event = IncomingEvent {
            // Published after the routine was switched on.
            event_id: generate_uuid_v7(),
            ..event.clone()
        };
        h.ingest(&event, 1).await;
        h.ingest(&event, 0).await;
        h.dispatch_head().await;
        h.ingest(&event, 0).await;
        expected.push(key(action_id(&routine), &event));
    }

    let due = action_id(&create_tried(&h, asking(bot, json!(["task.due"]))).await);
    let firing = TaskDateFiring {
        task_id: generate_uuid_v7(),
        kind: TaskDateKind::Due,
        minutes_before: 0,
        fire_at: Utc::now(),
        owner: model_owner::Owner::User(RoxUserIdStr::parse_from_str(USER).unwrap().into_owned()),
    };
    let dates = RoutineTaskDates::new(h.admission());
    dates.fired(&firing).await.unwrap();
    dates.fired(&firing).await.unwrap();
    h.dispatch_head().await;
    expected.push(EventRunKey {
        action_id: due,
        event_id: EventId::try_from(firing.id()).unwrap(),
    });

    assert_eq!(h.event_calls(), expected);
    assert!(h.runs.pending_runs(page()).await.unwrap().is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn events_that_come_during_a_run_go_to_the_next_run_together(pool: PgPool) {
    let h = Harness::new(
        pool,
        FakeRunner {
            permits: Some(Semaphore::new(0)),
            ..Default::default()
        },
    )
    .await;
    let bot = personal_bot(&h.pool, "docs").await;
    let id = action_id(&create_tried(&h, asking(bot, json!(["document.updated"]))).await);
    let first = incoming("document.updated", ACTOR);
    h.ingest(&first, 1).await;
    let worker = h.dispatch();
    let head = h.head().await;
    let running = tokio::spawn(async move { worker.dispatch(head, pending()).await });
    tokio::time::timeout(TEST_TIMEOUT, async {
        while h.event_calls().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    let during: Vec<_> = (0..10)
        .map(|_| incoming("document.updated", ACTOR))
        .collect();
    for event in &during {
        h.ingest(event, 1).await;
    }
    h.runner.permits.as_ref().unwrap().add_permits(2);
    assert_eq!(
        running.await.unwrap().unwrap(),
        DispatchResult::Finished(FinalizationResult::Finalized)
    );
    h.dispatch_head().await;

    assert_eq!(
        h.event_calls(),
        vec![key(id, &first), key(id, &during[0])],
        "one run for the first event and one for the ten after it"
    );
    let ids = |events: &[IncomingEvent]| -> Vec<EventId> {
        events
            .iter()
            .map(|event| EventId::try_from(event.event_id).unwrap())
            .collect()
    };
    let mut joined = h.runner.joined.lock().unwrap().clone();
    joined.sort_by_key(|event| event.as_uuid());
    let mut expected = ids(&during[1..]);
    expected.sort_by_key(|event| event.as_uuid());
    assert_eq!(joined, expected);
    assert!(h.runs.pending_runs(page()).await.unwrap().is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn two_bots_watching_one_event_both_run(pool: PgPool) {
    let h = Harness::new(pool, FakeRunner::default()).await;
    let mut routines = Vec::new();
    for handle in ["first", "second"] {
        let bot = personal_bot(&h.pool, handle).await;
        routines.push(action_id(
            &create_tried(&h, asking(bot, json!(["document.updated"]))).await,
        ));
    }
    let event = incoming("document.updated", ACTOR);

    h.ingest(&event, 2).await;
    h.dispatch_head().await;
    h.dispatch_head().await;

    for id in routines {
        h.assert_terminal(key(id, &event), EventRunOutcome::Succeeded, true)
            .await;
    }
    assert_eq!(h.event_calls().len(), 2);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bots_routine_stops_after_three_failures_until_a_person_resumes_it(pool: PgPool) {
    let h = Harness::new(pool, FakeRunner::default()).await;
    let bot = personal_bot(&h.pool, "docs").await;
    let id = action_id(&create_tried(&h, asking(bot, json!(["document.updated"]))).await);
    for _ in 0..3 {
        let event = incoming("document.updated", ACTOR);
        *h.runner.fail_event.lock().unwrap() = Some(key(id, &event).event_id);
        h.ingest(&event, 1).await;
        h.dispatch_head().await;
    }

    h.ingest(&incoming("document.updated", ACTOR), 0).await;
    let url = format!("/scheduled-actions/{id}");
    let (_, stopped) = request(&h.app, "GET", &url, Value::Null).await;
    assert_eq!(stopped["enabled"], true, "{stopped}");
    assert_eq!(stopped["bot"]["block_reasons"], json!(["failures"]));

    let (status, resumed) = request(
        &h.app,
        "PUT",
        &format!("{url}/enabled"),
        json!({"enabled": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{resumed}");
    assert_eq!(resumed["bot"]["block_reasons"], json!([]));
    tokio::time::sleep(Duration::from_millis(5)).await;
    h.ingest(&incoming("document.updated", ACTOR), 1).await;
}
