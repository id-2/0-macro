//! Domain models and validation for Home layouts.

#[cfg(test)]
mod test;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The most widgets a layout can list.
pub const MAX_WIDGETS: usize = 64;
/// The longest widget id, in bytes.
pub const MAX_WIDGET_ID_BYTES: usize = 64;

/// How much of Home's width a widget takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "toolset", derive(schemars::JsonSchema))]
pub enum HomeWidgetSpan {
    /// A third of the width.
    #[serde(rename = "1/3")]
    Third,
    /// Half of the width.
    #[serde(rename = "1/2")]
    Half,
    /// Two thirds of the width.
    #[serde(rename = "2/3")]
    TwoThirds,
    /// The whole width.
    #[serde(rename = "full")]
    Full,
}

/// One widget's place in a layout. Its position in the list is its order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HomeWidgetPlacement {
    /// The web app's id for the widget.
    pub id: String,
    /// Whether Home shows it.
    pub enabled: bool,
    /// How wide it is.
    pub span: HomeWidgetSpan,
}

/// The widgets Home shows, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HomeLayout {
    /// The widgets, first to last. Never empty.
    pub widgets: Vec<HomeWidgetPlacement>,
}

/// Every layout that can apply to a person. The first present one of
/// personal, team and global is the one in effect; with none, the app's
/// built-in layout is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplicableHomeLayouts {
    /// The person's own layout.
    pub personal: Option<HomeLayout>,
    /// Their team's default.
    pub team: Option<HomeLayout>,
    /// The installation's default.
    pub global: Option<HomeLayout>,
    /// The team `team` belongs to, when the person is on one.
    pub team_id: Option<Uuid>,
    /// Whether the person may change the team's default.
    pub can_edit_team: bool,
}

impl ApplicableHomeLayouts {
    /// The layout in effect with one widget shown or hidden, or `None` when it
    /// already is as asked. A widget keeps its place, and a new one goes last.
    /// With only the built-in layout in effect the result names just this
    /// widget: the web app fills in the others.
    #[must_use]
    pub fn with_widget(
        &self,
        id: &str,
        shown: bool,
        span: Option<HomeWidgetSpan>,
    ) -> Option<HomeLayout> {
        let current = self
            .personal
            .as_ref()
            .or(self.team.as_ref())
            .or(self.global.as_ref());
        let mut widgets = current.map_or_else(Vec::new, |layout| layout.widgets.clone());
        match widgets.iter_mut().find(|widget| widget.id == id) {
            Some(widget) => {
                widget.enabled = shown;
                widget.span = span.unwrap_or(widget.span);
            }
            None if shown => widgets.push(HomeWidgetPlacement {
                id: id.to_string(),
                enabled: true,
                span: span.unwrap_or(HomeWidgetSpan::Half),
            }),
            // Off unless a layout says otherwise.
            None => return None,
        }
        let unchanged = current.is_some_and(|layout| layout.widgets == widgets);
        (!unchanged).then_some(HomeLayout { widgets })
    }

    /// Whether the layout in effect shows the widget. A widget that no layout
    /// names is off.
    #[must_use]
    pub fn shows(&self, id: &str) -> bool {
        self.personal
            .as_ref()
            .or(self.team.as_ref())
            .or(self.global.as_ref())
            .is_some_and(|layout| {
                layout
                    .widgets
                    .iter()
                    .any(|widget| widget.id == id && widget.enabled)
            })
    }
}

/// Errors returned by the Home layouts service.
#[derive(Debug, thiserror::Error)]
pub enum HomeLayoutError {
    /// The widgets are not ones the app could have saved.
    #[error("invalid Home layout: {0}")]
    Invalid(&'static str),
    /// Any other internal error.
    #[error("internal Home layout error: {0:?}")]
    Internal(rootcause::Report),
}

pub(crate) fn is_widget_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_WIDGET_ID_BYTES
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

impl HomeLayout {
    /// Checks that the layout is bounded and names each widget once. Every
    /// write runs it, the installation default's included.
    pub fn validate(&self) -> Result<(), HomeLayoutError> {
        if self.widgets.is_empty() || self.widgets.len() > MAX_WIDGETS {
            return Err(HomeLayoutError::Invalid("wrong number of widgets"));
        }

        if !self.widgets.iter().all(|widget| is_widget_id(&widget.id)) {
            return Err(HomeLayoutError::Invalid("a widget's id is not valid"));
        }

        let mut seen = HashSet::new();
        if !self.widgets.iter().all(|widget| seen.insert(&widget.id)) {
            return Err(HomeLayoutError::Invalid("a widget is listed twice"));
        }

        Ok(())
    }
}
