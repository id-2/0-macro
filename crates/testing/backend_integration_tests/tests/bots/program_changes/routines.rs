//! What a program may do to its owner's routines, through the routine routes
//! and the proposals it leaves.

use bots_core::proposals::SkillChangesUnavailable;
use bots_outbound::approved_changes::ApprovedRoutines;
use routines_core::RoutineService as _;
use routines_outbound::RoutineClient;
use scheduled_action_core::{
    block_reasons::{BlockReason, BlockScope, BotRoutineRepo},
    knob_entities::UnusableKnob,
    ports::TaskTargetValidator,
    service::{ScheduledActionServiceImpl, test::FakeExecutor},
};
use scheduled_action_inbound::axum_router::{ScheduledActionRouterState, scheduled_action_router};
use scheduled_action_outbound::{
    pg_bot_routines::PgBotRoutines, pg_scheduled_action_repo::PgScheduledActionRepo,
};

use super::*;

/// The header an internal service names the agent it serves in
/// (`routine_program::ACTING_AGENT_HEADER`).
const ACTING_AGENT_HEADER: &str = "x-internal-acting-agent-id";

/// Every agent can run.
struct AnyTarget;

impl TaskTargetValidator for AnyTarget {
    async fn validate_task(&self, _: &Value, _: &RoxUserIdStr<'static>) -> anyhow::Result<()> {
        Ok(())
    }

    async fn unusable_knobs(
        &self,
        _: &Value,
        _: &RoxUserIdStr<'static>,
    ) -> anyhow::Result<Vec<UnusableKnob>> {
        Ok(Vec::new())
    }
}

/// The bot and routine routes over one database.
fn app_with_routines(pool: &PgPool) -> Router {
    let (notices, mut unread) = tokio::sync::mpsc::channel(16);
    tokio::spawn(async move { while unread.recv().await.is_some() {} });
    let access = Arc::new(EntityAccessServiceImpl::new(PgAccessRepository::new(
        pool.clone(),
    )));
    let bot_routines = Arc::new(PgBotRoutines::new(pool.clone()));
    let routines = Arc::new(
        ScheduledActionServiceImpl::new(
            Arc::new(PgScheduledActionRepo::new(
                pool.clone(),
                entity_registry_db_utils::OwnedEntityRegistrar::new(
                    entity_registry_core::OwnerGrantPolicy::new(PgBotsRepo::new(pool.clone())),
                ),
            )),
            Arc::new(FakeExecutor::default()),
            notices,
            access.clone(),
        )
        .with_target_validation(AnyTarget)
        .with_personal_bots(bot_routines.clone(), bot_routines),
    );
    let approved = Arc::new(ApprovedRoutines::new(
        routines.clone(),
        access.as_ref().clone(),
    ));
    let proposals = BotProposalService::new(
        BotServiceImpl::new(
            PgBotsRepo::new(pool.clone()),
            NoopMacroEventBroker,
            bots_core::testing::TeamAgentHarnesses::default(),
        ),
        PgBotsRepo::new(pool.clone()),
        Arc::new(SkillChangesUnavailable),
        approved.clone(),
    );
    app_changing_routines(pool, approved).merge(scheduled_action_router(
        ScheduledActionRouterState {
            service: routines,
            access_service: access,
            authorization_state: authorization_state(),
            proposals: Some(Arc::new(proposals)),
        },
    ))
}

/// A call of the schedule tools by agent `bot`.
async fn as_tool_of(
    app: &Router,
    bot: &str,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = json_request(method, uri, body);
    let headers = request.headers_mut();
    for (name, value) in [
        (
            rox_authorization_inbound::INTERNAL_API_KEY_HEADER,
            "test-internal-key",
        ),
        (
            rox_authorization_inbound::INTERNAL_MACRO_USER_ID_HEADER,
            OWNER,
        ),
        (ACTING_AGENT_HEADER, bot),
    ] {
        headers.insert(name, value.parse().unwrap());
    }
    send(app, request).await
}

/// A routine that runs every morning: one that asks `bot`, or a model.
async fn create_routine(app: &Router, bot: Option<&str>) -> String {
    let mut task = json!({ "prompt": "", "user_prompt": "Summarize new mail." });
    match bot {
        Some(bot) => task["agent"] = json!({ "bot_id": bot }),
        None => task["model"] = json!("test-model"),
    }
    let routine = json!({
        "name": "Morning summary",
        "kind": "Agent",
        "trigger": { "type": "cron", "schedule": "0 0 8 * * *", "timezone": "UTC" },
        "task": task,
        "enabled": false,
    });
    let (status, created) = as_person(app, "POST", "/scheduled-actions", routine).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    created["id"].as_str().unwrap().to_owned()
}

async fn routine(app: &Router, id: &str) -> Value {
    let uri = format!("/scheduled-actions/{id}");
    as_person(app, "GET", &uri, Value::Null).await.1
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_program_leaves_switching_a_bots_routine_on_to_its_owner(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let app = app_with_routines(&pool);
    let bot = create_bot(&app).await;
    let id = create_routine(&app, Some(&bot)).await;
    // As the owner's own trial of it leaves it.
    PgBotRoutines::new(pool.clone())
        .clear_reason(
            &BlockScope::Routine(id.parse()?),
            BlockReason::AwaitingDryRun,
        )
        .await?;
    let switch = format!("/scheduled-actions/{id}/enabled");
    let on = json!({ "enabled": true });

    for program in PROGRAMS {
        let (status, held) = as_program(&app, program, "PUT", &switch, on.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{program:?}");
        assert_eq!(held["proposal"]["change"]["routine_id"], json!(id));
    }
    let (status, held) = as_tool_of(&app, &bot, "PUT", &switch, on.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(held["proposal"]["status"], "pending");
    assert_eq!(held["proposal"]["proposed_by"], json!(bot));
    assert_eq!(routine(&app, &id).await["enabled"], false);

    let ask = json!({ "kind": "enable_routine", "routine_id": id });
    let uri = format!("/bots/{bot}/proposals");
    let (status, proposal) = as_program(&app, Program::Agent, "POST", &uri, ask).await;
    assert_eq!(status, StatusCode::CREATED, "{proposal}");
    assert_eq!(proposal["subject"], "Morning summary");
    let (_, waiting) = as_person(&app, "GET", "/bots/proposals", Value::Null).await;
    assert_eq!(waiting.as_array().unwrap().len(), 1, "{waiting}");
    assert_eq!(routine(&app, &id).await["enabled"], false);

    let apply = format!("/bots/proposals/{}/apply", proposal["id"].as_str().unwrap());
    for _ in 0..2 {
        let (status, applied) = as_person(&app, "POST", &apply, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{applied}");
        assert_eq!(applied["status"], "applied");
    }
    assert_eq!(routine(&app, &id).await["enabled"], true);

    // Narrowing what a bot does needs nobody.
    let off = json!({ "enabled": false });
    let (status, _) = as_tool_of(&app, &bot, "PUT", &switch, off).await;
    assert_eq!(status, StatusCode::OK);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_personal_bot_cannot_act_through_a_routine_that_is_not_its_own(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let app = app_with_routines(&pool);
    let bot = create_bot(&app).await;
    let id = create_routine(&app, None).await;
    assert_eq!(routine(&app, &id).await["bot"], Value::Null);
    let switch = format!("/scheduled-actions/{id}/enabled");
    let on = json!({ "enabled": true });

    let (status, refused) = as_tool_of(&app, &bot, "PUT", &switch, on.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    assert_eq!(refused["proposal"], Value::Null);
    assert_eq!(routine(&app, &id).await["enabled"], false);

    // It is no bot's, so no bot's owner is asked about it either.
    let ask = json!({ "kind": "enable_routine", "routine_id": id });
    let uri = format!("/bots/{bot}/proposals");
    let (status, _) = as_program(&app, Program::Agent, "POST", &uri, ask).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // An agent that is not a personal bot is held to no such line.
    let assistant = bot_id::ROX_AI_BOT_ID.as_uuid().to_string();
    let (status, switched) = as_tool_of(&app, &assistant, "PUT", &switch, on).await;
    assert_eq!(status, StatusCode::OK, "{switched}");
    Ok(())
}

/// The bot's own schedule tools, over HTTP as its sessions call them.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_personal_bots_schedule_tools_switch_no_routine_on(pool: PgPool) -> anyhow::Result<()> {
    insert_user(&pool, OWNER).await?;
    let app = app_with_routines(&pool);
    let bot = create_bot(&app).await;
    let unbound = create_routine(&app, None).await;
    let own = create_routine(&app, Some(&bot)).await;
    PgBotRoutines::new(pool.clone())
        .clear_reason(
            &BlockScope::Routine(own.parse()?),
            BlockReason::AwaitingDryRun,
        )
        .await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let served = app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await });
    let tools = RoutineClient::new(&url, "test-internal-key")?.acting_as(bot.parse()?);
    let owner = RoxUserIdStr::try_from(OWNER.to_owned())?;

    let refused = tools
        .set_enabled(&owner, unbound.parse()?, true)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("only the owner"), "{refused}");
    // The bot is told that the change to its own routine waits, in words.
    let held = tools
        .set_enabled(&owner, own.parse()?, true)
        .await
        .unwrap_err();
    assert!(!held.to_string().contains(['{', '}']), "{held}");
    for id in [&unbound, &own] {
        assert_eq!(routine(&app, id).await["enabled"], false);
    }

    let (_, waiting) = as_person(&app, "GET", "/bots/proposals", Value::Null).await;
    let waiting = waiting.as_array().unwrap();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(waiting[0]["change"]["routine_id"], json!(own));
    Ok(())
}
