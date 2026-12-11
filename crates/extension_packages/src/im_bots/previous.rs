//! Previous release `0.1.0` server entry for `rox.im-bots` rollback verification.

use crate::im_bots::simulator::{ImTransport, OpaqueSecretStore};
use crate::im_bots::{BotAgentRunner, ImBotsService, ImBotsSettings};
use std::sync::Arc;

pub const VERSION_PREVIOUS: &str = "0.1.0";

pub fn create_v0_1_0(
    secrets: Arc<OpaqueSecretStore>,
    transport: Arc<dyn ImTransport>,
    agent: Arc<dyn BotAgentRunner>,
) -> ImBotsService {
    ImBotsService::new(secrets, transport, agent, ImBotsSettings::default())
}
