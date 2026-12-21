use crate::pg_side_effect_context::PgChannelSideEffectContext;
use channels_core::ThreadId;
use channels_core::models::BotId;
use channels_core::ports::ChannelSideEffectContext;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};
use uuid::Uuid;

const USER_A: &str = "macro|user-a@test.com";
const USER_B: &str = "macro|user-b@test.com";
const USER_C: &str = "macro|user-c@test.com";
const USER_E: &str = "macro|user-e@test.com";
const LEFT_USER: &str = "macro|left-user@test.com";

#[sqlx::test(
    fixtures(path = "../../../fixtures", scripts("channels_repo")),
    migrator = "ROX_DB_MIGRATIONS"
)]
async fn thread_notification_context_excludes_departed_senders(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let ctx = PgChannelSideEffectContext::new(pool);
    // ch3 thread parent (msg id 0x..31) was authored by an active participant,
    // while its only reply was authored by a participant who has since left.
    let parent = Uuid::from_u128(0x00000000_0000_0000_0000_000000000031);
    let context = ctx
        .get_thread_notification_context(ThreadId::from_uuid(parent))
        .await?;

    let ids: Vec<&str> = context.participants.iter().map(|p| p.as_ref()).collect();
    assert!(
        ids.contains(&USER_A),
        "active thread participant should be a notification recipient"
    );
    assert!(
        !ids.contains(&LEFT_USER),
        "departed sender must not be a thread notification recipient"
    );
    Ok(())
}

#[sqlx::test(
    fixtures(path = "../../../fixtures", scripts("channels_repo")),
    migrator = "ROX_DB_MIGRATIONS"
)]
async fn thread_notification_context_excludes_deleted_messages(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let ctx = PgChannelSideEffectContext::new(pool);
    // ch4 thread t41 (msg id 0x..41): user-b rooted it and user-c replied. user-e
    // only appears in soft-deleted replies: one they authored, and one from
    // user-b that @-mentioned them (whose mention row still exists). Neither may
    // keep notifying user-e about later replies.
    let parent = Uuid::from_u128(0x00000000_0000_0000_0000_000000000041);
    let context = ctx
        .get_thread_notification_context(ThreadId::from_uuid(parent))
        .await?;

    let ids: Vec<&str> = context.participants.iter().map(|p| p.as_ref()).collect();
    assert!(
        ids.contains(&USER_B) && ids.contains(&USER_C),
        "senders of live thread messages should be notification recipients"
    );
    assert!(
        !ids.contains(&USER_E),
        "a user who only sent, or was only mentioned in, deleted replies must not be a recipient"
    );
    assert!(
        !ids.contains(&LEFT_USER),
        "departed sender must not be a thread notification recipient"
    );
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_direct_agent_conversation_is_an_agent_dm(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let agent_dm = Uuid::from_u128(0xd1);
    let shared = Uuid::from_u128(0xd2);
    let people_dm = Uuid::from_u128(0xd3);
    sqlx::query!(
        "INSERT INTO comms_channels (id, channel_type, owner_id)
         VALUES ($1, 'direct_message', $4), ($2, 'private', $4), ($3, 'direct_message', $4)",
        agent_dm,
        shared,
        people_dm,
        USER_A,
    )
    .execute(&pool)
    .await?;
    sqlx::query!(
        "INSERT INTO comms_channel_agents (channel_id, bot_id, kind, user_id)
         VALUES ($1, $3, 'direct', $4), ($2, $3, 'member', NULL)",
        agent_dm,
        shared,
        Uuid::from_u128(0xb0),
        USER_A,
    )
    .execute(&pool)
    .await?;
    let ctx = PgChannelSideEffectContext::new(pool);

    assert!(ctx.is_agent_dm(agent_dm).await?);
    assert!(
        !ctx.is_agent_dm(shared).await?,
        "an agent that is a member of a shared channel does not make it an agent DM"
    );
    assert!(!ctx.is_agent_dm(people_dm).await?);
    Ok(())
}

#[sqlx::test(
    fixtures(path = "../../../fixtures", scripts("channels_repo")),
    migrator = "ROX_DB_MIGRATIONS"
)]
async fn only_a_personal_bot_is_named_after_its_owner(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let personal = Uuid::from_u128(0xb1);
    let in_cursor = Uuid::from_u128(0xb2);
    let nameless = Uuid::from_u128(0xb3);
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user_info (rox_user_id, first_name, last_name) VALUES
            ('aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa', 'Ada', 'Lovelace'),
            ('bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb', 'N/A', 'N/A');
        "#,
    )
    .execute(&pool)
    .await?;
    for (bot, owner, harness) in [
        (personal, "macro|team-owner-a@test.com", "in-memory"),
        (in_cursor, "macro|team-owner-a@test.com", "cursor"),
        (nameless, "macro|team-owner-b@test.com", "in-memory"),
    ] {
        sqlx::query!(
            "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
             VALUES ($1, 'owned', 'Assistant', $2, true, $3)",
            bot,
            format!("assistant-{bot}"),
            owner,
        )
        .execute(&pool)
        .await?;
        sqlx::query!(
            "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding)
             VALUES ($1, '', $2, 'test/model', 'all', false)",
            bot,
            harness,
        )
        .execute(&pool)
        .await?;
    }
    let ctx = PgChannelSideEffectContext::new(pool);

    let mut names = Vec::new();
    for bot in [personal, in_cursor, nameless] {
        names.push(
            ctx.personal_bot_owner_name(BotId::new_from_uuid(bot))
                .await?,
        );
    }
    assert_eq!(names, vec![Some("Ada Lovelace".to_string()), None, None]);
    Ok(())
}
