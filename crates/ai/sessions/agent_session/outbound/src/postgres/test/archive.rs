use super::*;
use crate::archive::{PgAgentArchives, import_archives, rollback_onboarding_archives};
use agent_session_core::archive::{
    ArchiveContinuation, ArchiveImportStatus, ArchiveMessageInput, ArchiveRole, ArchiveSearch,
    ArchiveSessionInput, ArchiveStore,
};

async fn open_run(pool: &PgPool, owner: &str) -> uuid::Uuid {
    insert_user(pool, owner).await;
    let id = uuid::Uuid::new_v4();
    sqlx::query("INSERT INTO byo_onboarding_run (id,user_id,client,capability,state) VALUES ($1,$2,'claude','local','active')")
        .bind(id)
        .bind(owner)
        .execute(pool)
        .await
        .unwrap();
    id
}

fn transcript(content: &str) -> ArchiveSessionInput {
    let at = chrono::DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z")
        .unwrap()
        .to_utc();
    ArchiveSessionInput {
        source: "claude-code".into(),
        external_id: "sess-42".into(),
        title: "Meeting follow-up".into(),
        created_at: at,
        updated_at: at,
        messages: vec![ArchiveMessageInput {
            role: ArchiveRole::Assistant,
            content: content.into(),
            created_at: Some(at),
        }],
    }
}

#[sqlx::test(migrations = false)]
async fn repeated_import_keeps_original_text_and_deduplicates_per_owner(pool: PgPool) {
    migrate_for_test(&pool).await;
    let run = open_run(&pool, OWNER).await;
    let second_run = open_run(&pool, "macro|second-archive-owner@example.com").await;
    let first = import_archives(&pool, OWNER, run, vec![transcript("original quartz")])
        .await
        .unwrap();
    let id = first.items[0].session_id;
    let repeat = import_archives(&pool, OWNER, run, vec![transcript("changed text")])
        .await
        .unwrap();
    assert_eq!(repeat.items[0].status, ArchiveImportStatus::Duplicate);
    assert_eq!(repeat.items[0].session_id, id);
    let another = import_archives(
        &pool,
        "macro|second-archive-owner@example.com",
        second_run,
        vec![transcript("second user's text")],
    )
    .await
    .unwrap();
    assert_eq!(another.items[0].status, ArchiveImportStatus::Added);
    assert_ne!(another.items[0].session_id, id);
    let repo = PgAgentArchives::new(pool.clone());
    let detail = repo.read(OWNER, id).await.unwrap().unwrap();
    assert_eq!(detail.messages[0].content, "original quartz");
    assert_eq!(
        detail.messages[0].created_at,
        Some(detail.summary.created_at)
    );
    let mut transaction = pool.begin().await.unwrap();
    assert_eq!(
        rollback_onboarding_archives(&mut transaction, OWNER, second_run)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        rollback_onboarding_archives(&mut transaction, OWNER, run)
            .await
            .unwrap(),
        1
    );
    transaction.commit().await.unwrap();
    assert!(repo.read(OWNER, id).await.unwrap().is_none());
    assert!(
        repo.read(
            "macro|second-archive-owner@example.com",
            another.items[0].session_id
        )
        .await
        .unwrap()
        .is_some()
    );
}

#[sqlx::test(migrations = false)]
async fn archives_are_owner_only_in_history_search_detail_and_continuation(pool: PgPool) {
    migrate_for_test(&pool).await;
    let other = "macro|unrelated-archive-owner@example.com";
    let run = open_run(&pool, OWNER).await;
    insert_user(&pool, other).await;
    let session = import_archives(&pool, OWNER, run, vec![transcript("private amethyst")])
        .await
        .unwrap();
    let id = session.items[0].session_id;
    assert!(
        import_archives(&pool, other, run, vec![transcript("forbidden")])
            .await
            .is_err()
    );
    let repo = PgAgentArchives::new(pool.clone());
    let search = || ArchiveSearch::new(Some("amethyst".into()), None, 10).unwrap();
    assert_eq!(repo.list(OWNER, search()).await.unwrap().items[0].id, id);
    assert!(repo.list(other, search()).await.unwrap().items.is_empty());
    assert!(repo.read(other, id).await.unwrap().is_none());
    assert_eq!(
        repo.reserve_continuation(other, id, uuid::Uuid::new_v4())
            .await
            .unwrap(),
        ArchiveContinuation::Missing,
    );
}

#[sqlx::test(migrations = false)]
async fn archive_id_cannot_be_opened_or_modified_as_a_live_session(pool: PgPool) {
    migrate_for_test(&pool).await;
    let run = open_run(&pool, OWNER).await;
    let result = import_archives(&pool, OWNER, run, vec![transcript("plain transcript")])
        .await
        .unwrap();
    let id = AgentSessionId::new_from_uuid(result.items[0].session_id);
    let live = test_repo(&pool);
    let bot = create_test_bot(&pool).await;
    assert!(matches!(
        AgentSessionRepo::create(&live, CreateAgentSessionParams {
            id,
            ..new_session(bot, None, None)
        }).await,
        Err(AgentSessionError::SessionIdTaken(blocked)) if blocked == id,
    ));
    assert!(AgentSessionRepo::get(&live, id).await.is_err());
    let renamed = sqlx::query("UPDATE agent_session SET name = 'changed' WHERE id = $1")
        .bind(result.items[0].session_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(renamed.rows_affected(), 0);
    assert_eq!(
        PgAgentArchives::new(pool)
            .read(OWNER, result.items[0].session_id)
            .await
            .unwrap()
            .unwrap()
            .summary
            .title,
        "Meeting follow-up"
    );
}

#[sqlx::test(migrations = false)]
async fn rolling_back_archive_removes_only_the_backlink_to_a_fresh_live_session(pool: PgPool) {
    migrate_for_test(&pool).await;
    let run = open_run(&pool, OWNER).await;
    let imported = import_archives(&pool, OWNER, run, vec![transcript("archive text")])
        .await
        .unwrap();
    let archive_id = imported.items[0].session_id;
    let repo = PgAgentArchives::new(pool.clone());
    let live_id = AgentSessionId::new();
    assert_eq!(
        repo.reserve_continuation(OWNER, archive_id, live_id.as_uuid())
            .await
            .unwrap(),
        ArchiveContinuation::Reserved,
    );
    assert!(
        repo.context_for_live(OWNER, live_id.as_uuid())
            .await
            .unwrap()
            .is_none()
    );

    let live = test_repo(&pool);
    let bot = create_test_bot(&pool).await;
    create_session(
        &live,
        CreateAgentSessionParams {
            id: live_id,
            ..new_session(bot, None, None)
        },
    )
    .await;
    assert_eq!(
        repo.reserve_continuation(OWNER, archive_id, live_id.as_uuid())
            .await
            .unwrap(),
        ArchiveContinuation::Open,
    );
    assert_eq!(
        repo.context_for_live(OWNER, live_id.as_uuid())
            .await
            .unwrap(),
        Some(archive_id)
    );

    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM byo_onboarding_run WHERE id = $1 FOR UPDATE")
        .bind(run)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        rollback_onboarding_archives(&mut tx, OWNER, run)
            .await
            .unwrap(),
        1
    );
    tx.commit().await.unwrap();

    assert!(
        repo.context_for_live(OWNER, live_id.as_uuid())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        AgentSessionRepo::get(&live, live_id).await.unwrap().id,
        live_id
    );
}
