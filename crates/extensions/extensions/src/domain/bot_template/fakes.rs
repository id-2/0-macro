//! An in-memory bot service and the template the tests install.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use extension_manifest::BotTemplate;
use uuid::Uuid;

use super::{
    AutomationBlock, BotChanges, BotContents, BotTemplateInstaller, CreateBotError, CreatedBot,
    NewAutomation, NewBot,
};
use crate::domain::models::{PortError, UserId};

/// Most bots one person has in the fake.
pub(crate) const MAX_BOTS: usize = 6;

/// The manifest fixture's template.
pub(crate) fn inbox_template() -> BotTemplate {
    let manifest = include_bytes!("../../../../extension_manifest/fixtures/rox.bots.inbox.json");
    extension_manifest::decode_manifest_bytes(manifest)
        .expect("the fixture is valid")
        .bot_template
        .expect("the fixture is a bot template")
}

/// A bot as the fake stores it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FakeBot {
    pub(crate) owner: UserId,
    pub(crate) name: String,
    pub(crate) handle: String,
    pub(crate) contents: BotContents,
    /// Block reasons per automation.
    pub(crate) blocks: BTreeMap<Uuid, BTreeSet<AutomationBlock>>,
}

#[derive(Debug, Default)]
pub(crate) struct FakeBotState {
    pub(crate) bots: BTreeMap<Uuid, FakeBot>,
    pub(crate) connected: BTreeSet<String>,
}

/// In-memory [`BotTemplateInstaller`].
#[derive(Clone, Default)]
pub(crate) struct FakeBots {
    pub(crate) state: Arc<Mutex<FakeBotState>>,
}

impl FakeBots {
    pub(crate) fn connect(&self, app: &str) {
        self.state.lock().unwrap().connected.insert(app.to_owned());
    }

    /// Give `owner` a bot that came from no template.
    pub(crate) fn add(&self, owner: &UserId, handle: &str) {
        self.state.lock().unwrap().bots.insert(
            Uuid::now_v7(),
            FakeBot {
                owner: owner.clone(),
                name: handle.to_owned(),
                handle: handle.to_owned(),
                contents: BotContents::default(),
                blocks: BTreeMap::new(),
            },
        );
    }

    pub(crate) fn count(&self) -> usize {
        self.state.lock().unwrap().bots.len()
    }

    pub(crate) fn get(&self, bot_id: Uuid) -> FakeBot {
        self.state.lock().unwrap().bots[&bot_id].clone()
    }

    /// Change a bot as its owner would.
    pub(crate) fn edit(&self, bot_id: Uuid, change: impl FnOnce(&mut BotContents)) {
        let mut state = self.state.lock().unwrap();
        change(&mut state.bots.get_mut(&bot_id).expect("a bot").contents);
    }
}

fn write(bot: &mut FakeBot, automations: &[NewAutomation]) {
    for automation in automations {
        bot.contents
            .automations
            .insert(automation.id, automation.content.clone());
        bot.blocks.insert(automation.id, automation.blocks.clone());
    }
}

#[async_trait::async_trait]
impl BotTemplateInstaller for FakeBots {
    async fn has_room(&self, owner: &UserId) -> Result<bool, PortError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .bots
            .values()
            .filter(|bot| bot.owner == *owner)
            .count()
            < MAX_BOTS)
    }

    async fn connected(
        &self,
        _: &UserId,
        apps: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, PortError> {
        let state = self.state.lock().unwrap();
        Ok(apps.intersection(&state.connected).cloned().collect())
    }

    async fn create(&self, owner: &UserId, bot: &NewBot) -> Result<CreatedBot, CreateBotError> {
        let mut state = self.state.lock().unwrap();
        if state.bots.contains_key(&bot.id) {
            return Ok(CreatedBot { bot_id: bot.id });
        }
        let owned: Vec<&FakeBot> = state
            .bots
            .values()
            .filter(|bot| bot.owner == *owner)
            .collect();
        if owned.len() >= MAX_BOTS {
            return Err(CreateBotError::LimitReached);
        }
        if owned.iter().any(|existing| existing.handle == bot.handle) {
            return Err(CreateBotError::HandleTaken);
        }
        let mut created = FakeBot {
            owner: owner.clone(),
            name: bot.name.clone(),
            handle: bot.handle.clone(),
            contents: BotContents {
                instructions: bot.instructions.clone(),
                skills: bot.skills.clone(),
                automations: BTreeMap::new(),
            },
            blocks: BTreeMap::new(),
        };
        write(&mut created, &bot.automations);
        state.bots.insert(bot.id, created);
        Ok(CreatedBot { bot_id: bot.id })
    }

    async fn discard(&self, _: &UserId, bot_id: Uuid) -> Result<(), PortError> {
        self.state.lock().unwrap().bots.remove(&bot_id);
        Ok(())
    }

    async fn contents(
        &self,
        owner: &UserId,
        bot_id: Uuid,
    ) -> Result<Option<BotContents>, PortError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .bots
            .get(&bot_id)
            .filter(|bot| bot.owner == *owner)
            .map(|bot| bot.contents.clone()))
    }

    async fn update(
        &self,
        _: &UserId,
        bot_id: Uuid,
        changes: &BotChanges,
    ) -> Result<(), PortError> {
        let mut state = self.state.lock().unwrap();
        let bot = state.bots.get_mut(&bot_id).expect("a bot");
        if let Some(instructions) = &changes.instructions {
            bot.contents.instructions = instructions.clone();
        }
        if let Some(skills) = &changes.skills {
            bot.contents.skills = skills.clone();
        }
        write(bot, &changes.automations);
        Ok(())
    }
}
