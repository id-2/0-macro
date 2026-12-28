use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};

const USER: &str = "macro|editor@example.com";
const THREAD: Uuid = Uuid::from_u128(0xd001);
const OTHER_THREAD: Uuid = Uuid::from_u128(0xd002);
const FIRST: Uuid = Uuid::from_u128(1);
const SECOND: Uuid = Uuid::from_u128(2);
const ELSEWHERE: Uuid = Uuid::from_u128(3);

/// Two suggestions in one discussion and one in another. A trigger gives each
/// root message its thread.
async fn seeded(pool: &Pool<Postgres>) -> anyhow::Result<PgSuggestedEditRepo> {
    for thread in [THREAD, OTHER_THREAD] {
        sqlx::query(
            "INSERT INTO comms_messages
                (id, sender_id, content, parent_entity_type, parent_entity_id)
             VALUES ($1, $2, 'root', 'document', '0d000000-0000-0000-0000-000000000007')",
        )
        .bind(thread)
        .bind(USER)
        .execute(pool)
        .await?;
    }
    let repo = PgSuggestedEditRepo::new(pool.clone());
    repo.insert(FIRST, THREAD, "Friday", "Monday").await?;
    repo.insert(SECOND, THREAD, "Friday", "May").await?;
    repo.insert(ELSEWHERE, OTHER_THREAD, "red", "blue").await?;
    Ok(repo)
}

/// Makes a running accept look interrupted.
async fn age_claim(pool: &Pool<Postgres>, message_id: Uuid) -> anyhow::Result<()> {
    sqlx::query(
        "UPDATE document_suggested_edits
         SET claimed_at = now() - interval '61 seconds' WHERE message_id = $1",
    )
    .bind(message_id)
    .execute(pool)
    .await?;
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn accepts_in_one_discussion_take_turns(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = seeded(&pool).await?;
    let (first, second, elsewhere) =
        tokio::join!(repo.claim(FIRST), repo.claim(SECOND), repo.claim(ELSEWHERE));
    let (first, second) = (first?, second?);
    assert!(
        matches!(
            (&first, &second),
            (Claimed::Yes(_), Claimed::Busy) | (Claimed::Busy, Claimed::Yes(_))
        ),
        "{first:?} {second:?}"
    );
    assert!(matches!(elsewhere?, Claimed::Yes(_)));

    let (held, waiting) = if matches!(first, Claimed::Yes(_)) {
        (FIRST, SECOND)
    } else {
        (SECOND, FIRST)
    };
    assert_eq!(repo.claim(held).await?, Claimed::Busy);
    assert_eq!(repo.reject(held, USER).await?, Claimed::Busy);

    let accepted = repo.accept(held, USER).await?;
    assert_eq!(accepted.status, SuggestedEditStatus::Accepted);
    assert_eq!(accepted.decided_by.as_deref(), Some(USER));
    assert!(accepted.decided_at.is_some());
    assert!(matches!(repo.claim(waiting).await?, Claimed::Yes(_)));
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_interrupted_accept_can_be_taken_again(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = seeded(&pool).await?;
    assert!(matches!(repo.claim(FIRST).await?, Claimed::Yes(_)));
    age_claim(&pool, FIRST).await?;
    assert!(matches!(repo.claim(FIRST).await?, Claimed::Yes(_)));

    // It blocks the discussion no longer than that.
    age_claim(&pool, FIRST).await?;
    assert!(matches!(repo.claim(SECOND).await?, Claimed::Yes(_)));
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_released_claim_waits_again_and_can_be_rejected(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let repo = seeded(&pool).await?;
    repo.claim(FIRST).await?;
    repo.release(FIRST).await?;
    let Claimed::Yes(rejected) = repo.reject(FIRST, USER).await? else {
        panic!("a pending suggestion is rejected");
    };
    assert_eq!(rejected.status, SuggestedEditStatus::Rejected);
    assert_eq!(repo.claim(FIRST).await?, Claimed::Settled(rejected.clone()));
    // A late release or accept does not reopen it.
    repo.release(FIRST).await?;
    assert!(repo.accept(FIRST, USER).await.is_err());
    assert_eq!(repo.reject(FIRST, USER).await?, Claimed::Settled(rejected));
    assert_eq!(repo.claim(Uuid::from_u128(99)).await?, Claimed::Missing);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn suggestions_are_listed_by_discussion_and_go_with_it(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let repo = seeded(&pool).await?;
    let ids = |edits: Vec<SuggestedEdit>| -> Vec<Uuid> {
        edits.into_iter().map(|edit| edit.message_id).collect()
    };
    assert_eq!(ids(repo.list(THREAD).await?), [FIRST, SECOND]);
    repo.remove(SECOND).await?;
    assert_eq!(ids(repo.list(THREAD).await?), [FIRST]);
    sqlx::query("DELETE FROM comms_message_threads WHERE root_id = $1")
        .bind(THREAD)
        .execute(&pool)
        .await?;
    assert!(repo.list(THREAD).await?.is_empty());
    assert_eq!(ids(repo.list(OTHER_THREAD).await?), [ELSEWHERE]);
    Ok(())
}
