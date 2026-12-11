//! Axum HTTP router and auth resolver for RX-08 social relationships.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use contacts_core::social::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

/// Resolves the authenticated caller's opaque `account_id` from incoming HTTP headers.
///
/// Implementations must fail closed with [`SocialError::Unauthorized`] when no
/// verified account identity is present.
pub trait SocialAuthResolver: Send + Sync {
    /// Authenticates incoming HTTP headers into an opaque `account_id`.
    fn resolve_account_id<'a>(&'a self, headers: &'a HeaderMap) -> SocialFuture<'a, Uuid>;
}

struct SocialRouterState<S: SocialStore, A: SocialAuthResolver> {
    service: Arc<SocialService<S>>,
    auth: Arc<A>,
}

impl<S: SocialStore, A: SocialAuthResolver> Clone for SocialRouterState<S, A> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            auth: Arc::clone(&self.auth),
        }
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

fn error_to_response(err: SocialError) -> Response {
    match err {
        SocialError::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: "unauthorized",
            }),
        )
            .into_response(),
        SocialError::Forbidden => (
            StatusCode::FORBIDDEN,
            Json(ErrorBody { error: "forbidden" }),
        )
            .into_response(),
        SocialError::Blocked => {
            (StatusCode::FORBIDDEN, Json(ErrorBody { error: "blocked" })).into_response()
        }
        SocialError::DmNotAllowed(_) => (
            StatusCode::FORBIDDEN,
            Json(ErrorBody {
                error: "dm_not_allowed",
            }),
        )
            .into_response(),
        SocialError::DmRequestPending => (
            StatusCode::FORBIDDEN,
            Json(ErrorBody {
                error: "dm_request_pending",
            }),
        )
            .into_response(),
        SocialError::NotFound => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody { error: "not_found" }),
        )
            .into_response(),
        SocialError::InvalidInput(_) => (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody {
                error: "invalid_input",
            }),
        )
            .into_response(),
        SocialError::InvalidState(_) => (
            StatusCode::CONFLICT,
            Json(ErrorBody {
                error: "invalid_state",
            }),
        )
            .into_response(),
        SocialError::RateLimited {
            retry_after_secs, ..
        } => {
            let mut headers = HeaderMap::new();
            if let Ok(val) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                headers.insert(header::RETRY_AFTER, val);
            }
            (
                StatusCode::TOO_MANY_REQUESTS,
                headers,
                Json(ErrorBody {
                    error: "rate_limited",
                }),
            )
                .into_response()
        }
        SocialError::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorBody {
                error: "internal_error",
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchQueryParams {
    q: String,
    limit: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct BlockAccountBody {
    reason: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DmPolicyBody {
    dm_policy: DmPolicy,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SendDmMessageBody {
    body: String,
}

/// Builds the RX-08 social relationships HTTP router exposing the Contacts tabs
/// (`All`, `Friends`, `Requests`, `Subscriptions`, `Blocked`), search, DM policy/check,
/// deterministic DM threads, and abuse reports.
pub fn social_router<S, A>(service: Arc<SocialService<S>>, auth: Arc<A>) -> Router
where
    S: SocialStore + 'static,
    A: SocialAuthResolver + 'static,
{
    let state = SocialRouterState { service, auth };
    Router::new()
        // Tab: All (personal contact book) & search
        .route("/social/contacts", get(list_contact_book_handler::<S, A>))
        .route(
            "/social/contacts/{target_account_id}",
            get(get_contact_book_entry_handler::<S, A>)
                .put(upsert_contact_book_entry_handler::<S, A>)
                .delete(delete_contact_book_entry_handler::<S, A>),
        )
        .route("/social/search", get(search_social_handler::<S, A>))
        // Tab: Friends & Requests
        .route("/social/friends", get(list_friends_handler::<S, A>))
        .route(
            "/social/friends/{peer_account_id}",
            delete(remove_friend_handler::<S, A>),
        )
        .route(
            "/social/friends/requests",
            get(list_friend_requests_handler::<S, A>),
        )
        .route(
            "/social/friends/requests/{target_account_id}",
            post(send_friend_request_handler::<S, A>),
        )
        .route(
            "/social/friends/requests/{peer_account_id}/accept",
            post(accept_friend_request_handler::<S, A>),
        )
        .route(
            "/social/friends/requests/{peer_account_id}/decline",
            post(decline_friend_request_handler::<S, A>),
        )
        .route(
            "/social/friends/requests/{peer_account_id}/cancel",
            post(cancel_friend_request_handler::<S, A>),
        )
        // Tab: Subscriptions
        .route(
            "/social/subscriptions",
            get(list_subscriptions_handler::<S, A>),
        )
        .route(
            "/social/subscriptions/{published_channel_id}",
            post(subscribe_channel_handler::<S, A>).delete(unsubscribe_channel_handler::<S, A>),
        )
        // Tab: Blocked
        .route("/social/blocked", get(list_blocked_handler::<S, A>))
        .route(
            "/social/blocked/{target_account_id}",
            post(block_account_handler::<S, A>).delete(unblock_account_handler::<S, A>),
        )
        // DM Policy, DM Check, and deterministic DM Thread ("Message" action)
        .route(
            "/social/dm/policy",
            get(get_dm_policy_handler::<S, A>).put(set_dm_policy_handler::<S, A>),
        )
        .route(
            "/social/dm/check/{target_account_id}",
            get(check_dm_access_handler::<S, A>),
        )
        .route(
            "/social/dm/threads/{target_account_id}",
            post(get_or_create_dm_thread_handler::<S, A>),
        )
        .route(
            "/social/dm/threads/{target_account_id}/messages",
            post(send_dm_message_handler::<S, A>),
        )
        .route(
            "/social/dm/threads/{peer_account_id}/accept",
            post(accept_dm_request_handler::<S, A>),
        )
        .route(
            "/social/dm/threads/{peer_account_id}/decline",
            post(decline_dm_request_handler::<S, A>),
        )
        // Abuse Reports
        .route(
            "/social/reports",
            get(list_my_reports_handler::<S, A>).post(submit_report_handler::<S, A>),
        )
        .with_state(state)
}

async fn list_contact_book_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_contact_book(actor).await {
        Ok(entries) => (StatusCode::OK, Json(entries)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn get_contact_book_entry_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .get_contact_book_entry(actor, actor, target_account_id)
        .await
    {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn upsert_contact_book_entry_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
    Json(body): Json<UpsertContactBookInput>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .upsert_contact_book_entry(actor, target_account_id, body)
        .await
    {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn delete_contact_book_entry_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .remove_contact_book_entry(actor, target_account_id)
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn search_social_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Query(params): Query<SearchQueryParams>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .search_contacts_and_public(actor, &params.q, params.limit)
        .await
    {
        Ok(hits) => (StatusCode::OK, Json(hits)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn list_friends_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_friends(actor).await {
        Ok(friends) => (StatusCode::OK, Json(friends)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn remove_friend_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(peer_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.remove_friend(actor, peer_account_id).await {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn list_friend_requests_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_friend_requests(actor).await {
        Ok(tab) => (StatusCode::OK, Json(tab)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn send_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .send_friend_request(actor, target_account_id)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn accept_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(peer_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .accept_friend_request(actor, peer_account_id)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn decline_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(peer_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .decline_friend_request(actor, peer_account_id)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn cancel_friend_request_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(peer_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .cancel_friend_request(actor, peer_account_id)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn list_subscriptions_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_subscriptions(actor).await {
        Ok(subs) => (StatusCode::OK, Json(subs)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn subscribe_channel_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(published_channel_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .subscribe_to_channel(actor, published_channel_id)
        .await
    {
        Ok(sub) => (StatusCode::OK, Json(sub)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn unsubscribe_channel_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(published_channel_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .unsubscribe_from_channel(actor, published_channel_id)
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn list_blocked_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_blocked_accounts(actor).await {
        Ok(rows) => (StatusCode::OK, Json(rows)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn block_account_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
    body: Option<Json<BlockAccountBody>>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    let reason = body.and_then(|Json(b)| b.reason);
    match state
        .service
        .block_account(actor, target_account_id, reason)
        .await
    {
        Ok(record) => (StatusCode::OK, Json(record)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn unblock_account_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .unblock_account(actor, target_account_id)
        .await
    {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn get_dm_policy_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.get_dm_policy(actor).await {
        Ok(dm_policy) => (StatusCode::OK, Json(DmPolicyBody { dm_policy })).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn set_dm_policy_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Json(body): Json<DmPolicyBody>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.set_dm_policy(actor, body.dm_policy).await {
        Ok(dm_policy) => (StatusCode::OK, Json(DmPolicyBody { dm_policy })).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn check_dm_access_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .check_dm_access(actor, target_account_id)
        .await
    {
        Ok(check) => (StatusCode::OK, Json(check)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn get_or_create_dm_thread_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .get_or_create_dm_thread(actor, target_account_id)
        .await
    {
        Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn send_dm_message_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(target_account_id): Path<Uuid>,
    Json(payload): Json<SendDmMessageBody>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .send_dm_message(actor, target_account_id, &payload.body)
        .await
    {
        Ok(msg) => (StatusCode::CREATED, Json(msg)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn accept_dm_request_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(peer_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .accept_dm_request(actor, peer_account_id)
        .await
    {
        Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn decline_dm_request_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Path(peer_account_id): Path<Uuid>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state
        .service
        .decline_dm_request(actor, peer_account_id)
        .await
    {
        Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn submit_report_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
    Json(input): Json<CreateAbuseReportInput>,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.submit_abuse_report(actor, input).await {
        Ok(report) => (StatusCode::CREATED, Json(report)).into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn list_my_reports_handler<S: SocialStore, A: SocialAuthResolver>(
    State(state): State<SocialRouterState<S, A>>,
    headers: HeaderMap,
) -> Response {
    let actor = match state.auth.resolve_account_id(&headers).await {
        Ok(id) => id,
        Err(err) => return error_to_response(err),
    };
    match state.service.list_my_abuse_reports(actor).await {
        Ok(reports) => (StatusCode::OK, Json(reports)).into_response(),
        Err(err) => error_to_response(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn seed_account(
        store: &InMemorySocialStore,
        handle: &str,
        display_name: &str,
        visibility: SocialProfileVisibility,
        show_rox_email: bool,
        dm_policy: DmPolicy,
        external_login_email: &str,
    ) -> Uuid {
        let account_id = Uuid::now_v7();
        store.register_account(AccountDirectoryRecord {
            account_id,
            handle: Some(handle.to_owned()),
            display_name: Some(display_name.to_owned()),
            avatar_url: Some(format!("https://cdn.rox.one/avatars/{handle}.png")),
            visibility,
            show_rox_email,
            dm_policy,
            external_login_email: Some(external_login_email.to_owned()),
            team_memberships: vec![Uuid::now_v7()],
        });
        account_id
    }


    #[tokio::test]
    async fn t12_social_http_router_tabs_dm_check_reports_and_rate_limit() {
        use axum::body::Body;
        use axum::http::{HeaderMap, Request, StatusCode};
        use http_body_util::BodyExt;
        use tower::ServiceExt;

        struct MapAuth {
            tokens: HashMap<String, Uuid>,
        }

        impl SocialAuthResolver for MapAuth {
            fn resolve_account_id<'a>(&'a self, headers: &'a HeaderMap) -> SocialFuture<'a, Uuid> {
                Box::pin(async move {
                    let token = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.strip_prefix("Bearer "));
                    token
                        .and_then(|t| self.tokens.get(t).copied())
                        .ok_or(SocialError::Unauthorized)
                })
            }
        }

        let store = Arc::new(InMemorySocialStore::new());
        let alice = seed_account(
            &store,
            "alice",
            "Alice",
            SocialProfileVisibility::Public,
            true,
            DmPolicy::Requests,
            "alice.private@example.com",
        );
        let bob = seed_account(
            &store,
            "bob",
            "Bob",
            SocialProfileVisibility::Public,
            false,
            DmPolicy::Requests,
            "bob.private@example.org",
        );

        let service = Arc::new(SocialService::with_rate_limits(
            Arc::clone(&store),
            SocialRateLimitConfig {
                search: SocialRateLimitRule {
                    max_requests: 1,
                    window_secs: 60,
                },
                ..SocialRateLimitConfig::default()
            },
        ));
        let auth = Arc::new(MapAuth {
            tokens: HashMap::from([
                ("alice-token".to_owned(), alice),
                ("bob-token".to_owned(), bob),
            ]),
        });
        let app = social_router(service, auth);

        // Unauthenticated requests fail closed with 401.
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/social/contacts")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Upsert contact book entry + read All tab.
        let put_contact = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/social/contacts/{bob}"))
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"nickname":"B","privateNote":"secret","tags":["team"],"isFavorite":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_contact.status(), StatusCode::OK);
        let body = put_contact.into_body().collect().await.unwrap().to_bytes();
        let body_str = std::str::from_utf8(&body).unwrap();
        assert!(!body_str.contains("bob.private@example.org"));

        // DM check endpoint returns RequireMessageRequest for non-friend Bob.
        let dm_check = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/social/dm/check/{bob}"))
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dm_check.status(), StatusCode::OK);
        let dm_bytes = dm_check.into_body().collect().await.unwrap().to_bytes();
        let dm_json: serde_json::Value = serde_json::from_slice(&dm_bytes).unwrap();
        assert_eq!(dm_json["decision"], "require_message_request");

        // Abuse report endpoint returns 201 Created.
        let report_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/social/reports")
                    .header("authorization", "Bearer alice-token")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"targetKind":"account","targetId":"{bob}","category":"spam","summary":"test"}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(report_resp.status(), StatusCode::CREATED);

        // Search works once, then returns 429 Too Many Requests with Retry-After header.
        let first_search = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/social/search?q=bob")
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(first_search.status(), StatusCode::OK);

        let second_search = app
            .oneshot(
                Request::builder()
                    .uri("/social/search?q=bob")
                    .header("authorization", "Bearer alice-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(second_search.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(second_search.headers().contains_key("retry-after"));
    }
}
