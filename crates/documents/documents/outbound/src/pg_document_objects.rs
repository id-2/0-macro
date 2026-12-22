//! PostgreSQL implementation of the document object registry
//! ([`DocumentObjectRegistry`]).

use anyhow::Context;
use documents_core::document_object::{
    DocumentObject, DocumentObjectKind, DocumentObjectRegistry, NodeId,
};
use documents_core::models::DocumentError;
use sqlx::PgPool;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// The document object registry in RoxDB.
#[derive(Clone)]
pub struct PgDocumentObjects {
    pool: PgPool,
}

impl PgDocumentObjects {
    /// Build the registry over the primary pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct Row {
    id: Uuid,
    document_id: String,
    node_id: String,
    kind: String,
}

impl TryFrom<Row> for DocumentObject {
    type Error = DocumentError;

    fn try_from(row: Row) -> Result<Self, DocumentError> {
        let kind = DocumentObjectKind::from_stored(&row.kind)
            .with_context(|| format!("document object {} has unknown kind {}", row.id, row.kind))?;
        Ok(Self {
            id: row.id,
            document_id: row.document_id,
            node_id: NodeId::from_stored(row.node_id),
            kind,
        })
    }
}

#[async_trait::async_trait]
impl DocumentObjectRegistry for PgDocumentObjects {
    #[tracing::instrument(skip(self), err)]
    async fn register(
        &self,
        document_id: &str,
        node_id: &NodeId,
        kind: DocumentObjectKind,
    ) -> Result<DocumentObject, DocumentError> {
        let row = sqlx::query_as!(
            Row,
            r#"
            INSERT INTO document_object (id, document_id, node_id, kind)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (document_id, node_id)
            DO UPDATE SET kind = EXCLUDED.kind, updated_at = now()
            RETURNING id, document_id, node_id, kind
            "#,
            Uuid::now_v7(),
            document_id,
            node_id.as_str(),
            kind.as_str(),
        )
        .fetch_one(&self.pool)
        .await
        .context("register document object")?;
        row.try_into()
    }

    #[tracing::instrument(skip(self), err)]
    async fn get(&self, id: Uuid) -> Result<Option<DocumentObject>, DocumentError> {
        let row = sqlx::query_as!(
            Row,
            r#"
            SELECT id, document_id, node_id, kind
            FROM document_object
            WHERE id = $1
            "#,
            id,
        )
        .fetch_optional(&self.pool)
        .await
        .context("get document object")?;
        row.map(TryInto::try_into).transpose()
    }

    #[tracing::instrument(skip(self), err)]
    async fn relocate(
        &self,
        from_document_id: &str,
        node_id: &NodeId,
        to_document_id: &str,
    ) -> Result<Option<DocumentObject>, DocumentError> {
        let mut tx = self.pool.begin().await.context("begin relocate")?;
        // Lock the moving object first, so two moves of one block serialize.
        let moving = sqlx::query_scalar!(
            r#"
            SELECT id
            FROM document_object
            WHERE document_id = $1 AND node_id = $2
            FOR UPDATE
            "#,
            from_document_id,
            node_id.as_str(),
        )
        .fetch_optional(&mut *tx)
        .await
        .context("find the moving document object")?;
        let Some(id) = moving else {
            return Ok(None);
        };
        if from_document_id != to_document_id {
            // The moved block holds this node id in the new document now, so
            // an object registered there under it named a deleted block.
            sqlx::query!(
                r#"
                DELETE FROM document_object
                WHERE document_id = $1 AND node_id = $2
                "#,
                to_document_id,
                node_id.as_str(),
            )
            .execute(&mut *tx)
            .await
            .context("remove the stale document object")?;
        }
        let row = sqlx::query_as!(
            Row,
            r#"
            UPDATE document_object
            SET document_id = $2, updated_at = now()
            WHERE id = $1
            RETURNING id, document_id, node_id, kind
            "#,
            id,
            to_document_id,
        )
        .fetch_one(&mut *tx)
        .await
        .context("relocate document object")?;
        tx.commit().await.context("commit relocate")?;
        row.try_into().map(Some)
    }
}
