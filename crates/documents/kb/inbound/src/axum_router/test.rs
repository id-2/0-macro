use std::sync::{Arc, Mutex};

use agent_attribution::{
    context::{Attribution, SharingRefused, scope_attribution},
    scope::SessionScope,
};
use axum::{
    body::Body,
    http::{
        Method, Request, StatusCode,
        header::{CONTENT_DISPOSITION, CONTENT_TYPE, ETAG},
    },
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
        CreateKbReplicantCommand, CreateKbSmartGroupCommand, CreateKbSmartRuleCommand, InboxState,
        KbBlobPayload, KbBootstrapResponse, KbClassifyGroupSuggestion, KbClassifyResponse,
        KbClassifyTagSuggestion, KbDatabase, KbError, KbGroup, KbRecordDetail, KbRecordSummary,
        KbSearchQuery, KbSearchResult, KbSmartGroup, KbSmartGroupConfig, KbSmartGroupRunResult,
        KbSmartRule, KbSmartRuleAction, KbSmartRuleRunResult, KbSmartRuleTrigger, KbTag,
        KbTagCount, UpdateKbRecordCommand, UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand,
        UpdateKbSmartRuleCommand, kb_record_uri,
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
    seen_tag_db_filters: Arc<Mutex<Vec<Option<Uuid>>>>,
}

impl StubKbService {
    fn sample_detail(id: &str, replicants: Vec<String>) -> KbRecordDetail {
        let now = Utc::now();
        let is_replicant = !replicants.is_empty();
        KbRecordDetail {
            id: id.to_string(),
            uri: kb_record_uri(id),
            kb_database_id: Uuid::nil(),
            group_id: Some("grp-primary".to_string()),
            group_name: Some("Primary".to_string()),
            replicant_group_ids: replicants,
            is_replicant,
            name: "Fetched".to_string(),
            file_type: "pdf".to_string(),
            mime_type: Some("application/pdf".to_string()),
            uploaded: true,
            content_location: Some("kb/blobs/deadbeef".to_string()),
            inbox_state: InboxState::Filed,
            capture_source: CaptureSource::Upload,
            source_url: None,
            source_object_id: None,
            source_meta: json!({}),
            eml_headers: None,
            byte_size: 8,
            content_sha256: Some("deadbeef".to_string()),
            extracted_text: String::new(),
            tags: vec![],
            inbound_links: vec![],
            outbound_links: vec![],
            see_also: vec![],
            created_at: now,
            updated_at: now,
        }
    }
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
            replicant_group_ids: vec![],
            is_replicant: false,
            name: cmd.title.unwrap_or_else(|| "untitled.md".to_string()),
            file_type: cmd.file_type.unwrap_or_else(|| "md".to_string()),
            mime_type: Some("text/markdown; charset=utf-8".to_string()),
            uploaded: true,
            content_location: Some("kb/blobs/abc".to_string()),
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
        Ok(Self::sample_detail(&id, vec![]))
    }

    async fn get_record_blob(
        &self,
        _user_id: &str,
        id_or_uri: &str,
    ) -> Result<KbBlobPayload, KbError> {
        let id = kb_core::models::parse_kb_record_id(id_or_uri)?;
        match id.as_str() {
            "missing" => Err(KbError::NotFound),
            "xss-html" => Ok(KbBlobPayload {
                bytes: b"<html><script>alert(1)</script></html>".to_vec(),
                mime_type: "text/html; charset=utf-8".to_string(),
                file_name: "clip\"evil\r\n.html".to_string(),
                content_sha256: Some("sha-html".to_string()),
            }),
            _ => Ok(KbBlobPayload {
                bytes: b"%PDF-1.4\n%%EOF".to_vec(),
                mime_type: "application/pdf".to_string(),
                file_name: "paper.pdf".to_string(),
                content_sha256: Some("sha-pdf-123".to_string()),
            }),
        }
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

    async fn add_replicant(
        &self,
        _user_id: &str,
        id_or_uri: &str,
        cmd: CreateKbReplicantCommand,
    ) -> Result<KbRecordDetail, KbError> {
        let id = kb_core::models::parse_kb_record_id(id_or_uri)?;
        Ok(Self::sample_detail(&id, vec![cmd.group_id]))
    }

    async fn remove_replicant(
        &self,
        _user_id: &str,
        id_or_uri: &str,
        _group_id: &str,
    ) -> Result<KbRecordDetail, KbError> {
        let id = kb_core::models::parse_kb_record_id(id_or_uri)?;
        Ok(Self::sample_detail(&id, vec![]))
    }

    async fn classify_record(
        &self,
        _user_id: &str,
        id_or_uri: &str,
    ) -> Result<KbClassifyResponse, KbError> {
        let id = kb_core::models::parse_kb_record_id(id_or_uri)?;
        Ok(KbClassifyResponse {
            record_id: id,
            suggested_groups: vec![KbClassifyGroupSuggestion {
                group_id: "grp-research".to_string(),
                group_name: "Research".to_string(),
                score: 0.91,
                reasons: vec![
                    "vector_similarity".to_string(),
                    "lexical_overlap".to_string(),
                ],
            }],
            suggested_tags: vec![KbClassifyTagSuggestion {
                option_id: Some(Uuid::nil()),
                name: "architecture".to_string(),
                color: Some("#6366F1".to_string()),
                score: 0.87,
            }],
        })
    }

    async fn list_tags(
        &self,
        _user_id: &str,
        database_id: Option<Uuid>,
    ) -> Result<Vec<KbTagCount>, KbError> {
        self.seen_tag_db_filters.lock().unwrap().push(database_id);
        Ok(vec![KbTagCount {
            option_id: Uuid::nil(),
            name: "research".to_string(),
            color: Some("#10B981".to_string()),
            record_count: 7,
        }])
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

    async fn list_smart_rules(
        &self,
        user_id: &str,
        database_id: Uuid,
    ) -> Result<Vec<KbSmartRule>, KbError> {
        let now = Utc::now();
        Ok(vec![KbSmartRule {
            id: Uuid::nil(),
            database_id,
            name: "Auto Tag PDFs".to_string(),
            enabled: true,
            trigger_kind: KbSmartRuleTrigger::OnImport,
            schedule_interval_minutes: None,
            next_run_at: None,
            last_run_at: None,
            filter_query: "type:pdf".to_string(),
            actions: vec![KbSmartRuleAction::AddTags {
                tags: vec!["pdf".to_string()],
            }],
            created_by: user_id.to_string(),
            created_at: now,
            updated_at: now,
        }])
    }

    async fn create_smart_rule(
        &self,
        user_id: &str,
        cmd: CreateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        let now = Utc::now();
        Ok(KbSmartRule {
            id: Uuid::now_v7(),
            database_id: cmd.database_id,
            name: cmd.name,
            enabled: cmd.enabled,
            trigger_kind: cmd.trigger_kind,
            schedule_interval_minutes: None,
            next_run_at: None,
            last_run_at: None,
            filter_query: cmd.filter_query,
            actions: cmd.actions,
            created_by: user_id.to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    async fn update_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
        cmd: UpdateKbSmartRuleCommand,
    ) -> Result<KbSmartRule, KbError> {
        let now = Utc::now();
        Ok(KbSmartRule {
            id: rule_id,
            database_id: Uuid::nil(),
            name: cmd.name.unwrap_or_else(|| "Updated Rule".to_string()),
            enabled: cmd.enabled.unwrap_or(true),
            trigger_kind: cmd.trigger_kind.unwrap_or(KbSmartRuleTrigger::Manual),
            schedule_interval_minutes: None,
            next_run_at: None,
            last_run_at: None,
            filter_query: cmd.filter_query.unwrap_or_default(),
            actions: cmd.actions.unwrap_or_else(|| {
                vec![KbSmartRuleAction::AddTags {
                    tags: vec!["auto".to_string()],
                }]
            }),
            created_by: user_id.to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    async fn delete_smart_rule(&self, _user_id: &str, _rule_id: Uuid) -> Result<(), KbError> {
        Ok(())
    }

    async fn run_smart_rule(
        &self,
        user_id: &str,
        rule_id: Uuid,
    ) -> Result<KbSmartRuleRunResult, KbError> {
        let now = Utc::now();
        Ok(KbSmartRuleRunResult {
            rule: KbSmartRule {
                id: rule_id,
                database_id: Uuid::nil(),
                name: "Auto Tag PDFs".to_string(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::Manual,
                schedule_interval_minutes: None,
                next_run_at: None,
                last_run_at: None,
                filter_query: "type:pdf".to_string(),
                actions: vec![KbSmartRuleAction::AddTags {
                    tags: vec!["pdf".to_string()],
                }],
                created_by: user_id.to_string(),
                created_at: now,
                updated_at: now,
            },
            matched_count: 2,
            started_routine_ids: Vec::new(),
            failed_routine_ids: Vec::new(),
            modified_record_ids: vec!["rec-1".to_string(), "rec-2".to_string()],
        })
    }

    async fn run_due_scheduled_smart_rules(&self) -> Result<usize, KbError> {
        Ok(0)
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

#[tokio::test]
async fn router_serves_blobs_replicants_classify_tags_and_smart_rules() {
    let svc = Arc::new(StubKbService::default());

    // 1. Inline safe PDF blob preview + nosniff + ETag
    let blob_inline = app(svc.clone())
        .oneshot(req_with_user(Method::GET, "/records/doc-pdf/blob", None))
        .await
        .unwrap();
    assert_eq!(blob_inline.status(), StatusCode::OK);
    assert_eq!(
        blob_inline.headers().get(CONTENT_TYPE).unwrap(),
        "application/pdf"
    );
    assert_eq!(
        blob_inline.headers().get(CONTENT_DISPOSITION).unwrap(),
        "inline; filename=\"paper.pdf\""
    );
    assert_eq!(
        blob_inline.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(blob_inline.headers().get(ETAG).unwrap(), "\"sha-pdf-123\"");
    let pdf_bytes = blob_inline.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&pdf_bytes[..], b"%PDF-1.4\n%%EOF");

    // 2. ?download=true forces attachment disposition
    let blob_dl = app(svc.clone())
        .oneshot(req_with_user(
            Method::GET,
            "/records/doc-pdf/blob?download=true",
            None,
        ))
        .await
        .unwrap();
    assert_eq!(
        blob_dl.headers().get(CONTENT_DISPOSITION).unwrap(),
        "attachment; filename=\"paper.pdf\""
    );

    // 3. HTML MIME is never served inline and control/quote characters in filename are stripped
    let blob_html = app(svc.clone())
        .oneshot(req_with_user(Method::GET, "/records/xss-html/blob", None))
        .await
        .unwrap();
    assert_eq!(
        blob_html.headers().get(CONTENT_DISPOSITION).unwrap(),
        "attachment; filename=\"clipevil.html\""
    );

    // 4. Missing blob returns 404
    let blob_missing = app(svc.clone())
        .oneshot(req_with_user(Method::GET, "/records/missing/blob", None))
        .await
        .unwrap();
    assert_eq!(blob_missing.status(), StatusCode::NOT_FOUND);

    // 5. Replicant add & remove routes
    let add_rep = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            "/records/doc-1/replicants",
            Some(json!({ "groupId": "grp-secondary" })),
        ))
        .await
        .unwrap();
    assert_eq!(add_rep.status(), StatusCode::OK);
    let add_rep_json: Value =
        serde_json::from_slice(&add_rep.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(add_rep_json["isReplicant"], true);
    assert_eq!(add_rep_json["replicantGroupIds"], json!(["grp-secondary"]));

    let del_rep = app(svc.clone())
        .oneshot(req_with_user(
            Method::DELETE,
            "/records/doc-1/replicants/grp-secondary",
            None,
        ))
        .await
        .unwrap();
    assert_eq!(del_rep.status(), StatusCode::OK);
    let del_rep_json: Value =
        serde_json::from_slice(&del_rep.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(del_rep_json["isReplicant"], false);

    // 6. Classify route
    let classify_resp = app(svc.clone())
        .oneshot(req_with_user(Method::POST, "/records/doc-1/classify", None))
        .await
        .unwrap();
    assert_eq!(classify_resp.status(), StatusCode::OK);
    let classify_json: Value = serde_json::from_slice(
        &classify_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes(),
    )
    .unwrap();
    assert_eq!(classify_json["suggestedGroups"][0]["groupName"], "Research");
    assert_eq!(classify_json["suggestedTags"][0]["name"], "architecture");

    // 7. Database-wide tags route
    let db_id = Uuid::now_v7();
    let tags_resp = app(svc.clone())
        .oneshot(req_with_user(
            Method::GET,
            &format!("/tags?databaseId={db_id}"),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(tags_resp.status(), StatusCode::OK);
    let tags_json: Value =
        serde_json::from_slice(&tags_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(tags_json["tags"][0]["name"], "research");
    assert_eq!(tags_json["tags"][0]["recordCount"], 7);
    assert_eq!(*svc.seen_tag_db_filters.lock().unwrap(), vec![Some(db_id)]);

    // 8. Smart Rules CRUD + manual run routes
    let list_rules = app(svc.clone())
        .oneshot(req_with_user(
            Method::GET,
            &format!("/databases/{db_id}/smart-rules"),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(list_rules.status(), StatusCode::OK);

    let create_rule = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            "/smart-rules",
            Some(json!({
                "databaseId": db_id,
                "name": "Tag Invoices",
                "enabled": true,
                "triggerKind": "on_import",
                "filterQuery": "invoice",
                "actions": [{ "kind": "add_tags", "tags": ["finance"] }]
            })),
        ))
        .await
        .unwrap();
    assert_eq!(create_rule.status(), StatusCode::OK);
    let created_rule_json: Value =
        serde_json::from_slice(&create_rule.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    let rule_id = created_rule_json["id"].as_str().unwrap();

    let patch_rule = app(svc.clone())
        .oneshot(req_with_user(
            Method::PATCH,
            &format!("/smart-rules/{rule_id}"),
            Some(json!({ "enabled": false })),
        ))
        .await
        .unwrap();
    assert_eq!(patch_rule.status(), StatusCode::OK);

    let run_rule = app(svc.clone())
        .oneshot(req_with_user(
            Method::POST,
            &format!("/smart-rules/{rule_id}/run"),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(run_rule.status(), StatusCode::OK);
    let run_rule_json: Value =
        serde_json::from_slice(&run_rule.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(run_rule_json["matchedCount"], 2);

    let del_rule = app(svc)
        .oneshot(req_with_user(
            Method::DELETE,
            &format!("/smart-rules/{rule_id}"),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(del_rule.status(), StatusCode::OK);
}

#[test]
fn kb_openapi_registers_all_routes_and_schemas() {
    use utoipa::OpenApi;
    let spec = serde_json::to_value(super::KbApi::openapi()).unwrap();
    let paths = spec["paths"].as_object().unwrap();
    for expected_path in [
        "/kb/v1/bootstrap",
        "/kb/v1/databases",
        "/kb/v1/databases/{id}/smart-rules",
        "/kb/v1/groups",
        "/kb/v1/tags",
        "/kb/v1/records",
        "/kb/v1/records/{id}",
        "/kb/v1/records/{id}/blob",
        "/kb/v1/records/{id}/tags",
        "/kb/v1/records/{id}/replicants",
        "/kb/v1/records/{id}/replicants/{group_id}",
        "/kb/v1/records/{id}/classify",
        "/kb/v1/search",
        "/kb/v1/smart-groups",
        "/kb/v1/smart-groups/{id}",
        "/kb/v1/smart-groups/{id}/run",
        "/kb/v1/smart-rules",
        "/kb/v1/smart-rules/{id}",
        "/kb/v1/smart-rules/{id}/run",
    ] {
        assert!(
            paths.contains_key(expected_path),
            "missing path {expected_path}"
        );
    }

    let schemas = spec["components"]["schemas"].as_object().unwrap();
    for expected_schema in [
        "KbRecordSummary",
        "KbRecordDetail",
        "KbClassifyResponse",
        "KbSmartRule",
        "KbSmartRuleAction",
        "KbSmartRuleRunResult",
        "KbTagCount",
        "KbTagCountsResponse",
        "KbSmartRulesResponse",
        "CreateKbReplicantCommand",
        "CreateKbSmartRuleCommand",
        "UpdateKbSmartRuleCommand",
    ] {
        assert!(
            schemas.contains_key(expected_schema),
            "missing schema {expected_schema}"
        );
    }
}
