//! Draft `agent-runtime.v0` message types.
//!
//! The logical protocol multiplexes three kinds of traffic over one stream:
//! runtime/agent lifecycle events, ACP conversation traffic, and
//! session-independent lease-addressed executor traffic. Each direction has its
//! own envelope - [`ToRuntimeMessage`] for Agent Service to Agent Runtime
//! traffic and [`ToServerMessage`] (also aliased as [`FromRuntimeMessage`]) for
//! the reverse - discriminated by a `"type"` field. Only the wrapped ACP
//! payload is itself a JSON-RPC message; the outer envelope is not.
//!
//! Executor messages (`ExecutorRequest`, `ExecutorResponse`, `ExecutorEvent`)
//! are routed by [`LeaseChannelAddress`] (`(lease_id, generation)` +
//! `harness_id` + `runtime_connection_id`) independently of any ACP session,
//! and are only sent when the runtime advertised `"leases"` plus the matching
//! capability tag in [`RUNTIME_ACCEPTS_HEADER`].

use agent_client_protocol::RawJsonRpcMessage;
use agent_client_protocol::schema::v1::SessionConfigOption;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use specta::Type;
use specta_typescript::Unknown;

pub use crate::domain::schema::executor::{
    ACCEPTS_BROWSER, ACCEPTS_DESKTOP_CUA, ACCEPTS_FILES, ACCEPTS_FS_ALIAS, ACCEPTS_LEASES,
    ACCEPTS_PROVIDER_CLI, ACCEPTS_SSH_ENV, ACCEPTS_TERMINAL, ACCEPTS_WORKTREE,
    ExecutorCapabilities, ExecutorCapability, ExecutorErrorCode, ExecutorEvent,
    ExecutorEventPayload, ExecutorRequest, ExecutorRequestPayload, ExecutorResponse,
    ExecutorResponsePayload, LeaseChannelAddress, LeaseKey,
};

#[cfg(test)]
mod test;

/// The kind of runtime or agent state transition reported to the Agent Service.
///
/// The protocol does not define a full event-name catalog yet, so this enum
/// is non-exhaustive: unrecognized wire strings still round-trip losslessly
/// through [`SystemEvent::Unknown`]. [`SystemEvent::AcpReady`] is the one
/// name the Agent Service actually acts on - it waits for it before starting
/// the ACP `initialize`/`session/new` handshake - rather than merely
/// forwarding it for observability.
///
/// This has a hand-written [`Serialize`]/[`Deserialize`] impl rather than a
/// derive, so it cannot derive [`specta::Type`] either: nothing here
/// introspects its shape for TypeScript. Every field that carries a
/// `SystemEvent` is instead given a `#[specta(type = String)]` override at
/// the field, matching the plain string it actually serializes as.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SystemEvent {
    /// The Agent Runtime's hosted agent process is up and its ACP channel is
    /// wired end-to-end: the Agent Service may now start the ACP
    /// `initialize`/`session/new` handshake. Sent at most once per
    /// connection, before any ACP traffic.
    AcpReady,
    /// The session transport closed or failed and no more frames will arrive.
    Disconnected,
    /// The hosted provider recovered history; the client must reload when idle.
    ReloadRequired,
    /// An application-defined event name with no protocol-level meaning yet.
    Unknown(String),
}

impl SystemEvent {
    /// Borrow the wire string for this event name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::AcpReady => "acp_ready",
            Self::Disconnected => "disconnected",
            Self::ReloadRequired => "reload_required",
            Self::Unknown(name) => name,
        }
    }
}

impl Serialize for SystemEvent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for SystemEvent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match String::deserialize(deserializer)?.as_str() {
            "acp_ready" => Self::AcpReady,
            "disconnected" => Self::Disconnected,
            "reload_required" => Self::ReloadRequired,
            name => Self::Unknown(name.to_owned()),
        })
    }
}

/// One complete ACP JSON-RPC message routed between the Agent Service and the
/// single agent execution hosted by this connection.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct AcpMessage(
    #[specta(type = std::collections::HashMap<String, Unknown>)] pub RawJsonRpcMessage,
);

/// The result of probing a fresh ACP subprocess.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ModelProbeResult {
    /// The raw options returned by `session/new`.
    Available {
        /// Session configuration options exactly as the agent returned them.
        #[serde(rename = "configOptions")]
        #[specta(type = Vec<Unknown>)]
        config_options: Vec<SessionConfigOption>,
    },
    /// A safe, operator-actionable failure description.
    Error {
        /// Failure text safe to return across the runtime connection.
        message: String,
    },
}

/// The dial header a runtime lists the optional messages and executor
/// capabilities it accepts in, comma-separated. The service sends an optional
/// message only to a runtime that listed it, so older runtimes never receive
/// one they cannot read.
pub const RUNTIME_ACCEPTS_HEADER: &str = "x-macro-runtime-accepts";

/// The [`RUNTIME_ACCEPTS_HEADER`] entry for [`ToRuntimeMessage::AgentsChanged`].
pub const ACCEPTS_AGENTS_CHANGED: &str = "agents-changed";

/// Agent Service to Agent Runtime traffic on the logical protocol stream.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
#[non_exhaustive]
pub enum ToRuntimeMessage {
    /// An ACP message routed to the hosted agent.
    Acp(AcpMessage),
    /// Probe a separate fresh agent process for its session configuration.
    ModelProbeRequest,
    /// The agents bound to this runtime may have changed: re-read them.
    AgentsChanged,
    /// A session-independent, lease-addressed executor command routed to `roxd`.
    ///
    /// Sent only when the runtime advertised [`ACCEPTS_LEASES`] and the matching
    /// capability token in [`RUNTIME_ACCEPTS_HEADER`].
    ExecutorRequest(Box<ExecutorRequest>),
}

/// Agent Runtime to Agent Service traffic on the logical protocol stream.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
#[non_exhaustive]
pub enum ToServerMessage {
    /// An ACP message routed from the hosted agent.
    Acp(AcpMessage),
    /// A runtime or agent lifecycle event.
    Event {
        /// The event name.
        #[specta(type = String)]
        event: SystemEvent,
    },
    /// An answer to a connection-level model probe.
    ModelProbeResponse {
        /// Raw options or a safe failure.
        result: ModelProbeResult,
    },
    /// A correlated response to [`ToRuntimeMessage::ExecutorRequest`].
    ExecutorResponse(Box<ExecutorResponse>),
    /// An asynchronous stream or lifecycle event on a lease channel.
    ExecutorEvent(Box<ExecutorEvent>),
}

/// Semantic alias for [`ToServerMessage`] matching the runtime-to-service direction.
pub type FromRuntimeMessage = ToServerMessage;
