use std::sync::{Arc, Mutex};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header::CONTENT_TYPE},
    response::IntoResponse as _,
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
    capture::{
        KbCaptureFailure, KbCaptureService, KbExternalItem, KbRecordWriter, KbSourceFetcher,
        KbSourceRequest,
    },
    models::{
        CaptureSource, CreateKbRecordCommand, InboxState, KbError, KbRecordSummary,
        kb_record_uri,
    },
};

use super::{KbCaptureHttpError, KbCaptureRouterState, kb_capture_router};

const VALID_KEY: &str = "kb-capture-test-internal-key";
const ALICE: &str = "macro|kb-capture-alice@rox.one";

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
            fusion_user_id: "fusion-kb-capture-test".to_string(),
            organization_id: None,
            permissions: None,
        }))
    }
}

#[derive(Default)]
struct RecordingWriter {
    calls: Mutex<Vec<(String, CreateKbRecordCommand)>>,
}

impl KbRecordWriter for RecordingWriter {
    async fn create_record(
        &self,
        user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> Result<KbRecordSummary, KbError> {
        let now = Utc::now();
        let summary = KbRecordSummary {
            id: "rec-1".to_string(),
            uri: kb_record_uri("rec-1"),
            kb_database_id: cmd.database_id.unwrap_or_else(Uuid::nil),
            group_id: cmd.group_id.clone(),
            group_name: None,
            replicant_group_ids: vec![],
            is_replicant: false,
            name: cmd.title.clone().unwrap_or_default(),
            file_type: "md".to_string(),
            mime_type: None,
            uploaded: false,
            content_location: None,
            inbox_state: InboxState::Inbox,
            capture_source: cmd.capture_source.unwrap_or(CaptureSource::Upload),
            source_url: cmd.source_url.clone(),
            byte_size: 4,
            snippet: String::new(),
            rank: 0.0,
            tags: vec![],
            created_at: now,
            updated_at: now,
        };
        self.calls
            .lock()
            .expect("lock")
            .push((user_id.to_string(), cmd));
        Ok(summary)
    }
}

/// Returns one article for public URLs and refuses everything else like the HTTP adapter.
struct FakeFetcher;

impl KbSourceFetcher for FakeFetcher {
    async fn fetch(
        &self,
        request: &KbSourceRequest,
    ) -> Result<Vec<KbExternalItem>, KbCaptureFailure> {
        match request {
            KbSourceRequest::Url { url, .. } if url.contains("127.0.0.1") => {
                Err(KbCaptureFailure::BlockedTarget(url.clone()))
            }
            KbSourceRequest::Url { url, .. } if url.contains("down.example") => {
                Err(KbCaptureFailure::Upstream("upstream returned 503".into()))
            }
            KbSourceRequest::Url { url, .. } => Ok(vec![KbExternalItem {
                canonical_url: url.clone(),
                title: "Readable article".to_string(),
                author: None,
                published_at: None,
                tags: vec![],
                markdown_body: "Article body".to_string(),
                content_sha256: "sha".to_string(),
            }]),
            _ => Ok(vec![]),
        }
    }
}

fn app(writer: Arc<RecordingWriter>) -> axum::Router {
    kb_capture_router(KbCaptureRouterState::new(
        Arc::new(KbCaptureService::new(writer, FakeFetcher)),
        RoxAuthorizationState::new(Arc::new(FakeAuthorizationService)),
    ))
}

fn capture_request(body: Value, authenticated: bool) -> Request<Body> {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/capture")
        .header(CONTENT_TYPE, "application/json");
    if authenticated {
        builder = builder
            .header(INTERNAL_API_KEY_HEADER, VALID_KEY)
            .header(INTERNAL_MACRO_USER_ID_HEADER, ALICE);
    }
    builder.body(Body::from(body.to_string())).expect("request")
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

#[tokio::test]
async fn capture_stores_fetched_article_for_the_caller() {
    let writer = Arc::new(RecordingWriter::default());
    let response = app(writer.clone())
        .oneshot(capture_request(
            json!({
                "kind": "web_page",
                "url": "https://example.com/post",
                "groupId": "grp-1",
                "tags": ["reading"]
            }),
            true,
        ))
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(body["fetchedCount"], 1);
    assert_eq!(body["records"][0]["sourceUrl"], "https://example.com/post");
    assert_eq!(body["records"][0]["captureSource"], "web_clipper");

    let calls = writer.calls.lock().expect("lock");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, ALICE);
    assert_eq!(calls[0].1.group_id.as_deref(), Some("grp-1"));
    assert_eq!(calls[0].1.tags, vec!["web-clip", "reading"]);
}

#[tokio::test]
async fn capture_maps_failures_to_http_statuses() {
    let writer = Arc::new(RecordingWriter::default());
    let cases = [
        (json!({ "kind": "feed" }), StatusCode::BAD_REQUEST),
        (
            json!({ "kind": "web_page", "url": "http://127.0.0.1/admin" }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "kind": "reddit", "url": "https://down.example/r/x" }),
            StatusCode::BAD_GATEWAY,
        ),
        (
            json!({ "kind": "telegram_export", "payload": "{}" }),
            StatusCode::BAD_GATEWAY,
        ),
    ];
    for (body, expected) in cases {
        let response = app(writer.clone())
            .oneshot(capture_request(body.clone(), true))
            .await
            .expect("response");
        assert_eq!(response.status(), expected, "{body}");
    }
    assert!(writer.calls.lock().expect("lock").is_empty());

    assert_eq!(
        KbCaptureHttpError::from(KbCaptureFailure::Kb(KbError::NotFound))
            .into_response()
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn capture_requires_authentication() {
    let writer = Arc::new(RecordingWriter::default());
    let response = app(writer.clone())
        .oneshot(capture_request(
            json!({ "kind": "web_page", "url": "https://example.com/post" }),
            false,
        ))
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(writer.calls.lock().expect("lock").is_empty());
}
