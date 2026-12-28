use axum::{
    Router,
    body::Body,
    http::{Request, header},
    routing::get,
};
use tower::ServiceExt;

use super::*;

#[tokio::test]
async fn a_browser_may_send_its_trace_context() {
    let app = Router::new()
        .route("/", get(|| async {}))
        .layer(cors_layer());
    let preflight = Request::builder()
        .method(Method::OPTIONS)
        .uri("/")
        .header(header::ORIGIN, "https://app.rox.one")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
        .header(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            "authorization,traceparent,tracestate",
        )
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(preflight).await.unwrap();

    let headers = response.headers();
    assert_eq!(
        headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://app.rox.one"
    );
    let allowed = headers[header::ACCESS_CONTROL_ALLOW_HEADERS]
        .to_str()
        .unwrap();
    for name in ["authorization", "traceparent", "tracestate"] {
        assert!(allowed.split(',').any(|it| it.trim() == name), "{name}");
    }
}
