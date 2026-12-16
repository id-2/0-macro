#![deny(missing_docs)]
//! Typed event envelopes, broker ports, and publication/consumer services.
//!
//! Kafka transports and runtime spawners live in the outbound adapter crate.

/// Domain models: per-topic event traits, [`Event`](models::Event), [`RoxEvent`](models::RoxEvent), and error types.
pub mod models;

/// Port traits: the inbound and outbound boundaries of the broker.
pub mod ports;

/// Service orchestration for producing and consuming typed events.
pub mod service;

pub use agent_attribution::AgentVerb;
/// The access contract every [`TopicEvent`] implements
/// ([`EventAccess`](event_access::EventAccess)) and its vocabulary,
/// re-exported so producers need no extra dependency.
pub use event_access as access;
pub use models::{Event, EventBrokerError, MessageWrapper, RoxEvent, TopicEvent};
pub use ports::{
    EventConsumer, EventPublisher, MessageParts, RoxEventBroker, RoxEventCollection, Spawner,
};
pub use rox_event_topics::{
    RoxChannelsTopic, RoxDocumentsTopic, RoxEmailTopic, RoxExampleTopic, RoxProjectsTopic, Topic,
};
pub use service::{NoopMacroEventBroker, RoxEventBrokerService, RoxEventConsumerService};
#[doc(hidden)]
pub use uuid::Uuid as EventUuid;
