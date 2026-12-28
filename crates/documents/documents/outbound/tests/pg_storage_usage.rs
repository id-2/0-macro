//! Stored uploads counted into their owner's storage, against a real database.

use documents_core::storage_usage::{StorageUsageRepo as _, StoredVersion};
use documents_outbound::pg_storage_usage::PgStorageUsageRepo;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};

const OWNER: &str = "macro|owner@example.com";
const ACCOUNT: &str = "0a000000-0000-0000-0000-000000000001";
const FIRST: &str = "0d000000-0000-0000-0000-000000000001";
const SECOND: &str = "0d000000-0000-0000-0000-000000000002";

async fn seed(pool: &Pool<Postgres>) -> anyhow::Result<()> {
    sqlx::raw_sql(&format!(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ('0e000000-0000-0000-0000-000000000001', 'owner', 'owner@example.com', 'cus_owner');
        INSERT INTO "User" (id, email, rox_user_id)
        VALUES ('{OWNER}', 'owner@example.com', '0e000000-0000-0000-0000-000000000001');
        INSERT INTO accounts (id) VALUES ('{ACCOUNT}');
        INSERT INTO account_user_links (account_id, user_profile_id, is_primary)
        VALUES ('{ACCOUNT}', '{OWNER}', TRUE);
        INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
        VALUES ('account', '{ACCOUNT}', 1000);
        INSERT INTO "Document" (id, name, owner, "fileType")
        VALUES ('{FIRST}', 'first', '{OWNER}', 'pdf'), ('{SECOND}', 'second', '{OWNER}', 'docx');
        "#
    ))
    .execute(pool)
    .await?;
    Ok(())
}

async fn used_bytes(pool: &Pool<Postgres>) -> anyhow::Result<i64> {
    Ok(
        sqlx::query_scalar!("SELECT used_bytes FROM storage_accounts WHERE owner_kind = 'account'")
            .fetch_one(pool)
            .await?,
    )
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn each_stored_version_counts_once(pool: Pool<Postgres>) -> anyhow::Result<()> {
    seed(&pool).await?;
    let repo = PgStorageUsageRepo::new(pool.clone());

    assert!(
        repo.record_stored_version(FIRST, StoredVersion::Instance(1), 100)
            .await?
    );
    assert!(
        !repo
            .record_stored_version(FIRST, StoredVersion::Instance(1), 100)
            .await?
    );
    assert_eq!(used_bytes(&pool).await?, 100);

    // The two id sequences overlap.
    repo.record_stored_version(FIRST, StoredVersion::Bom(1), 20)
        .await?;
    repo.record_stored_version(FIRST, StoredVersion::Instance(2), 3)
        .await?;
    assert_eq!(used_bytes(&pool).await?, 123);

    // The same object uploaded again with another size.
    repo.record_stored_version(FIRST, StoredVersion::Instance(1), 40)
        .await?;
    assert_eq!(used_bytes(&pool).await?, 63);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn bytes_return_on_permanent_deletion_only(pool: Pool<Postgres>) -> anyhow::Result<()> {
    seed(&pool).await?;
    let repo = PgStorageUsageRepo::new(pool.clone());
    repo.record_stored_version(FIRST, StoredVersion::Instance(1), 100)
        .await?;
    repo.record_stored_version(SECOND, StoredVersion::Bom(1), 50)
        .await?;

    sqlx::query!(
        r#"UPDATE "Document" SET "deletedAt" = now() WHERE id = $1"#,
        FIRST
    )
    .execute(&pool)
    .await?;
    assert_eq!(used_bytes(&pool).await?, 150);

    sqlx::query!(r#"DELETE FROM "Document" WHERE id = $1"#, FIRST)
        .execute(&pool)
        .await?;
    assert_eq!(used_bytes(&pool).await?, 50);

    // A late event for the deleted document counts nothing.
    assert!(
        !repo
            .record_stored_version(FIRST, StoredVersion::Instance(1), 100)
            .await?
    );
    assert_eq!(used_bytes(&pool).await?, 50);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_drifted_counter_does_not_block_deletion(pool: Pool<Postgres>) -> anyhow::Result<()> {
    seed(&pool).await?;
    let repo = PgStorageUsageRepo::new(pool.clone());
    repo.record_stored_version(FIRST, StoredVersion::Instance(1), 100)
        .await?;
    sqlx::query!("UPDATE storage_accounts SET used_bytes = 10")
        .execute(&pool)
        .await?;

    sqlx::query!(r#"DELETE FROM "Document" WHERE id = $1"#, FIRST)
        .execute(&pool)
        .await?;
    assert_eq!(used_bytes(&pool).await?, 0);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn reserved_uploads_are_not_counted_twice(pool: Pool<Postgres>) -> anyhow::Result<()> {
    seed(&pool).await?;
    sqlx::raw_sql(&format!(
        "INSERT INTO storage_object_providers
             (object_id, version_id, provider, plaintext_sha256, size_bytes, owner_kind, owner_id)
         VALUES ('{FIRST}', '1', 's3', 'sha', 100, 'account', '{ACCOUNT}')"
    ))
    .execute(&pool)
    .await?;
    let repo = PgStorageUsageRepo::new(pool.clone());

    assert!(
        !repo
            .record_stored_version(FIRST, StoredVersion::Instance(1), 100)
            .await?
    );
    assert_eq!(used_bytes(&pool).await?, 0);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_late_storage_account_starts_from_what_was_counted(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    seed(&pool).await?;
    let repo = PgStorageUsageRepo::new(pool.clone());
    let reopen = async || {
        sqlx::raw_sql(&format!(
            "DELETE FROM storage_accounts;
             INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
             VALUES ('account', '{ACCOUNT}', 1000);"
        ))
        .execute(&pool)
        .await?;
        let complete = sqlx::query_scalar!("SELECT usage_complete FROM storage_accounts")
            .fetch_one(&pool)
            .await?;
        anyhow::Ok((used_bytes(&pool).await?, complete))
    };

    repo.record_stored_version(FIRST, StoredVersion::Instance(1), 100)
        .await?;
    // The second document was uploaded before sizes were counted.
    assert_eq!(reopen().await?, (100, false));

    repo.record_stored_version(SECOND, StoredVersion::Bom(1), 5)
        .await?;
    assert_eq!(reopen().await?, (105, true));
    Ok(())
}
