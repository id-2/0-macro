//! Events a package may subscribe to in v0.1: exactly the eight that
//! `rox.team-tasks` (B02), `rox.interactive-answers` (B06) and
//! `rox.work-progress` (D01) need (contract section 11). Payloads hold ids only;
//! a handler that needs content reads it through a host call with its own grants.
//!
//! The dispatcher (module `crate::events`) delivers these to server handlers
//! and runs the per-delivery checks: install generation, visibility of the
//! session to the profile's user, granted scope, no echo of a package's own write.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Where a delivery goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    /// Server handlers of `crates/extension_packages`.
    ServerHandlers,
    /// Web handlers in the tab.
    WebHandlers,
}

/// One subscribable event with its payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "name", content = "payload")]
pub enum PackageEvent {
    /// A session opened. Source: `agent_session.opened`.
    #[serde(rename = "session.opened", rename_all = "camelCase")]
    SessionOpened {
        /// Session.
        session_id: Uuid,
        /// Agent persona.
        agent_id: Uuid,
        /// `TriggerOrigin` kind, for example `dispatched`.
        origin_kind: String,
        /// Spawning session from `agent_session_source.acting_session_id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent_session_id: Option<Uuid>,
    },
    /// A turn started. Source: `agent_session.turn_started`.
    #[serde(rename = "session.turn-started", rename_all = "camelCase")]
    SessionTurnStarted {
        /// Session.
        session_id: Uuid,
        /// Turn number.
        turn: u32,
        /// Action that started the turn.
        action_id: Uuid,
    },
    /// A turn finished. Source: `agent_session.turn_ended`.
    #[serde(rename = "session.turn-finished", rename_all = "camelCase")]
    SessionTurnFinished {
        /// Session.
        session_id: Uuid,
        /// Turn number.
        turn: u32,
        /// Action of the turn.
        action_id: Uuid,
        /// Outcome code.
        outcome: String,
    },
    /// A turn was interrupted before normal completion (v0.2, D12).
    /// Emitted from `agent_session.turn_ended` when `stop_reason` is an interruption
    /// (`interrupted`, `cancelled`, `timeout`, `error`, `runtime_disconnected`) or from
    /// `agent_session.stopped` while a turn was in flight.
    #[serde(rename = "session.turn-interrupted", rename_all = "camelCase")]
    SessionTurnInterrupted {
        /// Session.
        session_id: Uuid,
        /// Turn number.
        turn: u32,
        /// Action that opened the interrupted turn.
        action_id: Uuid,
        /// Interruption cause code (`interrupted`, `cancelled`, `timeout`, `error`, `runtime_disconnected`).
        reason: String,
    },
    /// A session's `entity_access` share set changed (v0.2, D14).
    #[serde(rename = "session.share-changed", rename_all = "camelCase")]
    SessionShareChanged {
        /// Session.
        session_id: Uuid,
        /// Change kind (`granted`, `updated`, `revoked`).
        change: String,
    },
    /// A session closed. Source: `agent_session.stopped`.
    #[serde(rename = "session.closed", rename_all = "camelCase")]
    SessionClosed {
        /// Session.
        session_id: Uuid,
        /// Cause code.
        cause: String,
    },
    /// A session's plan changed. New publisher (core change C3).
    #[serde(rename = "session.plan-updated", rename_all = "camelCase")]
    SessionPlanUpdated {
        /// Session.
        session_id: Uuid,
        /// Turn number.
        turn: u32,
    },
    /// A task was linked to a session. New publisher in `link_task` (C3).
    #[serde(rename = "task.linked", rename_all = "camelCase")]
    TaskLinked {
        /// Task id.
        task_id: String,
        /// Session.
        session_id: Uuid,
    },
    /// A card of the package was answered. Delivered only to the owning package.
    #[serde(rename = "card.answered", rename_all = "camelCase")]
    CardAnswered {
        /// Session.
        session_id: Uuid,
        /// Turn number.
        turn: u32,
        /// Card id.
        card_id: String,
        /// Tool call that drew the card.
        tool_call_id: String,
    },
    /// Realtime update of a session, for web handlers.
    #[serde(rename = "session.updated", rename_all = "camelCase")]
    SessionUpdated {
        /// Session.
        session_id: Uuid,
        /// Status code.
        status: String,
    },
}

/// Every subscribable name in v0.2, in contract order.
pub const EVENT_NAMES: [&str; 10] = [
    "session.opened",
    "session.turn-started",
    "session.turn-finished",
    "session.turn-interrupted",
    "session.closed",
    "session.plan-updated",
    "session.share-changed",
    "task.linked",
    "card.answered",
    "session.updated",
];

/// Returns `true` when an ACP / `TurnEndedMetadata.stop_reason` represents an interruption
/// that must emit `session.turn-interrupted`.
#[must_use]
pub fn is_interrupted_stop_reason(stop_reason: &str) -> bool {
    matches!(
        stop_reason.trim().to_ascii_lowercase().as_str(),
        "interrupted" | "cancelled" | "canceled" | "timeout" | "error" | "runtime_disconnected"
    )
}

impl PackageEvent {
    /// The subscribable name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::SessionOpened { .. } => EVENT_NAMES[0],
            Self::SessionTurnStarted { .. } => EVENT_NAMES[1],
            Self::SessionTurnFinished { .. } => EVENT_NAMES[2],
            Self::SessionTurnInterrupted { .. } => EVENT_NAMES[3],
            Self::SessionClosed { .. } => EVENT_NAMES[4],
            Self::SessionPlanUpdated { .. } => EVENT_NAMES[5],
            Self::SessionShareChanged { .. } => EVENT_NAMES[6],
            Self::TaskLinked { .. } => EVENT_NAMES[7],
            Self::CardAnswered { .. } => EVENT_NAMES[8],
            Self::SessionUpdated { .. } => EVENT_NAMES[9],
        }
    }

    /// Capabilities the subscribing install must hold at delivery time.
    #[must_use]
    pub fn needs(&self) -> &'static [&'static str] {
        match self {
            Self::TaskLinked { .. } => &["tasks.read", "sessions.read"],
            _ => &["sessions.read"],
        }
    }

    /// Who receives it.
    #[must_use]
    pub fn audience(&self) -> Audience {
        match self {
            Self::SessionUpdated { .. } => Audience::WebHandlers,
            _ => Audience::ServerHandlers,
        }
    }

    /// The session the dispatcher checks visibility of before delivery.
    #[must_use]
    pub fn session_id(&self) -> Uuid {
        match self {
            Self::SessionOpened { session_id, .. }
            | Self::SessionTurnStarted { session_id, .. }
            | Self::SessionTurnFinished { session_id, .. }
            | Self::SessionTurnInterrupted { session_id, .. }
            | Self::SessionClosed { session_id, .. }
            | Self::SessionPlanUpdated { session_id, .. }
            | Self::SessionShareChanged { session_id, .. }
            | Self::TaskLinked { session_id, .. }
            | Self::CardAnswered { session_id, .. }
            | Self::SessionUpdated { session_id, .. } => *session_id,
        }
    }
}

/// Whether `name` is a subscribable name in v0.1. Validation refuses any other.
#[must_use]
pub fn is_subscribable(name: &str) -> bool {
    EVENT_NAMES.contains(&name)
}

/// Whether `name` has the form `^[a-z][a-z-]*\.[a-z][a-z-]*$`.
#[must_use]
pub fn is_well_formed(name: &str) -> bool {
    let Some((noun, verb)) = name.split_once('.') else {
        return false;
    };
    let part = |s: &str| {
        s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && s.chars().all(|c| c.is_ascii_lowercase() || c == '-')
    };
    part(noun) && part(verb)
}

/// Envelope of one delivery (section 11). `event_id` is stable across redelivery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    /// Stable id; handlers must be safe to repeat for it.
    pub event_id: Uuid,
    /// RFC 3339, database clock.
    pub occurred_at: String,
    /// Name and payload.
    #[serde(flatten)]
    pub event: PackageEvent,
}
