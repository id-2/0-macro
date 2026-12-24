use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::{body::Body, http::Request};
use bots_core::{
    browser_access::{BrowserAccess, RoxHosts},
    browser_screens::{
        BotBrowserRequest, BotBrowserRequestStatus, BotBrowserSession, BotBrowserState,
        BrowserControl, ScreenAddress,
    },
};
use chrono::DateTime;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::browser_access::test::{Accounts, BOT, OneBot};

const LINK: &str = "https://screen.example/live?token=secret";

/// One open browser, `browser-1`, whose bot waits for its owner. It keeps what
/// was asked of it.
#[derive(Default)]
struct OneBrowser(Mutex<Vec<String>>);

impl OneBrowser {
    fn note(&self, session: &str, what: String) -> Result<(), BrowserScreenError> {
        if session != "browser-1" {
            return Err(BrowserScreenError::NotFound);
        }
        self.0.lock().unwrap().push(what);
        Ok(())
    }
}

#[async_trait]
impl BrowserControl for OneBrowser {
    async fn current(&self, _: BotId) -> Result<Option<BotBrowserSession>, BrowserScreenError> {
        Ok(Some(BotBrowserSession {
            id: "browser-1".to_owned(),
            host: Some("example.com".to_owned()),
            url: Some("https://example.com/login".to_owned()),
            tab: Some("5f1c".to_owned()),
            opened_at: DateTime::UNIX_EPOCH,
            state: BotBrowserState::Waiting,
            request: Some(BotBrowserRequest {
                id: "request-1".to_owned(),
                reason: "Sign in.".to_owned(),
                status: BotBrowserRequestStatus::Waiting,
                created_at: DateTime::UNIX_EPOCH,
                expires_at: DateTime::UNIX_EPOCH,
            }),
        }))
    }

    async fn screen(
        &self,
        _: BotId,
        session: &str,
        mode: BotBrowserScreenMode,
    ) -> Result<ScreenAddress, BrowserScreenError> {
        if mode == BotBrowserScreenMode::Control {
            return Err(BrowserScreenError::NotTaken);
        }
        self.note(session, "screen".to_owned())?;
        Ok(ScreenAddress::new(LINK.to_owned()))
    }

    async fn take_over(&self, _: BotId, session: &str) -> Result<(), BrowserScreenError> {
        self.note(session, "takeover".to_owned())
    }

    async fn hand_back(
        &self,
        _: BotId,
        session: &str,
        given: BotBrowserHandBack,
    ) -> Result<(), BrowserScreenError> {
        self.note(session, format!("handback {given:?}"))
    }

    async fn close(&self, _: BotId, session: &str) -> Result<(), BrowserScreenError> {
        self.note(session, "close".to_owned())
    }
}

struct Answer {
    status: StatusCode,
    cache: Option<String>,
    body: Value,
}

async fn send(
    control: Option<Arc<dyn BrowserControl>>,
    token: &str,
    method: &str,
    path: &str,
    body: Value,
) -> Answer {
    let access = Arc::new(BrowserAccess::new(
        OneBot::default(),
        RoxHosts::new(["rox.example".to_owned()]),
    ));
    let app: Router = browser_screens_router(BrowserScreensRouterState::new(
        Arc::new(BrowserScreens::new(access, control)),
        RoxAuthorizationState::new(Arc::new(Accounts)),
    ));
    let request = Request::builder()
        .method(method)
        .uri(format!("/bots/{BOT}/browser{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let cache = response
        .headers()
        .get(header::CACHE_CONTROL)
        .map(|value| value.to_str().unwrap().to_owned());
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    Answer {
        status,
        cache,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

#[tokio::test]
async fn only_the_owner_in_person_gets_the_screen_takes_over_and_hands_back() {
    for (path, body, done) in [
        (
            "/sessions/browser-1/screen",
            json!({ "mode": "view" }),
            StatusCode::OK,
        ),
        (
            "/sessions/browser-1/takeover",
            Value::Null,
            StatusCode::NO_CONTENT,
        ),
        (
            "/sessions/browser-1/handback",
            json!({ "outcome": "done" }),
            StatusCode::NO_CONTENT,
        ),
    ] {
        for (token, expected) in [
            ("person", done),
            ("agent", StatusCode::FORBIDDEN),
            ("key", StatusCode::FORBIDDEN),
            ("stranger", StatusCode::NOT_FOUND),
        ] {
            let browser = Arc::new(OneBrowser::default());
            let answer = send(Some(browser.clone()), token, "POST", path, body.clone()).await;
            assert_eq!(answer.status, expected, "{path} as {token}");
            let asked = browser.0.lock().unwrap().len();
            assert_eq!(asked, usize::from(token == "person"), "{path} as {token}");
        }
    }
}

#[tokio::test]
async fn a_screen_link_is_never_cached_and_control_takes_a_takeover() {
    let browser: Arc<dyn BrowserControl> = Arc::new(OneBrowser::default());
    let path = "/sessions/browser-1/screen";
    let look = send(
        Some(browser.clone()),
        "person",
        "POST",
        path,
        json!({ "mode": "view" }),
    )
    .await;
    assert_eq!(look.body, json!({ "url": LINK }));
    assert_eq!(look.cache.as_deref(), Some("no-store"));

    let mode = json!({ "mode": "control" });
    let control = send(Some(browser), "person", "POST", path, mode).await;
    assert_eq!(control.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_program_sees_the_browser_and_closes_it() {
    let browser: Arc<dyn BrowserControl> = Arc::new(OneBrowser::default());
    let seen = send(Some(browser.clone()), "agent", "GET", "", Value::Null).await;
    assert_eq!(
        seen.body,
        json!({
            "available": true,
            "session": {
                "id": "browser-1",
                "host": "example.com",
                "url": "https://example.com/login",
                "tab": "5f1c",
                "openedAt": "1970-01-01T00:00:00Z",
                "state": "waiting",
                "request": {
                    "id": "request-1",
                    "reason": "Sign in.",
                    "status": "waiting",
                    "createdAt": "1970-01-01T00:00:00Z",
                    "expiresAt": "1970-01-01T00:00:00Z",
                },
            },
        })
    );
    for (token, session, expected) in [
        ("agent", "browser-1", StatusCode::NO_CONTENT),
        ("agent", "browser-2", StatusCode::NOT_FOUND),
        ("stranger", "browser-1", StatusCode::NOT_FOUND),
    ] {
        let path = format!("/sessions/{session}");
        let closed = send(Some(browser.clone()), token, "DELETE", &path, Value::Null).await;
        assert_eq!(closed.status, expected, "{session} as {token}");
    }
}

#[tokio::test]
async fn without_a_runtime_no_browser_is_available() {
    let seen = send(None, "person", "GET", "", Value::Null).await;
    assert_eq!(seen.body, json!({ "available": false, "session": null }));
    let path = "/sessions/browser-1/takeover";
    let taken = send(None, "person", "POST", path, Value::Null).await;
    assert_eq!(taken.status, StatusCode::NOT_FOUND);
}
