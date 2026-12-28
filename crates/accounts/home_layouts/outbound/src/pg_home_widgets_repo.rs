//! PostgreSQL implementation of the [`HomeWidgetsRepo`] port, on
//! `home_widget_settings`, `home_widget_surface` and `home_widget_action`.

#[cfg(test)]
mod test;

use home_layouts_core::ports::HomeWidgetsRepo;
use home_layouts_core::widgets::{
    ACTION_DAYS, HomeSurfaceReport, HomeSurfaceSeen, HomeWidgetActionTotal, HomeWidgetSettings,
    HomeWidgetSettingsPatch, HomeWidgetSighting, HomeWidgets, HomeWorkspace,
};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgPool, types::Json};

/// PostgreSQL-backed widget settings repository.
#[derive(Clone)]
pub struct PgHomeWidgetsRepo {
    pool: PgPool,
}

impl PgHomeWidgetsRepo {
    /// Create a repository backed by the given connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// A stored name this version does not know. A newer one wrote it, so the row
/// is left out rather than failing the read.
fn known<T: std::str::FromStr>(name: &str) -> Option<T> {
    name.parse()
        .inspect_err(|_| tracing::warn!(name, "unknown stored Home widget name"))
        .ok()
}

impl HomeWidgetsRepo for PgHomeWidgetsRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(err, skip_all)]
    async fn read(&self, user_id: &RoxUserIdStr<'_>) -> Result<HomeWidgets, Self::Err> {
        let user_id = user_id.as_ref();
        // The settings hold only what the person chose; the rest is default.
        let settings = sqlx::query_scalar!(
            r#"
            SELECT settings as "settings: Json<HomeWidgetSettings>"
            FROM home_widget_settings WHERE user_id = $1
            "#,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await?
        .map(|Json(settings)| settings)
        .unwrap_or_default();

        let surfaces = sqlx::query!(
            r#"
            SELECT
                surface,
                widgets as "widgets: Json<Vec<HomeWidgetSighting>>",
                workspace as "workspace: Json<HomeWorkspace>",
                seen_at
            FROM home_widget_surface WHERE user_id = $1
            ORDER BY seen_at DESC, surface
            "#,
            user_id,
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .filter_map(|row| {
            Some(HomeSurfaceSeen {
                surface: known(&row.surface)?,
                widgets: row.widgets.0,
                workspace: row.workspace.map(|Json(workspace)| workspace),
                seen_at: row.seen_at,
            })
        })
        .collect();

        let actions = sqlx::query!(
            r#"
            SELECT widget_id, action, SUM(uses)::bigint as "count!"
            FROM home_widget_action
            WHERE user_id = $1 AND day > CURRENT_DATE - $2::int
            GROUP BY widget_id, action
            ORDER BY 3 DESC, widget_id, action
            "#,
            user_id,
            ACTION_DAYS,
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .filter_map(|row| {
            Some(HomeWidgetActionTotal {
                action: known(&row.action)?,
                widget: row.widget_id,
                count: row.count,
            })
        })
        .collect();

        Ok(HomeWidgets {
            settings,
            surfaces,
            actions,
        })
    }

    #[tracing::instrument(err, skip_all)]
    async fn change(
        &self,
        user_id: &RoxUserIdStr<'_>,
        patch: &HomeWidgetSettingsPatch,
    ) -> Result<HomeWidgetSettings, Self::Err> {
        let user_id = user_id.as_ref();
        let mut tx = self.pool.begin().await?;
        // One statement, so a change by the person and one by their agent
        // both hold.
        let Json(settings) = sqlx::query_scalar!(
            r#"
            INSERT INTO home_widget_settings AS kept (user_id, settings) VALUES ($1, $2)
            ON CONFLICT (user_id) DO UPDATE SET
                settings = jsonb_build_object(
                    'mail',
                    COALESCE(kept.settings->'mail', '{}') || COALESCE(EXCLUDED.settings->'mail', '{}'),
                    'sessions',
                    COALESCE(kept.settings->'sessions', '{}') || COALESCE(EXCLUDED.settings->'sessions', '{}'),
                    'tracking',
                    COALESCE(kept.settings->'tracking', '{}') || COALESCE(EXCLUDED.settings->'tracking', '{}')
                ),
                updated_at = now()
            RETURNING settings as "settings: Json<HomeWidgetSettings>"
            "#,
            user_id,
            Json(patch) as _,
        )
        .fetch_one(&mut *tx)
        .await?;

        if !settings.tracking.actions {
            sqlx::query!(
                r#"DELETE FROM home_widget_action WHERE user_id = $1"#,
                user_id,
            )
            .execute(&mut *tx)
            .await?;
        }
        if !settings.tracking.workspace {
            sqlx::query!(
                r#"
                UPDATE home_widget_surface SET workspace = NULL
                WHERE user_id = $1 AND workspace IS NOT NULL
                "#,
                user_id,
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        Ok(settings)
    }

    #[tracing::instrument(err, skip_all)]
    async fn record(
        &self,
        user_id: &RoxUserIdStr<'_>,
        report: &HomeSurfaceReport,
    ) -> Result<(), Self::Err> {
        let user_id = user_id.as_ref();
        let mut tx = self.pool.begin().await?;
        // The lock makes a report wait for a change of the tracking choices,
        // so none is stored after what it adds to was deleted.
        let tracking = sqlx::query_scalar!(
            r#"
            SELECT settings as "settings: Json<HomeWidgetSettings>"
            FROM home_widget_settings WHERE user_id = $1
            FOR SHARE
            "#,
            user_id,
        )
        .fetch_optional(&mut *tx)
        .await?
        .map(|Json(settings)| settings.tracking)
        .unwrap_or_default();

        let workspace = report.workspace.as_ref().filter(|_| tracking.workspace);
        sqlx::query!(
            r#"
            INSERT INTO home_widget_surface (user_id, surface, widgets, workspace)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (user_id, surface) DO UPDATE SET
                widgets = EXCLUDED.widgets,
                workspace = EXCLUDED.workspace,
                seen_at = now()
            "#,
            user_id,
            report.surface.as_ref(),
            Json(&report.widgets) as _,
            workspace.map(Json) as _,
        )
        .execute(&mut *tx)
        .await?;

        if tracking.actions && !report.actions.is_empty() {
            let widgets: Vec<String> = report
                .actions
                .iter()
                .map(|used| used.widget.clone())
                .collect();
            let actions: Vec<String> = report
                .actions
                .iter()
                .map(|used| used.action.as_ref().to_string())
                .collect();
            let uses: Vec<i32> = report
                .actions
                .iter()
                .map(|used| i32::from(used.count))
                .collect();
            // Ordered, so two reports at once take the rows in one order.
            sqlx::query!(
                r#"
                INSERT INTO home_widget_action AS kept (user_id, widget_id, action, day, uses)
                SELECT $1, used.widget_id, used.action, CURRENT_DATE, used.uses
                FROM UNNEST($2::text[], $3::text[], $4::int[]) AS used(widget_id, action, uses)
                ORDER BY used.widget_id, used.action
                ON CONFLICT (user_id, widget_id, action, day)
                DO UPDATE SET uses = kept.uses + EXCLUDED.uses
                "#,
                user_id,
                &widgets,
                &actions,
                &uses,
            )
            .execute(&mut *tx)
            .await?;
        }
        if tracking.actions {
            sqlx::query!(
                r#"
                DELETE FROM home_widget_action
                WHERE user_id = $1 AND day <= CURRENT_DATE - $2::int
                "#,
                user_id,
                ACTION_DAYS,
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await
    }
}
