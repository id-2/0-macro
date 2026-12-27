use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bots_core::{
    action_modes::models::Caller,
    browser_access::{
        BrowserAccess, BrowserAccessError, BrowserLogins, LOGIN_LIFETIME, MAX_SITES, RoxHosts,
        Visit,
        models::LoginSecret,
        ports::{BrowserNotices, LoginCipher, OpenBrowsers, TakeoverAsk},
    },
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use uuid::Uuid;

use super::*;

pub(crate) const OWNER: &str = "macro|owner@example.com";

/// Not encryption: it hides the bytes and, like the real cipher, opens a login
/// only for the bot and site it was sealed for.
struct BoundCipher;

fn flipped(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(|byte| !byte).collect()
}

#[async_trait]
impl LoginCipher for BoundCipher {
    async fn seal(
        &self,
        bot: BotId,
        on: &Site,
        login: &LoginSecret,
    ) -> Result<SealedLogin, Report> {
        Ok(SealedLogin {
            encryption_version: 1,
            ciphertext: flipped(login.expose()),
            encrypted_data_key: vec![1],
            nonce: format!("{bot}/{}", on.as_str()).into_bytes(),
            kms_key_id: "test-key".to_owned(),
        })
    }

    async fn open(
        &self,
        bot: BotId,
        on: &Site,
        sealed: &SealedLogin,
    ) -> Result<LoginSecret, Report> {
        if sealed.nonce != format!("{bot}/{}", on.as_str()).into_bytes() {
            return Err(rootcause::report!("sealed for another bot or site").into_dynamic());
        }
        Ok(LoginSecret::new(flipped(&sealed.ciphertext)))
    }
}

#[derive(Default)]
struct Calls(Mutex<Vec<(String, String, String)>>);

#[async_trait]
impl BrowserNotices for Calls {
    async fn ready_to_start(
        &self,
        owner: &RoxUserIdStr<'static>,
        _: BotId,
        site: &Site,
        browser_session: &str,
    ) -> Result<(), Report> {
        self.0.lock().unwrap().push((
            owner.as_ref().to_owned(),
            site.as_str().to_owned(),
            browser_session.to_owned(),
        ));
        Ok(())
    }

    async fn takeover_wanted(
        &self,
        owner: &RoxUserIdStr<'static>,
        _: BotId,
        site: &Site,
        ask: TakeoverAsk<'_>,
    ) -> Result<(), Report> {
        self.0.lock().unwrap().push((
            owner.as_ref().to_owned(),
            site.as_str().to_owned(),
            ask.reason.to_owned(),
        ));
        Ok(())
    }

    async fn sign_in_needed(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: &Site,
        _: &str,
    ) -> Result<(), Report> {
        unreachable!("browser access waits for nobody itself")
    }
}

fn person() -> Caller {
    Caller {
        user: RoxUserIdStr::try_from_email("owner@example.com").unwrap(),
        is_program: false,
    }
}

fn program() -> Caller {
    Caller {
        is_program: true,
        ..person()
    }
}

fn stranger() -> Caller {
    Caller {
        user: RoxUserIdStr::try_from_email("other@example.com").unwrap(),
        is_program: false,
    }
}

pub(crate) struct Rig {
    pub(crate) pool: PgPool,
    repo: PgBrowserAccess,
    access: Arc<BrowserAccess<PgBrowserAccess>>,
    logins: BrowserLogins<PgBrowserAccess>,
    pub(crate) bot: BotId,
    /// The same owner's second bot.
    pub(crate) sibling: BotId,
}

async fn insert_bot(pool: &PgPool) -> BotId {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Mail', $2, true, $3)",
        id,
        format!("bot-{}", id.simple()),
        OWNER,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES ($1, '', 'in-memory', 'test', 'all', false)",
        id,
    )
    .execute(pool)
    .await
    .unwrap();
    BotId::new_from_uuid(id)
}

pub(crate) async fn rig(pool: PgPool) -> Rig {
    let account = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, 'owner', 'owner@example.com', 'stripe')",
        account,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, 'owner@example.com', $2)"#,
        OWNER,
        account,
    )
    .execute(&pool)
    .await
    .unwrap();
    let repo = PgBrowserAccess::new(pool.clone());
    let access = Arc::new(BrowserAccess::new(
        repo.clone(),
        RoxHosts::new([
            "rox.example".to_owned(),
            "gateway.rox-api.example".to_owned(),
        ]),
    ));
    Rig {
        bot: insert_bot(&pool).await,
        sibling: insert_bot(&pool).await,
        logins: BrowserLogins::new(access.clone(), Arc::new(BoundCipher)),
        access,
        repo,
        pool,
    }
}

impl Rig {
    pub(crate) async fn add(&self, bot: BotId, host: &str) {
        self.access.add_site(&person(), bot, host).await.unwrap();
    }

    async fn revision(&self, bot: BotId) -> i64 {
        self.access.for_new_session(bot).await.unwrap().revision
    }

    async fn check(&self, bot: BotId, host: &str, revision: i64) -> Result<(), BrowserAccessError> {
        self.access.check(bot, visit(host, revision)).await
    }

    async fn sign_in(&self, bot: BotId, host: &str, login: &str) {
        let revision = self.revision(bot).await;
        self.logins
            .save(bot, visit(host, revision), &secret(login), None)
            .await
            .unwrap();
    }

    async fn loaded(&self, bot: BotId) -> Vec<String> {
        let logins = self.logins.load(bot).await.unwrap();
        logins
            .iter()
            .map(|login| String::from_utf8(login.expose().to_vec()).unwrap())
            .collect()
    }
}

fn visit(host: &str, revision: i64) -> Visit<'_> {
    Visit {
        host,
        browser_session: Some("browser-1"),
        revision,
    }
}

fn secret(login: &str) -> LoginSecret {
    LoginSecret::new(login.as_bytes().to_vec())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_the_person_adds_a_site_and_a_program_may_take_one_off(pool: PgPool) {
    let rig = rig(pool).await;
    let access = &rig.access;

    assert!(matches!(
        access.add_site(&program(), rig.bot, "example.com").await,
        Err(BrowserAccessError::PersonOnly)
    ));
    assert!(matches!(
        access.add_site(&stranger(), rig.bot, "example.com").await,
        Err(BrowserAccessError::NotFound)
    ));
    let first = access
        .add_site(&person(), rig.bot, "Example.com")
        .await
        .unwrap();
    let again = access
        .add_site(&person(), rig.bot, "example.com")
        .await
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(access.sites(&program(), rig.bot).await.unwrap(), [first]);
    assert!(
        access
            .sites(&person(), rig.sibling)
            .await
            .unwrap()
            .is_empty()
    );

    access
        .remove_site(&program(), rig.bot, "example.com")
        .await
        .unwrap();
    assert!(access.sites(&person(), rig.bot).await.unwrap().is_empty());
    assert!(matches!(
        access.remove_site(&person(), rig.bot, "example.com").await,
        Err(BrowserAccessError::NotFound)
    ));
}

/// Keeps the bots whose browsers it was told to close, and can't close them.
#[derive(Default)]
struct Stuck(Mutex<Vec<BotId>>);

#[async_trait]
impl OpenBrowsers for Stuck {
    async fn close_all(&self, bot: BotId) -> Result<(), Report> {
        self.0.lock().unwrap().push(bot);
        Err(rootcause::report!("the browser service is down").into_dynamic())
    }
}

/// What was taken away stays away, whether the browsers could be closed or not.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn taking_a_site_or_a_login_away_closes_the_bots_browsers(pool: PgPool) {
    let rig = rig(pool).await;
    let browsers = Arc::new(Stuck::default());
    let access = BrowserAccess::new(rig.repo.clone(), RoxHosts::new([])).closing(browsers.clone());
    rig.add(rig.bot, "example.com").await;
    rig.sign_in(rig.bot, "example.com", "sid=1").await;

    access
        .revoke_login(&program(), rig.bot, "example.com")
        .await
        .unwrap();
    access
        .remove_site(&program(), rig.bot, "example.com")
        .await
        .unwrap();
    assert!(access.sites(&person(), rig.bot).await.unwrap().is_empty());
    assert_eq!(*browsers.0.lock().unwrap(), [rig.bot, rig.bot]);

    // Nothing was there to take away.
    let again = access.remove_site(&program(), rig.bot, "example.com").await;
    assert!(matches!(again, Err(BrowserAccessError::NotFound)));
    assert_eq!(browsers.0.lock().unwrap().len(), 2);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_list_holds_no_more_sites_than_a_browser_session_takes(pool: PgPool) {
    let rig = rig(pool).await;
    for number in 0..MAX_SITES {
        rig.add(rig.bot, &format!("site{number}.example.com")).await;
    }
    assert!(matches!(
        rig.access
            .add_site(&person(), rig.bot, "one-more.example.com")
            .await,
        Err(BrowserAccessError::TooManySites)
    ));
    // One that is there already is no addition.
    rig.add(rig.bot, "site0.example.com").await;
}

/// Rox is refused before the owner's list is read, so a row that got there
/// some other way changes nothing.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn rox_itself_is_never_added_and_never_visited(pool: PgPool) {
    let rig = rig(pool).await;
    for host in [
        "rox.example",
        "app.rox.example.",
        "gateway.rox-api.example",
        "rox-api.example",
    ] {
        assert!(
            matches!(
                rig.access.add_site(&person(), rig.bot, host).await,
                Err(BrowserAccessError::RoxSite)
            ),
            "{host}"
        );
    }

    let by = person().user;
    for host in ["rox.example", "rox-api.example"] {
        let site = Site::parse(host).unwrap();
        rig.repo
            .add_site(rig.bot, &site, &by, MAX_SITES)
            .await
            .unwrap();
    }
    for host in ["rox.example", "ROX.example.", "gateway.rox-api.example"] {
        assert!(
            matches!(
                rig.check(rig.bot, host, 0).await,
                Err(BrowserAccessError::RoxSite)
            ),
            "{host}"
        );
        let handed_back = rig
            .logins
            .save(rig.bot, visit(host, 0), &secret("sid=person"), None)
            .await;
        assert!(matches!(handed_back, Err(BrowserAccessError::RoxSite)));
    }
    assert!(rig.loaded(rig.bot).await.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bot_visits_its_listed_sites_and_no_others(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "example.com").await;

    rig.check(rig.bot, "example.com", 0).await.unwrap();
    rig.check(rig.bot, "mail.example.com", 0).await.unwrap();
    for host in ["example.org", "example.com.evil.net", "127.0.0.1", ""] {
        assert!(
            matches!(
                rig.check(rig.bot, host, 0).await,
                Err(BrowserAccessError::NotAllowed)
            ),
            "{host}"
        );
    }
    assert!(matches!(
        rig.check(rig.sibling, "example.com", 0).await,
        Err(BrowserAccessError::NotAllowed)
    ));

    sqlx::query!(
        "UPDATE bots SET paused_at = now(), paused_by = 'owner' WHERE id = $1",
        rig.bot.as_uuid()
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    assert!(matches!(
        rig.check(rig.bot, "example.com", 0).await,
        Err(BrowserAccessError::Paused)
    ));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_login_belongs_to_one_bot_and_is_unreadable_at_rest(pool: PgPool) {
    let rig = rig(pool).await;
    for bot in [rig.bot, rig.sibling] {
        rig.add(bot, "supplier.example.com").await;
    }
    rig.sign_in(rig.bot, "login.supplier.example.com", "sid=top-secret")
        .await;

    assert_eq!(rig.loaded(rig.bot).await, ["sid=top-secret"]);
    assert!(rig.loaded(rig.sibling).await.is_empty());

    let stored = sqlx::query_scalar!("SELECT ciphertext FROM bot_browser_logins")
        .fetch_one(&rig.pool)
        .await
        .unwrap();
    assert!(!stored.windows(10).any(|part| part == b"top-secret"));

    // A row copied to the other bot does not open there.
    sqlx::query!(
        r#"
        INSERT INTO bot_browser_logins
        SELECT $1, site, ciphertext, encrypted_data_key, nonce, kms_key_id,
               encryption_version, saved_at, expires_at
        FROM bot_browser_logins
        "#,
        rig.sibling.as_uuid()
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    assert!(rig.loaded(rig.sibling).await.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_login_ends_with_its_cookies_and_within_a_month(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "short.example.com").await;
    rig.add(rig.bot, "long.example.com").await;
    let now = Utc::now();
    for (host, cookies_end) in [
        ("short.example.com", now + TimeDelta::hours(1)),
        ("long.example.com", now + TimeDelta::days(400)),
    ] {
        rig.logins
            .save(rig.bot, visit(host, 0), &secret(host), Some(cookies_end))
            .await
            .unwrap();
    }

    let listed = rig.access.logins(&person(), rig.bot).await.unwrap();
    let [long, short] = listed.as_slice() else {
        panic!("expected two logins, got {listed:?}");
    };
    assert_eq!(long.expires_at, long.saved_at + LOGIN_LIFETIME);
    assert!(short.expires_at < now + TimeDelta::hours(2));

    sqlx::query!(
        "UPDATE bot_browser_logins SET expires_at = now() - interval '1 second' WHERE site = 'short.example.com'"
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    assert_eq!(
        rig.access.logins(&person(), rig.bot).await.unwrap().len(),
        1
    );
    assert_eq!(rig.loaded(rig.bot).await, ["long.example.com"]);
    let kept = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM bot_browser_logins"#)
        .fetch_one(&rig.pool)
        .await
        .unwrap();
    assert_eq!(kept, 1);
}

/// Both narrowing changes: the open browser stops at its next step, and what
/// it exports afterwards does not bring the login back.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn taking_a_login_or_a_site_away_stops_an_open_browser(pool: PgPool) {
    let rig = rig(pool).await;
    for host in ["one.example.com", "two.example.com"] {
        rig.add(rig.bot, host).await;
        rig.sign_in(rig.bot, host, host).await;
    }

    let opened_at = rig.revision(rig.bot).await;
    rig.check(rig.bot, "two.example.com", opened_at)
        .await
        .unwrap();
    rig.access
        .revoke_login(&program(), rig.bot, "one.example.com")
        .await
        .unwrap();
    assert!(matches!(
        rig.check(rig.bot, "two.example.com", opened_at).await,
        Err(BrowserAccessError::AccessChanged)
    ));
    let late = rig
        .logins
        .save(
            rig.bot,
            visit("one.example.com", opened_at),
            &secret("one"),
            None,
        )
        .await;
    assert!(matches!(late, Err(BrowserAccessError::AccessChanged)));
    assert_eq!(rig.loaded(rig.bot).await, ["two.example.com"]);

    let opened_at = rig.revision(rig.bot).await;
    rig.access
        .remove_site(&person(), rig.bot, "two.example.com")
        .await
        .unwrap();
    assert!(matches!(
        rig.check(rig.bot, "two.example.com", opened_at).await,
        Err(BrowserAccessError::AccessChanged)
    ));
    assert!(rig.loaded(rig.bot).await.is_empty());

    // A new site does not stop what is open.
    let opened_at = rig.revision(rig.bot).await;
    rig.add(rig.bot, "three.example.com").await;
    rig.check(rig.bot, "one.example.com", opened_at)
        .await
        .unwrap();
}

/// The check that decides is the one in the transaction that stores the login.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_login_is_not_stored_past_a_revocation_or_for_a_deleted_bot(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "example.com").await;
    let site = Site::parse("example.com").unwrap();
    let now = Utc::now();
    let mut login = NewLogin {
        sealed: BoundCipher
            .seal(rig.bot, &site, &secret("sid"))
            .await
            .unwrap(),
        site,
        saved_at: now,
        expires_at: now + TimeDelta::days(1),
        revision: 7,
    };
    assert!(!rig.repo.save_login(rig.bot, &login).await.unwrap());
    login.revision = 0;
    assert!(rig.repo.save_login(rig.bot, &login).await.unwrap());

    sqlx::query!(
        "UPDATE bots SET deleted_at = now() WHERE id = $1",
        rig.bot.as_uuid()
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    assert!(!rig.repo.save_login(rig.bot, &login).await.unwrap());
    assert!(matches!(
        rig.check(rig.bot, "example.com", 0).await,
        Err(BrowserAccessError::NotFound)
    ));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn on_a_protected_site_the_bot_works_only_while_its_owner_watches(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "sberbank.ru").await;
    let host = "online.sberbank.ru";
    let away = |result| matches!(result, Err(BrowserAccessError::OwnerAway));

    assert!(away(rig.check(rig.bot, host, 0).await));
    let calls = Calls::default();
    rig.access
        .call_owner(&calls, rig.bot, host, "browser-1")
        .await
        .unwrap();
    assert_eq!(
        *calls.0.lock().unwrap(),
        [(OWNER.to_owned(), host.to_owned(), "browser-1".to_owned())]
    );

    // A program cannot be the one who watches, and another browser's screen
    // is not this one's.
    assert!(matches!(
        rig.access
            .owner_watches(&program(), rig.bot, "browser-1")
            .await,
        Err(BrowserAccessError::PersonOnly)
    ));
    rig.access
        .owner_watches(&person(), rig.bot, "browser-2")
        .await
        .unwrap();
    assert!(away(rig.check(rig.bot, host, 0).await));

    rig.access
        .owner_watches(&person(), rig.bot, "browser-1")
        .await
        .unwrap();
    rig.check(rig.bot, host, 0).await.unwrap();

    sqlx::query!("UPDATE bot_browser_presence SET seen_at = seen_at - interval '61 seconds'")
        .execute(&rig.pool)
        .await
        .unwrap();
    assert!(away(rig.check(rig.bot, host, 0).await));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn removing_everything_of_a_bot_leaves_its_sibling_alone(pool: PgPool) {
    let rig = rig(pool).await;
    for bot in [rig.bot, rig.sibling] {
        rig.add(bot, "example.com").await;
        rig.sign_in(bot, "example.com", "sid").await;
        rig.access
            .owner_watches(&person(), bot, "browser-1")
            .await
            .unwrap();
    }
    for _ in 0..2 {
        rig.repo.delete_all_for_bot(rig.bot).await.unwrap();
    }

    for (bot, rows) in [(rig.bot, 0), (rig.sibling, 4)] {
        let left = sqlx::query_scalar!(
            r#"
            SELECT (SELECT count(*) FROM bot_browser_access WHERE bot_id = $1)
                 + (SELECT count(*) FROM bot_browser_sites WHERE bot_id = $1)
                 + (SELECT count(*) FROM bot_browser_logins WHERE bot_id = $1)
                 + (SELECT count(*) FROM bot_browser_presence WHERE bot_id = $1) AS "count!"
            "#,
            bot.as_uuid()
        )
        .fetch_one(&rig.pool)
        .await
        .unwrap();
        assert_eq!(left, rows, "{bot}");
    }
}
