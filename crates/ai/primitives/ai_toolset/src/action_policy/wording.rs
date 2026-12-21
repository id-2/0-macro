//! What the owner reads about an action, in the language they use Rox in.

use super::{Action, ActionClass, ActionType};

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

impl Action {
    /// One line for the owner: what it does, to whom, and about what.
    #[must_use]
    pub fn summary(&self, wording: Wording) -> String {
        const LONGEST_TITLE: usize = 120;
        let either = |english: &str, russian: &str| match wording {
            Wording::English => english.to_owned(),
            Wording::Russian => russian.to_owned(),
        };
        let mut summary = match self.class {
            ActionClass::Typed(ActionType::UseConnectedApp) => {
                format!("{} {}", either("Use", "Использовать"), self.operation)
            }
            ActionClass::Typed(ActionType::Read) if self.opens_address() => {
                either("Open a web page", "Открыть веб-страницу")
            }
            ActionClass::Asked(ActionType::StartWork) => either(
                "Start or steer another agent",
                "Запустить другого агента или управлять им",
            ),
            ActionClass::Asked(ActionType::EditWorkspace) => {
                either("Change a skill", "Изменить навык")
            }
            ActionClass::Typed(action_type) | ActionClass::Asked(action_type) => {
                action_type.phrase(wording).to_owned()
            }
            _ => self.operation.clone(),
        };
        let names = self.recipients.names();
        if !names.is_empty() {
            let names = names.join(", ");
            summary.push_str(&match wording {
                Wording::English if self.opens_address() => format!(" at {names}"),
                Wording::English => format!(" to {names}"),
                // No preposition fits every type and every kind of recipient.
                Wording::Russian => format!(" ({names})"),
            });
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
