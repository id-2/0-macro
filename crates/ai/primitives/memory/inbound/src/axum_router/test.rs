use super::*;
use axum::{body::Body, http::Request};
use memory_core::{Memory, Result, models::Activity};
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
        let user_id = match jwt {
            "valid" | "routine" | "owner-api" | "scoped-agent" => CALLER,
            "another" => "macro|another@example.com",
            _ => return Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
        };
        Ok(UserContext {
            user_id: user_id.to_string(),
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
        let mut credential = rox_authorization_core::models::ValidatedCredential::session(
            self.authorize(jwt).await?,
        );
        match jwt {
            "routine" => {
                credential.origin = CredentialOrigin::ScopedMacroApiJwt;
                credential.identity.routine_id =
                    Some("00000000-0000-0000-0000-000000000001".parse().unwrap());
            }
            "scoped-agent" => {
                credential.origin = CredentialOrigin::ScopedMacroApiJwt;
                credential.identity.agent_id =
                    Some("00000000-0000-0000-0000-000000000002".parse().unwrap());
            }
            "owner-api" => credential.origin = CredentialOrigin::RoxApiJwt,
            _ => {}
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

    async fn import_explicit_memory(
        &self,
        _user: RoxUserIdStr<'static>,
        _request: &ImportExplicitMemoryRequest,
    ) -> Result<ImportExplicitMemoryResponse> {
        Ok(ImportExplicitMemoryResponse { items: Vec::new() })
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

#[derive(Clone, Default)]
struct ImportLimit {
    seen_users: Arc<Mutex<std::collections::HashSet<Vec<u8>>>>,
    unavailable: bool,
}

impl RateLimitPort for ImportLimit {
    async fn check(
        &self,
        key: RateLimitKey,
        _: RateLimitConfig,
    ) -> std::result::Result<rate_limit_core::models::RateLimitCheckResult, Report> {
        if self.unavailable {
            return Err(Report::new(std::io::Error::other("store unavailable")).into_dynamic());
        }
        if self
            .seen_users
            .lock()
            .unwrap()
            .insert(key.as_bytes().to_vec())
        {
            Ok(Ok(1))
        } else {
            Ok(Err(rate_limit_core::models::RateLimitExceeded {
                current_count: 1,
                max_count: 1,
                retry_after: Duration::from_secs(30),
            }))
        }
    }
    async fn decrement(&self, _: &RateLimitKey) -> std::result::Result<(), Report> {
        panic!("an attempted import should not refund its rate limit")
    }
}

async fn send(service: &Arc<FakeMemoryService>, request: Request<Body>) -> (StatusCode, String) {
    send_with_limit(service, request, ImportLimit::default()).await
}

async fn send_with_limit(
    service: &Arc<FakeMemoryService>,
    request: Request<Body>,
    import_rate_limiter: ImportLimit,
) -> (StatusCode, String) {
    let router: Router = memory_router(MemoryRouterState {
        service: service.clone(),
        authorization_state: RoxAuthorizationState::new(Arc::new(FakeAuthorization)),
        import_rate_limiter,
    });
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn memory_import_request(auth: &str, payload: String) -> Request<Body> {
    Request::post("/memory/import")
        .header("authorization", format!("Bearer {auth}"))
        .header("content-type", "application/json")
        .body(Body::from(payload))
        .unwrap()
}

#[tokio::test]
async fn import_rate_limit_is_per_authenticated_caller_and_fails_closed() {
    let service = Arc::new(FakeMemoryService::default());
    let limit = ImportLimit::default();
    let payload = r#"{"runId":"00000000-0000-0000-0000-000000000001","lines":["Prefers Rust"]}"#;
    for (auth, expected) in [
        ("valid", StatusCode::OK),
        ("valid", StatusCode::TOO_MANY_REQUESTS),
        ("another", StatusCode::OK),
    ] {
        let (status, _) = send_with_limit(
            &service,
            memory_import_request(auth, payload.into()),
            limit.clone(),
        )
        .await;
        assert_eq!(status, expected);
    }
    let (status, _) = send_with_limit(
        &service,
        memory_import_request("valid", payload.into()),
        ImportLimit {
            unavailable: true,
            ..Default::default()
        },
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn import_refuses_a_routine_credential_impersonating_the_same_owner() {
    let service = Arc::new(FakeMemoryService::default());
    let payload = r#"{"runId":"00000000-0000-0000-0000-000000000001","lines":["Prefers Rust"]}"#;
    for (auth, expected) in [
        ("routine", StatusCode::FORBIDDEN),
        ("owner-api", StatusCode::OK),
    ] {
        let (status, _) = send(&service, memory_import_request(auth, payload.into())).await;
        assert_eq!(status, expected);
    }
}

#[tokio::test]
async fn import_requires_verified_mcp_scope_when_the_jwt_names_an_agent() {
    use agent_attribution::context::{Attribution, scope_attribution};

    let service = Arc::new(FakeMemoryService::default());
    let payload = r#"{"runId":"00000000-0000-0000-0000-000000000001","lines":["Prefers Rust"]}"#;
    for (scope, expected) in [
        (None, StatusCode::FORBIDDEN),
        (Some(SessionScope::NoSend), StatusCode::FORBIDDEN),
        (Some(SessionScope::Mcp), StatusCode::OK),
    ] {
        let request = memory_import_request("scoped-agent", payload.into());
        let (status, _) = scope_attribution(
            Attribution {
                scope,
                program: true,
                ..Default::default()
            },
            send(&service, request),
        )
        .await;
        assert_eq!(status, expected);
    }
}

#[tokio::test]
async fn import_rejects_oversized_and_malformed_json_without_reflecting_input() {
    let service = Arc::new(FakeMemoryService::default());
    for (payload, expected) in [
        (
            r#"{"runId":"synthetic private value","lines":["Prefers Rust"]}"#.into(),
            StatusCode::BAD_REQUEST,
        ),
        (
            format!(
                r#"{{"runId":"00000000-0000-0000-0000-000000000001","lines":["{}"]}}"#,
                "synthetic private value".repeat(10_000),
            ),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
    ] {
        let (status, body) = send(&service, memory_import_request("valid", payload)).await;
        assert_eq!(status, expected);
        assert!(body.contains(r#""error":"#));
        assert!(!body.contains("synthetic private value"));
    }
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
