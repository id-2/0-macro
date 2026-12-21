use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;

fn user(id: &'static str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap()
}

/// Two users; the first owns agents A and B.
async fn seed(pool: &PgPool) -> (PgMemoryRepo, RoxUserIdStr<'static>, RoxUserIdStr<'static>) {
    for name in ["owner", "stranger"] {
        sqlx::query!(
            r#"WITH created AS (
            INSERT INTO rox_user (id, username, email, stripe_customer_id)
            VALUES ($1, $2, $2, $2) RETURNING id
        ) INSERT INTO "User" (id, email, rox_user_id)
        SELECT 'macro|' || $2, $2, id FROM created"#,
            rox_uuid::generate_uuid_v7(),
            format!("{name}@example.com")
        )
        .execute(pool)
        .await
        .unwrap();
    }
    for (bot, handle) in [(BotId::TEST_A, "a"), (BotId::TEST_B, "b")] {
        sqlx::query!(
            "INSERT INTO bots (id, kind, owner_user_id, name, handle)
             VALUES ($1, 'owned', 'macro|owner@example.com', $2, $2)",
            bot.as_uuid(),
            handle
        )
        .execute(pool)
        .await
        .unwrap();
    }
    (
        PgMemoryRepo::new(pool.clone()),
        user("macro|owner@example.com"),
        user("macro|stranger@example.com"),
    )
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn entries_belong_to_one_agent_and_its_owner(pool: PgPool) {
    let (repo, owner, stranger) = seed(&pool).await;
    let session = rox_uuid::generate_uuid_v7();
    let entry = repo
        .add_bot_entry(&owner, BotId::TEST_A, "Reports on Fridays", Some(session))
        .await
        .unwrap();
    assert_eq!(entry.source_session_id, Some(session));

    assert_eq!(
        repo.bot_entries(&owner, BotId::TEST_A).await.unwrap(),
        Some(vec![entry.clone()])
    );
    assert_eq!(
        repo.bot_entries(&owner, BotId::TEST_B).await.unwrap(),
        Some(vec![])
    );
    assert_eq!(
        repo.bot_entries(&stranger, BotId::TEST_A).await.unwrap(),
        None
    );
    assert!(matches!(
        repo.add_bot_entry(&stranger, BotId::TEST_A, "Planted", None)
            .await,
        Err(MemoryError::NoBotMemory)
    ));
    // The built-in agent is nobody's own, so it has no memory either.
    assert_eq!(
        repo.bot_entries(&owner, bot_id::ROX_NEW_BOT_ID)
            .await
            .unwrap(),
        None
    );

    for (user, bot) in [(&owner, Some(BotId::TEST_B)), (&stranger, None)] {
        assert!(matches!(
            repo.replace_bot_entry(user, bot, entry.id, "Rewritten", None)
                .await,
            Err(MemoryError::EntryNotFound)
        ));
        assert!(matches!(
            repo.delete_bot_entry(user, bot, entry.id).await,
            Err(MemoryError::EntryNotFound)
        ));
    }

    // The owner's edit keeps the turn the entry came from.
    let edited = repo
        .replace_bot_entry(&owner, None, entry.id, "Reports on Mondays", None)
        .await
        .unwrap();
    assert_eq!(
        (edited.content.as_str(), edited.source_session_id),
        ("Reports on Mondays", Some(session))
    );
    repo.delete_bot_entry(&owner, None, entry.id).await.unwrap();
    assert_eq!(
        repo.bot_entries(&owner, BotId::TEST_A).await.unwrap(),
        Some(vec![])
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn saving_the_same_content_again_adds_nothing(pool: PgPool) {
    let (repo, owner, _) = seed(&pool).await;

    let first = repo
        .add_bot_entry(&owner, BotId::TEST_A, "Reports on Fridays", None)
        .await
        .unwrap();
    let retried = repo
        .add_bot_entry(&owner, BotId::TEST_A, "Reports on Fridays", None)
        .await
        .unwrap();

    assert_eq!(retried, first);
    assert_eq!(
        repo.bot_entries(&owner, BotId::TEST_A).await.unwrap(),
        Some(vec![first])
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_agents_memory_has_a_size_limit(pool: PgPool) {
    let (repo, owner, _) = seed(&pool).await;
    let large = "x".repeat(MAX_MEMORY_BYTES - 10);
    let small = repo
        .add_bot_entry(&owner, BotId::TEST_A, "Short", None)
        .await
        .unwrap();
    repo.add_bot_entry(
        &owner,
        BotId::TEST_A,
        &"x".repeat(MAX_MEMORY_BYTES - 6),
        None,
    )
    .await
    .unwrap();

    assert!(matches!(
        repo.add_bot_entry(&owner, BotId::TEST_A, "y", None).await,
        Err(MemoryError::InvalidContent)
    ));
    assert!(matches!(
        repo.replace_bot_entry(&owner, None, small.id, "Longer", None)
            .await,
        Err(MemoryError::InvalidContent)
    ));
    // Another agent's memory is counted on its own.
    repo.add_bot_entry(&owner, BotId::TEST_B, &large, None)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn deleting_an_agent_ends_its_memory_and_keeps_the_general_one(pool: PgPool) {
    let (repo, owner, stranger) = seed(&pool).await;
    let edit = memory_core::models::MemoryEdit::Insert {
        line: 1,
        content: "Be concise".into(),
    };
    repo.save_explicit(&owner, 0, "Be concise", &edit)
        .await
        .unwrap();
    let entry = repo
        .add_bot_entry(&owner, BotId::TEST_A, "Reports on Fridays", None)
        .await
        .unwrap();
    let other = repo
        .add_bot_entry(&owner, BotId::TEST_B, "Books travel", None)
        .await
        .unwrap();
    sqlx::query!(
        "UPDATE bots SET deleted_at = NOW() WHERE id = $1",
        BotId::TEST_A.as_uuid()
    )
    .execute(&pool)
    .await
    .unwrap();

    // A turn still running when the agent is deleted can't read or write.
    assert_eq!(repo.bot_entries(&owner, BotId::TEST_A).await.unwrap(), None);
    assert!(matches!(
        repo.add_bot_entry(&owner, BotId::TEST_A, "Too late", None)
            .await,
        Err(MemoryError::NoBotMemory)
    ));
    assert!(matches!(
        repo.replace_bot_entry(&owner, Some(BotId::TEST_A), entry.id, "Too late", None)
            .await,
        Err(MemoryError::EntryNotFound)
    ));

    assert_eq!(
        repo.delete_all_for_bot(&stranger, BotId::TEST_A)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        repo.delete_all_for_bot(&owner, BotId::TEST_A)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        repo.delete_all_for_bot(&owner, BotId::TEST_A)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        repo.bot_entries(&owner, BotId::TEST_B).await.unwrap(),
        Some(vec![other])
    );
    assert_eq!(repo.explicit(&owner).await.unwrap().content, "Be concise");
}
