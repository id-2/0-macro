use super::*;
use rox_uuid::Uuid;
use scheduled_action_core::block_reasons::{
    BlockReason, BlockScope, BotRoutineRepo, PersonalBots, RoutinePreferences,
};
use scheduled_action_core::service::{
    ScheduledActionServiceImpl,
    test::{FakeExecutor, FakeGrants, FakeRepo},
};

/// Every bot is the owner's personal one; none is asked for its routines.
struct AllPersonal;

#[async_trait::async_trait]
impl PersonalBots for AllPersonal {
    async fn is_personal(
        &self,
        _: &RoxUserIdStr<'static>,
        _: bot_id::BotId,
    ) -> anyhow::Result<bool> {
        Ok(true)
    }

    async fn of_session(&self, _: Uuid) -> anyhow::Result<Option<bot_id::BotId>> {
        Ok(None)
    }
}

#[async_trait::async_trait]
impl BotRoutineRepo for AllPersonal {
    async fn add_reason(&self, _: &BlockScope, _: BlockReason) -> anyhow::Result<Vec<Uuid>> {
        unimplemented!()
    }

    async fn clear_reason(&self, _: &BlockScope, _: BlockReason) -> anyhow::Result<Vec<Uuid>> {
        unimplemented!()
    }

    /// No routine here belongs to a bot.
    async fn set_preferences(&self, _: Uuid, _: RoutinePreferences) -> anyhow::Result<bool> {
        Ok(false)
    }

    async fn routines_of_bot(
        &self,
        _: &RoxUserIdStr<'static>,
        _: bot_id::BotId,
    ) -> anyhow::Result<Vec<Uuid>> {
        unimplemented!()
    }
}

/// Every step may run the agent it names.
struct AnyTarget;

impl scheduled_action_core::ports::TaskTargetValidator for AnyTarget {
    async fn validate_task(&self, _: &Value, _: &RoxUserIdStr<'static>) -> anyhow::Result<()> {
        Ok(())
    }

    async fn unusable_knobs(
        &self,
        _: &Value,
        _: &RoxUserIdStr<'static>,
    ) -> anyhow::Result<Vec<scheduled_action_core::knob_entities::UnusableKnob>> {
        Ok(Vec::new())
    }
}

fn app() -> Router {
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    tokio::spawn(async move { while rx.recv().await.is_some() {} });
    let repo = Arc::new(FakeRepo::default());
    let service = ScheduledActionServiceImpl::new(
        repo.clone(),
        Arc::new(FakeExecutor::default()),
        tx,
        Arc::new(FakeGrants::all(repo)),
    )
    .with_target_validation(AnyTarget)
    .with_personal_bots(Arc::new(AllPersonal), Arc::new(AllPersonal));
    router_with(Arc::new(service), FakeEntityAccessService::owner_only())
}

/// Create a routine with `credentials`, naming `agent` as who acts.
async fn create(app: &Router, credentials: &[(&str, &str)], agent: Option<&str>) -> StatusCode {
    let mut request = Request::builder()
        .method("POST")
        .uri("/scheduled-actions")
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in credentials {
        request = request.header(*name, *value);
    }
    if let Some(agent) = agent {
        request = request.header(routine_program::ACTING_AGENT_HEADER, agent);
    }
    let body = Body::from(cron_action().to_string());
    app.clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap()
        .status()
}

/// An internal service names the agent it serves, and a personal bot can't
/// create a routine that isn't its own. From anyone else the header says
/// nothing, so no client can pass for an agent or be mistaken for one.
#[tokio::test]
async fn the_acting_agent_is_taken_only_from_an_internal_service() {
    let app = app();
    let bot = bot_id::BotId::TEST_A.as_uuid().to_string();
    let internal = [
        (
            rox_authorization_inbound::INTERNAL_API_KEY_HEADER,
            "test-internal-key",
        ),
        (
            rox_authorization_inbound::INTERNAL_MACRO_USER_ID_HEADER,
            USER,
        ),
    ];

    assert_eq!(
        create(&app, &internal, Some(&bot)).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(create(&app, &internal, None).await, StatusCode::CREATED);
    for token in ["Bearer owner", "Bearer agent"] {
        assert_eq!(
            create(&app, &[("authorization", token)], Some(&bot)).await,
            StatusCode::CREATED,
            "{token}"
        );
    }
}

#[tokio::test]
async fn only_a_bots_routine_has_preferences_and_they_are_its_owners() {
    let app = app();
    let (_, created) = request(&app, "POST", "/scheduled-actions", "owner", cron_action()).await;
    let url = format!(
        "/scheduled-actions/{}/preferences",
        created["id"].as_str().unwrap()
    );
    let important = json!({"priority": "important"});

    let (status, body) = request(&app, "PUT", &url, "owner", important.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, _) = request(&app, "PUT", &url, "owner", json!({"priority": "urgent"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = request(&app, "PUT", &url, "other", important).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// A key passes for the owner, except where a personal bot would run.
#[tokio::test]
async fn an_api_key_neither_switches_on_nor_runs_a_bots_routine() {
    let app = app();
    let ordinary = cron_action();
    let (status, _) = request(&app, "POST", "/scheduled-actions", "key", ordinary).await;
    assert_eq!(status, StatusCode::CREATED);

    let mut asks_bot = cron_action();
    asks_bot["task"] = json!({
        "steps": [{
            "type": "agent",
            "agent": { "bot_id": bot_id::BotId::TEST_A.as_uuid() },
            "instructions": "Read my mail",
        }],
    });
    let (status, bots) = request(&app, "POST", "/scheduled-actions", "key", asks_bot).await;
    assert_eq!(status, StatusCode::CREATED, "{bots}");
    assert_eq!(bots["enabled"], json!(false));
    let url = format!("/scheduled-actions/{}", bots["id"].as_str().unwrap());
    let on = json!({"enabled": true});
    let (status, body) = request(&app, "PUT", &format!("{url}/enabled"), "key", on).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let (status, body) = request(&app, "POST", &format!("{url}/execute"), "key", Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
}
