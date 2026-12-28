use anyhow::Error;
use chrono::{DateTime, Utc};
use shared_types::chat::{ChatHistory, ConversationRecord, MessageWithAttachments};
use sqlx::{Executor, Postgres};
use std::collections::HashMap;

#[cfg(test)]
mod test;

struct ChatHistoryRow {
    chat_id: String,
    chat_name: String,
    message_content: String,
    message_created_at: DateTime<Utc>,
    attachment_ids: Vec<String>,
}

/// Get chat history for a single chat by ID
pub async fn get_chat_history<'e, E>(db: E, chat_id: &str) -> Result<ChatHistory, Error>
where
    E: Executor<'e, Database = Postgres>,
{
    let rows = sqlx::query_as!(
        ChatHistoryRow,
        r#"
        SELECT
            c.id AS chat_id,
            c.name AS chat_name,
            m.content::text AS "message_content!",
            m."createdAt" AT TIME ZONE 'UTC' AS "message_created_at!",
            ARRAY(
                SELECT ma.entity_id::text
                FROM "ChatAttachment" ma
                WHERE ma."messageId" = m.id
                ORDER BY ma.entity_id
            ) AS "attachment_ids!"
        FROM "Chat" c
        JOIN "ChatMessage" m ON m."chatId" = c.id
        WHERE c.id = $1
        ORDER BY m."createdAt", m.id
        "#,
        chat_id,
    )
    .fetch_all(db)
    .await?;

    Ok(build_chat_history(rows))
}

/// Get chat history for messages by their IDs
pub async fn get_chat_history_for_messages<'e, E>(
    db: E,
    message_ids: &[String],
) -> Result<ChatHistory, Error>
where
    E: Executor<'e, Database = Postgres>,
{
    let rows = sqlx::query_as!(
        ChatHistoryRow,
        r#"
        SELECT
            c.id AS chat_id,
            c.name AS chat_name,
            m.content::text AS "message_content!",
            m."createdAt" AT TIME ZONE 'UTC' AS "message_created_at!",
            ARRAY(
                SELECT ma.entity_id::text
                FROM "ChatAttachment" ma
                WHERE ma."messageId" = m.id
                ORDER BY ma.entity_id
            ) AS "attachment_ids!"
        FROM "Chat" c
        JOIN "ChatMessage" m ON m."chatId" = c.id
        WHERE m.id = ANY($1)
        ORDER BY m."createdAt", m.id
        "#,
        message_ids,
    )
    .fetch_all(db)
    .await?;

    Ok(build_chat_history(rows))
}

/// Groups messages by chat, in the order each chat first appears.
fn build_chat_history(rows: Vec<ChatHistoryRow>) -> ChatHistory {
    let mut conversation: Vec<ConversationRecord> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();

    for row in rows {
        let at = *index.entry(row.chat_id).or_insert_with_key(|chat_id| {
            conversation.push(ConversationRecord {
                chat_id: chat_id.clone(),
                title: row.chat_name,
                messages: Vec::new(),
            });
            conversation.len() - 1
        });
        conversation[at].messages.push(MessageWithAttachments {
            content: row.message_content,
            date: row.message_created_at,
            attachment_ids: row.attachment_ids,
        });
    }

    ChatHistory { conversation }
}
