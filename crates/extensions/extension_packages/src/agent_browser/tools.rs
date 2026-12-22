//! The browser as tools of a model.

use super::access::BrowserAccess;
use super::impls::{AgentBrowser, MAX_SCRIPT_CHARS, OPEN_TOOL_DESCRIPTION};
use super::port::{
    BrowserActionOutcome, BrowserActionRequest, BrowserHost, PackageError, PreviewFrame,
};
use super::record::BrowserSessionRecord;
use super::takeover::MAX_INSTRUCTIONS_CHARS;
use serde_json::{Value, json};

/// A tool as a model is told about it.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserTool {
    /// The name [`AgentBrowser::dispatch_tool`] knows it by.
    pub id: &'static str,
    pub description: &'static str,
    /// The JSON schema of its input.
    pub input_schema: Value,
    /// Whether it can change something, rather than only read.
    pub changes_site: bool,
    /// Whether it answers only once the owner has: far later than a tool
    /// usually may take.
    pub waits_for_owner: bool,
}

const READ_DESCRIPTION: &str = "Go to an address, or read the page, in a browser session you \
opened. The answer lists what can be used on the page, each with a ref for browser-run. Changes \
nothing on the site.";

const RUN_DESCRIPTION: &str = "Take one step on the page of a browser session you opened: fill, \
click or submit. Name the element by its ref, and copy its role, its name and the page's host \
exactly as your newest reading gives them: your owner approves the step by these, and it is refused \
when the page says otherwise. Submit a form with its own button. Every step returns a new reading. \
Passwords, one-time codes and payments are the \
owner's alone: such a step is refused with owner_step, and you ask the owner to take over with \
browser-request-takeover. Refused while the owner has the browser.";

const PREVIEW_DESCRIPTION: &str =
    "A picture of the page of a browser session you opened, as a base64 JPEG.";

const TAKEOVER_DESCRIPTION: &str = "Ask the owner to take over the browser: to sign in, to enter a \
code, to pay or to prove they are not a robot. Say in instructions what they should do, in their \
language. They have 30 minutes to come, and you do nothing in the browser meanwhile. Returns where \
the page is afterwards, never what they typed; read the page again then. If they do not finish, \
stop and tell them what you need.";

const CLOSE_DESCRIPTION: &str = "Close a browser session you opened. Safe to repeat.";

/// The tools, for a host that lists them itself.
#[must_use]
pub fn tools() -> Vec<BrowserTool> {
    let session = json!({ "type": "string", "minLength": 1, "maxLength": 64 });
    let element = json!({ "type": "string", "maxLength": 512 });
    let address = json!({ "type": "string", "minLength": 1, "maxLength": 2048 });
    let input = |properties: Value, required: Value| {
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })
    };
    vec![
        BrowserTool {
            id: "browser-open",
            description: OPEN_TOOL_DESCRIPTION,
            input_schema: input(json!({ "url": address }), json!(["url"])),
            changes_site: true,
            waits_for_owner: false,
        },
        BrowserTool {
            id: "browser-read",
            description: READ_DESCRIPTION,
            input_schema: input(
                json!({
                    "browserSessionId": session,
                    "action": { "enum": ["navigate", "read"] },
                    "url": address,
                }),
                json!(["browserSessionId", "action"]),
            ),
            changes_site: false,
            waits_for_owner: false,
        },
        BrowserTool {
            id: "browser-run",
            description: RUN_DESCRIPTION,
            input_schema: input(
                json!({
                    "browserSessionId": session,
                    "action": { "enum": ["fill", "click", "submit"] },
                    "ref": element,
                    "host": { "type": "string", "minLength": 1, "maxLength": 253 },
                    "role": { "type": "string", "minLength": 1, "maxLength": 20 },
                    "name": { "type": "string", "maxLength": 512 },
                    "value": { "type": "string", "maxLength": MAX_SCRIPT_CHARS },
                }),
                json!(["browserSessionId", "action", "ref", "host", "role", "name"]),
            ),
            changes_site: true,
            waits_for_owner: false,
        },
        BrowserTool {
            id: "browser-preview",
            description: PREVIEW_DESCRIPTION,
            input_schema: input(
                json!({ "browserSessionId": session }),
                json!(["browserSessionId"]),
            ),
            changes_site: false,
            waits_for_owner: false,
        },
        BrowserTool {
            id: "browser-request-takeover",
            description: TAKEOVER_DESCRIPTION,
            input_schema: input(
                json!({
                    "browserSessionId": session,
                    "instructions": {
                        "type": "string",
                        "minLength": 1,
                        "maxLength": MAX_INSTRUCTIONS_CHARS,
                    },
                }),
                json!(["browserSessionId", "instructions"]),
            ),
            changes_site: true,
            waits_for_owner: true,
        },
        BrowserTool {
            id: "browser-close",
            description: CLOSE_DESCRIPTION,
            input_schema: input(
                json!({ "browserSessionId": session }),
                json!(["browserSessionId"]),
            ),
            changes_site: true,
            waits_for_owner: false,
        },
    ]
}

/// A frame without its picture: as text it costs a model thousands of tokens
/// and tells it nothing. `browser-preview` returns pictures.
fn without_picture(frame: PreviewFrame) -> PreviewFrame {
    PreviewFrame {
        jpeg_base64: String::new(),
        ..frame
    }
}

fn session_answer(session: BrowserSessionRecord) -> BrowserSessionRecord {
    BrowserSessionRecord {
        last_frame: session.last_frame.map(without_picture),
        ..session
    }
}

impl AgentBrowser {
    /// Carry out a tool call; the ids are those of [`tools`] and of the
    /// manifest's `agentTool` contributions. The host's permission check goes
    /// by the tool's name, so `browser-read` takes no step that could change a
    /// site.
    pub async fn dispatch_tool<H: BrowserHost, A: BrowserAccess>(
        host: &H,
        access: &A,
        tool_id: &str,
        caller_session_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let text = |name: &str| input.get(name).and_then(Value::as_str);
        let required = |name: &str| {
            text(name)
                .ok_or_else(|| PackageError::new("invalid_input", format!("{name} is required")))
        };
        match tool_id {
            "browser-open" => {
                let runtime_id = text("runtimeId").unwrap_or("default-runtime");
                let url = required("url")?;
                let opened = Self::open(host, access, caller_session_id, runtime_id, url).await?;
                let mut answer = json!(session_answer(opened.session));
                if let Some(fields) = answer.as_object_mut() {
                    fields.insert("outputText".to_owned(), Value::String(opened.output_text));
                }
                Ok(answer)
            }
            "browser-read" | "browser-run" => {
                let id = required("browserSessionId")?;
                let action: super::port::BrowserAction =
                    serde_json::from_value(json!(required("action")?))
                        .map_err(|_| PackageError::new("invalid_input", "unknown action"))?;
                let request = BrowserActionRequest {
                    action,
                    element_ref: text("ref").map(str::to_owned),
                    host: text("host").map(str::to_owned),
                    role: text("role").map(str::to_owned),
                    name: text("name").map(str::to_owned),
                    selector: text("selector").map(str::to_owned),
                    value: text("value").map(str::to_owned),
                    url: text("url").map(str::to_owned),
                };
                if tool_id == "browser-read" && action.changes_site() {
                    return Err(PackageError::new(
                        "invalid_input",
                        "browser-read only navigates and reads; use browser-run",
                    ));
                }
                let outcome = Self::run(host, access, caller_session_id, id, &request).await?;
                Ok(json!(BrowserActionOutcome {
                    frame: without_picture(outcome.frame),
                    ..outcome
                }))
            }
            "browser-preview" => {
                let id = required("browserSessionId")?;
                Ok(json!(
                    Self::preview(host, access, caller_session_id, id).await?
                ))
            }
            "browser-request-takeover" => {
                let id = required("browserSessionId")?;
                let instructions = required("instructions")?;
                let handed_back =
                    Self::request_takeover(host, access, caller_session_id, id, instructions)
                        .await?;
                Ok(json!(handed_back))
            }
            "browser-close" => {
                let id = required("browserSessionId")?;
                let closed = Self::close(host, Some(caller_session_id), id).await?;
                Ok(json!(session_answer(closed)))
            }
            _ => Err(PackageError::new("not_found", "unknown tool")),
        }
    }
}
