//! A socket that speaks the Chrome DevTools Protocol: commands with answers,
//! and what the browser tells by itself.

use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub(super) type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// The longest one command may take.
const COMMAND_LIMIT: Duration = Duration::from_secs(12);

/// Commands waiting to be sent. Few are ever sent at once.
const QUEUED_COMMANDS: usize = 16;

/// Requests of a page held back at once while its storage is put in place.
const QUEUED_REQUESTS: usize = 32;

/// The most lines kept about what the page did during a step.
const MAX_NOTES: usize = 5;

/// The most of a dialog's text that is passed on.
const MAX_DIALOG_CHARS: usize = 300;

/// Why a command has no answer. Chrome's own words are left out: they can
/// quote what was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CdpError {
    /// The browser refused the command.
    Refused,
    /// The socket is closed.
    Lost,
    /// No answer in time.
    TimedOut,
}

struct Command {
    method: &'static str,
    params: Value,
    page_session: Option<String>,
    answer: oneshot::Sender<Result<Value, CdpError>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Incoming {
    id: Option<u64>,
    #[serde(default)]
    result: Value,
    error: Option<Value>,
    method: Option<String>,
    #[serde(default)]
    params: Value,
    session_id: Option<String>,
}

/// A request of the page that waits to be answered here.
#[derive(Clone)]
pub(super) struct PausedRequest {
    pub(super) page_session: String,
    pub(super) request_id: String,
}

/// What the browser told by itself.
struct Seen {
    /// Frames that are loading a page.
    loading: watch::Sender<BTreeSet<String>>,
    /// The frames whose page the list of sites blocked.
    blocked: Mutex<BTreeSet<String>>,
    /// What the page did during a step, for the agent.
    notes: Mutex<Vec<String>>,
    /// Whether the agent is taking a step. A dialog is closed only then:
    /// otherwise it may be the owner's to answer.
    agent_acts: AtomicBool,
    paused: broadcast::Sender<PausedRequest>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One open socket. The task that serves it ends with it.
pub(super) struct Connection {
    commands: mpsc::Sender<Command>,
    seen: Arc<Seen>,
}

impl Connection {
    /// Serve `socket` until it closes or this is dropped.
    pub(super) fn new(socket: Socket) -> Self {
        let (commands, queue) = mpsc::channel(QUEUED_COMMANDS);
        let seen = Arc::new(Seen {
            loading: watch::Sender::new(BTreeSet::new()),
            blocked: Mutex::default(),
            notes: Mutex::default(),
            agent_acts: AtomicBool::new(false),
            paused: broadcast::Sender::new(QUEUED_REQUESTS),
        });
        tokio::spawn(serve(socket, queue, Arc::clone(&seen)));
        Self { commands, seen }
    }

    pub(super) fn is_open(&self) -> bool {
        !self.commands.is_closed()
    }

    /// Send a command to the browser, or to the page `page_session` is of.
    pub(super) async fn send(
        &self,
        page_session: Option<&str>,
        method: &'static str,
        params: Value,
    ) -> Result<Value, CdpError> {
        let (answer, answered) = oneshot::channel();
        let command = Command {
            method,
            params,
            page_session: page_session.map(str::to_owned),
            answer,
        };
        let exchange = async {
            self.commands
                .send(command)
                .await
                .map_err(|_| CdpError::Lost)?;
            answered.await.map_err(|_| CdpError::Lost)?
        };
        let result = tokio::time::timeout(COMMAND_LIMIT, exchange)
            .await
            .unwrap_or(Err(CdpError::TimedOut));
        if let Err(error) = result {
            tracing::debug!(method, ?error, "a browser command failed");
        }
        result
    }

    /// Wait until `frame` loads nothing.
    pub(super) async fn loaded(&self, frame: &str) {
        let mut loading = self.seen.loading.subscribe();
        // An error means the socket is gone, which the next command tells.
        let _ = loading.wait_for(|frames| !frames.contains(frame)).await;
    }

    pub(super) fn is_loading(&self, frame: &str) -> bool {
        self.seen.loading.borrow().contains(frame)
    }

    pub(super) fn is_blocked(&self, frame: &str) -> bool {
        locked(&self.seen.blocked).contains(frame)
    }

    /// From now until the guard is dropped the agent takes a step.
    pub(super) fn agent_acts(&self) -> AgentActs<'_> {
        locked(&self.seen.notes).clear();
        self.seen.agent_acts.store(true, Ordering::SeqCst);
        AgentActs(&self.seen)
    }

    pub(super) fn notes(&self) -> Vec<String> {
        locked(&self.seen.notes).clone()
    }

    /// The requests held back by `Fetch.enable`, from now on.
    pub(super) fn paused_requests(&self) -> broadcast::Receiver<PausedRequest> {
        self.seen.paused.subscribe()
    }
}

/// Ends the agent's step when dropped, however the step ends.
pub(super) struct AgentActs<'a>(&'a Seen);

impl Drop for AgentActs<'_> {
    fn drop(&mut self) {
        self.0.agent_acts.store(false, Ordering::SeqCst);
    }
}

async fn serve(mut socket: Socket, mut queue: mpsc::Receiver<Command>, seen: Arc<Seen>) {
    let mut waiting: HashMap<u64, oneshot::Sender<Result<Value, CdpError>>> = HashMap::new();
    let mut last_id = 0;
    loop {
        tokio::select! {
            command = queue.recv() => {
                let Some(command) = command else { break };
                // Whoever gave up waiting left their place here.
                waiting.retain(|_, answer| !answer.is_closed());
                last_id += 1;
                let mut message = json!({
                    "id": last_id,
                    "method": command.method,
                    "params": command.params,
                });
                if let Some(page_session) = command.page_session {
                    message["sessionId"] = Value::String(page_session);
                }
                waiting.insert(last_id, command.answer);
                if socket.send(Message::text(message.to_string())).await.is_err() {
                    break;
                }
            }
            message = socket.next() => {
                let Some(Ok(message)) = message else { break };
                let Message::Text(text) = message else { continue };
                let Ok(incoming) = serde_json::from_str::<Incoming>(text.as_str()) else {
                    continue;
                };
                if let Some(id) = incoming.id {
                    if let Some(answer) = waiting.remove(&id) {
                        let result = match incoming.error {
                            Some(_) => Err(CdpError::Refused),
                            None => Ok(incoming.result),
                        };
                        let _ = answer.send(result);
                    }
                    continue;
                }
                let Some(reply) = seen.note(incoming) else { continue };
                last_id += 1;
                let mut message = reply;
                message["id"] = json!(last_id);
                if socket.send(Message::text(message.to_string())).await.is_err() {
                    break;
                }
            }
        }
    }
    // The queue first: whoever learns that their answer won't come then finds
    // the connection closed.
    drop(queue);
    drop(waiting);
    let _ = socket.close(None).await;
}

impl Seen {
    /// Take in an event, and say what to answer it with, if anything.
    fn note(&self, event: Incoming) -> Option<Value> {
        let method = event.method?;
        let params = event.params;
        let text = |name: &str| params[name].as_str().unwrap_or_default().to_owned();
        match method.as_str() {
            "Page.frameStartedLoading" => {
                self.loading.send_modify(|frames| {
                    frames.insert(text("frameId"));
                });
            }
            "Page.frameStoppedLoading" | "Page.frameDetached" => {
                self.loading.send_modify(|frames| {
                    frames.remove(&text("frameId"));
                });
            }
            "Network.responseReceived" if params["type"] == "Document" => {
                let mut blocked = locked(&self.blocked);
                if is_blocked(&params["response"]) {
                    blocked.insert(text("frameId"));
                } else {
                    blocked.remove(&text("frameId"));
                }
            }
            "Browser.downloadWillBegin" => {
                self.add_note(
                    "The page offered a file to download. Downloads are refused here.".to_owned(),
                );
            }
            "Page.javascriptDialogOpening" if self.agent_acts.load(Ordering::SeqCst) => {
                // A question whether to leave the page is about the agent's own
                // step; anything else is not agreed to.
                let leaves = params["type"] == "beforeunload";
                if !leaves {
                    let said: String = text("message").chars().take(MAX_DIALOG_CHARS).collect();
                    self.add_note(format!(
                        "The page showed a dialog, which was dismissed: {}",
                        Value::String(said)
                    ));
                }
                return Some(json!({
                    "method": "Page.handleJavaScriptDialog",
                    "params": { "accept": leaves },
                    "sessionId": event.session_id?,
                }));
            }
            "Fetch.requestPaused" => {
                // Nobody listens unless storage is being put in place.
                let _ = self.paused.send(PausedRequest {
                    page_session: event.session_id?,
                    request_id: text("requestId"),
                });
            }
            _ => {}
        }
        None
    }

    fn add_note(&self, note: String) {
        let mut notes = locked(&self.notes);
        if notes.len() < MAX_NOTES {
            notes.push(note);
        }
    }
}

/// Whether Cloudflare answered in the site's place, as the site is not listed.
fn is_blocked(response: &Value) -> bool {
    let mitigated = response["headers"].as_object().is_some_and(|headers| {
        headers.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("cf-mitigated") && value.as_str() == Some("guardrails")
        })
    });
    response["status"] == 403 && mitigated
}
