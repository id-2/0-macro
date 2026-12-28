//! Composition of the Home widget tools, wired as the authentication service
//! wires its `/user/home-layout` and `/user/home-widgets` routes.

use super::*;
use {
    home_layouts_core::service::HomeLayoutsServiceImpl,
    home_layouts_core::service::HomeWidgetsServiceImpl,
    home_layouts_inbound::toolset::HomeWidgetsToolContext,
    home_layouts_outbound::pg_home_layouts_repo::PgHomeLayoutsRepo,
    home_layouts_outbound::pg_home_widgets_repo::PgHomeWidgetsRepo,
};

/// Context of `ReadHomeWidgets` and `ConfigureHomeWidgets`.
pub type ToolHomeWidgetsToolContext = HomeWidgetsToolContext<
    HomeLayoutsServiceImpl<PgHomeLayoutsRepo>,
    HomeWidgetsServiceImpl<PgHomeWidgetsRepo>,
    ToolEntityAccessService,
>;

/// Compose the Home widget tools.
pub fn build_home_widgets_tool_context(
    pool: sqlx::PgPool,
    access: Arc<ToolEntityAccessService>,
) -> ToolHomeWidgetsToolContext {
    HomeWidgetsToolContext {
        layouts: Arc::new(HomeLayoutsServiceImpl::new(PgHomeLayoutsRepo::new(
            pool.clone(),
        ))),
        widgets: Arc::new(HomeWidgetsServiceImpl::new(PgHomeWidgetsRepo::new(pool))),
        access,
    }
}
