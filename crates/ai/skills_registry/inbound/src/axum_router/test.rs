use std::sync::Arc;

use agent_attribution::{
    context::{Attribution, scope_attribution},
    scope::SessionScope,
};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header::AUTHORIZATION, header::CONTENT_TYPE},
};
use http_body_util::BodyExt as _;
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::{
    models::{InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::RoxAuthorizationState;
use serde_json::{Value, json};
use tower::ServiceExt as _;
use uuid::Uuid;

use bot_id::BotId;
use skills_core::service::test::FakeSkillSets;
use skills_registry_core::{
    models::SkillBindingTargetKind, service::SkillsRegistryServiceImpl,
    starter_catalog::builtin_starter_skills, testing::InMemorySkillsRepo,
};

use super::{SkillsRegistryRouterState, skills_registry_router};

const TOKEN_USER_A: &str = "skills-test-token-a";
/// Signed for user A's bot [`BotId::TEST_A`].
const TOKEN_BOT_OF_A: &str = "skills-test-token-bot-of-a";
const USER_A: &str = "macro|skills-router-a@rox.one";

#[derive(Clone, Default)]
struct FakeAuthorizationService;

impl RoxAuthorizationService for FakeAuthorizationService {
    async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        if jwt == TOKEN_USER_A {
            Ok(UserContext {
                user_id: USER_A.to_string(),
                fusion_user_id: "fusion-skills-a".to_string(),
                organization_id: None,
                permissions: None,
            })
        } else {
            Err(Report::new(RoxAuthorizationError::InvalidCredentials))
        }
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        if jwt == TOKEN_BOT_OF_A {
            let mut credential = ValidatedCredential::session(self.authorize(TOKEN_USER_A).await?);
            credential.identity.agent_id = Some(BotId::TEST_A);
            return Ok(credential);
        }
        self.authorize(jwt).await.map(ValidatedCredential::session)
    }

    async fn authorize_internal(
        &self,
        _provided_key: &str,
        _claims: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

fn build_test_router() -> axum::Router {
    router_with(FakeSkillSets::empty())
}

fn router_with(sets: Arc<FakeSkillSets>) -> axum::Router {
    let repo = InMemorySkillsRepo::default();
    repo.add_binding_target(USER_A, SkillBindingTargetKind::Agent, "agent-alpha");
    let svc = Arc::new(SkillsRegistryServiceImpl::new(repo, sets));
    let auth_state = RoxAuthorizationState::new(Arc::new(FakeAuthorizationService));
    skills_registry_router(SkillsRegistryRouterState::new(svc, auth_state))
}

async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    auth: bool,
    payload: Option<Value>,
) -> (StatusCode, Value) {
    send_as(app, method, uri, auth.then_some(TOKEN_USER_A), payload).await
}

async fn send_as(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    payload: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = if let Some(json_body) = payload {
        builder = builder.header(CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&json_body).unwrap())
    } else {
        Body::empty()
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

#[tokio::test]
async fn http_router_exercises_crud_fork_toggle_bindings_and_durable_sessions() {
    let app = build_test_router();

    // Unauthenticated requests are rejected with 401.
    let (unauth_status, _) = send_json(&app, Method::GET, "/skills", false, None).await;
    assert_eq!(unauth_status, StatusCode::UNAUTHORIZED);

    // 1. List starter skills.
    let (status, list_body) = send_json(&app, Method::GET, "/skills", true, None).await;
    assert_eq!(status, StatusCode::OK);
    let items = list_body["items"].as_array().expect("items array");
    assert_eq!(items.len(), builtin_starter_skills().len());
    let starter_id = items[0]["id"].as_str().unwrap().to_string();

    // 2. Fork starter skill via POST /skills.
    let (status, forked) = send_json(
        &app,
        Method::POST,
        "/skills",
        true,
        Some(json!({
            "forkFromSkillId": starter_id,
            "title": "Custom Forked Research"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let forked_id = forked["id"].as_str().unwrap().to_string();
    assert_eq!(forked["scopeKind"], "personal");
    assert_eq!(forked["latestRevisionNumber"], 1);

    // 3. PATCH /skills/{id} publishes revision 2 without mutating revision 1.
    let (status, updated) = send_json(
        &app,
        Method::PATCH,
        &format!("/skills/{forked_id}"),
        true,
        Some(json!({
            "markdownBody": "# Updated Fork\nNew instructions for revision 2."
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["latestRevisionNumber"], 2);
    assert_eq!(updated["revisions"].as_array().unwrap().len(), 2);
    let rev2_sha = updated["latestContentSha256"].as_str().unwrap().to_string();

    // 4. Bind to an agent with verified SHA-256 digest.
    let (status, binding) = send_json(
        &app,
        Method::POST,
        "/bindings",
        true,
        Some(json!({
            "targetKind": "agent",
            "targetId": "agent-alpha",
            "skillId": forked_id,
            "expectedSha256": rev2_sha,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let binding_id = binding["id"].as_str().unwrap().to_string();
    assert_eq!(binding["pinnedRevisionNumber"], 2);

    let (status, bindings_list) = send_json(
        &app,
        Method::GET,
        "/bindings?targetKind=agent&targetId=agent-alpha",
        true,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bindings_list["items"].as_array().unwrap().len(), 1);

    // 5. Session load -> runtime toggle off -> unload.
    let (status, loaded_session) = send_json(
        &app,
        Method::POST,
        "/sessions/sess-42/load",
        true,
        Some(json!({ "skillId": forked_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        loaded_session["effectiveSkills"].as_array().unwrap().len(),
        1
    );

    let (status, toggled) = send_json(
        &app,
        Method::POST,
        &format!("/skills/{forked_id}/toggle"),
        true,
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(toggled["enabled"], false);

    let (status, session_after_toggle) =
        send_json(&app, Method::GET, "/sessions/sess-42", true, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        session_after_toggle["loadedSkills"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        session_after_toggle["effectiveSkills"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let (status, session_after_unload) = send_json(
        &app,
        Method::POST,
        "/sessions/sess-42/unload",
        true,
        Some(json!({ "skillId": forked_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        session_after_unload["loadedSkills"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    // 6. Delete binding & archive personal skill.
    let (status, del_binding) = send_json(
        &app,
        Method::DELETE,
        &format!("/bindings/{binding_id}"),
        true,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(del_binding["deleted"], true);

    let (status, archived) = send_json(
        &app,
        Method::DELETE,
        &format!("/skills/{forked_id}"),
        true,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(archived["skillId"], forked_id);
}

#[tokio::test]
async fn refuses_team_sharing_mutations_under_no_send_session_scope() {
    let app = build_test_router();
    let team_id = Uuid::now_v7();
    let attribution = Attribution {
        scope: Some(SessionScope::NoSend),
        ..Attribution::default()
    };

    let (status, _) = scope_attribution(
        attribution,
        send_json(
            &app,
            Method::POST,
            "/skills",
            true,
            Some(json!({
                "scopeKind": "team",
                "ownerTeamId": team_id,
                "title": "Shared Team Skill",
                "markdownBody": "# Shared\nBody"
            })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[test]
fn openapi_spec_exposes_all_skills_v1_operations() {
    use utoipa::OpenApi as _;

    let doc = super::SkillsRegistryApi::openapi();
    assert!(doc.paths.paths.contains_key("/skills/v1/skills"));
    assert!(doc.paths.paths.contains_key("/skills/v1/skills/{skill_id}"));
    assert!(
        doc.paths
            .paths
            .contains_key("/skills/v1/skills/{skill_id}/toggle")
    );
    assert!(doc.paths.paths.contains_key("/skills/v1/bindings"));
    assert!(
        doc.paths
            .paths
            .contains_key("/skills/v1/bindings/{binding_id}")
    );
    assert!(
        doc.paths
            .paths
            .contains_key("/skills/v1/sessions/{session_id}")
    );
    assert!(
        doc.paths
            .paths
            .contains_key("/skills/v1/sessions/{session_id}/load")
    );
    assert!(
        doc.paths
            .paths
            .contains_key("/skills/v1/sessions/{session_id}/unload")
    );

    if let Ok(out_path) = std::env::var("DUMP_SKILLS_OPENAPI_TO") {
        let json = doc.to_pretty_json().expect("serialize skills openapi");
        std::fs::write(&out_path, format!("{json}\n")).expect("write skills openapi");
    }
}

#[tokio::test]
async fn a_bots_request_gets_no_skill_turned_off_for_it() {
    let off = builtin_starter_skills()[0].clone();
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    sets.store(BotId::TEST_A, off.skill_id, false);
    let app = router_with(sets);
    let skill = format!("/skills/{}", off.skill_id);
    let all = builtin_starter_skills().len();

    for (token, listed, read) in [
        (TOKEN_BOT_OF_A, all - 1, StatusCode::FORBIDDEN),
        (TOKEN_USER_A, all, StatusCode::OK),
    ] {
        let (_, list) = send_as(&app, Method::GET, "/skills", Some(token), None).await;
        let (status, _) = send_as(&app, Method::GET, &skill, Some(token), None).await;
        let (loaded, _) = send_as(
            &app,
            Method::POST,
            "/sessions/session-1/load",
            Some(token),
            Some(json!({ "slug": off.slug })),
        )
        .await;
        assert_eq!(list["items"].as_array().unwrap().len(), listed);
        assert_eq!(status, read);
        assert_eq!(loaded, read);
    }
}
