use super::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

mod takeover;

const AGENT: &str = "agent-sess-1";
const RUNTIME: &str = "rt-local";
const FORM: &str = "http://127.0.0.1:8080/test-form";
const LINK: &str = "https://screen.example/live?token=bearer-secret";

fn poll_once<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

/// The fake waits only in [`BrowserHost::pause`], so everything else is ready
/// at once.
fn block_on<F: Future>(future: F) -> F::Output {
    match poll_once(std::pin::pin!(future)) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("only a wait for the owner pauses"),
    }
}

struct World {
    now: u64,
    permissions: BTreeSet<String>,
    storage: BTreeMap<String, Stored>,
    acts: Vec<BrowserActionRequest>,
    form_submissions: BTreeMap<String, String>,
    stopped: Vec<(String, String)>,
    frame_seq: u64,
    sessions: usize,
    /// What the sessions were opened with.
    opened_hosts: Vec<Vec<String>>,
    opened_logins: Vec<Vec<LoginState>>,
    page: String,
    /// Where the next step ends up instead.
    redirect: Option<String>,
    /// The next call to the runtime finds the session gone.
    closed_by_runtime: bool,
    /// The owner takes over while the next step runs.
    owner_steps_in: bool,
    /// The owner takes over while the next step waits for its turn.
    owner_is_first: bool,
    /// The page can't answer how long ago it was used.
    page_hangs: bool,
    kept_alive: usize,
    /// How long ago the owner used the page.
    owner_idle: u64,
    exported: LoginState,
}

struct FakeBrowserHost(Mutex<World>);

impl FakeBrowserHost {
    fn new() -> Self {
        Self(Mutex::new(World {
            now: 1_700_000_000,
            permissions: [
                "sessions.read",
                "computer.control",
                "process.launch",
                "network.connect",
                "files.write",
            ]
            .map(str::to_owned)
            .into(),
            storage: BTreeMap::new(),
            acts: Vec::new(),
            form_submissions: BTreeMap::new(),
            stopped: Vec::new(),
            frame_seq: 0,
            sessions: 0,
            opened_hosts: Vec::new(),
            opened_logins: Vec::new(),
            page: "about:blank".to_owned(),
            redirect: None,
            closed_by_runtime: false,
            owner_steps_in: false,
            owner_is_first: false,
            page_hangs: false,
            kept_alive: 0,
            owner_idle: 0,
            exported: LoginState::default(),
        }))
    }

    fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap()
    }

    fn frame(&self) -> PreviewFrame {
        let mut world = self.world();
        world.frame_seq += 1;
        PreviewFrame {
            sequence: world.frame_seq,
            url: world.page.clone(),
            mime_type: "image/jpeg".to_owned(),
            jpeg_base64: "/9j/4AAQSkZJRgABAQ==".to_owned(),
            captured_at_secs: world.now,
        }
    }

    fn record(&self, id: &str) -> BrowserSessionRecord {
        serde_json::from_value(
            self.world().storage[&format!("sessions/{id}")]
                .value
                .clone(),
        )
        .unwrap()
    }
}

impl BrowserHost for FakeBrowserHost {
    fn now_secs(&self) -> u64 {
        self.world().now
    }
    /// Time passes, and whoever polls may do something meanwhile.
    async fn pause(&self, time: Duration) {
        self.world().now += time.as_secs();
        let mut paused = false;
        poll_fn(|_| {
            if std::mem::replace(&mut paused, true) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }
}

impl BrowserStorage for FakeBrowserHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.world().permissions.contains(capability)
    }
    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self.world().storage.get(key).cloned())
    }
    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<(), PackageError> {
        let mut world = self.world();
        let current = world.storage.get(key).map_or(0, |stored| stored.revision);
        if if_revision.is_some_and(|expected| expected != current) {
            return Err(PackageError::new(REVISION_CONFLICT, "changed"));
        }
        let revision = current + 1;
        world
            .storage
            .insert(key.to_owned(), Stored { value, revision });
        Ok(())
    }
    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.world().storage.remove(key);
        Ok(())
    }
    async fn storage_list(&self, prefix: &str) -> Result<Vec<String>, PackageError> {
        Ok(self
            .world()
            .storage
            .keys()
            .filter(|key| key.starts_with(prefix))
            .cloned()
            .collect())
    }
}

impl BrowserRuntime for FakeBrowserHost {
    async fn open_session(&self, request: OpenSession<'_>) -> Result<OpenedSession, PackageError> {
        let id = {
            let mut world = self.world();
            world.sessions += 1;
            world.opened_hosts.push(request.allowed_hosts.to_vec());
            world.opened_logins.push(request.logins.to_vec());
            world.closed_by_runtime = false;
            let landed = world.redirect.take();
            world.page = landed.unwrap_or_else(|| request.url.unwrap_or("about:blank").to_owned());
            format!("bsess-{}", world.sessions)
        };
        Ok(OpenedSession {
            capture_dir: format!("/tmp/rox-browser-captures/{id}"),
            id,
            output_text: "the first page's text".to_owned(),
            frame: self.frame(),
        })
    }
    async fn act(
        &self,
        id: &str,
        request: &BrowserActionRequest,
        may_act: impl Future<Output = Result<(), PackageError>> + Send,
    ) -> Result<BrowserActionOutcome, PackageError> {
        if std::mem::take(&mut self.world().owner_is_first) {
            AgentBrowser::take_over(self, id).await?;
        }
        may_act.await?;
        {
            let mut world = self.world();
            if world.closed_by_runtime {
                return Err(PackageError::new(SESSION_CLOSED, "idle"));
            }
            world.acts.push(request.clone());
            if request.action == BrowserAction::Fill
                && let (Some(selector), Some(value)) = (&request.selector, &request.value)
            {
                world
                    .form_submissions
                    .insert(selector.clone(), value.clone());
            }
            if let Some(url) = &request.url {
                world.page = url.clone();
            }
            if let Some(landed) = world.redirect.take() {
                world.page = landed;
            }
        }
        if std::mem::take(&mut self.world().owner_steps_in) {
            AgentBrowser::take_over(self, id).await?;
        }
        let frame = self.frame();
        Ok(BrowserActionOutcome {
            url: frame.url.clone(),
            output_text: "the page's text".to_owned(),
            frame,
        })
    }
    async fn current_url(&self, _: &str) -> Result<String, PackageError> {
        let world = self.world();
        if world.closed_by_runtime {
            return Err(PackageError::new(SESSION_CLOSED, "idle"));
        }
        Ok(world.page.clone())
    }
    async fn tab_mark(&self, id: &str) -> Result<String, PackageError> {
        if self.world().page_hangs {
            return Err(PackageError::new("page_timeout", "slow"));
        }
        Ok(format!("tab-of-{id}"))
    }
    async fn capture_preview(&self, _: &str) -> Result<PreviewFrame, PackageError> {
        Ok(self.frame())
    }
    async fn owner_idle_secs(&self, _: &str) -> Result<u64, PackageError> {
        let world = self.world();
        if world.page_hangs {
            return Err(PackageError::new("page_timeout", "slow"));
        }
        Ok(world.owner_idle)
    }
    async fn live_screen(&self, _: &str, _: ScreenMode) -> Result<LiveScreenLink, PackageError> {
        Ok(LiveScreenLink::new(LINK.to_owned()))
    }
    async fn export_login(&self, _: &str, _: &str) -> Result<LoginState, PackageError> {
        Ok(self.world().exported.clone())
    }
    async fn keep_alive(&self, _: &str) -> Result<(), PackageError> {
        let mut world = self.world();
        if world.closed_by_runtime {
            return Err(PackageError::new(SESSION_CLOSED, "idle"));
        }
        world.kept_alive += 1;
        Ok(())
    }
    async fn close_session(&self, id: &str, capture_dir: &str) -> Result<(), PackageError> {
        self.world()
            .stopped
            .push((id.to_owned(), capture_dir.to_owned()));
        Ok(())
    }
}

/// The rules of a personal bot: `example.com` and a bank are on its list, and
/// `rox.example` never is.
#[derive(Default)]
struct BotRules(Mutex<Rules>);

#[derive(Default)]
struct Rules {
    revision: i64,
    owner_watches: bool,
    services: Vec<String>,
    calls: Vec<String>,
    /// The requests to take over: what for, and whether it was a reminder.
    asks: Vec<(String, bool)>,
    logins: BTreeMap<String, Vec<u8>>,
}

impl BotRules {
    fn rules(&self) -> MutexGuard<'_, Rules> {
        self.0.lock().unwrap()
    }

    fn listed(&self, visit: Visit<'_>) -> Result<&'static str, PackageError> {
        if visit.host == "rox.example" {
            return Err(PackageError::new(ROX_HOST, "Rox"));
        }
        if visit.revision != self.rules().revision {
            return Err(PackageError::new(ACCESS_CHANGED, "changed"));
        }
        ["example.com", "bank.example"]
            .into_iter()
            .find(|site| visit.host.ends_with(site))
            .ok_or_else(|| PackageError::new("host_not_allowed", "not listed"))
    }
}

impl BrowserAccess for BotRules {
    async fn for_new_session(&self) -> Result<SessionAccess, PackageError> {
        let rules = self.rules();
        Ok(SessionAccess {
            allowed_hosts: ["example.com", "*.example.com", "bank.example"]
                .map(str::to_owned)
                .into(),
            revision: rules.revision,
            logins: rules
                .logins
                .values()
                .map(|bytes| LoginState::from_secret_bytes(bytes))
                .collect::<Result<_, _>>()?,
        })
    }
    async fn connected_services(&self) -> Result<Vec<String>, PackageError> {
        Ok(self.rules().services.clone())
    }
    async fn check(&self, visit: Visit<'_>) -> Result<(), PackageError> {
        let site = self.listed(visit)?;
        if site == "bank.example" && !self.rules().owner_watches {
            return Err(PackageError::new(OWNER_AWAY, "the owner is away"));
        }
        Ok(())
    }
    async fn login_site(&self, visit: Visit<'_>) -> Result<Option<String>, PackageError> {
        self.listed(visit).map(|site| Some(site.to_owned()))
    }
    async fn save_login(&self, visit: Visit<'_>, login: &LoginState) -> Result<(), PackageError> {
        let site = self.listed(visit)?;
        self.rules()
            .logins
            .insert(site.to_owned(), login.to_secret_bytes()?);
        Ok(())
    }
    async fn call_owner(&self, visit: Visit<'_>) -> Result<(), PackageError> {
        self.rules().calls.push(visit.host.to_owned());
        Ok(())
    }
    async fn ask_owner(&self, _: Visit<'_>, ask: OwnerAsk<'_>) -> Result<(), PackageError> {
        self.rules()
            .asks
            .push((ask.reason.to_owned(), ask.reminder));
        Ok(())
    }
    fn allows_scripts(&self) -> bool {
        false
    }
}

fn local() -> ListedHosts {
    ListedHosts(vec!["127.0.0.1".to_owned(), "localhost".to_owned()])
}

fn request(action: BrowserAction) -> BrowserActionRequest {
    BrowserActionRequest {
        action,
        ..BrowserActionRequest::default()
    }
}

fn click() -> BrowserActionRequest {
    BrowserActionRequest {
        selector: Some("#submit".to_owned()),
        ..request(BrowserAction::Click)
    }
}

fn navigate(url: &str) -> BrowserActionRequest {
    BrowserActionRequest {
        url: Some(url.to_owned()),
        ..request(BrowserAction::Navigate)
    }
}

fn open<A: BrowserAccess>(
    host: &FakeBrowserHost,
    access: &A,
    url: &str,
) -> Result<BrowserSessionRecord, PackageError> {
    block_on(AgentBrowser::open(host, access, AGENT, RUNTIME, url)).map(|opened| opened.session)
}

fn run<A: BrowserAccess>(
    host: &FakeBrowserHost,
    access: &A,
    id: &str,
    request: &BrowserActionRequest,
) -> Result<BrowserActionOutcome, PackageError> {
    block_on(AgentBrowser::run(host, access, AGENT, id, request))
}

fn code<T: std::fmt::Debug>(result: Result<T, PackageError>) -> &'static str {
    result.unwrap_err().code
}

fn cookie(domain: &str, value: &str) -> LoginCookie {
    LoginCookie {
        name: "sid".to_owned(),
        value: value.to_owned(),
        domain: domain.to_owned(),
        path: "/".to_owned(),
        expires_at_secs: Some(1_800_000_000),
        http_only: true,
        secure: true,
        same_site: None,
    }
}

#[test]
fn acceptance_open_fill_form_and_preview_frame() {
    let host = FakeBrowserHost::new();
    let opened = open(&host, &local(), FORM).expect("open session");
    assert_eq!(opened.state, SessionState::Ready);
    assert_eq!(opened.control, ControlState::Agent);

    let outcome = run(
        &host,
        &local(),
        &opened.id,
        &BrowserActionRequest {
            selector: Some("#email".to_owned()),
            value: Some("qa@rox.test".to_owned()),
            ..request(BrowserAction::Fill)
        },
    )
    .expect("fill form");
    assert_eq!(
        host.world()
            .form_submissions
            .get("#email")
            .map(String::as_str),
        Some("qa@rox.test")
    );
    assert!(outcome.frame.sequence >= 2);
    assert_eq!(outcome.frame.url, FORM);

    let frame =
        block_on(AgentBrowser::preview(&host, &local(), AGENT, &opened.id)).expect("preview");
    assert!(frame.sequence >= 3);
}

#[test]
fn negative_revoked_control_refuses_next_action_with_zero_cdp_commands() {
    let host = FakeBrowserHost::new();
    let opened = open(&host, &local(), FORM).expect("open");

    block_on(AgentBrowser::revoke_control(&host, &opened.id)).expect("revoke");
    let refused = run(&host, &local(), &opened.id, &click());
    assert_eq!(code(refused), "control_revoked");
    assert!(host.world().acts.is_empty(), "0 CDP commands after revoke");

    // Disallowed host rejected before spawn
    let bad_host = open(&host, &local(), "https://evil.example.net/steal");
    assert_eq!(code(bad_host), "host_not_allowed");
    assert_eq!(host.world().sessions, 1);
}

#[test]
fn cleanup_disable_and_delete_data_and_previous_compat() {
    let host = FakeBrowserHost::new();
    let opened = open(&host, &local(), FORM).expect("open");
    host.world().now += 42;

    // Previous version 0.1.0 can read preview from the same storage schema
    let prev_out = block_on(previous::dispatch_tool(
        &host,
        &local(),
        "browser-preview",
        AGENT,
        &json!({ "browserSessionId": opened.id }),
    ))
    .expect("0.1.0 rollback compat");
    assert!(prev_out["sequence"].as_u64().unwrap_or(0) >= 1);

    // Disable stops process group and cleans captures, keeps closed metadata
    assert_eq!(block_on(AgentBrowser::on_disable(&host)), Ok(1));
    assert_eq!(host.world().stopped.len(), 1);
    // Repeated close is idempotent and does not call stop twice
    let second = block_on(AgentBrowser::close(&host, None, &opened.id)).expect("idempotent close");
    assert_eq!(second.state, SessionState::Closed);
    assert_eq!(second.billed_secs, Some(42));
    assert_eq!(host.world().stopped.len(), 1);

    // delete-data purges all stored records
    assert_eq!(block_on(AgentBrowser::delete_data(&host)), Ok(1));
    assert!(host.world().storage.is_empty());

    // Diagnose reports missing permission
    host.world().permissions.remove("computer.control");
    let issues = block_on(AgentBrowser::diagnose(&host, &local())).expect("diagnose");
    assert!(issues.iter().any(|i| i.code == "missing_computer_control"));
}

/// Records written before sessions knew their access still open.
#[test]
fn a_record_of_the_release_before_is_readable() {
    let host = FakeBrowserHost::new();
    let opened = open(&host, &local(), FORM).unwrap();
    let key = format!("sessions/{}", opened.id);
    for field in [
        "accessRevision",
        "waitingForOwner",
        "billedSecs",
        "chargedSecs",
        "takeover",
    ] {
        let mut world = host.world();
        let record = world.storage.get_mut(&key).unwrap();
        record.value.as_object_mut().unwrap().remove(field).unwrap();
    }
    run(&host, &local(), &opened.id, &click()).unwrap();
}

/// A newer release may have written the record, and reads it again later.
#[test]
fn what_a_newer_release_stored_is_kept() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    let key = format!("sessions/{id}");
    {
        let mut world = host.world();
        let value = &mut world.storage.get_mut(&key).unwrap().value;
        value["recording"] = json!({"on": true});
        value["takeover"]["device"] = json!("phone");
    }

    block_on(AgentBrowser::hand_back(&host, &bot, &id, HandBackAs::Done)).unwrap();
    run(&host, &bot, &id, &click()).unwrap();
    block_on(AgentBrowser::close(&host, None, &id)).unwrap();
    let stored = host.world().storage[&key].value.clone();
    assert_eq!(stored["recording"], json!({"on": true}));
    assert_eq!(stored["takeover"]["device"], json!("phone"));
    assert_eq!(stored["state"], json!("closed"));
}

#[test]
fn an_address_browsers_could_read_differently_is_refused() {
    for (url, host) in [
        ("https://Example.COM./path?q=a@b", "example.com"),
        ("http://127.0.0.1:8080/x", "127.0.0.1"),
        ("https://[::1]:3000/", "::1"),
    ] {
        assert_eq!(page_host(url).as_deref(), Ok(host), "{url}");
    }
    for url in [
        "https://evil.net\\.example.com/",
        "https://example.com\\@evil.net/",
        "https://user:pass@example.com/",
        "https://exam\tple.com/",
        "https://%65xample.com/",
        "https://ｒox.example/",
        "https:///example.com",
        "https://example.com:80a/",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "about:blank",
        "",
    ] {
        assert_eq!(code(page_host(url)), "host_not_allowed", "{url}");
    }
}

/// The extension's setting is what [`ListedHosts`] is made of; a bot's rules
/// never see it.
#[test]
fn a_bots_browser_goes_by_the_bots_own_list() {
    let host = FakeBrowserHost::new();
    let setting = ListedHosts(vec!["other.example".to_owned()]);
    open(&host, &setting, "https://other.example/").unwrap();

    let bot = BotRules::default();
    let refused = open(&host, &bot, "https://other.example/");
    assert_eq!(code(refused), "host_not_allowed");
    open(&host, &bot, "https://shop.example.com/").unwrap();
    assert_eq!(
        host.world().opened_hosts.last().unwrap(),
        &["example.com", "*.example.com", "bank.example"]
    );
}

#[test]
fn a_page_off_the_list_is_refused_and_a_redirect_to_one_shows_nothing() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;

    let direct = run(&host, &bot, &id, &navigate("https://evil.net/"));
    assert_eq!(code(direct), "host_not_allowed");
    assert!(host.world().acts.is_empty());

    host.world().redirect = Some("https://evil.net/".to_owned());
    assert_eq!(code(run(&host, &bot, &id, &click())), "host_not_allowed");
    // The page stays off the list, so nothing but leaving it is possible.
    assert_eq!(
        code(run(&host, &bot, &id, &request(BrowserAction::Read))),
        "host_not_allowed"
    );
    run(&host, &bot, &id, &navigate("https://example.com/")).unwrap();

    host.world().redirect = Some("https://evil.net/".to_owned());
    assert_eq!(
        code(open(&host, &bot, "https://example.com/")),
        "host_not_allowed"
    );
    assert_eq!(host.record("bsess-2").state, SessionState::Closed);
}

#[test]
fn a_browser_that_reaches_rox_is_closed() {
    let bot = BotRules::default();

    let host = FakeBrowserHost::new();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().redirect = Some("https://rox.example/app".to_owned());
    assert_eq!(code(run(&host, &bot, &id, &click())), ROX_HOST);
    assert_eq!(host.record(&id).state, SessionState::Closed);

    // The same when the owner signed in to Rox and hands that page back.
    let host = FakeBrowserHost::new();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().page = "https://rox.example/app".to_owned();
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    let handed_back = block_on(AgentBrowser::hand_back(&host, &bot, &id, HandBackAs::Done));
    assert_eq!(code(handed_back), ROX_HOST);
    assert_eq!(host.record(&id).state, SessionState::Closed);
    assert!(bot.rules().logins.is_empty());
}

#[test]
fn a_step_does_not_take_the_browser_back_from_the_owner() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().owner_steps_in = true;
    let before = host.record(&id).last_frame;
    assert_eq!(code(run(&host, &bot, &id, &click())), "control_revoked");
    let record = host.record(&id);
    assert_eq!(record.control, ControlState::User);
    // The picture of what is theirs now is not stored either.
    assert_eq!(record.last_frame, before);
}

/// The step had been let through when it began to wait for its turn.
#[test]
fn a_step_that_waited_while_the_owner_took_over_is_not_taken() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().owner_is_first = true;
    assert_eq!(code(run(&host, &bot, &id, &click())), "control_revoked");
    assert!(host.world().acts.is_empty());
}

/// A step says where and on what it is taken, which is what its owner approved.
#[test]
fn a_step_by_ref_is_taken_only_on_the_host_it_names() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://shop.example.com/").unwrap().id;
    let step = |on: Option<&str>| BrowserActionRequest {
        element_ref: Some("a1-1".to_owned()),
        host: on.map(str::to_owned),
        role: Some("button".to_owned()),
        name: Some("Next".to_owned()),
        ..request(BrowserAction::Click)
    };
    assert_eq!(code(run(&host, &bot, &id, &step(None))), "invalid_input");
    let elsewhere = step(Some("example.com"));
    assert_eq!(code(run(&host, &bot, &id, &elsewhere)), PAGE_MOVED);
    assert!(host.world().acts.is_empty());
    let there = step(Some("shop.example.com"));
    run(&host, &bot, &id, &there).unwrap();
    assert_eq!(host.world().acts, [there]);
}

#[test]
fn a_live_screen_link_is_shown_to_nobody_but_its_caller() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;

    let early = block_on(AgentBrowser::live_screen(&host, &id, ScreenMode::Control));
    assert_eq!(code(early), "control_not_taken");
    let link = block_on(AgentBrowser::live_screen(&host, &id, ScreenMode::View)).unwrap();
    assert_eq!(format!("{link:?}"), "LiveScreenLink(..)");
    assert_eq!(link.into_secret_url(), LINK);
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    block_on(AgentBrowser::live_screen(&host, &id, ScreenMode::Control)).unwrap();

    let stored = host.world().storage[&format!("sessions/{id}")]
        .value
        .to_string();
    assert!(!stored.contains("bearer-secret"));
}

#[test]
fn a_protected_site_waits_for_the_owner_to_watch() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let opened = open(&host, &bot, "https://bank.example/").unwrap();
    assert!(opened.waiting_for_owner);
    assert_eq!(opened.current_url, "about:blank");

    let go = navigate("https://bank.example/");
    assert_eq!(code(run(&host, &bot, &opened.id, &go)), OWNER_AWAY);
    assert!(host.world().acts.is_empty());
    assert_eq!(bot.rules().calls, ["bank.example"], "called once");

    bot.rules().owner_watches = true;
    run(&host, &bot, &opened.id, &go).unwrap();

    // They stop watching: the next step is not taken, and they are called again.
    bot.rules().owner_watches = false;
    assert_eq!(code(run(&host, &bot, &opened.id, &click())), OWNER_AWAY);
    assert_eq!(host.world().acts.len(), 1);
    assert_eq!(bot.rules().calls.len(), 2);

    // A listed site that leads to a protected one shows nothing of it either.
    let other = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().redirect = Some("https://bank.example/pay".to_owned());
    assert_eq!(code(run(&host, &bot, &other, &click())), OWNER_AWAY);
}

#[test]
fn a_change_of_access_closes_the_browser_before_the_next_step() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    bot.rules().revision += 1;
    assert_eq!(code(run(&host, &bot, &id, &click())), ACCESS_CHANGED);
    assert!(host.world().acts.is_empty());
    assert_eq!(host.record(&id).state, SessionState::Closed);
}

#[test]
fn after_an_idle_close_the_next_task_opens_a_new_browser() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let first = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().closed_by_runtime = true;
    assert_eq!(
        code(run(&host, &bot, &first, &click())),
        "session_stopped_or_expired"
    );
    assert_eq!(host.record(&first).state, SessionState::Closed);

    let second = open(&host, &bot, "https://example.com/").unwrap().id;
    assert_ne!(first, second);
    host.world().now += IDLE_LIMIT_SECS - 1;
    block_on(AgentBrowser::keep_alive(&host, &second)).unwrap();
    assert_eq!(host.world().kept_alive, 1);
    host.world().now += IDLE_LIMIT_SECS - 1;
    run(&host, &bot, &second, &click()).unwrap();
    host.world().now += IDLE_LIMIT_SECS;
    assert_eq!(block_on(AgentBrowser::reconcile(&host)), Ok(1));
}

#[test]
fn a_connected_service_is_used_instead_of_its_website() {
    let services =
        |names: &[&str]| -> Vec<String> { names.iter().map(|name| (*name).to_owned()).collect() };
    let connected = services(&["Gmail me@example.com", "Google Drive", "Linear", "Hub Spot"]);
    for (host, service) in [
        ("mail.google.com", Some("Gmail me@example.com")),
        ("drive.google.com", Some("Google Drive")),
        ("linear.app", Some("Linear")),
        ("app.hubspot.com", Some("Hub Spot")),
        ("calendar.google.com", None),
        ("notion.so", None),
        ("nonlinear.app", None),
    ] {
        assert_eq!(connected_service_for(host, &connected), service, "{host}");
    }

    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    bot.rules().services = services(&["Shop"]);
    let refused = open(&host, &bot, "https://shop.example.com/");
    assert_eq!(code(refused), "service_connected");
    assert_eq!(host.world().sessions, 0);
}

#[test]
fn browser_time_is_charged_once_and_not_past_the_idle_close() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    let charge = || {
        let usage = block_on(AgentBrowser::usage_to_charge(&host)).unwrap();
        for part in &usage {
            block_on(AgentBrowser::mark_charged(&host, part)).unwrap();
        }
        usage
            .iter()
            .map(|part| (part.from_secs, part.to_secs, part.closed))
            .collect::<Vec<_>>()
    };

    host.world().now += 100;
    assert_eq!(charge(), [(0, 100, false)]);
    assert!(charge().is_empty());

    // Nobody used it or closed it: the runtime did, once it was idle.
    host.world().now += 5 * IDLE_LIMIT_SECS;
    block_on(AgentBrowser::supervise(&host, &bot)).unwrap();
    assert_eq!(host.record(&id).billed_secs, Some(IDLE_LIMIT_SECS));
    assert_eq!(charge(), [(100, IDLE_LIMIT_SECS, true)]);
    assert!(charge().is_empty());
}

/// The permission check goes by the tool's name.
#[test]
fn the_reading_tool_changes_nothing_on_a_site() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    let call = |tool: &str, action: &str| {
        block_on(AgentBrowser::dispatch_tool(
            &host,
            &bot,
            tool,
            AGENT,
            &json!({"browserSessionId": id, "action": action}),
        ))
    };
    call("browser-read", "read").unwrap();
    for action in ["fill", "click", "submit", "upload", "script"] {
        assert_eq!(code(call("browser-read", action)), "invalid_input");
    }
    assert_eq!(host.world().acts.len(), 1);
    call("browser-run", "click").unwrap();
    assert_eq!(code(call("browser-run", "script")), "action_not_allowed");
}
