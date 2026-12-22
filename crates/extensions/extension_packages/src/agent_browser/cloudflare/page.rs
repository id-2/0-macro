//! The page a session is on: finding it, reading it, using it and taking its
//! picture.

use super::cdp::{CdpError, Connection};
use crate::agent_browser::hosted::unix_time;
use crate::agent_browser::port::{
    BrowserAction, BrowserActionRequest, OWNER_STEP, PAGE_MOVED, PackageError, PreviewFrame,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// What runs in the page. `.mjs`, because the deploy build's source filter
/// (`nix/cloud-storage.nix`) drops `.js` files.
const PAGE_SCRIPT: &str = include_str!("page.mjs");

/// The name of the world it runs in.
const WORLD: &str = "rox";

/// The most text of a page the agent gets at a time, in characters.
pub(super) const MAX_TEXT_CHARS: usize = 12_000;

/// The most that can be used on a page the agent gets at a time.
pub(super) const MAX_ELEMENTS: usize = 150;

/// How long a page may load before the agent gets it as it is.
const LOAD_LIMIT: Duration = Duration::from_secs(10);

/// The pictures tried, each smaller than the one before, until one fits.
const PICTURES: [(f64, u8); 3] = [(0.5, 45), (0.4, 30), (0.25, 20)];

/// The most a picture may take: records and tool answers hold little more.
pub(super) const MAX_PICTURE_BASE64_CHARS: usize = 40_000;

/// The code of a failure whose cause is a closed socket. The runtime looks
/// into it and never lets it out.
pub(super) const CONNECTION_LOST: &str = "connection_lost";

/// What a failed command means to the caller.
pub(super) fn failure(error: CdpError) -> PackageError {
    match error {
        CdpError::Refused => PackageError::new(
            "page_failed",
            "the page did not take the step; read it again",
        ),
        CdpError::Lost => {
            PackageError::new(CONNECTION_LOST, "the connection to the browser was lost")
        }
        CdpError::TimedOut => PackageError::new(
            "page_timeout",
            "the page did not answer in time; read it again in a moment",
        ),
    }
}

/// A tab and the session its commands go to.
#[derive(Clone)]
pub(super) struct Page {
    pub(super) target: String,
    pub(super) session: String,
    /// Its main frame.
    pub(super) frame: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Target {
    pub(super) target_id: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) url: String,
    pub(super) opener_id: Option<String>,
}

/// The tab on screen: the newest of those that opened one another, since a
/// link or a sign-in may go on in a tab of its own.
pub(super) fn tab_on_screen(targets: &[Target]) -> Option<&Target> {
    let tabs: Vec<&Target> = targets
        .iter()
        .filter(|target| target.kind == "page" && !target.url.starts_with("devtools:"))
        .collect();
    let is_open = |id: &str| tabs.iter().any(|tab| tab.target_id == id);
    let mut on_screen = *tabs
        .iter()
        .find(|tab| !tab.opener_id.as_deref().is_some_and(is_open))
        .or(tabs.first())?;
    // No longer than there are tabs, should they name one another in a circle.
    for _ in 0..tabs.len() {
        let opened = tabs
            .iter()
            .rev()
            .find(|tab| tab.opener_id.as_deref() == Some(on_screen.target_id.as_str()));
        match opened {
            Some(tab) => on_screen = *tab,
            None => break,
        }
    }
    Some(on_screen)
}

async fn targets(connection: &Connection) -> Result<Vec<Target>, PackageError> {
    let mut answer = connection
        .send(None, "Target.getTargets", json!({}))
        .await
        .map_err(failure)?;
    serde_json::from_value(answer["targetInfos"].take()).map_err(|_| failure(CdpError::Refused))
}

/// Where the tab on screen is.
pub(super) async fn current_url(connection: &Connection) -> Result<String, PackageError> {
    let targets = targets(connection).await?;
    Ok(tab_on_screen(&targets)
        .map_or("about:blank", |target| target.url.as_str())
        .to_owned())
}

/// Which tab is on screen.
pub(super) async fn current_tab(connection: &Connection) -> Result<String, PackageError> {
    let targets = targets(connection).await?;
    tab_on_screen(&targets)
        .map(|target| target.target_id.clone())
        .ok_or_else(|| failure(CdpError::Refused))
}

fn text_of(answer: &Value, pointer: &str) -> Result<String, PackageError> {
    answer
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| failure(CdpError::Refused))
}

/// The tabs a connection has attached to, by target.
#[derive(Default)]
pub(super) struct Attached(Mutex<HashMap<String, Page>>);

impl Attached {
    /// The tab on screen, ready to be used.
    pub(super) async fn page(&self, connection: &Connection) -> Result<Page, PackageError> {
        let targets = targets(connection).await?;
        let target = match tab_on_screen(&targets) {
            Some(target) => target.target_id.clone(),
            None => {
                let blank = json!({ "url": "about:blank" });
                let created = connection
                    .send(None, "Target.createTarget", blank)
                    .await
                    .map_err(failure)?;
                text_of(&created, "/targetId")?
            }
        };
        let known = {
            let pages = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            pages.get(&target).cloned()
        };
        if let Some(page) = known {
            return Ok(page);
        }

        let attached = connection
            .send(
                None,
                "Target.attachToTarget",
                json!({ "targetId": target, "flatten": true }),
            )
            .await
            .map_err(failure)?;
        let session = text_of(&attached, "/sessionId")?;
        for enable in ["Page.enable", "Network.enable"] {
            connection
                .send(Some(&session), enable, json!({}))
                .await
                .map_err(failure)?;
        }
        let tree = connection
            .send(Some(&session), "Page.getFrameTree", json!({}))
            .await
            .map_err(failure)?;
        let page = Page {
            frame: text_of(&tree, "/frameTree/frame/id")?,
            target: target.clone(),
            session,
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(target, page.clone());
        Ok(page)
    }
}

/// What can be used on a page.
#[derive(Deserialize)]
struct Element {
    #[serde(rename = "ref")]
    element_ref: String,
    role: String,
    name: String,
    /// Why only the owner uses it.
    owner: Option<String>,
    options: Option<Vec<String>>,
    checked: Option<bool>,
}

#[derive(Deserialize)]
struct Reading {
    host: String,
    title: String,
    text: String,
    elements: Vec<Element>,
}

/// What the page said it could not do, for the model.
fn refusal(answer: &Value) -> PackageError {
    let owner = |what: &str| {
        PackageError::new(
            OWNER_STEP,
            format!(
                "Nothing was done. {what} is left to the owner: ask them to take over with \
                 browser-request-takeover, say what they should do, and do not try another way."
            ),
        )
    };
    match answer["why"].as_str().unwrap_or_default() {
        "password" => owner("A password"),
        "code" => owner("A one-time code"),
        "payment" => owner("A payment"),
        "missing" => PackageError::new(
            "element_not_found",
            "that element is not on the page any more; read the page and pick it again",
        ),
        "changed" => PackageError::new(
            "element_changed",
            "that element is not what it was; read the page and pick it again",
        ),
        "elsewhere" => PackageError::new(
            PAGE_MOVED,
            "nothing was done: the page is not on that host now; read it and pick again",
        ),
        "mismatch" => PackageError::new(
            "element_changed",
            "nothing was done: that ref is another element; give its role and name exactly as \
             your newest reading does",
        ),
        "name_button" => PackageError::new(
            "invalid_input",
            "nothing was done: submit a form with the ref of its own button",
        ),
        "covered" => PackageError::new(
            "element_covered",
            "something else covers that element, such as a banner; read the page again",
        ),
        "not_a_field" => {
            PackageError::new("invalid_input", "that element can't be filled; click it")
        }
        "no_option" => PackageError::new("invalid_input", "the list has no such option"),
        "no_form" => PackageError::new("invalid_input", "there is no form to submit there"),
        "selector" => PackageError::new("invalid_input", "that is not a CSS selector"),
        _ => failure(CdpError::Refused),
    }
}

fn accepted(answer: Value) -> Result<Value, PackageError> {
    if answer["ok"] == true {
        Ok(answer)
    } else {
        Err(refusal(&answer))
    }
}

/// Lines without the blank space pages are full of.
fn tidy(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        let follows_blank = lines.last().is_none_or(|last| last.is_empty());
        if !(line.is_empty() && follows_blank) {
            lines.push(line);
        }
    }
    lines.join("\n").trim_end().to_owned()
}

/// A reading as the model gets it. Names are quoted, so a page can't pass its
/// words off as another element.
fn describe(reading: &Reading, notes: &[String]) -> String {
    let mut lines = notes.to_vec();
    lines.push(format!("Host: {}", reading.host));
    lines.push(format!("Title: {}", reading.title));
    lines.push(String::new());
    lines.push(tidy(&reading.text));
    if reading.text.chars().count() >= MAX_TEXT_CHARS {
        lines.push("(The page has more text than this.)".to_owned());
    }
    lines.push(String::new());
    lines.push("What can be used, by ref:".to_owned());
    for element in &reading.elements {
        let mut line = format!(
            "[{}] {} {}",
            element.element_ref,
            element.role,
            json!(element.name)
        );
        if let Some(checked) = element.checked {
            line.push_str(if checked { " (on)" } else { " (off)" });
        }
        if let Some(options) = &element.options {
            line.push_str(&format!(" options: {}", json!(options)));
        }
        if element.owner.is_some() {
            line.push_str(" (only the owner uses this)");
        }
        lines.push(line);
    }
    if reading.elements.len() >= MAX_ELEMENTS {
        lines.push("(The page has more than these.)".to_owned());
    }
    lines.join("\n")
}

impl Page {
    /// Run one command of the page script.
    pub(super) async fn ask(
        &self,
        connection: &Connection,
        command: Value,
    ) -> Result<Value, PackageError> {
        self.ask_page(connection, command).await.map_err(failure)
    }

    async fn ask_page(&self, connection: &Connection, command: Value) -> Result<Value, CdpError> {
        // The same world each time, until the frame has another page.
        let world = connection
            .send(
                Some(&self.session),
                "Page.createIsolatedWorld",
                json!({ "frameId": self.frame, "worldName": WORLD }),
            )
            .await?;
        let mut answer = connection
            .send(
                Some(&self.session),
                "Runtime.callFunctionOn",
                json!({
                    "functionDeclaration": PAGE_SCRIPT,
                    "executionContextId": world["executionContextId"],
                    "arguments": [{ "value": command }],
                    "returnByValue": true,
                    "awaitPromise": true,
                }),
            )
            .await?;
        if answer.get("exceptionDetails").is_some() {
            return Err(CdpError::Refused);
        }
        Ok(answer["result"]["value"].take())
    }

    /// Close a dialog that would hold everything up. There mostly is none.
    pub(super) async fn dismiss_dialog(&self, connection: &Connection) -> Result<(), PackageError> {
        let dismissed = connection
            .send(
                Some(&self.session),
                "Page.handleJavaScriptDialog",
                json!({ "accept": false }),
            )
            .await;
        match dismissed {
            Ok(_) | Err(CdpError::Refused) => Ok(()),
            Err(error) => Err(failure(error)),
        }
    }

    /// Wait until the page has loaded, or long enough. Fails where the list of
    /// sites blocked it.
    pub(super) async fn settle(&self, connection: &Connection) -> Result<(), PackageError> {
        let settled = async {
            loop {
                let calm = self.ask_page(connection, json!({ "op": "settled" })).await;
                match calm {
                    // The page was replaced meanwhile: wait for the new one.
                    Err(CdpError::Refused) => {
                        let open = targets(connection).await?;
                        if !open.iter().any(|tab| tab.target_id == self.target) {
                            return Err(failure(CdpError::Refused));
                        }
                        connection.loaded(&self.frame).await;
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    Err(error) => return Err(failure(error)),
                    Ok(_) => {
                        // A page that was asked for but did not answer yet
                        // leaves the old one calm.
                        let was_loading = connection.is_loading(&self.frame);
                        if !was_loading {
                            return Ok(());
                        }
                        connection.loaded(&self.frame).await;
                    }
                }
            }
        };
        match tokio::time::timeout(LOAD_LIMIT, settled).await {
            Ok(settled) => settled?,
            // Some pages never stop loading. What is there can be read.
            Err(_) => {}
        }
        if connection.is_blocked(&self.frame) {
            return Err(PackageError::new(
                "host_not_allowed",
                "that page is not on the owner's list of sites; only the owner adds to it",
            ));
        }
        Ok(())
    }

    /// Go to `url`. What follows is [`Self::settle`]'s.
    pub(super) async fn navigate(
        &self,
        connection: &Connection,
        url: &str,
    ) -> Result<(), PackageError> {
        let answer = connection
            .send(Some(&self.session), "Page.navigate", json!({ "url": url }))
            .await;
        match answer {
            Ok(answer) => {
                // A code such as net::ERR_NAME_NOT_RESOLVED. A download aborts
                // the page and is told apart by its note.
                let error = answer["errorText"].as_str().unwrap_or_default();
                if !error.is_empty() && error != "net::ERR_ABORTED" {
                    return Err(PackageError::new(
                        "page_failed",
                        format!("the page did not open: {error}"),
                    ));
                }
            }
            // A slow site: what there is of it is read next.
            Err(CdpError::TimedOut) => {}
            Err(error) => return Err(failure(error)),
        }
        Ok(())
    }

    /// Take a step that is not a visit to an address.
    pub(super) async fn step(
        &self,
        connection: &Connection,
        request: &BrowserActionRequest,
    ) -> Result<(), PackageError> {
        let mut command = json!({});
        for (field, said) in [
            ("ref", &request.element_ref),
            ("selector", &request.selector),
            ("host", &request.host),
            ("role", &request.role),
            ("name", &request.name),
        ] {
            if let Some(said) = said {
                command[field] = json!(said);
            }
        }
        let named = request.element_ref.is_some() || request.selector.is_some();
        let needs_element = matches!(request.action, BrowserAction::Fill | BrowserAction::Click);
        if needs_element && !named {
            return Err(PackageError::new(
                "invalid_input",
                "name the element by its ref",
            ));
        }

        match request.action {
            BrowserAction::Navigate | BrowserAction::Read => Ok(()),
            BrowserAction::Click => {
                command["op"] = json!("locate");
                let place = accepted(self.ask(connection, command).await?)?;
                self.click(connection, &place).await
            }
            BrowserAction::Fill => {
                let value = request
                    .value
                    .as_deref()
                    .ok_or_else(|| PackageError::new("invalid_input", "value is required"))?;
                command["op"] = json!("fill");
                command["value"] = json!(value);
                let answer = accepted(self.ask(connection, command).await?)?;
                if answer["typed"] == true {
                    self.type_text(connection, value).await?;
                }
                Ok(())
            }
            BrowserAction::Submit => {
                command["op"] = json!("submit");
                accepted(self.ask(connection, command).await?).map(drop)
            }
            BrowserAction::Upload => Err(PackageError::new(
                "action_not_allowed",
                "files can't be attached in this browser; ask the owner to take over and do it",
            )),
            // Its answer is read by `run_script`.
            BrowserAction::Script => Ok(()),
        }
    }

    async fn click(&self, connection: &Connection, place: &Value) -> Result<(), PackageError> {
        for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
            let button = if kind == "mouseMoved" { "none" } else { "left" };
            let event = json!({
                "type": kind,
                "x": place["x"],
                "y": place["y"],
                "button": button,
                "buttons": buttons,
                "clickCount": i32::from(kind != "mouseMoved"),
            });
            connection
                .send(Some(&self.session), "Input.dispatchMouseEvent", event)
                .await
                .map_err(failure)?;
        }
        Ok(())
    }

    /// Type over what is selected in the field the cursor is in.
    async fn type_text(&self, connection: &Connection, text: &str) -> Result<(), PackageError> {
        if !text.is_empty() {
            return connection
                .send(
                    Some(&self.session),
                    "Input.insertText",
                    json!({ "text": text }),
                )
                .await
                .map(drop)
                .map_err(failure);
        }
        for kind in ["keyDown", "keyUp"] {
            let event = json!({
                "type": kind,
                "key": "Backspace",
                "code": "Backspace",
                "windowsVirtualKeyCode": 8,
            });
            connection
                .send(Some(&self.session), "Input.dispatchKeyEvent", event)
                .await
                .map_err(failure)?;
        }
        Ok(())
    }

    /// Run the agent's own script and return what it gave. Not on a page that
    /// holds something only the owner may know: a script could read it out.
    pub(super) async fn run_script(
        &self,
        connection: &Connection,
        script: &str,
    ) -> Result<String, PackageError> {
        let secret = self.ask(connection, json!({ "op": "holdsSecret" })).await?;
        if secret["holds"] != false {
            return Err(PackageError::new(
                OWNER_STEP,
                "the page holds a password or a code, so no script runs on it",
            ));
        }
        let answer = connection
            .send(
                Some(&self.session),
                "Runtime.evaluate",
                json!({ "expression": script, "returnByValue": true, "awaitPromise": true }),
            )
            .await
            .map_err(failure)?;
        if answer.get("exceptionDetails").is_some() {
            return Err(PackageError::new("script_failed", "the script failed"));
        }
        Ok(match &answer["result"]["value"] {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        })
    }

    /// The page for the model. With `selector`, only that part's text.
    pub(super) async fn read(
        &self,
        connection: &Connection,
        selector: Option<&str>,
    ) -> Result<String, PackageError> {
        let mut command = json!({
            "op": "read",
            "max": MAX_ELEMENTS,
            "maxText": MAX_TEXT_CHARS,
        });
        if let Some(selector) = selector {
            command["selector"] = json!(selector);
        }
        let answer = accepted(self.ask(connection, command).await?)?;
        let reading: Reading =
            serde_json::from_value(answer).map_err(|_| failure(CdpError::Refused))?;
        Ok(describe(&reading, &connection.notes()))
    }

    /// A small picture with the owner's fields hidden; an empty one when that
    /// can't be done.
    pub(super) async fn picture(&self, connection: &Connection) -> Result<String, PackageError> {
        let masked = self
            .ask(connection, json!({ "op": "mask" }))
            .await
            .is_ok_and(|answer| answer["ok"] == true);
        let picture = if masked {
            self.masked_picture(connection).await
        } else {
            Ok(String::new())
        };
        // Also after a failure, which may have come once some were hidden.
        let shown = self.ask(connection, json!({ "op": "unmask" })).await;
        if let Err(error) = shown
            && error.code == CONNECTION_LOST
        {
            return Err(error);
        }
        match picture {
            Err(error) if error.code != CONNECTION_LOST => Ok(String::new()),
            picture => picture,
        }
    }

    async fn masked_picture(&self, connection: &Connection) -> Result<String, PackageError> {
        let metrics = connection
            .send(Some(&self.session), "Page.getLayoutMetrics", json!({}))
            .await
            .map_err(failure)?;
        let view = &metrics["cssVisualViewport"];
        for (scale, quality) in PICTURES {
            let mut answer = connection
                .send(
                    Some(&self.session),
                    "Page.captureScreenshot",
                    json!({
                        "format": "jpeg",
                        "quality": quality,
                        "clip": {
                            "x": view["pageX"],
                            "y": view["pageY"],
                            "width": view["clientWidth"],
                            "height": view["clientHeight"],
                            "scale": scale,
                        },
                    }),
                )
                .await
                .map_err(failure)?;
            if let Value::String(picture) = answer["data"].take()
                && picture.len() <= MAX_PICTURE_BASE64_CHARS
            {
                return Ok(picture);
            }
        }
        Ok(String::new())
    }
}

/// `picture` of the page at `url`, taken now.
pub(super) fn frame(url: String, picture: String) -> PreviewFrame {
    let now = unix_time();
    PreviewFrame {
        // Whichever instance takes it, a later picture has a higher number.
        sequence: u64::try_from(now.as_millis()).unwrap_or(u64::MAX),
        url,
        mime_type: "image/jpeg".to_owned(),
        jpeg_base64: picture,
        captured_at_secs: now.as_secs(),
    }
}
