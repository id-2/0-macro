use rox_user_id::{lowercased::Lowercase, user_id::RoxUserId};
use sqlx::Row;
use user_quota::{CreateUserQuotaRequest, DEFAULT_STORAGE_QUOTA_BYTES, UserQuota};

#[cfg(test)]
mod test;

/// Retrieves the user quota and 1 TB `storage_accounts` byte contract for a user.
///
/// Documents count user-owned rows only. Bot/team-owned document quota policy
/// remains open (ownership-v2 section 11.5); access grants do not imply quota ownership.
/// Falls back gracefully to [`DEFAULT_STORAGE_QUOTA_BYTES`] when no `storage_accounts`
/// row exists yet for the user.
#[tracing::instrument(skip(db))]
pub async fn get_user_quota(
    db: &sqlx::PgPool,
    user_id: &RoxUserId<Lowercase<'_>>,
) -> anyhow::Result<UserQuota> {
    let counts: CreateUserQuotaRequest = sqlx::query!(
        r#"
        SELECT
            COUNT(DISTINCT cm.id) AS ai_chat_messages,
            COUNT(DISTINCT d.id) AS documents
        FROM "User" u
        LEFT JOIN "Chat" c ON c."userId" = u.id AND c."deletedAt" IS NULL
        LEFT JOIN "ChatMessage" cm ON cm."chatId" = c.id AND cm.role = 'user'
        LEFT JOIN "Document" d ON d."owner" = u.id AND d."deletedAt" IS NULL
        WHERE u.id = $1;
        "#,
        user_id.as_ref()
    )
    .map(|row| CreateUserQuotaRequest {
        documents: row.documents.unwrap_or(0),
        ai_chat_messages: row.ai_chat_messages.unwrap_or(0),
    })
    .fetch_optional(db)
    .await?
    .unwrap_or(CreateUserQuotaRequest {
        documents: 0,
        ai_chat_messages: 0,
    });

    let storage_row = sqlx::query(
        r#"
        SELECT sa.quota_bytes, sa.used_bytes, sa.reserved_bytes, sa.usage_complete
        FROM account_user_links l
        INNER JOIN storage_accounts sa
          ON sa.owner_kind = 'account'
         AND sa.owner_id = l.account_id
        WHERE lower(l.user_profile_id) = $1
        ORDER BY l.is_primary DESC, l.created_at ASC
        LIMIT 1
        "#,
    )
    .bind(user_id.as_ref())
    .fetch_optional(db)
    .await?;

    let (quota_bytes, used_bytes, reserved_bytes, usage_complete) = match storage_row {
        Some(row) => (
            row.try_get::<i64, _>("quota_bytes")?,
            row.try_get::<i64, _>("used_bytes")?,
            row.try_get::<i64, _>("reserved_bytes")?,
            row.try_get::<bool, _>("usage_complete")?,
        ),
        None => (DEFAULT_STORAGE_QUOTA_BYTES, 0, 0, false),
    };

    Ok(UserQuota::with_storage_account(
        counts.documents,
        counts.ai_chat_messages,
        quota_bytes,
        used_bytes,
        reserved_bytes,
    )
    .with_usage_complete(usage_complete))
}
