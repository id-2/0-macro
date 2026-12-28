//! PostgreSQL implementation of the [`HomeLayoutsRepo`] port, on `home_layout`.

#[cfg(test)]
mod test;

use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool, types::Json};
use uuid::Uuid;

use home_layouts_core::models::{HomeLayout, HomeLayoutError, HomeWidgetPlacement};
use home_layouts_core::ports::{HomeLayoutOwner, HomeLayoutsRepo, StoredHomeLayouts};

type Widgets = Json<Vec<HomeWidgetPlacement>>;

fn to_layout(widgets: Option<Widgets>) -> Option<HomeLayout> {
    widgets.map(|Json(widgets)| HomeLayout { widgets })
}

/// PostgreSQL-backed Home layouts repository.
#[derive(Clone)]
pub struct PgHomeLayoutsRepo {
    pool: PgPool,
}

impl PgHomeLayoutsRepo {
    /// Create a repository backed by the given connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl HomeLayoutsRepo for PgHomeLayoutsRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(err, skip_all)]
    async fn applicable(
        &self,
        user_id: &RoxUserIdStr<'_>,
        team_id: Option<Uuid>,
    ) -> Result<StoredHomeLayouts, Self::Err> {
        let row = sqlx::query!(
            r#"
            SELECT
                (SELECT widgets FROM home_layout WHERE user_id = $1) as "personal: Widgets",
                (SELECT widgets FROM home_layout WHERE team_id = $2) as "team: Widgets",
                (
                    SELECT widgets FROM home_layout
                    WHERE user_id IS NULL AND team_id IS NULL
                ) as "global: Widgets"
            "#,
            user_id.as_ref(),
            team_id,
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(StoredHomeLayouts {
            personal: to_layout(row.personal),
            team: to_layout(row.team),
            global: to_layout(row.global),
        })
    }

    #[tracing::instrument(err, skip_all)]
    async fn replace(&self, owner: &HomeLayoutOwner, layout: &HomeLayout) -> Result<(), Self::Err> {
        match owner {
            HomeLayoutOwner::User(user_id) => {
                sqlx::query!(
                    r#"
                    INSERT INTO home_layout (user_id, widgets) VALUES ($1, $2)
                    ON CONFLICT (user_id) WHERE user_id IS NOT NULL
                    DO UPDATE SET widgets = EXCLUDED.widgets, updated_at = now()
                    "#,
                    user_id.as_ref(),
                    Json(&layout.widgets) as _,
                )
                .execute(&self.pool)
                .await?;
            }
            HomeLayoutOwner::Team(team_id) => {
                sqlx::query!(
                    r#"
                    INSERT INTO home_layout (team_id, widgets) VALUES ($1, $2)
                    ON CONFLICT (team_id) WHERE team_id IS NOT NULL
                    DO UPDATE SET widgets = EXCLUDED.widgets, updated_at = now()
                    "#,
                    team_id,
                    Json(&layout.widgets) as _,
                )
                .execute(&self.pool)
                .await?;
            }
        }

        Ok(())
    }

    #[tracing::instrument(err, skip_all)]
    async fn delete(&self, owner: &HomeLayoutOwner) -> Result<(), Self::Err> {
        match owner {
            HomeLayoutOwner::User(user_id) => {
                sqlx::query!(
                    r#"DELETE FROM home_layout WHERE user_id = $1"#,
                    user_id.as_ref(),
                )
                .execute(&self.pool)
                .await?;
            }
            HomeLayoutOwner::Team(team_id) => {
                sqlx::query!(r#"DELETE FROM home_layout WHERE team_id = $1"#, team_id)
                    .execute(&self.pool)
                    .await?;
            }
        }

        Ok(())
    }
}

/// Why the installation default was not changed.
#[derive(Debug, thiserror::Error)]
pub enum GlobalLayoutError {
    /// The layout is not one the app could have saved.
    #[error(transparent)]
    Layout(#[from] HomeLayoutError),
    /// The database refused.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// The installation default, before and after a change.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalLayoutChange {
    /// What it was.
    pub previous: Option<HomeLayout>,
    /// What it is once the caller's transaction commits.
    pub current: Option<HomeLayout>,
}

/// The installation default, as `conn`'s transaction sees it.
#[tracing::instrument(err, skip_all)]
pub async fn global_layout(conn: &mut PgConnection) -> Result<Option<HomeLayout>, sqlx::Error> {
    let widgets = sqlx::query_scalar!(
        r#"
        SELECT widgets as "widgets: Widgets" FROM home_layout
        WHERE user_id IS NULL AND team_id IS NULL
        "#,
    )
    .fetch_optional(conn)
    .await?;

    Ok(to_layout(widgets))
}

/// Set the installation default, or drop it with `None`. Runs inside the
/// caller's transaction, so the change and the caller's journal entry commit
/// together. The caller has already checked that the person may do this.
#[tracing::instrument(err, skip_all, fields(widgets = layout.as_ref().map(|layout| layout.widgets.len())))]
pub async fn replace_global_layout(
    conn: &mut PgConnection,
    layout: Option<HomeLayout>,
) -> Result<GlobalLayoutChange, GlobalLayoutError> {
    if let Some(layout) = &layout {
        layout.validate()?;
    }
    // One change at a time, so `previous` is what this change replaced even
    // when there was no row to lock.
    sqlx::query!(r#"SELECT pg_advisory_xact_lock(hashtextextended('home_layout:global', 0))"#)
        .execute(&mut *conn)
        .await?;
    let previous = global_layout(&mut *conn).await?;

    match &layout {
        Some(layout) => {
            sqlx::query!(
                r#"
                INSERT INTO home_layout (widgets) VALUES ($1)
                ON CONFLICT ((true)) WHERE user_id IS NULL AND team_id IS NULL
                DO UPDATE SET widgets = EXCLUDED.widgets, updated_at = now()
                "#,
                Json(&layout.widgets) as _,
            )
            .execute(&mut *conn)
            .await?;
        }
        None => {
            sqlx::query!(r#"DELETE FROM home_layout WHERE user_id IS NULL AND team_id IS NULL"#)
                .execute(&mut *conn)
                .await?;
        }
    }

    Ok(GlobalLayoutChange {
        previous,
        current: layout,
    })
}
