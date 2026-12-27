use ai_usage_core::{BotCost, Result as UsageResult, RunCost};
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use chrono::TimeZone;
use rootcause::Report;
use rox_authorization_core::models::{
    InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::{Value, json};
use shared_types::user::UserContext;
use tower::ServiceExt;

use super::*;

const OWNER: &str = "macro|owner@example.com";
const BOT: Uuid = Uuid::from_u128(1);
const DIGEST: Uuid = Uuid::from_u128(2);

/// Takes the bearer token for the caller's user id.
#[derive(Clone)]
struct TokenIsUser;

impl RoxAuthorizationService for TokenIsUser {
    async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        Ok(UserContext {
            user_id: jwt.to_owned(),
            ..Default::default()
        })
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        self.authorize(jwt).await.map(ValidatedCredential::session)
    }

    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

/// The spend of [`OWNER`]'s [`BOT`], one dollar a day for its digest.
struct OwnersSpend;

fn dollar() -> BotSpend {
    BotSpend {
        calls: 3,
        cost_micros: 1_000_000,
        input_tokens: 40,
        output_tokens: 5,
        cache_read_tokens: 6,
        cache_write_tokens: 7,
    }
}

impl BotSpendReader for OwnersSpend {
    async fn background_spend(
        &self,
        _: &RoxUserIdStr<'_>,
        _: DateTime<Utc>,
    ) -> UsageResult<BotSpend> {
        unreachable!("the route reads one bot")
    }

    async fn background_by_bot(
        &self,
        _: &RoxUserIdStr<'_>,
        _: DateTime<Utc>,
    ) -> UsageResult<Vec<BotCost>> {
        unreachable!("the route reads one bot")
    }

    async fn run_costs(&self, _: &[Uuid]) -> UsageResult<Vec<RunCost>> {
        unreachable!("the route reads no single run")
    }

    async fn daily_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot_id: Uuid,
        window: SpendWindow,
    ) -> UsageResult<Vec<BotDaySpend>> {
        if owner.as_ref() != OWNER || bot_id != BOT {
            return Ok(Vec::new());
        }
        let days = window.from.date_naive().iter_days();
        Ok(days
            .take_while(|day| *day <= window.until.date_naive())
            .map(|day| BotDaySpend {
                day,
                background: dollar(),
                conversation: BotSpend::default(),
            })
            .collect())
    }

    async fn automation_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot_id: Uuid,
        window: SpendWindow,
    ) -> UsageResult<Vec<AutomationSpend>> {
        let days = self.daily_spend(owner, bot_id, window).await?.len() as i64;
        Ok((days > 0)
            .then(|| AutomationSpend {
                automation_id: DIGEST,
                runs: days,
                spend: BotSpend {
                    cost_micros: days * 1_000_000,
                    ..dollar()
                },
            })
            .into_iter()
            .collect())
    }
}

async fn read(uri: &str, caller: Option<&str>) -> (StatusCode, Value) {
    let app: Router = bot_spend_router(BotSpendRouterState {
        spend: Arc::new(OwnersSpend),
        authorization_state: RoxAuthorizationState::new(Arc::new(TokenIsUser)),
    });
    let mut request = Request::builder().uri(uri);
    if let Some(caller) = caller {
        request = request.header(header::AUTHORIZATION, format!("Bearer {caller}"));
    }
    let response = app
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn an_owner_reads_what_a_bot_spent_by_day_and_automation() {
    let uri = format!("/bot-spend/{BOT}?days=7");
    let (status, report) = read(&uri, Some(OWNER)).await;
    assert_eq!(status, StatusCode::OK);

    let days = report["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(
        days[0]["background"],
        json!({
            "calls": 3,
            "costMicros": 1_000_000,
            "inputTokens": 40,
            "outputTokens": 5,
            "cacheReadTokens": 6,
            "cacheWriteTokens": 7,
        })
    );
    assert_eq!(days[0]["conversation"]["costMicros"], 0);
    let automation = &report["automations"][0];
    assert_eq!(automation["automationId"], json!(DIGEST));
    assert_eq!(automation["runs"], 7);
    assert_eq!(automation["spend"]["costMicros"], 7_000_000);
}

#[tokio::test]
async fn only_today_is_read_unless_more_days_are_asked_for() {
    let (_, report) = read(&format!("/bot-spend/{BOT}"), Some(OWNER)).await;
    assert_eq!(report["days"].as_array().unwrap().len(), 1);

    let now = Utc.with_ymd_and_hms(2026, 12, 21, 9, 30, 0).unwrap();
    let midnight = |day| Utc.with_ymd_and_hms(2026, 12, day, 0, 0, 0).unwrap();
    assert_eq!(window(1, now).from, midnight(21));
    assert_eq!(window(7, now).from, midnight(15));
    assert_eq!(window(7, now).until, now);
}

#[tokio::test]
async fn nobody_else_reads_a_bots_spend() {
    let uri = format!("/bot-spend/{BOT}");
    let (status, report) = read(&uri, Some("macro|other@example.com")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(report["days"], json!([]));
    assert_eq!(report["automations"], json!([]));

    let (status, _) = read(&uri, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_window_outside_a_month_is_refused() {
    for days in ["0", "32"] {
        let (status, _) = read(&format!("/bot-spend/{BOT}?days={days}"), Some(OWNER)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{days}");
    }
}
