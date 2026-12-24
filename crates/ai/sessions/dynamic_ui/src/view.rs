//! The view and its widgets. A field these types do not name is ignored, so a
//! view keeps decoding when the model adds one.

use crate::chart::{ChartKind, ChartSeries, ChartValue, MAX_CHART_LABELS, MAX_CHART_SERIES};
use crate::query::Query;
use nutype::nutype;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

/// A top-level composed view: a flex column of widgets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct View {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub title: Option<String>,
    /// Optional initial values for reactive state bindings referenced by widgets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = BTreeMap<String, StateValue>)]
    pub state: Option<BTreeMap<String, StateValue>>,
    pub widgets: Vec<Widget>,
}

/// A scalar or string-list value stored in `View.state` and set by controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(untagged)]
pub enum StateValue {
    Bool(bool),
    Number(
        #[schemars(with = "f64")]
        #[specta(type = f64)]
        ChartValue,
    ),
    String(String),
    Strings(Vec<String>),
}

/// Semantic visual tone used across status, callout, metric and progress widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Neutral,
    Good,
    Warn,
    Bad,
    Info,
}

/// Visual emphasis for a declarative button widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum ButtonTone {
    Primary,
    Secondary,
    Outline,
    Ghost,
    Danger,
}

/// Layout mode for a unified diff widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum DiffMode {
    Unified,
    Split,
}

/// Completion state for one step inside a steps widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Current,
    Done,
    Blocked,
}

/// One step in a steps widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct StepItem {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = StepStatus)]
    pub status: Option<StepStatus>,
}

/// One tab and its nested widgets inside a tabs widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct TabPanel {
    pub value: String,
    pub label: String,
    pub children: Vec<Widget>,
}

/// One label/value row inside a keyValue widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct KeyValueEntry {
    pub key: String,
    pub value: String,
}

/// One option inside a select widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct ControlOption {
    pub value: String,
    pub label: String,
}

/// One segment inside a segmentedBar widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct SegmentPart {
    pub label: String,
    #[schemars(with = "f64")]
    #[specta(type = f64)]
    pub value: ChartValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Tone)]
    pub tone: Option<Tone>,
}

/// Declarative action executed when a button widget is pressed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ButtonAction {
    SetState {
        key: String,
        value: StateValue,
    },
    ResetState,
    #[serde(rename_all = "camelCase")]
    SubmitChoice {
        choice_id: String,
        values: Vec<String>,
    },
    OpenUrl {
        url: String,
    },
}

/// One block of a view. Layout is order-driven; nesting is achieved with the
/// `container` widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Widget {
    /// Markdown text: the narrative between the other widgets. Its type is
    /// "md", never "markdown".
    Md { markdown: String },
    /// A chronological sequence of events. Great for "what happened" answers.
    Timeline {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        events: Vec<TimelineEvent>,
    },
    /// A list of workspace items, fetched by a filter query or given as a
    /// fixed set of entity references.
    #[serde(rename_all = "camelCase")]
    List {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        source: ListSource,
        /// Group rows by a facet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = GroupBy)]
        group_by: Option<GroupBy>,
        /// Cap the number of rows shown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = u32)]
        limit: Option<u32>,
    },
    /// A single channel message with surrounding context.
    #[serde(rename_all = "camelCase")]
    ChannelMessage {
        /// The channel the message belongs to.
        channel_id: String,
        /// The message to render.
        message_id: String,
    },
    /// A calendar agenda: the events grouped by day with their times, places
    /// and attendees, loaded live from the user's calendars. Use it whenever
    /// an answer is about calendar events instead of listing them in text.
    Events {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        events: Vec<AgendaEvent>,
    },
    /// Rich cards for the one to four specific items the answer is about: a
    /// document or spreadsheet, a database, an email thread, a calendar event,
    /// a project, a channel, a routine, a form or an initiative. Each card opens its
    /// item, and a routine's card can pause it or run it now. Use a list
    /// widget for longer sets.
    Cards {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        items: Vec<CardItem>,
    },
    /// Tags as coloured pills, nested to any depth: the user's tags, a
    /// taxonomy the answer proposes, or any other ontology of tags, each with
    /// what it is for. Use it whenever an answer is about tags, instead of a
    /// table or a list in markdown.
    Tags {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        tags: Vec<TagNode>,
    },
    /// Live cards on which the user answers coding agents' waiting
    /// permission requests and questions, and sees stalled sessions. Pass the
    /// items macro.agentSessions.updates() returned, unchanged, whenever it
    /// returns any: these cards are the only place the user can answer them.
    AgentUpdates { items: Vec<AgentUpdateItem> },
    /// A card on which the user mints a new token for a bot they manage and
    /// sees its secret, which never reaches you. Present it whenever the user
    /// asks for a bot token or credential.
    #[serde(rename_all = "camelCase")]
    BotCredential {
        /// The bot's id.
        bot_id: String,
        /// Where the token will be used, such as "github-webhook".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        /// RFC 3339 expiry; omit for a token that does not expire.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        expires_at: Option<String>,
    },
    /// A bar or line chart of numbers you worked out, such as a count per day
    /// or a total per person, drawn in the conversation: each series gives
    /// one value per label. Chart a Macro database's rows with a saved query
    /// instead, which stays live.
    Chart {
        /// "bar" compares amounts, a few dozen at most; "line" shows a trend
        /// over time and suits a longer series.
        kind: ChartKind,
        title: String,
        /// The points along the axis in order, one per value: calendar days as
        /// ISO dates ("2026-11-20") read as dates in calendar order, on a time
        /// axis for a line; any other text is one category each.
        #[schemars(length(min = 1, max = MAX_CHART_LABELS))]
        labels: Vec<String>,
        /// Each series is one set of bars or one line; several get a legend.
        #[schemars(length(min = 1, max = MAX_CHART_SERIES))]
        series: Vec<ChartSeries>,
    },
    /// One question the user answers by picking options. The answer comes
    /// back once, as the next input of the session. At most one per view.
    #[serde(rename_all = "camelCase")]
    Choice {
        /// Names the question in the answer: lower-case letters, digits and
        /// "-", at most 64.
        choice_id: String,
        /// The question, as plain text.
        prompt: String,
        #[schemars(length(min = 2, max = 12))]
        options: Vec<ChoiceOption>,
        /// true lets the user pick several options.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = bool)]
        multiple: Option<bool>,
    },
    /// A nestable flex container of widgets.
    Container {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Direction)]
        direction: Option<Direction>,
        /// Tailwind-ish gap step, 0-8. Defaults to 3.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u8>", range(max = 8))]
        #[specta(optional, type = Gap)]
        gap: Option<Gap>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = bool)]
        wrap: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Align)]
        align: Option<Align>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Justify)]
        justify: Option<Justify>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        children: Vec<Widget>,
    },
    /// A single highlighted key figure with optional delta, note and state binding.
    Metric {
        label: String,
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        delta: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Tone)]
        tone: Option<Tone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        bind: Option<String>,
    },
    /// A structured table of plain-text cells.
    Table {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        #[schemars(length(min = 1, max = 20))]
        columns: Vec<String>,
        #[schemars(length(max = 200))]
        rows: Vec<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        caption: Option<String>,
    },
    /// A horizontal progress bar with optional max (default 100) and state binding.
    Progress {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        #[schemars(with = "f64")]
        #[specta(type = f64)]
        value: ChartValue,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<f64>")]
        #[specta(optional, type = f64)]
        max: Option<ChartValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Tone)]
        tone: Option<Tone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        bind: Option<String>,
    },
    /// A circular meter showing a value within a min..max range (default 0..100).
    Gauge {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        #[schemars(with = "f64")]
        #[specta(type = f64)]
        value: ChartValue,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<f64>")]
        #[specta(optional, type = f64)]
        min: Option<ChartValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<f64>")]
        #[specta(optional, type = f64)]
        max: Option<ChartValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        unit: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Tone)]
        tone: Option<Tone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        bind: Option<String>,
    },
    /// An emphasized notice box with an optional title and semantic tone.
    Callout {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        body: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Tone)]
        tone: Option<Tone>,
    },
    /// Tabbed panels holding nested widgets, optionally bound to a state key.
    Tabs {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        active: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        bind: Option<String>,
        #[schemars(length(min = 1, max = 12))]
        items: Vec<TabPanel>,
    },
    /// A collapsible disclosure section holding nested widgets.
    Details {
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = bool)]
        open: Option<bool>,
        children: Vec<Widget>,
    },
    /// A numbered sequence of steps with status indicators.
    Steps {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        #[schemars(length(min = 1, max = 30))]
        items: Vec<StepItem>,
    },
    /// A read-only source code block with an optional language and title.
    Code {
        code: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        language: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
    },
    /// A declarative unified diff viewer block.
    Diff {
        patch: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = DiffMode)]
        style: Option<DiffMode>,
    },
    /// A compact list of key/value pairs.
    KeyValue {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        #[schemars(length(min = 1, max = 60))]
        entries: Vec<KeyValueEntry>,
    },
    /// A short non-interactive status pill.
    Badge {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Tone)]
        tone: Option<Tone>,
    },
    /// A horizontal visual divider with an optional label.
    Divider {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
    },
    /// A button that performs a declarative state, choice, or https link action.
    Button {
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = ButtonTone)]
        variant: Option<ButtonTone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = ButtonAction)]
        action: Option<ButtonAction>,
    },
    /// A text input bound to a key in `View.state`.
    Input {
        bind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        placeholder: Option<String>,
    },
    /// A select dropdown bound to a key in `View.state`.
    Select {
        bind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        placeholder: Option<String>,
        #[schemars(length(min = 1, max = 50))]
        options: Vec<ControlOption>,
    },
    /// A boolean switch bound to a key in `View.state`.
    Toggle {
        bind: String,
        label: String,
    },
    /// A numeric range slider bound to a key in `View.state`.
    Slider {
        bind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        #[schemars(with = "f64")]
        #[specta(type = f64)]
        min: ChartValue,
        #[schemars(with = "f64")]
        #[specta(type = f64)]
        max: ChartValue,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<f64>")]
        #[specta(optional, type = f64)]
        step: Option<ChartValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        unit: Option<String>,
    },
    /// An https-only image with alt text and an optional caption.
    Image {
        url: String,
        alt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        caption: Option<String>,
    },
    /// A proportional horizontal bar split into labeled parts.
    SegmentedBar {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        unit: Option<String>,
        #[schemars(length(min = 1, max = 12))]
        parts: Vec<SegmentPart>,
    },
    /// A compact inline trend line for a short numeric series.
    Sparkline {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        label: Option<String>,
        #[schemars(with = "Vec<f64>", length(min = 2, max = 120))]
        #[specta(type = Vec<f64>)]
        values: Vec<ChartValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Tone)]
        tone: Option<Tone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = String)]
        unit: Option<String>,
    },
}

/// The space between a container's children, as a Tailwind-ish step.
#[nutype(
    validate(less_or_equal = 8),
    derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize),
    derive_unchecked(Type)
)]
pub struct Gap(u8);

/// One option of a choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct ChoiceOption {
    /// What the answer carries: letters, digits, "_" and "-", at most 64,
    /// unique in the choice.
    pub value: String,
    /// What the user reads, as plain text.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub description: Option<String>,
}

/// One event of a timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct TimelineEvent {
    /// Human-readable timestamp, e.g. "9:32am" or "Yesterday".
    pub time: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub description: Option<String>,
    /// Links the event to a workspace entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = EntityRef)]
    pub entity: Option<EntityRef>,
    /// true = upcoming/future event, rendered gray; omitted/false = past,
    /// rendered accent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = bool)]
    pub future: Option<bool>,
}

/// A calendar event an agenda lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgendaEvent {
    /// The eventId a calendar tool such as ListCalendarEvents returned.
    pub event_id: String,
    /// One instance of a recurring event: that instance's recurrenceId from
    /// ListCalendarEvents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub occurrence_key: Option<String>,
}

/// One item of macro.agentSessions.updates(); its other fields are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentUpdateItem {
    pub session: AgentSessionRef,
    pub session_name: String,
    pub harness: String,
    pub kind: AgentUpdateKind,
    pub since: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct AgentSessionRef {
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum AgentUpdateKind {
    Permission,
    Elicitation,
    ToolApproval,
    Stalled,
}

/// A workspace item a card shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct CardItem {
    #[serde(rename = "type")]
    pub item_type: CardItemType,
    /// The item's id exactly as a tool returned it: a document id (documents
    /// and spreadsheets), an email thread id, a calendar eventId, or a
    /// database, project, channel, routine, form or initiative id.
    pub id: String,
}

/// The kinds of workspace item a card shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum CardItemType {
    Document,
    Database,
    EmailThread,
    CalendarEvent,
    Project,
    Channel,
    Routine,
    Form,
    Initiative,
}

/// One tag of an ontology and the narrower tags under it. A tag may exist
/// already, or be one the answer proposes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub struct TagNode {
    /// The tag's name. Name a narrower tag on its own: "bug" under "Type",
    /// not "Type/bug".
    pub label: String,
    /// One of the tag colours: red, tomato, orange, amber, yellow, green,
    /// teal, blue, indigo, purple, pink, gray. Gray when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub color: Option<String>,
    /// What the tag is for, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub description: Option<String>,
    /// For a tag that exists, the id ListTags or CreateTag returned: the tag
    /// then shows its current name and colour, and opens what is tagged with
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub tag_id: Option<String>,
    /// The narrower tags under this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Vec<TagNode>)]
    pub children: Option<Vec<TagNode>>,
}

/// Where a list's items come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ListSource {
    /// The items a filter matches, fetched by the list itself.
    Query { query: Box<Query> },
    /// A fixed set of items. Each one shows, even one the list's query
    /// cannot return; a kind no card loads shows as an unavailable row.
    Items { entities: Vec<EntityRef> },
}

/// A reference to a workspace item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct EntityRef {
    pub id: String,
    #[serde(rename = "type")]
    pub entity_type: EntityType,
    /// The channel a channel_message or channel_thread is in; required for those.
    #[serde(default, rename = "channelId", skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub channel_id: Option<String>,
}

impl EntityRef {
    /// Whether this is a channel message or thread named without its channel,
    /// which the web cannot load or open.
    pub fn needs_channel(&self) -> bool {
        matches!(
            self.entity_type,
            EntityType::ChannelMessage | EntityType::ChannelThread
        ) && self
            .channel_id
            .as_deref()
            .is_none_or(|channel| channel.trim().is_empty())
    }
}

/// The kinds of workspace item a view can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum EntityType {
    User,
    Chat,
    /// A channel, by its channel id; never a message id.
    Channel,
    /// A message in a channel: `id` is the message id and `channelId` its
    /// channel.
    ChannelMessage,
    Document,
    Project,
    EmailThread,
    CalendarEvent,
    Team,
    Call,
    ForeignEntity,
    StaticFile,
    CrmCompany,
    CrmContact,
    CrmPipeline,
    Reminder,
    Skill,
    AgentSession,
    ScheduledAction,
    Initiative,
    Database,
    DatabaseRow,
    Form,
    ExternalChat,
    Email,
    Routine,
    /// A thread in a channel: `id` is its root message id and `channelId` its
    /// channel.
    ChannelThread,
}

/// The facet a list groups its rows by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    Date,
    EntityType,
    Project,
}

/// The axis a container lays its children along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Row,
    Col,
}

/// How a container aligns its children across its axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

/// How a container spaces its children along its axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "snake_case")]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
}
