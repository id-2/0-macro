//! What the configurable Home widgets show, and what is known about their use.

#[cfg(test)]
mod test;

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::models::{HomeLayoutError, MAX_WIDGETS, is_widget_id};

/// The web app's id of the mail widget.
pub const MAIL_WIDGET: &str = "mail-assistant";
/// The web app's id of the sessions widget.
pub const SESSIONS_WIDGET: &str = "session-review";
/// The most rows a section of a widget lists.
pub const MAX_ROWS: u8 = 10;
/// The most kinds of view, or of connected app, a report names.
pub const MAX_NAMES: usize = 32;
/// How many days of action counts are kept and read.
pub const ACTION_DAYS: i32 = 30;

const DEFAULT_ROWS: u8 = 5;
const MAX_ACTION_KINDS: usize = 32;
const MAX_ACTION_COUNT: u16 = 1_000;

/// What the mail widget shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(default, rename_all = "camelCase")]
pub struct MailWidgetSettings {
    /// The latest incoming mail.
    pub incoming: bool,
    /// Mail that needs the person's reply.
    pub needs_reply: bool,
    /// The brief: how much needs a reply, waits for an answer or is due.
    pub brief: bool,
    /// The button that prepares a reply draft. It never sends.
    pub drafts: bool,
    /// How many rows each list has, 1 to 10.
    pub rows: u8,
}

impl Default for MailWidgetSettings {
    fn default() -> Self {
        Self {
            incoming: true,
            needs_reply: true,
            brief: true,
            drafts: true,
            rows: DEFAULT_ROWS,
        }
    }
}

/// What the sessions widget shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(default, rename_all = "camelCase")]
pub struct SessionsWidgetSettings {
    /// Sessions that wait for the person.
    pub waiting: bool,
    /// Sessions whose agent has finished.
    pub finished: bool,
    /// The next steps an agent proposed, with the buttons that answer them.
    pub next_steps: bool,
    /// How many sessions are listed, 1 to 10.
    pub rows: u8,
}

impl Default for SessionsWidgetSettings {
    fn default() -> Self {
        Self {
            waiting: true,
            finished: true,
            next_steps: true,
            rows: DEFAULT_ROWS,
        }
    }
}

/// What the person lets Home remember beyond where its widgets are. Both are
/// off until the person turns them on, and turning one off deletes what it
/// had collected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(default, rename_all = "camelCase")]
pub struct HomeWidgetTracking {
    /// How often each action of a widget is used.
    pub actions: bool,
    /// The kinds of view open beside Home, and the connected apps.
    pub workspace: bool,
}

/// One person's settings for the configurable Home widgets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(default, rename_all = "camelCase")]
pub struct HomeWidgetSettings {
    /// The mail widget.
    pub mail: MailWidgetSettings,
    /// The sessions widget.
    pub sessions: SessionsWidgetSettings,
    /// What may be remembered.
    pub tracking: HomeWidgetTracking,
}

/// A change to the mail widget. What it leaves out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct MailWidgetPatch {
    /// Show the latest incoming mail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incoming: Option<bool>,
    /// Show mail that needs the person's reply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs_reply: Option<bool>,
    /// Show the brief: counts of mail to answer, awaiting an answer and due.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brief: Option<bool>,
    /// Show the button that prepares a reply draft. It never sends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drafts: Option<bool>,
    /// How many rows each list has, 1 to 10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u8>,
}

/// A change to the sessions widget. What it leaves out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct SessionsWidgetPatch {
    /// Show sessions that wait for the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<bool>,
    /// Show sessions whose agent has finished.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished: Option<bool>,
    /// Show the proposed next steps and the buttons that answer them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_steps: Option<bool>,
    /// How many sessions are listed, 1 to 10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u8>,
}

/// A change to what may be remembered. Only the person makes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct HomeWidgetTrackingPatch {
    /// Remember how often each action is used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<bool>,
    /// Remember the kinds of view open beside Home and the connected apps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<bool>,
}

/// A change to a person's widget settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct HomeWidgetSettingsPatch {
    /// The mail widget.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail: Option<MailWidgetPatch>,
    /// The sessions widget.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions: Option<SessionsWidgetPatch>,
    /// What may be remembered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracking: Option<HomeWidgetTrackingPatch>,
}

impl HomeWidgetSettingsPatch {
    /// Checks that every number is in its range.
    pub fn validate(&self) -> Result<(), HomeLayoutError> {
        let rows = [
            self.mail.as_ref().and_then(|mail| mail.rows),
            self.sessions.as_ref().and_then(|sessions| sessions.rows),
        ];
        if rows
            .into_iter()
            .flatten()
            .any(|rows| !(1..=MAX_ROWS).contains(&rows))
        {
            return Err(HomeLayoutError::Invalid("a widget lists 1 to 10 rows"));
        }
        Ok(())
    }
}

/// Where Home is open.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
    strum::AsRefStr,
    strum::EnumString,
)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum HomeSurface {
    /// The desktop app.
    Desktop,
    /// A browser on a computer.
    Browser,
    /// A phone or tablet, in the app or a browser.
    Phone,
}

/// What a widget had to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum HomeWidgetState {
    /// It lists something.
    Ready,
    /// There is nothing to list.
    Empty,
    /// Its data could not be read.
    Error,
    /// The account it reads is not connected.
    NotConnected,
    /// The person may not use what it reads.
    NoAccess,
}

/// One widget on one surface. Its position in the list is its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
pub struct HomeWidgetSighting {
    /// The web app's id for the widget.
    pub id: String,
    /// What it had to show, for the widgets that say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<HomeWidgetState>,
}

/// What a person can do in a configurable widget.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
    strum::AsRefStr,
    strum::EnumString,
)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum HomeWidgetAction {
    /// Open a row.
    OpenItem,
    /// Have a reply draft prepared.
    PrepareDraft,
    /// Send an agent on with its next steps.
    Approve,
    /// Send an agent on with a comment.
    RequestChange,
    /// Change the widget's settings.
    Configure,
}

/// How often one action of one widget was used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
pub struct HomeWidgetActionCount {
    /// The web app's id for the widget.
    pub widget: String,
    /// The action.
    pub action: HomeWidgetAction,
    /// How many times.
    pub count: u16,
}

/// What surrounds Home: kinds and names only, never titles, ids or content.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HomeWorkspace {
    /// The kinds of view open beside Home, such as `email` or `task`.
    pub views: Vec<String>,
    /// The outside apps the person has connected, by their short name.
    pub connected_apps: Vec<String>,
}

/// What one surface saw since its last report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HomeSurfaceReport {
    /// Where Home is open.
    pub surface: HomeSurface,
    /// The widgets it shows, first to last.
    pub widgets: Vec<HomeWidgetSighting>,
    /// What was used since the last report. Dropped unless the person lets
    /// actions be remembered.
    #[serde(default)]
    pub actions: Vec<HomeWidgetActionCount>,
    /// What surrounds Home. Dropped unless the person lets it be remembered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<HomeWorkspace>,
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

impl HomeSurfaceReport {
    /// Leaves out actions of widgets that are not configurable. A caller could
    /// otherwise add a row for every name it makes up, and an app newer than
    /// the server would have its whole report refused.
    pub fn keep_known_actions(&mut self) {
        self.actions
            .retain(|used| [MAIL_WIDGET, SESSIONS_WIDGET].contains(&used.widget.as_str()));
    }

    /// Checks that the report is bounded and carries only names.
    pub fn validate(&self) -> Result<(), HomeLayoutError> {
        if self.widgets.len() > MAX_WIDGETS
            || !self.widgets.iter().all(|widget| is_widget_id(&widget.id))
        {
            return Err(HomeLayoutError::Invalid("a reported widget is not valid"));
        }
        let mut seen = HashSet::new();
        if self.actions.len() > MAX_ACTION_KINDS
            || !self.actions.iter().all(|used| {
                is_widget_id(&used.widget)
                    && (1..=MAX_ACTION_COUNT).contains(&used.count)
                    && seen.insert((&used.widget, used.action))
            })
        {
            return Err(HomeLayoutError::Invalid("a reported action is not valid"));
        }
        let names = self
            .workspace
            .iter()
            .flat_map(|workspace| [&workspace.views, &workspace.connected_apps]);
        for names in names {
            if names.len() > MAX_NAMES || !names.iter().all(|name| is_name(name)) {
                return Err(HomeLayoutError::Invalid("a reported name is not valid"));
            }
        }
        Ok(())
    }
}

/// The last report of one surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct HomeSurfaceSeen {
    /// Where Home was open.
    pub surface: HomeSurface,
    /// The widgets it showed, first to last. A widget not listed was hidden.
    pub widgets: Vec<HomeWidgetSighting>,
    /// What surrounded Home, when the person lets it be remembered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<HomeWorkspace>,
    /// When it reported.
    pub seen_at: DateTime<Utc>,
}

/// How often one action was used in the last 30 days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
pub struct HomeWidgetActionTotal {
    /// The web app's id for the widget.
    pub widget: String,
    /// The action.
    pub action: HomeWidgetAction,
    /// How many times.
    pub count: i64,
}

/// A person's widget settings with everything remembered about their use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HomeWidgets {
    /// The settings.
    pub settings: HomeWidgetSettings,
    /// The last report of each surface, latest first.
    pub surfaces: Vec<HomeSurfaceSeen>,
    /// What was used in the last 30 days, most used first.
    pub actions: Vec<HomeWidgetActionTotal>,
}
