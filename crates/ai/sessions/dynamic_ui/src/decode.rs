//! Decoding a view is checking it. A problem names where it is and what
//! belongs there, never what the view holds, since it is logged with the
//! failed call.

use crate::chart::chart_problem;
use crate::{
    ButtonAction, ChoiceOption, ControlOption, EntityRef, KeyValueEntry, ListSource, SegmentPart,
    StateValue, StepItem, TabPanel, View, Widget,
};
use lazy_regex::{regex_captures, regex_is_match};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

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
    if let Some(state) = &decoded.state {
        if let Some(problem) = state_map_problem(state) {
            return Err(problem);
        }
    }
    let mut choices = 0;
    let mut nodes = 0;
    if let Some(problem) =
        widgets_problem(&decoded.widgets, "view.widgets", 1, &mut nodes, &mut choices)
    {
        return Err(problem);
    }
    if choices > 1 {
        return Err("view should hold at most one choice".to_owned());
    }
    Ok(decoded)
}

/// Fewest options a choice takes.
pub const MIN_CHOICE_OPTIONS: usize = 2;
/// Most options a choice takes.
pub const MAX_CHOICE_OPTIONS: usize = 12;
/// Most characters of a choice option label, description or choice prompt.
pub const MAX_TEXT_CHARS: usize = 500;
/// Most widgets allowed in a single view, nested containers included.
pub const MAX_VIEW_NODES: usize = 200;
/// Deepest nesting allowed for containers, tabs and details.
pub const MAX_VIEW_DEPTH: usize = 8;
/// Most keys allowed in `View.state`.
pub const MAX_STATE_KEYS: usize = 64;

const MAX_STATE_STRING_CHARS: usize = 1000;
const MAX_STATE_LIST_ITEMS: usize = 64;
const MAX_STATE_LIST_ITEM_CHARS: usize = 200;
const MAX_URL_CHARS: usize = 2048;
const MAX_TABLE_COLUMNS: usize = 20;
const MAX_TABLE_ROWS: usize = 200;
const MAX_TAB_ITEMS: usize = 12;
const MAX_STEP_ITEMS: usize = 30;
const MAX_KV_ENTRIES: usize = 60;
const MAX_SELECT_OPTIONS: usize = 50;
const MAX_SEGMENT_PARTS: usize = 12;
const MIN_SPARKLINE_VALUES: usize = 2;
const MAX_SPARKLINE_VALUES: usize = 120;
const MAX_CODE_CHARS: usize = 32_768;
const MAX_DIFF_CHARS: usize = 65_536;
const MAX_LABEL_CHARS: usize = 200;
const MAX_UNIT_CHARS: usize = 32;

/// True when `url` is a syntactically safe `https://` address without embedded
/// credentials, whitespace, control characters or HTML delimiters.
pub fn is_safe_https_url(url: &str) -> bool {
    if url.is_empty() || url.len() > MAX_URL_CHARS {
        return false;
    }
    if url.chars().any(|ch| {
        ch.is_whitespace() || ch.is_control() || matches!(ch, '<' | '>' | '"' | '\'' | '\\' | '`')
    }) {
        return false;
    }
    if url.len() < 9 || !url[..8].eq_ignore_ascii_case("https://") {
        return false;
    }
    let rest = &url[8..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty() && !authority.contains('@')
}

fn is_valid_state_key(key: &str) -> bool {
    regex_is_match!(r"^\$?[A-Za-z_][A-Za-z0-9_-]{0,63}$", key)
}

fn is_valid_option_value(value: &str) -> bool {
    regex_is_match!(r"^[A-Za-z0-9_-]{1,64}$", value)
}

fn state_map_problem(state: &BTreeMap<String, StateValue>) -> Option<String> {
    if state.len() > MAX_STATE_KEYS {
        return Some(format!(
            "view.state should hold at most {MAX_STATE_KEYS} entries"
        ));
    }
    for (key, value) in state {
        if !is_valid_state_key(key) {
            return Some("view.state contains an invalid key name".to_owned());
        }
        if let Some(problem) = state_value_problem(value, "view.state") {
            return Some(problem);
        }
    }
    None
}

fn state_value_problem(value: &StateValue, place: &str) -> Option<String> {
    match value {
        StateValue::Bool(_) | StateValue::Number(_) => None,
        StateValue::String(text) => (text.chars().count() > MAX_STATE_STRING_CHARS).then(|| {
            format!("{place} string value should be at most {MAX_STATE_STRING_CHARS} characters")
        }),
        StateValue::Strings(items) => {
            if items.len() > MAX_STATE_LIST_ITEMS {
                return Some(format!(
                    "{place} list value should hold at most {MAX_STATE_LIST_ITEMS} items"
                ));
            }
            if items
                .iter()
                .any(|item| item.chars().count() > MAX_STATE_LIST_ITEM_CHARS)
            {
                return Some(format!(
                    "{place} list items should be at most {MAX_STATE_LIST_ITEM_CHARS} characters"
                ));
            }
            None
        }
    }
}

/// What the renderer would reject in widgets whose parts each decode: bounds,
/// state keys, https-only urls, chart series, choice ids, nesting and node
/// budgets, and channel messages named without their channel.
fn widgets_problem(
    widgets: &[Widget],
    place: &str,
    depth: usize,
    nodes: &mut usize,
    choices: &mut usize,
) -> Option<String> {
    widgets.iter().enumerate().find_map(|(index, widget)| {
        let at = format!("{place}[{index}]");
        *nodes += 1;
        if *nodes > MAX_VIEW_NODES {
            return Some(format!("view should hold at most {MAX_VIEW_NODES} widgets"));
        }
        if depth > MAX_VIEW_DEPTH {
            return Some(format!(
                "{at} should be nested at most {MAX_VIEW_DEPTH} levels deep"
            ));
        }
        match widget {
            Widget::Chart { labels, series, .. } => {
                chart_problem(labels, series).map(|problem| format!("{at} {problem}"))
            }
            Widget::Choice {
                choice_id,
                prompt,
                options,
                ..
            } => choice_problem(choice_id, prompt, options, &at, choices).err(),
            Widget::Container { children, .. } => {
                widgets_problem(children, &format!("{at}.children"), depth + 1, nodes, choices)
            }
            Widget::List { source, .. } => match source {
                ListSource::Items { entities } => {
                    entities.iter().enumerate().find_map(|(item, entity)| {
                        entity_problem(entity, &format!("{at}.source.entities[{item}]"))
                    })
                }
                ListSource::Query { .. } => None,
            },
            Widget::Timeline { events, .. } => {
                events.iter().enumerate().find_map(|(event, value)| {
                    value.entity.as_ref().and_then(|entity| {
                        entity_problem(entity, &format!("{at}.events[{event}].entity"))
                    })
                })
            }
            Widget::Metric {
                label,
                value,
                delta,
                note,
                bind,
                ..
            } => nonempty_bounded(label, MAX_LABEL_CHARS, &format!("{at}.label"))
                .or_else(|| bounded_text(value, MAX_LABEL_CHARS, &format!("{at}.value")))
                .or_else(|| {
                    opt_bounded(delta.as_deref(), MAX_LABEL_CHARS, &format!("{at}.delta"))
                })
                .or_else(|| opt_bounded(note.as_deref(), MAX_TEXT_CHARS, &format!("{at}.note")))
                .or_else(|| opt_state_key(bind.as_deref(), &format!("{at}.bind"))),
            Widget::Table {
                title,
                columns,
                rows,
                caption,
            } => table_problem(title.as_deref(), columns, rows, caption.as_deref(), &at),
            Widget::Progress {
                label, max, bind, ..
            } => opt_bounded(label.as_deref(), MAX_LABEL_CHARS, &format!("{at}.label"))
                .or_else(|| {
                    max.and_then(|m| {
                        (m.into_inner() <= 0.0)
                            .then(|| format!("{at}.max should be greater than 0"))
                    })
                })
                .or_else(|| opt_state_key(bind.as_deref(), &format!("{at}.bind"))),
            Widget::Gauge {
                label,
                min,
                max,
                unit,
                bind,
                ..
            } => {
                let lo = min.map_or(0.0, |v| v.into_inner());
                let hi = max.map_or(100.0, |v| v.into_inner());
                opt_bounded(label.as_deref(), MAX_LABEL_CHARS, &format!("{at}.label"))
                    .or_else(|| opt_bounded(unit.as_deref(), MAX_UNIT_CHARS, &format!("{at}.unit")))
                    .or_else(|| {
                        (hi <= lo).then(|| format!("{at}.max should be greater than min"))
                    })
                    .or_else(|| opt_state_key(bind.as_deref(), &format!("{at}.bind")))
            }
            Widget::Callout { title, body, .. } => {
                opt_bounded(title.as_deref(), MAX_LABEL_CHARS, &format!("{at}.title"))
                    .or_else(|| nonempty_bounded(body, MAX_STATE_STRING_CHARS, &format!("{at}.body")))
            }
            Widget::Tabs {
                title,
                active,
                bind,
                items,
            } => tabs_problem(
                title.as_deref(),
                active.as_deref(),
                bind.as_deref(),
                items,
                &at,
                depth,
                nodes,
                choices,
            ),
            Widget::Details {
                summary, children, ..
            } => nonempty_bounded(summary, MAX_LABEL_CHARS, &format!("{at}.summary")).or_else(
                || widgets_problem(children, &format!("{at}.children"), depth + 1, nodes, choices),
            ),
            Widget::Steps { title, items } => steps_problem(title.as_deref(), items, &at),
            Widget::Code {
                code,
                language,
                title,
            } => bounded_text(code, MAX_CODE_CHARS, &format!("{at}.code"))
                .or_else(|| opt_bounded(title.as_deref(), MAX_LABEL_CHARS, &format!("{at}.title")))
                .or_else(|| {
                    language.as_deref().and_then(|lang| {
                        (!regex_is_match!(r"^[A-Za-z0-9_+.-]{1,32}$", lang)).then(|| {
                            format!("{at}.language should be 1 to 32 identifier characters")
                        })
                    })
                }),
            Widget::Diff { patch, path, .. } => {
                bounded_text(patch, MAX_DIFF_CHARS, &format!("{at}.patch"))
                    .or_else(|| opt_bounded(path.as_deref(), MAX_TEXT_CHARS, &format!("{at}.path")))
            }
            Widget::KeyValue { title, entries } => {
                kv_problem(title.as_deref(), entries, &at)
            }
            Widget::Badge { text, .. } => nonempty_bounded(text, 80, &format!("{at}.text")),
            Widget::Divider { label } => {
                opt_bounded(label.as_deref(), 120, &format!("{at}.label"))
            }
            Widget::Button { label, action, .. } => {
                nonempty_bounded(label, MAX_LABEL_CHARS, &format!("{at}.label"))
                    .or_else(|| action.as_ref().and_then(|act| action_problem(act, &at)))
            }
            Widget::Input {
                bind,
                label,
                placeholder,
            } => state_key_problem(bind, &format!("{at}.bind"))
                .or_else(|| opt_bounded(label.as_deref(), MAX_LABEL_CHARS, &format!("{at}.label")))
                .or_else(|| {
                    opt_bounded(
                        placeholder.as_deref(),
                        MAX_LABEL_CHARS,
                        &format!("{at}.placeholder"),
                    )
                }),
            Widget::Select {
                bind,
                label,
                placeholder,
                options,
            } => select_problem(
                bind,
                label.as_deref(),
                placeholder.as_deref(),
                options,
                &at,
            ),
            Widget::Toggle { bind, label } => state_key_problem(bind, &format!("{at}.bind"))
                .or_else(|| nonempty_bounded(label, MAX_LABEL_CHARS, &format!("{at}.label"))),
            Widget::Slider {
                bind,
                label,
                min,
                max,
                step,
                unit,
            } => state_key_problem(bind, &format!("{at}.bind"))
                .or_else(|| opt_bounded(label.as_deref(), MAX_LABEL_CHARS, &format!("{at}.label")))
                .or_else(|| opt_bounded(unit.as_deref(), MAX_UNIT_CHARS, &format!("{at}.unit")))
                .or_else(|| {
                    (max.into_inner() <= min.into_inner())
                        .then(|| format!("{at}.max should be greater than min"))
                })
                .or_else(|| {
                    step.and_then(|s| {
                        (s.into_inner() <= 0.0)
                            .then(|| format!("{at}.step should be greater than 0"))
                    })
                }),
            Widget::Image { url, alt, caption } => (!is_safe_https_url(url))
                .then(|| format!("{at}.url should be an https address"))
                .or_else(|| bounded_text(alt, MAX_LABEL_CHARS, &format!("{at}.alt")))
                .or_else(|| {
                    opt_bounded(caption.as_deref(), MAX_TEXT_CHARS, &format!("{at}.caption"))
                }),
            Widget::SegmentedBar { title, unit, parts } => {
                segmented_bar_problem(title.as_deref(), unit.as_deref(), parts, &at)
            }
            Widget::Sparkline {
                label,
                values,
                unit,
                ..
            } => opt_bounded(label.as_deref(), MAX_LABEL_CHARS, &format!("{at}.label"))
                .or_else(|| opt_bounded(unit.as_deref(), MAX_UNIT_CHARS, &format!("{at}.unit")))
                .or_else(|| {
                    within(
                        values.len(),
                        MIN_SPARKLINE_VALUES,
                        MAX_SPARKLINE_VALUES,
                        &at,
                        "values",
                    )
                    .err()
                }),
            Widget::ChannelMessage { .. }
            | Widget::Events { .. }
            | Widget::Cards { .. }
            | Widget::Tags { .. }
            | Widget::AgentUpdates { .. }
            | Widget::BotCredential { .. }
            | Widget::Md { .. } => None,
        }
    })
}

fn table_problem(
    title: Option<&str>,
    columns: &[String],
    rows: &[Vec<String>],
    caption: Option<&str>,
    place: &str,
) -> Option<String> {
    if let Some(problem) = opt_bounded(title, MAX_LABEL_CHARS, &format!("{place}.title")) {
        return Some(problem);
    }
    if let Some(problem) = within(columns.len(), 1, MAX_TABLE_COLUMNS, place, "columns").err() {
        return Some(problem);
    }
    if rows.len() > MAX_TABLE_ROWS {
        return Some(format!(
            "{place}.rows should hold at most {MAX_TABLE_ROWS} rows"
        ));
    }
    for (index, column) in columns.iter().enumerate() {
        if let Some(problem) =
            bounded_text(column, MAX_LABEL_CHARS, &format!("{place}.columns[{index}]"))
        {
            return Some(problem);
        }
    }
    for (row_index, row) in rows.iter().enumerate() {
        if row.len() != columns.len() {
            return Some(format!(
                "{place}.rows[{row_index}] should have {} cells, one per column",
                columns.len()
            ));
        }
        for (col_index, cell) in row.iter().enumerate() {
            if let Some(problem) = bounded_text(
                cell,
                MAX_TEXT_CHARS,
                &format!("{place}.rows[{row_index}][{col_index}]"),
            ) {
                return Some(problem);
            }
        }
    }
    opt_bounded(caption, MAX_TEXT_CHARS, &format!("{place}.caption"))
}

#[expect(clippy::too_many_arguments, reason = "threaded recursion budget")]
fn tabs_problem(
    title: Option<&str>,
    active: Option<&str>,
    bind: Option<&str>,
    items: &[TabPanel],
    place: &str,
    depth: usize,
    nodes: &mut usize,
    choices: &mut usize,
) -> Option<String> {
    if let Some(problem) = opt_bounded(title, MAX_LABEL_CHARS, &format!("{place}.title")) {
        return Some(problem);
    }
    if let Some(problem) = opt_state_key(bind, &format!("{place}.bind")) {
        return Some(problem);
    }
    if let Some(problem) = within(items.len(), 1, MAX_TAB_ITEMS, place, "items").err() {
        return Some(problem);
    }
    let mut seen = HashSet::new();
    for (index, panel) in items.iter().enumerate() {
        let at = format!("{place}.items[{index}]");
        if !is_valid_option_value(&panel.value) {
            return Some(format!(
                "{at}.value should be 1 to 64 letters, digits, \"_\" or \"-\""
            ));
        }
        if !seen.insert(panel.value.as_str()) {
            return Some(format!("{at}.value should differ from the other tabs"));
        }
        if let Some(problem) = nonempty_bounded(&panel.label, 100, &format!("{at}.label")) {
            return Some(problem);
        }
        if let Some(problem) = widgets_problem(
            &panel.children,
            &format!("{at}.children"),
            depth + 1,
            nodes,
            choices,
        ) {
            return Some(problem);
        }
    }
    if let Some(active) = active {
        if !seen.contains(active) {
            return Some(format!(
                "{place}.active should match one of the tab values"
            ));
        }
    }
    None
}

fn steps_problem(title: Option<&str>, items: &[StepItem], place: &str) -> Option<String> {
    if let Some(problem) = opt_bounded(title, MAX_LABEL_CHARS, &format!("{place}.title")) {
        return Some(problem);
    }
    if let Some(problem) = within(items.len(), 1, MAX_STEP_ITEMS, place, "items").err() {
        return Some(problem);
    }
    for (index, item) in items.iter().enumerate() {
        let at = format!("{place}.items[{index}]");
        if let Some(problem) = nonempty_bounded(&item.title, MAX_LABEL_CHARS, &format!("{at}.title"))
        {
            return Some(problem);
        }
        if let Some(problem) =
            opt_bounded(item.detail.as_deref(), MAX_TEXT_CHARS, &format!("{at}.detail"))
        {
            return Some(problem);
        }
    }
    None
}

fn kv_problem(title: Option<&str>, entries: &[KeyValueEntry], place: &str) -> Option<String> {
    if let Some(problem) = opt_bounded(title, MAX_LABEL_CHARS, &format!("{place}.title")) {
        return Some(problem);
    }
    if let Some(problem) = within(entries.len(), 1, MAX_KV_ENTRIES, place, "entries").err() {
        return Some(problem);
    }
    for (index, entry) in entries.iter().enumerate() {
        let at = format!("{place}.entries[{index}]");
        if let Some(problem) = nonempty_bounded(&entry.key, 120, &format!("{at}.key")) {
            return Some(problem);
        }
        if let Some(problem) = bounded_text(&entry.value, MAX_TEXT_CHARS, &format!("{at}.value")) {
            return Some(problem);
        }
    }
    None
}

fn select_problem(
    bind: &str,
    label: Option<&str>,
    placeholder: Option<&str>,
    options: &[ControlOption],
    place: &str,
) -> Option<String> {
    if let Some(problem) = state_key_problem(bind, &format!("{place}.bind")) {
        return Some(problem);
    }
    if let Some(problem) = opt_bounded(label, MAX_LABEL_CHARS, &format!("{place}.label")) {
        return Some(problem);
    }
    if let Some(problem) =
        opt_bounded(placeholder, MAX_LABEL_CHARS, &format!("{place}.placeholder"))
    {
        return Some(problem);
    }
    if let Some(problem) = within(options.len(), 1, MAX_SELECT_OPTIONS, place, "options").err() {
        return Some(problem);
    }
    let mut seen = HashSet::new();
    for (index, option) in options.iter().enumerate() {
        let at = format!("{place}.options[{index}]");
        if !is_valid_option_value(&option.value) {
            return Some(format!(
                "{at}.value should be 1 to 64 letters, digits, \"_\" or \"-\""
            ));
        }
        if !seen.insert(option.value.as_str()) {
            return Some(format!("{at}.value should differ from the other options"));
        }
        if let Some(problem) =
            bounded_text(&option.label, MAX_LABEL_CHARS, &format!("{at}.label"))
        {
            return Some(problem);
        }
    }
    None
}

fn segmented_bar_problem(
    title: Option<&str>,
    unit: Option<&str>,
    parts: &[SegmentPart],
    place: &str,
) -> Option<String> {
    if let Some(problem) = opt_bounded(title, MAX_LABEL_CHARS, &format!("{place}.title")) {
        return Some(problem);
    }
    if let Some(problem) = opt_bounded(unit, MAX_UNIT_CHARS, &format!("{place}.unit")) {
        return Some(problem);
    }
    if let Some(problem) = within(parts.len(), 1, MAX_SEGMENT_PARTS, place, "parts").err() {
        return Some(problem);
    }
    for (index, part) in parts.iter().enumerate() {
        let at = format!("{place}.parts[{index}]");
        if let Some(problem) = nonempty_bounded(&part.label, 120, &format!("{at}.label")) {
            return Some(problem);
        }
        if part.value.into_inner() < 0.0 {
            return Some(format!("{at}.value should be at least 0"));
        }
    }
    None
}

fn action_problem(action: &ButtonAction, place: &str) -> Option<String> {
    let at = format!("{place}.action");
    match action {
        ButtonAction::SetState { key, value } => {
            state_key_problem(key, &format!("{at}.key"))
                .or_else(|| state_value_problem(value, &format!("{at}.value")))
        }
        ButtonAction::ResetState => None,
        ButtonAction::SubmitChoice { choice_id, values } => {
            if !regex_is_match!(r"^[a-z0-9][a-z0-9-]{0,63}$", choice_id) {
                return Some(format!(
                    "{at}.choiceId should be 1 to 64 lower-case letters, digits or \"-\""
                ));
            }
            if let Some(problem) =
                within(values.len(), 1, MAX_CHOICE_OPTIONS, &at, "values").err()
            {
                return Some(problem);
            }
            for (index, value) in values.iter().enumerate() {
                if !is_valid_option_value(value) {
                    return Some(format!(
                        "{at}.values[{index}] should be 1 to 64 letters, digits, \"_\" or \"-\""
                    ));
                }
            }
            None
        }
        ButtonAction::OpenUrl { url } => (!is_safe_https_url(url))
            .then(|| format!("{at}.url should be an https address")),
    }
}

fn choice_problem(
    choice_id: &str,
    prompt: &str,
    options: &[ChoiceOption],
    place: &str,
    choices: &mut usize,
) -> Result<(), String> {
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
        if !is_valid_option_value(&option.value) {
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

fn bounded_text(text: &str, max: usize, place: &str) -> Option<String> {
    (text.chars().count() > max).then(|| format!("{place} should be at most {max} characters"))
}

fn nonempty_bounded(text: &str, max: usize, place: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some(format!("{place} should not be empty"));
    }
    bounded_text(text, max, place)
}

fn opt_bounded(text: Option<&str>, max: usize, place: &str) -> Option<String> {
    text.and_then(|value| bounded_text(value, max, place))
}

fn state_key_problem(key: &str, place: &str) -> Option<String> {
    (!is_valid_state_key(key)).then(|| format!("{place} should be a valid state key"))
}

fn opt_state_key(key: Option<&str>, place: &str) -> Option<String> {
    key.and_then(|value| state_key_problem(value, place))
}

/// A channel message or thread loads only through its channel, so a reference
/// to one without it would show as an item the person cannot open.
fn entity_problem(entity: &EntityRef, place: &str) -> Option<String> {
    entity
        .needs_channel()
        .then(|| format!("{place} is missing \"channelId\": the channel the message is in"))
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
        "f64" => "a number",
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
