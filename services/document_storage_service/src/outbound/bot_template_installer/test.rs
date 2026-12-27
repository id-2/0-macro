use std::{collections::BTreeMap, sync::Mutex};

use bots_core::service::{BotServiceImpl, UncheckedMcpApps};
use bots_outbound::pg_bots_repo::PgBotsRepo;
use connectors_outbound::composition::Connectors;
use extensions::domain::bot_template::{
    AutomationBlock, AutomationContent, InstalledTrigger, NewAutomation,
};
use harnesses_core::service::HarnessServiceImpl;
use harnesses_outbound::pg_harness_repo::PgHarnessRepo;
use hosted_runtimes_outbound::pg::PgComputerAgents;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_event_broker_core::NoopMacroEventBroker;
use scheduled_action_core::{
    block_reasons::{BlockReason, BlockScope, BotRoutineRepo},
    ports::ScheduledActionRepo,
};
use scheduled_action_outbound::pg_bot_routines::PgBotRoutines;
use skills_outbound::pg_bot_skill_sets::PgBotSkillSets;
use sqlx::PgPool;

use super::*;
use crate::outbound::{
    bot_automations::RoutineAutomations,
    bot_routines::{RoutineRepo, routine_repo},
};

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

/// A routine service that is down.
struct NoRoutines;

#[async_trait::async_trait]
impl BotAutomations for NoRoutines {
    async fn write(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        automations: &[NewAutomation],
    ) -> Result<(), PortError> {
        if automations.is_empty() {
            return Ok(());
        }
        Err(PortError::new(ServiceFailed("writing a routine")))
    }

    async fn list(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
    ) -> Result<BTreeMap<Uuid, AutomationContent>, PortError> {
        Err(PortError::new(ServiceFailed("listing routines")))
    }
}

/// The bots whose chats were opened.
#[derive(Clone, Default)]
struct Chats(Arc<Mutex<BTreeSet<Uuid>>>);

#[async_trait::async_trait]
impl BotChats for Chats {
    async fn open_pinned_chat(
        &self,
        user_id: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> anyhow::Result<()> {
        assert_eq!(user_id.as_ref(), OWNER);
        self.0.lock().unwrap().insert(bot_id.as_uuid());
        Ok(())
    }
}

fn routines(pool: &PgPool) -> RoutineAutomations<RoutineRepo> {
    RoutineAutomations::new(
        routine_repo(pool),
        Arc::new(PgBotRoutines::new(pool.clone())),
    )
}

fn installer(pool: &PgPool, automations: impl BotAutomations) -> Installer {
    installer_with_chats(pool, automations, Chats::default())
}

fn installer_with_chats(
    pool: &PgPool,
    automations: impl BotAutomations,
    chats: Chats,
) -> Installer {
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
        Arc::new(chats),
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

/// Runs when mail arrives, through an app the owner has not connected.
fn mail_automation() -> NewAutomation {
    NewAutomation {
        id: Uuid::now_v7(),
        content: AutomationContent {
            name: "Новая почта".to_owned(),
            prompt: "Sort the message.".to_owned(),
            trigger: InstalledTrigger::Events {
                filters: serde_json::json!({ "events": ["email.message_received"] }),
            },
        },
        connections: BTreeSet::from(["gmail".to_owned()]),
        blocks: BTreeSet::from([
            AutomationBlock::AwaitingDryRun,
            AutomationBlock::MissingConnection,
        ]),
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
        connections: BTreeSet::new(),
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
    let installer = installer(&pool, routines(&pool));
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
    let installer = installer(&pool, NoRoutines);
    installer.create(&owner(), &new_bot("inbox")).await.unwrap();
    for taken in ["inbox", bot_id::ROX_AI_HANDLE, bot_id::ROX_AI_LEGACY_HANDLE] {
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

    let refused = installer(&pool, NoRoutines).create(&owner(), &bot).await;

    assert!(matches!(refused, Err(CreateBotError::Port(_))));
    assert_eq!(live_bots(&pool).await, 0);
}

/// Every automation arrives switched off and waiting to be tried out, and the
/// install can be repeated, as after an answer that was lost.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_template_with_two_automations_is_installed_once_with_both_held(pool: PgPool) {
    insert_owner(&pool).await;
    let chats = Chats::default();
    let installer = installer_with_chats(&pool, routines(&pool), chats.clone());
    let bot = NewBot {
        automations: vec![automation(), mail_automation()],
        ..new_bot("inbox")
    };

    for _ in 0..2 {
        let created = installer.create(&owner(), &bot).await.unwrap();
        assert_eq!(created.bot_id, bot.id);
    }

    assert_eq!(live_bots(&pool).await, 1);
    assert_eq!(*chats.0.lock().unwrap(), BTreeSet::from([bot.id]));
    let owned = routine_repo(&pool)
        .get_owned_actions(&person(&owner()).unwrap())
        .await
        .unwrap();
    assert_eq!(owned.len(), 2);
    for (automation, reasons) in bot.automations.iter().zip([
        vec![BlockReason::AwaitingDryRun],
        vec![BlockReason::AwaitingDryRun, BlockReason::MissingConnection],
    ]) {
        let routine = owned
            .iter()
            .find(|routine| routine.id == Some(automation.id))
            .expect("a routine under the automation's id");
        let binding = routine.bot.as_ref().expect("the bot's routine");
        assert_eq!(binding.bot_id.as_uuid(), bot.id);
        assert_eq!(binding.block_reasons, reasons);
        assert!(!routine.enabled);
        let program = routine_program::RoutineProgram::from_task(&routine.task).unwrap();
        let required: BTreeSet<String> = program
            .mcp_servers
            .into_iter()
            .map(|app| app.app_slug)
            .collect();
        assert_eq!(required, automation.connections);
    }
    let contents = installer.contents(&owner(), bot.id).await.unwrap().unwrap();
    for automation in &bot.automations {
        assert_eq!(contents.automations[&automation.id], automation.content);
    }
}

/// A new version of an automation has to be tried out again, even if its
/// owner had the old one running.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_replaced_automation_is_switched_off_and_held_again(pool: PgPool) {
    insert_owner(&pool).await;
    let installer = installer(&pool, routines(&pool));
    let mut automation = automation();
    let bot = NewBot {
        automations: vec![automation.clone()],
        ..new_bot("inbox")
    };
    installer.create(&owner(), &bot).await.unwrap();
    let repo = routine_repo(&pool);
    PgBotRoutines::new(pool.clone())
        .clear_reason(
            &BlockScope::Routine(automation.id),
            BlockReason::AwaitingDryRun,
        )
        .await
        .unwrap();
    let mut running = repo.get_action(&automation.id).await.unwrap().unwrap();
    running.enabled = true;
    running.configuration_revision = running.configuration_revision.next().unwrap();
    repo.update_action(running, None, None).await.unwrap();

    automation.content.prompt = "Summarize new mail by sender.".to_owned();
    let changes = BotChanges {
        automations: vec![automation.clone()],
        ..BotChanges::default()
    };
    for _ in 0..2 {
        installer.update(&owner(), bot.id, &changes).await.unwrap();
    }

    let replaced = repo.get_action(&automation.id).await.unwrap().unwrap();
    assert!(!replaced.enabled);
    assert_eq!(
        replaced.bot.unwrap().block_reasons,
        [BlockReason::AwaitingDryRun]
    );
    let contents = installer.contents(&owner(), bot.id).await.unwrap().unwrap();
    assert_eq!(contents.automations[&automation.id], automation.content);
}
