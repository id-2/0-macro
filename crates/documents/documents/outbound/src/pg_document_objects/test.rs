use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::{Pool, Postgres};

const DOCUMENT: &str = "0d000000-0000-0000-0000-0000000000a1";
const OTHER_DOCUMENT: &str = "0d000000-0000-0000-0000-0000000000a2";

async fn seed(pool: &Pool<Postgres>) -> anyhow::Result<()> {
    sqlx::raw_sql(&format!(
        r#"
        INSERT INTO "Document" (id, name, owner)
        VALUES ('{DOCUMENT}', 'notes', 'macro|owner@example.com'),
               ('{OTHER_DOCUMENT}', 'other', 'macro|owner@example.com');
        "#
    ))
    .execute(pool)
    .await?;
    Ok(())
}

fn node(id: &str) -> NodeId {
    NodeId::parse(id).unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn registering_a_block_again_keeps_its_id_and_takes_the_new_kind(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    seed(&pool).await?;
    let registry = PgDocumentObjects::new(pool);

    let first = registry
        .register(DOCUMENT, &node("block1"), DocumentObjectKind::Paragraph)
        .await?;
    let again = registry
        .register(DOCUMENT, &node("block1"), DocumentObjectKind::Task)
        .await?;

    assert_eq!(again.id, first.id);
    assert_eq!(again.kind, DocumentObjectKind::Task);
    assert_eq!(registry.get(first.id).await?, Some(again));
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_same_node_id_in_another_document_is_another_object(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    seed(&pool).await?;
    let registry = PgDocumentObjects::new(pool);

    let here = registry
        .register(DOCUMENT, &node("block1"), DocumentObjectKind::Heading)
        .await?;
    let there = registry
        .register(OTHER_DOCUMENT, &node("block1"), DocumentObjectKind::Heading)
        .await?;

    assert_ne!(here.id, there.id);
    assert_eq!(
        registry.get(there.id).await?.unwrap().document_id,
        OTHER_DOCUMENT
    );
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn objects_go_with_a_deleted_document(pool: Pool<Postgres>) -> anyhow::Result<()> {
    seed(&pool).await?;
    let registry = PgDocumentObjects::new(pool.clone());
    let object = registry
        .register(DOCUMENT, &node("block1"), DocumentObjectKind::Quote)
        .await?;

    sqlx::raw_sql(&format!(
        r#"DELETE FROM "Document" WHERE id = '{DOCUMENT}'"#
    ))
    .execute(&pool)
    .await?;

    assert_eq!(registry.get(object.id).await?, None);
    assert_eq!(registry.get(Uuid::now_v7()).await?, None);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_moved_block_keeps_its_object_and_replaces_a_deleted_blocks_object(
    pool: Pool<Postgres>,
) -> anyhow::Result<()> {
    seed(&pool).await?;
    let registry = PgDocumentObjects::new(pool);
    let moving = registry
        .register(DOCUMENT, &node("block1"), DocumentObjectKind::Task)
        .await?;
    let stale = registry
        .register(OTHER_DOCUMENT, &node("block1"), DocumentObjectKind::Quote)
        .await?;

    let moved = registry
        .relocate(DOCUMENT, &node("block1"), OTHER_DOCUMENT, &node("block1"))
        .await?
        .expect("the block was registered");

    assert_eq!(moved.id, moving.id);
    assert_eq!(moved.document_id, OTHER_DOCUMENT);
    assert_eq!(moved.kind, DocumentObjectKind::Task);
    assert_eq!(registry.get(moving.id).await?, Some(moved));
    assert_eq!(registry.get(stale.id).await?, None);
    // Registering the moved block in its new document finds the same object.
    let again = registry
        .register(OTHER_DOCUMENT, &node("block1"), DocumentObjectKind::Task)
        .await?;
    assert_eq!(again.id, moving.id);
    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn moving_an_unregistered_block_changes_nothing(pool: Pool<Postgres>) -> anyhow::Result<()> {
    seed(&pool).await?;
    let registry = PgDocumentObjects::new(pool);
    let other = registry
        .register(OTHER_DOCUMENT, &node("block1"), DocumentObjectKind::Quote)
        .await?;

    assert_eq!(
        registry
            .relocate(DOCUMENT, &node("block1"), OTHER_DOCUMENT, &node("block1"))
            .await?,
        None
    );
    assert_eq!(registry.get(other.id).await?, Some(other));
    Ok(())
}
