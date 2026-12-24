//! PostgreSQL implementation of the [`WorkspaceLayoutsRepo`] port.

#[cfg(test)]
mod test;

use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use workspace_layouts_core::models::{WorkspaceLayout, WorkspaceLayoutPatch, WorkspaceLayoutState};
use workspace_layouts_core::ports::{StoreOutcome, WorkspaceLayoutsRepo};

/// PostgreSQL-backed workspace layouts repository, on `user_workspace_layout`.
#[derive(Clone)]
pub struct PgWorkspaceLayoutsRepo {
    pool: PgPool,
}

impl PgWorkspaceLayoutsRepo {
    /// Create a repository backed by the given connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct LayoutRow {
    id: Uuid,
    name: String,
    state: Json<WorkspaceLayoutState>,
}

impl From<LayoutRow> for WorkspaceLayout {
    fn from(row: LayoutRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            state: row.state.0,
        }
    }
}

/// What a write did. No row means the statement's own condition refused it.
fn store_outcome(
    result: Result<Option<LayoutRow>, sqlx::Error>,
) -> Result<StoreOutcome, sqlx::Error> {
    match result {
        Ok(Some(row)) => Ok(StoreOutcome::Stored(row.into())),
        Ok(None) => Ok(StoreOutcome::Refused),
        Err(sqlx::Error::Database(error))
            if error.constraint() == Some("user_workspace_layout_name") =>
        {
            Ok(StoreOutcome::NameTaken)
        }
        Err(error) => Err(error),
    }
}

impl WorkspaceLayoutsRepo for PgWorkspaceLayoutsRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(err, skip_all)]
    async fn list(&self, user_id: &RoxUserIdStr<'_>) -> Result<Vec<WorkspaceLayout>, Self::Err> {
        let rows = sqlx::query_as!(
            LayoutRow,
            r#"
            SELECT id, name, state as "state: Json<WorkspaceLayoutState>"
            FROM user_workspace_layout
            WHERE user_id = $1
            ORDER BY created_at, id
            "#,
            user_id.as_ref(),
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(WorkspaceLayout::from).collect())
    }

    #[tracing::instrument(err, skip_all)]
    async fn create(
        &self,
        user_id: &RoxUserIdStr<'_>,
        layout: &WorkspaceLayout,
        limit: i64,
    ) -> Result<StoreOutcome, Self::Err> {
        let mut tx = self.pool.begin().await?;
        // One create at a time per person: a count doesn't see layouts that
        // other transactions are still adding, and a retry that overlaps its
        // first try would find the name taken. A separate statement, so the
        // insert's snapshot starts after the wait.
        sqlx::query!(
            r#"SELECT pg_advisory_xact_lock(hashtextextended('workspace_layout:' || $1::text, 0))"#,
            user_id.as_ref(),
        )
        .execute(&mut *tx)
        .await?;

        let result = sqlx::query_as!(
            LayoutRow,
            r#"
            INSERT INTO user_workspace_layout (user_id, id, name, state)
            SELECT $1, $2, $3, $4
            WHERE (
                SELECT COUNT(*) FROM user_workspace_layout
                WHERE user_id = $1 AND id <> $2
            ) < $5
            ON CONFLICT (user_id, id) DO UPDATE
            SET name = EXCLUDED.name, state = EXCLUDED.state, updated_at = now()
            RETURNING id, name, state as "state: Json<WorkspaceLayoutState>"
            "#,
            user_id.as_ref(),
            layout.id,
            layout.name,
            Json(&layout.state) as _,
            limit,
        )
        .fetch_optional(&mut *tx)
        .await;

        let outcome = store_outcome(result)?;
        if matches!(outcome, StoreOutcome::Stored(_)) {
            tx.commit().await?;
        }
        Ok(outcome)
    }

    #[tracing::instrument(err, skip_all)]
    async fn update(
        &self,
        user_id: &RoxUserIdStr<'_>,
        id: Uuid,
        patch: &WorkspaceLayoutPatch,
    ) -> Result<StoreOutcome, Self::Err> {
        let result = sqlx::query_as!(
            LayoutRow,
            r#"
            UPDATE user_workspace_layout
            SET name = COALESCE($3, name),
                state = COALESCE($4, state),
                updated_at = now()
            WHERE user_id = $1 AND id = $2
            RETURNING id, name, state as "state: Json<WorkspaceLayoutState>"
            "#,
            user_id.as_ref(),
            id,
            patch.name.as_deref(),
            patch.state.as_ref().map(Json) as _,
        )
        .fetch_optional(&self.pool)
        .await;

        store_outcome(result)
    }

    #[tracing::instrument(err, skip_all)]
    async fn delete(&self, user_id: &RoxUserIdStr<'_>, id: Uuid) -> Result<(), Self::Err> {
        sqlx::query!(
            r#"DELETE FROM user_workspace_layout WHERE user_id = $1 AND id = $2"#,
            user_id.as_ref(),
            id,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
