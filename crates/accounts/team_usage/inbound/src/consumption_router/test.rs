use std::sync::Mutex;

use axum::{body::Body, http::Request};
use chrono::DateTime;
use entity_access_core::models::{
    AccessError, AccessLevel, BotAccessScope, BotId, CallChannelInfo, EntityAccessReceipt,
    EntityPermission, EntityType, RequiredPermission, TeamRole, UserTeamInfo,
};
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::models::{
    CredentialOrigin, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
};
use rox_user_id::{
    lowercased::Lowercase,
    user_id::{RoxUserId, RoxUserIdStr},
};
use team_usage_core::report::ReportRows;
use tower::ServiceExt;

use super::*;

const USER_ID: &str = "macro|owner@example.com";
const TEAM_ID: uuid::Uuid = uuid::Uuid::from_u128(42);
const DECEMBER: &str = "/consumption?from=2026-12-01&to=2026-12-28";

/// Keeps the team and days it was asked for.
#[derive(Default)]
struct FakeService(Mutex<Vec<(String, NaiveDate, NaiveDate)>>);

impl TeamConsumptionService for FakeService {
    async fn team_consumption(
        &self,
        team: EntityAccessReceipt<OwnerTeamRole>,
        period: ReportPeriod,
        now: DateTime<Utc>,
    ) -> Result<TeamConsumption, TeamConsumptionError> {
        self.0.lock().unwrap().push((
            team.entity().entity_id.to_string(),
            period.from(),
            period.to(),
        ));
        Ok(TeamConsumption::new(period, now, ReportRows::default()))
    }
}

/// `session` is a person's session. The others are the same person's
/// credentials in a program's hands.
#[derive(Clone)]
struct FakeAuthorization;

impl RoxAuthorizationService for FakeAuthorization {
    async fn authorize(&self, _: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        Ok(UserContext {
            user_id: USER_ID.to_owned(),
            fusion_user_id: "fusion-user-id".to_owned(),
            organization_id: None,
            permissions: None,
        })
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        let mut credential = ValidatedCredential::session(self.authorize(jwt).await?);
        match jwt {
            "session" => {}
            "agent" => {
                credential.origin = CredentialOrigin::RoxApiJwt;
                credential.identity.agent_id = Some(bot_id::ROX_AI_BOT_ID);
            }
            "sdk" => credential.origin = CredentialOrigin::RoxApiJwt,
            "key" => credential.origin = CredentialOrigin::UserApiKey,
            _ => return Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
        }
        Ok(credential)
    }

    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

/// The caller's only team is [`TEAM_ID`], where they have this role.
#[derive(Clone)]
struct FakeEntityAccessService(TeamRole);

impl EntityAccessService for FakeEntityAccessService {
    async fn generate_entity_access_receipt<T: RequiredPermission>(
        &self,
        _user_id: &RoxUserId<Lowercase<'_>>,
        _user_org_id: Option<i64>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<EntityAccessReceipt<T>, AccessError> {
        panic!("unexpected generate_entity_access_receipt call")
    }

    async fn generate_bot_entity_access_receipt<T: RequiredPermission>(
        &self,
        _bot_id: BotId,
        _scope: BotAccessScope,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<EntityAccessReceipt<T>, AccessError> {
        panic!("unexpected generate_bot_entity_access_receipt call")
    }

    async fn get_access_level(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<Option<AccessLevel>, AccessError> {
        panic!("unexpected get_access_level call")
    }

    async fn check_access(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
        _required_level: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        panic!("unexpected check_access call")
    }

    async fn check_public_access(
        &self,
        _entity_id: &str,
        _entity_type: EntityType,
        _required_level: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        panic!("unexpected check_public_access call")
    }

    async fn get_entity_permission(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
        _user_org_id: Option<i64>,
    ) -> Result<EntityPermission, AccessError> {
        panic!("unexpected get_entity_permission call")
    }

    async fn get_crm_entity_permission_with_team(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<(EntityPermission, uuid::Uuid, TeamRole), AccessError> {
        panic!("unexpected get_crm_entity_permission_with_team call")
    }

    async fn get_users_by_entity(
        &self,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<Vec<RoxUserIdStr<'static>>, AccessError> {
        panic!("unexpected get_users_by_entity call")
    }

    async fn get_call_channel(
        &self,
        _call_id: &uuid::Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        panic!("unexpected get_call_channel call")
    }

    async fn get_call_channel_by_channel_id(
        &self,
        _channel_id: &uuid::Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        panic!("unexpected get_call_channel_by_channel_id call")
    }

    async fn get_user_team(
        &self,
        _user_id: &RoxUserId<Lowercase<'_>>,
    ) -> Result<Option<UserTeamInfo>, AccessError> {
        Ok(Some(UserTeamInfo {
            team_id: TEAM_ID,
            role: self.0,
        }))
    }
}

/// The answer to a caller with `role` on their team, and what the service was
/// asked for.
async fn ask(
    role: TeamRole,
    request: axum::http::request::Builder,
) -> (Response, Vec<(String, NaiveDate, NaiveDate)>) {
    let service = Arc::new(FakeService::default());
    let router: Router = team_consumption_router(TeamConsumptionRouterState {
        service: service.clone(),
        entity_access_service: Arc::new(FakeEntityAccessService(role)),
        authorization_state: RoxAuthorizationState::new(Arc::new(FakeAuthorization)),
    });
    let response = router
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let asked = service.0.lock().unwrap().clone();
    (response, asked)
}

fn get_as(credential: &str, uri: &str) -> axum::http::request::Builder {
    Request::get(uri).header(header::AUTHORIZATION, format!("Bearer {credential}"))
}

#[tokio::test]
async fn the_owner_gets_their_own_team_for_the_days_they_chose() {
    let (response, asked) = ask(TeamRole::Owner, get_as("session", DECEMBER)).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let day = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
    assert_eq!(asked, [(TEAM_ID.to_string(), day(1), day(28))]);
}

#[tokio::test]
async fn a_team_named_in_the_request_changes_nothing() {
    let other = format!("{DECEMBER}&team_id={}", uuid::Uuid::from_u128(43));
    let (_, asked) = ask(TeamRole::Owner, get_as("session", &other)).await;

    assert_eq!(asked[0].0, TEAM_ID.to_string());
}

#[tokio::test]
async fn admins_members_and_strangers_are_refused() {
    for role in [TeamRole::Admin, TeamRole::Member] {
        let (response, asked) = ask(role, get_as("session", DECEMBER)).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{role:?}");
        assert!(asked.is_empty());
    }
    let (response, asked) = ask(TeamRole::Owner, Request::get(DECEMBER)).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(asked.is_empty());
}

#[tokio::test]
async fn a_program_with_the_owners_credential_is_refused() {
    let code_mode =
        get_as("session", DECEMBER).header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1");
    for (program, request) in [
        ("an agent", get_as("agent", DECEMBER)),
        ("an SDK or MCP client", get_as("sdk", DECEMBER)),
        ("an API key", get_as("key", DECEMBER)),
        ("code mode", code_mode),
    ] {
        let (response, asked) = ask(TeamRole::Owner, request).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{program}");
        assert!(asked.is_empty(), "{program}");
    }
}

#[tokio::test]
async fn a_period_that_makes_no_sense_is_refused() {
    for uri in [
        "/consumption",
        "/consumption?from=2026-12-02&to=2026-12-01",
        "/consumption?from=2024-01-01&to=2026-12-01",
        "/consumption?from=2026-02-30&to=2026-03-01",
        "/consumption?from=9999-01-01&to=9999-01-02",
    ] {
        let (response, asked) = ask(TeamRole::Owner, get_as("session", uri)).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{uri}");
        assert!(asked.is_empty(), "{uri}");
    }
}
