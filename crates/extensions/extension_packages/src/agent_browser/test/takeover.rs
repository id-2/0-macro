use super::*;

fn view(host: &FakeBrowserHost) -> Value {
    json!(block_on(AgentBrowser::current_session(host)).unwrap())
}

fn hand_back(
    host: &FakeBrowserHost,
    bot: &BotRules,
    id: &str,
    given: HandBackAs,
) -> Result<HandBack, PackageError> {
    block_on(AgentBrowser::hand_back(host, bot, id, given))
}

fn ask(host: &FakeBrowserHost, bot: &BotRules, id: &str) -> Result<Takeover, PackageError> {
    block_on(AgentBrowser::ask_takeover(host, bot, AGENT, id, "Sign in"))
}

fn result(host: &FakeBrowserHost, id: &str) -> Result<Option<HandBack>, PackageError> {
    block_on(AgentBrowser::takeover_result(host, AGENT, id))
}

/// Let the whole wait pass without the owner doing anything.
fn wait_out<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    for _ in 0..10_000 {
        if let Poll::Ready(output) = poll_once(future.as_mut()) {
            return output;
        }
    }
    panic!("the wait never ended");
}

#[test]
fn the_owner_signs_in_and_the_next_browser_is_signed_in_too() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/login").unwrap().id;
    host.world().exported = LoginState {
        cookies: vec![
            cookie(".example.com", "ours"),
            cookie("evil.net", "somebody-elses"),
        ],
        storage: vec![
            OriginStorage {
                origin: "https://app.example.com".to_owned(),
                items: [("jwt".to_owned(), "stored".to_owned())].into(),
            },
            OriginStorage {
                origin: "https://evil.net".to_owned(),
                items: BTreeMap::new(),
            },
        ],
    };

    let input = json!({"browserSessionId": id, "instructions": "Sign in to the shop"});
    let call = AgentBrowser::dispatch_tool(&host, &bot, "browser-request-takeover", AGENT, &input);
    let mut call = std::pin::pin!(call);
    assert!(poll_once(call.as_mut()).is_pending());
    assert_eq!(
        bot.rules().asks,
        [("Sign in to the shop".to_owned(), false)]
    );
    assert_eq!(view(&host)["state"], "waiting");
    assert_eq!(view(&host)["request"]["reason"], "Sign in to the shop");
    assert_eq!(view(&host)["request"]["status"], "waiting");

    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    assert_eq!(view(&host)["state"], "taken");
    assert_eq!(code(run(&host, &bot, &id, &click())), "control_revoked");
    let picture = block_on(AgentBrowser::preview(&host, &bot, AGENT, &id));
    assert_eq!(code(picture), "control_revoked");
    assert!(host.world().acts.is_empty());
    assert!(poll_once(call.as_mut()).is_pending());

    host.world().page = "https://app.example.com/home?code=one-time#token".to_owned();
    hand_back(&host, &bot, &id, HandBackAs::Done).unwrap();
    // The agent learns where it is, and nothing the owner typed or was given.
    let Poll::Ready(answer) = poll_once(call.as_mut()) else {
        panic!("the owner is done");
    };
    assert_eq!(
        answer,
        Ok(json!({"url": "https://app.example.com/home", "loginSaved": true}))
    );
    assert_eq!(view(&host)["state"], "working");
    assert_eq!(view(&host)["url"], "https://app.example.com/home");
    run(&host, &bot, &id, &click()).unwrap();

    block_on(AgentBrowser::close(&host, Some(AGENT), &id)).unwrap();
    open(&host, &bot, "https://example.com/").unwrap();
    let world = host.world();
    let [login] = world.opened_logins.last().unwrap().as_slice() else {
        panic!("expected one login");
    };
    assert_eq!(login.cookies.len(), 1);
    assert!(login.cookies[0].http_only);
    assert_eq!(login.cookies[0].value, "ours");
    assert_eq!(login.storage.len(), 1);

    let printed = format!("{login:?}");
    assert!(!printed.contains("ours") && !printed.contains("stored"));
    let stored = world
        .storage
        .values()
        .map(|stored| stored.value.to_string())
        .collect::<String>();
    for secret in ["ours", "one-time", "#token"] {
        assert!(!stored.contains(secret), "{secret}");
    }
}

#[test]
fn an_owner_who_does_not_come_is_reminded_once_and_the_browser_is_closed() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    let started = host.world().now;
    let ended = wait_out(AgentBrowser::request_takeover(
        &host, &bot, AGENT, &id, "Sign in",
    ));
    assert_eq!(code(ended), "takeover_timed_out");
    let waited = host.world().now - started;
    assert!((TAKEOVER_LIMIT_SECS..TAKEOVER_LIMIT_SECS + 120).contains(&waited));
    assert_eq!(
        bot.rules().asks,
        [("Sign in".to_owned(), false), ("Sign in".to_owned(), true)]
    );
    // A browser left idle for so long would have been closed long before.
    assert!(host.world().kept_alive >= 25);
    assert_eq!(host.record(&id).state, SessionState::Closed);
    assert!(bot.rules().logins.is_empty());
    assert_eq!(view(&host), Value::Null);
}

#[test]
fn asking_again_is_the_same_request() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    let first = ask(&host, &bot, &id).unwrap();
    assert_eq!(ask(&host, &bot, &id).unwrap().id, first.id);
    assert_eq!(bot.rules().asks.len(), 1);
    assert_eq!(result(&host, &id), Ok(None));

    let stranger = block_on(AgentBrowser::ask_takeover(&host, &bot, "other", &id, "Pay"));
    assert_eq!(code(stranger), "session_not_owned");
}

#[test]
fn an_owner_who_leaves_the_browser_alone_loses_it() {
    for (idle, held, still_theirs) in [
        (CONTROL_IDLE_LIMIT_SECS - 1, 60, true),
        (CONTROL_IDLE_LIMIT_SECS, 60, false),
        (0, CONTROL_LIMIT_SECS, false),
    ] {
        let host = FakeBrowserHost::new();
        let bot = BotRules::default();
        let id = open(&host, &bot, "https://example.com/").unwrap().id;
        ask(&host, &bot, &id).unwrap();
        block_on(AgentBrowser::take_over(&host, &id)).unwrap();
        for _ in 0..held / 60 {
            host.world().now += 60;
            host.world().owner_idle = idle;
            block_on(AgentBrowser::supervise(&host, &bot)).unwrap();
        }
        if still_theirs {
            assert_eq!(result(&host, &id), Ok(None));
            continue;
        }
        assert_eq!(code(result(&host, &id)), "takeover_interrupted");
        assert_eq!(host.record(&id).state, SessionState::Closed);
        assert_eq!(
            code(hand_back(&host, &bot, &id, HandBackAs::Done)),
            "control_revoked"
        );
    }
}

#[test]
fn a_browser_is_handed_back_only_on_a_listed_site() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    host.world().page = "https://evil.net/".to_owned();
    assert_eq!(
        code(hand_back(&host, &bot, &id, HandBackAs::Done)),
        "host_not_allowed"
    );
    // It is still the owner's, who can go back to a listed page.
    assert_eq!(view(&host)["state"], "taken");
    assert_eq!(code(run(&host, &bot, &id, &click())), "control_revoked");
    assert!(bot.rules().logins.is_empty());

    host.world().page = "https://example.com/".to_owned();
    hand_back(&host, &bot, &id, HandBackAs::Done).unwrap();
    run(&host, &bot, &id, &click()).unwrap();
}

#[test]
fn an_owner_who_declines_leaves_the_agent_its_page_and_no_login() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    ask(&host, &bot, &id).unwrap();
    assert_eq!(
        code(hand_back(&host, &bot, &id, HandBackAs::Done)),
        "control_not_taken"
    );
    hand_back(&host, &bot, &id, HandBackAs::Cancelled).unwrap();
    assert_eq!(code(result(&host, &id)), "takeover_cancelled");
    run(&host, &bot, &id, &click()).unwrap();

    ask(&host, &bot, &id).unwrap();
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    hand_back(&host, &bot, &id, HandBackAs::Cancelled).unwrap();
    assert!(bot.rules().logins.is_empty());
}

#[test]
fn a_browser_that_closes_during_a_takeover_ends_the_wait() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    ask(&host, &bot, &id).unwrap();
    host.world().closed_by_runtime = true;
    assert_eq!(block_on(AgentBrowser::supervise(&host, &bot)), Ok(1));
    assert_eq!(code(result(&host, &id)), "takeover_interrupted");
}

#[test]
fn an_owner_who_was_asked_can_only_look_until_they_take_over() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    ask(&host, &bot, &id).unwrap();
    let screen = |mode| block_on(AgentBrowser::live_screen(&host, &id, mode));
    assert_eq!(code(screen(ScreenMode::Control)), "control_not_taken");
    screen(ScreenMode::View).unwrap();
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    screen(ScreenMode::Control).unwrap();
}

/// The page does not answer, so a step may still be going on: the owner is told
/// to try again, and the agent begins nothing. Once any step would be over, a
/// page that hangs is theirs.
#[test]
fn a_takeover_is_done_only_when_no_step_can_go_on() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/").unwrap().id;
    host.world().page_hangs = true;
    let take = || block_on(AgentBrowser::take_over(&host, &id));
    assert_eq!(code(take()), "page_timeout");
    assert_eq!(code(run(&host, &bot, &id, &click())), "control_revoked");
    host.world().now += 20;
    assert_eq!(code(take()), "page_timeout");
    host.world().now += 20;
    take().unwrap();
    // The browser is shown, with nothing said of its tab.
    assert_eq!(view(&host)["state"], "taken");
    assert_eq!(view(&host)["tab"], Value::Null);
}

#[test]
fn an_owner_who_came_unasked_is_shown_no_request() {
    let host = FakeBrowserHost::new();
    let bot = BotRules::default();
    let id = open(&host, &bot, "https://example.com/a?b=c").unwrap().id;
    block_on(AgentBrowser::take_over(&host, &id)).unwrap();
    assert_eq!(
        view(&host),
        json!({
            "id": id,
            "host": "example.com",
            "url": "https://example.com/a",
            "tab": format!("tab-of-{id}"),
            "openedAt": "2023-11-14T22:13:20Z",
            "state": "taken",
            "request": null,
        })
    );
}
