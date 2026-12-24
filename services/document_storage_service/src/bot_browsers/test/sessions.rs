//! A bot's browser over the database, with a runtime that opens nothing.

use std::sync::Mutex;

use ai_usage_core::RoutineUsage;
use bots_core::{
    browser_access::{
        models::Site,
        ports::{BrowserNotices, TakeoverAsk},
    },
    browser_screens::{
        BotBrowserHandBack, BotBrowserScreenMode, BotBrowserState, BrowserControl,
        BrowserScreenError,
    },
};
use bots_outbound::browser_sessions::RequestEnd;
use chrono::Utc;
use extension_packages::agent_browser::{
    BrowserActionOutcome, BrowserActionRequest, LiveScreenLink, LoginState, OpenSession,
    OpenedSession, PackageError, PreviewFrame, ScreenMode,
};
use rootcause::Report;
use serde_json::{Value, json};

use super::super::service::{StepEnd, WorkingBot};
use super::*;

const LINK: &str = "https://screen.example/live?token=bearer-secret";
const PRICE: i64 = 90_000;

/// Opens numbered sessions on whatever page is asked for.
#[derive(Default)]
struct FakeRuntime {
    opened: Mutex<Vec<Vec<String>>>,
    closed: Mutex<Vec<String>>,
    page: Mutex<String>,
    kept_alive: Mutex<Vec<String>>,
    /// The browser that can't be closed now.
    stuck: Mutex<Option<String>>,
    /// Why the page can't say when it was last used.
    page_error: Mutex<Option<&'static str>>,
}

impl FakeRuntime {
    fn frame(&self) -> PreviewFrame {
        PreviewFrame {
            sequence: 1,
            url: self.page.lock().unwrap().clone(),
            mime_type: "image/jpeg".to_owned(),
            jpeg_base64: String::new(),
            captured_at_secs: 1,
        }
    }
}

impl BrowserRuntime for FakeRuntime {
    async fn open_session(&self, request: OpenSession<'_>) -> Result<OpenedSession, PackageError> {
        *self.page.lock().unwrap() = request.url.unwrap_or("about:blank").to_owned();
        let id = {
            let mut opened = self.opened.lock().unwrap();
            opened.push(request.allowed_hosts.to_vec());
            format!("browser-{}", opened.len())
        };
        Ok(OpenedSession {
            id,
            capture_dir: String::new(),
            output_text: "a page".to_owned(),
            frame: self.frame(),
        })
    }

    async fn act(
        &self,
        _: &str,
        request: &BrowserActionRequest,
        may_act: impl Future<Output = Result<(), PackageError>> + Send,
    ) -> Result<BrowserActionOutcome, PackageError> {
        may_act.await?;
        if let Some(url) = &request.url {
            url.clone_into(&mut self.page.lock().unwrap());
        }
        let frame = self.frame();
        Ok(BrowserActionOutcome {
            url: frame.url.clone(),
            output_text: "a page".to_owned(),
            frame,
        })
    }

    async fn current_url(&self, _: &str) -> Result<String, PackageError> {
        Ok(self.page.lock().unwrap().clone())
    }

    async fn tab_mark(&self, id: &str) -> Result<String, PackageError> {
        Ok(format!("tab of {id}"))
    }

    async fn capture_preview(&self, _: &str) -> Result<PreviewFrame, PackageError> {
        Ok(self.frame())
    }

    async fn owner_idle_secs(&self, _: &str) -> Result<u64, PackageError> {
        let error = *self.page_error.lock().unwrap();
        error.map_or(Ok(0), |code| Err(PackageError::new(code, "no answer")))
    }

    async fn live_screen(&self, _: &str, _: ScreenMode) -> Result<LiveScreenLink, PackageError> {
        Ok(LiveScreenLink::new(LINK.to_owned()))
    }

    async fn export_login(&self, _: &str, _: &str) -> Result<LoginState, PackageError> {
        Ok(LoginState::default())
    }

    async fn keep_alive(&self, id: &str) -> Result<(), PackageError> {
        self.kept_alive.lock().unwrap().push(id.to_owned());
        Ok(())
    }

    async fn close_session(&self, id: &str, _: &str) -> Result<(), PackageError> {
        if self.stuck.lock().unwrap().as_deref() == Some(id) {
            return Err(PackageError::new("browser_unavailable", "down"));
        }
        self.closed.lock().unwrap().push(id.to_owned());
        Ok(())
    }
}

/// Keeps what the owner was told.
#[derive(Default)]
struct Told(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl BrowserNotices for Told {
    async fn ready_to_start(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        site: &Site,
        _: &str,
    ) -> Result<(), Report> {
        self.0
            .lock()
            .unwrap()
            .push(format!("ready {}", site.as_str()));
        Ok(())
    }

    async fn takeover_wanted(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        site: &Site,
        ask: TakeoverAsk<'_>,
    ) -> Result<(), Report> {
        let what = if ask.reminder { "reminder" } else { "asked" };
        self.0
            .lock()
            .unwrap()
            .push(format!("{what} {}: {}", site.as_str(), ask.reason));
        Ok(())
    }

    async fn sign_in_needed(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        site: &Site,
        _: &str,
    ) -> Result<(), Report> {
        self.0
            .lock()
            .unwrap()
            .push(format!("sign in {}", site.as_str()));
        Ok(())
    }
}

/// The services the owner connected.
struct Connected(Vec<String>);

#[async_trait::async_trait]
impl ConnectedServices for Connected {
    async fn of(&self, _: &RoxUserIdStr<'static>) -> anyhow::Result<Vec<String>> {
        Ok(self.0.clone())
    }
}

struct Rig {
    pool: PgPool,
    runtime: Arc<FakeRuntime>,
    told: Arc<Told>,
    browsers: Arc<BotBrowserService<FakeRuntime>>,
}

/// The owner lets their bot visit `example.com` and `linear.app`, and has
/// Linear connected.
async fn rig(pool: PgPool) -> Rig {
    insert_owner_bot_and_browser_extension(&pool).await;
    let rules = compose(&pool, FakeKms::new(), None).unwrap();
    let person = Caller {
        user: owner(),
        is_program: false,
    };
    for site in ["example.com", "linear.app"] {
        rules.access.add_site(&person, BOT, site).await.unwrap();
    }
    let (runtime, told) = (Arc::new(FakeRuntime::default()), Arc::new(Told::default()));
    let browsers = Arc::new(BotBrowserService {
        runtime: runtime.clone(),
        db: pool.clone(),
        store: PgBrowserSessions::new(pool.clone()),
        access: rules.access,
        logins: rules.logins,
        notices: told.clone(),
        services: Arc::new(Connected(vec!["Linear".to_owned()])),
        sessions: PgBotSessions::new(pool.clone()),
        limits: run_admission(pool.clone()),
        price_per_hour_micros: PRICE,
    });
    Rig {
        pool,
        runtime,
        told,
        browsers,
    }
}

/// The bot in a conversation.
fn talking() -> WorkingBot {
    WorkingBot {
        bot: BOT,
        agent_session: Uuid::from_u128(0xe001),
        run: None,
        held_to_limit: false,
    }
}

/// The bot in a run of a routine.
fn running() -> WorkingBot {
    let session = Uuid::from_u128(0xe002);
    WorkingBot {
        agent_session: session,
        run: Some(RoutineUsage {
            routine_id: Uuid::from_u128(0xf001),
            root_id: Uuid::from_u128(0xf001),
            run_id: Some(session),
            step: None,
        }),
        ..talking()
    }
}

impl Rig {
    async fn step(&self, working: WorkingBot, tool: &str, input: Value) -> StepEnd {
        self.browsers
            .step(&owner(), working, tool, &input)
            .await
            .unwrap()
    }

    /// The id of the browser the bot opened on `url`.
    async fn open(&self, working: WorkingBot, url: &str) -> String {
        let opened = self
            .step(working, "browser-open", json!({ "url": url }))
            .await;
        let StepEnd::Done(answer) = opened else {
            panic!("{opened:?}");
        };
        assert!(!answer.to_string().contains(LINK));
        answer["id"].as_str().unwrap().to_owned()
    }

    async fn ask(&self, working: WorkingBot, browser: &str) -> StepEnd {
        let input = json!({ "browserSessionId": browser, "instructions": "Sign in." });
        self.step(working, "browser-request-takeover", input).await
    }

    /// Set a part of the record, as if time had passed.
    async fn set(&self, browser: &str, path: &[&str], secs: i64) {
        let path: Vec<String> = path.iter().map(|part| (*part).to_owned()).collect();
        sqlx::query!(
            "UPDATE bot_browser_sessions
             SET record = jsonb_set(record, $2, to_jsonb($3::bigint)), revision = revision + 1
             WHERE browser_session_id = $1",
            browser,
            &path[..],
            secs,
        )
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn look_after(&self) {
        self.browsers.look_after_all().await.unwrap();
    }

    /// What the bot's background work cost its owner, in micro-dollars, and in
    /// how many entries.
    async fn charged(&self) -> (i64, i64) {
        let row = sqlx::query!(
            r#"
            SELECT ROUND(COALESCE(SUM(total), 0)::numeric * 1000000)::bigint AS "micros!",
                   COUNT(*) AS "entries!"
            FROM ai_usage WHERE feature = 'bot_background' AND bot_id = $1
            "#,
            BOT.as_uuid(),
        )
        .fetch_one(&self.pool)
        .await
        .unwrap();
        (row.micros, row.entries)
    }
}

fn is_refused(end: &StepEnd, code: &str) -> bool {
    matches!(end, StepEnd::Refused(reason) if reason.starts_with(code))
}

#[test]
fn bots_have_browsers_only_with_an_account_and_its_token() {
    for (account, token) in [
        (None, None),
        (Some(""), Some(" ")),
        (Some("0123abcd"), None),
        (None, Some("token")),
        (Some("not an account"), Some("token")),
    ] {
        assert!(
            cloudflare(account, token).is_none(),
            "{account:?} {token:?}"
        );
    }
}

/// Nobody's app is open. An idle browser is closed and paid for once, whoever
/// looks after it, and the next task opens another.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_browser_left_idle_is_closed_and_charged_to_its_bot(pool: PgPool) {
    let rig = rig(pool).await;
    let first = rig.open(running(), "https://example.com/").await;
    assert_eq!(
        rig.runtime.opened.lock().unwrap()[0],
        ["example.com", "*.example.com", "linear.app", "*.linear.app"]
    );
    assert_eq!(rig.charged().await, (0, 0));

    let now = Utc::now().timestamp();
    rig.set(&first, &["createdAtSecs"], now - 1_860).await;
    rig.set(&first, &["expiresAtSecs"], now - 60).await;
    rig.look_after().await;
    rig.look_after().await;

    assert_eq!(*rig.runtime.closed.lock().unwrap(), [first.clone()]);
    // Half an hour.
    assert_eq!(rig.charged().await, (45_000, 1));
    let run = sqlx::query_scalar!(
        "SELECT routine_run_id FROM ai_usage WHERE bot_id = $1",
        BOT.as_uuid()
    )
    .fetch_one(&rig.pool)
    .await
    .unwrap();
    // The limit didn't admit that run, so nothing of it is the run's.
    assert_eq!(run, None);

    let second = rig.open(running(), "https://example.com/").await;
    assert_ne!(first, second);
}

/// A long session is charged while it is open, and only the rest at its end.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_open_browser_is_charged_as_it_goes(pool: PgPool) {
    let rig = rig(pool).await;
    let browser = rig.open(talking(), "https://example.com/").await;
    let now = Utc::now().timestamp();
    rig.set(&browser, &["createdAtSecs"], now - 1_200).await;
    rig.look_after().await;
    let (so_far, entries) = rig.charged().await;
    assert!((30_000..30_500).contains(&so_far), "{so_far}");
    assert_eq!(entries, 1);

    // A little more isn't worth an entry until the browser closes.
    rig.set(&browser, &["createdAtSecs"], now - 1_300).await;
    rig.look_after().await;
    assert_eq!(rig.charged().await, (so_far, 1));
    rig.browsers.close(BOT, &browser).await.unwrap();
    let (total, entries) = rig.charged().await;
    assert!((32_500..33_000).contains(&total), "{total}");
    assert_eq!(entries, 2);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_page_off_the_list_or_of_a_connected_service_opens_no_browser(pool: PgPool) {
    let rig = rig(pool).await;
    for (url, code) in [
        ("https://example.org/", "host_not_allowed"),
        ("https://linear.app/team", "service_connected"),
    ] {
        let end = rig
            .step(talking(), "browser-open", json!({ "url": url }))
            .await;
        assert!(is_refused(&end, code), "{url}: {end:?}");
    }
    assert!(rig.runtime.opened.lock().unwrap().is_empty());
    // Nothing stays set aside for what didn't open.
    let left = sqlx::query_scalar!(r#"SELECT count(*) AS "left!" FROM bot_browser_sessions"#)
        .fetch_one(&rig.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_spent_limit_opens_no_browser(pool: PgPool) {
    let rig = rig(pool).await;
    let payer = owner();
    sqlx::query!(
        "INSERT INTO ai_usage (id, feature, user_id, model, input_tokens, output_tokens, total, bot_id)
         VALUES ($1, 'bot_background', $2, 'test', 0, 0, 1000, $3)",
        Uuid::now_v7(),
        payer.as_ref(),
        BOT.as_uuid(),
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    let end = rig
        .step(
            talking(),
            "browser-open",
            json!({ "url": "https://example.com/" }),
        )
        .await;
    assert!(is_refused(&end, "limit_reached"), "{end:?}");
    assert!(rig.runtime.opened.lock().unwrap().is_empty());
}

/// From the bot's request to the owner's hand-back: the bot waits and does
/// nothing meanwhile, the conversation hears of it once, and no link to the
/// screen is stored.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_owner_takes_over_and_hands_back(pool: PgPool) {
    let rig = rig(pool).await;
    let browser = rig.open(talking(), "https://example.com/login").await;
    assert_eq!(rig.ask(talking(), &browser).await, StepEnd::WaitsForOwner);
    assert_eq!(*rig.told.0.lock().unwrap(), ["asked example.com: Sign in."]);

    let read = json!({ "browserSessionId": browser, "action": "read" });
    let meanwhile = rig.step(talking(), "browser-read", read.clone()).await;
    assert_eq!(meanwhile, StepEnd::WaitsForOwner);
    let shown = rig.browsers.current(BOT).await.unwrap().unwrap();
    assert_eq!(shown.state, BotBrowserState::Waiting);
    assert_eq!(shown.tab.as_deref(), Some("tab of browser-1"));
    assert_eq!(shown.request.unwrap().reason, "Sign in.");

    // They look at any time, and use it only once they took over.
    let control = BotBrowserScreenMode::Control;
    let early = rig.browsers.screen(BOT, &browser, control).await;
    assert!(matches!(early, Err(BrowserScreenError::NotTaken)));
    rig.browsers.take_over(BOT, &browser).await.unwrap();
    let screen = rig.browsers.screen(BOT, &browser, control).await.unwrap();
    assert_eq!(screen.into_secret_url(), LINK);

    // Only a page on the list goes back to the bot.
    let done = BotBrowserHandBack::Done;
    *rig.runtime.page.lock().unwrap() = "https://example.org/".to_owned();
    let elsewhere = rig.browsers.hand_back(BOT, &browser, done).await;
    assert!(matches!(elsewhere, Err(BrowserScreenError::PageNotListed)));
    assert!(rig.browsers.store.take_ended(10).await.unwrap().is_empty());
    *rig.runtime.page.lock().unwrap() = "https://example.com/home".to_owned();
    rig.browsers.hand_back(BOT, &browser, done).await.unwrap();

    let ended = rig.browsers.store.take_ended(10).await.unwrap();
    assert_eq!(ended.len(), 1);
    assert_eq!(
        (ended[0].agent_session, ended[0].end),
        (talking().agent_session, RequestEnd::Completed)
    );
    assert!(rig.browsers.store.take_ended(10).await.unwrap().is_empty());
    assert!(matches!(
        rig.step(talking(), "browser-read", read).await,
        StepEnd::Done(_)
    ));
    let stored =
        sqlx::query_scalar!(r#"SELECT record::text AS "record!" FROM bot_browser_sessions"#)
            .fetch_one(&rig.pool)
            .await
            .unwrap();
    assert!(!stored.contains("screen.example"));
}

/// Nobody comes for half an hour: the owner is told, and no run opens a
/// browser there until they signed in, which they can in a conversation.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_site_nobody_signed_in_to_keeps_runs_out_until_somebody_does(pool: PgPool) {
    let rig = rig(pool).await;
    let browser = rig.open(running(), "https://example.com/login").await;
    assert_eq!(rig.ask(running(), &browser).await, StepEnd::WaitsForOwner);
    let now = Utc::now().timestamp();
    rig.set(&browser, &["takeover", "createdAtSecs"], now - 960)
        .await;
    rig.look_after().await;
    rig.look_after().await;
    rig.set(&browser, &["takeover", "expiresAtSecs"], now - 1)
        .await;
    rig.look_after().await;
    rig.look_after().await;
    assert_eq!(
        *rig.told.0.lock().unwrap(),
        [
            "asked example.com: Sign in.",
            "reminder example.com: Sign in.",
            "sign in example.com",
        ]
    );
    assert_eq!(*rig.runtime.closed.lock().unwrap(), [browser]);

    let address = json!({ "url": "https://example.com/login" });
    let next_run = rig.step(running(), "browser-open", address).await;
    assert!(is_refused(&next_run, "login_needed"), "{next_run:?}");
    assert_eq!(rig.runtime.opened.lock().unwrap().len(), 1);

    let browser = rig.open(talking(), "https://example.com/login").await;
    rig.browsers.take_over(BOT, &browser).await.unwrap();
    rig.browsers
        .hand_back(BOT, &browser, BotBrowserHandBack::Done)
        .await
        .unwrap();
    rig.open(running(), "https://example.com/login").await;
}

/// A pause closes what the bot has open, even when nobody was there to do it
/// at once, and the request it leaves is over.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_paused_bots_browser_is_closed(pool: PgPool) {
    let rig = rig(pool).await;
    let browser = rig.open(talking(), "https://example.com/").await;
    assert_eq!(rig.ask(talking(), &browser).await, StepEnd::WaitsForOwner);
    sqlx::query!(
        "UPDATE bots SET paused_at = now(), paused_by = 'owner' WHERE id = $1",
        BOT.as_uuid()
    )
    .execute(&rig.pool)
    .await
    .unwrap();

    rig.look_after().await;
    assert_eq!(*rig.runtime.closed.lock().unwrap(), [browser]);
    assert!(rig.browsers.current(BOT).await.unwrap().is_none());
    assert!(rig.browsers.store.waiting(BOT).await.unwrap().is_empty());
}

/// One browser of a paused bot can't be closed. The other's request is over
/// and its time is paid for all the same.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_browser_that_does_not_close_holds_back_nothing_else(pool: PgPool) {
    let rig = rig(pool).await;
    let stuck = rig.open(running(), "https://example.com/").await;
    *rig.runtime.stuck.lock().unwrap() = Some(stuck.clone());
    let closing = rig.open(talking(), "https://example.com/").await;
    assert_eq!(rig.ask(talking(), &closing).await, StepEnd::WaitsForOwner);
    let now = Utc::now().timestamp();
    rig.set(&closing, &["createdAtSecs"], now - 120).await;
    // Both are paused away, and the stuck one is out of its time as well.
    sqlx::query!(
        "UPDATE bot_browser_sessions SET opened_at = now() - interval '4 hours'
         WHERE browser_session_id = $1",
        stuck,
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    sqlx::query!(
        "UPDATE bots SET paused_at = now(), paused_by = 'owner' WHERE id = $1",
        BOT.as_uuid()
    )
    .execute(&rig.pool)
    .await
    .unwrap();

    assert!(rig.browsers.look_after_bot(BOT).await.is_err());
    assert_eq!(*rig.runtime.closed.lock().unwrap(), [closing]);
    assert!(rig.browsers.store.waiting(BOT).await.unwrap().is_empty());
    let (charged, entries) = rig.charged().await;
    assert!((3_000..3_200).contains(&charged), "{charged}");
    assert_eq!(entries, 1);
}

/// The record of one browser can't be read. The request in another is over all
/// the same.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_request_that_can_not_be_settled_holds_back_no_other(pool: PgPool) {
    let rig = rig(pool).await;
    let broken = rig.open(running(), "https://example.com/").await;
    assert_eq!(rig.ask(running(), &broken).await, StepEnd::WaitsForOwner);
    let declined = rig.open(talking(), "https://example.com/").await;
    assert_eq!(rig.ask(talking(), &declined).await, StepEnd::WaitsForOwner);
    sqlx::query!(
        "UPDATE bot_browser_sessions SET record = '{}' WHERE browser_session_id = $1",
        broken,
    )
    .execute(&rig.pool)
    .await
    .unwrap();

    rig.browsers
        .hand_back(BOT, &declined, BotBrowserHandBack::Cancelled)
        .await
        .unwrap();
    let waiting = rig.browsers.store.waiting(BOT).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].browser_session, broken);
    assert!(rig.browsers.look_after_bot(BOT).await.is_err());
}

/// The page is being replaced while the owner takes over. They are told to try
/// again, and the bot is stopped already.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_takeover_the_page_does_not_answer_can_be_tried_again(pool: PgPool) {
    let rig = rig(pool).await;
    let browser = rig.open(talking(), "https://example.com/").await;
    *rig.runtime.page_error.lock().unwrap() = Some("page_failed");
    let taken = rig.browsers.take_over(BOT, &browser).await;
    assert!(matches!(taken, Err(BrowserScreenError::Unavailable)));
    let read = json!({ "browserSessionId": browser, "action": "read" });
    let meanwhile = rig.step(talking(), "browser-read", read).await;
    assert_eq!(meanwhile, StepEnd::WaitsForOwner);

    *rig.runtime.page_error.lock().unwrap() = None;
    rig.browsers.take_over(BOT, &browser).await.unwrap();
}

/// Calls made together, or a bot that forgot, open no second browser. One that
/// closed or ran out by itself and isn't paid for yet is in nobody's way.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_agent_session_has_one_browser_at_a_time(pool: PgPool) {
    let rig = rig(pool).await;
    let first = rig.open(talking(), "https://example.com/").await;
    let address = json!({ "url": "https://example.com/" });
    let second = rig.step(talking(), "browser-open", address).await;
    assert!(is_refused(&second, "browser_open"), "{second:?}");
    assert!(matches!(&second, StepEnd::Refused(reason) if reason.contains(&first)));
    assert_eq!(rig.runtime.opened.lock().unwrap().len(), 1);

    let host = rig.browsers.host(BOT, None);
    extension_packages::agent_browser::AgentBrowser::close(&host, None, &first)
        .await
        .unwrap();
    let idle = rig.open(talking(), "https://example.com/").await;

    // Its steps are refused, so the bot has to be able to open the next one.
    let now = Utc::now().timestamp();
    rig.set(&idle, &["expiresAtSecs"], now - 1).await;
    rig.open(talking(), "https://example.com/").await;
    assert_eq!(*rig.runtime.closed.lock().unwrap(), [first, idle]);
}

/// The bank opens blank. The bot goes on once its owner has the screen open,
/// and is told so once, like any other thing it waits for.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bot_goes_on_where_its_owner_has_to_watch_once_they_do(pool: PgPool) {
    let rig = rig(pool).await;
    let person = Caller {
        user: owner(),
        is_program: false,
    };
    let access = rig.browsers.access.clone();
    access.add_site(&person, BOT, "sberbank.ru").await.unwrap();
    let address = "https://online.sberbank.ru/";
    let opened = rig
        .step(talking(), "browser-open", json!({ "url": address }))
        .await;
    let StepEnd::WaitsToBeWatched(Some(answer)) = opened else {
        panic!("{opened:?}");
    };
    let browser = answer["id"].as_str().unwrap().to_owned();
    let go = json!({ "browserSessionId": browser, "action": "navigate", "url": address });
    let early = rig.step(talking(), "browser-read", go.clone()).await;
    assert_eq!(early, StepEnd::WaitsToBeWatched(None));
    assert_eq!(*rig.told.0.lock().unwrap(), ["ready online.sberbank.ru"]);

    // There is a session to show the screen of, on no page yet.
    let shown = rig.browsers.current(BOT).await.unwrap().unwrap();
    assert_eq!((shown.id, shown.host), (browser.clone(), None));
    rig.look_after().await;
    assert!(rig.browsers.store.take_ended(10).await.unwrap().is_empty());

    access.owner_watches(&person, BOT, &browser).await.unwrap();
    rig.look_after().await;
    let ended = rig.browsers.store.take_ended(10).await.unwrap();
    assert_eq!(ended.len(), 1);
    assert!(ended[0].is_to_watch() && ended[0].end == RequestEnd::Completed);
    let end = rig.step(talking(), "browser-read", go).await;
    assert!(matches!(end, StepEnd::Done(_)), "{end:?}");
}

/// The owner may answer a step hours later, and an unused browser closes after
/// twenty minutes.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_browser_stays_open_while_its_owner_is_asked_to_approve_a_step(pool: PgPool) {
    let rig = rig(pool).await;
    let person = owner();
    for working in [talking(), running()] {
        sqlx::query!(
            "INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, for_warming)
             VALUES ($1, $2, $3, 'test', 'in-memory', '', false)",
            working.agent_session,
            person.as_ref(),
            BOT.as_uuid(),
        )
        .execute(&rig.pool)
        .await
        .unwrap();
    }
    let asking = rig.open(talking(), "https://example.com/").await;
    let idle = rig.open(running(), "https://example.com/").await;
    sqlx::query!(
        "INSERT INTO bot_action_requests
             (id, bot_id, user_id, agent_session_id, operation, summary, content, digest,
              from_program, created_at, expires_at)
         VALUES ($1, $2, $3, $4, 'browser_run', '', jsonb_build_object('browserSessionId', $5::text),
                 '', false, now(), now() + interval '1 day')",
        Uuid::now_v7(),
        BOT.as_uuid(),
        person.as_ref(),
        talking().agent_session,
        asking,
    )
    .execute(&rig.pool)
    .await
    .unwrap();

    let now = Utc::now().timestamp();
    for browser in [&asking, &idle] {
        rig.set(browser, &["expiresAtSecs"], now + 30).await;
    }
    rig.look_after().await;
    assert_eq!(*rig.runtime.kept_alive.lock().unwrap(), [asking.clone()]);
    let expires_at = sqlx::query_scalar!(
        r#"SELECT (record ->> 'expiresAtSecs')::bigint AS "at!" FROM bot_browser_sessions
           WHERE browser_session_id = $1"#,
        asking,
    )
    .fetch_one(&rig.pool)
    .await
    .unwrap();
    assert!(expires_at >= now + 1_200, "{expires_at}");

    // Answered, it is as any other browser.
    sqlx::query!("UPDATE bot_action_requests SET status = 'denied'")
        .execute(&rig.pool)
        .await
        .unwrap();
    rig.look_after().await;
    assert_eq!(rig.runtime.kept_alive.lock().unwrap().len(), 1);
}

/// Taking a site away reaches the browsers through the owner's access.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn taking_a_site_away_closes_the_browser(pool: PgPool) {
    let rig = rig(pool).await;
    let browser = rig.open(talking(), "https://example.com/").await;
    let person = Caller {
        user: owner(),
        is_program: false,
    };
    owners_access(&rig.pool, Some(rig.browsers.clone()))
        .unwrap()
        .remove_site(&person, BOT, "example.com")
        .await
        .unwrap();
    assert_eq!(*rig.runtime.closed.lock().unwrap(), [browser]);
}

/// The tools are the bot's own, without an extension: another agent session of
/// the same owner has none, and a paused bot none either.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_personal_bots_session_gets_the_browser(pool: PgPool) {
    use extensions::inbound::agent_tools::ports::{ExtensionManagement as _, PackageToolCall};

    let rig = rig(pool.clone()).await;
    let (session, person) = (Uuid::now_v7(), owner());
    sqlx::query!(
        "INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, for_warming)
         VALUES ($1, $2, $3, 'test', 'in-memory', '', false)",
        session,
        person.as_ref(),
        BOT.as_uuid(),
    )
    .execute(&pool)
    .await
    .unwrap();
    let platform = Arc::new(Platform::postgres(
        pool.clone(),
        BuiltinCatalog::default(),
        Arc::new(PgCallerRights::new(pool.clone())),
    ));
    let tools = WithBrowser {
        extensions: platform.management(),
        decision: platform.tool_decision(),
        browser: Arc::new(BrowserTools::new(rig.browsers.clone())),
    };
    let caller = |session| agent_ports::Caller::program(owner(), Some(session));

    let listed = tools.package_tools(&caller(session)).await.unwrap();
    let names: Vec<&str> = listed
        .iter()
        .map(|tool| tool.contribution_id.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "browser-open",
            "browser-read",
            "browser-run",
            "browser-request-takeover",
            "browser-close",
        ]
    );
    assert!(listed[0].description.contains("example.com, linear.app"));
    let other = caller(Uuid::now_v7());
    assert!(tools.package_tools(&other).await.unwrap().is_empty());

    // A listing in other hands runs nothing.
    let input = json!({ "url": "https://example.com/" });
    let call = |input| PackageToolCall {
        registration: &listed[0],
        call_id: Uuid::now_v7(),
        input,
    };
    assert!(tools.run_package_tool(&other, call(&input)).await.is_err());
    let odd = json!({ "url": "https://example.com/", "sites": ["example.org"] });
    let refused = tools.run_package_tool(&caller(session), call(&odd)).await;
    assert_eq!(refused.unwrap_err().code, ErrorCode::InvalidInput);
    let opened = tools
        .run_package_tool(&caller(session), call(&input))
        .await
        .unwrap();
    assert_eq!(opened.data.unwrap()["id"], "browser-1");

    sqlx::query!(
        "UPDATE bots SET paused_at = now(), paused_by = 'owner' WHERE id = $1",
        BOT.as_uuid()
    )
    .execute(&pool)
    .await
    .unwrap();
    let paused = tools.package_tools(&caller(session)).await.unwrap();
    assert!(paused.is_empty());
}
