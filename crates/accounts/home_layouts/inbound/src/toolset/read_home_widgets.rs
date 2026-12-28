//! ReadHomeWidgets: the mail and sessions widgets as the person has them.

use ai_toolset::{
    AsyncTool, RequestContext, ServiceContext, ToolAnnotated, ToolAnnotations, ToolResult,
};
use async_trait::async_trait;
use entity_access_core::ports::EntityAccessService;
use home_layouts_core::{
    ports::{HomeLayoutsService, HomeWidgetsService},
    widgets::{
        HomeSurfaceSeen, HomeWidgetActionTotal, HomeWidgetSettings, MAIL_WIDGET, SESSIONS_WIDGET,
    },
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{HomeWidgetsToolContext, tool_error};

/// Read the requesting person's Home widgets.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(
    title = "ReadHomeWidgets",
    description = "Read how the person's two configurable Home widgets are set up: mail (latest incoming, mail that needs a reply, a brief, preparing a draft) and sessions (outcomes, next steps, approving or changing them). Also says whether each is on Home, where Home was last open and what each widget had to show there, and, only when the person lets it be remembered, how often each action was used in the last 30 days, the kinds of view open beside Home and the connected apps. Read it before ConfigureHomeWidgets. Use what it says to suggest settings, for example fewer rows on a phone or hiding a section that is never used, but change nothing the person did not ask for. A state of not_connected means the person has to connect a mailbox first."
)]
pub struct ReadHomeWidgets {}

/// The widgets as they are.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadHomeWidgetsResponse {
    /// What each widget shows.
    pub settings: HomeWidgetSettings,
    /// Whether the mail widget is on Home.
    pub mail_shown: bool,
    /// Whether the sessions widget is on Home.
    pub sessions_shown: bool,
    /// Where Home was last open, latest first. `mail-assistant` is the mail
    /// widget and `session-review` the sessions widget.
    pub surfaces: Vec<HomeSurfaceSeen>,
    /// How often each action was used in the last 30 days. Empty while the
    /// person does not let it be remembered.
    pub actions: Vec<HomeWidgetActionTotal>,
}

impl ToolAnnotated for ReadHomeWidgets {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("Read Home widgets");
}

#[async_trait]
impl<L, W, A> AsyncTool<HomeWidgetsToolContext<L, W, A>> for ReadHomeWidgets
where
    L: HomeLayoutsService,
    W: HomeWidgetsService,
    A: EntityAccessService,
{
    type Output = ReadHomeWidgetsResponse;

    async fn call(
        &self,
        service_context: ServiceContext<HomeWidgetsToolContext<L, W, A>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let layouts = service_context.applicable(&request_context).await?;
        let widgets = service_context
            .widgets
            .read(&request_context.user_id)
            .await
            .map_err(tool_error)?;
        Ok(ReadHomeWidgetsResponse {
            settings: widgets.settings,
            mail_shown: layouts.shows(MAIL_WIDGET),
            sessions_shown: layouts.shows(SESSIONS_WIDGET),
            surfaces: widgets.surfaces,
            actions: widgets.actions,
        })
    }
}
