use super::page::{Target, tab_on_screen};
use super::*;
use crate::agent_browser::port::{
    BrowserAction, BrowserActionOutcome, BrowserActionRequest, BrowserRuntime, LoginCookie,
    LoginState, OWNER_STEP, OpenSession, PAGE_MOVED, PackageError, SESSION_CLOSED, ScreenMode,
};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

const TOKEN: &str = "cf-token-secret";
const SESSION: &str = "0b7c-session";
const LINK: &str = "https://live.example/ui?token=bearer-secret";

/// What the fake Cloudflare has, and what it was asked.
struct Peer {
    tabs: Vec<Value>,
    /// Every command, as `(method, params)`.
    commands: Vec<(String, Value)>,
    /// Every HTTP request: its method, and its query or body.
    requests: Vec<(&'static str, Value)>,
    /// Where a page leads instead of where it was asked to.
    redirect: Option<&'static str>,
    /// Hosts that are not on the session's list.
    blocked: &'static str,
    /// The session is gone.
    closed: bool,
    /// What the page answers when an element is looked for.
    located: Value,
    /// What the page does when it is clicked.
    on_click: OnClick,
    cookies: Value,
}

#[derive(Clone, Copy, PartialEq)]
enum OnClick {
    Nothing,
    Dialog,
    NewTab,
    SocketBreaks,
}

type Shared = Arc<Mutex<Peer>>;

fn peer(shared: &Shared) -> MutexGuard<'_, Peer> {
    shared.lock().unwrap()
}

fn tab(id: &str, url: &str) -> Value {
    json!({ "targetId": id, "type": "page", "url": url })
}

/// Serve a fake Cloudflare, and return it with a runtime that uses it.
async fn cloudflare() -> (Shared, CloudflareBrowsers) {
    let shared = Arc::new(Mutex::new(Peer {
        tabs: vec![tab("tab-1", "about:blank")],
        commands: Vec::new(),
        requests: Vec::new(),
        redirect: None,
        blocked: "evil.net",
        closed: false,
        located: json!({ "ok": true, "x": 10, "y": 20 }),
        on_click: OnClick::Nothing,
        cookies: json!([]),
    }));
    let browser = "/accounts/account1/browser-run/devtools/browser";
    let router = Router::new()
        .route(browser, post(create))
        .route(&format!("{browser}/{SESSION}"), get(socket).delete(delete))
        .route(&format!("{browser}/{SESSION}/live_view"), post(live_view))
        .with_state(Arc::clone(&shared));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (shared, runtime(&format!("http://{address}")))
}

fn config() -> CloudflareConfig {
    CloudflareConfig::new("account1".to_owned(), TOKEN.to_owned()).unwrap()
}

fn runtime(url: &str) -> CloudflareBrowsers {
    CloudflareBrowsers::at(config(), url).unwrap()
}

fn is_authorized(headers: &HeaderMap) -> bool {
    headers
        .get("authorization")
        .is_some_and(|value| value == "Bearer cf-token-secret")
}

async fn create(
    State(shared): State<Shared>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !is_authorized(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut peer = peer(&shared);
    peer.requests.push(("create", json!([query, body])));
    Json(json!({ "sessionId": SESSION })).into_response()
}

async fn delete(State(shared): State<Shared>) -> StatusCode {
    let mut peer = peer(&shared);
    peer.requests.push(("delete", Value::Null));
    if std::mem::replace(&mut peer.closed, true) {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::OK
    }
}

async fn live_view(State(shared): State<Shared>, Json(body): Json<Value>) -> Json<Value> {
    peer(&shared).requests.push(("live_view", body));
    Json(json!({ "devtoolsFrontendUrl": LINK }))
}

async fn socket(
    State(shared): State<Shared>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    if peer(&shared).closed {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !is_authorized(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    upgrade.on_upgrade(move |socket| serve(socket, shared))
}

async fn serve(mut socket: WebSocket, shared: Shared) {
    while let Some(Ok(message)) = socket.recv().await {
        let Message::Text(text) = message else {
            continue;
        };
        let command: Value = serde_json::from_str(text.as_str()).unwrap();
        let Some(answers) = peer(&shared).answer(&command) else {
            return;
        };
        for answer in answers {
            let sent = socket.send(Message::Text(answer.to_string().into())).await;
            if sent.is_err() {
                return;
            }
        }
    }
}

impl Peer {
    /// Everything to send for a command; `None` breaks the socket.
    fn answer(&mut self, command: &Value) -> Option<Vec<Value>> {
        let method = command["method"].as_str().unwrap().to_owned();
        let params = &command["params"];
        self.commands.push((method.clone(), params.clone()));
        let event = |method: &str, params: Value| json!({ "method": method, "params": params, "sessionId": command["sessionId"] });

        let mut events = Vec::new();
        let result = match method.as_str() {
            "Target.getTargets" => json!({ "targetInfos": self.tabs }),
            "Target.attachToTarget" => {
                json!({ "sessionId": format!("to-{}", params["targetId"].as_str().unwrap()) })
            }
            "Page.getFrameTree" => {
                let session = command["sessionId"].as_str().unwrap();
                json!({ "frameTree": { "frame": { "id": format!("frame-{session}") } } })
            }
            "Page.navigate" => {
                let asked = params["url"].as_str().unwrap();
                let url = self.redirect.take().unwrap_or(asked).to_owned();
                let is_blocked = url.contains(self.blocked);
                let headers = if is_blocked {
                    json!({ "CF-Mitigated": "guardrails" })
                } else {
                    json!({})
                };
                let frame = format!("frame-{}", command["sessionId"].as_str().unwrap());
                events.push(event(
                    "Network.responseReceived",
                    json!({
                        "type": "Document",
                        "frameId": frame,
                        "response": {
                            "status": if is_blocked { 403 } else { 200 },
                            "headers": headers,
                        },
                    }),
                ));
                self.tabs[0]["url"] = json!(url);
                json!({ "frameId": frame })
            }
            "Page.createIsolatedWorld" => json!({ "executionContextId": 7 }),
            "Runtime.callFunctionOn" => {
                let answer = self.page_answer(&params["arguments"][0]["value"]);
                json!({ "result": { "type": "object", "value": answer } })
            }
            "Input.dispatchMouseEvent" if params["type"] == "mouseReleased" => {
                match self.on_click {
                    OnClick::Nothing => {}
                    OnClick::SocketBreaks => return None,
                    OnClick::Dialog => events.push(event(
                        "Page.javascriptDialogOpening",
                        json!({ "type": "confirm", "message": "Delete it all?" }),
                    )),
                    OnClick::NewTab => {
                        let mut opened = tab("tab-2", "https://login.example.com/");
                        opened["openerId"] = json!("tab-1");
                        self.tabs.push(opened);
                    }
                }
                json!({})
            }
            "Page.getLayoutMetrics" => json!({ "cssVisualViewport": {
                "pageX": 0, "pageY": 0, "clientWidth": 1280, "clientHeight": 800,
            } }),
            "Page.captureScreenshot" => json!({ "data": "/9j/4AAQ" }),
            "Network.getAllCookies" => json!({ "cookies": self.cookies }),
            "Cloudflare.getLiveView" => json!({ "devtoolsFrontendUrl": LINK }),
            "Page.handleJavaScriptDialog" if self.on_click != OnClick::Dialog => {
                return Some(vec![json!({
                    "id": command["id"],
                    "error": { "code": -32602, "message": "No dialog is showing" },
                })]);
            }
            _ => json!({}),
        };
        events.push(json!({ "id": command["id"], "result": result }));
        Some(events)
    }

    fn page_answer(&self, command: &Value) -> Value {
        match command["op"].as_str().unwrap() {
            "read" => json!({
                "ok": true,
                "host": "example.com",
                "title": "Shop",
                "text": "Welcome\n\n\n  back  ",
                "elements": [
                    { "ref": "a1-1", "role": "link", "name": "Say \"hi\"" },
                    { "ref": "a1-2", "role": "textbox", "name": "Code", "owner": "code" },
                ],
            }),
            "locate" | "fill" | "submit" => self.located.clone(),
            "exportStorage" => json!({
                "ok": true,
                "origin": "https://app.example.com",
                "items": { "jwt": "stored" },
            }),
            "idle" => json!({ "ok": true, "seconds": 7 }),
            _ => json!({ "ok": true }),
        }
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.commands
            .iter()
            .filter(|(sent, _)| sent == method)
            .map(|(_, params)| params)
            .collect()
    }
}

fn opening<'a>(url: &'a str, hosts: &'a [String], logins: &'a [LoginState]) -> OpenSession<'a> {
    OpenSession {
        runtime_id: "default-runtime",
        allowed_hosts: hosts,
        logins,
        url: Some(url),
    }
}

fn click() -> BrowserActionRequest {
    BrowserActionRequest {
        action: BrowserAction::Click,
        element_ref: Some("a1-1".to_owned()),
        host: Some("example.com".to_owned()),
        role: Some("link".to_owned()),
        name: Some("Next".to_owned()),
        ..BrowserActionRequest::default()
    }
}

/// Take a step that nobody stops.
async fn act(
    browsers: &CloudflareBrowsers,
    step: &BrowserActionRequest,
) -> Result<BrowserActionOutcome, PackageError> {
    browsers.act(SESSION, step, async { Ok(()) }).await
}

fn cookie(name: &str, domain: &str) -> LoginCookie {
    LoginCookie {
        name: name.to_owned(),
        value: "cookie-secret".to_owned(),
        domain: domain.to_owned(),
        path: "/".to_owned(),
        expires_at_secs: Some(1_800_000_000),
        http_only: true,
        secure: true,
        same_site: Some("Lax".to_owned()),
    }
}

#[tokio::test]
async fn a_session_opens_on_its_list_and_signed_in() {
    let (cloudflare, browsers) = cloudflare().await;
    let hosts = ["example.com".to_owned(), "*.example.com".to_owned()];
    let login = LoginState {
        cookies: vec![
            cookie("wide", ".example.com"),
            cookie("__Host-one", "example.com"),
        ],
        storage: Vec::new(),
    };
    let logins = [login];
    let opened = browsers
        .open_session(opening("https://example.com/", &hosts, &logins))
        .await
        .unwrap();
    assert_eq!(opened.id, SESSION);
    assert_eq!(opened.frame.url, "https://example.com/");
    assert_eq!(opened.frame.jpeg_base64, "/9j/4AAQ");
    assert_eq!(
        opened.output_text,
        "Host: example.com\nTitle: Shop\n\nWelcome\n\nback\n\nWhat can be used, by ref:\n\
         [a1-1] link \"Say \\\"hi\\\"\"\n\
         [a1-2] textbox \"Code\" (only the owner uses this)"
    );

    let peer = peer(&cloudflare);
    assert_eq!(
        peer.requests,
        [(
            "create",
            json!([
                "keep_alive=1200000",
                { "guardrails": { "allowedDomains": ["example.com", "*.example.com"] } },
            ])
        )]
    );
    let set = &peer.sent("Network.setCookies")[0]["cookies"];
    assert_eq!(set[0]["domain"], ".example.com");
    // A cookie of one host is not given to those under it.
    assert_eq!(set[1]["url"], "https://example.com/");
    assert_eq!(set[1].get("domain"), None);
    let order: Vec<&str> = peer
        .commands
        .iter()
        .map(|(method, _)| method.as_str())
        .filter(|method| ["Network.setCookies", "Page.navigate"].contains(method))
        .collect();
    assert_eq!(order, ["Network.setCookies", "Page.navigate"]);
    assert_eq!(
        peer.sent("Browser.setDownloadBehavior")[0]["behavior"],
        "deny"
    );
}

#[tokio::test]
async fn a_redirect_outside_the_list_opens_nothing_and_leaves_no_session() {
    let (cloudflare, browsers) = cloudflare().await;
    peer(&cloudflare).redirect = Some("https://evil.net/");
    let refused = browsers
        .open_session(opening("https://example.com/", &[], &[]))
        .await
        .unwrap_err();
    assert_eq!(refused.code, "host_not_allowed");
    assert_eq!(peer(&cloudflare).requests.last().unwrap().0, "delete");

    // The same on the way from one page to the next, which can be left again.
    peer(&cloudflare).closed = false;
    let go = |url: &str| BrowserActionRequest {
        action: BrowserAction::Navigate,
        url: Some(url.to_owned()),
        ..BrowserActionRequest::default()
    };
    peer(&cloudflare).redirect = Some("https://evil.net/");
    let refused = act(&browsers, &go("https://example.com/"))
        .await
        .unwrap_err();
    assert_eq!(refused.code, "host_not_allowed");
    let landed = act(&browsers, &go("https://example.com/")).await.unwrap();
    assert_eq!(landed.url, "https://example.com/");
}

#[tokio::test]
async fn a_session_closed_by_idling_is_told_apart_and_closes_again() {
    let (cloudflare, browsers) = cloudflare().await;
    peer(&cloudflare).closed = true;
    assert_eq!(
        act(&browsers, &click()).await.unwrap_err().code,
        SESSION_CLOSED
    );
    assert_eq!(
        browsers.keep_alive(SESSION).await.unwrap_err().code,
        SESSION_CLOSED
    );
    browsers.close_session(SESSION, "").await.unwrap();
}

#[tokio::test]
async fn a_step_that_is_the_owners_sends_nothing_to_the_page() {
    for why in ["password", "code", "payment"] {
        let (cloudflare, browsers) = cloudflare().await;
        peer(&cloudflare).located = json!({ "ok": false, "why": why });
        let fill = BrowserActionRequest {
            action: BrowserAction::Fill,
            value: Some("guess".to_owned()),
            ..click()
        };
        for step in [click(), fill] {
            let refused = act(&browsers, &step).await.unwrap_err();
            assert_eq!(refused.code, OWNER_STEP, "{why}");
        }
        let typed_or_clicked = peer(&cloudflare)
            .commands
            .iter()
            .any(|(method, _)| method.starts_with("Input."));
        assert!(!typed_or_clicked);
    }
}

/// The page compares what a step names with what is there.
#[tokio::test]
async fn a_step_tells_the_page_what_was_approved() {
    let (cloudflare, browsers) = cloudflare().await;
    act(&browsers, &click()).await.unwrap();
    let asked = peer(&cloudflare)
        .sent("Runtime.callFunctionOn")
        .iter()
        .map(|params| params["arguments"][0]["value"].clone())
        .find(|command| command["op"] == "locate")
        .unwrap();
    assert_eq!(
        asked,
        json!({
            "op": "locate", "ref": "a1-1",
            "host": "example.com", "role": "link", "name": "Next",
        })
    );

    peer(&cloudflare).commands.clear();
    for (why, code) in [
        ("elsewhere", PAGE_MOVED),
        ("mismatch", "element_changed"),
        ("name_button", "invalid_input"),
    ] {
        peer(&cloudflare).located = json!({ "ok": false, "why": why });
        assert_eq!(act(&browsers, &click()).await.unwrap_err().code, code);
    }
    assert!(
        peer(&cloudflare)
            .sent("Input.dispatchMouseEvent")
            .is_empty()
    );
}

/// The owner takes over while a step is being let through: the step does
/// nothing, and they learn it is theirs only once that is certain.
#[tokio::test]
async fn a_takeover_waits_for_the_step_that_is_being_taken() {
    let (cloudflare, browsers) = cloudflare().await;
    let (asked, was_asked) = tokio::sync::oneshot::channel();
    let (refuse, refused) = tokio::sync::oneshot::channel::<()>();
    let may_act = async {
        asked.send(()).unwrap();
        refused.await.unwrap();
        Err(PackageError::new("control_revoked", "taken"))
    };
    let request = click();
    let step = browsers.act(SESSION, &request, may_act);
    let takeover = async {
        was_asked.await.unwrap();
        let mut idle = std::pin::pin!(browsers.owner_idle_secs(SESSION));
        let soon = std::time::Duration::from_millis(100);
        assert!(tokio::time::timeout(soon, idle.as_mut()).await.is_err());
        refuse.send(()).unwrap();
        idle.await
    };
    let (step, idle) = tokio::join!(step, takeover);
    assert_eq!(step.unwrap_err().code, "control_revoked");
    assert_eq!(idle, Ok(7));
    let peer = peer(&cloudflare);
    assert!(peer.sent("Input.dispatchMouseEvent").is_empty());
    assert!(peer.sent("Page.handleJavaScriptDialog").is_empty());
}

#[tokio::test]
async fn an_exported_login_is_only_the_sites() {
    let (cloudflare, browsers) = cloudflare().await;
    let sent = |name: &str, domain: &str, expires: f64| {
        json!({
            "name": name, "value": "cookie-secret", "domain": domain, "path": "/",
            "expires": expires, "size": 20, "httpOnly": true, "secure": true,
            "session": expires < 0.0,
        })
    };
    peer(&cloudflare).cookies = json!([
        sent("lasting", ".example.com", 1_800_000_000.5),
        sent("short", "app.example.com", -1.0),
        sent("other", "evil.net", 1_800_000_000.0),
        sent("lookalike", "notexample.com", 1_800_000_000.0),
    ]);
    let login = browsers.export_login(SESSION, "example.com").await.unwrap();
    let kept: Vec<_> = login
        .cookies
        .iter()
        .map(|cookie| (cookie.name.as_str(), cookie.expires_at_secs))
        .collect();
    assert_eq!(kept, [("lasting", Some(1_800_000_000)), ("short", None)]);
    assert_eq!(login.storage[0].items["jwt"], "stored");

    let elsewhere = browsers.export_login(SESSION, "evil.net").await.unwrap();
    assert_eq!(elsewhere.cookies.len(), 1);
    assert!(elsewhere.storage.is_empty());
}

#[tokio::test]
async fn a_dialog_is_dismissed_and_told() {
    let (cloudflare, browsers) = cloudflare().await;
    peer(&cloudflare).on_click = OnClick::Dialog;
    let outcome = act(&browsers, &click()).await.unwrap();
    assert!(outcome.output_text.contains("\"Delete it all?\""));
    let peer = peer(&cloudflare);
    let answers = peer.sent("Page.handleJavaScriptDialog");
    assert!(answers.iter().all(|params| params["accept"] == false));
    // One before the step, in case one was open, and one for this dialog.
    assert_eq!(answers.len(), 2);
}

#[tokio::test]
async fn a_step_goes_on_in_the_tab_it_opened() {
    let (cloudflare, browsers) = cloudflare().await;
    peer(&cloudflare).on_click = OnClick::NewTab;
    let before = browsers.tab_mark(SESSION).await.unwrap();
    assert_eq!(browsers.tab_mark(SESSION).await.unwrap(), before);
    let outcome = act(&browsers, &click()).await.unwrap();
    assert_eq!(outcome.url, "https://login.example.com/");
    // The owner's app hears that another tab is on screen, and not which.
    let after = browsers.tab_mark(SESSION).await.unwrap();
    assert_ne!(after, before);
    assert!(!after.contains("tab-2") && !before.contains("tab-1"));
    assert_eq!(
        browsers.current_url(SESSION).await.unwrap(),
        "https://login.example.com/"
    );
}

#[tokio::test]
async fn a_step_the_socket_broke_on_is_not_repeated() {
    let (cloudflare, browsers) = cloudflare().await;
    peer(&cloudflare).on_click = OnClick::SocketBreaks;
    let lost = act(&browsers, &click()).await.unwrap_err();
    assert_eq!(lost.code, "page_failed");
    assert_eq!(peer(&cloudflare).sent("Input.dispatchMouseEvent").len(), 3);
    // The session goes on over a new socket.
    browsers.keep_alive(SESSION).await.unwrap();
}

#[tokio::test]
async fn a_link_to_look_can_not_be_used_to_act() {
    let (cloudflare, browsers) = cloudflare().await;
    let link = browsers.live_screen(SESSION, ScreenMode::View).await;
    assert_eq!(link.unwrap().into_secret_url(), LINK);
    {
        let peer = peer(&cloudflare);
        let (kind, asked) = peer.requests.last().unwrap();
        assert_eq!(*kind, "live_view");
        assert_eq!(asked["guardrails"], json!({ "mode": "readonly" }));
        assert_eq!(asked["targetId"], "tab-1");
    }
    let link = browsers.live_screen(SESSION, ScreenMode::Control).await;
    assert_eq!(link.unwrap().into_secret_url(), LINK);
    assert_eq!(peer(&cloudflare).requests.len(), 1);
}

#[tokio::test]
async fn an_id_that_is_no_id_reaches_no_address() {
    let (cloudflare, browsers) = cloudflare().await;
    for id in ["", "../../other", "a/b", "a?b"] {
        let refused = browsers.keep_alive(id).await.unwrap_err();
        assert_eq!(refused.code, "not_found", "{id}");
    }
    assert!(peer(&cloudflare).commands.is_empty());
}

#[tokio::test]
async fn no_secret_is_printed_or_told() {
    let (_, browsers) = cloudflare().await;
    let config = config();
    for printed in [format!("{config:?}"), format!("{browsers:?}")] {
        assert!(!printed.contains(TOKEN), "{printed}");
        assert!(printed.contains("account1"));
    }

    // Nothing listens there.
    let unreachable = runtime("http://127.0.0.1:1");
    for error in [
        unreachable.keep_alive(SESSION).await.unwrap_err(),
        unreachable.close_session(SESSION, "").await.unwrap_err(),
    ] {
        assert_eq!(error.code, "browser_unavailable");
        assert!(!error.detail.contains(TOKEN) && !error.detail.contains("127.0.0.1"));
    }

    for (account, token) in [("", TOKEN), ("account1", " "), ("a/b", TOKEN)] {
        let refused = CloudflareConfig::new(account.to_owned(), token.to_owned()).unwrap_err();
        assert_eq!(refused.code, "invalid_config");
        assert!(!refused.detail.contains(TOKEN));
    }
}

#[test]
fn the_tab_on_screen_is_the_newest_of_those_that_opened_one_another() {
    let target = |id: &str, kind: &str, opener: Option<&str>| Target {
        target_id: id.to_owned(),
        kind: kind.to_owned(),
        url: "https://example.com/".to_owned(),
        opener_id: opener.map(str::to_owned),
    };
    let on_screen = |targets: &[Target]| tab_on_screen(targets).map(|tab| tab.target_id.clone());
    assert_eq!(on_screen(&[]), None);
    assert_eq!(on_screen(&[target("w", "service_worker", None)]), None);

    let mut targets = vec![
        target("c", "page", Some("b")),
        target("a", "page", None),
        target("b", "page", Some("a")),
    ];
    assert_eq!(on_screen(&targets).as_deref(), Some("c"));
    // It closed: the one that opened it is back.
    targets.remove(0);
    assert_eq!(on_screen(&targets).as_deref(), Some("b"));
    // The opener is gone.
    targets.remove(0);
    assert_eq!(on_screen(&targets).as_deref(), Some("b"));
}
