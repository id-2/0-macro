//! AI tools that read and set a person's configurable Home widgets.

mod configure_home_widgets;
mod read_home_widgets;

#[cfg(test)]
mod test;

pub use configure_home_widgets::{
    ConfigurableWidget, ConfigureHomeWidgets, ConfigureHomeWidgetsResponse, WidgetPlace,
};
pub use read_home_widgets::{ReadHomeWidgets, ReadHomeWidgetsResponse};

use std::sync::Arc;

use ai_toolset::{AsyncToolCollection, RequestContext, ToolCallError, ToolResult};
use entity_access_core::{models::MemberTeamRole, ports::EntityAccessService};
use entity_access_inbound::axum_extractors::user_team_receipt;
use home_layouts_core::{
    models::{ApplicableHomeLayouts, HomeLayoutError},
    ports::{HomeLayoutsService, HomeWidgetsService},
};

/// Services the Home widget tools share.
pub struct HomeWidgetsToolContext<L, W, A> {
    /// Which widgets Home shows.
    pub layouts: Arc<L>,
    /// What the configurable ones show.
    pub widgets: Arc<W>,
    /// Finds the caller's team, whose default layout may be in effect.
    pub access: Arc<A>,
}

impl<L, W, A> Clone for HomeWidgetsToolContext<L, W, A> {
    fn clone(&self) -> Self {
        Self {
            layouts: self.layouts.clone(),
            widgets: self.widgets.clone(),
            access: self.access.clone(),
        }
    }
}

impl<L: HomeLayoutsService, W, A: EntityAccessService> HomeWidgetsToolContext<L, W, A> {
    async fn applicable(&self, request: &RequestContext) -> ToolResult<ApplicableHomeLayouts> {
        let team =
            user_team_receipt::<MemberTeamRole, A>(self.access.as_ref(), request.user_id.clone())
                .await
                .map_err(|error| ToolCallError {
                    description: "Could not check the person's team; try again.".to_string(),
                    internal_error: error.into(),
                })?;
        self.layouts
            .applicable(&request.user_id, team)
            .await
            .map_err(tool_error)
    }
}

/// The Home widget tools.
pub fn home_widgets_toolset<L, W, A>() -> AsyncToolCollection<HomeWidgetsToolContext<L, W, A>>
where
    L: HomeLayoutsService,
    W: HomeWidgetsService,
    A: EntityAccessService,
{
    AsyncToolCollection::new()
        .add_tool::<ReadHomeWidgets, HomeWidgetsToolContext<L, W, A>>()
        .add_tool::<ConfigureHomeWidgets, HomeWidgetsToolContext<L, W, A>>()
}

/// What a refused or failed call tells the model.
fn tool_error(error: HomeLayoutError) -> ToolCallError {
    let description = match &error {
        HomeLayoutError::Invalid(_) => error.to_string(),
        HomeLayoutError::Internal(_) => {
            "The Home widgets could not be read or saved; try again later.".to_string()
        }
    };
    ToolCallError {
        description,
        internal_error: error.into(),
    }
}
