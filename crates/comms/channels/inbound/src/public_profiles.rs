//! Axum HTTP router and auth resolver for RX-07 public profiles and published channels.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use channels_core::public_profiles::*;
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;

/// Cache-Control header applied to public profile and published channel responses.
pub const PUBLIC_PROFILE_CACHE_CONTROL: &str = "public, max-age=60, must-revalidate";

/// Resolves an authenticated [`ProfileActor`] from incoming HTTP headers.
///
/// Implementations must fail closed with [`PublicProfileError::Unauthorized`]
/// when no verified caller identity is present.
pub trait PublicProfileAuthResolver: Send + Sync {
    /// Authenticates the incoming request headers into a verified [`ProfileActor`].
    fn resolve_actor<'a>(&'a self, headers: &'a HeaderMap) -> StoreFuture<'a, ProfileActor>;
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

fn identical_not_found_response() -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    (
        StatusCode::NOT_FOUND,
        headers,
        Json(ErrorBody { error: "not_found" }),
    )
        .into_response()
}

fn error_to_response(err: PublicProfileError) -> Response {
    match err {
        PublicProfileError::NotFound => identical_not_found_response(),
        PublicProfileError::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: "unauthorized",
            }),
        )
            .into_response(),
        PublicProfileError::Forbidden
        | PublicProfileError::SubscriptionsClosed
        | PublicProfileError::SubscriptionApprovalRequired => (
            StatusCode::FORBIDDEN,
            Json(ErrorBody { error: "forbidden" }),
        )
            .into_response(),
        PublicProfileError::InvalidInput(_) => (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody {
                error: "invalid_input",
            }),
        )
            .into_response(),
        PublicProfileError::VersionConflict { .. } => (
            StatusCode::CONFLICT,
            Json(ErrorBody {
                error: "version_conflict",
            }),
        )
            .into_response(),
        PublicProfileError::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorBody {
                error: "internal_error",
            }),
        )
            .into_response(),
    }
}

fn public_projection_headers(allow_indexing: bool, version: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(PUBLIC_PROFILE_CACHE_CONTROL),
    );
    headers.insert(
        HeaderName::from_static("x-robots-tag"),
        if allow_indexing {
            HeaderValue::from_static("index, follow")
        } else {
            HeaderValue::from_static("noindex, nofollow")
        },
    );
    if let Ok(etag) = HeaderValue::from_str(&format!("\"v{version}\"")) {
        headers.insert(header::ETAG, etag);
    }
    headers
}

/// Builds the anonymous public projection HTTP router matching the `rox-one-web` contract:
/// - `GET /public/profiles/{handle}`
/// - `GET /public/profiles/{handle}/channels/{slug}`
pub fn public_profiles_router<S: PublicProfileStore + 'static>(
    service: Arc<PublicProfileService<S>>,
) -> Router {
    Router::new()
        .route(
            "/public/profiles/{handle}",
            get(get_public_profile_handler::<S>),
        )
        .route(
            "/public/profiles/{handle}/channels/{slug}",
            get(get_public_channel_handler::<S>),
        )
        .with_state(service)
}

struct ManagementState<S: PublicProfileStore, A: PublicProfileAuthResolver> {
    service: Arc<PublicProfileService<S>>,
    auth: Arc<A>,
}

impl<S: PublicProfileStore, A: PublicProfileAuthResolver> Clone for ManagementState<S, A> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            auth: Arc::clone(&self.auth),
        }
    }
}

/// Builds the authenticated profile, channel publication, and subscription HTTP router.
pub fn public_profiles_management_router<S, A>(
    service: Arc<PublicProfileService<S>>,
    auth: Arc<A>,
) -> Router
where
    S: PublicProfileStore + 'static,
    A: PublicProfileAuthResolver + 'static,
{
    let state = ManagementState { service, auth };
    Router::new()
        .route(
            "/account/profile",
            patch(patch_account_profile_handler::<S, A>),
        )
        .route(
            "/teams/{team_id}/profile",
            patch(patch_team_profile_handler::<S, A>),
        )
        .route(
            "/account/channels/publish",
            post(publish_account_channel_handler::<S, A>),
        )
        .route(
            "/account/channels/{slug}/unpublish",
            post(unpublish_account_channel_handler::<S, A>),
        )
        .route(
            "/teams/{team_id}/channels/publish",
            post(publish_team_channel_handler::<S, A>),
        )
        .route(
            "/teams/{team_id}/channels/{slug}/unpublish",
            post(unpublish_team_channel_handler::<S, A>),
        )
        .route(
            "/public/profiles/{handle}/channels/{slug}/subscribe",
            post(subscribe_channel_handler::<S, A>),
        )
        .route(
            "/channel-subscriptions",
            get(list_subscriptions_handler::<S, A>),
        )
        .route(
            "/channel-subscriptions/{published_channel_id}",
            patch(update_subscription_handler::<S, A>)
                .delete(unsubscribe_channel_handler::<S, A>),
        )
        .route(
            "/channel-subscriptions/{published_channel_id}/feed",
            get(read_subscribed_feed_handler::<S, A>),
        )
        .with_state(state)
}

/// Builds a combined HTTP router mounting both anonymous public projections and
/// authenticated profile/publication/subscription management routes.
pub fn full_public_profiles_router<S, A>(
    service: Arc<PublicProfileService<S>>,
    auth: Arc<A>,
) -> Router
where
    S: PublicProfileStore + 'static,
    A: PublicProfileAuthResolver + 'static,
{
    public_profiles_router(Arc::clone(&service))
        .merge(public_profiles_management_router(service, auth))
}

async fn get_public_profile_handler<S: PublicProfileStore>(
    State(service): State<Arc<PublicProfileService<S>>>,
    Path(handle): Path<String>,
) -> Response {
    match service.get_public_profile(&handle).await {
        Ok(projection) => {
            let headers =
                public_projection_headers(projection.allow_indexing, &projection.version);
            (StatusCode::OK, headers, Json(projection)).into_response()
        }
        Err(err) => error_to_response(err),
    }
}

async fn get_public_channel_handler<S: PublicProfileStore>(
    State(service): State<Arc<PublicProfileService<S>>>,
    Path((handle, slug)): Path<(String, String)>,
) -> Response {
    match service.get_public_channel(&handle, &slug).await {
        Ok(page) => {
            let headers =
                public_projection_headers(page.profile.allow_indexing, &page.profile.version);
            (StatusCode::OK, headers, Json(page)).into_response()
        }
        Err(err) => error_to_response(err),
    }
}

async fn patch_account_profile_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Json(input): Json<UpdatePublicProfileInput>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    let owner = ProfileOwner::account(actor.account_id);
    match state
        .service
        .update_public_profile(&actor, owner, input)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn patch_team_profile_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path(team_id): Path<Uuid>,
    Json(input): Json<UpdatePublicProfileInput>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    let owner = ProfileOwner::team(team_id);
    match state
        .service
        .update_public_profile(&actor, owner, input)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn publish_account_channel_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Json(input): Json<PublishChannelInput>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    let owner = ProfileOwner::account(actor.account_id);
    match state.service.publish_channel(&actor, owner, input).await {
        Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn unpublish_account_channel_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    let owner = ProfileOwner::account(actor.account_id);
    match state.service.unpublish_channel(&actor, owner, &slug).await {
        Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn publish_team_channel_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path(team_id): Path<Uuid>,
    Json(input): Json<PublishChannelInput>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    let owner = ProfileOwner::team(team_id);
    match state.service.publish_channel(&actor, owner, input).await {
        Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn unpublish_team_channel_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path((team_id, slug)): Path<(Uuid, String)>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    let owner = ProfileOwner::team(team_id);
    match state.service.unpublish_channel(&actor, owner, &slug).await {
        Ok(outcome) => (StatusCode::OK, Json(outcome)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn subscribe_channel_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path((handle, slug)): Path<(String, String)>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .subscribe_channel(&actor, &handle, &slug)
        .await
    {
        Ok(sub) => (StatusCode::OK, Json(sub)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn unsubscribe_channel_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path(published_channel_id): Path<Uuid>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .unsubscribe_channel(&actor, published_channel_id)
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn update_subscription_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path(published_channel_id): Path<Uuid>,
    Json(input): Json<UpdateSubscriptionInput>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .update_subscription(&actor, published_channel_id, input)
        .await
    {
        Ok(sub) => (StatusCode::OK, Json(sub)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn read_subscribed_feed_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
    Path(published_channel_id): Path<Uuid>,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .read_subscribed_feed(&actor, published_channel_id)
        .await
    {
        Ok(feed) => (StatusCode::OK, Json(feed)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn list_subscriptions_handler<S, A>(
    State(state): State<ManagementState<S, A>>,
    headers: HeaderMap,
) -> Response
where
    S: PublicProfileStore,
    A: PublicProfileAuthResolver,
{
    let actor = match state.auth.resolve_actor(&headers).await {
        Ok(actor) => actor,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_active_subscribed_feeds(&actor).await {
        Ok(feeds) => (StatusCode::OK, Json(feeds)).into_response(),
        Err(err) => error_to_response(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[tokio::test]
    async fn public_profiles_http_router_enforces_contract_and_auth() {
        use axum::body::Body;
        use axum::http::{HeaderMap, Request, StatusCode};
        use http_body_util::BodyExt as _;
        use tower::ServiceExt as _;

        struct TestAuthResolver {
            tokens: HashMap<String, ProfileActor>,
        }

        impl PublicProfileAuthResolver for TestAuthResolver {
            fn resolve_actor<'a>(
                &'a self,
                headers: &'a HeaderMap,
            ) -> StoreFuture<'a, ProfileActor> {
                Box::pin(async move {
                    let token = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.strip_prefix("Bearer "));
                    token
                        .and_then(|t| self.tokens.get(t).cloned())
                        .ok_or(PublicProfileError::Unauthorized)
                })
            }
        }

        let store = Arc::new(InMemoryPublicProfileStore::new());
        let service = Arc::new(PublicProfileService::new(Arc::clone(&store)));
        let alice_id = Uuid::now_v7();
        let bob_id = Uuid::now_v7();
        let alice_owner = ProfileOwner::account(alice_id);
        store.bind_active_handle("alice", alice_owner).unwrap();

        let mut tokens = HashMap::new();
        tokens.insert("alice-token".to_owned(), ProfileActor::account(alice_id));
        tokens.insert("bob-token".to_owned(), ProfileActor::account(bob_id));
        let auth = Arc::new(TestAuthResolver { tokens });
        let router = full_public_profiles_router(Arc::clone(&service), auth);

        // Unauthenticated PATCH fails closed with 401.
        let unauth_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/account/profile")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"expectedVersion":0,"visibility":"public"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

        // Alice publishes her profile via PATCH /account/profile.
        let patch_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/account/profile")
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"expectedVersion":0,"visibility":"public","displayName":"Alice","showRoxEmail":true,"allowIndexing":false}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(patch_resp.status(), StatusCode::OK);

        // Alice publishes a channel.
        let pub_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/account/channels/publish")
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"channelId":"{}","slug":"news","title":"News","subscriptionPolicy":"open"}}"#,
                        Uuid::now_v7()
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);

        // GET /public/profiles/alice/channels/news returns { profile, channel } + headers.
        let ch_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/public/profiles/alice/channels/news")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ch_resp.status(), StatusCode::OK);
        assert_eq!(
            ch_resp.headers().get("cache-control").unwrap(),
            PUBLIC_PROFILE_CACHE_CONTROL
        );
        assert_eq!(
            ch_resp.headers().get("x-robots-tag").unwrap(),
            "noindex, nofollow"
        );
        let ch_bytes = ch_resp.into_body().collect().await.unwrap().to_bytes();
        let ch_json: serde_json::Value = serde_json::from_slice(&ch_bytes).unwrap();
        assert_eq!(ch_json["profile"]["handle"], "alice");
        assert_eq!(ch_json["profile"]["roxEmail"], "alice@rox.one");
        assert_eq!(ch_json["channel"]["slug"], "news");
        assert_eq!(ch_json["channel"]["published"], true);

        // Bob subscribes via POST /public/profiles/alice/channels/news/subscribe.
        let sub_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/public/profiles/alice/channels/news/subscribe")
                    .header("authorization", "Bearer bob-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sub_resp.status(), StatusCode::OK);
        let sub_bytes = sub_resp.into_body().collect().await.unwrap().to_bytes();
        let sub_json: serde_json::Value = serde_json::from_slice(&sub_bytes).unwrap();
        let published_channel_id = sub_json["publishedChannelId"].as_str().unwrap();

        // Bob reads feed while published -> 200 OK.
        let feed_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/channel-subscriptions/{published_channel_id}/feed"
                    ))
                    .header("authorization", "Bearer bob-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(feed_resp.status(), StatusCode::OK);

        // Alice unpublishes -> Bob's feed and anonymous channel route immediately return 404.
        let unpub_resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/account/channels/news/unpublish")
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unpub_resp.status(), StatusCode::OK);

        let feed_after = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/channel-subscriptions/{published_channel_id}/feed"
                    ))
                    .header("authorization", "Bearer bob-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(feed_after.status(), StatusCode::NOT_FOUND);

        let public_after = router
            .oneshot(
                Request::builder()
                    .uri("/public/profiles/alice/channels/news")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(public_after.status(), StatusCode::NOT_FOUND);
    }
}
