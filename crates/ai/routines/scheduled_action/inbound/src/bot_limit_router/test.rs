use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use axum::response::IntoResponse;
use scheduled_action_core::block_reasons::RoutinePriority;
use scheduled_action_core::bot_limits::fakes::{DOLLAR, World};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::axum_router::test::{FakeAuth, request};

const LIMIT: &str = "/scheduled-actions/bot-limit";

fn app(world: &Arc<World>) -> Router {
    bot_limit_router(BotLimitRouterState {
        limits: world.keeper(),
        authorization_state: RoxAuthorizationState::new(Arc::new(FakeAuth)),
    })
}

#[tokio::test]
async fn an_owner_reads_todays_limit_and_sets_a_bots_caps() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let routine = world.routine("Digest", bot, RoutinePriority::Important);
    world.spend(bot, 12 * DOLLAR);
    let app = app(&world);

    let (status, limit) = request(&app, "GET", LIMIT, "owner", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(limit["limitMicros"], 50 * DOLLAR);
    assert_eq!(limit["source"], "default");
    assert_eq!(limit["spentMicros"], 12 * DOLLAR);
    assert_eq!(limit["remainingMicros"], 38 * DOLLAR);
    assert_eq!(limit["level"], "open");
    assert!(limit["resetsAt"].as_str().unwrap().contains("T00:00:00"));
    assert_eq!(
        limit["bots"],
        json!([{
            "botId": bot.as_uuid(),
            "spentMicros": 12 * DOLLAR,
            "dailyCapMicros": null,
            "runCapMicros": null,
        }])
    );

    let caps = format!("{LIMIT}/bots/{}", bot.as_uuid());
    let body = json!({ "dailyCapMicros": 10 * DOLLAR });
    let (status, limit) = request(&app, "PUT", &caps, "owner", body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(limit["bots"][0]["dailyCapMicros"], 10 * DOLLAR);
    let stopped = &world.routines.lock().unwrap()[0];
    assert_eq!(stopped.id, routine);
    assert_eq!(
        stopped.bot.block_reasons,
        [scheduled_action_core::block_reasons::BlockReason::BotCap]
    );
}

#[tokio::test]
async fn only_a_person_changes_caps() {
    let world = Arc::new(World::default());
    let bot = world.bot();
    let app = app(&world);
    let caps = format!("{LIMIT}/bots/{}", bot.as_uuid());
    let body = json!({ "dailyCapMicros": 900 * DOLLAR });

    for token in ["agent", "routine", "key"] {
        let (status, _) = request(&app, "PUT", &caps, token, body.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{token}");
    }
    let from_code = Request::builder()
        .method("PUT")
        .uri(&caps)
        .header(header::AUTHORIZATION, "Bearer owner")
        .header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(from_code).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(world.caps.lock().unwrap()[0].1.daily_micros, None);

    let unknown = format!("{LIMIT}/bots/{}", Uuid::from_u128(77));
    let (status, _) = request(&app, "PUT", &unknown, "owner", body).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for invalid in [
        json!({ "dailyCapMicros": -1 }),
        json!({ "limitMicros": 900 * DOLLAR }),
    ] {
        let (status, _) = request(&app, "PUT", &caps, "owner", invalid).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn a_refused_run_says_which_limit_with_a_code() {
    use ai_admission::bot_limit::BotLimitReached;

    for (reached, code) in [
        (BotLimitReached::DailyLimit, "bot_daily_limit_reached"),
        (BotLimitReached::BotCap, "bot_cap_reached"),
        (BotLimitReached::Reserved, "bot_limit_reserved"),
    ] {
        let error = ScheduledActionApiError::from(anyhow::Error::new(reached));
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::PAYMENT_REQUIRED);
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body, json!({"code": code, "error": reached.to_string()}));
    }
}
