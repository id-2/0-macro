//! Trusted opaque-secret store and local Feishu/Lark & QQ send simulators for
//! `rox.im-bots` (D25).
//!
//! Honest separation:
//! - [`ChannelMode::Simulated`] uses [`SimulatedImTransport`] (no external network).
//! - [`ChannelMode::Live`] represents real Feishu/Lark/QQ gateways and is blocked
//!   unless `live_channels` is explicitly enabled and real credentials exist.
//! - Bot secrets are referenced exclusively via [`SecretRef`] (`im-bots/<bot_id>`);
//!   the plaintext secret is resolved ONLY inside [`OpaqueSecretStore::apply_for_send`]
//!   and never returned to package logic, logs, or model context.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Opaque handle representing a stored bot application secret (`secrets.use`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SecretRef(pub String);

impl SecretRef {
    pub fn for_bot(bot_id: &str) -> Self {
        Self(format!("im-bots/{bot_id}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Platform identifier for a configured bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BotPlatform {
    Feishu,
    Lark,
    Qq,
    SimulatorFeishu,
    SimulatorQq,
}

impl BotPlatform {
    pub const fn is_simulated(self) -> bool {
        matches!(self, Self::SimulatorFeishu | Self::SimulatorQq)
    }

    pub const fn mode(self) -> ChannelMode {
        if self.is_simulated() {
            ChannelMode::Simulated
        } else {
            ChannelMode::Live
        }
    }
}

/// Explicitly separates simulated channels from real external platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChannelMode {
    Simulated,
    Live,
}

/// Trusted host-owned secret store. Never exposes plaintext values to callers.
#[derive(Debug, Default)]
pub struct OpaqueSecretStore {
    secrets: Mutex<BTreeMap<String, String>>,
}

impl OpaqueSecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Write-only store from host UI/API; returns only the opaque [`SecretRef`].
    pub fn put(&self, bot_id: &str, plaintext_secret: &str) -> SecretRef {
        let secret_ref = SecretRef::for_bot(bot_id);
        self.secrets
            .lock()
            .expect("secret lock")
            .insert(secret_ref.0.clone(), plaintext_secret.to_owned());
        secret_ref
    }

    pub fn has(&self, secret_ref: &SecretRef) -> bool {
        self.secrets
            .lock()
            .expect("secret lock")
            .contains_key(&secret_ref.0)
    }

    pub fn delete(&self, secret_ref: &SecretRef) -> bool {
        self.secrets
            .lock()
            .expect("secret lock")
            .remove(&secret_ref.0)
            .is_some()
    }

    pub fn clear(&self) {
        self.secrets.lock().expect("secret lock").clear();
    }

    /// Applies the secret inside the trusted transport boundary only, returning a
    /// non-reversible authorization proof tag (never the raw secret).
    pub(crate) fn authorize_send(&self, secret_ref: &SecretRef) -> Option<String> {
        let guard = self.secrets.lock().expect("secret lock");
        let raw = guard.get(&secret_ref.0)?;
        if raw.is_empty() {
            return None;
        }
        Some(format!("auth-ok:{}", secret_ref.0))
    }
}

/// Recorded outbound send observed by the local simulator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedSend {
    pub bot_id: String,
    pub platform: BotPlatform,
    pub chat_id: String,
    pub operation_id: String,
    pub text: String,
    pub mode: ChannelMode,
}

/// Outbound transport outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportOutcome {
    Confirmed,
    /// Transport broke after dispatch; MUST NOT be automatically retried.
    Uncertain,
    FailedBeforeDispatch,
}

/// Transport trait implemented by local simulators and live gateway bridges.
pub trait ImTransport: Send + Sync {
    fn connect(&self, bot_id: &str, platform: BotPlatform) -> Result<(), String>;
    fn disconnect(&self, bot_id: &str);
    fn is_connected(&self, bot_id: &str) -> bool;
    fn connected_bots(&self) -> Vec<String>;
    fn send_message(
        &self,
        bot_id: &str,
        platform: BotPlatform,
        secret_ref: &SecretRef,
        chat_id: &str,
        operation_id: &str,
        text: &str,
    ) -> Result<TransportOutcome, String>;
}

#[derive(Debug, Default)]
struct SimTransportState {
    connected: BTreeMap<String, BotPlatform>,
    sent: Vec<RecordedSend>,
    /// Next send outcome override per `operation_id` (to test `Uncertain` / failures).
    next_outcome: BTreeMap<String, TransportOutcome>,
}

/// Local deterministic Feishu/Lark and QQ simulator backed by [`OpaqueSecretStore`].
#[derive(Debug)]
pub struct SimulatedImTransport {
    secrets: std::sync::Arc<OpaqueSecretStore>,
    state: Mutex<SimTransportState>,
}

impl SimulatedImTransport {
    pub fn new(secrets: std::sync::Arc<OpaqueSecretStore>) -> Self {
        Self {
            secrets,
            state: Mutex::new(SimTransportState::default()),
        }
    }

    pub fn inject_outcome(&self, operation_id: impl Into<String>, outcome: TransportOutcome) {
        self.state
            .lock()
            .expect("sim im lock")
            .next_outcome
            .insert(operation_id.into(), outcome);
    }

    pub fn recorded_sends(&self) -> Vec<RecordedSend> {
        self.state.lock().expect("sim im lock").sent.clone()
    }

    pub fn sends_for_bot(&self, bot_id: &str) -> Vec<RecordedSend> {
        self.state
            .lock()
            .expect("sim im lock")
            .sent
            .iter()
            .filter(|s| s.bot_id == bot_id)
            .cloned()
            .collect()
    }
}

impl ImTransport for SimulatedImTransport {
    fn connect(&self, bot_id: &str, platform: BotPlatform) -> Result<(), String> {
        self.state
            .lock()
            .expect("sim im lock")
            .connected
            .insert(bot_id.to_owned(), platform);
        Ok(())
    }

    fn disconnect(&self, bot_id: &str) {
        self.state
            .lock()
            .expect("sim im lock")
            .connected
            .remove(bot_id);
    }

    fn is_connected(&self, bot_id: &str) -> bool {
        self.state
            .lock()
            .expect("sim im lock")
            .connected
            .contains_key(bot_id)
    }

    fn connected_bots(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("sim im lock")
            .connected
            .keys()
            .cloned()
            .collect()
    }

    fn send_message(
        &self,
        bot_id: &str,
        platform: BotPlatform,
        secret_ref: &SecretRef,
        chat_id: &str,
        operation_id: &str,
        text: &str,
    ) -> Result<TransportOutcome, String> {
        // Resolve secret ONLY inside trusted transport boundary; never return raw value.
        if self.secrets.authorize_send(secret_ref).is_none() {
            return Err("error_configuration".to_owned());
        }
        let mut s = self.state.lock().expect("sim im lock");
        let outcome = s
            .next_outcome
            .remove(operation_id)
            .unwrap_or(TransportOutcome::Confirmed);
        if outcome == TransportOutcome::Confirmed || outcome == TransportOutcome::Uncertain {
            s.sent.push(RecordedSend {
                bot_id: bot_id.to_owned(),
                platform,
                chat_id: chat_id.to_owned(),
                operation_id: operation_id.to_owned(),
                text: text.to_owned(),
                mode: platform.mode(),
            });
        }
        Ok(outcome)
    }
}
