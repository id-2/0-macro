//! Server module for D25 `rox.im-bots` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-im-bundle` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`;
//! Satori payload mapping reference MIT © Shigma).
//! Provides isolated per-(bot, chat) messaging sessions using opaque `secrets.use`
//! references, durable per-(bot, event_id) deduplication surviving restarts,
//! owner-only default access rules, and idempotent outbound send receipts.

pub mod previous;
pub mod simulator;
#[cfg(test)]
mod test;

use crate::im_bots::simulator::{
    BotPlatform, ChannelMode, ImTransport, OpaqueSecretStore, SecretRef, TransportOutcome,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const PACKAGE_ID: &str = "rox.im-bots";
pub const VERSION_CURRENT: &str = "0.1.1";
pub const SERVER_HANDLERS: &[&str] = &[
    "toolImReply",
    "imPlatformAdapter",
    "onSessionClosed",
    "watchConnections",
];

/// Canonical composite key isolating chat histories across bots (`${bot}|${chat_id}`).
pub fn im_chat_key(bot_id: &str, chat_id: &str) -> String {
    format!("{bot_id}|{chat_id}")
}

/// Canonical composite key isolating event dedup across bots (`${bot}|${event_id}`).
pub fn im_message_key(bot_id: &str, event_id: &str) -> String {
    format!("{bot_id}|{event_id}")
}

/// Access policy for one bot. Defaults to owner-only (never upstream's allow-all).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotAccessRule {
    pub users: Vec<String>,
    pub chats: Vec<String>,
    pub writable: bool,
}

impl BotAccessRule {
    pub fn owner_only(owner_id: impl Into<String>) -> Self {
        Self {
            users: vec![owner_id.into()],
            chats: Vec::new(),
            writable: true,
        }
    }

    pub fn admits(&self, sender_id: &str, chat_id: &str) -> bool {
        let user_ok = !self.users.is_empty() && self.users.iter().any(|u| u == sender_id);
        let chat_ok = self.chats.is_empty() || self.chats.iter().any(|c| c == chat_id);
        user_ok && chat_ok
    }
}

/// Stored bot configuration. Holds ONLY [`SecretRef`], never plaintext credentials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotRecord {
    pub bot_id: String,
    pub label: String,
    pub platform: BotPlatform,
    pub app_id: String,
    pub secret_ref: SecretRef,
    pub enabled: bool,
    pub access: BotAccessRule,
    pub agent_id: String,
}

/// Normalized inbound event from Feishu/Lark schema 2.0 or QQ gateway.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboundEvent {
    pub bot_id: String,
    pub event_id: String,
    pub message_id: String,
    pub chat_id: String,
    pub sender_id: String,
    pub text: String,
}

/// Raw Feishu/Lark Open Platform schema 2.0 event payload.
#[derive(Debug, Clone, Deserialize)]
pub struct FeishuEventV2 {
    pub header: FeishuHeader,
    pub event: FeishuMessageEvent,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeishuHeader {
    pub event_id: String,
    pub event_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeishuMessageEvent {
    pub sender: FeishuSender,
    pub message: FeishuMessageBody,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeishuSender {
    pub sender_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FeishuMessageBody {
    pub message_id: String,
    pub chat_id: String,
    pub content: String,
}

/// Raw QQ bot gateway payload (`C2C_MESSAGE_CREATE` / `GROUP_AT_MESSAGE_CREATE`).
#[derive(Debug, Clone, Deserialize)]
pub struct QqGatewayEvent {
    pub op: u32,
    pub s: u64,
    pub t: String,
    pub id: String,
    pub d: QqEventData,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QqEventData {
    pub id: String,
    pub group_openid: Option<String>,
    pub author_openid: String,
    pub content: String,
}

impl InboundEvent {
    pub fn from_feishu(bot_id: &str, raw: FeishuEventV2) -> Result<Self, ImBotError> {
        if raw.header.event_type != "im.message.receive_v1" {
            return Err(ImBotError::new("unsupported_event", "error_unavailable"));
        }
        Ok(Self {
            bot_id: bot_id.to_owned(),
            event_id: raw.header.event_id,
            message_id: raw.event.message.message_id,
            chat_id: raw.event.message.chat_id,
            sender_id: raw.event.sender.sender_id,
            text: raw.event.message.content,
        })
    }

    pub fn from_qq(bot_id: &str, raw: QqGatewayEvent) -> Result<Self, ImBotError> {
        if raw.t != "C2C_MESSAGE_CREATE" && raw.t != "GROUP_AT_MESSAGE_CREATE" {
            return Err(ImBotError::new("unsupported_event", "error_unavailable"));
        }
        let chat_id = raw
            .d
            .group_openid
            .unwrap_or_else(|| format!("dm:{}", raw.d.author_openid));
        Ok(Self {
            bot_id: bot_id.to_owned(),
            event_id: raw.id,
            message_id: raw.d.id,
            chat_id,
            sender_id: raw.d.author_openid,
            text: raw.d.content,
        })
    }
}

/// Stored message direction in per-(bot, chat) isolated history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageDirection {
    Inbound,
    Outbound,
    Ignored,
}

/// One stored chat message keyed by `(bot_id, chat_id, seq)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessage {
    pub seq: u64,
    pub bot_id: String,
    pub chat_id: String,
    pub event_id: Option<String>,
    pub direction: MessageDirection,
    pub sender_id: String,
    pub text: String,
}

/// Outbound send receipt keyed by `operation_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendReceipt {
    pub operation_id: String,
    pub bot_id: String,
    pub chat_id: String,
    pub status: ReceiptStatus,
    pub mode: ChannelMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptStatus {
    Confirmed,
    Uncertain,
    Failed,
}

/// Outcome of delivering an inbound event to a bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum IntakeResult {
    Dispatched {
        session_id: String,
        chat_key: String,
        reply_receipt: Option<SendReceipt>,
    },
    DuplicateDropped {
        message_key: String,
    },
    IgnoredByAccessRule {
        chat_key: String,
    },
    ChatCommandHandled {
        command: String,
        session_id: String,
    },
}

/// Durable storage snapshot that survives simulated process restart.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImBotsPersistentState {
    pub bots: BTreeMap<String, BotRecord>,
    pub dedup_keys: BTreeSet<String>,
    pub session_bindings: BTreeMap<String, String>,
    pub histories: BTreeMap<String, Vec<StoredMessage>>,
    pub receipts: BTreeMap<String, SendReceipt>,
    pub next_session_seq: u64,
}

/// Error returned by `rox.im-bots`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImBotError {
    pub code: String,
    pub message_key: String,
}

impl ImBotError {
    pub fn new(code: impl Into<String>, message_key: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_key: message_key.into(),
        }
    }
}

/// Agent turn responder interface (fake echo agent in tests, Rox session runner in host).
pub trait BotAgentRunner: Send + Sync {
    fn run_turn(&self, bot_id: &str, session_id: &str, text: &str) -> Result<String, String>;
    fn cancel_session(&self, session_id: &str);
}

/// Settings for `rox.im-bots`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImBotsSettings {
    pub dedup_retention_hours: u32,
    /// `false` by default: refuses live external channels until sanctioned credentials exist.
    pub live_channels: bool,
}

impl Default for ImBotsSettings {
    fn default() -> Self {
        Self {
            dedup_retention_hours: 72,
            live_channels: false,
        }
    }
}

/// Main server service for D25 `rox.im-bots`.
pub struct ImBotsService {
    secrets: Arc<OpaqueSecretStore>,
    transport: Arc<dyn ImTransport>,
    agent: Arc<dyn BotAgentRunner>,
    settings: ImBotsSettings,
    state: ImBotsPersistentState,
    enabled: bool,
    send_granted: bool,
    running_sessions: BTreeSet<String>,
}

impl ImBotsService {
    pub fn new(
        secrets: Arc<OpaqueSecretStore>,
        transport: Arc<dyn ImTransport>,
        agent: Arc<dyn BotAgentRunner>,
        settings: ImBotsSettings,
    ) -> Self {
        Self {
            secrets,
            transport,
            agent,
            settings,
            state: ImBotsPersistentState::default(),
            enabled: true,
            send_granted: true,
            running_sessions: BTreeSet::new(),
        }
    }

    /// Rehydrates a service instance from durable state (for simulated restart tests).
    pub fn from_persistent_state(
        secrets: Arc<OpaqueSecretStore>,
        transport: Arc<dyn ImTransport>,
        agent: Arc<dyn BotAgentRunner>,
        settings: ImBotsSettings,
        state: ImBotsPersistentState,
    ) -> Self {
        let mut svc = Self::new(secrets, transport, agent, settings);
        svc.state = state;
        svc.reconnect_enabled_bots();
        svc
    }

    pub fn snapshot_state(&self) -> ImBotsPersistentState {
        self.state.clone()
    }

    pub fn set_send_granted(&mut self, granted: bool) {
        self.send_granted = granted;
    }

    pub fn add_bot(&mut self, bot: BotRecord) -> Result<(), ImBotError> {
        if bot.app_id.trim().is_empty() || bot.bot_id.trim().is_empty() {
            return Err(ImBotError::new("configuration", "error_configuration"));
        }
        if !bot.platform.is_simulated() && !self.settings.live_channels {
            return Err(ImBotError::new("live_disabled", "error_live_disabled"));
        }
        if !self.secrets.has(&bot.secret_ref) {
            return Err(ImBotError::new("configuration", "error_configuration"));
        }
        if self
            .state
            .bots
            .values()
            .any(|b| b.app_id == bot.app_id && b.bot_id != bot.bot_id)
        {
            return Err(ImBotError::new("conflict", "error_conflict"));
        }
        let bot_id = bot.bot_id.clone();
        let platform = bot.platform;
        let should_connect = self.enabled && bot.enabled;
        self.state.bots.insert(bot_id.clone(), bot);
        if should_connect {
            self.transport
                .connect(&bot_id, platform)
                .map_err(|_| ImBotError::new("unavailable", "error_unavailable"))?;
        }
        Ok(())
    }

    /// Removes one bot: disconnects it, deletes ONLY its opaque secret, keeps dedup keys,
    /// and never touches any other bot's sessions or history.
    pub fn remove_bot(&mut self, bot_id: &str) -> Result<(), ImBotError> {
        let Some(bot) = self.state.bots.remove(bot_id) else {
            return Err(ImBotError::new("not_found", "error_unavailable"));
        };
        self.transport.disconnect(bot_id);
        self.secrets.delete(&bot.secret_ref);
        let prefix = format!("{bot_id}|");
        let sessions_to_cancel: Vec<String> = self
            .state
            .session_bindings
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(_, sid)| sid.clone())
            .collect();
        for sid in sessions_to_cancel {
            self.agent.cancel_session(&sid);
            self.running_sessions.remove(&sid);
        }
        Ok(())
    }

    pub fn history(&self, bot_id: &str, chat_id: &str) -> Vec<StoredMessage> {
        self.state
            .histories
            .get(&im_chat_key(bot_id, chat_id))
            .cloned()
            .unwrap_or_default()
    }

    pub fn session_id_for(&self, bot_id: &str, chat_id: &str) -> Option<String> {
        self.state
            .session_bindings
            .get(&im_chat_key(bot_id, chat_id))
            .cloned()
    }

    pub fn receipt(&self, operation_id: &str) -> Option<SendReceipt> {
        self.state.receipts.get(operation_id).cloned()
    }

    /// Marks an active turn for cleanup testing.
    pub fn mark_turn_running(&mut self, session_id: impl Into<String>) {
        self.running_sessions.insert(session_id.into());
    }

    /// Durable inbound event intake:
    /// 1. Isolates by `(bot_id, event_id)` and `(bot_id, chat_id)`.
    /// 2. Drops duplicate deliveries across restarts without running another turn or reply.
    /// 3. Enforces bot access rule (owner-only by default).
    /// 4. Handles chat commands (`/stop`, `/clear`, `/new`, `/status`).
    /// 5. Routes to the bot's isolated session and sends an idempotent reply.
    pub fn intake_event(&mut self, event: InboundEvent) -> Result<IntakeResult, ImBotError> {
        if !self.enabled {
            return Err(ImBotError::new("deactivated", "state_stopped"));
        }
        let bot = self
            .state
            .bots
            .get(&event.bot_id)
            .cloned()
            .ok_or_else(|| ImBotError::new("not_found", "error_unavailable"))?;
        if !bot.enabled {
            return Err(ImBotError::new("bot_stopped", "state_stopped"));
        }
        if !bot.platform.is_simulated() && !self.settings.live_channels {
            return Err(ImBotError::new("live_disabled", "error_live_disabled"));
        }

        let msg_key = im_message_key(&event.bot_id, &event.event_id);
        if !self.state.dedup_keys.insert(msg_key.clone()) {
            return Ok(IntakeResult::DuplicateDropped {
                message_key: msg_key,
            });
        }

        let chat_key = im_chat_key(&event.bot_id, &event.chat_id);
        if !bot.access.admits(&event.sender_id, &event.chat_id) {
            self.append_message(
                &chat_key,
                &event.bot_id,
                &event.chat_id,
                Some(event.event_id),
                MessageDirection::Ignored,
                &event.sender_id,
                &event.text,
            );
            return Ok(IntakeResult::IgnoredByAccessRule { chat_key });
        }

        // Chat session commands: /stop, /clear, /new, /status
        let trimmed = event.text.trim();
        if matches!(trimmed, "/stop" | "/clear" | "/new" | "/status") {
            let sid = self.ensure_session(&chat_key, &event.bot_id);
            match trimmed {
                "/stop" => {
                    self.agent.cancel_session(&sid);
                    self.running_sessions.remove(&sid);
                }
                "/clear" => {
                    self.state.histories.remove(&chat_key);
                }
                "/new" => {
                    self.state.session_bindings.remove(&chat_key);
                    let fresh = self.ensure_session(&chat_key, &event.bot_id);
                    return Ok(IntakeResult::ChatCommandHandled {
                        command: trimmed.to_owned(),
                        session_id: fresh,
                    });
                }
                _ => {}
            }
            return Ok(IntakeResult::ChatCommandHandled {
                command: trimmed.to_owned(),
                session_id: sid,
            });
        }

        self.append_message(
            &chat_key,
            &event.bot_id,
            &event.chat_id,
            Some(event.event_id.clone()),
            MessageDirection::Inbound,
            &event.sender_id,
            &event.text,
        );

        let session_id = self.ensure_session(&chat_key, &event.bot_id);
        self.running_sessions.insert(session_id.clone());
        let reply_text = self
            .agent
            .run_turn(&event.bot_id, &session_id, &event.text)
            .map_err(|_| ImBotError::new("agent_failed", "error_unavailable"))?;
        self.running_sessions.remove(&session_id);

        let operation_id = format!("reply:{msg_key}");
        let receipt = self.send_reply(&event.bot_id, &event.chat_id, &operation_id, &reply_text)?;
        Ok(IntakeResult::Dispatched {
            session_id,
            chat_key,
            reply_receipt: Some(receipt),
        })
    }

    /// Agent tool `ext__rox_im_bots__im_reply`: sends an idempotent message into the bound chat.
    /// Repeated `operation_id` returns the stored receipt without resending; `Uncertain` is NEVER retried.
    pub fn send_reply(
        &mut self,
        bot_id: &str,
        chat_id: &str,
        operation_id: &str,
        text: &str,
    ) -> Result<SendReceipt, ImBotError> {
        if !self.enabled {
            return Err(ImBotError::new("deactivated", "state_stopped"));
        }
        if let Some(existing) = self.state.receipts.get(operation_id) {
            return Ok(existing.clone());
        }
        let bot = self
            .state
            .bots
            .get(bot_id)
            .cloned()
            .ok_or_else(|| ImBotError::new("not_found", "error_unavailable"))?;
        if !self.send_granted || !bot.access.writable {
            return Err(ImBotError::new("permission_denied", "error_permission"));
        }
        if !bot.platform.is_simulated() && !self.settings.live_channels {
            return Err(ImBotError::new("live_disabled", "error_live_disabled"));
        }

        let outcome = self
            .transport
            .send_message(
                &bot.bot_id,
                bot.platform,
                &bot.secret_ref,
                chat_id,
                operation_id,
                text,
            )
            .map_err(|key| ImBotError::new("transport_error", key))?;

        let status = match outcome {
            TransportOutcome::Confirmed => ReceiptStatus::Confirmed,
            TransportOutcome::Uncertain => ReceiptStatus::Uncertain,
            TransportOutcome::FailedBeforeDispatch => ReceiptStatus::Failed,
        };
        let receipt = SendReceipt {
            operation_id: operation_id.to_owned(),
            bot_id: bot.bot_id.clone(),
            chat_id: chat_id.to_owned(),
            status,
            mode: bot.platform.mode(),
        };
        self.state
            .receipts
            .insert(operation_id.to_owned(), receipt.clone());

        if status == ReceiptStatus::Confirmed {
            let chat_key = im_chat_key(&bot.bot_id, chat_id);
            self.append_message(
                &chat_key,
                &bot.bot_id,
                chat_id,
                None,
                MessageDirection::Outbound,
                &bot.bot_id,
                text,
            );
        }
        Ok(receipt)
    }

    pub fn on_session_closed(&mut self, session_id: &str) {
        self.agent.cancel_session(session_id);
        self.running_sessions.remove(session_id);
    }

    /// Disables the package: disconnects every bot, cancels running turns, blocks new events.
    pub fn disable(&mut self) {
        self.enabled = false;
        for bot_id in self.state.bots.keys() {
            self.transport.disconnect(bot_id);
        }
        for sid in self.running_sessions.clone() {
            self.agent.cancel_session(&sid);
        }
        self.running_sessions.clear();
    }

    /// Re-enables the package and reconnects each enabled bot once.
    pub fn enable(&mut self) {
        self.enabled = true;
        self.reconnect_enabled_bots();
    }

    fn reconnect_enabled_bots(&self) {
        for bot in self.state.bots.values() {
            if bot.enabled && !self.transport.is_connected(&bot.bot_id) {
                let _ = self.transport.connect(&bot.bot_id, bot.platform);
            }
        }
    }

    /// Deletes all profile data and all stored bot secrets (`delete-data` lifecycle).
    pub fn delete_data(&mut self) {
        self.disable();
        for bot in self.state.bots.values() {
            self.secrets.delete(&bot.secret_ref);
        }
        self.state = ImBotsPersistentState::default();
    }

    /// Diagnostics check: reports missing secrets, disconnected bots, or disabled send grant.
    pub fn diagnose(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if !self.send_granted {
            out.push((
                "permission_denied".to_owned(),
                "error_permission".to_owned(),
            ));
        }
        for bot in self.state.bots.values() {
            if !self.secrets.has(&bot.secret_ref) {
                out.push((
                    format!("secret_missing:{}", bot.bot_id),
                    "error_configuration".to_owned(),
                ));
            }
            if !bot.platform.is_simulated() && !self.settings.live_channels {
                out.push((
                    format!("live_disabled:{}", bot.bot_id),
                    "error_live_disabled".to_owned(),
                ));
            }
        }
        out
    }

    fn ensure_session(&mut self, chat_key: &str, bot_id: &str) -> String {
        if let Some(existing) = self.state.session_bindings.get(chat_key) {
            return existing.clone();
        }
        self.state.next_session_seq += 1;
        let sid = format!("sess-{bot_id}-{}", self.state.next_session_seq);
        self.state
            .session_bindings
            .insert(chat_key.to_owned(), sid.clone());
        sid
    }

    #[allow(clippy::too_many_arguments)]
    fn append_message(
        &mut self,
        chat_key: &str,
        bot_id: &str,
        chat_id: &str,
        event_id: Option<String>,
        direction: MessageDirection,
        sender_id: &str,
        text: &str,
    ) {
        let list = self.state.histories.entry(chat_key.to_owned()).or_default();
        let seq = (list.len() as u64) + 1;
        list.push(StoredMessage {
            seq,
            bot_id: bot_id.to_owned(),
            chat_id: chat_id.to_owned(),
            event_id,
            direction,
            sender_id: sender_id.to_owned(),
            text: text.to_owned(),
        });
    }
}
