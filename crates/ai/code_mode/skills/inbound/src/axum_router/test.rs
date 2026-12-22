use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use bot_id::BotId;
use bots_core::{
    ports::BotError,
    proposals::{
        BotCaller, BotProposal, BotProposals, PROPOSED_NOT_APPLIED, ProposalStatus,
        ProposeBotChangeRequest,
    },
};
use chrono::{TimeZone, Utc};
use model_user::UserContext;
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use {
    rox_authorization_core::models::BotActingUserClaims,
    rox_authorization_core::models::BotAuthentication, rox_authorization_core::models::BotScope,
    rox_authorization_core::models::CredentialOrigin,
    rox_authorization_core::models::InternalIdentityClaims,
    rox_authorization_core::models::RoxAuthorizationError,
    rox_authorization_core::models::RoxUserAuthentication,
    rox_authorization_core::models::ValidatedCredential,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationState,
};

use super::{SkillRouterState, skills_router};
use skills_core::model::{
    BotSkill, SkillContent, SkillError, SkillMatchType, SkillSetCaller, SkillSetError, SkillSummary,
};
use skills_core::ports::{BotSkillSetService, SkillService};

const USER_ID: &str = "macro|skills-router@example.com";
const DEPLOY_SKILL: Uuid = uuid::uuid!("0190b6a5-6a40-7c4e-8b1e-2f6d1f0a9c11");

#[derive(Debug, PartialEq)]
enum Call {
    List(String),
    Search(String, String, SkillMatchType),
    Read(String, Uuid),
    ForBot(BotId),
    Set(SkillSetCaller, BotId, Uuid, bool),
}

/// The user's skills; [`BotId::TEST_A`], their only bot, has the deploy skill
/// off.
#[derive(Clone, Default)]
struct FakeSkills {
    calls: Arc<Mutex<Vec<Call>>>,
    acting: Option<BotId>,
}

impl BotSkillSetService for FakeSkills {
    fn for_bot(&self, bot: BotId) -> Self {
        self.calls.lock().unwrap().push(Call::ForBot(bot));
        Self {
            calls: self.calls.clone(),
            acting: Some(bot),
        }
    }

    async fn skill_set(
        &self,
        _: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<Vec<BotSkill>, SkillSetError> {
        if bot != BotId::TEST_A {
            return Err(SkillSetError::BotNotFound);
        }
        Ok(vec![deploy_entry(false)])
    }

    async fn set_skill(
        &self,
        _: &RoxUserIdStr<'_>,
        caller: SkillSetCaller,
        bot_id: BotId,
        skill_id: Uuid,
        enabled: bool,
    ) -> Result<BotSkill, SkillSetError> {
        self.calls
            .lock()
            .unwrap()
            .push(Call::Set(caller, bot_id, skill_id, enabled));
        if enabled && caller == SkillSetCaller::Program {
            return Err(SkillSetError::EnableNeedsOwner { bot_id, skill_id });
        }
        Ok(deploy_entry(enabled))
    }
}

fn deploy_entry(enabled: bool) -> BotSkill {
    BotSkill {
        skill_id: DEPLOY_SKILL,
        enabled,
        updated_at: Utc.with_ymd_and_hms(2026, 11, 1, 9, 30, 0).unwrap(),
    }
}

fn deploy_skill() -> SkillSummary {
    SkillSummary {
        document_id: DEPLOY_SKILL,
        name: "Deploy checklist".to_owned(),
        description: Some("Use when deploying a service".to_owned()),
        updated_at: Some(Utc.with_ymd_and_hms(2026, 11, 1, 9, 30, 0).unwrap()),
    }
}

fn catch_me_up() -> &'static system_skills::SystemSkill {
    &system_skills::catch_me_up::SKILL
}

impl SkillService for FakeSkills {
    async fn read_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: Uuid,
    ) -> Result<SkillContent, SkillError> {
        self.calls
            .lock()
            .unwrap()
            .push(Call::Read(user_id.as_ref().to_owned(), document_id));
        if document_id == catch_me_up().id() {
            return Ok(SkillContent {
                document_id,
                name: catch_me_up().name.to_owned(),
                content: "Summarize what changed.".to_owned(),
            });
        }
        if document_id == DEPLOY_SKILL {
            if self.acting == Some(BotId::TEST_A) {
                return Err(SkillError::TurnedOff);
            }
            return Ok(SkillContent {
                document_id,
                name: "Deploy checklist".to_owned(),
                content: "1. Run the tests.".to_owned(),
            });
        }
        Err(SkillError::AccessDenied(
            entity_access_core::models::AccessError::Unauthorized,
        ))
    }

    async fn search_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        query: &str,
        match_type: SkillMatchType,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        self.calls.lock().unwrap().push(Call::Search(
            user_id.as_ref().to_owned(),
            query.to_owned(),
            match_type,
        ));
        if query.trim().is_empty() {
            return Err(SkillError::InvalidRequest(
                "query must not be empty".to_owned(),
            ));
        }
        Ok(vec![deploy_skill()])
    }

    async fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        self.calls
            .lock()
            .unwrap()
            .push(Call::List(user_id.as_ref().to_owned()));
        Ok(vec![
            deploy_skill(),
            SkillSummary {
                document_id: catch_me_up().id(),
                name: catch_me_up().name.to_owned(),
                description: None,
                updated_at: None,
            },
        ])
    }

    async fn list_routable_skills(
        &self,
        _user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        unreachable!("routing is not served over HTTP")
    }
}

/// Proposes whatever it is asked to.
struct FakeProposals;

#[async_trait::async_trait]
impl BotProposals for FakeProposals {
    async fn propose(
        &self,
        user: RoxUserIdStr<'static>,
        proposed_by: Option<BotId>,
        bot_id: BotId,
        request: ProposeBotChangeRequest,
    ) -> Result<BotProposal, BotError> {
        assert_eq!(user.as_ref(), USER_ID);
        Ok(BotProposal {
            id: Uuid::nil(),
            bot_id: Some(bot_id),
            proposed_by,
            change: request.into(),
            previous: None,
            subject: None,
            status: ProposalStatus::Pending,
            created_at: Utc::now(),
            expires_at: Utc::now(),
        })
    }

    async fn pending(
        &self,
        _: RoxUserIdStr<'static>,
        _: Option<BotId>,
    ) -> Result<Vec<BotProposal>, BotError> {
        unreachable!("skill routes only propose")
    }

    async fn apply(
        &self,
        _: RoxUserIdStr<'static>,
        _: BotCaller,
        _: Uuid,
    ) -> Result<BotProposal, BotError> {
        unreachable!("skill routes only propose")
    }

    async fn reject(
        &self,
        _: RoxUserIdStr<'static>,
        _: BotCaller,
        _: Uuid,
    ) -> Result<BotProposal, BotError> {
        unreachable!("skill routes only propose")
    }
}

#[derive(Clone, Default)]
struct FakeAuthorization;

impl RoxAuthorizationService for FakeAuthorization {
    async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        match jwt {
            "valid" => Ok(UserContext {
                user_id: USER_ID.to_owned(),
                ..UserContext::default()
            }),
            _ => Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
        }
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        // "agent" is a token signed for the user's bot.
        if jwt == "agent" {
            let mut credential = ValidatedCredential::session(self.authorize("valid").await?);
            credential.origin = CredentialOrigin::RoxApiJwt;
            credential.identity.agent_id = Some(BotId::TEST_A);
            return Ok(credential);
        }
        // "key" is a token of the user's that names no program.
        if jwt == "key" {
            let mut credential = ValidatedCredential::session(self.authorize("valid").await?);
            credential.origin = CredentialOrigin::RoxApiJwt;
            return Ok(credential);
        }
        self.authorize(jwt).await.map(ValidatedCredential::session)
    }

    /// The user's bot, signed in with its own credential.
    async fn authorize_bot(
        &self,
        _: &str,
        bot_scope: BotScope,
        _: Option<BotActingUserClaims>,
    ) -> Result<BotAuthentication, Report<RoxAuthorizationError>> {
        Ok(BotAuthentication {
            bot_id: BotId::TEST_A,
            token_id: Uuid::from_u128(1),
            bot_scope,
            team_id: None,
            acting_user: Some(RoxUserAuthentication {
                origin: CredentialOrigin::Bot,
                agent_id: None,
                agent_via: None,
                routine_id: None,
                artifact_id: None,
                rox_user_id: RoxUserIdStr::try_from(USER_ID.to_owned()).unwrap(),
                user_context: UserContext::default(),
            }),
        })
    }

    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

fn router(skills: Arc<FakeSkills>) -> Router {
    skills_router::<_, _, ()>(
        SkillRouterState::new(
            skills,
            RoxAuthorizationState::new(Arc::new(FakeAuthorization)),
        )
        .with_proposals(Arc::new(FakeProposals)),
    )
}

fn get(uri: &str, authorization: Option<&str>) -> Request<Body> {
    let mut request = Request::builder().method("GET").uri(uri);
    if let Some(token) = authorization {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    request.body(Body::empty()).unwrap()
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn listing_returns_user_and_built_in_skills() {
    let skills = Arc::new(FakeSkills::default());
    let response = router(skills.clone())
        .oneshot(get("/skills", Some("valid")))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({ "skills": [
            {
                "id": "0190b6a5-6a40-7c4e-8b1e-2f6d1f0a9c11",
                "name": "Deploy checklist",
                "description": "Use when deploying a service",
                "updatedAt": "2026-11-01T09:30:00Z",
                "builtIn": false
            },
            {
                "id": catch_me_up().id().to_string(),
                "name": catch_me_up().name,
                "builtIn": true
            }
        ] })
    );
    assert_eq!(
        *skills.calls.lock().unwrap(),
        vec![Call::List(USER_ID.to_owned())]
    );
}

#[tokio::test]
async fn a_query_searches_by_name_with_the_given_match_type() {
    let skills = Arc::new(FakeSkills::default());
    let app = router(skills.clone());

    let partial = app
        .clone()
        .oneshot(get("/skills?query=deplo", Some("valid")))
        .await
        .unwrap();
    assert_eq!(partial.status(), StatusCode::OK);
    assert_eq!(
        json_body(partial).await["skills"][0]["name"],
        json!("Deploy checklist")
    );

    let exact = app
        .oneshot(get("/skills?query=deploy&matchType=exact", Some("valid")))
        .await
        .unwrap();
    assert_eq!(exact.status(), StatusCode::OK);

    assert_eq!(
        *skills.calls.lock().unwrap(),
        vec![
            Call::Search(
                USER_ID.to_owned(),
                "deplo".to_owned(),
                SkillMatchType::Partial
            ),
            Call::Search(
                USER_ID.to_owned(),
                "deploy".to_owned(),
                SkillMatchType::Exact
            ),
        ]
    );
}

#[tokio::test]
async fn a_blank_query_is_a_bad_request() {
    let response = router(Arc::new(FakeSkills::default()))
        .oneshot(get("/skills?query=%20", Some("valid")))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        json_body(response).await,
        json!({ "error": "query must not be empty", "code": "invalid_request" })
    );
}

#[tokio::test]
async fn reading_returns_a_built_in_skills_instructions() {
    let skills = Arc::new(FakeSkills::default());
    let id = catch_me_up().id();
    let response = router(skills.clone())
        .oneshot(get(&format!("/skills/{id}"), Some("valid")))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({
            "id": id.to_string(),
            "name": catch_me_up().name,
            "content": "Summarize what changed.",
            "builtIn": true
        })
    );
    assert_eq!(
        *skills.calls.lock().unwrap(),
        vec![Call::Read(USER_ID.to_owned(), id)]
    );
}

#[tokio::test]
async fn reading_returns_a_skill_documents_instructions() {
    let response = router(Arc::new(FakeSkills::default()))
        .oneshot(get(&format!("/skills/{DEPLOY_SKILL}"), Some("valid")))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({
            "id": DEPLOY_SKILL.to_string(),
            "name": "Deploy checklist",
            "content": "1. Run the tests.",
            "builtIn": false
        })
    );
}

#[tokio::test]
async fn reading_a_skill_the_caller_cannot_view_is_not_found() {
    let response = router(Arc::new(FakeSkills::default()))
        .oneshot(get(&format!("/skills/{}", Uuid::nil()), Some("valid")))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        json_body(response).await,
        json!({ "error": "skill not found or access denied", "code": "skill_not_found" })
    );
}

#[tokio::test]
async fn unauthenticated_requests_do_no_work() {
    let skills = Arc::new(FakeSkills::default());
    let app = router(skills.clone());

    for token in [None, Some("forged")] {
        for uri in ["/skills".to_owned(), format!("/skills/{DEPLOY_SKILL}")] {
            let response = app.clone().oneshot(get(&uri, token)).await.unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
    }

    assert!(skills.calls.lock().unwrap().is_empty());
}

/// A request with the credential each kind of bot program uses.
fn as_bot(method: &str, uri: &str, own_credential: bool, body: &Value) -> Request<Body> {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    let request = if own_credential {
        request
            .header(rox_authorization_inbound::BOT_TOKEN_HEADER, "token")
            .header(rox_authorization_inbound::BOT_SCOPE_HEADER, "user")
            .header(
                rox_authorization_inbound::BOT_FOR_MACRO_USER_ID_HEADER,
                USER_ID,
            )
    } else {
        request.header(header::AUTHORIZATION, "Bearer agent")
    };
    request.body(Body::from(body.to_string())).unwrap()
}

fn set_deploy_skill(enabled: bool) -> (String, Value) {
    (
        format!("/bots/{}/skills/{DEPLOY_SKILL}", BotId::TEST_A.as_uuid()),
        json!({ "enabled": enabled }),
    )
}

#[tokio::test]
async fn a_bots_requests_use_that_bots_skills() {
    for own_credential in [false, true] {
        let skills = Arc::new(FakeSkills::default());
        let app = router(skills.clone());
        // Naming another bot in the request changes nothing.
        let other = BotId::TEST_B.as_uuid();

        let listed = app
            .clone()
            .oneshot(as_bot(
                "GET",
                &format!("/skills?botId={other}"),
                own_credential,
                &Value::Null,
            ))
            .await
            .unwrap();
        let read = app
            .oneshot(as_bot(
                "GET",
                &format!("/skills/{DEPLOY_SKILL}?botId={other}"),
                own_credential,
                &Value::Null,
            ))
            .await
            .unwrap();

        assert_eq!(listed.status(), StatusCode::OK);
        assert_eq!(read.status(), StatusCode::FORBIDDEN);
        assert_eq!(json_body(read).await["code"], "skill_turned_off");
        let calls = skills.calls.lock().unwrap();
        assert_eq!(calls[0], Call::ForBot(BotId::TEST_A));
        assert_eq!(calls[2], Call::ForBot(BotId::TEST_A));
    }
}

#[tokio::test]
async fn the_owner_reads_and_changes_a_bots_skill_set() {
    let skills = Arc::new(FakeSkills::default());
    let app = router(skills.clone());
    let (uri, body) = set_deploy_skill(true);

    let set = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(&uri)
                .header(header::AUTHORIZATION, "Bearer valid")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let listed = app
        .clone()
        .oneshot(get(
            &format!("/bots/{}/skills", BotId::TEST_A.as_uuid()),
            Some("valid"),
        ))
        .await
        .unwrap();
    let not_owned = app
        .oneshot(get(
            &format!("/bots/{}/skills", BotId::TEST_B.as_uuid()),
            Some("valid"),
        ))
        .await
        .unwrap();

    assert_eq!(set.status(), StatusCode::OK);
    assert_eq!(json_body(set).await["enabled"], true);
    assert_eq!(
        *skills.calls.lock().unwrap(),
        [Call::Set(
            SkillSetCaller::Owner,
            BotId::TEST_A,
            DEPLOY_SKILL,
            true
        )]
    );
    assert_eq!(
        json_body(listed).await,
        json!({ "skills": [{
            "skillId": DEPLOY_SKILL,
            "enabled": false,
            "updatedAt": "2026-11-01T09:30:00Z"
        }] })
    );
    assert_eq!(not_owned.status(), StatusCode::NOT_FOUND);
    assert_eq!(json_body(not_owned).await["code"], "bot_not_found");
}

#[tokio::test]
async fn a_program_turns_skills_off_but_needs_the_owner_to_turn_them_on() {
    let api_key = |enabled| {
        let (uri, body) = set_deploy_skill(enabled);
        Request::builder()
            .method("PUT")
            .uri(uri)
            .header(header::AUTHORIZATION, "Bearer key")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let code_mode = |enabled| {
        let (uri, body) = set_deploy_skill(enabled);
        Request::builder()
            .method("PUT")
            .uri(uri)
            .header(header::AUTHORIZATION, "Bearer valid")
            .header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let bot = |own_credential, enabled| {
        let (uri, body) = set_deploy_skill(enabled);
        as_bot("PUT", &uri, own_credential, &body)
    };
    let acting = json!(BotId::TEST_A);
    let programs: [(Request<Body>, Request<Body>, Value); 4] = [
        (api_key(false), api_key(true), Value::Null),
        (code_mode(false), code_mode(true), Value::Null),
        (bot(false, false), bot(false, true), acting.clone()),
        (bot(true, false), bot(true, true), acting),
    ];

    for (off, on, proposed_by) in programs {
        let app = router(Arc::new(FakeSkills::default()));

        let off = app.clone().oneshot(off).await.unwrap();
        let on = app.oneshot(on).await.unwrap();

        assert_eq!(off.status(), StatusCode::OK);
        assert_eq!(on.status(), StatusCode::FORBIDDEN);
        let on = json_body(on).await;
        assert_eq!(on["message"], PROPOSED_NOT_APPLIED);
        assert_eq!(on["proposal"]["change"]["kind"], "enable_skill");
        assert_eq!(on["proposal"]["change"]["skill_id"], json!(DEPLOY_SKILL));
        assert_eq!(on["proposal"]["bot_id"], json!(BotId::TEST_A));
        assert_eq!(on["proposal"]["proposed_by"], proposed_by);
    }
}
