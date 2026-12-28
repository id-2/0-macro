use std::sync::Arc;

use ai_toolset::action_policy::Wording;
use async_trait::async_trait;
use axum::{body::Body, http::Request};
use bots_core::{
    action_modes::{
        models::{AutomationAction, NewActionRequest, RequestStatus, SessionBot, StoredPolicy},
        ports::{AutomationRuns, BotRun, mode_or_default},
    },
    lifecycle::BotPauses,
    ports::BotError,
};
use chrono::{DateTime, TimeDelta, Utc};
use rootcause::Report;
use rox_authorization_core::{
    models::{
        CredentialOrigin, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
        ValidatedIdentity,
    },
    ports::RoxAuthorizationService,
};
use rox_user_id::user_id::RoxUserIdStr;
use tower::ServiceExt;

use super::*;

const OWNER: &str = "macro|owner@example.com";
const BOT: Uuid = Uuid::from_u128(1);
const LATE: Uuid = Uuid::from_u128(25);

/// Tokens: `person` is the owner's session; `agent` is signed for an agent;
/// `key` is a token of theirs that names no program; `stranger` is somebody.
#[derive(Clone)]
struct Accounts;

impl RoxAuthorizationService for Accounts {
    async fn authorize(
        &self,
        _: &str,
    ) -> Result<model_user::UserContext, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }

    async fn authorize_identity(
        &self,
        token: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        Ok(ValidatedCredential {
            origin: match token {
                "person" | "stranger" => CredentialOrigin::Session,
                _ => CredentialOrigin::RoxApiJwt,
            },
            identity: ValidatedIdentity {
                agent_id: (token == "agent").then(|| BotId::new_from_uuid(BOT)),
                agent_via: None,
                routine_id: None,
                artifact_id: None,
                user_id: match token {
                    "stranger" => "macro|stranger@example.com".to_owned(),
                    _ => OWNER.to_owned(),
                },
                fusion_user_id: "00000000-0000-4000-8000-000000000001".to_owned(),
                organization_id: None,
                permissions: None,
            },
        })
    }

    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<model_user::UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

struct Idle;

#[async_trait]
impl AutomationRuns for Idle {
    async fn run_of(&self, _: Uuid) -> Result<BotRun, Report> {
        Ok(BotRun::default())
    }
    async fn record_external_action(&self, _: Uuid, _: &str, _: &str) -> Result<(), Report> {
        Ok(())
    }
    async fn set_waiting(&self, _: Uuid, _: bool) -> Result<(), Report> {
        Ok(())
    }
}

#[async_trait]
impl BotPauses for Idle {
    async fn is_paused(&self, _: BotId) -> Result<bool, BotError> {
        Ok(false)
    }
}

/// One bot at its default modes, whose requests all wait; [`LATE`] is a day
/// old.
struct OneBot;

impl ActionModesRepo for OneBot {
    async fn session_bot(&self, _: Uuid) -> Result<Option<SessionBot>, Report> {
        Ok(None)
    }
    async fn owner_of(&self, bot: BotId) -> Result<Option<RoxUserIdStr<'static>>, Report> {
        let owner = RoxUserIdStr::try_from_email("owner@example.com").unwrap();
        Ok((bot.as_uuid() == BOT).then_some(owner))
    }
    async fn any_agent(&self, _: &[Uuid]) -> Result<bool, Report> {
        Ok(false)
    }
    async fn any_agent_chat(&self, _: &[Uuid], _: BotId) -> Result<bool, Report> {
        Ok(false)
    }
    async fn any_agent_project(&self, _: &[Uuid]) -> Result<bool, Report> {
        Ok(false)
    }
    async fn any_agent_template(&self, _: &[Uuid]) -> Result<bool, Report> {
        Ok(false)
    }
    async fn wording(&self, _: &RoxUserIdStr<'static>) -> Result<Wording, Report> {
        Ok(Wording::English)
    }
    async fn policy(
        &self,
        _: BotId,
        _: &RoxUserIdStr<'static>,
        _: ActionType,
    ) -> Result<StoredPolicy, Report> {
        Ok(StoredPolicy::default())
    }
    async fn modes(&self, _: BotId) -> Result<Vec<ActionModeSetting>, Report> {
        Ok(Vec::new())
    }
    async fn set_mode(
        &self,
        _: BotId,
        _: &RoxUserIdStr<'static>,
        setting: ActionModeSetting,
        only_narrow: bool,
    ) -> Result<bool, Report> {
        Ok(!only_narrow || setting.mode >= mode_or_default(None, setting.action_type))
    }
    async fn grants(
        &self,
        _: BotId,
        _: &RoxUserIdStr<'static>,
    ) -> Result<Vec<ActionGrant>, Report> {
        Ok(Vec::new())
    }
    async fn revoke_grant(
        &self,
        _: BotId,
        _: Uuid,
        _: &RoxUserIdStr<'static>,
    ) -> Result<bool, Report> {
        Ok(true)
    }
    async fn replace_automation_grants(
        &self,
        _: BotId,
        _: Uuid,
        _: &RoxUserIdStr<'static>,
        _: &[AutomationAction],
    ) -> Result<(), Report> {
        Ok(())
    }
    async fn add_automation_grants(
        &self,
        _: BotId,
        _: Uuid,
        _: &RoxUserIdStr<'static>,
        _: &[AutomationAction],
    ) -> Result<(), Report> {
        Ok(())
    }
    async fn ask(&self, _: NewActionRequest) -> Result<ActionRequest, Report> {
        Err(rootcause::report!("nothing asks here").into_dynamic())
    }
    async fn request(&self, bot_id: BotId, id: Uuid) -> Result<Option<ActionRequest>, Report> {
        let age = TimeDelta::hours(if id == LATE { 25 } else { 1 });
        let created_at = Utc::now() - age;
        Ok(Some(ActionRequest {
            id,
            bot_id,
            session_id: Uuid::nil(),
            action_type: Some(ActionType::SendEmail),
            operation: "SendEmail".to_owned(),
            summary: "Send email".to_owned(),
            details: Default::default(),
            recipients: Vec::new(),
            content: serde_json::Value::Null,
            status: RequestStatus::Pending,
            created_at,
            expires_at: created_at + TimeDelta::hours(24),
        }))
    }
    async fn open_requests(
        &self,
        _: BotId,
        _: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>, Report> {
        Ok(Vec::new())
    }
    async fn program_requests(
        &self,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<Vec<ActionRequest>, Report> {
        Ok(Vec::new())
    }
    async fn questions(&self, _: Uuid, _: DateTime<Utc>) -> Result<Vec<ActionRequest>, Report> {
        Ok(Vec::new())
    }
    async fn resolve(
        &self,
        _: Uuid,
        _: RequestStatus,
        _: Option<&RoxUserIdStr<'static>>,
        _: DateTime<Utc>,
    ) -> Result<bool, Report> {
        Ok(true)
    }
    async fn take_back(
        &self,
        _: Uuid,
        _: RequestStatus,
        _: Option<&RoxUserIdStr<'static>>,
        _: DateTime<Utc>,
    ) -> Result<(), Report> {
        Ok(())
    }
    async fn claim_approval(
        &self,
        _: BotId,
        _: &str,
        _: Option<Uuid>,
        _: DateTime<Utc>,
    ) -> Result<Option<Uuid>, Report> {
        Ok(None)
    }
    async fn cancel_open(&self, _: BotId) -> Result<u64, Report> {
        Ok(0)
    }
    async fn record(&self, _: &ExternalAction) -> Result<(), Report> {
        Ok(())
    }
    async fn external_actions(&self, _: BotId, _: u16) -> Result<Vec<ExternalAction>, Report> {
        Ok(Vec::new())
    }
    async fn drafts(&self, _: Uuid) -> Result<Vec<ExternalAction>, Report> {
        Ok(Vec::new())
    }
}

async fn send(token: &str, code: bool, method: &str, path: &str, body: &str) -> StatusCode {
    let app: Router = action_modes_router(ActionModesRouterState::new(
        Arc::new(ActionModes::new(OneBot, Arc::new(Idle), Arc::new(Idle))),
        RoxAuthorizationState::new(Arc::new(Accounts)),
    ));
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/bots/{BOT}/{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json");
    if code {
        request = request.header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1");
    }
    app.oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap()
        .status()
}

/// What lets a bot do more, takes a permission back or approves needs the
/// owner's own session: a token signed for an agent, one that names nobody,
/// and code running with the session itself are all refused.
#[tokio::test]
async fn only_the_owners_own_session_widens_approves_or_takes_back() {
    let approve = format!("action-requests/{}", Uuid::from_u128(5));
    let grant = format!("action-grants/{}", Uuid::from_u128(6));
    for (method, path, body) in [
        ("PUT", "action-modes/send_email", r#"{"mode":"do_it"}"#),
        ("POST", approve.as_str(), r#"{"answer":"approve"}"#),
        ("DELETE", grant.as_str(), ""),
    ] {
        for (token, code, expected) in [
            ("person", false, StatusCode::NO_CONTENT),
            ("person", true, StatusCode::FORBIDDEN),
            ("agent", false, StatusCode::FORBIDDEN),
            ("key", false, StatusCode::FORBIDDEN),
            ("stranger", false, StatusCode::NOT_FOUND),
        ] {
            assert_eq!(
                send(token, code, method, path, body).await,
                expected,
                "{method} {path} as {token}, code {code}"
            );
        }
    }
}

#[tokio::test]
async fn a_program_reads_narrows_and_declines() {
    let deny = format!("action-requests/{}", Uuid::from_u128(5));
    for (method, path, body, expected) in [
        ("GET", "action-modes", "", StatusCode::OK),
        ("GET", "action-grants", "", StatusCode::OK),
        ("GET", "action-requests", "", StatusCode::OK),
        ("GET", "external-actions", "", StatusCode::OK),
        (
            "PUT",
            "action-modes/read",
            r#"{"mode":"hand_over"}"#,
            StatusCode::NO_CONTENT,
        ),
        (
            "POST",
            deny.as_str(),
            r#"{"answer":"deny"}"#,
            StatusCode::NO_CONTENT,
        ),
    ] {
        assert_eq!(
            send("agent", true, method, path, body).await,
            expected,
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn an_approval_a_day_late_is_gone() {
    let path = format!("action-requests/{LATE}");
    assert_eq!(
        send("person", false, "POST", &path, r#"{"answer":"approve"}"#).await,
        StatusCode::GONE
    );
}
