use super::*;
use crate::{
    domain::agent::{DirectoryAgent, test::vault},
    inbound::router::test::Authorization,
};
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use std::sync::atomic::Ordering;
use tower::ServiceExt;

const PATH: &str = "/teams/00000000-0000-0000-0000-00000000007e/items/00000000-0000-0000-0000-000000000001/disclose";
/// The fake authorization's user for every non-agent token, including "key".
const KEY_USER: &str = "macro|synthetic@example.test";

async fn send(
    app: Router,
    token: &str,
    wake: Option<&str>,
    body: &'static str,
) -> (StatusCode, serde_json::Value, Option<String>) {
    let mut request = Request::post(PATH)
        .header("authorization", format!("Bearer {token}"))
        .header("x-macro-passwords", "1")
        .header("content-type", "application/json");
    if let Some(wake) = wake {
        request = request.header(WAKE_HEADER, wake);
    }
    let response = app
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let cache = response
        .headers()
        .get(CACHE_CONTROL)
        .map(|value| value.to_str().unwrap().to_owned());
    let bytes = to_bytes(response.into_body(), 1 << 16).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap(), cache)
}

fn app(vault: crate::domain::agent::test::Vault) -> Router {
    agent_router(AgentRouterState {
        service: Arc::new(vault.service),
        authorization: MacroAuthorizationState::new(Arc::new(Authorization)),
    })
}

#[tokio::test]
async fn flags_off_masks_malformed_bodies_and_wake_as_not_found() {
    let vault = vault();
    vault.availability.enabled.store(false, Ordering::SeqCst);
    let directory = vault.directory.clone();
    let (status, body, cache) = send(app(vault), "key", None, "{not json").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, serde_json::json!({"code": "not_found"}));
    assert_eq!(cache.as_deref(), Some("private, no-store"));
    assert_eq!(directory.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn only_user_api_keys_reach_agent_routes() {
    for token in ["session", "api", "agent", "internal"] {
        let (status, body, _) = send(app(vault()), token, None, "{}").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token}");
        assert_eq!(body, serde_json::json!({"code": "unauthorized"}));
    }
}

#[tokio::test]
async fn typed_failures_keep_their_codes() {
    // The directory knows a different agent than the key's user.
    let (status, body, _) = send(app(vault()), "key", None, "{}").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, serde_json::json!({"code": "invalid_agent"}));

    // An admitted key with a bad wake keeps its specific 400 code.
    let admitted = vault();
    *admitted.directory.agent.lock().unwrap() = Some(DirectoryAgent {
        agent_user_id: macro_user_id::user_id::MacroUserIdStr::parse_from_str(KEY_USER)
            .unwrap()
            .into_owned(),
        team_id: TeamId(Uuid::from_u128(0x7e)),
        owner_user_id: macro_user_id::user_id::MacroUserIdStr::parse_from_str(KEY_USER)
            .unwrap()
            .into_owned(),
        enabled: true,
        computer_live: true,
    });
    let (status, body, _) = send(app(admitted), "key", Some("not-a-uuid"), "{}").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body,
        serde_json::json!({"code": "invalid_session_attribution"})
    );
}

async fn json(app: Router, request: Request<Body>) -> (StatusCode, serde_json::Value) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 16).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn flags_off_masks_an_oversized_body_as_not_found() {
    let vault = vault();
    vault.availability.enabled.store(false, Ordering::SeqCst);
    let request = Request::post(PATH)
        .header("authorization", "Bearer key")
        .header("x-macro-passwords", "1")
        .header("content-type", "application/json")
        .body(Body::from(vec![b' '; BODY_LIMIT + 1]))
        .unwrap();
    let (status, body) = json(app(vault), request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, serde_json::json!({"code": "not_found"}));
}

#[tokio::test]
async fn a_missing_csrf_header_is_a_typed_forbidden() {
    let request = Request::post(PATH)
        .header("authorization", "Bearer key")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let (status, body) = json(app(vault()), request).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, serde_json::json!({"code": "forbidden"}));
}

// Local composition turns the agent vault key on and wires `NoAgents`. The key
// alone must not produce an agent catalogue.
#[tokio::test]
async fn local_flags_with_the_composed_directory_expose_no_agent_catalogue() {
    use crate::outbound::{
        agent_directory::NoAgents,
        availability::{LocalPasswordsFlags, PasswordAvailability},
    };
    let mut fixture = vault();
    fixture.service.directory = Arc::new(NoAgents);
    fixture.service.availability = Arc::new(PasswordAvailability {
        flags: LocalPasswordsFlags,
        provider_configured: true,
    });
    // A team-shared item that an admitted agent would find.
    let team = TeamId(Uuid::from_u128(0x7e));
    let item = ItemId(Uuid::from_u128(1));
    let now = chrono::Utc::now();
    let record: crate::domain::models::Record = serde_json::from_value(serde_json::json!({
        "user_id": "macro|human@example.test",
        "grants": [{"kind": "team", "id": team.0.to_string(), "permission": "edit"}],
        "deleting": false, "revision": 1, "totp_key_id": null,
        "metadata": {"id": item, "teamId": team, "name": "Shared login", "kind": "login",
            "url": null, "folderId": null, "favorite": false, "version": 1, "hasTotp": false,
            "shared": true, "shareCount": 1, "createdAt": now, "updatedAt": now, "lastUsedAt": null}
    }))
    .unwrap();
    fixture.items.records.lock().unwrap().insert(item.0, record);
    let items = fixture.items.clone();
    let agents = fixture.agents.clone();
    let provider = fixture.provider.clone();

    let search = Request::get("/teams/00000000-0000-0000-0000-00000000007e/items")
        .header("authorization", "Bearer key")
        .header(WAKE_HEADER, Uuid::now_v7().to_string())
        .body(Body::empty())
        .unwrap();
    let (status, body) = json(app(fixture), search).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, serde_json::json!({"code": "invalid_agent"}));
    assert_eq!(items.calls.load(Ordering::SeqCst), 0);
    assert_eq!(agents.calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
}

// A flag outage closes the agent API and the agent review routes. It must not
// close the human vault, which reads no flag.
#[tokio::test]
async fn a_failed_flag_load_closes_the_agent_surface_and_keeps_the_human_vault_open() {
    use crate::{
        domain::service::PasswordService,
        inbound::router::{PasswordRouterState, router},
        outbound::availability::PasswordAvailability,
    };
    struct FailingFlags;
    impl feature_flags::FeatureFlags for FailingFlags {
        async fn load(
            &self,
            _: &MacroUserIdStr<'_>,
        ) -> Result<feature_flags::FlagSnapshot, rootcause::Report> {
            Err(rootcause::report!("synthetic flag load failure"))
        }
    }
    let mut fixture = vault();
    let availability = Arc::new(PasswordAvailability {
        flags: FailingFlags,
        provider_configured: true,
    });
    let team = TeamId(Uuid::from_u128(0x7e));
    fixture
        .items
        .memberships
        .lock()
        .unwrap()
        .insert(KEY_USER.into(), vec![team]);
    let human = Arc::new(PasswordService {
        repository: fixture.items.clone(),
        provider: fixture.provider.clone(),
        availability: availability.clone(),
    });
    fixture.service.vault = human.clone();
    fixture.service.availability = availability;
    let directory = fixture.directory.clone();
    let service = Arc::new(fixture.service);
    let authorization = MacroAuthorizationState::new(Arc::new(Authorization));
    let humans: Router = router(PasswordRouterState {
        service: human,
        authorization: authorization.clone(),
    })
    .merge(review_router(AgentRouterState {
        service: service.clone(),
        authorization: authorization.clone(),
    }));
    let agents: Router = agent_router(AgentRouterState {
        service,
        authorization,
    });

    let session = |path: &str| {
        Request::get(path)
            .header("authorization", "Bearer session")
            .body(Body::empty())
            .unwrap()
    };
    let team_path = "/teams/00000000-0000-0000-0000-00000000007e";
    assert_eq!(
        json(humans.clone(), session("/teams")).await,
        (
            StatusCode::OK,
            serde_json::json!(["00000000-0000-0000-0000-00000000007e"])
        )
    );
    assert_eq!(
        json(humans.clone(), session(&format!("{team_path}/items"))).await,
        (StatusCode::OK, serde_json::json!([]))
    );
    assert_eq!(
        json(
            humans,
            session(&format!("{team_path}/agent-access-requests"))
        )
        .await,
        (
            StatusCode::NOT_FOUND,
            serde_json::json!({"code": "not_found"})
        )
    );

    let (status, body, _) = send(agents, "key", None, "{}").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, serde_json::json!({"code": "not_found"}));
    assert_eq!(directory.calls.load(Ordering::SeqCst), 0);
}
