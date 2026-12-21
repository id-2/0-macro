//! What a personal bot may do on its own.
//!
//! Everything a bot does is one of its owner's tools or a request its code
//! sends. The tables here say which type of action each one is, and
//! [`decide`] says what happens to it: it runs, waits for the owner, is left
//! to them, or is only drafted. Tool annotations play no part: they are
//! hints, and a provider may ignore them.
//!
//! A tool or a request with no entry is asked about every time.

mod operations;
mod tools;

pub use tools::is_listed as is_listed_tool;

#[cfg(test)]
mod test;

use agent_attribution::scope::{SessionScope, matches};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

/// A type of action whose mode the owner chooses.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    strum::EnumString,
    strum::EnumIter,
    strum::IntoStaticStr,
    strum::Display,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ActionType {
    /// Reading what the owner can see, and the web.
    Read,
    /// Changing the owner's own items, with nobody else told.
    EditWorkspace,
    /// Sending or scheduling email.
    SendEmail,
    /// Posting messages and comments, and calling people.
    SendMessage,
    /// Creating, changing or answering events and bookings.
    ChangeCalendar,
    /// Changing who can see an item.
    ShareAccess,
    /// Changing teams, channels and who is in them.
    ManagePeople,
    /// Starting agents, automations and imports.
    StartWork,
    /// Using an app outside Rox.
    UseConnectedApp,
    /// Typing, clicking and submitting on a website.
    ActOnWebsite,
    /// Changing account, team and integration settings.
    ChangeSettings,
}

impl ActionType {
    /// The mode of a bot whose owner has not chosen one.
    #[must_use]
    pub fn default_mode(self) -> ActionMode {
        if self.is_external() {
            ActionMode::AskFirst
        } else {
            ActionMode::DoIt
        }
    }

    /// Whether anybody or anything but the owner's own workspace is affected.
    #[must_use]
    pub fn is_external(self) -> bool {
        !matches!(self, Self::Read | Self::EditWorkspace)
    }

    /// Whether [`ActionMode::DoIt`] also needs the owner's standing grant,
    /// which names who may be reached.
    #[must_use]
    pub fn needs_grant(self) -> bool {
        matches!(
            self,
            Self::SendEmail | Self::SendMessage | Self::ChangeCalendar
        )
    }

    /// Whether the action is aimed at someone, so that a grant covers it only
    /// when it is known who that is.
    fn has_recipients(self) -> bool {
        self.needs_grant() || matches!(self, Self::ShareAccess | Self::ManagePeople)
    }

    /// The type as it is stored.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }

    /// What it does, in words the owner reads.
    fn phrase(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::EditWorkspace => "Change your items",
            Self::SendEmail => "Send email",
            Self::SendMessage => "Send a message",
            Self::ChangeCalendar => "Change the calendar",
            Self::ShareAccess => "Change who has access",
            Self::ManagePeople => "Change people or channels",
            Self::StartWork => "Start work",
            Self::UseConnectedApp => "Use a connected app",
            Self::ActOnWebsite => "Act on a website",
            Self::ChangeSettings => "Change settings",
        }
    }
}

/// How far a bot goes on its own, from most to least.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    strum::EnumString,
    strum::IntoStaticStr,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ActionMode {
    /// Do it.
    DoIt,
    /// Do it in a turn the owner started; otherwise ask.
    DoIfAsked,
    /// Ask first.
    AskFirst,
    /// Leave it to the owner.
    HandOver,
}

impl ActionMode {
    /// The mode as it is stored.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

/// What a bot always leaves to its owner, whatever the mode or grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HardAction {
    /// Paying, or changing what is paid.
    Payment,
    /// Reading or changing passwords.
    PasswordChange,
    /// Deleting something nothing restores.
    IrreversibleDeletion,
    /// Signing in, minting credentials, and giving the owner's own approvals.
    OwnerDecision,
}

/// What the tables say about a tool or a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionClass {
    /// Governed by the owner's mode for the type.
    Typed(ActionType),
    /// Always left to the owner.
    Hard(HardAction),
    /// Always asked about: no entry, or an entry that says so.
    AlwaysAsk,
    /// Part of the session itself. What it leads to is checked on its own,
    /// such as each request of a program.
    Session,
    /// The bot's own memory.
    Memory,
    /// A change to an agent. For the owner's personal bots the bots service
    /// proposes it to the owner; for any other agent it is asked about.
    BotSettings,
}

/// Whom an action reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recipients {
    /// The type has nobody to name.
    None,
    /// Exactly these, normalized with [`normalize_recipient`].
    Known(Vec<String>),
    /// Somebody the call does not name.
    Unknown,
}

impl Recipients {
    /// The recipients as they are stored and shown.
    #[must_use]
    pub fn names(&self) -> &[String] {
        match self {
            Self::Known(names) => names,
            Self::None | Self::Unknown => &[],
        }
    }
}

/// One spelling per recipient: an email address, or `kind:id` for a place
/// messages are posted to, such as `channel:…` and `external_chat:…`.
#[must_use]
pub fn normalize_recipient(recipient: &str) -> String {
    recipient.trim().to_lowercase()
}

/// One thing a bot is about to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    /// The tool's name, or the request's method and path.
    pub operation: String,
    /// What the tables say.
    pub class: ActionClass,
    /// Whom it reaches.
    pub recipients: Recipients,
    /// All of it: what the owner approves is exactly this.
    pub content: Value,
    /// The agent a [`ActionClass::BotSettings`] change is about.
    pub agent: Option<Uuid>,
}

impl Action {
    /// A call to one of Rox's own tools.
    #[must_use]
    pub fn tool(name: &str, arguments: &Value) -> Self {
        let class = tools::class_of(name);
        Self {
            operation: name.to_owned(),
            class,
            recipients: recipients(class, || tools::recipients(name, arguments)),
            content: arguments.clone(),
            agent: arguments
                .get("botId")
                .and_then(Value::as_str)
                .and_then(|id| id.parse().ok()),
        }
    }

    /// A call to a tool of a connected app or another MCP server.
    #[must_use]
    pub fn connected_tool(server: &str, tool: &str, arguments: &Value) -> Self {
        Self {
            operation: format!("{server}/{tool}"),
            class: tools::connected_class(tool),
            recipients: Recipients::None,
            content: arguments.clone(),
            agent: None,
        }
    }

    /// A request a program sent with the bot's credential. `body` is the JSON
    /// body, or what stands for one that is not JSON.
    #[must_use]
    pub fn request(method: &str, path: &str, query: Option<&str>, body: &Value) -> Self {
        // A connected app's tool is judged as the direct call is.
        if method == "POST"
            && CONNECTED_CALLS
                .iter()
                .any(|template| matches(path, template))
        {
            let tool = body.get("tool").and_then(Value::as_str).unwrap_or_default();
            let mut segments = path.trim_end_matches('/').rsplit('/').skip(1);
            let server = segments.next().unwrap_or_default();
            let arguments = body.get("arguments").unwrap_or(&Value::Null);
            return Self::connected_tool(server, tool, arguments);
        }
        let class = class_of_request(method, path);
        Self {
            operation: format!("{method} {path}"),
            class,
            recipients: recipients(class, || request_recipients(method, path, body)),
            content: json!({"method": method, "path": path, "query": query, "body": body}),
            agent: path
                .split('/')
                .skip_while(|segment| !matches!(*segment, "agents" | "bots"))
                .nth(1)
                .and_then(|id| id.parse().ok()),
        }
    }

    /// The type of action, when it has one.
    #[must_use]
    pub fn action_type(&self) -> Option<ActionType> {
        match self.class {
            ActionClass::Typed(action_type) => Some(action_type),
            _ => None,
        }
    }

    /// Whether it affects anything but the owner's own workspace, so it is
    /// recorded before it happens.
    #[must_use]
    pub fn is_external(&self) -> bool {
        match self.class {
            ActionClass::Typed(action_type) => action_type.is_external(),
            ActionClass::Hard(_) | ActionClass::AlwaysAsk => true,
            ActionClass::Session | ActionClass::Memory | ActionClass::BotSettings => false,
        }
    }

    /// One line for the owner: what it does, to whom, and about what.
    #[must_use]
    pub fn summary(&self) -> String {
        const LONGEST_TITLE: usize = 120;
        let mut summary = match self.class {
            ActionClass::Typed(ActionType::UseConnectedApp) => {
                format!("Use {}", self.operation)
            }
            ActionClass::Typed(action_type) => action_type.phrase().to_owned(),
            _ => self.operation.clone(),
        };
        let names = self.recipients.names();
        if !names.is_empty() {
            summary.push_str(" to ");
            summary.push_str(&names.join(", "));
        }
        let body = self.content.get("body").unwrap_or(&self.content);
        let body = body.get("message").unwrap_or(body);
        let title = ["subject", "title", "name"]
            .iter()
            .find_map(|key| body.get(key)?.as_str());
        if let Some(title) = title.map(str::trim).filter(|title| !title.is_empty()) {
            summary.push_str(": ");
            summary.extend(title.chars().take(LONGEST_TITLE));
        }
        summary
    }
}

/// The routes a program calls a connected app's tool through.
const CONNECTED_CALLS: [&str; 2] = [
    "/agent-sessions/{id}/code-executions/{id}/connected-apps/{kind}/{key}/calls",
    "/teammates/me/connected-apps/{kind}/{key}/calls",
];

/// Whom an action of `class` reaches: nobody for a type that is not aimed at
/// anyone, else what `read` finds in the call.
fn recipients(class: ActionClass, read: impl FnOnce() -> Recipients) -> Recipients {
    match class {
        ActionClass::Typed(action_type) if action_type.has_recipients() => read(),
        _ => Recipients::None,
    }
}

/// Whether the tables name the request, so a new SDK write is not forgotten.
#[must_use]
pub fn is_listed_request(method: &str, path: &str) -> bool {
    listed_class(method, path).is_some()
}

/// The type of action a request is.
fn class_of_request(method: &str, path: &str) -> ActionClass {
    match listed_class(method, path) {
        Some(class) => class,
        // Reads by method, less the paths that run writes too, and the reads
        // sent as POST.
        None if SessionScope::DryRun.allows(method, path) => ActionClass::Typed(ActionType::Read),
        None => ActionClass::AlwaysAsk,
    }
}

/// The table's entry for a request. Of the entries whose path matches, the
/// one naming the most of it wins, as it does in the services' routers.
fn listed_class(method: &str, path: &str) -> Option<ActionClass> {
    let named = |template: &str| {
        template
            .split('/')
            .filter(|segment| !segment.starts_with('{'))
            .count()
    };
    operations::OPERATIONS
        .iter()
        .flat_map(|(class, list)| list.iter().map(move |entry| (*class, entry)))
        .filter(|(_, (listed, template))| *listed == method && matches(path, template))
        .max_by_key(|(_, (_, template))| named(template))
        .map(|(class, _)| class)
}

/// The addresses in `value`'s lists `keys`, whose items carry an `email`.
/// Unknown when an item has none.
fn emails(value: &Value, keys: &[&str]) -> Recipients {
    let mut found = Vec::new();
    for key in keys {
        let list = match value.get(key) {
            None | Some(Value::Null) => continue,
            Some(Value::Array(list)) => list,
            Some(_) => return Recipients::Unknown,
        };
        for item in list {
            let Some(email) = item.get("email").and_then(Value::as_str) else {
                return Recipients::Unknown;
            };
            found.push(normalize_recipient(email));
        }
    }
    found.sort();
    found.dedup();
    Recipients::Known(found)
}

/// The people an email names. One that names nobody goes wherever its draft
/// or thread says, which the call does not show.
fn email_recipients(message: &Value) -> Recipients {
    match emails(message, &["to", "cc", "bcc"]) {
        Recipients::Known(names) if names.is_empty() => Recipients::Unknown,
        recipients => recipients,
    }
}

/// Whom a request reaches, for the requests that say so. A change to an
/// existing event also reaches the guests it already has, so only a new
/// event's guests are known.
fn request_recipients(method: &str, path: &str, body: &Value) -> Recipients {
    let is = |wanted: &str, template: &str| method == wanted && matches(path, template);
    if is("POST", "/email/messages") {
        return body
            .get("message")
            .map_or(Recipients::Unknown, email_recipients);
    }
    if is("POST", "/email/send-confirmed") {
        return email_recipients(body);
    }
    if is("POST", "/calendar/events/create-confirmed") || is("POST", "/events") {
        return emails(body, &["attendees"]);
    }
    let segments: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    if is("POST", "/messages/{type}/{id}")
        && let [.., parent, id] = segments.as_slice()
    {
        return Recipients::Known(vec![normalize_recipient(&format!("{parent}:{id}"))]);
    }
    if is("POST", "/external-chats/{id}/sends")
        && let [.., id, _] = segments.as_slice()
    {
        return Recipients::Known(vec![normalize_recipient(&format!("external_chat:{id}"))]);
    }
    Recipients::Unknown
}

/// Whether what a run does takes effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunMode {
    /// It does.
    #[default]
    Execute,
    /// A trial: every action is drafted, and memory stays as it is.
    Draft,
}

/// The owner's permission to act without asking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// Its id, recorded with every action it allowed.
    pub id: Uuid,
    /// The type of action it covers.
    pub action_type: ActionType,
    /// The one automation it is limited to; `None` for the bot's own.
    pub automation_id: Option<Uuid>,
    /// Who may be reached, besides the owner.
    pub recipients: Vec<String>,
}

/// Everything about the moment that bears on an action.
#[derive(Clone, Debug)]
pub struct Circumstances {
    /// The owner's mode for the action's type.
    pub mode: ActionMode,
    /// Whether the run is a trial.
    pub run: RunMode,
    /// Whether the owner paused the bot.
    pub paused: bool,
    /// Whether the owner started the turn themselves.
    pub asked_by_owner: bool,
    /// The automation the session is carrying out.
    pub automation: Option<Uuid>,
    /// The owner's own addresses.
    pub owner_addresses: Vec<String>,
    /// The owner's live grants to this bot.
    pub grants: Vec<Grant>,
}

/// Why a bot leaves an action to its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandOver {
    /// It is on the list no setting changes.
    Hard(HardAction),
    /// The owner chose so.
    Mode,
}

/// Why an action does not happen at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The bot is paused.
    Paused,
    /// A trial changes no memory.
    DraftMemory,
}

/// What happens to an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// It runs, by this grant when one was needed.
    Run {
        /// The grant that allowed it.
        grant: Option<Uuid>,
    },
    /// It is only drafted.
    Draft,
    /// It waits for the owner's approval.
    Ask,
    /// The owner does it.
    HandOver(HandOver),
    /// It does not happen.
    Refuse(Refusal),
}

/// Decide what happens to `action`.
///
/// The order is the policy: a pause stops everything but reading; the fixed
/// list goes to the owner before any mode or grant is read; then their own
/// choice to do it themselves; then a trial, which does nothing; then grants
/// and modes.
#[must_use]
pub fn decide(action: &Action, now: &Circumstances) -> Decision {
    const RUN: Decision = Decision::Run { grant: None };
    if action.class == ActionClass::Session {
        return RUN;
    }
    if now.paused && action.class != ActionClass::Typed(ActionType::Read) {
        return Decision::Refuse(Refusal::Paused);
    }
    let action_type = match action.class {
        ActionClass::Session => return RUN,
        ActionClass::Hard(hard) => return Decision::HandOver(HandOver::Hard(hard)),
        ActionClass::Memory if now.run == RunMode::Draft => {
            return Decision::Refuse(Refusal::DraftMemory);
        }
        ActionClass::Memory => return RUN,
        ActionClass::BotSettings | ActionClass::AlwaysAsk if now.run == RunMode::Draft => {
            return Decision::Draft;
        }
        ActionClass::BotSettings => return RUN,
        ActionClass::AlwaysAsk => return Decision::Ask,
        ActionClass::Typed(action_type) => action_type,
    };
    if now.mode == ActionMode::HandOver {
        return Decision::HandOver(HandOver::Mode);
    }
    if now.run == RunMode::Draft && action_type != ActionType::Read {
        return Decision::Draft;
    }

    let granted = |automation: Option<Uuid>| {
        now.grants
            .iter()
            .find(|grant| {
                grant.action_type == action_type
                    && grant.automation_id == automation
                    && reaches_only(&action.recipients, &now.owner_addresses, &grant.recipients)
            })
            .map(|grant| grant.id)
    };
    // An automation's own grant is the owner's answer to its card, so it
    // stands even where the bot asks first.
    if now.automation.is_some()
        && let Some(grant) = granted(now.automation)
    {
        return Decision::Run { grant: Some(grant) };
    }
    match now.mode {
        ActionMode::DoIt if !action_type.needs_grant() => RUN,
        ActionMode::DoIt => {
            granted(None).map_or(Decision::Ask, |grant| Decision::Run { grant: Some(grant) })
        }
        ActionMode::DoIfAsked if now.asked_by_owner => RUN,
        ActionMode::DoIfAsked | ActionMode::AskFirst => Decision::Ask,
        ActionMode::HandOver => Decision::HandOver(HandOver::Mode),
    }
}

/// Whether everybody an action reaches is the owner or in `allowed`.
fn reaches_only(recipients: &Recipients, owner: &[String], allowed: &[String]) -> bool {
    match recipients {
        Recipients::None => true,
        Recipients::Known(names) => names
            .iter()
            .all(|name| owner.contains(name) || allowed.contains(name)),
        Recipients::Unknown => false,
    }
}
