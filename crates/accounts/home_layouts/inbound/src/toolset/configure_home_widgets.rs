//! ConfigureHomeWidgets: set up the mail and sessions widgets for a person.

use ai_toolset::{
    AsyncTool, RequestContext, ServiceContext, ToolAnnotated, ToolAnnotations, ToolResult,
};
use async_trait::async_trait;
use entity_access_core::ports::EntityAccessService;
use home_layouts_core::{
    models::HomeWidgetSpan,
    ports::{HomeLayoutsService, HomeWidgetsService},
    widgets::{
        HomeWidgetSettings, HomeWidgetSettingsPatch, MAIL_WIDGET, MailWidgetPatch, SESSIONS_WIDGET,
        SessionsWidgetPatch,
    },
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{HomeWidgetsToolContext, tool_error};

/// The Home widgets that can be configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfigurableWidget {
    /// The mail widget.
    Mail,
    /// The sessions widget.
    Sessions,
}

impl ConfigurableWidget {
    fn id(self) -> &'static str {
        match self {
            Self::Mail => MAIL_WIDGET,
            Self::Sessions => SESSIONS_WIDGET,
        }
    }
}

/// Whether and how wide a widget is on Home.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
pub struct WidgetPlace {
    /// The widget.
    pub widget: ConfigurableWidget,
    /// Whether Home shows it.
    pub shown: bool,
    /// How much of Home's width it takes. Left out, it stays as it is.
    #[serde(default)]
    pub width: Option<HomeWidgetSpan>,
}

/// Change the requesting person's Home widgets.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    title = "ConfigureHomeWidgets",
    description = "Set up the person's own mail and sessions widgets on Home, when they ask for it. Pass only what changes; everything left out stays as it is. `places` puts a widget on Home or takes it off, and sets its width. It changes only this person's Home, never the team's default. It cannot turn on remembering of actions or of the workspace: the person does that in the widget's own settings. The mail widget only prepares drafts; nothing here can make it send mail. Returns the settings now in force."
)]
pub struct ConfigureHomeWidgets {
    /// What the mail widget shows.
    #[serde(default)]
    pub mail: Option<MailWidgetPatch>,
    /// What the sessions widget shows.
    #[serde(default)]
    pub sessions: Option<SessionsWidgetPatch>,
    /// Which of the two are on Home, and how wide.
    #[serde(default)]
    pub places: Vec<WidgetPlace>,
}

/// The widgets after the change.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureHomeWidgetsResponse {
    /// What each widget shows now.
    pub settings: HomeWidgetSettings,
    /// Whether the mail widget is on Home.
    pub mail_shown: bool,
    /// Whether the sessions widget is on Home.
    pub sessions_shown: bool,
}

impl ToolAnnotated for ConfigureHomeWidgets {
    const ANNOTATIONS: ToolAnnotations =
        ToolAnnotations::destructive("Set up Home widgets").with_idempotent();
}

#[async_trait]
impl<L, W, A> AsyncTool<HomeWidgetsToolContext<L, W, A>> for ConfigureHomeWidgets
where
    L: HomeLayoutsService,
    W: HomeWidgetsService,
    A: EntityAccessService,
{
    type Output = ConfigureHomeWidgetsResponse;

    async fn call(
        &self,
        service_context: ServiceContext<HomeWidgetsToolContext<L, W, A>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let mut layouts = service_context.applicable(&request_context).await?;
        // The settings come first: a refused one leaves Home as it was.
        let settings = service_context
            .widgets
            .change(
                &request_context.user_id,
                HomeWidgetSettingsPatch {
                    mail: self.mail.clone(),
                    sessions: self.sessions.clone(),
                    tracking: None,
                },
            )
            .await
            .map_err(tool_error)?;

        let mut moved = false;
        for place in &self.places {
            if let Some(layout) = layouts.with_widget(place.widget.id(), place.shown, place.width) {
                layouts.personal = Some(layout);
                moved = true;
            }
        }
        if let Some(layout) = layouts.personal.clone().filter(|_| moved) {
            service_context
                .layouts
                .save_personal(request_context.user_id, layout)
                .await
                .map_err(tool_error)?;
        }

        Ok(ConfigureHomeWidgetsResponse {
            settings,
            mail_shown: layouts.shows(MAIL_WIDGET),
            sessions_shown: layouts.shows(SESSIONS_WIDGET),
        })
    }
}
