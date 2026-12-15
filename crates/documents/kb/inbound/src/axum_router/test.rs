use std::sync::{Arc, Mutex};

use agent_attribution::{
    context::{Attribution, SharingRefused, scope_attribution},
    scope::SessionScope,
};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header::CONTENT_TYPE},
};
use chrono::Utc;
use http_body_util::BodyExt as _;
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::{
    models::{InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential},
    ports::RoxAuthorizationService,
};
use rox_authorization_inbound::{
    INTERNAL_API_KEY_HEADER, INTERNAL_MACRO_USER_ID_HEADER, RoxAuthorizationState,
};
use serde_json::{Value, json};
use tower::ServiceExt as _;
use uuid::Uuid;

use kb_core::{
    models::{
        CaptureSource, CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbSmartGroupCommand, InboxState, KbBootstrapResponse, KbDatabase, KbError, KbGroup,
        KbRecordDetail, KbRecordSummary, KbSearchQuery, KbSearchResult, KbSmartGroup,
        KbSmartGroupConfig, KbSmartGroupRunResult, KbTag, UpdateKbRecordCommand,
        UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand, kb_record_uri,
    },
    ports::KbService,
};

use super::{KbHttpError, KbRouterState, kb_router};

const VALID_KEY: &str = "kb-test-internal-key";
const ALICE: &str = "macro|kb-router-alice@rox.one";

#[derive(Clone, Default)]
struct FakeAuthorizationService;

impl RoxAuthorizationService for FakeAuthorizationService {
    async fn authorize(&self, _jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        self.authorize(jwt).await.map(ValidatedCredential::session)
    }

    async fn authorize_internal(
        &self,
        provided_key: &str,
        claims: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        if provided_key != VALID_KEY {
            return Err(Report::new(RoxAuthorizationError::InvalidCredentials));
        }
        Ok(claims.user_id.map(|user_id| UserContext {
            user_id,
            fusion_user_id: "fusion-kb-test".to_string(),
            organization_id: None,
            permissions: None,
        }))
    }
}

#[derive(Clone, Default)]
struct StubKbService {
    seen_record_ids: Arc<Mutex<Vec<String>>>,
    seen_run_limits: Arc<Mutex<Vec<Option<i64>>>>,
}

impl KbService for StubKbService {
    async fn bootstrap(&self, user_id: &str) -> Result<KbBootstrapResponse, KbError> {
        let now = Utc::now();
        let db_id = Uuid::nil();
        Ok(KbBootstrapResponse {
            default_database_id: db_id,
            inbox_count: 1,
            databases: vec![KbDatabase {
                id: db_id,
                user_id: user_id.to_string(),
                team_id: None,
                root_project_id: "proj-root".to_string(),
                name: "Inbox".to_string(),
                description: String::new(),
                is_default_inbox: true,
                created_at: now,
                updated_at: now,
            }],
            groups: vec![],
            smart_groups: vec![],
        })
    }

    async fn create_database(
        &self,
        user_id: &str,
        cmd: CreateKbDatabaseCommand,
    ) -> Result<KbDatabase, KbError> {
        let now = Utc::now();
        Ok(KbDatabase {
            id: Uuid::now_v7(),
            user_id: user_id.to_string(),
            team_id: cmd.team_id.map(|id| id.to_string()),
            root_project_id: "proj-custom".to_string(),
            name: cmd.name,
            description: cmd.description,
            is_default_inbox: false,
            created_at: now,
            updated_at: now,
        })
    }

    async fn create_group(
        &self,
        _user_id: &str,
        cmd: CreateKbGroupCommand,
    ) -> Result<KbGroup, KbError> {
        let now = Utc::now();
        Ok(KbGroup {
            project_id: "grp-1".to_string(),
            kb_database_id: cmd.database_id,
            parent_project_id: cmd.parent_group_id,
            name: cmd.name,
            is_inbox_group: false,
            icon: cmd.icon,
            record_count: 0,
            created_at: now,
            updated_at: now,
        })
    }

    async fn create_record(
        &self,
        _user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> Result<KbRecordSummary, KbError> {
        let now = Utc::now();
        Ok(KbRecordSummary {
            id: "rec-1".to_string(),
            uri: kb_record_uri("rec-1"),
            kb_database_id: cmd.database_id.unwrap_or_else(Uuid::nil),
            group_id: cmd.group_id,
            group_name: None,
            name: cmd.title.unwrap_or_else(|| "untitled.md".to_string()),
            file_type: cmd.file_type.unwrap_or_else(|| "md".to_string()),
            inbox_state: InboxState::Inbox,
            capture_source: cmd.capture_source.unwrap_or(CaptureSource::QuickCapture),
            source_url: cmd.source_url,
            byte_size: 4,
            snippet: "note".to_string(),
            rank: 1.0,
            tags: vec![],
            created_at: now,
            updated_at: now,
        })
    }

    async fn get_record(&self, _user_id: &str, id_or_uri: &str) -> Result<KbRecordDetail, KbError> {
        let id = kb_core::models::parse_kb_record_id(id_or_uri)?;
        self.seen_record_ids.lock().unwrap().push(id.clone());
        if id == "missing" {
            return Err(KbError::NotFound);
        }
        let now = Utc::now();
        Ok(KbRecordDetail {
            id: id.clone(),
            uri: kb_record_uri(&id),
            kb_database_id: Uuid::nil(),
            group_id: None,
            group_name: None,
            name: "Fetched".to_string(),
            file_type: "md".to_string(),
            inbox_state: InboxState::Inbox,
            capture_source: CaptureSource::Upload,
            source_url: None,
            source_meta: json!({}),
            eml_headers: None,
            byte_size: 0,
            content_sha256: None,
            extracted_text: String::new(),
            tags: vec![],
            inbound_links: vec![],
            outbound_links: vec![],
            see_also: vec![],
            created_at: now,
            updated_at: now,
        })
    }

    async fn update_record(
        &self,
        _user_id: &str,
        _id_or_uri: &str,
        _cmd: UpdateKbRecordCommand,
    ) -> Result<KbRecordDetail, KbError> {
        Err(KbError::Conflict("conflict example".into()))
    }

    async fn update_record_tags(
        &self,
        _user_id: &str,
        _id_or_uri: &str,
        _cmd: UpdateKbRecordTagsCommand,
    ) -> Result<Vec<KbTag>, KbError> {
        Ok(vec![])
    }

    async fn search(
        &self,
        _user_id: &str,
        _query: KbSearchQuery,
    ) -> Result<KbSearchResult, KbError> {
        Ok(KbSearchResult {
            items: vec![],
            total_count: 0,
            next_cursor: None,
        })
    }

    async fn create_smart_group(
        &self,
        user_id: &str,
        cmd: CreateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        let now = Utc::now();
        Ok(KbSmartGroup {
            id: Uuid::now_v7(),
            name: cmd.name,
            user_id: user_id.to_string(),
            shared_team_id: cmd.shared_team_id,
            revision: 1,
            config: KbSmartGroupConfig::default(),
            match_count: 0,
            created_at: now,
            updated_at: now,
        })
    }

    async fn update_smart_group(
        &self,
        _user_id: &str,
        _smart_group_id: Uuid,
        _cmd: UpdateKbSmartGroupCommand,
    ) -> Result<KbSmartGroup, KbError> {
        Err(KbError::NotFound)
    }

    async fn delete_smart_group(
        &self,
        _user_id: &str,
        _smart_group_id: Uuid,
    ) -> Result<(), KbError> {
        Ok(())
    }

    async fn run_smart_group(
        &self,
        user_id: &str,
        smart_group_id: Uuid,
        limit: Option<i64>,
        _cursor: Option<&str>,
    ) -> Result<KbSmartGroupRunResult, KbError> {
        self.seen_run_limits.lock().unwrap().push(limit);
        let now = Utc::now();
        Ok(KbSmartGroupRunResult {
            smart_group: KbSmartGroup {
                id: smart_group_id,
                name: "All PDFs".to_string(),
                user_id: user_id.to_string(),
                shared_team_id: None,
                revision: 1,
                config: KbSmartGroupConfig::default(),
                match_count: 0,
                created_at: now,
                updated_at: now,
            },
            items: vec![],
            total_count: 0,
            next_cursor: None,
        })
    }
}

fn app(svc: Arc<StubKbService>) -> axum::Router {
    let state = KbRouterState::new(
        svc,
        RoxAuthorizationState::new(Arc::new(FakeAuthorizationService)),
    );
    kb_router(state)
}

fn req_with_user(method: Method, uri: &str, body: Option<Value>) -> Request<Body> {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(INTERNAL_API_KEY_HEADER, VALID_KEY)
        .header(INTERNAL_MACRO_USER_ID_HEADER, ALICE);
    match body {
        Some(json_val) => builder
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(json_val.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    }
}

#[tokio::test]
async fn kb_http_error_maps_all_domain_statuses() {
    use axum::response::IntoResponse as _;

    assert_eq!(
        KbHttpError::from(KbError::NotFound)
            .into_response()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        KbHttpError::from(KbError::Unauthorized)
            .into_response()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        KbHttpError::from(KbError::BadRequest("bad".into()))
            .into_response()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        KbHttpError::from(KbError::Conflict("dup".into()))
            .into_response()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        KbHttpError::from(SharingRefused).into_response().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        KbHttpError::from(KbError::Internal(anyhow::anyhow!("boom")))
            .into_response()
            .status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

#[tokio::test]
async fn router_handles_bootstrap_uri_decode_optional_run_body_and_sharing_refusals() {
    let svc = Arc::new(StubKbService::default());

    // 1. GET /bootstrap unauthenticated returns 401
    let unauth_resp = app(svc.clone())
        .oneshot(
            Request::builder()
                .uri("/bootstrap")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

    // 2. GET /bootstrap authenticated succeeds
    let boot_resp = app(svc.clone())
        .oneshot(req_with_user(Method::GET, "/bootstrap", None))
        .await
        .unwrap();
    assert_eq!(boot_resp.status(), StatusCode::OK);
    let boot_bytes = boot_resp.into_body().collect().await.unwrap().to_bytes();
    let boot_json: Value = serde_json::from_slice(&boot_bytes).unwrap();
    assert_eq!(boot_json["inboxCount"], 1);

    // 3. GET /records/{id} accepts bare id & returns canonical rox://kb/<id>
    let rec_resp = app(svc.clone())
        .oneshot(req_with_user(Method::GET, "/records/doc-abc", None))
        .await
        .unwrap();
    assert_eq!(rec_resp.status(), StatusCode::OK);
    let rec_bytes = rec_resp.into_body().collect().await.unwrap().to_bytes();
    let rec_json: Value = serde_json::from_slice(&rec_bytes).unwrap();
    assert_eq!(rec_json["uri"], "rox://kb/doc-abc");

    // 4. GET /records/missing maps NotFound -> 404, PATCH maps Conflict -> 409
    let missing_resp = app(svc.clone())
        .oneshot(req_with_user(Method::GET, "/records/missing", None))
        .await
        .unwrap();
    assert_eq!(missing_resp.status(), StatusCode::NOT_FOUND);
    let conflict_resp = app(svc.clone())
        .oneshot(req_with_user(
            Method::PATCH,
            "/records/doc-abc",
            Some(json!({ "name": "Rename" })),
        ))
        .await
        .unwrap();
    assert_eq!(conflict_resp.status(), StatusCode::CONFLICT);

    // 5. POST /smart-groups/{id}/run accepts both omitted body and JSON body
    let sg_id = Uuid::now_v7();
    let empty_run = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            &format!("/smart-groups/{sg_id}/run"),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(empty_run.status(), StatusCode::OK);
    let body_run = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            &format!("/smart-groups/{sg_id}/run"),
            Some(json!({ "limit": 10 })),
        ))
        .await
        .unwrap();
    assert_eq!(body_run.status(), StatusCode::OK);
    assert_eq!(*svc.seen_run_limits.lock().unwrap(), vec![None, Some(10)]);

    // 6. Scoped agent (NoSend) refuses team-shared database / smart-group creation with 403,
    // while unrestricted requests to the same endpoints return 200 OK.
    let ok_team_db = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            "/databases",
            Some(json!({ "name": "Team KB Control", "teamId": Uuid::now_v7() })),
        ))
        .await
        .unwrap();
    assert_eq!(ok_team_db.status(), StatusCode::OK);

    let ok_team_sg = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            "/smart-groups",
            Some(json!({ "name": "Shared SG Control", "sharedTeamId": Uuid::now_v7() })),
        ))
        .await
        .unwrap();
    assert_eq!(ok_team_sg.status(), StatusCode::OK);

    let restricted = Attribution {
        scope: Some(SessionScope::NoSend),
        ..Attribution::default()
    };
    scope_attribution(restricted, async {
        let refused_db = app(svc.clone())
            .oneshot(req_with_user(
                Method::POST,
                "/databases",
                Some(json!({ "name": "Team KB", "teamId": Uuid::now_v7() })),
            ))
            .await
            .unwrap();
        assert_eq!(refused_db.status(), StatusCode::FORBIDDEN);

        let refused_sg = app(svc.clone())
            .oneshot(req_with_user(
                Method::POST,
                "/smart-groups",
                Some(json!({ "name": "Shared SG", "sharedTeamId": Uuid::now_v7() })),
            ))
            .await
            .unwrap();
        assert_eq!(refused_sg.status(), StatusCode::FORBIDDEN);
    })
    .await;
}
