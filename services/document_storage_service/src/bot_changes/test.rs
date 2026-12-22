use std::{collections::BTreeSet, future::Future, pin::Pin};

use agent_session_core::tool_actions::{SessionAction, SessionActionError, SessionActionResult};
use bot_id::BotId;
use bots_core::{
    action_modes::models::Caller,
    browser_access::{
        BrowserAccess, BrowserLogins,
        models::{LoginSecret, SealedLogin, Site},
        ports::{BrowserNotices, LoginCipher, TakeoverAsk},
    },
    ports::BotError,
    proposals::{BotCaller, BotRoutinePriority, ProposalStatus, ProposeBotChangeRequest},
    service::{BotServiceImpl, UncheckedMcpApps},
};
use connectors_outbound::composition::Connectors;
use entity_access_core::{
    models::{EntityAccessReceipt, ViewAccessLevel},
    service::EntityAccessServiceImpl,
};
use entity_access_outbound::PgAccessRepository;
use extension_packages::agent_browser::{
    ACCESS_CHANGED, BrowserAccess as _, LoginCookie, LoginState, Visit,
};
use extensions::domain::bot_template::{
    AutomationBlock, AutomationContent, InstalledTrigger, NewAutomation,
};
use harnesses_core::service::HarnessServiceImpl;
use harnesses_outbound::pg_harness_repo::PgHarnessRepo;
use hosted_runtimes_outbound::pg::PgComputerAgents;
use rootcause::Report;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_event_broker_core::NoopMacroEventBroker;
use scheduled_action_core::{
    block_reasons::{BlockReason, BlockScope, BotRoutine, BotRoutineRepo, RoutinePriority},
    event_rollout::EventRoutinesOn,
    initiative::InitiativeStore as _,
    models::ScheduledAction,
    ports::ScheduledActionRepo,
};
use scheduled_action_outbound::pg_bot_routines::PgBotRoutines;
use serde_json::json;
use skills_core::{model::SkillError, ports::SkillReader, service::SkillServiceImpl};
use skills_outbound::registry_skill_catalog::RegistrySkillCatalog;
use skills_registry_core::service::SkillsRegistryServiceImpl;
use skills_registry_outbound::pg_skills_repo::PgSkillsRegistryRepo;
use uuid::Uuid;

use crate::extensions_runtime::{BotBrowser, rox_hosts};
use crate::outbound::{
    bot_automations::new_routine,
    bot_routines::{approved_routines, routine_repo},
};

use super::*;

const OWNER: &str = "macro|bot-owner@example.com";

/// `deleted` and `kept` in the tests below.
const BOTS: [BotId; 2] = [
    BotId::new_from_uuid(Uuid::from_u128(0xb001)),
    BotId::new_from_uuid(Uuid::from_u128(0xb002)),
];

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(OWNER.to_owned()).unwrap()
}

async fn insert_owner_with_two_bots(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
            VALUES ('00000000-0000-0000-0000-00000000a001', 'owner', 'bot-owner@example.com', 'stripe');
        INSERT INTO "User" (id, email, rox_user_id)
            VALUES ('macro|bot-owner@example.com', 'bot-owner@example.com', '00000000-0000-0000-0000-00000000a001');
        INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES
            ('00000000-0000-0000-0000-00000000b001', 'owned', 'Mail', 'mail', true, 'macro|bot-owner@example.com'),
            ('00000000-0000-0000-0000-00000000b002', 'owned', 'Post', 'post', true, 'macro|bot-owner@example.com');
        INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES
            ('00000000-0000-0000-0000-00000000b001', '', 'in-memory', 'test', 'all', false),
            ('00000000-0000-0000-0000-00000000b002', '', 'in-memory', 'test', 'all', false);
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// The owner has no Drive skill documents to import.
#[derive(Clone)]
struct NoDocuments;

impl SkillReader for NoDocuments {
    async fn authorize(
        &self,
        _: &RoxUserIdStr<'_>,
        _: Uuid,
    ) -> Result<EntityAccessReceipt<ViewAccessLevel>, SkillError> {
        Err(SkillError::NotASkill)
    }

    async fn markdown(
        &self,
        _: EntityAccessReceipt<ViewAccessLevel>,
    ) -> Result<String, SkillError> {
        Err(SkillError::NotASkill)
    }
}

/// No session of these bots is running.
struct NoSessions;

impl SessionActions for NoSessions {
    fn execute(
        &self,
        _: RoxUserIdStr<'static>,
        _: Uuid,
        _: SessionAction,
    ) -> Pin<Box<dyn Future<Output = Result<SessionActionResult, SessionActionError>> + Send + '_>>
    {
        unreachable!("no session is running")
    }
}

/// The runtime of these bots' sessions is gone.
struct NoRuntime;

impl SessionActions for NoRuntime {
    fn execute(
        &self,
        _: RoxUserIdStr<'static>,
        _: Uuid,
        _: SessionAction,
    ) -> Pin<Box<dyn Future<Output = Result<SessionActionResult, SessionActionError>> + Send + '_>>
    {
        Box::pin(async { Err(SessionActionError::Unconfirmed) })
    }
}

/// The bot routes' services as this process composes them, over its database.
fn bot_changes(pool: &PgPool) -> BotChanges {
    bot_changes_with(pool, Arc::new(NoSessions))
}

fn bot_changes_with(pool: &PgPool, sessions: Arc<dyn SessionActions>) -> BotChanges {
    bot_changes_closing(pool, sessions, None)
}

fn bot_changes_closing(
    pool: &PgPool,
    sessions: Arc<dyn SessionActions>,
    browsers: Option<Arc<dyn OpenBrowsers>>,
) -> BotChanges {
    let bots: BotServiceImpl<_, _, _, UncheckedMcpApps> = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        HarnessServiceImpl::new(
            PgHarnessRepo::new(pool.clone()),
            PgComputerAgents::new(pool.clone()),
        ),
    );
    let skill_sets = Arc::new(PgBotSkillSets::new(pool.clone()));
    let skills = SkillServiceImpl::new(
        RegistrySkillCatalog::new(Arc::new(SkillsRegistryServiceImpl::new(
            PgSkillsRegistryRepo::new(pool.clone()),
            skill_sets.clone(),
        ))),
        NoDocuments,
        skill_sets,
    );
    let routines = approved_routines(
        pool,
        Arc::new(EntityAccessServiceImpl::new(PgAccessRepository::new(
            pool.clone(),
        ))),
        EventRoutinesOn,
        None::<Connectors>,
    );
    compose(pool, bots, Arc::new(skills), routines, sessions, browsers)
}

/// Save a routine of `bot_id` that runs every morning, switched off.
async fn save_routine(
    pool: &PgPool,
    bot_id: BotId,
    blocks: &[AutomationBlock],
    change: impl FnOnce(&mut ScheduledAction),
) -> anyhow::Result<Uuid> {
    let automation = NewAutomation {
        id: Uuid::now_v7(),
        content: AutomationContent {
            name: "Morning summary".to_owned(),
            prompt: "Summarize new mail.".to_owned(),
            trigger: InstalledTrigger::Schedule {
                cron: "0 0 8 * * *".to_owned(),
                timezone: chrono_tz::UTC,
            },
        },
        connections: BTreeSet::new(),
        blocks: BTreeSet::from_iter(blocks.iter().copied()),
    };
    let mut routine = new_routine(&owner(), bot_id, &automation)?;
    change(&mut routine);
    let saved = routine_repo(pool).create_action(routine, None).await?;
    Ok(saved.id.expect("a saved routine has an id"))
}

/// Not encryption: this test only follows what is stored and removed.
struct PlainCipher;

#[async_trait::async_trait]
impl LoginCipher for PlainCipher {
    async fn seal(&self, _: BotId, _: &Site, login: &LoginSecret) -> Result<SealedLogin, Report> {
        Ok(SealedLogin {
            encryption_version: 1,
            ciphertext: login.expose().to_vec(),
            encrypted_data_key: vec![1],
            nonce: vec![1],
            kms_key_id: "test-key".to_owned(),
        })
    }

    async fn open(&self, _: BotId, _: &Site, sealed: &SealedLogin) -> Result<LoginSecret, Report> {
        Ok(LoginSecret::new(sealed.ciphertext.clone()))
    }
}

struct NobodyCalled;

#[async_trait::async_trait]
impl BrowserNotices for NobodyCalled {
    async fn ready_to_start(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: &Site,
        _: &str,
    ) -> Result<(), Report> {
        unreachable!("no protected site is visited")
    }

    async fn takeover_wanted(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: &Site,
        _: TakeoverAsk<'_>,
    ) -> Result<(), Report> {
        unreachable!("no bot asks for help")
    }

    async fn sign_in_needed(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: &Site,
        _: &str,
    ) -> Result<(), Report> {
        unreachable!("no bot waits for a sign-in")
    }
}

/// Browsers that can't be closed the first time, and keep whose they were.
#[derive(Default)]
struct SlowToClose(std::sync::Mutex<Vec<BotId>>);

#[async_trait::async_trait]
impl OpenBrowsers for SlowToClose {
    async fn close_all(&self, bot: BotId) -> Result<(), Report> {
        let mut asked = self.0.lock().unwrap();
        asked.push(bot);
        if asked.len() == 1 {
            return Err(rootcause::report!("the browser service is down").into_dynamic());
        }
        Ok(())
    }
}

/// A pause holds even when a browser can't be closed yet; a deletion isn't
/// over before every browser is.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn pausing_and_deleting_a_bot_close_its_browsers(pool: PgPool) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    let [bot, _] = BOTS;
    let paused = Arc::new(SlowToClose::default());
    let changes = bot_changes_closing(&pool, Arc::new(NoSessions), Some(paused.clone()));
    changes
        .lifecycle
        .pause(owner(), BotCaller::Owner, bot)
        .await?;
    assert_eq!(*paused.0.lock().unwrap(), [bot]);

    changes
        .lifecycle
        .delete(owner(), BotCaller::Owner, bot)
        .await?;
    let asked = paused.0.lock().unwrap();
    assert!(asked.len() >= 3 && asked.iter().all(|closed| *closed == bot));
    Ok(())
}

fn browser_of(pool: &PgPool, bot: BotId) -> BotBrowser<PgBrowserAccess> {
    let access = Arc::new(BrowserAccess::new(
        PgBrowserAccess::new(pool.clone()),
        rox_hosts().unwrap(),
    ));
    BotBrowser {
        bot,
        logins: BrowserLogins::new(access.clone(), Arc::new(PlainCipher)),
        access,
        notices: Arc::new(NobodyCalled),
        connected_services: Vec::new(),
    }
}

fn in_person() -> Caller {
    Caller {
        user: owner(),
        is_program: false,
    }
}

/// The owner adds `site` and signs in to it, with a cookie that holds its name.
async fn sign_in(browser: &BotBrowser<PgBrowserAccess>, site: &str) -> anyhow::Result<()> {
    browser
        .access
        .add_site(&in_person(), browser.bot, site)
        .await?;
    let login = LoginState {
        cookies: vec![LoginCookie {
            name: "sid".to_owned(),
            value: site.to_owned(),
            domain: site.to_owned(),
            path: "/".to_owned(),
            expires_at_secs: None,
            http_only: true,
            secure: true,
            same_site: None,
        }],
        storage: Vec::new(),
    };
    let visit = Visit {
        host: site,
        browser_session_id: Some("browser-1"),
        revision: 0,
    };
    browser
        .save_login(visit, &login)
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))
}

async fn stored(pool: &PgPool, id: Uuid) -> anyhow::Result<(bool, BotRoutine)> {
    let routine = routine_repo(pool)
        .get_action(&id)
        .await?
        .expect("the routine");
    Ok((routine.enabled, routine.bot.expect("a bot's routine")))
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_pause_holds_a_bots_routines_and_ending_it_lifts_nothing_else(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    let changes = bot_changes(&pool);
    let [paused, other] = BOTS;
    let ready = save_routine(&pool, paused, &[], |routine| routine.enabled = true).await?;
    let untried = save_routine(&pool, paused, &[AutomationBlock::AwaitingDryRun], |_| {}).await?;
    let others = save_routine(&pool, other, &[], |routine| routine.enabled = true).await?;
    let due = async || -> anyhow::Result<Vec<Uuid>> {
        let due = routine_repo(&pool).get_next_unclaimed_actions(10).await?;
        Ok(due.into_iter().filter_map(|routine| routine.id).collect())
    };

    for _ in 0..2 {
        changes
            .lifecycle
            .pause(owner(), BotCaller::Owner, paused)
            .await?;
    }
    assert_eq!(due().await?, [others]);
    assert_eq!(
        stored(&pool, untried).await?.1.block_reasons,
        [BlockReason::AwaitingDryRun, BlockReason::BotPaused]
    );

    for _ in 0..2 {
        changes
            .lifecycle
            .resume(owner(), BotCaller::Owner, paused)
            .await?;
    }
    let due = due().await?;
    assert!(due.contains(&ready) && !due.contains(&untried), "{due:?}");
    let (enabled, bot) = stored(&pool, untried).await?;
    assert_eq!(bot.block_reasons, [BlockReason::AwaitingDryRun]);
    assert!(!enabled);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn deleting_a_bot_removes_what_it_kept_and_nothing_of_its_owners(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    sqlx::query!(
        "INSERT INTO memory (id, user_id, memory) VALUES ($1, $2, 'Lives in Moscow.')",
        Uuid::now_v7(),
        OWNER,
    )
    .execute(&pool)
    .await?;
    let changes = bot_changes(&pool);
    let memory = PgMemoryRepo::new(pool.clone());
    let skills = PgBotSkillSets::new(pool.clone());
    let skill_id = Uuid::from_u128(1);
    let initiatives = PgInitiatives::new(pool.clone());
    for bot_id in BOTS {
        initiatives.set_enabled(&owner(), bot_id, true).await?;
        initiatives
            .proposed(bot_id, "1. Answer Bea.", chrono::Utc::now())
            .await?;
        memory
            .add_bot_entry(&owner(), bot_id, "Reads mail at nine.", None)
            .await
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
        skills.set(bot_id, skill_id, false).await?;
        for _ in 0..3 {
            save_routine(&pool, bot_id, &[], |routine| routine.enabled = true).await?;
        }
        for site in ["one.example.com", "two.example.com"] {
            sign_in(&browser_of(&pool, bot_id), site).await?;
        }
        sqlx::query!(
            "INSERT INTO ai_usage (id, feature, user_id, model, input_tokens, output_tokens, bot_id)
             VALUES ($1, 'chat', $2, 'test', 1, 1, $3)",
            Uuid::now_v7(),
            OWNER,
            bot_id.as_uuid(),
        )
        .execute(&pool)
        .await?;
    }

    let [deleted, kept] = BOTS;
    let open_browser = browser_of(&pool, deleted);
    let opened = open_browser.for_new_session().await.unwrap();
    assert_eq!(opened.logins.len(), 2);
    for _ in 0..2 {
        changes
            .lifecycle
            .delete(owner(), BotCaller::Owner, deleted)
            .await?;
    }

    // A browser that is still open stops, and can't bring a login back.
    let visit = Visit {
        host: "one.example.com",
        browser_session_id: Some("browser-1"),
        revision: opened.revision,
    };
    let step = open_browser.check(visit).await;
    assert_eq!(step.unwrap_err().code, ACCESS_CHANGED);
    let late = open_browser.save_login(visit, &opened.logins[0]).await;
    assert_eq!(late.unwrap_err().code, ACCESS_CHANGED);

    let due = routine_repo(&pool).get_next_unclaimed_actions(10).await?;
    assert_eq!(due.len(), 3);
    for routine in due {
        assert_eq!(routine.bot.expect("a bot's routine").bot_id, kept);
    }

    for (bot_id, entries, routines) in [(deleted, 0, 0), (kept, 1, 3)] {
        let browser = sqlx::query!(
            r#"
            SELECT (SELECT count(*) FROM bot_browser_sites WHERE bot_id = $1) AS "sites!",
                   (SELECT count(*) FROM bot_browser_logins WHERE bot_id = $1) AS "logins!"
            "#,
            bot_id.as_uuid(),
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(
            (browser.sites, browser.logins),
            (entries * 2, entries * 2),
            "{bot_id}"
        );
        let left = sqlx::query!(
            r#"
            SELECT (SELECT count(*) FROM scheduled_action WHERE bot_id = $1) AS "routines!",
                   (SELECT count(*) FROM bot_memory_entries WHERE bot_id = $1) AS "memory!",
                   (SELECT count(*) FROM ai_usage WHERE bot_id = $1) AS "usage!"
            "#,
            bot_id.as_uuid(),
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(
            (left.memory, left.routines),
            (entries, routines),
            "{bot_id}"
        );
        assert_eq!(left.usage, 1, "{bot_id}");
        let proposed = initiatives.last_proposal(bot_id).await?;
        assert_eq!(proposed.is_some(), bot_id == kept, "{bot_id}");
        assert_eq!(skills.entries(bot_id).await?.len() as i64, entries);
    }
    let shared = sqlx::query_scalar!("SELECT memory FROM memory WHERE user_id = $1", OWNER)
        .fetch_one(&pool)
        .await?;
    assert_eq!(shared, "Lives in Moscow.");
    Ok(())
}

/// The browser package asks the bot's own rules: its sites become the
/// session's address patterns, Rox is refused before them, and another bot of
/// the same owner is not signed in.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bots_browser_follows_its_owners_list(pool: PgPool) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    let [bot_id, other] = BOTS;
    let (browser, sibling) = (browser_of(&pool, bot_id), browser_of(&pool, other));
    sign_in(&browser, "example.com").await?;
    sibling
        .access
        .add_site(&in_person(), other, "example.com")
        .await?;

    let opened = browser.for_new_session().await.unwrap();
    assert_eq!(opened.allowed_hosts, ["example.com", "*.example.com"]);
    assert_eq!(opened.logins[0].cookies[0].value, "example.com");
    let siblings = sibling.for_new_session().await.unwrap();
    assert_eq!(siblings.allowed_hosts, opened.allowed_hosts);
    assert!(siblings.logins.is_empty());

    let rox = service_urls::AppServiceUrl::new()?.to_string();
    let rox = service_urls::Url::parse(&rox)?;
    let step = async |host: &str, revision| {
        let visit = Visit {
            host,
            browser_session_id: Some("browser-1"),
            revision,
        };
        browser.check(visit).await.map_err(|error| error.code)
    };
    assert_eq!(step("mail.example.com", opened.revision).await, Ok(()));
    assert_eq!(
        step("example.org", opened.revision).await,
        Err("host_not_allowed")
    );
    assert!(
        step(rox.host_str().unwrap(), opened.revision)
            .await
            .is_err()
    );

    browser
        .access
        .revoke_login(&in_person(), bot_id, "example.com")
        .await?;
    assert_eq!(
        step("example.com", opened.revision).await,
        Err(ACCESS_CHANGED)
    );
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn what_a_program_proposes_is_made_when_the_owner_applies_it(
    pool: PgPool,
) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    let changes = bot_changes(&pool);
    let [bot_id, other] = BOTS;
    let routine_id =
        save_routine(&pool, bot_id, &[AutomationBlock::AwaitingDryRun], |_| {}).await?;
    let skill_id = system_skills::catch_me_up::SKILL.id();
    let skills = PgBotSkillSets::new(pool.clone());
    skills.set(bot_id, skill_id, false).await?;
    let propose = |request| {
        changes
            .proposals
            .propose(owner(), Some(bot_id), bot_id, request)
    };
    let apply = |id| changes.proposals.apply(owner(), BotCaller::Owner, id);

    let requests = [
        ProposeBotChangeRequest::EnableSkill { skill_id },
        ProposeBotChangeRequest::SetRoutinePriority {
            routine_id,
            priority: BotRoutinePriority::Important,
        },
    ];
    for request in requests {
        let proposal = propose(request).await?;
        assert_eq!(proposal.proposed_by, Some(bot_id));
        assert!(proposal.subject.is_some());
        let program = BotCaller::Program {
            bot_id: Some(bot_id),
        };
        assert!(matches!(
            changes.proposals.apply(owner(), program, proposal.id).await,
            Err(BotError::OwnerOnly(_))
        ));
        for _ in 0..2 {
            assert_eq!(apply(proposal.id).await?.status, ProposalStatus::Applied);
        }
    }

    assert!(skills.turned_off(bot_id).await?.is_empty());
    assert_eq!(
        stored(&pool, routine_id).await?.1.priority,
        RoutinePriority::Important
    );

    // Applying does not get around trying the routine out; the proposal waits
    // until the owner did.
    let enable = propose(ProposeBotChangeRequest::EnableRoutine { routine_id }).await?;
    assert!(matches!(
        apply(enable.id).await,
        Err(BotError::BadRequest(_))
    ));
    assert!(!stored(&pool, routine_id).await?.0);
    PgBotRoutines::new(pool.clone())
        .clear_reason(
            &BlockScope::Routine(routine_id),
            BlockReason::AwaitingDryRun,
        )
        .await?;
    assert_eq!(apply(enable.id).await?.status, ProposalStatus::Applied);
    assert!(stored(&pool, routine_id).await?.0);

    let others = save_routine(&pool, other, &[], |_| {}).await?;
    assert!(matches!(
        propose(ProposeBotChangeRequest::EnableRoutine { routine_id: others }).await,
        Err(BotError::NotFound(_))
    ));
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approved_routine_is_held_to_the_rules_of_the_app(pool: PgPool) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    let changes = bot_changes(&pool);
    let [bot_id, _] = BOTS;
    let enable = async |routine_id| {
        let request = ProposeBotChangeRequest::EnableRoutine { routine_id };
        let proposal = changes
            .proposals
            .propose(owner(), None, bot_id, request)
            .await?;
        changes
            .proposals
            .apply(owner(), BotCaller::Owner, proposal.id)
            .await
    };

    let needs_app = save_routine(&pool, bot_id, &[], |routine| {
        routine.task["mcp_servers"] = json!([{ "app_slug": "notion", "server_name": "Notion" }]);
    })
    .await?;
    assert!(matches!(
        enable(needs_app).await,
        Err(BotError::BadRequest(message)) if message.contains("app")
    ));
    assert!(!stored(&pool, needs_app).await?.0);

    // The owner's plan allows so many active routines and no more.
    let mut refused = None;
    for _ in 0..100 {
        let routine = save_routine(&pool, bot_id, &[], |_| {}).await?;
        if let Err(error) = enable(routine).await {
            assert!(!stored(&pool, routine).await?.0);
            refused = Some(error);
            break;
        }
    }
    assert!(
        matches!(&refused, Some(BotError::BadRequest(message)) if message.contains("limit")),
        "{refused:?}"
    );
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_deletion_finishes_though_a_session_never_stops(pool: PgPool) -> anyhow::Result<()> {
    insert_owner_with_two_bots(&pool).await?;
    let [deleted, _] = BOTS;
    sqlx::query!(
        r#"INSERT INTO agent_session
               (id, owner_id, bot_id, model, harness, workspace, for_warming, turn_state)
           VALUES ($1, $2, $3, 'test', 'in-memory', '', false, 'running')"#,
        Uuid::now_v7(),
        OWNER,
        deleted.as_uuid(),
    )
    .execute(&pool)
    .await?;
    save_routine(&pool, deleted, &[], |_| {}).await?;
    let changes = bot_changes_with(&pool, Arc::new(NoRuntime));
    let began = async |ago: chrono::Duration| {
        sqlx::query!(
            "UPDATE bot_deletions SET started_at = $1",
            chrono::Utc::now() - ago
        )
        .execute(&pool)
        .await
    };

    // It may still stop: nothing is removed under a run that goes on.
    let refused = changes
        .lifecycle
        .delete(owner(), BotCaller::Owner, deleted)
        .await;
    assert!(refused.is_err());
    began(chrono::Duration::minutes(30)).await?;
    assert_eq!(changes.lifecycle.finish_deletions().await?, 0);

    began(chrono::Duration::hours(2)).await?;
    assert_eq!(changes.lifecycle.finish_deletions().await?, 1);
    let left = sqlx::query_scalar!(
        r#"SELECT count(*) AS "left!" FROM scheduled_action WHERE bot_id = $1"#,
        deleted.as_uuid(),
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(left, 0);
    Ok(())
}
