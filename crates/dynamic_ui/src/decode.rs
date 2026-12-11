//! Decoding a view is checking it. A problem names where it is and what
//! belongs there, never what the view holds, since it is logged with the
//! failed call.

use crate::{View, Widget};
use lazy_regex::{regex_captures, regex_is_match};
use serde_json::Value;

/// The view, or what the renderer would reject in it, with its place in the
/// view.
pub fn decode_view(view: &Value) -> Result<View, String> {
    let decoded: View = serde_path_to_error::deserialize(view).map_err(|error| {
        let place = match error.path().to_string().as_str() {
            "." => "view".to_owned(),
            path => format!("view.{path}"),
        };
        format!(
            "{place} {}",
            without_content(&error.into_inner().to_string())
        )
    })?;
    check_bounds(&decoded)?;
    Ok(decoded)
}

/// Most labels a chart takes.
pub const MAX_CHART_LABELS: usize = 50;
/// Most series a chart takes.
pub const MAX_CHART_SERIES: usize = 8;
/// Fewest options a choice takes.
pub const MIN_CHOICE_OPTIONS: usize = 2;
/// Most options a choice takes.
pub const MAX_CHOICE_OPTIONS: usize = 12;
/// Most characters of a chart label, series name, option label or choice
/// prompt.
pub const MAX_TEXT_CHARS: usize = 500;

/// The bounds serde cannot express, each named by its place: chart counts,
/// one value per label, choice ids and options, and one choice per view.
fn check_bounds(view: &View) -> Result<(), String> {
    let mut choices = 0;
    for (index, widget) in view.widgets.iter().enumerate() {
        check_widget(widget, &format!("view.widgets[{index}]"), &mut choices)?;
    }
    if choices > 1 {
        return Err("view should hold at most one choice".to_owned());
    }
    Ok(())
}

fn check_widget(widget: &Widget, place: &str, choices: &mut usize) -> Result<(), String> {
    match widget {
        Widget::Chart { labels, series, .. } => {
            within(labels.len(), 1, MAX_CHART_LABELS, place, "labels")?;
            within(series.len(), 1, MAX_CHART_SERIES, place, "series")?;
            for (index, label) in labels.iter().enumerate() {
                short_text(label, &format!("{place}.labels[{index}]"))?;
            }
            for (index, one) in series.iter().enumerate() {
                let at = format!("{place}.series[{index}]");
                short_text(&one.name, &format!("{at}.name"))?;
                if one.values.len() != labels.len() {
                    return Err(format!("{at}.values should hold one number per label"));
                }
            }
            Ok(())
        }
        Widget::Choice {
            choice_id,
            prompt,
            options,
            ..
        } => {
            *choices += 1;
            if !regex_is_match!(r"^[a-z0-9][a-z0-9-]{0,63}$", choice_id) {
                return Err(format!(
                    "{place}.choiceId should be 1 to 64 lower-case letters, digits or \"-\""
                ));
            }
            short_text(prompt, &format!("{place}.prompt"))?;
            if prompt.trim().is_empty() {
                return Err(format!("{place}.prompt should not be empty"));
            }
            within(
                options.len(),
                MIN_CHOICE_OPTIONS,
                MAX_CHOICE_OPTIONS,
                place,
                "options",
            )?;
            for (index, option) in options.iter().enumerate() {
                let at = format!("{place}.options[{index}]");
                if !regex_is_match!(r"^[A-Za-z0-9_-]{1,64}$", &option.value) {
                    return Err(format!(
                        "{at}.value should be 1 to 64 letters, digits, \"_\" or \"-\""
                    ));
                }
                if options[..index]
                    .iter()
                    .any(|earlier| earlier.value == option.value)
                {
                    return Err(format!("{at}.value should differ from the other options"));
                }
                short_text(&option.label, &format!("{at}.label"))?;
                if let Some(description) = &option.description {
                    short_text(description, &format!("{at}.description"))?;
                }
            }
            Ok(())
        }
        Widget::Container { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                check_widget(child, &format!("{place}.children[{index}]"), choices)?;
            }
            Ok(())
        }
        Widget::Md { .. }
        | Widget::Timeline { .. }
        | Widget::List { .. }
        | Widget::ChannelMessage { .. }
        | Widget::Events { .. }
        | Widget::Cards { .. }
        | Widget::Tags { .. }
        | Widget::AgentUpdates { .. }
        | Widget::BotCredential { .. } => Ok(()),
    }
}

fn within(count: usize, min: usize, max: usize, place: &str, field: &str) -> Result<(), String> {
    if (min..=max).contains(&count) {
        Ok(())
    } else {
        Err(format!("{place}.{field} should hold {min} to {max} items"))
    }
}

fn short_text(text: &str, place: &str) -> Result<(), String> {
    if text.chars().count() > MAX_TEXT_CHARS {
        Err(format!(
            "{place} should be at most {MAX_TEXT_CHARS} characters"
        ))
    } else {
        Ok(())
    }
}

/// What serde says is wrong, with the value it found left out. Serde quotes
/// what it found before `, expected`; a message in no known shape is dropped.
fn without_content(message: &str) -> String {
    if let Some((_, field)) = regex_captures!(r"^missing field `([^`]*)`$", message) {
        return format!("is missing \"{field}\"");
    }
    if let Some((_, kind, expected)) = regex_captures!(
        r"^invalid type: (\w+(?: point| value)?).*, expected (.*)$",
        message
    ) {
        return format!(
            "should be {}, not {}",
            expected_name(expected),
            kind_name(kind)
        );
    }
    if let Some((_, expected)) = regex_captures!(r"^unknown variant .*, expected (.*)$", message) {
        return format!("should be {expected}");
    }
    if let Some((_, expected)) = regex_captures!(r"^invalid value: .*, expected (.*)$", message) {
        return format!("should be {}", expected_name(expected));
    }
    // A nutype bound: "Gap is too big. The value must be less or equal to 8."
    if let Some((_, bound)) = regex_captures!(r"The value must be ([^.]+)\.", message) {
        return format!("should be {bound}");
    }
    if let Some((_, name)) = regex_captures!(
        r"^data did not match any variant of untagged enum (\w+)$",
        message
    ) {
        return format!("matches no shape of {name}");
    }
    "is not valid".to_owned()
}

/// What serde expected, as a phrase: a struct or tagged enum is an object.
fn expected_name(expected: &str) -> &str {
    if regex_is_match!(r"^(struct|internally tagged enum|enum|map) ", expected) {
        return "an object";
    }
    match expected {
        "a sequence" => "an array",
        "u8" | "u16" | "u32" | "u64" | "usize" => "a whole number",
        "a boolean" => "true or false",
        other => other,
    }
}

/// Serde's word for what it found, as a phrase.
fn kind_name(kind: &str) -> &str {
    match kind {
        "string" => "a string",
        "integer" | "floating point" => "a number",
        "boolean" => "a boolean",
        "map" => "an object",
        "sequence" => "an array",
        "unit value" | "null" => "null",
        other => other,
    }
}

/// Deserialize a field holding a view, with [`decode_view`]'s problems as the
/// error, for a struct whose field is a view: `#[serde(deserialize_with =
/// "dynamic_ui::deserialize_view")]`.
pub fn deserialize_view<'de, D>(deserializer: D) -> Result<View, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = <Value as serde::Deserialize>::deserialize(deserializer)?;
    decode_view(&value).map_err(serde::de::Error::custom)
}
