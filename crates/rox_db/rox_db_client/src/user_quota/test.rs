use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};
use user_quota::{DEFAULT_STORAGE_QUOTA_BYTES, UNLIMITED_ENTITY_QUOTA};

#[sqlx::test(
    migrator = "ROX_DB_MIGRATIONS",
    fixtures(path = "../../fixtures", scripts("user_quota"))
)]
async fn test_get_user_quota(pool: Pool<Postgres>) -> anyhow::Result<()> {
    let user_id = RoxUserId::parse_from_str("macro|user@user.com")?.lowercase();

    let quota = get_user_quota(&pool, &user_id).await?;

    assert_eq!(quota.documents, 4);
    assert_eq!(quota.ai_chat_messages, 6);
    assert_eq!(quota.quota_bytes, DEFAULT_STORAGE_QUOTA_BYTES);
    assert_eq!(quota.used_bytes, 0);
    assert_eq!(quota.reserved_bytes, 0);
    assert_eq!(quota.available_bytes, DEFAULT_STORAGE_QUOTA_BYTES);
    assert_eq!(quota.max_documents, UNLIMITED_ENTITY_QUOTA);

    let user_id = RoxUserId::parse_from_str("macro|user2@user.com")?.lowercase();
    let quota = get_user_quota(&pool, &user_id).await?;

    assert_eq!(quota.documents, 1);
    assert_eq!(quota.ai_chat_messages, 0);
    assert_eq!(quota.quota_bytes, DEFAULT_STORAGE_QUOTA_BYTES);
    assert_eq!(quota.available_bytes, DEFAULT_STORAGE_QUOTA_BYTES);

    Ok(())
}
