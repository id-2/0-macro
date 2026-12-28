use super::*;
use agent_object_access_core::{models::Grant, ports::Holdings};
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::models::{
    AuthorizedUserApiKey, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
};
use std::sync::Mutex;
use tower::ServiceExt;

const AGENT: &str = "macro|agent@example.test";
const OWNER: &str = "macro|owner@example.test";
const STRANGER: &str = "macro|stranger@example.test";

/// `key:<user>` is a user API key, `session:<user>` a session.
#[derive(Clone)]
struct Authorization;

impl RoxAuthorizationService for Authorization {
    async fn authorize(&self, token: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        let (_, user) = token
            .split_once(':')
            .ok_or_else(|| Report::new(RoxAuthorizationError::InvalidCredentials))?;
        Ok(UserContext {
            user_id: user.into(),
            fusion_user_id: "fixture".into(),
            permissions: None,
            organization_id: None,
        })
    }

    async fn authorize_identity(
        &self,
        token: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        let mut credential = ValidatedCredential::session(self.authorize(token).await?);
        credential.origin = match token.split_once(':').map(|(kind, _)| kind) {
            Some("session") => CredentialOrigin::Session,
            Some("key") => CredentialOrigin::UserApiKey,
            _ => return Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
        };
        Ok(credential)
    }

    async fn authorize_user_api_key(
        &self,
        token: &str,
    ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
        Ok(AuthorizedUserApiKey {
            user_context: self.authorize(token).await?,
            account_manager: None,
        })
    }

    async fn authorize_internal(
        &self,
        token: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Ok(Some(self.authorize(token).await?))
    }
}

/// Only `AGENT` is admitted, working for `OWNER`.
struct Owners;

#[async_trait::async_trait]
impl AgentOwners for Owners {
    async fn responsible_human(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> Result<Option<RoxUserIdStr<'static>>, AccessError> {
        Ok((agent.as_ref() == AGENT).then(|| user(OWNER)))
    }
}

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap().into_owned()
}

/// Requests and grants in memory; enough for the routes.
#[derive(Clone, Default)]
struct Memory {
    requests: Arc<Mutex<Vec<AccessRequest>>>,
    grants: Arc<Mutex<Vec<Grant>>>,
    defaults: Arc<Mutex<Vec<AgentDefault>>>,
}

#[async_trait::async_trait]
impl AccessRepository for Memory {
    async fn holdings(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
        _: Option<Uuid>,
    ) -> Result<Holdings, AccessError> {
        Ok(Holdings {
            default: self.defaults.lock().unwrap().first().cloned(),
            grants: self.grants.lock().unwrap().clone(),
        })
    }

    async fn defaults_of(
        &self,
        owner: &RoxUserIdStr<'_>,
        _: i64,
    ) -> Result<Vec<AgentDefault>, AccessError> {
        let defaults = self.defaults.lock().unwrap();
        let theirs = defaults
            .iter()
            .filter(|set| set.owner.as_ref() == owner.as_ref());
        Ok(theirs.cloned().collect())
    }

    async fn grants_of(&self, owner: &RoxUserIdStr<'_>, _: i64) -> Result<Vec<Grant>, AccessError> {
        let grants = self.grants.lock().unwrap();
        let theirs = grants
            .iter()
            .filter(|held| held.owner.as_ref() == owner.as_ref());
        Ok(theirs.cloned().collect())
    }

    async fn set_default(&self, default: &AgentDefault) -> Result<(), AccessError> {
        self.defaults.lock().unwrap().push(default.clone());
        Ok(())
    }

    async fn set_standing(&self, _: &Grant, _: DateTime<Utc>) -> Result<(), AccessError> {
        Ok(())
    }

    async fn revoke(
        &self,
        owner: &RoxUserIdStr<'_>,
        grant: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, AccessError> {
        let mut grants = self.grants.lock().unwrap();
        let before = grants.len();
        grants.retain(|held| held.id != grant || held.owner.as_ref() != owner.as_ref());
        Ok(grants.len() < before)
    }

    async fn open_request(
        &self,
        request: &AccessRequest,
        _: DateTime<Utc>,
    ) -> Result<(), AccessError> {
        self.requests.lock().unwrap().push(request.clone());
        Ok(())
    }

    async fn request_of_agent(
        &self,
        agent: &RoxUserIdStr<'_>,
        request: Uuid,
    ) -> Result<Option<AccessRequest>, AccessError> {
        Ok(self
            .requests
            .lock()
            .unwrap()
            .iter()
            .find(|found| found.id == request && found.agent.as_ref() == agent.as_ref())
            .cloned())
    }

    async fn open_requests_for(
        &self,
        owner: &RoxUserIdStr<'_>,
        _: DateTime<Utc>,
        _: i64,
    ) -> Result<Vec<AccessRequest>, AccessError> {
        Ok(self
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|found| {
                found.owner.as_ref() == owner.as_ref() && found.status == RequestStatus::Open
            })
            .cloned()
            .collect())
    }

    async fn answer(
        &self,
        owner: &RoxUserIdStr<'_>,
        request: Uuid,
        answer: Answer,
        now: DateTime<Utc>,
    ) -> Result<AccessRequest, AccessError> {
        let mut requests = self.requests.lock().unwrap();
        let found = requests
            .iter_mut()
            .find(|found| found.id == request && found.owner.as_ref() == owner.as_ref())
            .ok_or(AccessError::NotFound)?;
        if found.status != RequestStatus::Open {
            return Err(AccessError::Conflict);
        }
        found.status = match answer {
            Answer::Approve { expires_at } => {
                self.grants
                    .lock()
                    .unwrap()
                    .push(Grant::for_request(found, now, expires_at));
                RequestStatus::Approved
            }
            Answer::Deny => RequestStatus::Denied,
        };
        found.answered_at = Some(now);
        Ok(found.clone())
    }

    async fn record_denial(&self, _: &Denial) -> Result<(), AccessError> {
        Ok(())
    }

    async fn denials_for(&self, _: &RoxUserIdStr<'_>, _: i64) -> Result<Vec<Denial>, AccessError> {
        Ok(vec![])
    }
}

/// Every object is the owner's and reads as "text"; task 7 is the agent's.
struct Contents;

#[async_trait::async_trait]
impl ObjectContents for Contents {
    async fn metadata(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
    ) -> Result<Option<ObjectMetadata>, AccessError> {
        Ok(Some(ObjectMetadata {
            has_attachments: Some(true),
            ..ObjectMetadata::default()
        }))
    }

    async fn text(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
    ) -> Result<Option<String>, AccessError> {
        Ok(Some("text".into()))
    }

    async fn attachment_text(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &ObjectRef,
        attachment: &str,
    ) -> Result<Option<String>, AccessError> {
        Ok(Some(format!("text of {attachment}")))
    }
}

#[async_trait::async_trait]
impl AgentTasks for Contents {
    async fn works_on(&self, _: &RoxUserIdStr<'_>, task: Uuid) -> Result<bool, AccessError> {
        Ok(task == Uuid::from_u128(7))
    }
}

fn app() -> (Router, Memory) {
    let memory = Memory::default();
    let state = AccessRouterState {
        service: Arc::new(AgentObjectAccess::new(memory.clone())),
        owners: Arc::new(Owners),
        contents: Arc::new(Contents),
        tasks: Arc::new(Contents),
        authorization: RoxAuthorizationState::new(Arc::new(Authorization)),
    };
    let app = Router::new()
        .nest("/agent-object-access/agent", agent_router(state.clone()))
        .nest("/agent-requests/object-access", owner_router(state.clone()))
        .nest(
            "/v{version}/agent-requests/object-access",
            owner_router(state),
        );
    (app, memory)
}

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("authorization", format!("Bearer {token}"));
    let request = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 16).await.unwrap();
    let value = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

fn ask() -> serde_json::Value {
    serde_json::json!({
        "objectKind": "email_message",
        "objectId": "message-1",
        "level": "read_fragment",
        "fragment": {"part": "attachment", "attachment_id": "a1"},
        "externalModel": true,
        "taskId": Uuid::from_u128(7),
        "reason": "Quote the invoice total",
    })
}

#[tokio::test]
async fn request_approve_and_read_over_http() {
    let (app, memory) = app();
    let agent = format!("key:{AGENT}");
    let owner = format!("session:{OWNER}");

    let (status, created) = send(
        &app,
        "POST",
        "/agent-object-access/agent/requests",
        &agent,
        Some(ask()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["status"], "open");
    assert_eq!(created["fragment"]["attachment_id"], "a1");
    let id = created["id"].as_str().unwrap().to_owned();

    let (status, open) = send(
        &app,
        "GET",
        "/agent-requests/object-access/requests",
        &owner,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(open[0]["id"], id.as_str());

    // Another person cannot answer it.
    let stranger = format!("session:{STRANGER}");
    let approve = format!("/agent-requests/object-access/requests/{id}/approve");
    let (status, _) = send(
        &app,
        "POST",
        &approve,
        &stranger,
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, answered) =
        send(&app, "POST", &approve, &owner, Some(serde_json::json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answered["status"], "approved");
    let grants = memory.grants.lock().unwrap().clone();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].task, Some(Uuid::from_u128(7)));
    assert!(grants[0].fragment.is_some());

    let (status, seen) = send(
        &app,
        "GET",
        &format!("/agent-object-access/agent/requests/{id}"),
        &agent,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(seen["status"], "approved");

    let read = format!("/agent-object-access/agent/requests/{id}/read");
    let task = |task: u128| Some(serde_json::json!({ "taskId": Uuid::from_u128(task) }));
    let (status, opened) = send(&app, "POST", &read, &agent, task(7)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        opened,
        serde_json::json!({
            "objectKind": "email_message",
            "objectId": "message-1",
            "text": "text of a1",
        })
    );
    // The person's own session is no agent, and a session is no agent key.
    let (status, _) = send(&app, "POST", &read, &owner, task(7)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The person sees the grant, only they can take it back, and then it
    // opens nothing.
    let grants = "/agent-requests/object-access/grants";
    let (status, listed) = send(&app, "GET", grants, &owner, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed[0]["objectId"], "message-1");
    let revoke = format!("{grants}/{}", listed[0]["id"].as_str().unwrap());
    let (status, _) = send(&app, "DELETE", &revoke, &stranger, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(&app, "DELETE", &revoke, &owner, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, listed) = send(&app, "GET", grants, &owner, None).await;
    assert_eq!(listed, serde_json::json!([]));
}

#[tokio::test]
async fn a_refused_read_says_why_and_nothing_else() {
    let (app, memory) = app();
    let agent = format!("key:{AGENT}");
    memory.defaults.lock().unwrap().push(AgentDefault {
        agent: user(AGENT),
        owner: user(OWNER),
        kind: ObjectKind::EmailMessage,
        level: AccessLevel::Discover,
        external_model: false,
    });
    let requests = "/agent-object-access/agent/requests";
    let mut body = ask();
    body["externalModel"] = false.into();
    let (status, created) = send(&app, "POST", requests, &agent, Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_str().unwrap();
    let read = format!("{requests}/{id}/read");
    let task = |task: u128| Some(serde_json::json!({ "taskId": Uuid::from_u128(task) }));
    let (status, refused) = send(&app, "POST", &read, &agent, task(7)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(refused, serde_json::json!({"code": "conflict"}));

    let approve = format!("/agent-requests/object-access/requests/{id}/approve");
    let owner = format!("session:{OWNER}");
    send(&app, "POST", &approve, &owner, Some(serde_json::json!({}))).await;
    for (number, code) in [(7, "external_model"), (8, "outside_task")] {
        let (status, refused) = send(&app, "POST", &read, &agent, task(number)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(refused, serde_json::json!({ "code": code }));
    }
}

#[tokio::test]
async fn routes_take_only_their_credential_and_admitted_agents() {
    let (app, _) = app();
    let (status, body) = send(
        &app,
        "POST",
        "/agent-object-access/agent/requests",
        &format!("session:{AGENT}"),
        Some(ask()),
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthorized"))
    );
    let (status, body) = send(
        &app,
        "POST",
        "/agent-object-access/agent/requests",
        &format!("key:{STRANGER}"),
        Some(ask()),
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("invalid_agent"))
    );
    let (status, _) = send(
        &app,
        "GET",
        "/agent-requests/object-access/requests",
        &format!("key:{OWNER}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn invalid_requests_and_fragment_defaults_are_refused() {
    let (app, memory) = app();
    let agent = format!("key:{AGENT}");
    let mut wrong_kind = ask();
    wrong_kind["fragment"] = serde_json::json!({"range": {"start": 0, "end": 5}});
    let (status, _) = send(
        &app,
        "POST",
        "/agent-object-access/agent/requests",
        &agent,
        Some(wrong_kind),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let owner = format!("session:{OWNER}");
    let default = |level: &str| {
        serde_json::json!({
            "agentId": AGENT,
            "objectKind": "document",
            "level": level,
            "externalModel": false,
        })
    };
    let (status, _) = send(
        &app,
        "PUT",
        "/agent-requests/object-access/defaults",
        &owner,
        Some(default("read_fragment")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(
        &app,
        "PUT",
        "/agent-requests/object-access/defaults",
        &owner,
        Some(default("discover")),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let path = "/agent-requests/object-access/defaults";
    let (_, set) = send(&app, "GET", path, &owner, None).await;
    assert_eq!(set, serde_json::json!([default("discover")]));
    let stranger = format!("session:{STRANGER}");
    let (_, set) = send(&app, "GET", path, &stranger, None).await;
    assert_eq!(set, serde_json::json!([]));
    let (status, _) = send(
        &app,
        "PUT",
        "/agent-requests/object-access/defaults",
        &owner,
        Some(default("modify")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Someone else's agent, or no agent at all: the same answer.
    for (caller, agent) in [(STRANGER, AGENT), (OWNER, STRANGER)] {
        let mut body = default("discover");
        body["agentId"] = agent.into();
        let (status, _) = send(
            &app,
            "PUT",
            "/agent-requests/object-access/defaults",
            &format!("session:{caller}"),
            Some(body),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let defaults = memory.defaults.lock().unwrap().clone();
    assert_eq!(defaults.len(), 1);
    assert_eq!(defaults[0].owner.as_ref(), OWNER);
    assert_eq!(defaults[0].level, AccessLevel::Discover);
}
