//! A view as Markdown, for a surface that draws no widgets: a card stored in a
//! transcript and read without its extension, or the text a model reads back.
//! Text from the view is escaped, so a label cannot add a link, an image or
//! HTML. Markdown the view already holds (`md`) passes through unchanged.

use crate::{
    CardItemType, ChartSeries, ChoiceOption, EntityType, ListSource, TagNode, TimelineEvent, View,
    Widget,
};

/// The view as Markdown: its title, then each widget as a block, in order.
pub fn view_to_markdown(view: &View) -> String {
    let mut blocks = Vec::new();
    if let Some(title) = &view.title {
        blocks.push(format!("## {}", escape(title)));
    }
    for widget in &view.widgets {
        push_widget(widget, &mut blocks);
    }
    blocks.join("\n\n")
}

fn push_widget(widget: &Widget, blocks: &mut Vec<String>) {
    match widget {
        Widget::Md { markdown } => blocks.push(markdown.clone()),
        Widget::Timeline { title, events } => {
            push_title(title.as_deref(), blocks);
            blocks.push(lines(events, timeline_line));
        }
        Widget::List { title, source, .. } => {
            push_title(title.as_deref(), blocks);
            blocks.push(match source {
                ListSource::Query { .. } => {
                    "_A list of workspace items matching a filter._".to_owned()
                }
                ListSource::Items { entities } => lines(entities, |entity| {
                    format!(
                        "- {} {}",
                        entity_name(entity.entity_type),
                        escape(&entity.id)
                    )
                }),
            });
        }
        Widget::ChannelMessage {
            channel_id,
            message_id,
        } => blocks.push(format!(
            "_Message {} in channel {}._",
            escape(message_id),
            escape(channel_id)
        )),
        Widget::Events { title, events } => {
            push_title(title.as_deref(), blocks);
            blocks.push(lines(events, |event| {
                format!("- Calendar event {}", escape(&event.event_id))
            }));
        }
        Widget::Cards { title, items } => {
            push_title(title.as_deref(), blocks);
            blocks.push(lines(items, |item| {
                format!("- {} {}", card_name(item.item_type), escape(&item.id))
            }));
        }
        Widget::Tags { title, tags } => {
            push_title(title.as_deref(), blocks);
            let mut out = Vec::new();
            push_tags(tags, 0, &mut out);
            blocks.push(out.join("\n"));
        }
        Widget::AgentUpdates { items } => blocks.push(lines(items, |item| {
            format!(
                "- {} ({}): waiting since {}",
                escape(&item.session_name),
                escape(&item.harness),
                escape(&item.since)
            )
        })),
        Widget::BotCredential { bot_id, .. } => blocks.push(format!(
            "_A card to create a token for bot {}._",
            escape(bot_id)
        )),
        Widget::Chart {
            title,
            labels,
            series,
            ..
        } => {
            push_title(Some(title.as_str()).filter(|s| !s.is_empty()), blocks);
            blocks.push(chart_table(labels, series, None));
        }
        Widget::Choice {
            prompt,
            options,
            multiple,
            ..
        } => blocks.push(choice_text(prompt, options, multiple.unwrap_or(false))),
        Widget::Container {
            title, children, ..
        } => {
            push_title(title.as_deref(), blocks);
            for child in children {
                push_widget(child, blocks);
            }
        }
    }
}

fn push_title(title: Option<&str>, blocks: &mut Vec<String>) {
    if let Some(title) = title {
        blocks.push(format!("### {}", escape(title)));
    }
}

fn lines<T>(items: &[T], line: impl Fn(&T) -> String) -> String {
    items.iter().map(line).collect::<Vec<_>>().join("\n")
}

fn timeline_line(event: &TimelineEvent) -> String {
    let mut line = format!("- {}: {}", escape(&event.time), escape(&event.title));
    if let Some(description) = &event.description {
        line.push_str(". ");
        line.push_str(&escape(description));
    }
    line
}

fn push_tags(tags: &[TagNode], depth: usize, out: &mut Vec<String>) {
    for tag in tags {
        let mut line = format!("{}- {}", "  ".repeat(depth), escape(&tag.label));
        if let Some(description) = &tag.description {
            line.push_str(": ");
            line.push_str(&escape(description));
        }
        out.push(line);
        if let Some(children) = &tag.children {
            push_tags(children, depth + 1, out);
        }
    }
}

/// A GFM table: one row per label, one column per series.
fn chart_table(labels: &[String], series: &[ChartSeries], unit: Option<&str>) -> String {
    let mut rows = Vec::with_capacity(labels.len() + 2);
    let names: Vec<String> = series.iter().map(|one| cell(&one.name)).collect();
    rows.push(format!("| | {} |", names.join(" | ")));
    rows.push(format!("|---|{}", "---|".repeat(series.len())));
    for (index, label) in labels.iter().enumerate() {
        let values: Vec<String> = series
            .iter()
            .map(|one| match one.values.get(index) {
                Some(value) => match unit {
                    Some(unit) => format!("{} {}", value.into_inner(), cell(unit)),
                    None => value.into_inner().to_string(),
                },
                None => String::new(),
            })
            .collect();
        rows.push(format!("| {} | {} |", cell(label), values.join(" | ")));
    }
    rows.join("\n")
}

fn choice_text(prompt: &str, options: &[ChoiceOption], multiple: bool) -> String {
    let mut out = vec![format!("**{}**", escape(prompt))];
    out.push(
        if multiple {
            "_Pick one or more:_"
        } else {
            "_Pick one:_"
        }
        .to_owned(),
    );
    for option in options {
        let mut line = format!("- {} (`{}`)", escape(&option.label), option.value);
        if let Some(description) = &option.description {
            line.push_str(": ");
            line.push_str(&escape(description));
        }
        out.push(line);
    }
    out.join("\n")
}

/// Text inside a table cell: escaped, on one line.
fn cell(text: &str) -> String {
    escape(&text.replace(['\n', '\r'], " "))
}

/// Text as literal Markdown: every character Markdown or HTML gives a meaning
/// is backslash-escaped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(
            character,
            '\\' | '`'
                | '*'
                | '_'
                | '{'
                | '}'
                | '['
                | ']'
                | '('
                | ')'
                | '#'
                | '+'
                | '-'
                | '!'
                | '|'
                | '<'
                | '>'
                | '~'
                | '&'
        ) {
            out.push('\\');
        }
        out.push(character);
    }
    out
}

fn entity_name(kind: EntityType) -> &'static str {
    match kind {
        EntityType::User => "User",
        EntityType::Chat => "Chat",
        EntityType::Channel => "Channel",
        EntityType::ChannelMessage => "Channel message",
        EntityType::Document => "Document",
        EntityType::Project => "Project",
        EntityType::EmailThread => "Email thread",
        EntityType::CalendarEvent => "Calendar event",
        EntityType::Team => "Team",
        EntityType::Call => "Call",
        EntityType::ForeignEntity => "External item",
        EntityType::StaticFile => "File",
        EntityType::CrmCompany => "Company",
        EntityType::CrmContact => "Contact",
        EntityType::CrmPipeline => "Pipeline",
        EntityType::Reminder => "Reminder",
        EntityType::Skill => "Skill",
        EntityType::AgentSession => "Agent session",
        EntityType::ScheduledAction => "Scheduled action",
        EntityType::Initiative => "Initiative",
        EntityType::Database => "Database",
        EntityType::DatabaseRow => "Database row",
        EntityType::Form => "Form",
        EntityType::ExternalChat => "External chat",
        EntityType::Email => "Email",
        EntityType::Routine => "Routine",
        EntityType::ChannelThread => "Channel thread",
    }
}

fn card_name(kind: CardItemType) -> &'static str {
    match kind {
        CardItemType::Document => "Document",
        CardItemType::Database => "Database",
        CardItemType::EmailThread => "Email thread",
        CardItemType::CalendarEvent => "Calendar event",
        CardItemType::Project => "Project",
        CardItemType::Channel => "Channel",
        CardItemType::Routine => "Routine",
        CardItemType::Form => "Form",
        CardItemType::Initiative => "Initiative",
    }
}
