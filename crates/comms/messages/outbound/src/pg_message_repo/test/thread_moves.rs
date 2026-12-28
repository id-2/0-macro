//! Moving a document discussion to another document.

use super::*;

const MARK: Uuid = Uuid::from_u128(101);

fn document(id: &str) -> MessageParent {
    MessageParent::parse("document", id).unwrap()
}

fn markdown(text: &str) -> ThreadAnchor {
    ThreadAnchor::Markdown {
        mark_id: MARK,
        marked_text: Some(text.into()),
    }
}

async fn anchored(repo: &PgMessageRepository, doc: &str, content: &str) -> Message {
    let mut create = command(doc, None, content);
    create.input.anchor = Some(NewThreadAnchor::Markdown {
        mark_id: MARK,
        marked_text: Some("marked".into()),
    });
    repo.create(create).await.unwrap()
}

async fn roots(repo: &PgMessageRepository, parent: &MessageParent) -> Vec<(Uuid, i64)> {
    repo.timeline(parent, MessageTimelineQuery::default())
        .await
        .unwrap()
        .items
        .into_iter()
        .map(|item| (item.message.id, item.thread.reply_count))
        .collect()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_moved_discussion_takes_its_replies_and_old_links(pool: PgPool) {
    setup(&pool).await;
    let repo = PgMessageRepository::new(pool.clone());
    let (from, to) = (document("message-doc-a"), document("message-doc-b"));
    let root = anchored(&repo, "message-doc-a", "root").await;
    let reply = repo
        .create(command("message-doc-a", Some(root.id), "reply"))
        .await
        .unwrap();
    let other = repo
        .create(command("message-doc-a", None, "stays"))
        .await
        .unwrap();
    sqlx::query("INSERT INTO migrated_comment_thread_id VALUES (1, $1, 'message-doc-a')")
        .bind(root.id)
        .execute(&pool)
        .await
        .unwrap();
    for (comment, message) in [(11_i64, root.id), (12, reply.id), (13, other.id)] {
        sqlx::query("INSERT INTO migrated_comment_id VALUES ($1, $2, 'message-doc-a')")
            .bind(comment)
            .bind(message)
            .execute(&pool)
            .await
            .unwrap();
    }
    // The editor that removed the text may have detached it first.
    repo.patch_thread(
        &from,
        root.id,
        ThreadPatch {
            detach_anchor: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let state = repo
        .move_thread(&from, &to, root.id, markdown("marked"))
        .await
        .unwrap();

    assert_eq!(state.anchor, Some(markdown("marked")));
    assert_eq!(state.detached_text, None);
    assert_eq!(roots(&repo, &to).await, [(root.id, 1)]);
    assert_eq!(roots(&repo, &from).await, [(other.id, 0)]);
    let moved = repo.replies(&to, root.id).await.unwrap();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].id, reply.id);
    assert_eq!(moved[0].updated_at, reply.updated_at);
    assert_eq!(
        repo.resolve_legacy(&to, 1, true).await.unwrap(),
        Some(root.id)
    );
    for (comment, message) in [(11, root.id), (12, reply.id)] {
        assert_eq!(
            repo.resolve_legacy(&to, comment, false).await.unwrap(),
            Some(message)
        );
    }
    assert_eq!(
        repo.resolve_legacy(&from, 13, false).await.unwrap(),
        Some(other.id)
    );
    // The discussion goes on in its new document.
    repo.create(command("message-doc-b", Some(root.id), "next"))
        .await
        .unwrap();
    assert_eq!(roots(&repo, &to).await, [(root.id, 2)]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_refused_move_changes_nothing(pool: PgPool) {
    setup(&pool).await;
    let repo = PgMessageRepository::new(pool.clone());
    let (from, to) = (document("message-doc-a"), document("message-doc-b"));
    let root = anchored(&repo, "message-doc-a", "root").await;
    let holder = anchored(&repo, "message-doc-b", "already there").await;

    // The mark already has a live discussion in the other document.
    let taken = repo
        .move_thread(&from, &to, root.id, markdown("marked"))
        .await;
    assert!(matches!(taken, Err(MessageError::Invalid(_))));
    assert_eq!(roots(&repo, &from).await, [(root.id, 0)]);
    assert_eq!(roots(&repo, &to).await, [(holder.id, 0)]);

    // A discussion is only moved out of the document the caller named.
    let elsewhere = repo
        .move_thread(&to, &from, root.id, markdown("marked"))
        .await;
    assert!(matches!(elsewhere, Err(MessageError::NotFound)));

    repo.delete_thread(&from, root.id).await.unwrap();
    let deleted = repo
        .move_thread(&from, &to, root.id, markdown("marked"))
        .await;
    assert!(matches!(deleted, Err(MessageError::NotFound)));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_reply_racing_the_move_is_refused_instead_of_left_behind(pool: PgPool) {
    setup(&pool).await;
    let repo = PgMessageRepository::new(pool.clone());
    let (from, to) = (document("message-doc-a"), document("message-doc-b"));
    let root = anchored(&repo, "message-doc-a", "root").await;
    let mut reply = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO comms_messages (id, thread_id, sender_id, content, parent_entity_type, parent_entity_id)
         VALUES ($1, $2, $3, 'late', 'document', 'message-doc-a')",
    )
    .bind(Uuid::from_u128(7))
    .bind(root.id)
    .bind(USER)
    .execute(&mut *reply)
    .await
    .unwrap();

    repo.move_thread(&from, &to, root.id, markdown("marked"))
        .await
        .unwrap();

    assert!(reply.commit().await.is_err());
    assert_eq!(roots(&repo, &to).await, [(root.id, 0)]);
}
