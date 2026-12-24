//! Domain models and validation for workspace layouts.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The most layouts one person can save.
pub const MAX_LAYOUTS_PER_USER: i64 = 50;
/// The longest layout name, in characters.
pub const MAX_NAME_CHARS: usize = 100;
/// The most tabs a layout can hold.
pub const MAX_TABS: usize = 50;
/// The longest tab title, in characters.
pub const MAX_TITLE_CHARS: usize = 500;
/// The longest tab URL, in bytes.
pub const MAX_URL_BYTES: usize = 4096;
/// The most splits one tab can hold.
pub const MAX_SPLITS: usize = 64;
/// The most sizes all splits of one tab can hold together.
pub const MAX_SIZES: usize = 2 * MAX_SPLITS;

/// One tab of a saved layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayoutTab {
    /// The tab's title when it was saved, shown until the tab is opened.
    pub title: Option<String>,
    /// The tab's panes and how they tile, as an app-relative URL.
    pub url: String,
    /// How many panes the tab holds.
    pub pane_count: u32,
    /// Each split's sizes as fractions of its length, in the depth-first
    /// order of the splits in `url`. Empty for a tab with a single pane.
    pub sizes: Vec<Vec<f64>>,
}

/// The tabs a layout restores and the one it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayoutState {
    /// The index of the tab to show.
    pub active_tab: u32,
    /// The tabs, in order. Never empty.
    pub tabs: Vec<WorkspaceLayoutTab>,
}

/// A layout a person saved under a name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayout {
    /// The layout's id, picked by the client that created it.
    pub id: Uuid,
    /// The person's name for it, unique among their layouts ignoring case.
    pub name: String,
    /// The tabs it restores.
    pub state: WorkspaceLayoutState,
}

/// The parts of a layout to change; an absent one stays as it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayoutPatch {
    /// The new name.
    pub name: Option<String>,
    /// The new tabs.
    pub state: Option<WorkspaceLayoutState>,
}

/// Errors returned by the workspace layouts service.
#[derive(Debug, thiserror::Error)]
pub enum WorkspaceLayoutError {
    /// The name is empty or too long.
    #[error("a layout name must be 1 to {MAX_NAME_CHARS} characters")]
    InvalidName,
    /// The tabs are not ones the app could have saved.
    #[error("invalid layout: {0}")]
    InvalidState(&'static str),
    /// The person has no layout with this id.
    #[error("layout not found")]
    NotFound,
    /// The person already has a layout with this name.
    #[error("a layout with this name already exists")]
    NameTaken,
    /// The person has saved as many layouts as they can.
    #[error("you can save at most {MAX_LAYOUTS_PER_USER} layouts")]
    LimitReached,
    /// Any other internal error.
    #[error("internal workspace layout error: {0:?}")]
    Internal(rootcause::Report),
}

/// `name` without surrounding whitespace, when it is a valid layout name.
pub(crate) fn validated_name(name: &str) -> Result<String, WorkspaceLayoutError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS || name.contains('\0') {
        return Err(WorkspaceLayoutError::InvalidName);
    }

    Ok(name.to_string())
}

/// A path that stays inside the app: a browser resolves `//host` and
/// `/\host` to another site.
fn is_app_path(url: &str) -> bool {
    let mut chars = url.chars();

    chars.next() == Some('/')
        && !matches!(chars.next(), Some('/' | '\\'))
        && !url.contains(char::is_control)
}

fn validate_tab(tab: &WorkspaceLayoutTab) -> Result<(), WorkspaceLayoutError> {
    if tab.url.len() > MAX_URL_BYTES || !is_app_path(&tab.url) {
        return Err(WorkspaceLayoutError::InvalidState(
            "a tab's url must be a path inside the app",
        ));
    }

    let title = tab.title.as_deref().unwrap_or_default();
    if title.chars().count() > MAX_TITLE_CHARS || title.contains('\0') {
        return Err(WorkspaceLayoutError::InvalidState(
            "a tab's title is not valid",
        ));
    }

    if tab.pane_count == 0 {
        return Err(WorkspaceLayoutError::InvalidState("a tab has no panes"));
    }

    let bounded =
        tab.sizes.len() <= MAX_SPLITS && tab.sizes.iter().map(Vec::len).sum::<usize>() <= MAX_SIZES;
    let fractions = tab
        .sizes
        .iter()
        .flatten()
        .all(|size| *size > 0.0 && *size <= 1.0);
    if !bounded || !fractions {
        return Err(WorkspaceLayoutError::InvalidState(
            "a tab's sizes are not valid",
        ));
    }

    Ok(())
}

/// Checks that `state` is bounded and that its tabs stay inside the app.
pub(crate) fn validate_state(state: &WorkspaceLayoutState) -> Result<(), WorkspaceLayoutError> {
    if state.tabs.is_empty() || state.tabs.len() > MAX_TABS {
        return Err(WorkspaceLayoutError::InvalidState("wrong number of tabs"));
    }

    if state.active_tab as usize >= state.tabs.len() {
        return Err(WorkspaceLayoutError::InvalidState(
            "the active tab does not exist",
        ));
    }

    state.tabs.iter().try_for_each(validate_tab)
}
