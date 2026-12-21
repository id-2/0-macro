use super::*;
use axum::{body::Body, http::Request};
use bot_id::BotId;
use memory_core::{
    Memory, Result,
    models::{Activity, BotMemoryEntry},
};
use model_user::UserContext;
use rootcause::Report;
use std::sync::Mutex;
use tower::ServiceExt;
use {
    rox_authorization_core::models::InternalIdentityClaims,
    rox_authorization_core::models::RoxAuthorizationError,
};

const CALLER: &str = "macro|caller@example.com";

#[derive(Clone)]
struct FakeAuthorization;

impl RoxAuthorizationService for FakeAuthorization {
    async fn authorize(
        &self,
        jwt: &str,
    ) -> std::result::Result<UserContext, Report<RoxAuthorizationError>> {
        if !["valid", "agent", "artifact", "key"].contains(&jwt) {
            return Err(Report::new(RoxAuthorizationError::InvalidCredentials));
        }
        Ok(UserContext {
            user_id: CALLER.to_string(),
            fusion_user_id: "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb".to_string(),
            permissions: None,
            organization_id: None,
        })
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> std::result::Result<
        rox_authorization_core::models::ValidatedCredential,
        Report<RoxAuthorizationError>,
    > {
        let mut credential = self
            .authorize(jwt)
            .await
            .map(rox_authorization_core::models::ValidatedCredential::session)?;
        if jwt == "agent" {
            credential.identity.agent_id = Some(BotId::TEST_A);
        }
        if jwt == "key" {
            credential.origin = rox_authorization_core::models::CredentialOrigin::UserApiKey;
        }
        if jwt == "artifact" {
            credential.identity.artifact_id = Some(uuid::Uuid::from_u128(3));
        }
        Ok(credential)
    }

    async fn authorize_internal(
        &self,
        _provided_key: &str,
        _claims: InternalIdentityClaims,
    ) -> std::result::Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

/// Records each call and answers like a memory whose revision is 7, and
/// whose only visible activity is the caller's own.
#[derive(Default)]
struct FakeMemoryService {
    calls: Mutex<Vec<String>>,
}

impl MemoryService for FakeMemoryService {
    async fn get_memory(&self, _user: RoxUserIdStr<'static>) -> Result<Option<Memory>> {
        unimplemented!("not routed in these tests")
    }

    async fn explicit(&self, user: &RoxUserIdStr<'_>) -> Result<ExplicitMemory> {
        self.calls.lock().unwrap().push(format!("explicit {user}"));
        Ok(ExplicitMemory {
            content: "Prefers metric units".to_string(),
            revision: 7,
        })
    }

    async fn update_memory(
        &self,
        user: RoxUserIdStr<'static>,
        revision: i64,
        _edit: &MemoryEdit,
    ) -> Result<ExplicitMemory> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("update {user} {revision}"));
        if revision != 7 {
            return Err(MemoryError::Conflict);
        }
        Ok(ExplicitMemory {
            content: "Prefers metric units\nWorks in UTC".to_string(),
            revision: 8,
        })
    }

    async fn get_user_activity(
        &self,
        caller: RoxUserIdStr<'static>,
        user: RoxUserIdStr<'static>,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Activity>> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("activity {caller} {user} {start} {end}"));
        if caller != user {
            return Err(MemoryError::Forbidden);
        }
        Ok(Vec::new())
    }
}

const ENTRY: &str = "00000000-0000-0000-0000-000000000009";

fn entry(content: &str, source: Option<uuid::Uuid>) -> BotMemoryEntry {
    BotMemoryEntry {
        id: ENTRY.parse().unwrap(),
        content: content.to_owned(),
        source_session_id: source,
        created_at: chrono::DateTime::UNIX_EPOCH,
        updated_at: chrono::DateTime::UNIX_EPOCH,
    }
}

/// Agent A is the caller's own; any other has no memory of theirs.
impl BotMemoryService for FakeMemoryService {
    async fn bot_entries(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<Option<Vec<BotMemoryEntry>>> {
        assert_eq!(owner.as_ref(), CALLER);
        Ok((bot == BotId::TEST_A).then(|| vec![entry("Reports on Fridays", None)]))
    }

    async fn remember(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: BotId,
        content: &str,
        source: Option<uuid::Uuid>,
    ) -> Result<BotMemoryEntry> {
        assert_eq!((owner.as_ref(), bot), (CALLER, BotId::TEST_A));
        Ok(entry(content, source))
    }

    async fn replace_entry(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: Option<BotId>,
        id: uuid::Uuid,
        content: &str,
        _source: Option<uuid::Uuid>,
    ) -> Result<BotMemoryEntry> {
        let own = bot == Some(BotId::TEST_A);
        self.calls
            .lock()
            .unwrap()
            .push(format!("replace {owner} own={own} {id}"));
        Ok(entry(content, None))
    }

    async fn delete_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: uuid::Uuid,
    ) -> Result<()> {
        let own = bot == Some(BotId::TEST_A);
        self.calls
            .lock()
            .unwrap()
            .push(format!("delete {owner} own={own} {id}"));
        Ok(())
    }
}

async fn send(service: &Arc<FakeMemoryService>, request: Request<Body>) -> (StatusCode, String) {
    let router: Router = memory_router(MemoryRouterState {
        service: service.clone(),
        authorization_state: RoxAuthorizationState::new(Arc::new(FakeAuthorization)),
    });
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn explicit_memory_is_read_and_edited_as_the_caller() {
    let service = Arc::new(FakeMemoryService::default());

    let read = send(
        &service,
        Request::get("/memory/explicit")
            .header("authorization", "Bearer valid")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let edited = send(
        &service,
        Request::patch("/memory/explicit")
            .header("authorization", "Bearer valid")
            .header("content-type", "application/json")
            .body(Body::from(
                r#"{"revision":7,"edit":{"action":"insert","line":2,"content":"Works in UTC"}}"#,
            ))
            .unwrap(),
    )
    .await;
    let stale = send(
        &service,
        Request::patch("/memory/explicit")
            .header("authorization", "Bearer valid")
            .header("content-type", "application/json")
            .body(Body::from(
                r#"{"revision":6,"edit":{"action":"delete","line":1}}"#,
            ))
            .unwrap(),
    )
    .await;

    assert_eq!(
        read,
        (
            StatusCode::OK,
            r#"{"content":"Prefers metric units","revision":7}"#.to_string()
        )
    );
    assert_eq!(
        edited,
        (
            StatusCode::OK,
            r#"{"content":"Prefers metric units\nWorks in UTC","revision":8}"#.to_string()
        )
    );
    assert_eq!(
        stale,
        (
            StatusCode::CONFLICT,
            r#"{"error":"memory changed; read it again before retrying the edit"}"#.to_string()
        )
    );
    assert_eq!(
        *service.calls.lock().unwrap(),
        vec![
            "explicit macro|caller@example.com",
            "update macro|caller@example.com 7",
            "update macro|caller@example.com 6",
        ]
    );
}

#[tokio::test]
async fn user_activity_defaults_to_the_caller_and_forbids_strangers() {
    let service = Arc::new(FakeMemoryService::default());

    let own = send(
        &service,
        Request::get("/memory/activity?start=2026-10-01&end=2026-10-31")
            .header("authorization", "Bearer valid")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let stranger = send(
        &service,
        Request::get(
            "/memory/activity?user=macro%7Cstranger%40example.com&start=2026-10-01&end=2026-10-31",
        )
        .header("authorization", "Bearer valid")
        .body(Body::empty())
        .unwrap(),
    )
    .await;
    let invalid = send(
        &service,
        Request::get("/memory/activity?user=stranger&start=2026-10-01&end=2026-10-31")
            .header("authorization", "Bearer valid")
            .body(Body::empty())
            .unwrap(),
    )
    .await;

    assert_eq!(own, (StatusCode::OK, r#"{"reports":[]}"#.to_string()));
    assert_eq!(stranger.0, StatusCode::FORBIDDEN);
    assert_eq!(invalid.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        *service.calls.lock().unwrap(),
        vec![
            "activity macro|caller@example.com macro|caller@example.com 2026-10-01 2026-10-31",
            "activity macro|caller@example.com macro|stranger@example.com 2026-10-01 2026-10-31",
        ]
    );
}

fn entries_request(token: &str, bot: Option<BotId>) -> Request<Body> {
    let query = bot.map_or_else(String::new, |bot| format!("?botId={}", bot.as_uuid()));
    Request::get(format!("/memory/entries{query}"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn the_owner_lists_both_memories_as_entries() {
    let service = Arc::new(FakeMemoryService::default());

    let general = send(&service, entries_request("valid", None)).await;
    let both = send(&service, entries_request("valid", Some(BotId::TEST_A))).await;
    let foreign = send(&service, entries_request("valid", Some(BotId::TEST_B))).await;

    assert_eq!(
        general,
        (
            StatusCode::OK,
            r#"{"general":{"revision":7,"entries":[{"line":1,"content":"Prefers metric units"}]},"bot":null}"#
                .to_string()
        )
    );
    assert_eq!(both.0, StatusCode::OK);
    assert!(
        both.1.contains(r#""content":"Reports on Fridays""#),
        "{}",
        both.1
    );
    assert_eq!(foreign.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_agent_reads_only_its_own_memory_whatever_agent_it_names() {
    let service = Arc::new(FakeMemoryService::default());

    let named = send(&service, entries_request("agent", Some(BotId::TEST_B))).await;
    let artifact = send(&service, entries_request("artifact", Some(BotId::TEST_A))).await;

    assert_eq!(named.0, StatusCode::OK);
    assert!(
        named.1.contains(r#""content":"Reports on Fridays""#),
        "{}",
        named.1
    );
    assert_eq!(artifact.0, StatusCode::OK);
    assert!(artifact.1.ends_with(r#""bot":null}"#), "{}", artifact.1);
}

#[tokio::test]
async fn only_an_agent_saves_entries_and_its_session_is_the_source() {
    let service = Arc::new(FakeMemoryService::default());
    let session = uuid::Uuid::from_u128(5);
    let request = |token: &str| {
        Request::post("/memory/entries")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(r#"{"content":"Reports on Mondays"}"#))
            .unwrap()
    };

    let saved = agent_attribution::context::scope_attribution(
        agent_attribution::context::Attribution {
            session_id: Some(session),
            ..Default::default()
        },
        send(&service, request("agent")),
    )
    .await;

    assert_eq!(saved.0, StatusCode::OK);
    assert!(
        saved
            .1
            .contains(&format!(r#""sourceSessionId":"{session}""#)),
        "{}",
        saved.1
    );
    for token in ["valid", "artifact"] {
        assert_eq!(
            send(&service, request(token)).await.0,
            StatusCode::FORBIDDEN,
            "{token}"
        );
    }
}

#[tokio::test]
async fn entries_are_edited_by_their_owner_or_the_agent_that_holds_them() {
    let service = Arc::new(FakeMemoryService::default());
    let edit = |token: &str, code: bool| {
        let mut request = Request::patch(format!("/memory/entries/{ENTRY}"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json");
        if code {
            request = request.header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1");
        }
        request
            .body(Body::from(r#"{"content":"Reports on Mondays"}"#))
            .unwrap()
    };
    let delete = |token: &str| {
        Request::delete(format!("/memory/entries/{ENTRY}"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    };

    assert_eq!(send(&service, edit("valid", false)).await.0, StatusCode::OK);
    assert_eq!(send(&service, edit("agent", true)).await.0, StatusCode::OK);
    assert_eq!(
        send(&service, delete("valid")).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        send(&service, delete("agent")).await.0,
        StatusCode::NO_CONTENT
    );
    // A program that signs no agent acts for no agent.
    assert_eq!(
        send(&service, edit("valid", true)).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(&service, delete("artifact")).await.0,
        StatusCode::FORBIDDEN
    );
    // Nor is whatever holds the owner's API key the owner.
    assert_eq!(
        send(&service, edit("key", false)).await.0,
        StatusCode::FORBIDDEN
    );

    assert_eq!(
        *service.calls.lock().unwrap(),
        [
            format!("replace {CALLER} own=false {ENTRY}"),
            format!("replace {CALLER} own=true {ENTRY}"),
            format!("delete {CALLER} own=false {ENTRY}"),
            format!("delete {CALLER} own=true {ENTRY}"),
        ]
    );
}
