//! Bots made from catalog templates: what a new bot starts with, the port that creates it, and which parts of a
//! newer template its owner is offered.
//!
//! A template release never becomes an install row. Applying its plan creates a bot of the person's own, and a
//! [`BotOrigin`] remembers the release it came from with a digest of every part, so an update can tell a part the
//! owner changed from one they left alone.

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use extension_manifest::{AutomationTrigger, BotTemplate, LocalizedText};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::models::{
    ErrorCode, OperationId, PackageId, PortError, UserId, Version, canonical_json_string,
};

#[cfg(test)]
pub(crate) mod fakes;

/// Longest handle a bot may have.
pub const MAX_HANDLE_CHARS: usize = 64;

/// Last suffix tried for a taken handle. A person's bots and their teams' bots share one set of handles.
const MAX_HANDLE_SUFFIX: u32 = 1000;

/// A language a template is written in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = ExtensionBotLocale)]
pub enum BotLocale {
    /// English.
    #[default]
    En,
    /// Russian.
    Ru,
}

impl BotLocale {
    /// The stored string.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }

    /// Parse the stored string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "en" => Some(Self::En),
            "ru" => Some(Self::Ru),
            _ => None,
        }
    }

    fn of(self, text: &LocalizedText) -> &str {
        match self {
            Self::En => &text.en,
            Self::Ru => &text.ru,
        }
    }
}

/// What the interface tells about the person who installs a template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionBotInstall)]
pub struct BotInstall {
    /// Language of the interface; names come from the template in it.
    pub locale: BotLocale,
    /// IANA time zone the automations' schedules run in.
    #[schema(value_type = String)]
    pub timezone: chrono_tz::Tz,
}

impl Default for BotInstall {
    /// English and UTC, for an agent's plan: it knows no interface.
    fn default() -> Self {
        Self {
            locale: BotLocale::default(),
            timezone: chrono_tz::UTC,
        }
    }
}

/// One automation on the screen a person confirms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotAutomationPreview)]
pub struct AutomationPreview {
    /// Its id in the template.
    pub id: String,
    /// Name in the person's language.
    pub name: String,
    /// Services it needs that the person has not connected.
    pub missing_connections: Vec<String>,
}

/// One service on the screen a person confirms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotConnectionPreview)]
pub struct ConnectionPreview {
    /// App slug.
    pub app: String,
    /// Whether the person has connected it.
    pub connected: bool,
}

/// The bot a plan creates. The plan digest covers it, so a consent binds to what was shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotPreview)]
pub struct BotPreview {
    /// Name in the person's language.
    pub name: String,
    /// Description in the person's language.
    pub description: String,
    /// Handle the bot asks for; it gets a suffix when the handle is taken.
    pub handle: String,
    /// Services the bot uses.
    pub connections: Vec<ConnectionPreview>,
    /// Automations the bot starts with, all off until the person tries each one.
    pub automations: Vec<AutomationPreview>,
}

/// When an installed automation runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[schema(as = ExtensionBotAutomationTrigger)]
pub enum InstalledTrigger {
    /// On a schedule.
    Schedule {
        /// Cron expression with a seconds field.
        cron: String,
        /// Time zone it is read in.
        #[schema(value_type = String)]
        timezone: chrono_tz::Tz,
    },
    /// When an event matches.
    Events {
        /// Filters as the routine service reads them.
        #[schema(value_type = Object)]
        filters: serde_json::Value,
    },
}

/// What an automation does: the part an owner may edit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotAutomationContent)]
pub struct AutomationContent {
    /// Name.
    pub name: String,
    /// What the bot is asked on every run.
    pub prompt: String,
    /// When it runs.
    pub trigger: InstalledTrigger,
}

/// Why a new automation does not run yet. The strings are the routine service's block reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationBlock {
    /// Its owner has not tried it out as it is now.
    AwaitingDryRun,
    /// A service it needs is not connected.
    MissingConnection,
}

impl AutomationBlock {
    /// The routine service's string.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwaitingDryRun => "awaiting_dry_run",
            Self::MissingConnection => "missing_connection",
        }
    }
}

/// An automation to create or replace on a bot.
#[derive(Debug, Clone, PartialEq)]
pub struct NewAutomation {
    /// The id it is stored under. Writing the same id again replaces it.
    pub id: Uuid,
    /// What it does.
    pub content: AutomationContent,
    /// Slugs of the apps it needs, connected or not.
    pub connections: BTreeSet<String>,
    /// What keeps it from running.
    pub blocks: BTreeSet<AutomationBlock>,
}

/// A bot to create.
#[derive(Debug, Clone, PartialEq)]
pub struct NewBot {
    /// The id the bot is stored under. Creating the same id again returns the first bot.
    pub id: Uuid,
    /// Name.
    pub name: String,
    /// Handle.
    pub handle: String,
    /// Description.
    pub description: String,
    /// Avatar as a data URL.
    pub avatar: String,
    /// Instructions.
    pub instructions: String,
    /// Skills turned on for it.
    pub skills: BTreeSet<Uuid>,
    /// Automations.
    pub automations: Vec<NewAutomation>,
}

/// A created bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedBot {
    /// Its id.
    pub bot_id: Uuid,
}

/// The parts of a bot a template can update, as they are now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotContents {
    /// Instructions.
    pub instructions: String,
    /// Skills turned on for it.
    pub skills: BTreeSet<Uuid>,
    /// Automations that still exist, by id.
    pub automations: BTreeMap<Uuid, AutomationContent>,
}

/// Parts of a bot to replace; an absent part stays as it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotChanges {
    /// New instructions.
    pub instructions: Option<String>,
    /// New set of skills turned on.
    pub skills: Option<BTreeSet<Uuid>>,
    /// Automations to add or replace.
    pub automations: Vec<NewAutomation>,
}

/// Why a bot was not created.
#[derive(Debug, thiserror::Error)]
pub enum CreateBotError {
    /// The person has as many bots as they may.
    #[error("the person has no room for another bot")]
    LimitReached,
    /// Another bot has the handle.
    #[error("the handle is taken")]
    HandleTaken,
    /// The bot service failed.
    #[error(transparent)]
    Port(#[from] PortError),
}

/// The services that own bots, their skills and automations, for the owner of a template's bot.
///
/// Every write is safe to repeat. The contents a method returns equal the contents another one was given, so the
/// digests of an untouched part agree.
#[async_trait::async_trait]
pub trait BotTemplateInstaller: Send + Sync + 'static {
    /// Whether the person may have one more bot.
    async fn has_room(&self, owner: &UserId) -> Result<bool, PortError>;

    /// The apps of `apps` the person has connected.
    async fn connected(
        &self,
        owner: &UserId,
        apps: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, PortError>;

    /// Create the bot with its skills and automations, all or nothing. The limit and the handle are checked in the
    /// transaction that writes the bot. Permission modes stay at the defaults of a new bot.
    async fn create(&self, owner: &UserId, bot: &NewBot) -> Result<CreatedBot, CreateBotError>;

    /// Delete a bot whose installation did not complete. A bot that does not exist is a success.
    async fn discard(&self, owner: &UserId, bot_id: Uuid) -> Result<(), PortError>;

    /// The bot's parts now, or `None` when the person no longer has it.
    async fn contents(
        &self,
        owner: &UserId,
        bot_id: Uuid,
    ) -> Result<Option<BotContents>, PortError>;

    /// Replace parts of the bot.
    async fn update(
        &self,
        owner: &UserId,
        bot_id: Uuid,
        changes: &BotChanges,
    ) -> Result<(), PortError>;
}

/// Hex SHA-256 of one part of a bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PartDigest(String);

impl PartDigest {
    /// Digest of a part's content.
    fn of(content: &impl Serialize) -> Self {
        let value = serde_json::to_value(content).unwrap_or_default();
        Self(hex::encode(Sha256::digest(canonical_json_string(&value))))
    }

    /// Wrap a stored digest.
    #[must_use]
    pub fn from_stored(hex: String) -> Self {
        Self(hex)
    }

    /// The hex string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where a bot came from (`bot_template_origin`).
#[derive(Debug, Clone, PartialEq)]
pub struct BotOrigin {
    /// The bot.
    pub bot_id: Uuid,
    /// Its owner.
    pub user_id: UserId,
    /// The operation that created it. Automation ids derive from it.
    pub operation_id: OperationId,
    /// Template package.
    pub template_id: PackageId,
    /// Template release the owner last installed or decided on.
    pub version: Version,
    /// Language and time zone the parts were written in.
    pub install: BotInstall,
    /// Digest of the template's instructions at `version`.
    pub instructions: PartDigest,
    /// Digest of the template's skills at `version`.
    pub skills: PartDigest,
    /// Digest of every template automation the owner was given or offered, by its id in the template.
    pub automations: BTreeMap<String, PartDigest>,
}

/// One part of a bot.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionBotPart)]
pub enum BotPart {
    /// The instructions.
    Instructions {},
    /// The skills turned on.
    Skills {},
    /// One automation.
    Automation {
        /// Its id in the template.
        id: String,
    },
}

/// One part a newer template offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotPartOffer)]
pub struct PartOffer {
    /// The part.
    pub part: BotPart,
    /// Whether the bot gets something it did not have, rather than a replacement.
    pub added: bool,
    /// Whether the owner changed the part since it was installed.
    pub changed_by_owner: bool,
    /// Whether the part is chosen unless the owner says otherwise. Never for a part they changed.
    pub preselected: bool,
    /// New instructions, for that part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// New skill ids, for that part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<BTreeSet<Uuid>>,
    /// The new automation, for that part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation: Option<AutomationContent>,
}

/// A newer release of a bot's template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotUpdateOffer)]
pub struct BotUpdateOffer {
    /// The release to name when applying.
    pub version: String,
    /// Parts that differ from the bot's.
    pub parts: Vec<PartOffer>,
}

/// A bot made from a template, as its owner sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionTemplateBot)]
pub struct TemplateBot {
    /// The bot.
    pub bot_id: Uuid,
    /// Template package.
    pub template_id: String,
    /// Template release it follows.
    pub version: String,
    /// Whether the catalog no longer offers the template. The bot keeps working.
    pub withdrawn: bool,
    /// A newer release with something to offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<BotUpdateOffer>,
}

struct RenderedAutomation {
    template_id: String,
    id: Uuid,
    content: AutomationContent,
    connections: BTreeSet<String>,
}

/// A template written out for one person: their language, their time zone, the ids of their bot.
pub(super) struct RenderedBot<'a> {
    template: &'a BotTemplate,
    locale: BotLocale,
    skills: BTreeSet<Uuid>,
    automations: Vec<RenderedAutomation>,
}

impl<'a> RenderedBot<'a> {
    pub(super) fn new(
        template: &'a BotTemplate,
        install: &BotInstall,
        operation_id: OperationId,
    ) -> Result<Self, ErrorCode> {
        let skills = template
            .skills
            .iter()
            .map(|skill| Uuid::from_str(skill.as_str()))
            .collect::<Result<_, _>>()
            .map_err(|_| ErrorCode::SchemaInvalid)?;
        let automations = template
            .automations
            .iter()
            .map(|automation| RenderedAutomation {
                template_id: automation.id.as_str().to_owned(),
                // Derived, not random: a repeated update finds the automation it already wrote.
                id: Uuid::new_v5(&operation_id.0, automation.id.as_str().as_bytes()),
                content: AutomationContent {
                    name: install.locale.of(&automation.name).to_owned(),
                    prompt: automation.prompt.clone(),
                    trigger: match &automation.trigger {
                        AutomationTrigger::Schedule { cron } => InstalledTrigger::Schedule {
                            cron: cron.as_str().to_owned(),
                            timezone: install.timezone,
                        },
                        AutomationTrigger::Events { filters } => InstalledTrigger::Events {
                            filters: serde_json::Value::Object(filters.clone()),
                        },
                    },
                },
                connections: automation
                    .connections
                    .iter()
                    .map(|connection| connection.as_str().to_owned())
                    .collect(),
            })
            .collect();
        Ok(Self {
            template,
            locale: install.locale,
            skills,
            automations,
        })
    }

    /// Every app the bot or one of its automations uses.
    pub(super) fn apps(&self) -> BTreeSet<String> {
        self.template
            .connections
            .iter()
            .map(|connection| connection.as_str().to_owned())
            .collect()
    }

    pub(super) fn preview(&self, connected: &BTreeSet<String>) -> BotPreview {
        BotPreview {
            name: self.locale.of(&self.template.name).to_owned(),
            description: self.locale.of(&self.template.description).to_owned(),
            handle: self.template.handle.as_str().to_owned(),
            connections: self
                .template
                .connections
                .iter()
                .map(|connection| ConnectionPreview {
                    app: connection.as_str().to_owned(),
                    connected: connected.contains(connection.as_str()),
                })
                .collect(),
            automations: self
                .automations
                .iter()
                .map(|automation| AutomationPreview {
                    id: automation.template_id.clone(),
                    name: automation.content.name.clone(),
                    missing_connections: automation
                        .connections
                        .difference(connected)
                        .cloned()
                        .collect(),
                })
                .collect(),
        }
    }

    pub(super) fn new_bot(&self, id: Uuid, handle: String, connected: &BTreeSet<String>) -> NewBot {
        NewBot {
            id,
            name: self.locale.of(&self.template.name).to_owned(),
            handle,
            description: self.locale.of(&self.template.description).to_owned(),
            avatar: self.template.avatar.as_str().to_owned(),
            instructions: self.template.instructions.clone(),
            skills: self.skills.clone(),
            automations: self
                .automations
                .iter()
                .map(|automation| new_automation(automation, connected))
                .collect(),
        }
    }

    pub(super) fn origin(
        &self,
        bot_id: Uuid,
        owner: &UserId,
        operation_id: OperationId,
        release: (&PackageId, &Version),
        install: &BotInstall,
    ) -> BotOrigin {
        BotOrigin {
            bot_id,
            user_id: owner.clone(),
            operation_id,
            template_id: release.0.clone(),
            version: release.1.clone(),
            install: install.clone(),
            instructions: PartDigest::of(&self.template.instructions),
            skills: PartDigest::of(&self.skills),
            automations: self.automation_digests(),
        }
    }

    fn automation_digests(&self) -> BTreeMap<String, PartDigest> {
        self.automations
            .iter()
            .map(|automation| {
                (
                    automation.template_id.clone(),
                    PartDigest::of(&automation.content),
                )
            })
            .collect()
    }

    /// Parts of this release that differ both from what the owner was last given and from what the bot has. An
    /// automation the owner deleted is not among them.
    pub(super) fn offers(&self, origin: &BotOrigin, now: &BotContents) -> Vec<PartOffer> {
        let mut offers = Vec::new();
        let instructions = PartDigest::of(&now.instructions);
        if let Some(offer) = replacement(
            BotPart::Instructions {},
            &PartDigest::of(&self.template.instructions),
            &origin.instructions,
            &instructions,
        ) {
            offers.push(PartOffer {
                instructions: Some(self.template.instructions.clone()),
                ..offer
            });
        }
        if let Some(offer) = replacement(
            BotPart::Skills {},
            &PartDigest::of(&self.skills),
            &origin.skills,
            &PartDigest::of(&now.skills),
        ) {
            offers.push(PartOffer {
                skills: Some(self.skills.clone()),
                ..offer
            });
        }

        for automation in &self.automations {
            let part = BotPart::Automation {
                id: automation.template_id.clone(),
            };
            let offer = match (
                origin.automations.get(&automation.template_id),
                now.automations.get(&automation.id),
            ) {
                (Some(given), Some(current)) => replacement(
                    part,
                    &PartDigest::of(&automation.content),
                    given,
                    &PartDigest::of(current),
                ),
                // Given once and gone: the owner deleted it.
                (Some(_), None) => None,
                // A repeat after a lost write finds it on the bot already.
                (None, Some(_)) => None,
                (None, None) => Some(PartOffer {
                    part,
                    added: true,
                    changed_by_owner: false,
                    preselected: true,
                    instructions: None,
                    skills: None,
                    automation: None,
                }),
            };
            if let Some(offer) = offer {
                offers.push(PartOffer {
                    automation: Some(automation.content.clone()),
                    ..offer
                });
            }
        }
        offers
    }

    /// Whether this release has the part at all.
    pub(super) fn has(&self, part: &BotPart) -> bool {
        match part {
            BotPart::Instructions {} | BotPart::Skills {} => true,
            BotPart::Automation { id } => self
                .automations
                .iter()
                .any(|automation| automation.template_id == *id),
        }
    }

    pub(super) fn changes(
        &self,
        parts: &BTreeSet<BotPart>,
        connected: &BTreeSet<String>,
    ) -> BotChanges {
        BotChanges {
            instructions: parts
                .contains(&BotPart::Instructions {})
                .then(|| self.template.instructions.clone()),
            skills: parts
                .contains(&BotPart::Skills {})
                .then(|| self.skills.clone()),
            automations: self
                .automations
                .iter()
                .filter(|automation| {
                    parts.contains(&BotPart::Automation {
                        id: automation.template_id.clone(),
                    })
                })
                .map(|automation| new_automation(automation, connected))
                .collect(),
        }
    }

    /// The origin after its owner decided on this release. A part they left out is recorded too, so it is not
    /// offered again until the template changes it once more.
    pub(super) fn decided(&self, origin: &BotOrigin, version: &Version) -> BotOrigin {
        let mut automations = origin.automations.clone();
        automations.extend(self.automation_digests());
        BotOrigin {
            version: version.clone(),
            instructions: PartDigest::of(&self.template.instructions),
            skills: PartDigest::of(&self.skills),
            automations,
            ..origin.clone()
        }
    }
}

/// The offer to replace a part, or `None` when the release brings nothing new to it.
fn replacement(
    part: BotPart,
    new: &PartDigest,
    given: &PartDigest,
    current: &PartDigest,
) -> Option<PartOffer> {
    if new == given || new == current {
        return None;
    }
    let changed_by_owner = current != given;
    Some(PartOffer {
        part,
        added: false,
        changed_by_owner,
        preselected: !changed_by_owner,
        instructions: None,
        skills: None,
        automation: None,
    })
}

fn new_automation(automation: &RenderedAutomation, connected: &BTreeSet<String>) -> NewAutomation {
    let mut blocks = BTreeSet::from([AutomationBlock::AwaitingDryRun]);
    if !automation.connections.is_subset(connected) {
        blocks.insert(AutomationBlock::MissingConnection);
    }
    NewAutomation {
        id: automation.id,
        content: automation.content.clone(),
        connections: automation.connections.clone(),
        blocks,
    }
}

/// `base`, then `base-2`, `base-3` and so on, with `base` shortened where the suffix would not fit.
pub(super) fn handles(base: &str) -> impl Iterator<Item = String> + '_ {
    let suffixed = (2..=MAX_HANDLE_SUFFIX).map(move |number| {
        let suffix = format!("-{number}");
        let kept: String = base.chars().take(MAX_HANDLE_CHARS - suffix.len()).collect();
        format!("{kept}{suffix}")
    });
    std::iter::once(base.to_owned()).chain(suffixed)
}
