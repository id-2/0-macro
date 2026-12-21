//! Persona names and pictures for private agent conversations.

use bot_id::BotId;
use bots_core::ports::BotRepo;
use rox_user_id::user_id::RoxUserIdStr;
use std::collections::HashMap;
use uuid::Uuid;
use {
    channels_core::agent_dm::AgentDmProfile, channels_core::agent_dm::AgentDmProfiles,
    channels_core::agent_dm::AgentDmRepo,
};

/// Reads historical persona presentation through its owning domain port.
pub struct AgentDmProfileReader<C, B> {
    channels: C,
    bots: B,
}

impl<C, B> AgentDmProfileReader<C, B> {
    /// Compose channel binding and bot profile readers at the service root.
    pub fn new(channels: C, bots: B) -> Self {
        Self { channels, bots }
    }
}

#[async_trait::async_trait]
impl<C: AgentDmRepo, B: BotRepo> AgentDmProfiles for AgentDmProfileReader<C, B> {
    async fn for_channels(
        &self,
        user_id: RoxUserIdStr<'static>,
        channel_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, AgentDmProfile>, rootcause::Report> {
        if channel_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let bindings: Vec<_> = self
            .channels
            .for_user(user_id)
            .await
            .map_err(|error| rootcause::report!(error))?
            .into_iter()
            .filter(|dm| channel_ids.contains(&dm.channel_id))
            .collect();
        let bot_ids: Vec<_> = bindings.iter().map(|dm| dm.bot_id).collect();
        let profiles = self
            .bots
            .get_bot_profiles(&bot_ids)
            .await
            .map_err(|error| rootcause::report!(error.into()))?;
        Ok(bindings
            .into_iter()
            .map(|dm| {
                let profile = profiles.get(&dm.bot_id);
                (
                    dm.channel_id,
                    AgentDmProfile {
                        bot_id: dm.bot_id,
                        name: profile
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "Unavailable agent".to_owned()),
                        avatar_url: profile.and_then(|p| p.avatar_url.clone()),
                    },
                )
            })
            .collect())
    }
}
