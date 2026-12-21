use memory_core::models::BotMemoryEntry;
use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;

const OWNER: &str = "macro|bot-owner@example.com";

/// Every domain that keeps something for a bot must leave nothing behind, and
/// running the cleanup again must be fine.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn cleanup_removes_only_the_deleted_bots_data(pool: PgPool) -> anyhow::Result<()> {
    let owner = RoxUserIdStr::try_from(OWNER.to_owned())?;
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
    .execute(&pool)
    .await?;
    let bot = |suffix: u128| BotId::new_from_uuid(Uuid::from_u128(suffix));
    let (deleted, kept) = (bot(0xb001), bot(0xb002));
    let memory = PgMemoryRepo::new(pool.clone());
    let skills = PgBotSkillSets::new(pool.clone());
    let skill_id = Uuid::from_u128(1);
    for bot_id in [deleted, kept] {
        memory
            .add_bot_entry(&owner, bot_id, "Reads mail at nine.", None)
            .await
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
        skills.set(bot_id, skill_id, false).await?;
    }

    let steps: [Box<dyn BotCleanupStep>; 2] = [
        Box::new(BotMemoryCleanup(PgMemoryRepo::new(pool.clone()))),
        Box::new(BotSkillCleanup(Arc::new(PgBotSkillSets::new(pool.clone())))),
    ];
    for _ in 0..2 {
        for step in &steps {
            step.run(&owner, deleted).await?;
        }
    }

    for (bot_id, left) in [(deleted, 0), (kept, 1)] {
        let entries: Vec<BotMemoryEntry> = memory
            .bot_entries(&owner, bot_id)
            .await
            .map_err(|error| anyhow::anyhow!("{error:?}"))?
            .expect("a live bot has a memory");
        assert_eq!(entries.len(), left);
        assert_eq!(skills.entries(bot_id).await?.len(), left);
    }
    Ok(())
}
