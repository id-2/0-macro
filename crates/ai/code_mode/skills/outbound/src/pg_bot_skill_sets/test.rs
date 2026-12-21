use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;

const OWNER: &str = "macro|owner@example.com";
const FIRST: Uuid = Uuid::from_u128(1);
const SECOND: Uuid = Uuid::from_u128(2);

/// A bot owned by [`OWNER`].
async fn insert_bot(pool: &PgPool, id: u128) -> anyhow::Result<BotId> {
    let id = Uuid::from_u128(id);
    sqlx::query!(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Agent', $2, true, $3)",
        id,
        format!("agent-{id}"),
        OWNER,
    )
    .execute(pool)
    .await?;
    Ok(BotId::new_from_uuid(id))
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn each_bot_has_its_own_entries_and_the_last_change_wins(pool: PgPool) -> anyhow::Result<()> {
    let bot = insert_bot(&pool, 10).await?;
    let other = insert_bot(&pool, 11).await?;
    let sets = PgBotSkillSets::new(pool);

    sets.set(bot, SECOND, true).await?;
    let first = sets.set(bot, FIRST, true).await?;
    let changed = sets.set(bot, FIRST, false).await?;
    sets.set(other, FIRST, true).await?;

    assert!(changed.updated_at > first.updated_at);
    let entries: Vec<(Uuid, bool)> = sets
        .entries(bot)
        .await?
        .into_iter()
        .map(|entry| (entry.skill_id, entry.enabled))
        .collect();
    assert_eq!(entries, [(FIRST, false), (SECOND, true)]);
    assert_eq!(sets.turned_off(bot).await?, HashSet::from([FIRST]));
    assert!(sets.turned_off(other).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_the_user_who_owns_a_live_bot_owns_it(pool: PgPool) -> anyhow::Result<()> {
    let bot = insert_bot(&pool, 10).await?;
    let sets = PgBotSkillSets::new(pool.clone());
    let owner = RoxUserIdStr::parse_from_str(OWNER)?;
    let stranger = RoxUserIdStr::parse_from_str("macro|stranger@example.com")?;

    assert!(sets.owns_bot(&owner, bot).await?);
    assert!(!sets.owns_bot(&stranger, bot).await?);

    sqlx::query!(
        "UPDATE bots SET deleted_at = now() WHERE id = $1",
        bot.as_uuid()
    )
    .execute(&pool)
    .await?;
    assert!(!sets.owns_bot(&owner, bot).await?);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn deleting_a_bots_entries_leaves_other_bots_alone(pool: PgPool) -> anyhow::Result<()> {
    let bot = insert_bot(&pool, 10).await?;
    let other = insert_bot(&pool, 11).await?;
    let sets = PgBotSkillSets::new(pool);
    sets.set(bot, FIRST, false).await?;
    sets.set(bot, SECOND, false).await?;
    sets.set(other, FIRST, false).await?;

    assert_eq!(sets.delete_all_for_bot(bot).await?, 2);
    assert_eq!(sets.delete_all_for_bot(bot).await?, 0);

    assert!(sets.entries(bot).await?.is_empty());
    assert_eq!(sets.entries(other).await?.len(), 1);
    Ok(())
}
