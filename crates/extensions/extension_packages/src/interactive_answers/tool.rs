//! The `present` tool: check a model-supplied view and return it with its
//! text version.

use dynamic_ui::{ButtonAction, View, Widget, decode_view, is_safe_https_url, view_to_markdown};
use serde_json::{Value, json};

use super::markdown_policy::check_markdown;

/// Largest input, as serialized JSON.
pub const MAX_INPUT_BYTES: usize = 64 * 1024;
/// Most widgets in one view, containers included.
pub const MAX_WIDGETS: usize = 24;
/// Deepest container nesting: a top-level widget is depth 1.
pub const MAX_DEPTH: usize = 3;
/// Largest `text` of the result, the host's cut (contract section 9.2).
pub const MAX_TEXT_BYTES: usize = 4 * 1024;

/// The package settings the tool reads. A missing or mistyped value keeps the
/// default `true`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardSettings {
    /// Setting `allow-charts`.
    pub allow_charts: bool,
    /// Setting `allow-choices`.
    pub allow_choices: bool,
}

impl Default for CardSettings {
    fn default() -> Self {
        Self {
            allow_charts: true,
            allow_choices: true,
        }
    }
}

impl CardSettings {
    /// Reads the install's settings object.
    pub fn from_settings(settings: &Value) -> Self {
        let flag = |key: &str| settings.get(key).and_then(Value::as_bool).unwrap_or(true);
        Self {
            allow_charts: flag("allow-charts"),
            allow_choices: flag("allow-choices"),
        }
    }
}

/// Closed failure codes, from the platform's error codes (contract 6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolErrorCode {
    /// The input is malformed, too large or not allowed in a view.
    InvalidInput,
    /// The view uses a widget the person switched off in the settings.
    PolicyDenied,
}

impl ToolErrorCode {
    /// Wire form.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::PolicyDenied => "policy_denied",
        }
    }
}

/// A refused call: a code and a problem that names a place, never content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolError {
    /// Closed code.
    pub code: ToolErrorCode,
    /// What to fix, for the model.
    pub problem: String,
}

impl ToolError {
    fn invalid(problem: impl Into<String>) -> Self {
        Self {
            code: ToolErrorCode::InvalidInput,
            problem: problem.into(),
        }
    }
}

/// A result: `text` for the model, `data` for the chat card.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolOutput {
    /// Plain text, at most [`MAX_TEXT_BYTES`].
    pub text: String,
    /// `{ cardId, view, markdown }`: the decoded view and its full text version.
    pub data: Value,
}

/// Runs `present` for one call. Pure: safe to repeat for the same `call_id`.
pub fn present(
    call_id: &str,
    input: &Value,
    settings: &CardSettings,
) -> Result<ToolOutput, ToolError> {
    let size = serde_json::to_vec(input).map_or(usize::MAX, |bytes| bytes.len());
    if size > MAX_INPUT_BYTES {
        return Err(ToolError::invalid(format!(
            "input should be at most {MAX_INPUT_BYTES} bytes"
        )));
    }
    let raw = input
        .get("view")
        .ok_or_else(|| ToolError::invalid("input is missing \"view\""))?;
    let view = decode_view(raw).map_err(ToolError::invalid)?;
    let mut count = 0;
    let mut has_choice = false;
    for (index, widget) in view.widgets.iter().enumerate() {
        check_widget(
            widget,
            &format!("view.widgets[{index}]"),
            1,
            settings,
            &mut count,
            &mut has_choice,
        )?;
    }
    if count == 0 {
        return Err(ToolError::invalid(
            "view.widgets should hold at least one widget",
        ));
    }
    let markdown = view_to_markdown(&view);
    Ok(ToolOutput {
        text: model_text(call_id, has_choice, &markdown),
        data: json!({ "cardId": call_id, "view": view_json(&view), "markdown": markdown }),
    })
}

fn view_json(view: &View) -> Value {
    serde_json::to_value(view).expect("a decoded view serializes")
}

fn check_widget(
    widget: &Widget,
    place: &str,
    depth: usize,
    settings: &CardSettings,
    count: &mut usize,
    has_choice: &mut bool,
) -> Result<(), ToolError> {
    *count += 1;
    if *count > MAX_WIDGETS {
        return Err(ToolError::invalid(format!(
            "view should hold at most {MAX_WIDGETS} widgets"
        )));
    }
    if depth > MAX_DEPTH {
        return Err(ToolError::invalid(format!(
            "{place} should be nested at most {MAX_DEPTH} levels deep"
        )));
    }
    match widget {
        Widget::Md { markdown } => check_markdown(markdown, place).map_err(ToolError::invalid),
        Widget::Chart { .. } if !settings.allow_charts => Err(ToolError {
            code: ToolErrorCode::PolicyDenied,
            problem: format!("{place} is a chart, which the person switched off; use md"),
        }),
        Widget::Chart { .. } => Ok(()),
        Widget::Choice { .. } if !settings.allow_choices => Err(ToolError {
            code: ToolErrorCode::PolicyDenied,
            problem: format!("{place} is a choice, which the person switched off; ask in text"),
        }),
        Widget::Choice { .. } => {
            *has_choice = true;
            Ok(())
        }
        Widget::Container { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                check_widget(
                    child,
                    &format!("{place}.children[{index}]"),
                    depth + 1,
                    settings,
                    count,
                    has_choice,
                )?;
            }
            Ok(())
        }
        Widget::Tabs { items, .. } => {
            for (panel_index, panel) in items.iter().enumerate() {
                for (child_index, child) in panel.children.iter().enumerate() {
                    check_widget(
                        child,
                        &format!("{place}.items[{panel_index}].children[{child_index}]"),
                        depth + 1,
                        settings,
                        count,
                        has_choice,
                    )?;
                }
            }
            Ok(())
        }
        Widget::Details { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                check_widget(
                    child,
                    &format!("{place}.children[{index}]"),
                    depth + 1,
                    settings,
                    count,
                    has_choice,
                )?;
            }
            Ok(())
        }
        Widget::Button { action, .. } => match action {
            Some(ButtonAction::SubmitChoice { .. }) if !settings.allow_choices => Err(ToolError {
                code: ToolErrorCode::PolicyDenied,
                problem: format!("{place} submits a choice, which the person switched off"),
            }),
            Some(ButtonAction::SubmitChoice { .. }) => {
                *has_choice = true;
                Ok(())
            }
            Some(ButtonAction::OpenUrl { url }) if !is_safe_https_url(url) => Err(
                ToolError::invalid(format!("{place}.action.url should be an https address")),
            ),
            _ => Ok(()),
        },
        Widget::Image { url, .. } if !is_safe_https_url(url) => Err(ToolError::invalid(format!(
            "{place}.url should be an https address"
        ))),
        Widget::Metric { .. }
        | Widget::Table { .. }
        | Widget::Progress { .. }
        | Widget::Gauge { .. }
        | Widget::Callout { .. }
        | Widget::Steps { .. }
        | Widget::Code { .. }
        | Widget::Diff { .. }
        | Widget::KeyValue { .. }
        | Widget::Badge { .. }
        | Widget::Divider { .. }
        | Widget::Input { .. }
        | Widget::Select { .. }
        | Widget::Toggle { .. }
        | Widget::Slider { .. }
        | Widget::Image { .. }
        | Widget::SegmentedBar { .. }
        | Widget::Sparkline { .. } => Ok(()),
        Widget::Timeline { .. }
        | Widget::List { .. }
        | Widget::ChannelMessage { .. }
        | Widget::Events { .. }
        | Widget::Cards { .. }
        | Widget::Tags { .. }
        | Widget::AgentUpdates { .. }
        | Widget::BotCredential { .. } => Err(ToolError::invalid(format!(
            "{place} should be a declarative widget, not a workspace entity widget"
        ))),
    }
}

/// What the model reads back: what happened, how the answer arrives, and the
/// text version, cut to [`MAX_TEXT_BYTES`] on a character boundary.
fn model_text(call_id: &str, has_choice: bool, markdown: &str) -> String {
    let mut text = format!("Card {call_id} is shown to the person.\n");
    if has_choice {
        text.push_str(&format!(
            "Their answer arrives once, as the next input: \"Card {call_id} answered: \
             {{\"choiceId\":...,\"values\":[...]}}\". Do not ask the same question in text.\n"
        ));
    }
    text.push_str("Text version:\n");
    text.push_str(markdown);
    if text.len() > MAX_TEXT_BYTES {
        let mut end = MAX_TEXT_BYTES - '…'.len_utf8();
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push('…');
    }
    text
}
