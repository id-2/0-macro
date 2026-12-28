use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

async fn add_message(pool: &PgPool, id: &str, chat_id: &str, at: DateTime<Utc>) {
    sqlx::query!(
        r#"INSERT INTO "ChatMessage" (id, content, role, "chatId", "createdAt", "updatedAt")
           VALUES ($1, '"codebase brighter"', 'user', $2, $3::timestamptz AT TIME ZONE 'UTC', now())"#,
        id,
        chat_id,
        at,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn attach(pool: &PgPool, message_id: &str, entity_id: Uuid) {
    sqlx::query!(
        r#"INSERT INTO "ChatAttachment" (entity_type, entity_id, "messageId")
           VALUES ('document', $1, $2)"#,
        entity_id,
        message_id,
    )
    .execute(pool)
    .await
    .unwrap();
}

fn message(content: &str, date: &str, attachment_ids: &[Uuid]) -> MessageWithAttachments {
    MessageWithAttachments {
        content: content.to_owned(),
        date: date.parse().unwrap(),
        attachment_ids: attachment_ids.iter().map(Uuid::to_string).collect(),
    }
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("chat_message_info"))
)]
async fn a_chats_history_has_its_name_messages_and_attachments(pool: PgPool) {
    let first = "2024-01-02T03:04:05.123Z";
    let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
    attach(&pool, "msg-persistent", b).await;
    attach(&pool, "msg-persistent", a).await;
    // The same words at the same moment are still a second message.
    add_message(&pool, "msg-twin", "chat-persistent", first.parse().unwrap()).await;

    let history = get_chat_history(&pool, "chat-persistent").await.unwrap();

    assert_eq!(history.conversation.len(), 1);
    let record = &history.conversation[0];
    assert_eq!(record.chat_id, "chat-persistent");
    assert_eq!(record.title, "persistent chat");
    assert_eq!(
        serde_json::to_value(&record.messages).unwrap(),
        serde_json::to_value([
            message("\"codebase brighter\"", first, &[a, b]),
            message("\"codebase brighter\"", first, &[]),
        ])
        .unwrap(),
    );
}

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("chat_message_info"))
)]
async fn history_for_messages_holds_only_those_messages_by_chat(pool: PgPool) {
    add_message(&pool, "msg-other", "chat-persistent", Utc::now()).await;

    let history = get_chat_history_for_messages(
        &pool,
        &["msg-ephemeral".to_owned(), "msg-persistent".to_owned()],
    )
    .await
    .unwrap();

    let chats: Vec<_> = history
        .conversation
        .iter()
        .map(|record| (record.title.as_str(), record.messages.len()))
        .collect();
    assert_eq!(chats, [("persistent chat", 1), ("ephemeral chat", 1)]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_unknown_chat_has_an_empty_history(pool: PgPool) {
    let history = get_chat_history(&pool, "missing").await.unwrap();
    assert!(history.conversation.is_empty());
}
