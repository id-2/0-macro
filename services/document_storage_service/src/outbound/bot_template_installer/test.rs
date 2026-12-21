use std::{collections::BTreeMap, sync::Mutex};

use bots_core::service::{BotServiceImpl, UncheckedMcpApps};
use bots_outbound::pg_bots_repo::PgBotsRepo;
use connectors_outbound::composition::Connectors;
use extensions::domain::bot_template::{AutomationBlock, AutomationContent, InstalledTrigger};
use harnesses_core::service::HarnessServiceImpl;
use harnesses_outbound::pg_harness_repo::PgHarnessRepo;
use hosted_runtimes_outbound::pg::PgComputerAgents;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_event_broker_core::NoopMacroEventBroker;
use skills_outbound::pg_bot_skill_sets::PgBotSkillSets;
use sqlx::PgPool;

use super::*;

const OWNER: &str = "macro|bot-owner@example.com";
const SKILL: Uuid = Uuid::from_u128(1);
const NEW_SKILL: Uuid = Uuid::from_u128(2);

type Bots = BotServiceImpl<
    PgBotsRepo,
    NoopMacroEventBroker,
    HarnessServiceImpl<PgHarnessRepo, PgComputerAgents>,
    UncheckedMcpApps,
>;
type Installer = BotServicesInstaller<Bots, Connectors>;

/// Routines in memory; `fail` refuses every write.
#[derive(Default)]
struct Automations {
    stored: Mutex<BTreeMap<Uuid, AutomationContent>>,
    fail: bool,
}

#[async_trait::async_trait]
impl BotAutomations for Automations {
    fn available(&self) -> bool {
        true
    }

    async fn write(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        automations: &[NewAutomation],
    ) -> Result<(), PortError> {
        if self.fail {
            return Err(PortError::new(NoAutomations));
        }
        self.stored.lock().unwrap().extend(
            automations
                .iter()
                .map(|automation| (automation.id, automation.content.clone())),
        );
        Ok(())
    }

    async fn list(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
    ) -> Result<BTreeMap<Uuid, AutomationContent>, PortError> {
        Ok(self.stored.lock().unwrap().clone())
    }
}

fn installer(pool: &PgPool, automations: impl BotAutomations) -> Installer {
    let bots = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        HarnessServiceImpl::new(
            PgHarnessRepo::new(pool.clone()),
            PgComputerAgents::new(pool.clone()),
        ),
    );
    BotServicesInstaller::new(
        bots,
        Arc::new(PgBotSkillSets::new(pool.clone())),
        None,
        Arc::new(automations),
    )
}

fn owner() -> UserId {
    UserId::new(OWNER)
}

fn new_bot(handle: &str) -> NewBot {
    NewBot {
        id: Uuid::now_v7(),
        name: "Помощник по почте".to_owned(),
        handle: handle.to_owned(),
        description: "Разбирает новую почту.".to_owned(),
        avatar: "data:image/png;base64,iVBORw0KGgo=".to_owned(),
        instructions: "Sort new mail.".to_owned(),
        skills: BTreeSet::from([SKILL]),
        automations: Vec::new(),
    }
}

fn automation() -> NewAutomation {
    NewAutomation {
        id: Uuid::now_v7(),
        content: AutomationContent {
            name: "Утренняя сводка".to_owned(),
            prompt: "Summarize new mail.".to_owned(),
            trigger: InstalledTrigger::Schedule {
                cron: "0 0 8 * * *".to_owned(),
                timezone: "Europe/Moscow".parse().unwrap(),
            },
        },
        blocks: BTreeSet::from([AutomationBlock::AwaitingDryRun]),
    }
}

async fn insert_owner(pool: &PgPool) {
    let rox_user_id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, 'cus_owner')",
        rox_user_id,
        "bot-owner@example.com"
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
        OWNER,
        "bot-owner@example.com",
        rox_user_id
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn live_bots(pool: &PgPool) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM bots WHERE owner_user_id = $1 AND deleted_at IS NULL"#,
        OWNER
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_created_bot_reads_back_as_it_was_given(pool: PgPool) {
    insert_owner(&pool).await;
    let installer = installer(&pool, Automations::default());
    let bot = NewBot {
        automations: vec![automation()],
        ..new_bot("inbox")
    };

    let created = installer.create(&owner(), &bot).await.unwrap();

    let contents = installer
        .contents(&owner(), created.bot_id)
        .await
        .unwrap()
        .expect("the bot");
    assert_eq!(contents.instructions, bot.instructions);
    assert_eq!(contents.skills, bot.skills);
    assert_eq!(
        contents.automations[&bot.automations[0].id],
        bot.automations[0].content
    );

    let changes = BotChanges {
        instructions: Some("Sort new mail by sender.".to_owned()),
        skills: Some(BTreeSet::from([NEW_SKILL])),
        automations: Vec::new(),
    };
    installer
        .update(&owner(), created.bot_id, &changes)
        .await
        .unwrap();
    let updated = installer
        .contents(&owner(), created.bot_id)
        .await
        .unwrap()
        .expect("the bot");
    assert_eq!(updated.instructions, "Sort new mail by sender.");
    assert_eq!(updated.skills, BTreeSet::from([NEW_SKILL]));

    for _ in 0..2 {
        installer.discard(&owner(), created.bot_id).await.unwrap();
    }
    let gone = installer.contents(&owner(), created.bot_id).await.unwrap();
    assert_eq!(gone, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn taken_handles_and_the_limit_are_told_apart(pool: PgPool) {
    insert_owner(&pool).await;
    let installer = installer(&pool, AutomationsUnavailable);
    installer.create(&owner(), &new_bot("inbox")).await.unwrap();
    for taken in ["inbox", bot_id::ROX_AI_HANDLE] {
        let refused = installer.create(&owner(), &new_bot(taken)).await;
        assert!(
            matches!(refused, Err(CreateBotError::HandleTaken)),
            "{taken}: {refused:?}"
        );
    }

    for number in 2..=6 {
        assert!(installer.has_room(&owner()).await.unwrap());
        installer
            .create(&owner(), &new_bot(&format!("inbox-{number}")))
            .await
            .unwrap();
    }
    assert!(!installer.has_room(&owner()).await.unwrap());
    let refused = installer.create(&owner(), &new_bot("inbox-7")).await;
    assert!(matches!(refused, Err(CreateBotError::LimitReached)));
    assert_eq!(live_bots(&pool).await, 6);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bot_without_its_automations_is_not_left_behind(pool: PgPool) {
    insert_owner(&pool).await;
    let bot = NewBot {
        automations: vec![automation()],
        ..new_bot("inbox")
    };

    let unavailable = installer(&pool, AutomationsUnavailable);
    let failing = installer(
        &pool,
        Automations {
            fail: true,
            ..Automations::default()
        },
    );
    for installer in [unavailable, failing] {
        let refused = installer.create(&owner(), &bot).await;
        assert!(matches!(refused, Err(CreateBotError::Port(_))));
        assert_eq!(live_bots(&pool).await, 0);
    }
}
