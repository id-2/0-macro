//! A bot template: what a catalog release needs to make a person's own bot.
//! It is data only, so its package runs no code, asks for no capability and
//! contributes nothing to a profile.
//!
//! A template has no member for memory, logins, history, permission modes or
//! whether an automation is on: those are the owner's, and decoding refuses a
//! manifest that names one.

use crate::contribution::JsonObject;
use crate::ids::{AvatarData, BotHandle, ConnectionId, CronExpression, LocalId, SkillId};
use crate::manifest::{Execution, ExtensionManifest};
use crate::problem::{Problem, ProblemCode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeSet;

/// Longest name of a bot or an automation, in characters.
pub const MAX_BOT_NAME_CHARS: usize = 80;
/// Longest description of a bot, in characters.
pub const MAX_BOT_DESCRIPTION_CHARS: usize = 300;
/// Longest instructions of a bot, in bytes.
pub const MAX_BOT_INSTRUCTIONS_BYTES: usize = 32 * 1024;
/// Longest prompt of an automation, in bytes.
pub const MAX_AUTOMATION_PROMPT_BYTES: usize = 16 * 1024;
/// Most automations one template carries.
pub const MAX_TEMPLATE_AUTOMATIONS: usize = 10;
/// Most skills, and most connections, one template names.
pub const MAX_TEMPLATE_REFERENCES: usize = 20;
/// Longest avatar, as the text of its data URL. The catalog sends every
/// template's avatar at once.
pub const MAX_AVATAR_BYTES: usize = 16 * 1024;

/// A text in both languages a template is offered in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LocalizedText {
    pub en: String,
    pub ru: String,
}

/// What a bot made from this release starts with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotTemplate {
    /// The handle a new bot asks for; a suffix is added when it is taken.
    pub handle: BotHandle,
    pub name: LocalizedText,
    pub description: LocalizedText,
    pub avatar: AvatarData,
    pub instructions: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub skills: Vec<SkillId>,
    /// Every service the bot uses, its automations' included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub connections: Vec<ConnectionId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub automations: Vec<TemplateAutomation>,
}

/// One automation of a template: a prompt the bot runs on a trigger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TemplateAutomation {
    /// Names the automation across releases of the template.
    pub id: LocalId,
    pub name: LocalizedText,
    pub prompt: String,
    pub trigger: AutomationTrigger,
    /// The template's connections this automation cannot run without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub connections: Vec<ConnectionId>,
}

/// When an automation runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AutomationTrigger {
    /// On a schedule, in the owner's time zone.
    Schedule { cron: CronExpression },
    /// When an event matches; the routine service reads the filters.
    Events {
        #[specta(type = specta_typescript::Unknown)]
        filters: JsonObject,
    },
}

/// The rules of a manifest with a bot template that its types do not hold.
pub(crate) fn check(manifest: &ExtensionManifest, template: &BotTemplate) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut refuse = |place: &str, detail: String| {
        problems.push(Problem::new(ProblemCode::SchemaInvalid, place, detail));
    };

    if manifest.execution != (Execution::Declarative {}) {
        refuse(
            "execution",
            "should be declarative for a bot template".to_owned(),
        );
    }
    let carried = [
        ("contributions", manifest.contributions.is_empty()),
        ("permissions", manifest.permissions.is_empty()),
        ("dependencies", manifest.dependencies.is_empty()),
        ("parts", manifest.parts.is_empty()),
        ("settings", manifest.settings.is_empty()),
        ("migrations", manifest.migrations.is_empty()),
        ("remoteMcp", manifest.remote_mcp.is_empty()),
    ];
    for (place, empty) in carried {
        if !empty {
            refuse(place, "should be empty for a bot template".to_owned());
        }
    }
    if manifest.display.categories.len() != 1 {
        refuse(
            "display.categories",
            "should have exactly 1 entry for a bot template".to_owned(),
        );
    }

    let mut text = |place: String, value: &str, length: usize, limit: usize, unit: &str| {
        if value.trim().is_empty() || length > limit {
            refuse(&place, format!("should have 1 to {limit} {unit}"));
        }
    };
    let localized = [
        (
            "botTemplate.name".to_owned(),
            &template.name,
            MAX_BOT_NAME_CHARS,
        ),
        (
            "botTemplate.description".to_owned(),
            &template.description,
            MAX_BOT_DESCRIPTION_CHARS,
        ),
    ]
    .into_iter()
    .chain(
        template
            .automations
            .iter()
            .enumerate()
            .map(|(index, automation)| {
                (
                    format!("botTemplate.automations[{index}].name"),
                    &automation.name,
                    MAX_BOT_NAME_CHARS,
                )
            }),
    );
    for (place, value, limit) in localized {
        for (locale, value) in [("en", &value.en), ("ru", &value.ru)] {
            text(
                format!("{place}.{locale}"),
                value,
                value.chars().count(),
                limit,
                "characters",
            );
        }
    }
    text(
        "botTemplate.instructions".to_owned(),
        &template.instructions,
        template.instructions.len(),
        MAX_BOT_INSTRUCTIONS_BYTES,
        "bytes",
    );
    for (index, automation) in template.automations.iter().enumerate() {
        text(
            format!("botTemplate.automations[{index}].prompt"),
            &automation.prompt,
            automation.prompt.len(),
            MAX_AUTOMATION_PROMPT_BYTES,
            "bytes",
        );
    }

    if template.avatar.as_str().len() > MAX_AVATAR_BYTES {
        refuse(
            "botTemplate.avatar",
            format!("should be at most {MAX_AVATAR_BYTES} bytes"),
        );
    }
    let mut list = |place: &str, length: usize, distinct: usize, limit: usize| {
        if length > limit {
            refuse(place, format!("should have at most {limit} entries"));
        }
        if distinct != length {
            refuse(place, "should not repeat an entry".to_owned());
        }
    };
    let skills: BTreeSet<_> = template.skills.iter().collect();
    list(
        "botTemplate.skills",
        template.skills.len(),
        skills.len(),
        MAX_TEMPLATE_REFERENCES,
    );
    let connections: BTreeSet<_> = template.connections.iter().collect();
    list(
        "botTemplate.connections",
        template.connections.len(),
        connections.len(),
        MAX_TEMPLATE_REFERENCES,
    );
    let ids: BTreeSet<_> = template.automations.iter().map(|item| &item.id).collect();
    list(
        "botTemplate.automations",
        template.automations.len(),
        ids.len(),
        MAX_TEMPLATE_AUTOMATIONS,
    );

    for (index, automation) in template.automations.iter().enumerate() {
        let place = format!("botTemplate.automations[{index}]");
        if !automation
            .connections
            .iter()
            .all(|connection| connections.contains(connection))
        {
            refuse(
                &format!("{place}.connections"),
                "should name connections of the template".to_owned(),
            );
        }
        if matches!(&automation.trigger, AutomationTrigger::Events { filters } if filters.is_empty())
        {
            refuse(
                &format!("{place}.trigger.filters"),
                "should name at least 1 filter".to_owned(),
            );
        }
    }
    problems
}
