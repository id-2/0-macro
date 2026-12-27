//! What the owner reads about an action, in the language they use Rox in.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Action, ActionClass, ActionType, tools::WebStep};

/// The languages the server writes to owners in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wording {
    /// Also for a language there is no text in, and an unknown one.
    #[default]
    English,
    /// Russian.
    Russian,
}

impl Wording {
    /// The texts for a reader of `language`, a BCP 47 tag.
    #[must_use]
    pub fn of(language: Option<&str>) -> Self {
        match language {
            Some("ru") => Self::Russian,
            _ => Self::English,
        }
    }
}

impl ActionType {
    /// What it does.
    fn phrase(self, wording: Wording) -> &'static str {
        let (english, russian) = match self {
            Self::Read => ("Read", "Прочитать"),
            Self::EditWorkspace => ("Change your items", "Изменить ваши материалы"),
            Self::SendEmail => ("Send email", "Отправить письмо"),
            Self::SendMessage => ("Send a message", "Отправить сообщение"),
            Self::ChangeCalendar => ("Change the calendar", "Изменить календарь"),
            Self::ShareAccess => ("Change who has access", "Изменить доступ"),
            Self::ManagePeople => (
                "Change people or channels",
                "Изменить состав людей или каналы",
            ),
            Self::StartWork => ("Start work", "Запустить работу"),
            Self::UseConnectedApp => (
                "Use a connected app",
                "Использовать подключённое приложение",
            ),
            Self::ActOnWebsite => ("Act on a website", "Действовать на сайте"),
            Self::ChangeSettings => ("Change settings", "Изменить настройки"),
        };
        match wording {
            Wording::English => english,
            Wording::Russian => russian,
        }
    }
}

/// What [`Action::summary`] says that neither the type nor the recipients do,
/// for a client that words the action itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActionDetails {
    /// What it does, when that is narrower than its type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub special: Option<SpecialAction>,
    /// The connected app's tool it uses, whose arguments are the app's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub tool: Option<String>,
    /// What it is about, such as an email's subject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub subject: Option<String>,
}

/// An action the owner is told of by more than its type.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    strum::IntoStaticStr,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum SpecialAction {
    /// Opening a web page.
    OpenPage,
    /// Starting or steering another agent.
    StartAgent,
    /// Changing a skill.
    ChangeSkill,
}

impl SpecialAction {
    /// The name clients know it by.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.into()
    }

    /// What it does.
    fn phrase(self, wording: Wording) -> &'static str {
        let (english, russian) = match self {
            Self::OpenPage => ("Open a web page", "Открыть веб-страницу"),
            Self::StartAgent => (
                "Start or steer another agent",
                "Запустить другого агента или управлять им",
            ),
            Self::ChangeSkill => ("Change a skill", "Изменить навык"),
        };
        match wording {
            Wording::English => english,
            Wording::Russian => russian,
        }
    }
}

impl WebStep<'_> {
    /// What it does on the page and to what, such as `click button "Next"`.
    fn line(&self, wording: Wording) -> String {
        /// Both parts are the page's or the bot's words, however many.
        const LONGEST_PART: usize = 80;
        // Quoted as JSON, so that a name can't pass for the end of itself.
        let quoted = |text: &str| {
            let mut part: String = text.chars().take(LONGEST_PART).collect();
            if part.len() < text.len() {
                part.push('…');
            }
            Value::String(part).to_string()
        };
        let mut line = match wording {
            Wording::English => format!("{} {} ", self.action, self.role),
            Wording::Russian => {
                let action = match self.action {
                    "click" => "нажать",
                    "fill" => "заполнить",
                    "submit" => "отправить форму",
                    other => other,
                };
                let role = match self.role {
                    "button" => "кнопка",
                    "link" => "ссылка",
                    "textbox" => "поле",
                    "searchbox" => "поле поиска",
                    "checkbox" => "флажок",
                    "radio" => "переключатель",
                    "combobox" => "список",
                    "tab" => "вкладка",
                    "menuitem" => "пункт меню",
                    other => other,
                };
                format!("{action}, {role} ")
            }
        };
        line.push_str(&quoted(self.name));
        if let Some(value) = self.value {
            line.push_str(" = ");
            line.push_str(&quoted(value));
        }
        line
    }
}

impl Action {
    /// The step in the bot's browser it is, if it is one.
    fn web_step(&self) -> Option<WebStep<'_>> {
        if self.connected {
            return None;
        }
        WebStep::of(&self.operation, &self.content)
    }

    /// What to say of it besides its type and whom it reaches.
    #[must_use]
    pub fn details(&self) -> ActionDetails {
        const LONGEST_SUBJECT: usize = 120;
        let special = match self.class {
            ActionClass::Typed(ActionType::Read) if self.opens_address() => {
                Some(SpecialAction::OpenPage)
            }
            ActionClass::Asked(ActionType::StartWork) => Some(SpecialAction::StartAgent),
            ActionClass::Asked(ActionType::EditWorkspace) => Some(SpecialAction::ChangeSkill),
            _ => None,
        };
        let uses_app =
            self.connected || self.class == ActionClass::Typed(ActionType::UseConnectedApp);
        let body = self.content.get("body").unwrap_or(&self.content);
        let body = body.get("message").unwrap_or(body);
        let subject = ["subject", "title", "name"]
            .iter()
            .find_map(|key| body.get(key)?.as_str())
            .map(str::trim)
            .filter(|subject| !subject.is_empty())
            .map(|subject| subject.chars().take(LONGEST_SUBJECT).collect());
        ActionDetails {
            special,
            tool: uses_app.then(|| self.operation.clone()),
            subject: match self.web_step() {
                Some(step) => Some(step.line(Wording::English)),
                None => subject,
            },
        }
    }

    /// One line for the owner: what it does, to whom, and about what.
    #[must_use]
    pub fn summary(&self, wording: Wording) -> String {
        let either = |english: &str, russian: &str| match wording {
            Wording::English => english.to_owned(),
            Wording::Russian => russian.to_owned(),
        };
        let details = self.details();
        let mut summary = match (details.special, details.tool, self.mode_type()) {
            (Some(special), ..) => special.phrase(wording).to_owned(),
            (None, Some(tool), _) => format!("{} {tool}", either("Use", "Использовать")),
            (None, None, Some(action_type)) => action_type.phrase(wording).to_owned(),
            (None, None, None) => self.operation.clone(),
        };
        let web_step = self.web_step();
        let names = self.recipients.names();
        if !names.is_empty() {
            let is_at_site = self.opens_address() || web_step.is_some();
            let names = names.join(", ");
            summary.push_str(&match wording {
                Wording::English if is_at_site => format!(" at {names}"),
                Wording::English => format!(" to {names}"),
                // No preposition fits every type and every kind of recipient.
                Wording::Russian => format!(" ({names})"),
            });
        }
        let subject = match web_step {
            Some(step) => Some(step.line(wording)),
            None => details.subject,
        };
        if let Some(subject) = subject {
            summary.push_str(": ");
            summary.push_str(&subject);
        }
        summary
    }
}
