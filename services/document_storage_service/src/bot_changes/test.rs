use std::{collections::BTreeSet, future::Future, pin::Pin};

use agent_session_core::tool_actions::{SessionAction, SessionActionError, SessionActionResult};
use bot_id::BotId;
use bots_core::{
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
use extensions::domain::bot_template::{
    AutomationBlock, AutomationContent, InstalledTrigger, NewAutomation,
};
use harnesses_core::service::HarnessServiceImpl;
use harnesses_outbound::pg_harness_repo::PgHarnessRepo;
use hosted_runtimes_outbound::pg::PgComputerAgents;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_event_broker_core::NoopMacroEventBroker;
use scheduled_action_core::{
    block_reasons::{BlockReason, BlockScope, BotRoutine, BotRoutineRepo, RoutinePriority},
    event_rollout::EventRoutinesOn,
    models::ScheduledAction,
    ports::ScheduledActionRepo,
};
use scheduled_action_outbound::pg_bot_routines::PgBotRoutines;
use serde_json::json;
use skills_core::{
    model::{SkillDocumentMetadata, SkillError, SkillMatchType, SkillSummary},
    ports::{SkillLister, SkillReader, SkillSearcher},
    service::SkillServiceImpl,
};
use uuid::Uuid;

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

/// The owner has no skill documents, only the built-in skills.
#[derive(Clone)]
struct NoDocuments;

impl SkillSearcher for NoDocuments {
    async fn search_skills_by_name(
        &self,
        _: &RoxUserIdStr<'_>,
        _: &str,
        _: SkillMatchType,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        Ok(Vec::new())
    }
}

impl SkillLister for NoDocuments {
    async fn list_skills(
        &self,
        _: &RoxUserIdStr<'_>,
        _: u16,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        Ok(Vec::new())
    }
}

impl SkillReader for NoDocuments {
    async fn authorize(
        &self,
        _: &RoxUserIdStr<'_>,
        _: Uuid,
    ) -> Result<EntityAccessReceipt<ViewAccessLevel>, SkillError> {
        Err(SkillError::NotASkill)
    }

    async fn metadata(
        &self,
        _: &EntityAccessReceipt<ViewAccessLevel>,
    ) -> Result<SkillDocumentMetadata, SkillError> {
        Err(SkillError::NotASkill)
    }

    async fn descriptions(
        &self,
        _: &[Uuid],
    ) -> Result<std::collections::HashMap<Uuid, String>, SkillError> {
        Ok(std::collections::HashMap::new())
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

/// The bot routes' services as this process composes them, over its database.
fn bot_changes(pool: &PgPool) -> BotChanges {
    let bots: BotServiceImpl<_, _, _, UncheckedMcpApps> = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        HarnessServiceImpl::new(
            PgHarnessRepo::new(pool.clone()),
            PgComputerAgents::new(pool.clone()),
        ),
    );
    let skills = SkillServiceImpl::new(
        NoDocuments,
        NoDocuments,
        NoDocuments,
        Arc::new(PgBotSkillSets::new(pool.clone())),
    );
    let routines = approved_routines(
        pool,
        Arc::new(EntityAccessServiceImpl::new(PgAccessRepository::new(
            pool.clone(),
        ))),
        EventRoutinesOn,
        None::<Connectors>,
    );
    compose(pool, bots, Arc::new(skills), routines, Arc::new(NoSessions))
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
        blocks: BTreeSet::from_iter(blocks.iter().copied()),
    };
    let mut routine = new_routine(&owner(), bot_id, &automation)?;
    change(&mut routine);
    let saved = routine_repo(pool).create_action(routine, None).await?;
    Ok(saved.id.expect("a saved routine has an id"))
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
    for bot_id in BOTS {
        memory
            .add_bot_entry(&owner(), bot_id, "Reads mail at nine.", None)
            .await
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
        skills.set(bot_id, skill_id, false).await?;
        for _ in 0..3 {
            save_routine(&pool, bot_id, &[], |_| {}).await?;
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
    for _ in 0..2 {
        changes
            .lifecycle
            .delete(owner(), BotCaller::Owner, deleted)
            .await?;
    }

    for (bot_id, entries, routines) in [(deleted, 0, 0), (kept, 1, 3)] {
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
        assert_eq!(skills.entries(bot_id).await?.len() as i64, entries);
    }
    let shared = sqlx::query_scalar!("SELECT memory FROM memory WHERE user_id = $1", OWNER)
        .fetch_one(&pool)
        .await?;
    assert_eq!(shared, "Lives in Moscow.");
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
