use super::{health, mount_at_root_and_prefix};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use tower::ServiceExt;

#[tokio::test]
async fn health_is_reachable_at_root_and_gateway_prefix() {
    for path in ["/health", "/contacts/health"] {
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
async fn social_router_is_mounted_at_root_and_gateway_prefix_and_fails_closed() {
    use std::sync::Arc;

    use axum::http::HeaderMap;
    use contacts_core::social::{InMemorySocialStore, SocialError, SocialFuture, SocialService};
    use contacts_inbound::social::{SocialAuthResolver, social_router};
    use uuid::Uuid;

    struct DenyAllSocialAuth;

    impl SocialAuthResolver for DenyAllSocialAuth {
        fn resolve_account_id<'a>(&'a self, _headers: &'a HeaderMap) -> SocialFuture<'a, Uuid> {
            Box::pin(async { Err(SocialError::Unauthorized) })
        }
    }

    let store = Arc::new(InMemorySocialStore::new());
    let service = Arc::new(SocialService::new(store));
    let auth = Arc::new(DenyAllSocialAuth);
    let router = mount_at_root_and_prefix(social_router(service, auth).merge(health::router()));

    for path in ["/social/contacts", "/contacts/social/contacts"] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
}
