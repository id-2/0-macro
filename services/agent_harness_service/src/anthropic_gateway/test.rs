use std::sync::Mutex;

use ai_billing_core::DisabledAiAdmissionService;
use axum::{body::to_bytes, http::Request as HttpRequest};
use tower::ServiceExt;
use {
    agent_session_core::model::AgentSessionId, agent_session_core::ports::AgentSessionRepo,
    agent_session_core::testing::InMemoryAgentSessionRepo,
    agent_session_core::testing::test_agent_session,
};
use {ai_usage_core::UsageAmount, ai_usage_core::UsageEvent};

use super::*;

const UPSTREAM_SSE: &str = "event: message_start\n\
data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"claude-sonnet-5\",\"content\":[],\"usage\":{\"input_tokens\":25,\"cache_creation_input_tokens\":100,\"cache_read_input_tokens\":4000,\"output_tokens\":1}}}\n\
\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}\n\
\n\
event: message_delta\n\
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":15}}\n\
\n\
event: message_stop\n\
data: {\"type\":\"message_stop\"}\n\
\n";

const UPSTREAM_JSON: &str = r#"{"id":"msg_2","type":"message","role":"assistant","model":"claude-haiku-4-5-20251001","content":[{"type":"text","text":"hi"}],"stop_reason":"end_turn","usage":{"input_tokens":9,"cache_creation_input_tokens":0,"cache_read_input_tokens":2,"output_tokens":5}}"#;

/// What the fake Anthropic saw of one request.
#[derive(Debug, Clone)]
struct SeenRequest {
    path: String,
    headers: HeaderMap,
    body: String,
}

#[derive(Default)]
struct RecordingUsage(Mutex<Vec<UsageEvent>>);

impl UsageRecorder for RecordingUsage {
    fn record(&self, event: UsageEvent) {
        self.0.lock().unwrap().push(event);
    }
}

/// Serves a canned SSE stream (split into several writes) for streaming
/// requests and a canned JSON message otherwise, recording each request.
async fn fake_anthropic() -> (String, Arc<Mutex<Vec<SeenRequest>>>) {
    let seen = Arc::new(Mutex::new(Vec::<SeenRequest>::new()));
    let recorded = seen.clone();
    let app = Router::new().fallback(move |request: Request| {
        let recorded = recorded.clone();
        async move {
            let (parts, body) = request.into_parts();
            let body =
                String::from_utf8(to_bytes(body, usize::MAX).await.unwrap().to_vec()).unwrap();
            let streaming = body.contains("\"stream\":true");
            recorded.lock().unwrap().push(SeenRequest {
                path: parts.uri.path().to_owned(),
                headers: parts.headers,
                body,
            });

            let mut response = if streaming {
                let pieces: Vec<Result<axum::body::Bytes, std::io::Error>> = UPSTREAM_SSE
                    .as_bytes()
                    .chunks(37)
                    .map(|piece| Ok(axum::body::Bytes::copy_from_slice(piece)))
                    .collect();
                let mut response = Response::new(Body::from_stream(futures::stream::iter(pieces)));
                response.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/event-stream; charset=utf-8"),
                );
                response
            } else {
                let mut response = Response::new(Body::from(UPSTREAM_JSON));
                response.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                );
                response
            };
            response
                .headers_mut()
                .insert("request-id", HeaderValue::from_static("req_upstream_1"));
            response.headers_mut().insert(
                "anthropic-organization-id",
                HeaderValue::from_static("org-secret"),
            );
            response
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{address}"), seen)
}

/// The computer the fake directory says serves every bot.
const COMPUTER: ComputerId =
    ComputerId::new_from_uuid(uuid::uuid!("0198f1a4-7b1c-7000-8000-000000000001"));

/// Answers every bot with the same computer, or none.
struct FixedComputer(Option<ComputerId>);

impl BotComputers for FixedComputer {
    async fn computer_for(&self, _bot: BotId) -> sqlx::Result<Option<ComputerId>> {
        Ok(self.0)
    }
}

/// Hands each usage event to the test as it is recorded.
struct UsageEvents(tokio::sync::mpsc::UnboundedSender<UsageEvent>);

impl UsageRecorder for UsageEvents {
    fn record(&self, event: UsageEvent) {
        self.0.send(event).unwrap();
    }
}

/// An upstream whose one streamed response is fed by the test.
async fn fed_anthropic(body: tokio::sync::mpsc::Receiver<axum::body::Bytes>) -> String {
    let body = Arc::new(Mutex::new(Some(body)));
    let app = Router::new().fallback(move || {
        let mut receiver = body.lock().unwrap().take().unwrap();
        async move {
            let chunks = futures::stream::poll_fn(move |context| receiver.poll_recv(context))
                .map(Ok::<_, std::io::Error>);
            let mut response = Response::new(Body::from_stream(chunks));
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/event-stream"),
            );
            response
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{address}")
}

#[tokio::test]
async fn a_caller_that_hangs_up_mid_stream_is_still_billed_for_the_whole_response() {
    let (feed, body) = tokio::sync::mpsc::channel(4);
    let upstream_url = fed_anthropic(body).await;
    let repo = InMemoryAgentSessionRepo::new();
    let session = test_agent_session(AgentSessionId::new());
    repo.insert_session(session.clone());
    repo.set_egress_token_hash(session.id, &SessionToken::new("session-secret").hash())
        .await
        .unwrap();
    let (recorded, mut events) = tokio::sync::mpsc::unbounded_channel();
    let app = router(
        GatewayState::new(
            Arc::new(repo),
            FixedComputer(Some(COMPUTER)),
            Arc::new(DisabledAiAdmissionService),
            Arc::new(UsageEvents(recorded)),
            &upstream_url,
            "upstream-key",
        )
        .unwrap(),
    );

    let (start, rest) =
        UPSTREAM_SSE.split_at(UPSTREAM_SSE.find("event: content_block_delta").unwrap());
    feed.send(axum::body::Bytes::from_static(start.as_bytes()))
        .await
        .unwrap();
    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(
                    r#"{"model":"claude-sonnet-5","max_tokens":1024,"stream":true,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let mut caller = response.into_body().into_data_stream();
    assert!(caller.next().await.unwrap().is_ok());
    drop(caller);

    feed.send(axum::body::Bytes::from_static(rest.as_bytes()))
        .await
        .unwrap();
    drop(feed);

    let event = events.recv().await.unwrap();
    assert_eq!(
        event.amount,
        UsageAmount::Tokens {
            input: 25,
            output: 15,
            cache_read: 4000,
            cache_write: 100,
        }
    );
}

async fn gateway(upstream_url: &str) -> (Router, AgentSession, Arc<RecordingUsage>) {
    gateway_with(upstream_url, Some(COMPUTER)).await
}

/// A gateway whose one session's bot runs on `computer`.
async fn gateway_with(
    upstream_url: &str,
    computer: Option<ComputerId>,
) -> (Router, AgentSession, Arc<RecordingUsage>) {
    let mut session = test_agent_session(AgentSessionId::new());
    session.harness = "roxd".into();
    gateway_for(upstream_url, computer, session).await
}

/// A gateway serving `session`, whose bot runs on `computer`.
async fn gateway_for(
    upstream_url: &str,
    computer: Option<ComputerId>,
    session: AgentSession,
) -> (Router, AgentSession, Arc<RecordingUsage>) {
    gateway_admitting(
        upstream_url,
        computer,
        session,
        Arc::new(DisabledAiAdmissionService),
    )
    .await
}

/// A gateway serving `session`, whose bot runs on `computer`, admitting
/// calls through `admission`.
async fn gateway_admitting(
    upstream_url: &str,
    computer: Option<ComputerId>,
    session: AgentSession,
    admission: Arc<dyn AiAdmissionService>,
) -> (Router, AgentSession, Arc<RecordingUsage>) {
    let (state, usage) = gateway_state(upstream_url, computer, &session, admission).await;
    (router(state), session, usage)
}

/// The state of a gateway serving `session`, whose bot runs on `computer`,
/// admitting calls through `admission`.
async fn gateway_state(
    upstream_url: &str,
    computer: Option<ComputerId>,
    session: &AgentSession,
    admission: Arc<dyn AiAdmissionService>,
) -> (
    GatewayState<InMemoryAgentSessionRepo, FixedComputer>,
    Arc<RecordingUsage>,
) {
    let repo = InMemoryAgentSessionRepo::new();
    repo.insert_session(session.clone());
    repo.set_egress_token_hash(session.id, &SessionToken::new("session-secret").hash())
        .await
        .unwrap();
    let usage = Arc::new(RecordingUsage::default());
    let state = GatewayState::new(
        Arc::new(repo),
        FixedComputer(computer),
        admission,
        usage.clone(),
        upstream_url,
        "upstream-key",
    )
    .unwrap();
    (state, usage)
}

/// The rollout gates selling computers, not using them: a teammate outside it,
/// or anyone once it is off, still runs Claude on a team computer.
#[tokio::test]
async fn a_flag_off_teammate_on_a_team_computer_is_forwarded() {
    let (upstream_url, seen) = fake_anthropic().await;
    // Nothing about the rollout is consulted.
    let (app, _session, _usage) = gateway_with(&upstream_url, Some(COMPUTER)).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(
                    r#"{"model":"claude-sonnet-5","max_tokens":16,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_session_off_a_macro_computer_is_refused_before_anthropic_is_called() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, usage) = gateway_with(&upstream_url, None).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(
                    r#"{"model":"claude-sonnet-5","max_tokens":16,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["error"]["type"], "permission_error");
    assert!(seen.lock().unwrap().is_empty());
    assert!(usage.0.lock().unwrap().is_empty());
}

/// opencode in a managed sandbox sends its session token as its Anthropic API
/// key and names Haiku by its undated alias; the sandbox is Macro's, so no
/// computer is asked for.
#[tokio::test]
async fn a_sandboxed_coder_session_is_forwarded_on_its_token_as_api_key() {
    let _staff = rox_user_id::staff::ScopedStaffGrant::grant(STAFF);
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, session, usage) =
        gateway_for(&upstream_url, None, sandboxed_coder_session(STAFF)).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("x-api-key", "session-secret")
                .body(Body::from(
                    r#"{"model":"claude-haiku-4-5","max_tokens":16,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].headers["x-api-key"], "upstream-key");
    let events = usage.0.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].model, "claude-haiku-4-5");
    assert_eq!(&events[0].user, session.owner_user().unwrap());
}

/// A Macro staff member: the owner of a sandboxed coder session the gateway
/// serves, and the brain routes' teammate creator.
const STAFF: &str = "macro|admin@rox.one";

fn sandboxed_coder_session(owner: &'static str) -> AgentSession {
    let mut session = test_agent_session(AgentSessionId::new());
    session.bot_id = bot_id::ROX_CODER_BOT_ID;
    session.harness = "opencode".into();
    session.owner_id = model_owner::Owner::User(
        rox_user_id::user_id::RoxUserIdStr::parse_from_str(owner).unwrap(),
    );
    session
}

/// The sandboxed coder is Macro staff's only: a session of it owned by anyone
/// else is refused on both endpoints before Anthropic is called or anything
/// is recorded, whichever way its token is sent.
#[tokio::test]
async fn a_sandboxed_coder_session_owned_outside_staff_is_refused() {
    for path in [
        "/anthropic/v1/messages",
        "/anthropic/v1/messages/count_tokens",
    ] {
        for header in ["x-api-key", "authorization"] {
            let (upstream_url, seen) = fake_anthropic().await;
            let (app, _session, usage) = gateway_for(
                &upstream_url,
                Some(COMPUTER),
                sandboxed_coder_session("macro|owner@example.com"),
            )
            .await;
            let value = match header {
                "authorization" => "Bearer session-secret",
                _ => "session-secret",
            };

            let response = app
                .oneshot(
                    HttpRequest::post(path)
                        .header(header, value)
                        .body(Body::from(
                            r#"{"model":"claude-haiku-4-5","max_tokens":16,"messages":[]}"#,
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path} {header}");
            let body: serde_json::Value =
                serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                    .unwrap();
            assert_eq!(body["error"]["type"], "permission_error");
            assert!(seen.lock().unwrap().is_empty(), "{path} {header}");
            assert!(usage.0.lock().unwrap().is_empty(), "{path} {header}");
        }
    }
}

/// A token in `x-api-key` opens nothing a bearer would not: off a computer and
/// outside Macro's sandbox, the session is still refused.
#[tokio::test]
async fn a_token_as_api_key_off_a_computer_is_still_refused() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, _usage) = gateway_with(&upstream_url, None).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("x-api-key", "session-secret")
                .body(Body::from(
                    r#"{"model":"claude-sonnet-5","max_tokens":16,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn streams_messages_through_with_our_key_and_records_usage() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, session, usage) = gateway(&upstream_url).await;
    let request_body = r#"{"model":"claude-sonnet-5","max_tokens":1024,"stream":true,"messages":[{"role":"user","content":"hi"}]}"#;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .header("x-api-key", "caller-key")
                .header("cookie", "session=caller")
                .header("anthropic-version", "2023-06-01")
                .header("anthropic-beta", "claude-code-20250219")
                .header("anthropic-beta", "interleaved-thinking-2025-05-14")
                .header("content-type", "application/json")
                .body(Body::from(request_body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["content-type"],
        "text/event-stream; charset=utf-8"
    );
    assert_eq!(response.headers()["request-id"], "req_upstream_1");
    assert!(
        response
            .headers()
            .get("anthropic-organization-id")
            .is_none()
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(std::str::from_utf8(&body).unwrap(), UPSTREAM_SSE);

    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/v1/messages");
    assert_eq!(seen[0].body, request_body);
    assert_eq!(seen[0].headers["x-api-key"], "upstream-key");
    assert_eq!(seen[0].headers["anthropic-version"], "2023-06-01");
    let betas: Vec<&str> = seen[0]
        .headers
        .get_all("anthropic-beta")
        .iter()
        .map(|value| value.to_str().unwrap())
        .collect();
    assert_eq!(
        betas,
        ["claude-code-20250219", "interleaved-thinking-2025-05-14"]
    );
    assert!(seen[0].headers.get("authorization").is_none());
    assert!(seen[0].headers.get("cookie").is_none());

    let events = usage.0.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].feature, AiFeature::AgentSession);
    assert_eq!(&events[0].user, session.owner_user().unwrap());
    assert_eq!(events[0].entity, Some(session.id.as_uuid()));
    assert_eq!(events[0].model, "claude-sonnet-5");
    assert_eq!(
        events[0].amount,
        UsageAmount::Tokens {
            input: 25,
            output: 15,
            cache_read: 4000,
            cache_write: 100,
        }
    );
}

#[tokio::test]
async fn non_streaming_messages_record_usage_under_the_priced_model() {
    let (upstream_url, _seen) = fake_anthropic().await;
    let (app, _session, usage) = gateway(&upstream_url).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .header("anthropic-version", "2023-06-01")
                .body(Body::from(
                    r#"{"model":"claude-haiku-4-5-20251001","max_tokens":16,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(std::str::from_utf8(&body).unwrap(), UPSTREAM_JSON);
    let events = usage.0.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].model, "claude-haiku-4-5");
    assert_eq!(
        events[0].amount,
        UsageAmount::Tokens {
            input: 9,
            output: 5,
            cache_read: 2,
            cache_write: 0,
        }
    );
}

#[tokio::test]
async fn sonnet_5_5_messages_are_forwarded_and_metered_under_the_priced_model() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, usage) = gateway(&upstream_url).await;
    let request = r#"{"model":"claude-sonnet-5-5","max_tokens":16,"messages":[]}"#;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(request))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let requests = seen.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/v1/messages");
    assert_eq!(requests[0].body, request);
    let events = usage.0.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].model, "claude-sonnet-5-5");
    assert_eq!(
        events[0].amount,
        UsageAmount::Tokens {
            input: 9,
            output: 5,
            cache_read: 2,
            cache_write: 0,
        }
    );
}

#[tokio::test]
async fn count_tokens_is_forwarded_without_recording_usage() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, usage) = gateway(&upstream_url).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages/count_tokens")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(r#"{"model":"claude-opus-5-5","messages":[]}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(seen.lock().unwrap()[0].path, "/v1/messages/count_tokens");
    assert!(usage.0.lock().unwrap().is_empty());
}

/// Refuses every owner: its allowance is used up.
struct AllowanceExhausted;

impl AiAdmissionService for AllowanceExhausted {
    fn admit<'a>(
        &'a self,
        _user: &'a rox_user_id::user_id::RoxUserIdStr<'_>,
        _feature: AiFeature,
    ) -> ai_billing_core::AdmissionFuture<'a> {
        Box::pin(async {
            Err(AiAdmissionError::Denied(
                ai_billing_core::DenyReason::AllowanceExhausted,
            ))
        })
    }
}

/// `count_tokens` spends no tokens but does spend Macro's rate limit: an
/// owner without allowance is refused it like a message.
#[tokio::test]
async fn count_tokens_from_an_owner_without_allowance_reaches_nothing() {
    let (upstream_url, seen) = fake_anthropic().await;
    let mut session = test_agent_session(AgentSessionId::new());
    session.harness = "roxd".into();
    let (app, _session, usage) = gateway_admitting(
        &upstream_url,
        Some(COMPUTER),
        session,
        Arc::new(AllowanceExhausted),
    )
    .await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages/count_tokens")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(r#"{"model":"claude-opus-5-5","messages":[]}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["error"]["type"], "permission_error");
    assert!(seen.lock().unwrap().is_empty());
    assert!(usage.0.lock().unwrap().is_empty());
}

/// An upstream that starts every streamed answer at once, sends a ping once
/// `stage` reaches [`PINGED`], and finishes once it reaches [`FINISHED`];
/// how many requests reached it.
async fn held_anthropic(
    stage: tokio::sync::watch::Receiver<u8>,
) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
    let reached = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&reached);
    let app = Router::new().fallback(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let stage = stage.clone();
        async move {
            let (start, rest) =
                UPSTREAM_SSE.split_at(UPSTREAM_SSE.find("event: content_block_delta").unwrap());
            let first = futures::stream::once(std::future::ready(Ok::<_, std::io::Error>(
                axum::body::Bytes::from_static(start.as_bytes()),
            )));
            let reached = |at: u8, chunk: &'static str| {
                let mut stage = stage.clone();
                futures::stream::once(async move {
                    let _ = stage.wait_for(|stage| *stage >= at).await;
                    Ok(axum::body::Bytes::from_static(chunk.as_bytes()))
                })
            };
            let ping = reached(PINGED, "event: ping\ndata: {\"type\": \"ping\"}\n\n");
            let last = reached(FINISHED, rest);
            let mut response = Response::new(Body::from_stream(first.chain(ping).chain(last)));
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/event-stream"),
            );
            response
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{address}"), reached)
}

/// [`held_anthropic`]'s stage at which its answers send a ping: a caller that
/// hung up is noticed on the next chunk.
const PINGED: u8 = 1;
/// [`held_anthropic`]'s stage at which its answers finish.
const FINISHED: u8 = 2;

/// A streamed message on the session token.
fn streamed() -> HttpRequest<Body> {
    HttpRequest::post("/anthropic/v1/messages")
        .header("authorization", "Bearer session-secret")
        .body(Body::from(
            r#"{"model":"claude-sonnet-5","max_tokens":1024,"stream":true,"messages":[]}"#,
        ))
        .unwrap()
}

/// A `count_tokens` call on the session token.
fn counted() -> HttpRequest<Body> {
    HttpRequest::post("/anthropic/v1/messages/count_tokens")
        .header("authorization", "Bearer session-secret")
        .body(Body::from(r#"{"model":"claude-opus-5-5","messages":[]}"#))
        .unwrap()
}

/// `response` is a refusal to retry after `retry_after` seconds.
async fn assert_rate_limited(response: Response, retry_after: u64) {
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        response.headers()[header::RETRY_AFTER],
        retry_after.to_string()
    );
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["error"]["type"], "rate_limit_error");
}

/// Every owner's calls upstream, as the gateway counts them.
type HeldCalls = tokio::sync::watch::Receiver<
    std::collections::HashMap<rox_user_id::user_id::RoxUserIdStr<'static>, limits::Held>,
>;

/// Wait until the owners' calls upstream add up to `live` and `draining`.
async fn held_calls(held: &mut HeldCalls, live: u16, draining: u16) {
    held.wait_for(|held| {
        held.values()
            .fold((0, 0), |(l, d), calls| (l + calls.live, d + calls.draining))
            == (live, draining)
    })
    .await
    .unwrap();
}

/// A gateway for a session on a Macro computer, admitting every call, and
/// its owners' calls upstream.
async fn watched_gateway(upstream_url: &str) -> (Router, HeldCalls) {
    let mut session = test_agent_session(AgentSessionId::new());
    session.harness = "roxd".into();
    let (state, _usage) = gateway_state(
        upstream_url,
        Some(COMPUTER),
        &session,
        Arc::new(DisabledAiAdmissionService),
    )
    .await;
    let held = state.limits.watch();
    (router(state), held)
}

/// Usage is recorded only when an answer ends, so calls in flight all pass
/// admission against the same allowance: past the cap, an owner's calls are
/// refused, `count_tokens` included, before Anthropic sees them. A finished
/// answer gives its slot back.
#[tokio::test]
async fn an_owners_calls_beyond_the_cap_in_flight_are_refused_and_never_reach_anthropic() {
    let (stage, staged) = tokio::sync::watch::channel(0);
    let (upstream_url, reached) = held_anthropic(staged).await;
    let (app, mut held) = watched_gateway(&upstream_url).await;

    let mut running = Vec::new();
    for _ in 0..limits::MAX_CALLS_IN_FLIGHT {
        let response = app.clone().oneshot(streamed()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        running.push(response);
    }

    for request in [streamed(), counted()] {
        let response = app.clone().oneshot(request).await.unwrap();
        assert_rate_limited(response, limits::IN_FLIGHT_RETRY_AFTER.as_secs()).await;
    }
    assert_eq!(
        reached.load(std::sync::atomic::Ordering::SeqCst),
        usize::from(limits::MAX_CALLS_IN_FLIGHT)
    );

    // The calls already running are untouched.
    stage.send(FINISHED).unwrap();
    for response in running {
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(body.ends_with(b"event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n"));
    }

    // Once they end, their slots are free again.
    held_calls(&mut held, 0, 0).await;
    let response = app.clone().oneshot(streamed()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    to_bytes(response.into_body(), usize::MAX).await.unwrap();
}

/// An interrupted answer is still read to its end so it is billed, but it
/// stops holding a live slot, so interrupts don't lock the owner out. Those
/// drains are capped too: an owner can't keep spending upstream by starting
/// and abandoning calls.
#[tokio::test]
async fn an_interrupted_answer_frees_its_live_slot_until_the_draining_cap_is_full() {
    let (stage, staged) = tokio::sync::watch::channel(0);
    let (upstream_url, reached) = held_anthropic(staged).await;
    let (app, mut held) = watched_gateway(&upstream_url).await;
    let (live_cap, draining_cap) = (limits::MAX_CALLS_IN_FLIGHT, limits::MAX_CALLS_DRAINING);

    // A live cap's worth of calls, all interrupted.
    let mut interrupted = Vec::new();
    for _ in 0..live_cap {
        let response = app.clone().oneshot(streamed()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        interrupted.push(response);
    }
    held_calls(&mut held, live_cap, 0).await;
    drop(interrupted);
    stage.send(PINGED).unwrap();
    held_calls(&mut held, 0, live_cap).await;

    // The owner can start as many again, until the drains fill their cap.
    for _ in live_cap..draining_cap {
        let response = app.clone().oneshot(streamed()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
    held_calls(&mut held, 0, draining_cap).await;
    let response = app.clone().oneshot(streamed()).await.unwrap();
    assert_rate_limited(response, limits::IN_FLIGHT_RETRY_AFTER.as_secs()).await;
    assert_eq!(
        reached.load(std::sync::atomic::Ordering::SeqCst),
        usize::from(draining_cap)
    );

    // Drains that end make room again.
    stage.send(FINISHED).unwrap();
    held_calls(&mut held, 0, 0).await;
    let response = app.clone().oneshot(streamed()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    to_bytes(response.into_body(), usize::MAX).await.unwrap();
}

/// `count_tokens` spends no tokens, so it is paced on its own: a burst, then
/// a refusal saying when to retry.
#[tokio::test]
async fn count_tokens_past_its_burst_is_refused_until_the_next_interval() {
    let (upstream_url, _seen) = fake_anthropic().await;
    let (app, _session, _usage) = gateway(&upstream_url).await;

    let mut allowed = 0;
    let refused = loop {
        let response = app.clone().oneshot(counted()).await.unwrap();
        if response.status() != StatusCode::OK {
            break response;
        }
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        allowed += 1;
    };
    // A slow run may earn a call back each interval, never fewer than a burst.
    assert!(allowed >= limits::COUNT_TOKENS_BURST, "{allowed}");
    assert_rate_limited(refused, limits::COUNT_TOKENS_INTERVAL.as_secs()).await;
}

/// A call refused for allowance gives its slot back and spends no
/// `count_tokens` pace.
#[tokio::test]
async fn calls_refused_for_allowance_hold_no_slot_and_spend_no_pace() {
    let (upstream_url, seen) = fake_anthropic().await;
    let mut session = test_agent_session(AgentSessionId::new());
    session.harness = "roxd".into();
    let (app, _session, _usage) = gateway_admitting(
        &upstream_url,
        Some(COMPUTER),
        session,
        Arc::new(AllowanceExhausted),
    )
    .await;

    let refusals = (0..=limits::MAX_CALLS_IN_FLIGHT)
        .map(|_| streamed())
        .chain((0..=limits::COUNT_TOKENS_BURST).map(|_| counted()));
    for request in refusals {
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    assert!(seen.lock().unwrap().is_empty());
}

/// A wake sends its trace context with each model request, so the
/// gateway's span joins the wake's trace; the header goes no further.
#[tokio::test]
async fn a_request_with_trace_context_is_spanned_in_that_trace_and_not_forwarded() {
    opentelemetry::global::set_text_map_propagator(
        opentelemetry_sdk::propagation::TraceContextPropagator::new(),
    );
    let crate::test_spans::ExportedSpans { exporter, provider } =
        crate::test_spans::exported_spans();
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, _usage) = gateway(&upstream_url).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages/count_tokens")
                .header("authorization", "Bearer session-secret")
                .header(
                    "traceparent",
                    "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
                )
                .body(Body::from(r#"{"model":"claude-opus-5-5","messages":[]}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(seen.lock().unwrap()[0].headers.get("traceparent").is_none());
    provider.force_flush().unwrap();
    // Other tests' spans land in this exporter too: this one is found by its trace.
    let spans = exporter.get_finished_spans().unwrap();
    let span = spans
        .iter()
        .find(|span| {
            span.name == "anthropic_gateway.count_tokens"
                && span.span_context.trace_id().to_string() == "4bf92f3577b34da6a3ce929d0e0e4736"
        })
        .expect("the gateway's span is in the caller's trace");
    assert_eq!(span.parent_span_id.to_string(), "00f067aa0ba902b7");
}

#[tokio::test]
async fn a_model_off_the_allowlist_is_refused_before_anthropic_is_called() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, usage) = gateway(&upstream_url).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer session-secret")
                .body(Body::from(
                    r#"{"model":"claude-opus-4-6","max_tokens":16,"messages":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "type": "error",
            "error": {
                "type": "invalid_request_error",
                "message": "model `claude-opus-4-6` is not available on Macro credits; use one of: claude-opus-4-8, claude-sonnet-4-6, claude-opus-5-5, claude-opus-5, claude-sonnet-5-5, claude-sonnet-5, claude-haiku-4-5-20251001, claude-haiku-4-5, claude-fable-5-1",
            },
        })
    );
    assert!(seen.lock().unwrap().is_empty());
    assert!(usage.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_retired_model_is_refused_with_its_replacement() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, usage) = gateway(&upstream_url).await;

    for (model, message) in [
        (
            "claude-sonnet-4-5",
            "model `claude-sonnet-4-5` is retired; use `claude-sonnet-5-5`",
        ),
        (
            "claude-3-opus-20240229",
            "model `claude-3-opus-20240229` is retired; use `claude-opus-5-5`",
        ),
    ] {
        let response = app
            .clone()
            .oneshot(
                HttpRequest::post("/anthropic/v1/messages")
                    .header("authorization", "Bearer session-secret")
                    .body(Body::from(format!(
                        r#"{{"model":"{model}","max_tokens":16,"messages":[]}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{model}");
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "type": "error",
                "error": { "type": "invalid_request_error", "message": message },
            })
        );
    }
    assert!(seen.lock().unwrap().is_empty());
    assert!(usage.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_unknown_token_is_refused() {
    let (upstream_url, seen) = fake_anthropic().await;
    let (app, _session, _usage) = gateway(&upstream_url).await;

    let response = app
        .oneshot(
            HttpRequest::post("/anthropic/v1/messages")
                .header("authorization", "Bearer not-a-session")
                .body(Body::from(r#"{"model":"claude-sonnet-5","messages":[]}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(body["error"]["type"], "authentication_error");
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn bundled_claude_models_reach_upstream_and_keep_their_billing_model() {
    for model in ["claude-opus-4-8", "claude-sonnet-4-6"] {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, _, usage) = gateway(&upstream_url).await;
        let body = serde_json::json!({"model": model, "max_tokens": 16, "messages": [{"role": "user", "content": "hi"}]}).to_string();
        let response = app
            .oneshot(
                HttpRequest::post("/anthropic/v1/messages")
                    .header("authorization", "Bearer session-secret")
                    .header("content-type", "application/json")
                    .body(Body::from(body.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].body, body);
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].model, model);
    }
}

mod brain_route {
    use super::*;
    use crate::anthropic_gateway::brain::{
        BrainAuthenticator, BrainCaller, BrainExecutionIdentity, BrainLookup, BrainRollout,
    };
    use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
    use {
        feature_flags_core::FlagSnapshot, feature_flags_core::FlagValue,
        feature_flags_core::fake::FakeFeatureFlags,
    };

    const AGENT: &str = "macro|sam-rivera-abc123@agents.macro.invalid";
    const CREATOR: &str = STAFF;
    const TEAM: uuid::Uuid = uuid::Uuid::from_u128(0x0193_a1b2_0000_7000_8000_0000_0000_00aa);

    /// Knows exactly one agent key.
    struct OneAgent;

    impl BrainAuthenticator for OneAgent {
        fn authenticate<'a>(&'a self, key: &'a str) -> BrainLookup<'a> {
            Box::pin(async move {
                Ok((key == "mak_agent").then(|| BrainCaller {
                    user_id: RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned(),
                    team_id: TEAM,
                    payer: RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned(),
                }))
            })
        }
    }

    /// Every stamp the gateway made.
    #[derive(Default)]
    struct Stamps(Mutex<Vec<teammate_billing_core::models::WakeStamp>>);

    impl crate::teammates::WakeStamper for Stamps {
        fn stamp(
            &self,
            stamp: teammate_billing_core::models::WakeStamp,
        ) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
            self.0.lock().unwrap().push(stamp);
            Box::pin(async {})
        }
    }

    /// The brain route on `authenticator`, stamping on `wakes`.
    fn brains_with(
        authenticator: Arc<dyn BrainAuthenticator>,
        rollout: BrainRollout,
        wakes: Arc<Stamps>,
        tasks: &tokio_util::task::TaskTracker,
    ) -> AnthropicBrains {
        AnthropicBrains {
            authenticator,
            rollout,
            wakes,
            tasks: tasks.clone(),
            credit_pauses: Arc::new(crate::teammates::RecordedPauses::default()),
        }
    }

    #[tokio::test]
    async fn a_teammate_whose_payer_is_out_of_credits_is_paused_and_told_by_code() {
        let (upstream_url, seen) = fake_anthropic().await;
        let pauses = Arc::new(crate::teammates::RecordedPauses::default());
        let state = GatewayState::new(
            Arc::new(InMemoryAgentSessionRepo::new()),
            FixedComputer(None),
            Arc::new(AllowanceExhausted),
            Arc::new(RecordingUsage::default()),
            &upstream_url,
            "upstream-key",
        )
        .unwrap()
        .with_brains(AnthropicBrains {
            credit_pauses: pauses.clone(),
            ..brains_with(
                Arc::new(OneAgent),
                rollout_for_creator(true),
                Arc::default(),
                &tokio_util::task::TaskTracker::new(),
            )
        });
        let response = router(state)
            .oneshot(brain_request("mak_agent"))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(response.headers()["x-macro-refusal"], "out_of_ai_credits");
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(body["error"]["type"], "permission_error");
        // The refusal contract the teammate runtime reads.
        let contract: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../crates/ai/teammates/brain_gateway/contract/refusals.json"
        ))
        .unwrap();
        assert_eq!(body, contract["outOfAiCredits"]["bodies"]["anthropic"]);
        assert!(seen.lock().unwrap().is_empty());
        assert_eq!(
            *pauses.0.lock().unwrap(),
            vec![(
                AGENT.to_string(),
                CREATOR.to_string(),
                ai_billing_core::DenyReason::AllowanceExhausted
            )]
        );
    }

    /// Agent teammates on or off for [`CREATOR`], who invited [`AGENT`], and
    /// the other way round for the agent's own account.
    fn rollout_for_creator(on: bool) -> BrainRollout {
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();
        let creator = RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned();
        let mut creators = agent_credentials::FakeAgentCreators::default();
        creators.set(agent.clone(), creator.clone());
        let mut flags = FakeFeatureFlags::default();
        flags.set(
            creator,
            Ok(FlagSnapshot::new([(
                agent_credentials::AGENT_TEAMMATES_FLAG.into(),
                FlagValue::Boolean(on),
            )])),
        );
        flags.set(
            agent,
            Ok(FlagSnapshot::new([(
                agent_credentials::AGENT_TEAMMATES_FLAG.into(),
                FlagValue::Boolean(!on),
            )])),
        );
        BrainRollout::new(creators, flags)
    }

    async fn brain_gateway(
        upstream_url: &str,
        brains: Option<Arc<dyn BrainAuthenticator>>,
    ) -> (Router, Arc<RecordingUsage>) {
        brain_gateway_with(upstream_url, brains, rollout_for_creator(true)).await
    }

    async fn brain_gateway_with(
        upstream_url: &str,
        brains: Option<Arc<dyn BrainAuthenticator>>,
        rollout: BrainRollout,
    ) -> (Router, Arc<RecordingUsage>) {
        let usage = Arc::new(RecordingUsage::default());
        let mut state = GatewayState::new(
            Arc::new(InMemoryAgentSessionRepo::new()),
            FixedComputer(None),
            Arc::new(DisabledAiAdmissionService),
            usage.clone(),
            upstream_url,
            "upstream-key",
        )
        .unwrap();
        if let Some(brains) = brains {
            state = state.with_brains(brains_with(
                brains,
                rollout,
                Arc::default(),
                &tokio_util::task::TaskTracker::new(),
            ));
        }
        (router(state), usage)
    }

    fn brain_request(key: &str) -> HttpRequest<Body> {
        HttpRequest::post("/brain/anthropic/v1/messages")
            .header("authorization", format!("Bearer {key}"))
            .header("anthropic-version", "2023-06-01")
            .body(Body::from(
                r#"{"model":"claude-haiku-4-5-20251001","max_tokens":16,"messages":[]}"#,
            ))
            .unwrap()
    }

    // The old rule, kept for the background path (R25): a bare agent key
    // proves the agent, never who sent the turn, so the call is the
    // consented sponsor's AI usage, kept per agent.
    /// A person's own sessions and the teammates they pay for draw on one
    /// budget of calls in flight, and the brain route is held to it.
    #[tokio::test]
    async fn a_payers_sessions_and_teammates_share_one_cap_in_flight() {
        let _staff = rox_user_id::staff::ScopedStaffGrant::grant(CREATOR);
        let (stage, staged) = tokio::sync::watch::channel(0);
        let (upstream_url, reached) = held_anthropic(staged).await;
        let session = sandboxed_coder_session(CREATOR);
        let (state, _usage) = gateway_state(
            &upstream_url,
            None,
            &session,
            Arc::new(DisabledAiAdmissionService),
        )
        .await;
        let app = router(state.with_brains(brains_with(
            Arc::new(OneAgent),
            rollout_for_creator(true),
            Arc::default(),
            &tokio_util::task::TaskTracker::new(),
        )));
        let own = || {
            HttpRequest::post("/anthropic/v1/messages")
                .header("x-api-key", "session-secret")
                .body(Body::from(
                    r#"{"model":"claude-haiku-4-5","max_tokens":16,"stream":true,"messages":[]}"#,
                ))
                .unwrap()
        };
        let teammates = || {
            HttpRequest::post("/brain/anthropic/v1/messages")
                .header("authorization", "Bearer mak_agent")
                .header("anthropic-version", "2023-06-01")
                .body(Body::from(
                    r#"{"model":"claude-haiku-4-5-20251001","max_tokens":16,"stream":true,"messages":[]}"#,
                ))
                .unwrap()
        };

        let half = limits::MAX_CALLS_IN_FLIGHT / 2;
        let mut running = Vec::new();
        for request in (0..half).flat_map(|_| [own(), teammates()]) {
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            running.push(response);
        }
        for request in [teammates(), own()] {
            let response = app.clone().oneshot(request).await.unwrap();
            assert_rate_limited(response, limits::IN_FLIGHT_RETRY_AFTER.as_secs()).await;
        }
        assert_eq!(
            reached.load(std::sync::atomic::Ordering::SeqCst),
            usize::from(limits::MAX_CALLS_IN_FLIGHT)
        );

        stage.send(FINISHED).unwrap();
        for response in running {
            to_bytes(response.into_body(), usize::MAX).await.unwrap();
        }
    }

    #[tokio::test]
    async fn an_agents_brain_calls_with_its_key_and_its_usage_is_its_creators_kept_per_agent() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, usage) = brain_gateway(&upstream_url, Some(Arc::new(OneAgent))).await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let seen = seen.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].path, "/v1/messages");
        assert_eq!(seen[0].headers["x-api-key"], "upstream-key");
        assert!(seen[0].headers.get("authorization").is_none());
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].user.as_ref(), CREATOR);
        assert_eq!(
            events[0].agent_user_id.as_ref().map(|agent| agent.as_ref()),
            Some(AGENT)
        );
        assert_eq!(events[0].entity, None);
    }

    /// A scheduler-provisioned run proves who sent the turn: R24 bills the
    /// proven manual initiator instead of the consented sponsor.
    #[tokio::test]
    async fn a_proven_manual_initiator_is_billed_instead_of_the_sponsor() {
        const INITIATOR: &str = "macro|teammate@rox.one";

        struct InitiatorAgent;

        impl BrainAuthenticator for InitiatorAgent {
            fn authenticate<'a>(&'a self, key: &'a str) -> BrainLookup<'a> {
                Box::pin(async move {
                    Ok((key == "mak_agent").then(|| BrainCaller {
                        user_id: RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned(),
                        team_id: TEAM,
                        payer: RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned(),
                    }))
                })
            }

            fn execution_identity<'a>(
                &'a self,
                _caller: &'a BrainCaller,
            ) -> std::pin::Pin<Box<dyn Future<Output = Option<BrainExecutionIdentity>> + Send + 'a>>
            {
                Box::pin(async {
                    Some(BrainExecutionIdentity {
                        initiator: Some(
                            RoxUserIdStr::parse_from_str(INITIATOR)
                                .unwrap()
                                .into_owned(),
                        ),
                        terms_version: Some(11),
                        membership_generation: Some(5),
                        sponsorship: None,
                    })
                })
            }
        }

        let (upstream_url, seen) = fake_anthropic().await;
        let (app, usage) = brain_gateway(&upstream_url, Some(Arc::new(InitiatorAgent))).await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(seen.lock().unwrap().len(), 1);
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].user.as_ref(), INITIATOR);
        assert_eq!(
            events[0].agent_user_id.as_ref().map(|agent| agent.as_ref()),
            Some(AGENT)
        );
        assert_eq!(events[0].entity, None);
    }

    /// R24 on the session path: the gateway bills the verified turn
    /// initiator the harness recorded at dispatch, not the session owner.
    #[tokio::test]
    async fn a_session_call_is_billed_to_the_recorded_turn_initiator() {
        use agent_session_core::ports::AgentSessionRepo as _;

        let (upstream_url, seen) = fake_anthropic().await;
        let mut session = test_agent_session(AgentSessionId::new());
        session.harness = "roxd".into();
        let repo = InMemoryAgentSessionRepo::new();
        repo.insert_session(session.clone());
        repo.set_egress_token_hash(session.id, &SessionToken::new("session-secret").hash())
            .await
            .unwrap();
        let initiator = RoxUserIdStr::parse_from_str("macro|teammate@rox.one")
            .unwrap()
            .into_owned();
        repo.set_turn_prompter(
            session.id,
            &agent_session_core::model::TurnPrompter {
                kind: agent_session_core::model::PrompterKind::User,
                action_id: agent_runtime_protocol_core::action::AgentActionId::mint(),
                user: Some(initiator.clone()),
                client: None,
            },
        )
        .await
        .unwrap();
        let usage = Arc::new(RecordingUsage::default());
        let state = GatewayState::new(
            Arc::new(repo),
            FixedComputer(Some(COMPUTER)),
            Arc::new(DisabledAiAdmissionService),
            usage.clone(),
            &upstream_url,
            "upstream-key",
        )
        .unwrap();
        let app = router(state);

        let response = app
            .oneshot(
                HttpRequest::post("/anthropic/v1/messages")
                    .header("authorization", "Bearer session-secret")
                    .body(Body::from(
                        r#"{"model":"claude-sonnet-5","max_tokens":16,"messages":[]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(seen.lock().unwrap().len(), 1);
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        // The initiator pays even though they do not own the session.
        assert_ne!(&events[0].user, session.owner_user().unwrap());
        assert_eq!(events[0].user, initiator);
        assert_eq!(events[0].entity, Some(session.id.as_uuid()));
    }

    #[tokio::test]
    async fn a_brain_message_is_stamped_on_its_wake_at_its_start_and_its_answers_end() {
        let (upstream_url, _) = fake_anthropic().await;
        let stamps = Arc::new(Stamps::default());
        let tasks = tokio_util::task::TaskTracker::new();
        let state = GatewayState::new(
            Arc::new(InMemoryAgentSessionRepo::new()),
            FixedComputer(None),
            Arc::new(DisabledAiAdmissionService),
            Arc::new(RecordingUsage::default()),
            &upstream_url,
            "upstream-key",
        )
        .unwrap()
        .with_brains(brains_with(
            Arc::new(OneAgent),
            rollout_for_creator(true),
            Arc::clone(&stamps),
            &tasks,
        ));
        let app = router(state);
        let wake = uuid::Uuid::now_v7();
        let mut named = brain_request("mak_agent");
        named.headers_mut().insert(
            agent_wake::WAKE_HEADER,
            HeaderValue::from_str(&wake.to_string()).unwrap(),
        );
        let response = app.clone().oneshot(named).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        tasks.close();
        tasks.wait().await;
        let seen: Vec<_> = stamps.0.lock().unwrap().iter().map(|s| s.wake.0).collect();
        assert_eq!(seen, vec![wake, wake]);

        // No header: on no wake, not stamped. A header naming no wake: refused.
        let response = app
            .clone()
            .oneshot(brain_request("mak_agent"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let mut bad = brain_request("mak_agent");
        bad.headers_mut().insert(
            agent_wake::WAKE_HEADER,
            HeaderValue::from_static("not-a-wake"),
        );
        let response = app.oneshot(bad).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(stamps.0.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn with_agent_teammates_off_for_its_creator_an_agents_brain_is_refused() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, usage) = brain_gateway_with(
            &upstream_url,
            Some(Arc::new(OneAgent)),
            rollout_for_creator(false),
        )
        .await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(seen.lock().unwrap().is_empty());
        assert!(usage.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_rollout_with_no_agent_directory_refuses_the_brain() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, _) = brain_gateway_with(
            &upstream_url,
            Some(Arc::new(OneAgent)),
            BrainRollout::default(),
        )
        .await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn without_a_flag_provider_an_invited_agents_brain_is_served() {
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();
        let creator = RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned();
        let mut creators = agent_credentials::FakeAgentCreators::default();
        creators.set(agent, creator);
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, _) = brain_gateway_with(
            &upstream_url,
            Some(Arc::new(OneAgent)),
            BrainRollout::with_provider(creators, None::<FakeFeatureFlags>),
        )
        .await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_key_that_is_not_an_agents_is_refused() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, _) = brain_gateway(&upstream_url, Some(Arc::new(OneAgent))).await;

        let response = app
            .oneshot(brain_request("mak_someone_else"))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn without_brains_configured_the_brain_route_is_unavailable() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, _) = brain_gateway(&upstream_url, None).await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_session_token_does_not_open_the_brain_route() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, _session, _) = gateway(&upstream_url).await;

        let response = app.oneshot(brain_request("session-secret")).await.unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(seen.lock().unwrap().is_empty());
    }

    /// Answers every request with `status`, recording the bodies.
    async fn upstream_answering(status: StatusCode) -> (String, Arc<Mutex<Vec<String>>>) {
        upstream_answering_with(status, "application/json", UPSTREAM_JSON).await
    }

    /// Answers every request with `status` and `body` of `content_type`,
    /// recording the bodies.
    async fn upstream_answering_with(
        status: StatusCode,
        content_type: &'static str,
        answer: &'static str,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let recorded = seen.clone();
        let app = Router::new().fallback(move |request: Request| {
            let recorded = recorded.clone();
            async move {
                let body = to_bytes(request.into_body(), usize::MAX).await.unwrap();
                recorded
                    .lock()
                    .unwrap()
                    .push(String::from_utf8(body.to_vec()).unwrap());
                let mut response = Response::new(Body::from(answer));
                *response.status_mut() = status;
                response
                    .headers_mut()
                    .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
                response
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{address}"), seen)
    }

    /// The agent's computer was driven and handed back: a notice waits.
    async fn handed_back(screens: &crate::computers::screen::Screens) {
        use {
            computer_screen_core::models::Mode, computer_screen_core::models::ScreenGrant,
            computer_screen_core::models::Surface, computer_screen_core::models::Transport,
        };
        let grant = ScreenGrant {
            harness_id: harness_id::HarnessId::TEST_A,
            computer_id: COMPUTER,
            agent_user_id: Some(RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned()),
            user_id: RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned(),
            transport: Transport::Vnc,
            surface: Surface::Desktop,
            mode: Mode::Drive,
        };
        let session = screens.open_session(&grant).await.unwrap();
        screens.take_over(&grant, session).await.unwrap();
        screens
            .hand_back(
                COMPUTER,
                grant.user_id.clone(),
                Some("signed you in".to_owned()),
                None,
            )
            .await
            .unwrap();
    }

    /// A request of the agent's main loop: marked, and offering a tool.
    fn brain_message(key: &str) -> HttpRequest<Body> {
        HttpRequest::post("/brain/anthropic/v1/messages")
            .header("authorization", format!("Bearer {key}"))
            .header("anthropic-version", "2023-06-01")
            .header("x-macro-agent-loop", "main")
            .body(Body::from(
                r#"{"model":"claude-haiku-4-5-20251001","max_tokens":16,"tools":[{"name":"Bash","input_schema":{"type":"object"}}],"messages":[{"role":"user","content":"go on"}]}"#,
            ))
            .unwrap()
    }

    /// A side query: the runtime asking a person, or Claude Code's own
    /// tool-less side call in the main loop's process.
    fn side_message(key: &str, marked: bool) -> HttpRequest<Body> {
        let request = HttpRequest::post("/brain/anthropic/v1/messages")
            .header("authorization", format!("Bearer {key}"))
            .header("anthropic-version", "2023-06-01");
        let request = if marked {
            request.header("x-macro-agent-loop", "main")
        } else {
            request
        };
        let body = if marked {
            r#"{"model":"claude-haiku-4-5-20251001","max_tokens":16,"messages":[{"role":"user","content":"title this"}]}"#
        } else {
            r#"{"model":"claude-haiku-4-5-20251001","max_tokens":16,"tools":[{"name":"Ask","input_schema":{"type":"object"}}],"messages":[{"role":"user","content":"ask"}]}"#
        };
        request.body(Body::from(body)).unwrap()
    }

    /// How many notices wait for the agent, without keeping them claimed.
    async fn waiting(
        screens: &crate::computers::screen::Screens,
        agent: &RoxUserIdStr<'_>,
    ) -> usize {
        let claimed = screens.claim_notices(agent).await.unwrap();
        let claims: Vec<_> = claimed.iter().map(|pending| pending.claim).collect();
        screens.notices_returned(&claims).await.unwrap();
        claimed.len()
    }

    async fn gateway_with_screens(
        upstream_url: &str,
        screens: Arc<crate::computers::screen::Screens>,
    ) -> Router {
        let state = GatewayState::new(
            Arc::new(InMemoryAgentSessionRepo::new()),
            FixedComputer(None),
            Arc::new(DisabledAiAdmissionService),
            Arc::new(RecordingUsage::default()),
            upstream_url,
            "upstream-key",
        )
        .unwrap()
        .with_brains(brains_with(
            Arc::new(OneAgent),
            rollout_for_creator(true),
            Arc::default(),
            &tokio_util::task::TaskTracker::new(),
        ))
        .with_screen_notices(screens);
        router(state)
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn a_screen_notice_counts_as_delivered_only_when_the_model_accepted_it(
        pool: sqlx::PgPool,
    ) {
        let screens = crate::computers::screen::test_screens(pool).await;
        handed_back(&screens).await;
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();
        let pending = waiting(&screens, &agent).await;
        assert_eq!(pending, 2);

        // Upstream refuses the request that carried them: they wait.
        let (refusing, refused_bodies) = upstream_answering(StatusCode::SERVICE_UNAVAILABLE).await;
        let response = gateway_with_screens(&refusing, Arc::clone(&screens))
            .await
            .oneshot(brain_message("mak_agent"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(refused_bodies.lock().unwrap()[0].contains("macro-runtime-notice"));
        assert_eq!(waiting(&screens, &agent).await, pending);

        // The next request is accepted: they are delivered.
        let (accepting, accepted_bodies) = upstream_answering(StatusCode::OK).await;
        let response = gateway_with_screens(&accepting, Arc::clone(&screens))
            .await
            .oneshot(brain_message("mak_agent"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(accepted_bodies.lock().unwrap()[0].contains("signed you in"));
        assert_eq!(waiting(&screens, &agent).await, 0);
    }

    /// A stream that answers 200 and then fails, as an overloaded model
    /// does, never delivered the notices it carried; one that stops does.
    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn a_screen_notice_waits_when_the_stream_ends_in_an_error(pool: sqlx::PgPool) {
        const OVERLOADED: &str = "event: message_start\n\
data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"claude-haiku-4-5-20251001\",\"content\":[],\"usage\":{\"input_tokens\":25,\"output_tokens\":1}}}\n\
\n\
event: error\n\
data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\
\n";
        let screens = crate::computers::screen::test_screens(pool).await;
        handed_back(&screens).await;
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();

        let (overloaded, bodies) =
            upstream_answering_with(StatusCode::OK, "text/event-stream", OVERLOADED).await;
        let response = gateway_with_screens(&overloaded, Arc::clone(&screens))
            .await
            .oneshot(brain_message("mak_agent"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(bodies.lock().unwrap()[0].contains("macro-runtime-notice"));
        assert_eq!(waiting(&screens, &agent).await, 2);

        let (finishing, _) =
            upstream_answering_with(StatusCode::OK, "text/event-stream", UPSTREAM_SSE).await;
        let response = gateway_with_screens(&finishing, Arc::clone(&screens))
            .await
            .oneshot(brain_message("mak_agent"))
            .await
            .unwrap();
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(waiting(&screens, &agent).await, 0);
    }

    /// A caller that hangs up never had the answer, even when upstream
    /// finished it: the notices wait for its next request, whether it hung
    /// up mid-stream or with the rest of the answer still buffered.
    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn a_screen_notice_waits_when_the_caller_hangs_up(pool: sqlx::PgPool) {
        let screens = crate::computers::screen::test_screens(pool).await;
        handed_back(&screens).await;
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();
        let finished_answer = || -> UpstreamChunks {
            Box::pin(futures::stream::iter([Ok(axum::body::Bytes::from_static(
                UPSTREAM_SSE.as_bytes(),
            ))]))
        };

        // Gone before the first chunk.
        let claims = screens
            .claim_notices(&agent)
            .await
            .unwrap()
            .iter()
            .map(|pending| pending.claim)
            .collect();
        let (watch, _tail) = NoticeWatch::new(CarriedNotices {
            screens: Arc::clone(&screens),
            claims,
        });
        let (caller, chunks) = tokio::sync::mpsc::channel(STREAM_BUFFER_CHUNKS);
        drop(chunks);
        pump(
            finished_answer(),
            {
                let (mut meter, mut parser) = (None, SseUsage::default());
                move |chunk: &reqwest::Result<axum::body::Bytes>| {
                    observe(&mut meter, &mut parser, chunk)
                }
            },
            Some(watch),
            caller,
        )
        .await;
        assert_eq!(waiting(&screens, &agent).await, 2);

        // Gone with the whole answer still buffered, unread.
        let claims = screens
            .claim_notices(&agent)
            .await
            .unwrap()
            .iter()
            .map(|pending| pending.claim)
            .collect();
        let (watch, tail) = NoticeWatch::new(CarriedNotices {
            screens: Arc::clone(&screens),
            claims,
        });
        let (caller, chunks) = tokio::sync::mpsc::channel(STREAM_BUFFER_CHUNKS);
        let pumped = tokio::spawn(pump(
            finished_answer(),
            {
                let (mut meter, mut parser) = (None, SseUsage::default());
                move |chunk: &reqwest::Result<axum::body::Bytes>| {
                    observe(&mut meter, &mut parser, chunk)
                }
            },
            Some(watch),
            caller,
        ));
        drop((chunks, tail));
        pumped.await.unwrap();
        assert_eq!(waiting(&screens, &agent).await, 2);
    }

    use scheduled_action_core::models::ScheduledAction;
    use scheduled_action_core::sponsorship::{
        ConfirmSponsorshipRequest, RevokeSponsorshipRequest, SponsorshipDenied, SponsorshipGrant,
        SponsorshipHold, SponsorshipHoldRequest, SponsorshipHoldState, SponsorshipPauseReason,
        SponsorshipTerm, SponsorshipView,
    };

    const HOLD_ID: uuid::Uuid = uuid::Uuid::from_u128(0x0198_f1a4_0000_7000_8000_0000_0000_0f0f);
    const SPONSORED_RATES: TokenRates = TokenRates {
        input: 1_000_000,
        output: 5_000_000,
        cache_read: 100_000,
        cache_write: 1_250_000,
        reasoning: 5_000_000,
    };

    fn sponsored_grant(job_id: uuid::Uuid) -> SponsorshipGrant {
        SponsorshipGrant {
            job_id,
            terms_version: 7,
            scope_digest: "scope".to_owned(),
            terms_digest: "terms".to_owned(),
            configuration_revision: 3,
            payer_user_id: RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned(),
            payer_account_id: None,
            membership_generation: 5,
            team_id: Some(TEAM),
            ceiling_micro_usd: 5_000_000,
            term: SponsorshipTerm {
                starts_at: chrono::Utc::now(),
                ends_at: None,
            },
        }
    }

    /// An agent key whose scheduler-proven run carries a sponsorship grant.
    struct SponsoredAgent(SponsorshipGrant);

    impl BrainAuthenticator for SponsoredAgent {
        fn authenticate<'a>(&'a self, key: &'a str) -> BrainLookup<'a> {
            Box::pin(async move {
                Ok((key == "mak_agent").then(|| BrainCaller {
                    user_id: RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned(),
                    team_id: TEAM,
                    payer: RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned(),
                }))
            })
        }

        fn execution_identity<'a>(
            &'a self,
            _caller: &'a BrainCaller,
        ) -> Pin<Box<dyn Future<Output = Option<BrainExecutionIdentity>> + Send + 'a>> {
            let grant = self.0.clone();
            Box::pin(async move {
                Some(BrainExecutionIdentity {
                    initiator: None,
                    terms_version: Some(grant.terms_version),
                    membership_generation: Some(grant.membership_generation),
                    sponsorship: Some(grant),
                })
            })
        }
    }

    #[derive(Clone, Copy)]
    enum GateReply {
        Reserve,
        Ceiling,
        Unavailable,
    }

    struct FakeGate {
        reply: GateReply,
        requests: Mutex<Vec<SponsorshipHoldRequest>>,
        releases: Mutex<Vec<(uuid::Uuid, uuid::Uuid)>>,
        /// What a live re-check of a schedule's consent answers: none, its
        /// grant, or its pause reason.
        live: Option<Result<SponsorshipGrant, SponsorshipPauseReason>>,
        /// Every schedule whose consent was re-checked live.
        rechecks: Mutex<Vec<uuid::Uuid>>,
        /// A reservation is made at once but answers only when told to.
        answer: Option<Arc<tokio::sync::Notify>>,
    }

    impl FakeGate {
        fn new(reply: GateReply) -> Self {
            Self {
                reply,
                requests: Mutex::new(Vec::new()),
                releases: Mutex::new(Vec::new()),
                live: None,
                rechecks: Mutex::new(Vec::new()),
                answer: None,
            }
        }

        fn reserved() -> Self {
            Self::new(GateReply::Reserve)
        }

        /// Reserves holds; a live re-check answers `live`.
        fn live(live: Result<SponsorshipGrant, SponsorshipPauseReason>) -> Self {
            Self {
                live: Some(live),
                ..Self::reserved()
            }
        }
    }

    impl ScheduledSponsorshipGate for FakeGate {
        fn authorize_queue_start<'a>(
            &'a self,
            _action: &'a ScheduledAction,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<Option<SponsorshipGrant>>> {
            Box::pin(async { Ok(None) })
        }

        fn authorize_queued_action_id(
            &self,
            action_id: uuid::Uuid,
        ) -> futures::future::BoxFuture<'_, anyhow::Result<Option<SponsorshipGrant>>> {
            self.rechecks.lock().unwrap().push(action_id);
            let live = self.live.clone();
            Box::pin(async move {
                match live {
                    None => Ok(None),
                    Some(Ok(grant)) => Ok(Some(grant)),
                    Some(Err(reason)) => Err(SponsorshipDenied::from(reason).into()),
                }
            })
        }

        fn authorize_spending(
            &self,
            _: uuid::Uuid,
            _: Option<u16>,
        ) -> futures::future::BoxFuture<'_, anyhow::Result<Option<SponsorshipGrant>>> {
            Box::pin(async { anyhow::bail!("the gateway asks for a queued action's grant") })
        }

        fn authorize_paid_send<'a>(
            &'a self,
            _action: &'a ScheduledAction,
            _queued_grant: Option<&'a SponsorshipGrant>,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<Option<SponsorshipGrant>>> {
            Box::pin(async { Ok(None) })
        }

        fn view_sponsorship<'a>(
            &'a self,
            _action: &'a ScheduledAction,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<SponsorshipView>> {
            Box::pin(async { anyhow::bail!("not used in this test") })
        }

        fn confirm_sponsorship<'a>(
            &'a self,
            _action: &'a ScheduledAction,
            _confirmed_by: &'a RoxUserIdStr<'static>,
            _request: ConfirmSponsorshipRequest,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<SponsorshipView>> {
            Box::pin(async { anyhow::bail!("not used in this test") })
        }

        fn revoke_sponsorship<'a>(
            &'a self,
            _action: &'a ScheduledAction,
            _revoked_by: &'a RoxUserIdStr<'static>,
            _request: RevokeSponsorshipRequest,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<SponsorshipView>> {
            Box::pin(async { anyhow::bail!("not used in this test") })
        }

        fn handle_scope_change<'a>(
            &'a self,
            _action: &'a ScheduledAction,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<()>> {
            Box::pin(async { Ok(()) })
        }

        fn reserve_paid_send<'a>(
            &'a self,
            _grant: &'a SponsorshipGrant,
            request: SponsorshipHoldRequest,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<Option<SponsorshipHold>>> {
            let action_id = request.action_id;
            let terms_version = request.terms_version;
            let invocation_id = request.invocation_id;
            let amount_micro_usd = request.amount_micro_usd;
            let expires_at = request.expires_at;
            self.requests.lock().unwrap().push(request);
            let reply = self.reply;
            Box::pin(async move {
                if let Some(answer) = &self.answer {
                    answer.notified().await;
                }
                match reply {
                    GateReply::Reserve => Ok(Some(SponsorshipHold {
                        id: HOLD_ID,
                        action_id,
                        terms_version,
                        invocation_id,
                        amount_micro_usd,
                        state: SponsorshipHoldState::Held,
                        expires_at,
                    })),
                    GateReply::Ceiling => {
                        Err(SponsorshipDenied::from(SponsorshipPauseReason::CeilingReached).into())
                    }
                    GateReply::Unavailable => Err(anyhow::anyhow!("hold store unavailable")),
                }
            })
        }

        fn release_paid_send(
            &self,
            hold_id: uuid::Uuid,
            invocation_id: uuid::Uuid,
        ) -> futures::future::BoxFuture<'_, anyhow::Result<()>> {
            self.releases.lock().unwrap().push((hold_id, invocation_id));
            Box::pin(async { Ok(()) })
        }

        fn forfeit_expired_holds(
            &self,
            _now: chrono::DateTime<chrono::Utc>,
            _limit: i64,
        ) -> futures::future::BoxFuture<'_, anyhow::Result<usize>> {
            Box::pin(async { Ok(0) })
        }
    }

    #[derive(Clone, Copy)]
    enum PricingReply {
        Rates(TokenRates),
        Missing,
        Error,
    }

    struct FakePricing {
        reply: PricingReply,
        calls: Mutex<Vec<String>>,
    }

    impl FakePricing {
        fn new(reply: PricingReply) -> Self {
            Self {
                reply,
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl GatewayPricing for FakePricing {
        fn token_rates<'a>(
            &'a self,
            model: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<Option<TokenRates>, String>> + Send + 'a>> {
            self.calls.lock().unwrap().push(model.to_owned());
            let reply = self.reply;
            Box::pin(async move {
                match reply {
                    PricingReply::Rates(rates) => Ok(Some(rates)),
                    PricingReply::Missing => Ok(None),
                    PricingReply::Error => Err("pricing store unavailable".to_owned()),
                }
            })
        }
    }

    async fn sponsored_gateway(
        upstream_url: &str,
        grant: SponsorshipGrant,
        gate: Arc<dyn ScheduledSponsorshipGate>,
        pricing: Arc<dyn GatewayPricing>,
        supports: Option<Vec<ProviderSupport>>,
    ) -> (Router, Arc<RecordingUsage>) {
        let usage = Arc::new(RecordingUsage::default());
        let mut state = GatewayState::new(
            Arc::new(InMemoryAgentSessionRepo::new()),
            FixedComputer(None),
            Arc::new(DisabledAiAdmissionService),
            usage.clone(),
            upstream_url,
            "upstream-key",
        )
        .unwrap()
        .with_brains(brains_with(
            Arc::new(SponsoredAgent(grant)),
            rollout_for_creator(true),
            Arc::default(),
            &tokio_util::task::TaskTracker::new(),
        ))
        .with_sponsorship(gate, pricing);
        if let Some(supports) = supports {
            state = state.with_supports(supports);
        }
        (router(state), usage)
    }

    #[tokio::test]
    async fn a_sponsored_brain_call_reserves_a_bounded_hold_and_records_its_id() {
        let (upstream_url, seen) = fake_anthropic().await;
        let job_id = uuid::Uuid::now_v7();
        let grant = sponsored_grant(job_id);
        let gate = Arc::new(FakeGate::reserved());
        let pricing = Arc::new(FakePricing::new(PricingReply::Rates(SPONSORED_RATES)));
        let (app, usage) = sponsored_gateway(
            &upstream_url,
            grant.clone(),
            gate.clone(),
            pricing.clone(),
            None,
        )
        .await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();

        assert_eq!(seen.lock().unwrap().len(), 1);
        let requests = gate.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.action_id, job_id);
        assert_eq!(request.terms_version, grant.terms_version);
        assert!(!request.invocation_id.is_nil());
        assert_eq!(request.amount_micro_usd, 2_350_160);
        assert!(request.amount_micro_usd <= grant.ceiling_micro_usd);
        assert!(request.expires_at > chrono::Utc::now());
        assert_eq!(
            pricing
                .calls
                .lock()
                .unwrap()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            vec!["claude-haiku-4-5"]
        );
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].sponsorship_hold_id, Some(HOLD_ID));
    }

    #[tokio::test]
    async fn an_unpriceable_sponsored_call_is_refused_before_upstream() {
        let (upstream_url, seen) = fake_anthropic().await;
        let grant = sponsored_grant(uuid::Uuid::now_v7());

        let gate = Arc::new(FakeGate::reserved());
        let pricing = Arc::new(FakePricing::new(PricingReply::Rates(SPONSORED_RATES)));
        let (app, usage) = sponsored_gateway(
            &upstream_url,
            grant.clone(),
            gate.clone(),
            pricing.clone(),
            Some(Vec::new()),
        )
        .await;
        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(gate.requests.lock().unwrap().is_empty());
        assert!(usage.0.lock().unwrap().is_empty());

        for reply in [PricingReply::Missing, PricingReply::Error] {
            let gate = Arc::new(FakeGate::reserved());
            let pricing = Arc::new(FakePricing::new(reply));
            let (app, usage) = sponsored_gateway(
                &upstream_url,
                grant.clone(),
                gate.clone(),
                pricing.clone(),
                None,
            )
            .await;
            let response = app.oneshot(brain_request("mak_agent")).await.unwrap();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert!(gate.requests.lock().unwrap().is_empty());
            assert!(usage.0.lock().unwrap().is_empty());
        }
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_refused_sponsored_reservation_is_rejected_before_upstream() {
        let (upstream_url, seen) = fake_anthropic().await;
        let grant = sponsored_grant(uuid::Uuid::now_v7());
        for (reply, expected) in [
            (GateReply::Ceiling, StatusCode::FORBIDDEN),
            (GateReply::Unavailable, StatusCode::SERVICE_UNAVAILABLE),
        ] {
            let gate = Arc::new(FakeGate::new(reply));
            let pricing = Arc::new(FakePricing::new(PricingReply::Rates(SPONSORED_RATES)));
            let (app, usage) = sponsored_gateway(
                &upstream_url,
                grant.clone(),
                gate.clone(),
                pricing.clone(),
                None,
            )
            .await;
            let response = app.oneshot(brain_request("mak_agent")).await.unwrap();
            assert_eq!(response.status(), expected);
            assert_eq!(gate.requests.lock().unwrap().len(), 1);
            assert!(usage.0.lock().unwrap().is_empty());
        }
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_sponsored_call_that_cannot_connect_releases_its_hold() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let upstream_url = format!("http://{address}");
        let grant = sponsored_grant(uuid::Uuid::now_v7());
        let gate = Arc::new(FakeGate::reserved());
        let pricing = Arc::new(FakePricing::new(PricingReply::Rates(SPONSORED_RATES)));
        let (app, usage) =
            sponsored_gateway(&upstream_url, grant, gate.clone(), pricing, None).await;

        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let requests = gate.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let invocation_id = requests[0].invocation_id;
        assert_eq!(
            gate.releases.lock().unwrap().as_slice(),
            &[(HOLD_ID, invocation_id)]
        );
        assert!(usage.0.lock().unwrap().is_empty());
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn side_queries_never_take_the_main_loops_notices(pool: sqlx::PgPool) {
        let screens = crate::computers::screen::test_screens(pool).await;
        handed_back(&screens).await;
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();
        let (accepting, bodies) = upstream_answering(StatusCode::OK).await;

        for marked in [false, true] {
            let response = gateway_with_screens(&accepting, Arc::clone(&screens))
                .await
                .oneshot(side_message("mak_agent", marked))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }

        assert!(
            bodies
                .lock()
                .unwrap()
                .iter()
                .all(|body| !body.contains("macro-runtime-notice"))
        );
        assert_eq!(waiting(&screens, &agent).await, 2);
    }

    use crate::anthropic_gateway::brain::{
        AgentBots, BindingRefusal, SponsoredBrains, SponsorshipBindings,
    };
    use bot_id::BotId;
    use scheduled_action_core::sponsorship::{BindingSigner, SponsoredRun, SponsoredRuns};

    /// The schedule's payer, never the agent's creator.
    const PAYER: &str = "macro|payer@rox.one";
    /// The bot on [`AGENT`]'s computer.
    const BOT: BotId = BotId::new_from_uuid(uuid::Uuid::from_u128(0x0b07_0001));
    /// Another agent's bot.
    const OTHER_BOT: BotId = BotId::new_from_uuid(uuid::Uuid::from_u128(0x0b07_0002));
    const SECRET: &str = "binding-test-secret";

    /// Open sponsored runs, in memory.
    #[derive(Default)]
    struct FakeRuns(Mutex<Vec<SponsoredRun>>);

    impl SponsoredRuns for FakeRuns {
        fn open<'a>(
            &'a self,
            run: &'a SponsoredRun,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<()>> {
            self.0.lock().unwrap().push(run.clone());
            Box::pin(async { Ok(()) })
        }

        fn close(&self, run_id: uuid::Uuid) -> futures::future::BoxFuture<'_, anyhow::Result<()>> {
            self.0.lock().unwrap().retain(|run| run.run_id != run_id);
            Box::pin(async { Ok(()) })
        }

        fn open_for_bot(
            &self,
            bot: BotId,
        ) -> futures::future::BoxFuture<'_, anyhow::Result<Option<SponsoredRun>>> {
            let now = chrono::Utc::now();
            let run = self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|run| run.bot_id == bot && run.expires_at > now)
                .cloned();
            Box::pin(async move { Ok(run) })
        }

        fn get(
            &self,
            run_id: uuid::Uuid,
        ) -> futures::future::BoxFuture<'_, anyhow::Result<Option<SponsoredRun>>> {
            let run = self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|run| run.run_id == run_id)
                .cloned();
            Box::pin(async move { Ok(run) })
        }
    }

    /// [`AGENT`]'s computer runs [`BOT`]; no other agent runs any.
    struct AgentsBots;

    impl AgentBots for AgentsBots {
        fn bots_of<'a>(
            &'a self,
            agent: &'a RoxUserIdStr<'static>,
        ) -> futures::future::BoxFuture<'a, anyhow::Result<Vec<BotId>>> {
            let bots = if agent.as_ref() == AGENT {
                vec![BOT]
            } else {
                Vec::new()
            };
            Box::pin(async move { Ok(bots) })
        }
    }

    fn sponsored_run(
        job_id: uuid::Uuid,
        bot: BotId,
        expires_at: chrono::DateTime<chrono::Utc>,
    ) -> SponsoredRun {
        SponsoredRun {
            run_id: uuid::Uuid::now_v7(),
            scheduled_action_id: job_id,
            bot_id: bot,
            payer: PAYER.to_owned(),
            terms_version: 7,
            membership_generation: 5,
            expires_at,
        }
    }

    /// The live grant [`sponsored_run`]'s schedule holds: same terms version
    /// and membership generation, paid by [`PAYER`].
    fn payer_grant(job_id: uuid::Uuid) -> SponsorshipGrant {
        SponsorshipGrant {
            payer_user_id: RoxUserIdStr::parse_from_str(PAYER).unwrap().into_owned(),
            ..sponsored_grant(job_id)
        }
    }

    fn open_until() -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now() + chrono::Duration::minutes(10)
    }

    fn sponsored_brains(runs: Arc<FakeRuns>) -> SponsoredBrains {
        SponsoredBrains {
            runs,
            bots: Arc::new(AgentsBots),
        }
    }

    /// The brain route for [`OneAgent`], whose creator is [`CREATOR`],
    /// binding calls to `runs` and re-checking consent through `gate`.
    fn bound_gateway(
        upstream_url: &str,
        gate: Arc<FakeGate>,
        runs: Arc<FakeRuns>,
    ) -> (Router, Arc<RecordingUsage>) {
        let usage = Arc::new(RecordingUsage::default());
        let state = GatewayState::new(
            Arc::new(InMemoryAgentSessionRepo::new()),
            FixedComputer(None),
            Arc::new(DisabledAiAdmissionService),
            usage.clone(),
            upstream_url,
            "upstream-key",
        )
        .unwrap()
        .with_brains(brains_with(
            Arc::new(OneAgent),
            rollout_for_creator(true),
            Arc::default(),
            &tokio_util::task::TaskTracker::new(),
        ))
        .with_sponsorship(
            gate.clone(),
            Arc::new(FakePricing::new(PricingReply::Rates(SPONSORED_RATES))),
        )
        .with_sponsorship_bindings(SponsorshipBindings {
            brains: sponsored_brains(runs),
            signer: BindingSigner::new(SECRET),
            gate,
        });
        (router(state), usage)
    }

    fn bound_request(binding: &str) -> HttpRequest<Body> {
        let mut request = brain_request("mak_agent");
        request.headers_mut().insert(
            agent_wake::SPONSORSHIP_BINDING_HEADER,
            axum::http::HeaderValue::from_str(binding).unwrap(),
        );
        request
    }

    #[tokio::test]
    async fn a_bound_routine_call_bills_the_schedules_payer_under_a_hold_taken_before_upstream() {
        let (upstream_url, seen) = fake_anthropic().await;
        let job_id = uuid::Uuid::now_v7();
        let run = sponsored_run(job_id, BOT, open_until());
        let runs = Arc::new(FakeRuns::default());
        runs.open(&run).await.unwrap();
        let gate = Arc::new(FakeGate::live(Ok(payer_grant(job_id))));
        let (app, usage) = bound_gateway(&upstream_url, gate.clone(), runs);
        let binding = BindingSigner::new(SECRET).mint(&run);

        let response = app
            .oneshot(bound_request(binding.expose_secret()))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert!(
            seen[0]
                .headers
                .get(agent_wake::SPONSORSHIP_BINDING_HEADER)
                .is_none()
        );
        assert_eq!(gate.rechecks.lock().unwrap().as_slice(), &[job_id]);
        let requests = gate.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].action_id, job_id);
        assert_eq!(requests[0].terms_version, run.terms_version);
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].user.as_ref(), PAYER);
        assert_eq!(
            events[0].agent_user_id.as_ref().map(|agent| agent.as_ref()),
            Some(AGENT)
        );
        assert_eq!(events[0].sponsorship_hold_id, Some(HOLD_ID));
    }

    #[tokio::test]
    async fn a_refused_binding_reaches_neither_the_provider_nor_the_creator() {
        let (upstream_url, seen) = fake_anthropic().await;
        let job_id = uuid::Uuid::now_v7();
        let signer = BindingSigner::new(SECRET);
        let run = sponsored_run(job_id, BOT, open_until());
        let expired = sponsored_run(
            job_id,
            BOT,
            chrono::Utc::now() - chrono::Duration::seconds(1),
        );
        let other_agents = sponsored_run(job_id, OTHER_BOT, open_until());
        let mint = |run: &SponsoredRun| signer.mint(run).expose_secret().to_owned();
        let cases = [
            (
                "revoked consent",
                vec![run.clone()],
                Err(SponsorshipPauseReason::ConsentRevoked),
                mint(&run),
            ),
            (
                "membership changed since the run opened",
                vec![run.clone()],
                Ok(SponsorshipGrant {
                    membership_generation: 6,
                    ..payer_grant(job_id)
                }),
                mint(&run),
            ),
            (
                "membership changed under the live consent",
                vec![run.clone()],
                Err(SponsorshipPauseReason::MembershipChanged),
                mint(&run),
            ),
            (
                "terms re-confirmed since the run opened",
                vec![run.clone()],
                Ok(SponsorshipGrant {
                    terms_version: 8,
                    ..payer_grant(job_id)
                }),
                mint(&run),
            ),
            (
                "an expired binding",
                vec![expired.clone()],
                Ok(payer_grant(job_id)),
                mint(&expired),
            ),
            (
                "another agent's binding",
                vec![other_agents.clone()],
                Ok(payer_grant(job_id)),
                mint(&other_agents),
            ),
            (
                "a closed run's binding",
                Vec::new(),
                Ok(payer_grant(job_id)),
                mint(&run),
            ),
            (
                "a forged binding",
                vec![run.clone()],
                Ok(payer_grant(job_id)),
                BindingSigner::new("another secret")
                    .mint(&run)
                    .expose_secret()
                    .to_owned(),
            ),
        ];
        for (case, opened, live, binding) in cases {
            let runs = Arc::new(FakeRuns::default());
            for run in &opened {
                runs.open(run).await.unwrap();
            }
            let gate = Arc::new(FakeGate::live(live));
            let (app, usage) = bound_gateway(&upstream_url, gate.clone(), runs);

            let response = app.oneshot(bound_request(&binding)).await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{case}");
            let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            assert!(
                !String::from_utf8_lossy(&body).contains(&binding),
                "{case}: the binding is never echoed"
            );
            assert!(gate.requests.lock().unwrap().is_empty(), "{case}: no hold");
            assert!(usage.0.lock().unwrap().is_empty(), "{case}: nobody billed");
        }
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_unbound_call_is_refused_while_the_agents_sponsored_run_is_open_and_billed_as_before_once_it_closes()
     {
        let (upstream_url, seen) = fake_anthropic().await;
        let job_id = uuid::Uuid::now_v7();
        let run = sponsored_run(job_id, BOT, open_until());
        let runs = Arc::new(FakeRuns::default());
        runs.open(&run).await.unwrap();
        let gate = Arc::new(FakeGate::live(Ok(payer_grant(job_id))));
        let (app, usage) = bound_gateway(&upstream_url, gate.clone(), runs.clone());

        let response = app
            .clone()
            .oneshot(brain_request("mak_agent"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(seen.lock().unwrap().is_empty());
        assert!(usage.0.lock().unwrap().is_empty());

        runs.close(run.run_id).await.unwrap();
        let response = app.oneshot(brain_request("mak_agent")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert!(gate.rechecks.lock().unwrap().is_empty());
        assert!(gate.requests.lock().unwrap().is_empty());
        let events = usage.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].user.as_ref(), CREATOR);
        assert_eq!(events[0].sponsorship_hold_id, None);
    }

    #[tokio::test]
    async fn a_binding_with_nothing_to_verify_it_is_refused_before_upstream() {
        let (upstream_url, seen) = fake_anthropic().await;
        let (app, usage) = brain_gateway(&upstream_url, Some(Arc::new(OneAgent))).await;

        let response = app.oneshot(bound_request("v1.forged")).await.unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(seen.lock().unwrap().is_empty());
        assert!(usage.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn routes_that_cannot_bill_a_sponsored_run_refuse_its_bound_and_unbound_calls() {
        let agent = RoxUserIdStr::parse_from_str(AGENT).unwrap().into_owned();
        let runs = Arc::new(FakeRuns::default());
        let brains = sponsored_brains(runs.clone());

        assert_eq!(brains.refuse_sponsored(&agent, None).await, Ok(()));
        assert!(matches!(
            brains.refuse_sponsored(&agent, Some("v1.any")).await,
            Err(BindingRefusal::Refused(_))
        ));

        let run = sponsored_run(uuid::Uuid::now_v7(), BOT, open_until());
        runs.open(&run).await.unwrap();
        assert!(matches!(
            brains.refuse_sponsored(&agent, None).await,
            Err(BindingRefusal::Refused(_))
        ));

        runs.close(run.run_id).await.unwrap();
        assert_eq!(brains.refuse_sponsored(&agent, None).await, Ok(()));
    }

    /// A caller that hangs up while its reservation commits never sent
    /// anything, so its hold is released, not left to be charged at expiry.
    #[tokio::test]
    async fn a_sponsored_call_hung_up_on_during_its_reservation_releases_its_hold() {
        let (upstream_url, seen) = fake_anthropic().await;
        let answer = Arc::new(tokio::sync::Notify::new());
        let gate = Arc::new(FakeGate {
            answer: Some(Arc::clone(&answer)),
            ..FakeGate::reserved()
        });
        let (app, usage) = sponsored_gateway(
            &upstream_url,
            sponsored_grant(uuid::Uuid::now_v7()),
            gate.clone(),
            Arc::new(FakePricing::new(PricingReply::Rates(SPONSORED_RATES))),
            None,
        )
        .await;

        let call = tokio::spawn(app.oneshot(brain_request("mak_agent")));
        eventually(async || (!gate.requests.lock().unwrap().is_empty()).then_some(())).await;
        call.abort();
        assert!(call.await.unwrap_err().is_cancelled());
        answer.notify_one();

        let invocation_id = gate.requests.lock().unwrap()[0].invocation_id;
        let released = eventually(async || gate.releases.lock().unwrap().first().copied()).await;
        assert_eq!(released, (HOLD_ID, invocation_id));
        assert!(seen.lock().unwrap().is_empty());
        assert!(usage.0.lock().unwrap().is_empty());
    }

    /// The first `Some` that `check` answers, polled for a few seconds.
    async fn eventually<T>(mut check: impl AsyncFnMut() -> Option<T>) -> T {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Some(answer) = check().await {
                    return answer;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the condition holds in time")
    }

    /// One model invocation of a sponsored schedule, from admission through
    /// settlement, over the real Postgres consent, hold and usage ledger.
    /// Balances, rates and the provider are synthetic.
    mod on_the_ledger {
        use super::*;
        use entity_registry_core::OwnerGrantPolicy;
        use entity_registry_db_utils::OwnedEntityRegistrar;
        use scheduled_action_core::{
            event_runs::ConfigurationRevision,
            event_trigger::ActionTrigger,
            models::{ActionKind, RunVisibility, Schedule},
            ports::ScheduledActionRepo as _,
            sponsorship::{RepositorySponsorshipGate, SponsorshipBindingToken},
        };
        use scheduled_action_outbound::{
            PgSponsoredRuns, pg_scheduled_action_repo::PgScheduledActionRepo,
            pg_sponsorship_repo::PgSponsorshipRepo,
        };

        /// What [`UPSTREAM_JSON`]'s tokens cost at [`Ledger::open`]'s rates:
        /// 9 input, 2 cache-read and 5 output tokens, 34.2 micro-USD.
        const ANSWER_COST: i64 = 34;
        /// The most the request may cost, reserved before it is sent.
        const HOLD: i64 = 2_350_161;
        const CEILING: i64 = 5_000_000;

        type Gate =
            RepositorySponsorshipGate<PgSponsorshipRepo<bots_outbound::pg_bots_repo::PgBotsRepo>>;

        /// A schedule [`PAYER`] sponsors, with a run of it open on [`BOT`].
        struct Ledger {
            pool: sqlx::PgPool,
            gate: Arc<Gate>,
            action: ScheduledAction,
            runs: Arc<PgSponsoredRuns>,
            binding: SponsorshipBindingToken,
            /// The gateway's background work, releases included.
            tasks: tokio_util::task::TaskTracker,
        }

        /// The schedule's budget and its holds, as stored.
        #[derive(Debug, PartialEq, Eq)]
        struct Books {
            spent: i64,
            held: i64,
            holds: Vec<String>,
            /// Each usage row's payer.
            usage: Vec<String>,
        }

        impl Ledger {
            async fn open(pool: sqlx::PgPool, ceiling_micro_usd: i64) -> Self {
                let rox_user = uuid::Uuid::now_v7();
                sqlx::query!(
                    "INSERT INTO rox_user (id, username, email, stripe_customer_id)
                     VALUES ($1, $2, $3, $4)",
                    rox_user,
                    PAYER,
                    PAYER,
                    PAYER,
                )
                .execute(&pool)
                .await
                .unwrap();
                sqlx::query!(
                    r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
                    PAYER,
                    PAYER,
                    rox_user,
                )
                .execute(&pool)
                .await
                .unwrap();
                ai_usage_outbound::PgUsageRepo::new(pool.clone())
                    .set_pricing(
                        "claude-haiku-4-5",
                        ModelPricing::Tokens {
                            input: 1.0,
                            output: 5.0,
                            cache_read: Some(0.1),
                            cache_write: Some(1.25),
                        },
                    )
                    .await
                    .unwrap();

                let payer = RoxUserIdStr::parse_from_str(PAYER).unwrap().into_owned();
                let actions = Arc::new(PgScheduledActionRepo::new(
                    pool.clone(),
                    OwnedEntityRegistrar::new(OwnerGrantPolicy::new(
                        bots_outbound::pg_bots_repo::PgBotsRepo::new(pool.clone()),
                    )),
                ));
                let schedule = Schedule::from_cron("0 0 9 * * *".to_owned()).unwrap();
                let now = chrono::Utc::now();
                let action = actions
                    .create_action(
                        ScheduledAction {
                            id: None,
                            owner: model_owner::Owner::User(payer.clone()),
                            name: "sponsored".to_owned(),
                            next_run_at: schedule.next_run_after_now(chrono_tz::UTC),
                            trigger: ActionTrigger::Cron {
                                schedule,
                                timezone: chrono_tz::UTC,
                            },
                            kind: ActionKind::Agent,
                            created_at: now,
                            updated_at: now,
                            configuration_revision: ConfigurationRevision::INITIAL,
                            event_activated_at: None,
                            task: serde_json::json!({
                                "model": "claude-haiku-4-5",
                                "prompt": "go on",
                            }),
                            claimed: None,
                            enabled: true,
                            run_visibility: RunVisibility::Unlisted,
                            template_id: None,
                            appearance: entity_kind::EntityAppearance::default(),
                            suggestion_id: None,
                            description: String::new(),
                            sub_routine: None,
                            bot: None,
                        },
                        None,
                    )
                    .await
                    .unwrap();
                let gate = Arc::new(RepositorySponsorshipGate::new(Arc::new(
                    PgSponsorshipRepo::new(pool.clone(), actions),
                )));
                gate.confirm_sponsorship(
                    &action,
                    &payer,
                    ConfirmSponsorshipRequest {
                        ceiling_micro_usd,
                        ends_at: None,
                        scope_digest: None,
                    },
                )
                .await
                .unwrap();
                let grant = gate
                    .authorize_queue_start(&action)
                    .await
                    .unwrap()
                    .expect("the schedule spends under its consent");
                let run = SponsoredRun {
                    terms_version: grant.terms_version,
                    membership_generation: grant.membership_generation,
                    ..sponsored_run(grant.job_id, BOT, open_until())
                };
                let runs = Arc::new(PgSponsoredRuns::new(pool.clone()));
                runs.open(&run).await.unwrap();
                Self {
                    pool,
                    gate,
                    action,
                    runs,
                    binding: BindingSigner::new(SECRET).mint(&run),
                    tasks: tokio_util::task::TaskTracker::new(),
                }
            }

            fn recorder(&self) -> Arc<dyn UsageRecorder> {
                ai_usage_outbound::composition::pg_recorder_with_enforcement(
                    self.pool.clone(),
                    ai_usage_core::AiUsageEnforcement::Enabled,
                )
            }

            fn state(
                &self,
                upstream_url: &str,
            ) -> GatewayState<InMemoryAgentSessionRepo, FixedComputer> {
                GatewayState::new(
                    Arc::new(InMemoryAgentSessionRepo::new()),
                    FixedComputer(None),
                    Arc::new(DisabledAiAdmissionService),
                    self.recorder(),
                    upstream_url,
                    "upstream-key",
                )
                .unwrap()
                .with_brains(brains_with(
                    Arc::new(OneAgent),
                    rollout_for_creator(true),
                    Arc::default(),
                    &self.tasks,
                ))
                .with_sponsorship(
                    self.gate.clone(),
                    Arc::new(ai_usage_outbound::PgUsageRepo::new(self.pool.clone())),
                )
                .with_sponsorship_bindings(SponsorshipBindings {
                    brains: SponsoredBrains {
                        runs: self.runs.clone(),
                        bots: Arc::new(AgentsBots),
                    },
                    signer: BindingSigner::new(SECRET),
                    gate: self.gate.clone(),
                })
            }

            /// `request` as the run's agent sends it: with the run's binding.
            fn bound(&self, mut request: HttpRequest<Body>) -> HttpRequest<Body> {
                request.headers_mut().insert(
                    agent_wake::SPONSORSHIP_BINDING_HEADER,
                    HeaderValue::from_str(self.binding.expose_secret()).unwrap(),
                );
                request
            }

            async fn call(&self, upstream_url: &str) -> StatusCode {
                let response = router(self.state(upstream_url))
                    .oneshot(self.bound(brain_request("mak_agent")))
                    .await
                    .unwrap();
                let status = response.status();
                to_bytes(response.into_body(), usize::MAX).await.unwrap();
                status
            }

            async fn books(&self) -> Books {
                let ledger = sqlx::query!(
                    "SELECT spent_micro_usd, held_micro_usd FROM scheduled_sponsorship_spend",
                )
                .fetch_one(&self.pool)
                .await
                .unwrap();
                Books {
                    spent: ledger.spent_micro_usd,
                    held: ledger.held_micro_usd,
                    holds: sqlx::query_scalar!(
                        "SELECT state FROM scheduled_sponsorship_holds ORDER BY created_at",
                    )
                    .fetch_all(&self.pool)
                    .await
                    .unwrap(),
                    usage: sqlx::query_scalar!("SELECT user_id FROM ai_usage ORDER BY created_at")
                        .fetch_all(&self.pool)
                        .await
                        .unwrap(),
                }
            }

            /// The books once the gateway's background work is done, as at
            /// shutdown.
            async fn books_at_shutdown(&self) -> Books {
                self.tasks.close();
                self.tasks.wait().await;
                self.books().await
            }

            /// Wait for the books to read as `expected`: usage is recorded on
            /// a task of the recorder's own.
            async fn settle_to(&self, expected: Books) {
                let mut last = None;
                for _ in 0..500 {
                    let books = self.books().await;
                    if books == expected {
                        return;
                    }
                    last = Some(books);
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                assert_eq!(last, Some(expected));
            }
        }

        fn books(spent: i64, held: i64, holds: &[&str], usage: &[&str]) -> Books {
            Books {
                spent,
                held,
                holds: holds.iter().map(ToString::to_string).collect(),
                usage: usage.iter().map(ToString::to_string).collect(),
            }
        }

        /// The value of `key` on an exported span.
        fn attribute(
            span: &opentelemetry_sdk::trace::SpanData,
            key: &str,
        ) -> Option<opentelemetry::Value> {
            span.attributes
                .iter()
                .find(|attribute| attribute.key.as_str() == key)
                .map(|attribute| attribute.value.clone())
        }

        /// `request` as sent within a new trace, and that trace's id.
        fn traced(mut request: HttpRequest<Body>) -> (HttpRequest<Body>, String) {
            opentelemetry::global::set_text_map_propagator(
                opentelemetry_sdk::propagation::TraceContextPropagator::new(),
            );
            let trace = uuid::Uuid::now_v7().simple().to_string();
            request.headers_mut().insert(
                "traceparent",
                HeaderValue::from_str(&format!("00-{trace}-00f067aa0ba902b7-01")).unwrap(),
            );
            (request, trace)
        }

        /// The span called `name` in `trace`, once it is exported.
        async fn exported(name: &str, trace: &str) -> opentelemetry_sdk::trace::SpanData {
            let crate::test_spans::ExportedSpans { exporter, provider } =
                crate::test_spans::exported_spans();
            eventually(async || {
                provider.force_flush().unwrap();
                exporter
                    .get_finished_spans()
                    .unwrap()
                    .into_iter()
                    .find(|span| {
                        span.name == name && span.span_context.trace_id().to_string() == trace
                    })
            })
            .await
        }

        /// A provider that answers every request with `status` and an error.
        async fn refusing_anthropic(status: StatusCode) -> String {
            let app = Router::new().fallback(move |_: Request| async move {
                (
                    status,
                    axum::Json(serde_json::json!({
                        "type": "error",
                        "error": { "type": "rate_limit_error", "message": "slow down" },
                    })),
                )
            });
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            url
        }

        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn its_trace_tells_who_started_it_what_paid_and_how_it_settled(pool: sqlx::PgPool) {
            // Before the call, so its spans are exported.
            crate::test_spans::exported_spans();
            let ledger = Ledger::open(pool, CEILING).await;
            let (upstream_url, _) = fake_anthropic().await;
            let (request, trace) = traced(ledger.bound(brain_request("mak_agent")));

            let response = router(ledger.state(&upstream_url))
                .oneshot(request)
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            to_bytes(response.into_body(), usize::MAX).await.unwrap();
            ledger
                .settle_to(books(ANSWER_COST, 0, &["settled"], &[PAYER]))
                .await;

            let hold = sqlx::query!("SELECT id, invocation_id FROM scheduled_sponsorship_holds")
                .fetch_one(&ledger.pool)
                .await
                .unwrap();
            let call = exported("anthropic_gateway.messages", &trace).await;
            let action = ledger.action.id.unwrap();
            for (key, expected) in [
                ("billing.initiator.kind", "schedule".to_owned()),
                ("billing.initiator.id", action.to_string()),
                ("agent.user.id", agent_credentials::telemetry_id(AGENT)),
                ("billing.entitlement", "sponsorship".to_owned()),
                ("billing.payer.id", agent_credentials::telemetry_id(PAYER)),
                ("sponsorship.hold_id", hold.id.to_string()),
                ("sponsorship.invocation_id", hold.invocation_id.to_string()),
                ("billing.settlement", "usage_recorded".to_owned()),
            ] {
                assert_eq!(attribute(&call, key), Some(expected.into()), "{key}");
            }
            assert_eq!(
                attribute(&call, "sponsorship.hold_micro_usd"),
                Some(HOLD.into())
            );
            assert!(attribute(&call, "sponsorship.terms_version").is_some());
            assert!(attribute(&call, "sponsorship.membership_generation").is_some());

            let settled = exported("ai_usage.record", &trace).await;
            assert_eq!(
                attribute(&settled, "sponsorship.hold_id"),
                Some(hold.id.to_string().into())
            );
            assert!(attribute(&settled, "usage.cost_usd").is_some());
        }

        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn replaying_a_call_neither_holds_nor_charges_twice(pool: sqlx::PgPool) {
            let ledger = Ledger::open(pool, CEILING).await;
            let grant = ledger
                .gate
                .authorize_queue_start(&ledger.action)
                .await
                .unwrap()
                .unwrap();
            let request = SponsorshipHoldRequest {
                action_id: grant.job_id,
                terms_version: grant.terms_version,
                invocation_id: uuid::Uuid::now_v7(),
                amount_micro_usd: HOLD,
                expires_at: open_until(),
            };
            let reserve = async || ledger.gate.reserve_paid_send(&grant, request.clone()).await;
            let hold = reserve().await.unwrap().unwrap();
            assert_eq!(reserve().await.unwrap().unwrap().id, hold.id);
            assert_eq!(ledger.books().await, books(0, HOLD, &["held"], &[]));

            // The same answer's usage, delivered twice.
            let usage = ai_usage_core::service::UsageServiceImpl::new(
                ai_usage_outbound::PgUsageRepo::new(ledger.pool.clone()),
            )
            .with_enforcement(ai_usage_core::AiUsageEnforcement::Enabled);
            let event = UsageContext::new(AiFeature::AgentSession, grant.payer_user_id.clone())
                .with_sponsorship_hold_id(hold.id)
                .into_event(
                    "claude-haiku-4-5".to_owned(),
                    UsageAmount::Tokens {
                        input: 9,
                        output: 5,
                        cache_read: 2,
                        cache_write: 0,
                    },
                );
            usage.record_now(event.clone()).await.unwrap();
            assert!(usage.record_now(event).await.is_err());
            // A settled invocation is never sent again.
            assert!(reserve().await.is_err());
            assert_eq!(
                ledger.books().await,
                books(ANSWER_COST, 0, &["settled"], &[PAYER])
            );
        }

        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn a_call_over_the_ceiling_costs_nothing(pool: sqlx::PgPool) {
            let ledger = Ledger::open(pool, HOLD - 1).await;
            let (upstream_url, seen) = fake_anthropic().await;

            assert_eq!(ledger.call(&upstream_url).await, StatusCode::FORBIDDEN);

            assert!(seen.lock().unwrap().is_empty());
            assert_eq!(ledger.books().await, books(0, 0, &[], &[]));
        }

        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn revoking_consent_stops_the_open_runs_next_call(pool: sqlx::PgPool) {
            let ledger = Ledger::open(pool, CEILING).await;
            let (upstream_url, seen) = fake_anthropic().await;
            assert_eq!(ledger.call(&upstream_url).await, StatusCode::OK);
            let settled = || books(ANSWER_COST, 0, &["settled"], &[PAYER]);
            ledger.settle_to(settled()).await;

            ledger
                .gate
                .revoke_sponsorship(
                    &ledger.action,
                    &RoxUserIdStr::parse_from_str(PAYER).unwrap().into_owned(),
                    RevokeSponsorshipRequest::default(),
                )
                .await
                .unwrap();

            assert_eq!(ledger.call(&upstream_url).await, StatusCode::FORBIDDEN);
            assert_eq!(seen.lock().unwrap().len(), 1);
            assert_eq!(ledger.books().await, settled());
        }

        /// The caller hangs up after the hold commits and before the request
        /// goes out, while its screen notices are read.
        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn a_call_cancelled_before_it_is_sent_gives_its_hold_back(pool: sqlx::PgPool) {
            let screens = crate::computers::screen::test_screens(pool.clone()).await;
            handed_back(&screens).await;
            let ledger = Ledger::open(pool.clone(), CEILING).await;
            let (upstream_url, seen) = fake_anthropic().await;
            let mut notices = pool.begin().await.unwrap();
            sqlx::query!("LOCK TABLE computer_screen_agent_notices IN ACCESS EXCLUSIVE MODE")
                .execute(&mut *notices)
                .await
                .unwrap();

            let app = router(ledger.state(&upstream_url).with_screen_notices(screens));
            let call = tokio::spawn(app.oneshot(ledger.bound(brain_message("mak_agent"))));
            let held = eventually(async || {
                let books = ledger.books().await;
                (books.held > 0).then_some(books)
            })
            .await;
            assert_eq!(held.holds, ["held"]);
            call.abort();
            assert!(call.await.unwrap_err().is_cancelled());

            assert_eq!(
                ledger.books_at_shutdown().await,
                books(0, 0, &["released"], &[])
            );
            notices.rollback().await.unwrap();
            assert!(seen.lock().unwrap().is_empty());
        }

        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn a_rate_limited_call_gives_its_hold_back(pool: sqlx::PgPool) {
            crate::test_spans::exported_spans();
            // Room for one hold, so a kept one would refuse the next call.
            let ledger = Ledger::open(pool, HOLD).await;
            let limited_url = refusing_anthropic(StatusCode::TOO_MANY_REQUESTS).await;
            let (request, trace) = traced(ledger.bound(brain_request("mak_agent")));

            let response = router(ledger.state(&limited_url))
                .oneshot(request)
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
            to_bytes(response.into_body(), usize::MAX).await.unwrap();

            // Given back before the caller hears, so its retry finds the room.
            assert_eq!(ledger.books().await, books(0, 0, &["released"], &[]));
            let call = exported("anthropic_gateway.messages", &trace).await;
            let settlements: Vec<_> = call
                .attributes
                .iter()
                .filter(|attribute| attribute.key.as_str() == "billing.settlement")
                .map(|attribute| attribute.value.to_string())
                .collect();
            assert_eq!(settlements, ["released"]);

            let (upstream_url, _) = fake_anthropic().await;
            assert_eq!(ledger.call(&upstream_url).await, StatusCode::OK);
            ledger
                .settle_to(books(ANSWER_COST, 0, &["released", "settled"], &[PAYER]))
                .await;
        }

        /// A server error may follow work the provider charges for.
        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn a_call_the_provider_fails_keeps_its_hold(pool: sqlx::PgPool) {
            let ledger = Ledger::open(pool, CEILING).await;
            let failing_url = refusing_anthropic(StatusCode::INTERNAL_SERVER_ERROR).await;

            assert_eq!(
                ledger.call(&failing_url).await,
                StatusCode::INTERNAL_SERVER_ERROR
            );

            assert_eq!(
                ledger.books_at_shutdown().await,
                books(0, HOLD, &["held"], &[])
            );
        }

        /// Once the request may have reached the provider its outcome is
        /// unknown: the hold stays, and is charged when it expires.
        #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
        async fn a_call_cancelled_after_it_is_sent_keeps_its_hold(pool: sqlx::PgPool) {
            let ledger = Ledger::open(pool, CEILING).await;
            let (sent, mut arrived) = tokio::sync::mpsc::unbounded_channel();
            let silent = Router::new().fallback(move |_: Request| {
                sent.send(()).unwrap();
                std::future::pending::<Response>()
            });
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let upstream_url = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, silent).await.unwrap() });

            let app = router(ledger.state(&upstream_url));
            let call = tokio::spawn(app.oneshot(ledger.bound(brain_request("mak_agent"))));
            arrived.recv().await.unwrap();
            call.abort();
            assert!(call.await.unwrap_err().is_cancelled());

            assert_eq!(
                ledger.books_at_shutdown().await,
                books(0, HOLD, &["held"], &[])
            );
            let expired = chrono::Utc::now() + chrono::Duration::minutes(16);
            assert_eq!(
                ledger
                    .gate
                    .forfeit_expired_holds(expired, 10)
                    .await
                    .unwrap(),
                1
            );
            assert_eq!(ledger.books().await, books(HOLD, 0, &["forfeited"], &[]));
        }
    }
}
