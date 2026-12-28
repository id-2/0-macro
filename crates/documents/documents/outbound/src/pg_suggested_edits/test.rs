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

/// Takes a suggestion that is free to take.
async fn claimed(repo: &PgSuggestedEditRepo, message_id: Uuid) -> anyhow::Result<SuggestedEdit> {
    let Claimed::Yes(edit) = repo.claim(message_id).await? else {
        panic!("{message_id} is free");
    };
    Ok(edit)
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

    let (held, waiting) = match (first, second) {
        (Claimed::Yes(edit), _) => (edit, SECOND),
        (_, Claimed::Yes(edit)) => (edit, FIRST),
        neither => panic!("{neither:?}"),
    };
    assert_eq!(repo.claim(held.message_id).await?, Claimed::Busy);
    assert_eq!(repo.reject(held.message_id, USER).await?, Claimed::Busy);

    let Claimed::Yes(accepted) = repo.accept(&held, USER).await? else {
        panic!("the holder finishes its accept");
    };
    assert_eq!(accepted.status, SuggestedEditStatus::Accepted);
    assert_eq!(accepted.decided_by.as_deref(), Some(USER));
    assert!(accepted.decided_at.is_some());
    assert!(matches!(repo.claim(waiting).await?, Claimed::Yes(_)));
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_interrupted_accept_can_be_taken_again(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let repo = seeded(&pool).await?;
    let slow = claimed(&repo, FIRST).await?;
    age_claim(&pool, FIRST).await?;
    let taken_over = claimed(&repo, FIRST).await?;
    // The slow one no longer gives back or finishes what is not its own.
    repo.release(&slow).await?;
    assert_eq!(repo.accept(&slow, USER).await?, Claimed::Busy);
    assert_eq!(repo.list(THREAD).await?[0], taken_over);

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
    let held = claimed(&repo, FIRST).await?;
    repo.release(&held).await?;
    let Claimed::Yes(rejected) = repo.reject(FIRST, USER).await? else {
        panic!("a pending suggestion is rejected");
    };
    assert_eq!(rejected.status, SuggestedEditStatus::Rejected);
    assert_eq!(repo.claim(FIRST).await?, Claimed::Settled(rejected.clone()));
    // A late release or accept does not reopen it.
    repo.release(&held).await?;
    assert_eq!(
        repo.accept(&held, USER).await?,
        Claimed::Settled(rejected.clone())
    );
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

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_discussion_takes_a_limited_number_of_waiting_suggestions(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    let repo = seeded(&pool).await?;
    // Two wait already.
    for n in 2..WAITING_LIMIT {
        let id = Uuid::from_u128(100 + n as u128);
        assert!(repo.insert(id, THREAD, "Friday", "June").await?.is_some());
    }
    let extra = Uuid::from_u128(900);
    assert!(
        repo.insert(extra, THREAD, "Friday", "July")
            .await?
            .is_none()
    );
    repo.reject(FIRST, USER).await?;
    assert!(
        repo.insert(extra, THREAD, "Friday", "July")
            .await?
            .is_some()
    );
    Ok(())
}
