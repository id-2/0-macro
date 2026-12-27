use super::{health, mount_at_root_and_prefix, swagger_ui};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use tower::ServiceExt;

#[test]
fn historical_import_requires_a_personal_non_program_session() -> anyhow::Result<()> {
    use axum::response::IntoResponse;
    use rox_authorization_core::models::{CredentialOrigin, RoxUserAuthentication};
    use rox_user_id::user_id::RoxUserIdStr;

    let mut user = RoxUserAuthentication {
        origin: CredentialOrigin::Session,
        agent_id: None,
        agent_via: None,
        routine_id: None,
        artifact_id: None,
        rox_user_id: RoxUserIdStr::parse_from_str("macro|user@example.com")?,
        user_context: Default::default(),
    };
    let mut headers = axum::http::HeaderMap::new();
    assert!(super::email::imports::require_owner_session(&user, &headers).is_ok());
    for origin in [
        CredentialOrigin::UserApiKey,
        CredentialOrigin::RoxApiJwt,
        CredentialOrigin::ScopedMacroApiJwt,
        CredentialOrigin::Internal,
        CredentialOrigin::Bot,
        CredentialOrigin::Harness,
    ] {
        user.origin = origin;
        assert_eq!(
            IntoResponse::into_response(
                super::email::imports::require_owner_session(&user, &headers).unwrap_err()
            )
            .status(),
            StatusCode::FORBIDDEN
        );
    }
    user.origin = CredentialOrigin::Session;
    user.agent_id = Some(uuid::Uuid::now_v7().to_string().parse()?);
    assert_eq!(
        IntoResponse::into_response(
            super::email::imports::require_owner_session(&user, &headers).unwrap_err()
        )
        .status(),
        StatusCode::FORBIDDEN
    );
    user.agent_id = None;
    user.routine_id = Some(uuid::Uuid::now_v7());
    assert_eq!(
        IntoResponse::into_response(
            super::email::imports::require_owner_session(&user, &headers).unwrap_err()
        )
        .status(),
        StatusCode::FORBIDDEN
    );
    user.routine_id = None;
    user.artifact_id = Some(uuid::Uuid::now_v7());
    assert_eq!(
        IntoResponse::into_response(
            super::email::imports::require_owner_session(&user, &headers).unwrap_err()
        )
        .status(),
        StatusCode::FORBIDDEN
    );
    user.artifact_id = None;
    headers.insert("x-macro-code-execution", "true".parse()?);
    assert_eq!(
        IntoResponse::into_response(
            super::email::imports::require_owner_session(&user, &headers).unwrap_err()
        )
        .status(),
        StatusCode::FORBIDDEN
    );
    Ok(())
}

#[tokio::test]
async fn historical_import_extractor_failures_keep_the_bounded_json_contract() -> anyhow::Result<()>
{
    use super::email::imports::{ImportApiError, ListImportsQuery};
    use axum::{
        Json,
        body::Bytes,
        extract::{
            DefaultBodyLimit, Path, Query,
            rejection::{BytesRejection, JsonRejection, PathRejection, QueryRejection},
        },
        http::Method,
        routing::{post, put},
    };
    use email_core::mail_import::models::ImportControl;
    use pagination_types::Base64Str;

    async fn json_body(
        body: Result<Json<ImportControl>, JsonRejection>,
    ) -> Result<(), ImportApiError> {
        let _ = body?;
        Ok(())
    }
    async fn path(path: Result<Path<uuid::Uuid>, PathRejection>) -> Result<(), ImportApiError> {
        let _ = path?;
        Ok(())
    }
    async fn bytes(body: Result<Bytes, BytesRejection>) -> Result<(), ImportApiError> {
        let _ = body?;
        Ok(())
    }
    async fn query(
        query: Result<Query<ListImportsQuery>, QueryRejection>,
    ) -> Result<(), ImportApiError> {
        let Query(query) = query?;
        let _ = query.into_cursor()?;
        Ok(())
    }
    let app = Router::new()
        .route("/control", post(json_body).layer(DefaultBodyLimit::max(64)))
        .route("/job/{id}", get(path))
        .route("/upload", put(bytes).layer(DefaultBodyLimit::max(4)))
        .route("/imports", get(query));
    let mut cases = vec![
        (
            Method::POST,
            "/control",
            Some("application/json"),
            b"{".to_vec(),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            Method::POST,
            "/control",
            Some("application/json"),
            br#"{"action":"do-not-reflect"}"#.to_vec(),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            Method::POST,
            "/control",
            None,
            br#"{"action":"start"}"#.to_vec(),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            Method::POST,
            "/control",
            Some("application/json"),
            vec![b' '; 65],
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
        ),
        (
            Method::GET,
            "/job/not-a-uuid",
            None,
            Vec::new(),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            Method::PUT,
            "/upload",
            Some("application/octet-stream"),
            vec![0; 5],
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
        ),
        (
            Method::GET,
            "/imports?cursor=do-not-reflect&cursor=again",
            None,
            Vec::new(),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            Method::GET,
            "/imports?unexpected=do-not-reflect",
            None,
            Vec::new(),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
    ];
    let invalid_values = [
        serde_json::json!({"id": "not-a-uuid", "created_at": "2020-01-01T00:00:00Z"}),
        serde_json::json!({"id": "01900000-0000-7000-8000-000000000001", "created_at": "not-a-date"}),
        serde_json::json!({"id": "01900000-0000-7000-8000-000000000001", "created_at": "2020-01-01T00:00:00.1234567Z"}),
        serde_json::json!({"id": "01900000-0000-7000-8000-000000000001", "created_at": "2020-01-01T00:00:00.0000000001Z"}),
        serde_json::json!({"id": "01900000-0000-7000-8000-000000000001", "created_at": "2020-01-01T00:00:00Z", "unexpected": "do-not-reflect"}),
    ];
    let cursor_paths: Vec<_> = ["do-not-reflect".to_owned(), "a".repeat(513)]
        .into_iter()
        .chain(invalid_values.map(|value| Base64Str::encode_json(value).type_erase()))
        .map(|cursor| format!("/imports?cursor={}", urlencoding::encode(&cursor)))
        .collect();
    cases.extend(cursor_paths.iter().map(|path| {
        (
            Method::GET,
            path.as_str(),
            None,
            Vec::new(),
            StatusCode::BAD_REQUEST,
            "invalid",
        )
    }));
    for (method, path, content_type, body, status, code) in cases {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(content_type) = content_type {
            request = request.header("content-type", content_type);
        }
        let response = app.clone().oneshot(request.body(Body::from(body))?).await?;
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()["content-type"], "application/json");
        let body = axum::body::to_bytes(response.into_body(), 1024).await?;
        let json: serde_json::Value = serde_json::from_slice(&body)?;
        assert_eq!(json["code"], code);
        assert!(
            json["message"]
                .as_str()
                .is_some_and(|text| text.len() <= 128)
        );
        assert!(!String::from_utf8_lossy(&body).contains("do-not-reflect"));
    }
    Ok(())
}

async fn ok() -> &'static str {
    "ok"
}

fn sample_app() -> Router {
    mount_at_root_and_prefix(
        Router::new()
            .route("/health", get(ok))
            .route("/email/messages", get(ok))
            .route("/gmail/webhook", get(ok))
            .route("/internal/ping", get(ok)),
    )
}

async fn get_status(app: Router, path: &str) -> StatusCode {
    app.oneshot(
        Request::builder()
            .uri(path)
            .method("GET")
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap()
    .status()
}

#[tokio::test]
async fn health_is_reachable_at_root_and_gateway_prefix() {
    for path in ["/health", "/email/health"] {
        let response = mount_at_root_and_prefix(health::router())
            .oneshot(
                Request::builder()
                    .uri(path)
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK, "{path}");
    }
}

#[tokio::test]
async fn existing_paths_stay_and_are_also_served_under_the_prefix() {
    for path in [
        "/health",
        "/email/health",
        "/email/messages",
        "/email/email/messages",
        "/gmail/webhook",
        "/email/gmail/webhook",
        "/internal/ping",
        "/email/internal/ping",
    ] {
        assert_eq!(
            get_status(sample_app(), path).await,
            StatusCode::OK,
            "{path}"
        );
    }
}

#[tokio::test]
async fn unprefixed_unknown_path_is_not_rewritten_onto_the_prefix() {
    let response = mount_at_root_and_prefix(health::router())
        .oneshot(
            Request::builder()
                .uri("/missing")
                .method("GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn openapi_is_served_at_root_and_gateway_prefix() {
    let api = swagger_ui();

    for uri in ["/api-doc/openapi.json", "/email/api-doc/openapi.json"] {
        let response = api
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK, "{uri}");
    }
}

#[tokio::test]
async fn historical_import_item_openapi_keeps_legacy_put_and_declares_keyed_get()
-> anyhow::Result<()> {
    let response = swagger_ui()
        .oneshot(
            Request::builder()
                .uri("/api-doc/openapi.json")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
    let spec: serde_json::Value = serde_json::from_slice(&body)?;
    let path = &spec["paths"]["/email/imports/{id}/items/{key}"];

    assert_eq!(path["put"]["operationId"], "upload_mail_import_item");
    assert_eq!(
        path["put"]["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ImportJob"
    );
    let parameters = path["put"]["parameters"].as_array().unwrap();
    let receipt = parameters
        .iter()
        .find(|parameter| parameter["name"] == "receipt")
        .expect("compact uploads are an explicit opt-in");
    assert_eq!(receipt["in"], "query");
    assert_ne!(receipt["required"], true);

    assert_eq!(path["get"]["operationId"], "get_mail_import_item");
    assert_eq!(
        path["get"]["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ImportItemReceipt"
    );
    let fields = spec["components"]["schemas"]["ImportItemReceipt"]["properties"]
        .as_object()
        .unwrap();
    assert_eq!(
        fields
            .keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from([
            "item",
            "job_id",
            "job_state",
            "target_link_id",
            "updated_at"
        ])
    );
    Ok(())
}

/// Prod exports spans at INFO and above, so the API's request span must be
/// an INFO server span carrying the matched route.
#[tokio::test]
async fn api_requests_export_an_info_server_span_with_the_route() {
    use opentelemetry::trace::{SpanKind, TracerProvider as _};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
    use tracing_subscriber::{Layer as _, filter::LevelFilter, layer::SubscriberExt as _};

    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(exporter.clone())
        .build();
    let subscriber = tracing_subscriber::registry().with(
        tracing_opentelemetry::layer()
            .with_tracer(provider.tracer("email-api-test"))
            .with_filter(LevelFilter::INFO),
    );
    let _guard = tracing::subscriber::set_default(subscriber);
    let app = mount_at_root_and_prefix(super::traced(
        Router::new().route("/outlook/webhook/{attempt}", axum::routing::post(ok)),
    ));
    let request = || {
        Request::builder()
            .uri("/email/outlook/webhook/0195f0a6-8a0e-7cc2-8f39-6f0b5d6a2e10")
            .method("POST")
            .body(Body::empty())
            .unwrap()
    };
    // The first request registers the span's callsite. Another test thread
    // may have cached a "never" interest for it, so recompute it and measure
    // the second request.
    app.clone().oneshot(request()).await.unwrap();
    tracing::callsite::rebuild_interest_cache();
    exporter.reset();

    // The response body holds the request span open; dropping it ends it.
    let status = app.oneshot(request()).await.unwrap().status();
    assert_eq!(status, StatusCode::OK);

    let spans = exporter.get_finished_spans().unwrap();
    let [span] = spans.as_slice() else {
        panic!("expected one exported span, got {spans:?}");
    };
    assert_eq!(span.span_kind, SpanKind::Server);
    let route = span
        .attributes
        .iter()
        .find(|attribute| attribute.key.as_str() == "http.route")
        .map(|attribute| attribute.value.to_string());
    assert_eq!(route.as_deref(), Some("/email/outlook/webhook/{attempt}"));
}
